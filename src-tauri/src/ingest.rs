//! Lectura incremental de logs: offset por archivo, upsert por id y nada se borra solo.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use crate::pricing::catalog::Catalog;
use crate::pricing::{CallCost, PriceBook};
use crate::project_path;
use crate::providers::{CallRec, DbInventory, Provider, Record, Source};
use anyhow::{anyhow, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use tracing::field::Empty;

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanStats {
    pub files: usize,
    pub lines: usize,
    pub records: usize,
    pub errors: usize,
    /// Carpetas de logs (o raíces) que no se pudieron leer enteras: sus archivos se conservan.
    pub unreadable: usize,
    /// Escaneo completo de las raíces (`false` en una relectura dirigida).
    pub full: bool,
    /// Lo mismo por proveedor (por su id), para el estado de las fuentes.
    #[serde(skip)]
    pub by_provider: BTreeMap<&'static str, crate::sources::ProviderScan>,
}

impl ScanStats {
    /// Un archivo de `provider` leído (o sin cambios).
    fn file_read(&mut self, provider: &'static str) {
        self.files += 1;
        self.by_provider.entry(provider).or_default().files += 1;
    }

    /// Un archivo de `provider` que no se pudo leer o escribir; del error solo queda su tipo.
    fn file_failed(&mut self, provider: &'static str, e: &anyhow::Error) {
        self.errors += 1;
        let p = self.by_provider.entry(provider).or_default();
        p.errors += 1;
        p.last_error = Some(crate::sources::classify(e));
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct FileResult {
    pub lines: usize,
    pub records: usize,
    pub bad_lines: usize,
    /// Tool calls nuevas de esta pasada (para el feed en vivo).
    pub new_tool_calls: Vec<String>,
}

/// Qué se hace con lo leído de un log que desaparece o se sustituye.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Retention {
    /// La caché dice lo mismo que leer desde cero los logs presentes: se retira (D10).
    #[default]
    FollowLogs,
    /// «Conservar el historial»: lo ya leído se queda aunque su log o su sesión desaparezcan.
    KeepHistory,
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Registra cada agente instalado o con carpeta de logs (aunque aún no tenga sesiones).
pub fn register_agents(conn: &Connection, providers: &[Box<dyn Provider>]) -> Result<()> {
    for p in providers {
        let roots = p.log_roots();
        let existing = roots.iter().find(|r| r.is_dir());
        if existing.is_none() && !p.installed() {
            continue;
        }
        let root = existing
            .or(roots.first())
            .map(|r| r.to_string_lossy().to_string())
            .unwrap_or_default();
        conn.execute(
            "INSERT INTO agents (id, name, log_root, first_seen) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET log_root = excluded.log_root",
            params![p.id(), p.name(), root, now_ms()],
        )?;
    }
    Ok(())
}

/// Garantiza la fila del agente (las sesiones la referencian).
fn ensure_agent(conn: &Connection, p: &dyn Provider) -> Result<()> {
    let root = p
        .log_roots()
        .first()
        .map(|r| r.to_string_lossy().to_string())
        .unwrap_or_default();
    conn.prepare_cached(
        "INSERT OR IGNORE INTO agents (id, name, log_root, first_seen) VALUES (?1, ?2, ?3, ?4)",
    )?
    .execute(params![p.id(), p.name(), root, now_ms()])?;
    Ok(())
}

/// Escaneo completo: importa todo lo que haya en disco (solo lo nuevo si ya se importó).
pub fn scan_all(conn: &mut Connection, providers: &[Box<dyn Provider>]) -> Result<ScanStats> {
    scan_all_with_threads(conn, providers, default_threads())
}

/// `scan_all` leyendo y parseando con `threads` hilos (el resultado no depende de cuántos).
pub fn scan_all_with_threads(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    threads: usize,
) -> Result<ScanStats> {
    scan(
        &mut Sink { conn, hooks: None },
        providers,
        threads,
        &list_dir,
        Retention::FollowLogs,
    )
}

/// `scan_all` avisando a `hooks` entre lotes: tras confirmar cada uno y mientras se espera a los
/// lectores de archivos (el hilo de ingesta atiende ahí otros trabajos, como un cambio de precios).
pub fn scan_with_hooks(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    hooks: &mut dyn BatchHooks,
    retention: Retention,
) -> Result<ScanStats> {
    scan(
        &mut Sink {
            conn,
            hooks: Some(hooks),
        },
        providers,
        default_threads(),
        &list_dir,
        retention,
    )
}

/// Relectura dirigida: solo las rutas dadas (y los archivos relacionados que su limpieza obligue a
/// releer), con la misma tubería que el escaneo completo.
pub fn scan_paths(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    paths: &BTreeSet<PathBuf>,
) -> Result<ScanStats> {
    scan_given(
        &mut Sink { conn, hooks: None },
        providers,
        paths,
        &is_file,
        Retention::FollowLogs,
    )
}

/// `scan_paths` avisando a `hooks` entre lotes, como `scan_with_hooks`.
pub fn scan_paths_with_hooks(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    paths: &BTreeSet<PathBuf>,
    hooks: &mut dyn BatchHooks,
    retention: Retention,
) -> Result<ScanStats> {
    scan_given(
        &mut Sink {
            conn,
            hooks: Some(hooks),
        },
        providers,
        paths,
        &is_file,
        retention,
    )
}

pub fn default_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Un lote se confirma al llegar a estas filas o a `BATCH_TIME`, lo que llegue antes (y siempre que
/// no haya ningún archivo leído esperando), para que las lecturas vean crecer los datos.
const BATCH_RECORDS: usize = 5_000;
const BATCH_TIME: std::time::Duration = std::time::Duration::from_millis(200);
/// Cada cuánto se avisa a `BatchHooks::waiting` mientras el escritor espera a los lectores.
const WAIT_SLICE: std::time::Duration = std::time::Duration::from_millis(50);
/// Archivos leídos por delante del escritor, por hilo de lectura (acota la memoria en vuelo).
const WINDOW_PER_THREAD: usize = 4;

/// ¿Se confirma ya el lote? Al llegar a `BATCH_RECORDS` filas o a `BATCH_TIME` desde su primer
/// archivo (los archivos van enteros, así que un lote puede pasarse en lo que traiga el último).
fn batch_full(records: usize, elapsed: std::time::Duration) -> bool {
    records >= BATCH_RECORDS || elapsed >= BATCH_TIME
}

/// Avisos al dueño de la conexión entre lotes, sin transacción abierta.
pub trait BatchHooks {
    /// Tras confirmar un lote, con lo que cambió en él.
    fn committed(&mut self, conn: &mut Connection, touched: &crate::derived::Touched)
        -> Result<()>;
    /// Mientras el escritor espera a que los lectores terminen un archivo.
    fn waiting(&mut self, conn: &mut Connection) -> Result<()>;
}

/// La conexión del escritor y, si los hay, sus avisos entre lotes.
struct Sink<'a> {
    conn: &'a mut Connection,
    hooks: Option<&'a mut dyn BatchHooks>,
}

impl Sink<'_> {
    fn committed(&mut self, touched: &crate::derived::Touched) -> Result<()> {
        match self.hooks.as_deref_mut() {
            Some(h) => h.committed(self.conn, touched),
            None => Ok(()),
        }
    }

    fn waiting(&mut self) -> Result<()> {
        match self.hooks.as_deref_mut() {
            Some(h) => h.waiting(self.conn),
            None => Ok(()),
        }
    }
}

/// Un archivo que leer, en el orden en que se escribe: proveedor, raíz y ruta ordenada.
struct Job {
    provider: usize,
    path: PathBuf,
}

type ReadResult = Result<Option<ParsedFile>>;

#[tracing::instrument(name = "scan_all", level = "info", skip_all, fields(files = Empty, lines = Empty, records = Empty, errors = Empty))]
fn scan(
    db: &mut Sink,
    providers: &[Box<dyn Provider>],
    threads: usize,
    list: &dyn Fn(&Path) -> Entries,
    retention: Retention,
) -> Result<ScanStats> {
    let mut found: Vec<(usize, PathBuf)> = Vec::new();
    let mut unreadable: Vec<PathBuf> = Vec::new();
    let mut unreadable_by: Vec<(&'static str, usize)> = Vec::new();
    for (i, p) in providers.iter().enumerate() {
        let before = unreadable.len();
        for root in p.log_roots() {
            let w = walk_with(&root, list);
            found.extend(
                w.files
                    .into_iter()
                    .filter(|path| p.matches(path))
                    .map(|path| (i, path)),
            );
            unreadable.extend(w.unreadable);
        }
        let failed = unreadable.len() - before;
        if failed > 0 {
            unreadable_by.push((p.id(), failed));
            tracing::warn!(
                proveedor = p.id(),
                carpetas = failed,
                "agentboard: carpetas de logs que no se pudieron leer; sus datos se conservan"
            );
        }
    }
    let seen = identities(providers, &found);
    let index = path_index(&found);
    let states = {
        let conn = &mut *db.conn;
        register_agents(conn, providers)?;
        let tracked = load_tracked(conn)?;
        let forgot = forget_stale_files(
            conn,
            providers,
            &seen,
            &index,
            &unreadable,
            &tracked,
            retention,
        )?;
        let states = if forgot.is_some() {
            load_file_states(conn)?
        } else {
            tracked
                .into_iter()
                .map(|t| {
                    (
                        t.path,
                        FileState {
                            file_id: t.file_id,
                            offset: t.offset,
                        },
                    )
                })
                .collect()
        };
        forget_unused_projects(conn)?;
        (states, forgot.is_some())
    };
    let (states, forgot) = states;
    if forgot {
        db.committed(&crate::derived::Touched::everything())?;
    }
    let mut stats = read_and_write(db, providers, found, seen, &states, threads)?;
    for (provider, failed) in unreadable_by {
        stats.by_provider.entry(provider).or_default().unreadable = failed;
    }
    Ok(ScanStats {
        full: true,
        unreadable: unreadable.len(),
        ..stats
    })
}

#[tracing::instrument(name = "scan_paths", level = "debug", skip_all, fields(paths = paths.len(), files = Empty, lines = Empty, records = Empty, errors = Empty))]
fn scan_given(
    db: &mut Sink,
    providers: &[Box<dyn Provider>],
    paths: &BTreeSet<PathBuf>,
    probe: &dyn Fn(&Path) -> std::io::Result<bool>,
    retention: Retention,
) -> Result<ScanStats> {
    let roots: Vec<Vec<PathBuf>> = providers.iter().map(|p| p.log_roots()).collect();
    let mut unreadable: Vec<PathBuf> = Vec::new();
    let mut found = existing(plan_paths(providers, &roots, paths), probe, &mut unreadable);
    let mut seen = identities(providers, &found);
    let forgot = {
        let conn = &mut *db.conn;
        let tracked = load_tracked_paths(conn, paths.iter())?;
        let index = path_index(&found);
        if let Some(related) = forget_stale_files(
            conn,
            providers,
            &seen,
            &index,
            &unreadable,
            &tracked,
            retention,
        )? {
            let extra: Vec<PathBuf> = related
                .into_iter()
                .map(PathBuf::from)
                .filter(|p| !paths.contains(p))
                .collect();
            let extra = existing(
                plan_paths(providers, &roots, &extra),
                probe,
                &mut unreadable,
            );
            if !extra.is_empty() {
                found = plan_paths(
                    providers,
                    &roots,
                    found.iter().chain(&extra).map(|(_, p)| p),
                );
                seen = identities(providers, &found);
            }
            forget_unused_projects(conn)?;
            true
        } else {
            false
        }
    };
    if !unreadable.is_empty() {
        tracing::warn!(
            archivos = unreadable.len(),
            "agentboard: archivos de logs que no se pudieron comprobar; sus datos se conservan"
        );
    }
    if forgot {
        db.committed(&crate::derived::Touched::everything())?;
    }
    let states = load_tracked_paths(db.conn, found.iter().map(|(_, p)| p))?
        .into_iter()
        .map(|t| {
            (
                t.path,
                FileState {
                    file_id: t.file_id,
                    offset: t.offset,
                },
            )
        })
        .collect();
    let threads = default_threads();
    let stats = read_and_write(db, providers, found, seen, &states, threads)?;
    Ok(ScanStats {
        unreadable: unreadable.len(),
        ..stats
    })
}

/// Las rutas de `planned` que son archivos. Las que no se pudieron comprobar (por un error que no
/// dice que no existen) van a `unreadable`: no se sabe si siguen, así que no se dan de baja.
fn existing(
    planned: Vec<(usize, PathBuf)>,
    probe: &dyn Fn(&Path) -> std::io::Result<bool>,
    unreadable: &mut Vec<PathBuf>,
) -> Vec<(usize, PathBuf)> {
    planned
        .into_iter()
        .filter(|(_, path)| match probe(path) {
            Ok(file) => file,
            Err(e) if is_missing(&e) => false,
            Err(_) => {
                unreadable.push(path.clone());
                false
            }
        })
        .collect()
}

/// ¿Dice el error que la ruta no existe (o que no es carpeta una de sus partes)?
fn is_missing(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    )
}

/// Cada ruta con el primer proveedor que la reconoce bajo una de sus raíces, en el orden del
/// escaneo completo (proveedor, raíz, ruta); las que ninguno reconoce se descartan.
fn plan_paths<'a>(
    providers: &[Box<dyn Provider>],
    roots: &[Vec<PathBuf>],
    paths: impl IntoIterator<Item = &'a PathBuf>,
) -> Vec<(usize, PathBuf)> {
    let mut planned: Vec<(usize, usize, PathBuf)> = paths
        .into_iter()
        .filter_map(|path| {
            providers.iter().enumerate().find_map(|(i, p)| {
                let r = roots[i].iter().position(|root| path.starts_with(root))?;
                p.matches(path).then(|| (i, r, path.clone()))
            })
        })
        .collect();
    planned.sort();
    planned.dedup();
    planned.into_iter().map(|(i, _, path)| (i, path)).collect()
}

/// Lo que se ve de un archivo antes de leerlo.
enum Seen {
    /// Log: identidad, tamaño y fecha.
    Log(String, i64, i64),
    /// Base SQLite: sesiones presentes y marca más reciente.
    Db(DbInventory),
}

/// Lo que se ve de cada archivo, una sola vez: lo usan la limpieza y el plan. `None` si no se pudo
/// consultar (la lectura dirá el error).
fn identities(providers: &[Box<dyn Provider>], found: &[(usize, PathBuf)]) -> Vec<Option<Seen>> {
    found
        .iter()
        .map(|(i, path)| match providers[*i].source() {
            Source::Jsonl => fs::metadata(path)
                .ok()
                .map(|m| Seen::Log(file_identity(&m), m.len() as i64, mtime_ms(&m))),
            Source::Sqlite => providers[*i]
                .db_inventory(path)
                .ok()
                .flatten()
                .map(Seen::Db),
        })
        .collect()
}

fn path_index(found: &[(usize, PathBuf)]) -> HashMap<&std::ffi::OsStr, usize> {
    found
        .iter()
        .enumerate()
        .map(|(k, (_, path))| (path.as_os_str(), k))
        .collect()
}

/// Proyectos creados por un `cwd` pasajero (versiones anteriores) que ninguna sesión usa.
fn forget_unused_projects(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM projects WHERE id NOT IN (SELECT project_id FROM sessions WHERE project_id IS NOT NULL)", [])?;
    Ok(())
}

/// Lee los archivos con cambios con varios hilos y los escribe en el orden de `found`, por lotes.
fn read_and_write(
    db: &mut Sink,
    providers: &[Box<dyn Provider>],
    found: Vec<(usize, PathBuf)>,
    seen: Vec<Option<Seen>>,
    states: &HashMap<String, FileState>,
    threads: usize,
) -> Result<ScanStats> {
    let mut stats = ScanStats::default();
    let mut jobs = Vec::new();
    for ((i, path), seen) in found.into_iter().zip(seen) {
        // Los archivos sin cambios se descartan aquí, sin abrirlos ni ocupar un lector.
        if is_unchanged(seen.as_ref(), states.get(path.to_string_lossy().as_ref())) {
            stats.file_read(providers[i].id());
        } else {
            jobs.push(Job { provider: i, path });
        }
    }
    let threads = threads.clamp(1, jobs.len().max(1));
    let window = Window::new(WINDOW_PER_THREAD * threads);
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| -> Result<()> {
        let (tx, rx) = mpsc::sync_channel::<(usize, ReadResult)>(window.size);
        let dispatch = tracing::dispatcher::get_default(|d| d.clone());
        let parent = tracing::Span::current();
        for _ in 0..threads {
            let tx = tx.clone();
            let (dispatch, parent) = (dispatch.clone(), parent.clone());
            let (jobs, states, window, next) = (&jobs, states, &window, &next);
            scope.spawn(move || {
                tracing::dispatcher::with_default(&dispatch, || {
                    let _span = parent.entered();
                    read_jobs(providers, jobs, states, window, next, &tx);
                })
            });
        }
        drop(tx);
        let written = write_in_order(db, providers, &jobs, rx, &window, &mut stats);
        window.close();
        written
    })?;
    let span = tracing::Span::current();
    span.record("files", stats.files);
    span.record("lines", stats.lines);
    span.record("records", stats.records);
    span.record("errors", stats.errors);
    Ok(stats)
}

/// Cuántos archivos ha recogido ya el escritor: un lector no empieza el archivo `i` hasta que
/// `i < recogidos + size`. El siguiente que espera el escritor siempre cabe, así que no hay
/// interbloqueo, y la memoria en vuelo queda acotada.
struct Window {
    size: usize,
    taken: Mutex<(usize, bool)>,
    moved: Condvar,
}

impl Window {
    fn new(size: usize) -> Self {
        Self {
            size,
            taken: Mutex::new((0, false)),
            moved: Condvar::new(),
        }
    }

    /// Espera a que el archivo `i` quepa en la ventana; `false` si el escaneo terminó antes.
    fn wait_for(&self, i: usize) -> bool {
        let mut state = self.taken.lock().unwrap_or_else(|e| e.into_inner());
        while i >= state.0 + self.size && !state.1 {
            state = self.moved.wait(state).unwrap_or_else(|e| e.into_inner());
        }
        !state.1
    }

    fn advance(&self, taken: usize) {
        self.taken.lock().unwrap_or_else(|e| e.into_inner()).0 = taken;
        self.moved.notify_all();
    }

    fn close(&self) {
        self.taken.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
        self.moved.notify_all();
    }
}

fn read_jobs(
    providers: &[Box<dyn Provider>],
    jobs: &[Job],
    states: &HashMap<String, FileState>,
    window: &Window,
    next: &AtomicUsize,
    tx: &mpsc::SyncSender<(usize, ReadResult)>,
) {
    loop {
        let i = next.fetch_add(1, Ordering::Relaxed);
        let Some(job) = jobs.get(i) else {
            return;
        };
        if !window.wait_for(i) {
            return;
        }
        let prev = states.get(job.path.to_string_lossy().as_ref());
        let read = read_file(providers[job.provider].as_ref(), &job.path, prev);
        if tx.send((i, read)).is_err() {
            return;
        }
    }
}

/// Recibe los archivos leídos en cualquier orden y los escribe en el orden de `jobs`, por lotes.
fn write_in_order(
    db: &mut Sink,
    providers: &[Box<dyn Provider>],
    jobs: &[Job],
    rx: mpsc::Receiver<(usize, ReadResult)>,
    window: &Window,
    stats: &mut ScanStats,
) -> Result<()> {
    let mut pending: BTreeMap<usize, ReadResult> = BTreeMap::new();
    let mut batch: Vec<(usize, ParsedFile)> = Vec::new();
    let mut batch_records = 0;
    let mut batch_started = std::time::Instant::now();
    let mut taken = 0;
    while taken < jobs.len() {
        let Some(read) = pending.remove(&taken) else {
            let received = match rx.try_recv() {
                Ok(r) => r,
                Err(_) => {
                    // Nada listo: se escribe lo acumulado antes de esperar al siguiente archivo.
                    write_batch(db, providers, jobs, &mut batch, stats)?;
                    batch_records = 0;
                    loop {
                        match rx.recv_timeout(WAIT_SLICE) {
                            Ok(r) => break r,
                            Err(mpsc::RecvTimeoutError::Timeout) => db.waiting()?,
                            Err(mpsc::RecvTimeoutError::Disconnected) => {
                                return Err(anyhow!("los lectores terminaron antes de tiempo"))
                            }
                        }
                    }
                }
            };
            pending.insert(received.0, received.1);
            continue;
        };
        let i = taken;
        taken += 1;
        window.advance(taken);
        let provider = providers[jobs[i].provider].as_ref();
        match read {
            Ok(None) => stats.file_read(provider.id()),
            Ok(Some(parsed)) => {
                if batch.is_empty() {
                    batch_started = std::time::Instant::now();
                }
                batch_records += parsed.records.len();
                batch.push((i, parsed));
                if batch_full(batch_records, batch_started.elapsed()) {
                    write_batch(db, providers, jobs, &mut batch, stats)?;
                    batch_records = 0;
                }
            }
            Err(e) => read_error(provider, &jobs[i].path, &e, stats),
        }
    }
    write_batch(db, providers, jobs, &mut batch, stats)
}

fn read_error(provider: &dyn Provider, path: &Path, e: &anyhow::Error, stats: &mut ScanStats) {
    stats.file_failed(provider.id(), e);
    tracing::warn!(ruta = %path.display(), "agentboard: error leyendo {}: {e:#}", path.display());
}

/// Una transacción por lote y un `SAVEPOINT` por archivo: un fallo deshace solo ese archivo. El
/// lote también es un `SAVEPOINT` (no `BEGIN`): así anida dentro de una transacción del llamador.
fn write_batch(
    db: &mut Sink,
    providers: &[Box<dyn Provider>],
    jobs: &[Job],
    batch: &mut Vec<(usize, ParsedFile)>,
    stats: &mut ScanStats,
) -> Result<()> {
    if batch.is_empty() {
        return Ok(());
    }
    let touched = {
        let mut tx = db.conn.savepoint()?;
        let ctx = WriteContext::load(&tx)?;
        for (i, parsed) in batch.drain(..) {
            let job = &jobs[i];
            let provider = providers[job.provider].as_ref();
            let sp = tx.savepoint()?;
            match write_file(&sp, provider, &parsed, &ctx) {
                Ok(r) => {
                    sp.commit()?;
                    stats.file_read(provider.id());
                    stats.lines += r.lines;
                    stats.records += r.records;
                }
                Err(e) => {
                    drop(sp);
                    read_error(provider, &job.path, &e, stats);
                }
            }
        }
        let touched = crate::derived::refresh(&tx)?;
        tx.commit()?;
        touched
    };
    db.committed(&touched)
}

/// Qué es una entrada de carpeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Dir,
    File,
    Other,
}

/// Lo que da listar una carpeta: la carpeta entera puede fallar, o solo alguna entrada.
type Entries = std::io::Result<Vec<std::io::Result<(PathBuf, Kind)>>>;

/// Archivos encontrados y carpetas que no se pudieron leer enteras.
#[derive(Debug, Default, PartialEq)]
struct Walk {
    files: Vec<PathBuf>,
    unreadable: Vec<PathBuf>,
}

/// ¿Es `path` un archivo (siguiendo enlaces)? `Err` si no se pudo comprobar o no existe.
fn is_file(path: &Path) -> std::io::Result<bool> {
    fs::metadata(path).map(|m| m.is_file())
}

/// Lista `dir` en el sistema de archivos, sin seguir enlaces.
fn list_dir(dir: &Path) -> Entries {
    Ok(fs::read_dir(dir)?
        .map(|e| {
            let e = e?;
            let t = e.file_type()?;
            let kind = if t.is_dir() {
                Kind::Dir
            } else if t.is_file() {
                Kind::File
            } else {
                Kind::Other
            };
            Ok((e.path(), kind))
        })
        .collect())
}

/// Archivos bajo `root`, recursivo, sin seguir enlaces.
pub fn walk(root: &Path) -> Vec<PathBuf> {
    walk_with(root, &list_dir).files
}

/// Recorre `root` listando con `list`.
#[tracing::instrument(name = "walk", level = "debug", skip_all, fields(raiz = %root.display(), files = Empty))]
fn walk_with(root: &Path, list: &dyn Fn(&Path) -> Entries) -> Walk {
    let mut out = Walk::default();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match list(&dir) {
            Ok(entries) => entries,
            // Lo que no existe (o no es carpeta) no tiene archivos que conservar.
            Err(e) if is_missing(&e) => continue,
            Err(_) => {
                out.unreadable.push(dir);
                continue;
            }
        };
        let mut complete = true;
        for entry in entries {
            match entry {
                Ok((path, Kind::Dir)) => stack.push(path),
                Ok((path, Kind::File)) => out.files.push(path),
                Ok((_, Kind::Other)) => {}
                Err(_) => complete = false,
            }
        }
        if !complete {
            out.unreadable.push(dir);
        }
    }
    out.files.sort();
    out.unreadable.sort();
    tracing::Span::current().record("files", out.files.len());
    out
}

#[cfg(unix)]
fn file_identity(meta: &fs::Metadata) -> String {
    use std::os::unix::fs::MetadataExt;
    format!("{}:{}", meta.dev(), meta.ino())
}

#[cfg(not(unix))]
fn file_identity(_meta: &fs::Metadata) -> String {
    // Sin identidad estable en std: la sustitución la delatan el tamaño y la huella del contenido.
    String::new()
}

fn mtime_ms(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Lo guardado de un archivo en la pasada anterior.
#[derive(Debug, Clone, PartialEq)]
pub struct FileState {
    pub file_id: String,
    pub offset: i64,
}

const SELECT_FILE_STATES: &str = "SELECT path, file_id, offset FROM file_state";

/// Un archivo de `file_state`.
struct Tracked {
    id: i64,
    path: String,
    agent: String,
    file_id: String,
    offset: i64,
    mtime: i64,
    fingerprint: Option<Vec<u8>>,
}

const SELECT_TRACKED: &str =
    "SELECT id, path, agent_id, file_id, offset, mtime, fingerprint FROM file_state";

fn tracked_row(r: &rusqlite::Row) -> rusqlite::Result<Tracked> {
    Ok(Tracked {
        id: r.get(0)?,
        path: r.get(1)?,
        agent: r.get(2)?,
        file_id: r.get(3)?,
        offset: r.get(4)?,
        mtime: r.get(5)?,
        fingerprint: r.get(6)?,
    })
}

/// Los archivos de `file_state` con esas rutas.
fn load_tracked_paths<'a>(
    conn: &Connection,
    paths: impl IntoIterator<Item = &'a PathBuf>,
) -> Result<Vec<Tracked>> {
    let mut stmt = conn.prepare_cached(&format!("{SELECT_TRACKED} WHERE path = ?1"))?;
    let mut out = Vec::new();
    for path in paths {
        let row = stmt
            .query_row([path.to_string_lossy()], tracked_row)
            .optional()?;
        out.extend(row);
    }
    Ok(out)
}

fn load_tracked(conn: &Connection) -> Result<Vec<Tracked>> {
    let mut stmt = conn.prepare_cached(SELECT_TRACKED)?;
    let rows = stmt.query_map([], tracked_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Archivos leídos antes que ya no están, o que se sustituyeron (otra identidad) o encogieron:
/// sus datos se retiran y las sesiones a las que aportaban se rehacen leyendo de cero sus otros
/// archivos, para que la caché diga lo mismo que leer los logs presentes desde cero (D10). Solo
/// mira los archivos de los proveedores de este escaneo, y no da por desaparecidos los que están
/// bajo `unreadable`. Con `Retention::KeepHistory` no retira nada (ver `keep_stale_files`). Si
/// cambió algo, devuelve las rutas de los archivos relacionados que se releerán desde el principio.
fn forget_stale_files(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    seen: &[Option<Seen>],
    index: &HashMap<&std::ffi::OsStr, usize>,
    unreadable: &[PathBuf],
    tracked: &[Tracked],
    retention: Retention,
) -> Result<Option<Vec<String>>> {
    let agents: Vec<&str> = providers.iter().map(|p| p.id()).collect();
    let (mut gone, mut changed) = (Vec::new(), Vec::new());
    for t in tracked {
        if !agents.contains(&t.agent.as_str()) {
            continue;
        }
        let replaced = match index.get(std::ffi::OsStr::new(&t.path)) {
            // Bajo una carpeta que no se pudo leer no se sabe si sigue: se conserva.
            None if unreadable.iter().any(|d| Path::new(&t.path).starts_with(d)) => false,
            None => {
                gone.push(t.id);
                false
            }
            Some(k) => match &seen[*k] {
                Some(Seen::Log(identity, len, mtime)) => {
                    (!t.file_id.is_empty() && *identity != t.file_id)
                        || *len < t.offset
                        || ((*len != t.offset || *mtime != t.mtime) && !same_content(t))
                }
                // Base restaurada (el cursor va por delante de todo lo que hay) o con sesiones
                // borradas: se relee de cero.
                Some(Seen::Db(inventory)) => {
                    inventory.newest < t.offset || lost_sessions(conn, t.id, inventory)?
                }
                None => false,
            },
        };
        if replaced {
            changed.push(t.id);
        }
    }
    if gone.is_empty() && changed.is_empty() {
        return Ok(None);
    }
    if retention == Retention::KeepHistory {
        keep_stale_files(conn, &gone, &changed)?;
        return Ok(Some(Vec::new()));
    }
    let tx = conn.savepoint()?;
    tx.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS stale_files (id INTEGER PRIMARY KEY);
         CREATE TEMP TABLE IF NOT EXISTS stale_sessions (id TEXT PRIMARY KEY);
         DELETE FROM stale_files; DELETE FROM stale_sessions;",
    )?;
    for id in gone.iter().chain(&changed) {
        tx.execute("INSERT OR IGNORE INTO stale_files VALUES (?1)", [id])?;
    }
    tx.execute_batch(
        "INSERT INTO stale_sessions
           SELECT DISTINCT session_id FROM session_files WHERE file IN (SELECT id FROM stale_files);",
    )?;
    let related: Vec<String> = tx
        .prepare(
            "SELECT path FROM file_state
             WHERE id IN (SELECT file FROM session_files
                          WHERE session_id IN (SELECT id FROM stale_sessions))
               AND id NOT IN (SELECT id FROM stale_files)",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute_batch(
        "-- Los demás archivos de esas sesiones se releen enteros.
         UPDATE file_state SET offset = 0, file_id = '', fingerprint = NULL
           WHERE id IN (SELECT file FROM session_files
                        WHERE session_id IN (SELECT id FROM stale_sessions))
              OR id IN (SELECT id FROM stale_files);
         DELETE FROM calls WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM tool_calls WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM turns WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM events WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM daily_stats WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM tool_stats WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM session_files WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM sessions WHERE id IN (SELECT id FROM stale_sessions);",
    )?;
    for id in &gone {
        tx.execute("DELETE FROM file_state WHERE id = ?1", [id])?;
    }
    tx.execute_batch("DELETE FROM stale_files; DELETE FROM stale_sessions;")?;
    crate::derived::refresh(&tx)?;
    tx.commit()?;
    tracing::debug!(
        desaparecidos = gone.len(),
        cambiados = changed.len(),
        "agentboard: datos de logs retirados de la caché"
    );
    Ok(Some(related))
}

/// «Conservar el historial»: lo leído de archivos desaparecidos o sustituidos se queda como
/// histórico. Se desvinculan de sus sesiones (que así no se rehacen por ellos más adelante); los
/// desaparecidos dejan de rastrearse y los sustituidos o encogidos se releen de cero: lo nuevo se
/// suma por id, sin duplicar lo que ya estaba.
fn keep_stale_files(conn: &mut Connection, gone: &[i64], changed: &[i64]) -> Result<()> {
    let tx = conn.savepoint()?;
    for id in gone.iter().chain(changed) {
        tx.execute("DELETE FROM session_files WHERE file = ?1", [id])?;
    }
    for id in gone {
        tx.execute("DELETE FROM file_state WHERE id = ?1", [id])?;
    }
    for id in changed {
        tx.execute(
            "UPDATE file_state SET offset = 0, file_id = '', fingerprint = NULL WHERE id = ?1",
            [id],
        )?;
    }
    tx.commit()?;
    tracing::debug!(
        desaparecidos = gone.len(),
        cambiados = changed.len(),
        "agentboard: archivos de logs desvinculados; sus datos se conservan"
    );
    Ok(())
}

/// ¿Aportó el archivo `file` alguna sesión que ya no está en su base?
fn lost_sessions(conn: &Connection, file: i64, inventory: &DbInventory) -> Result<bool> {
    let mut stmt = conn.prepare_cached("SELECT session_id FROM session_files WHERE file = ?1")?;
    let mut rows = stmt.query([file])?;
    while let Some(row) = rows.next()? {
        if !inventory.sessions.contains(&row.get::<_, String>(0)?) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// ¿Sigue el archivo empezando por lo que se leyó? Sin huella, o si no se puede leer, no se da por
/// sustituido: la lectura dirá el error.
fn same_content(t: &Tracked) -> bool {
    t.fingerprint.as_ref().is_none_or(|known| {
        fingerprint(Path::new(&t.path), t.offset).map_or(true, |now| now == *known)
    })
}

/// Bytes del principio y del final de lo leído de un log que forman su huella.
const FINGERPRINT_BYTES: u64 = 256;

/// Primeros y últimos `FINGERPRINT_BYTES` antes de `offset` (menos si el archivo es más corto).
fn fingerprint(path: &Path, offset: i64) -> std::io::Result<Vec<u8>> {
    let end = offset.max(0) as u64;
    let head = end.min(FINGERPRINT_BYTES);
    let tail = end.saturating_sub(FINGERPRINT_BYTES).max(head);
    let mut file = File::open(path)?;
    let mut out = Vec::new();
    file.by_ref().take(head).read_to_end(&mut out)?;
    file.seek(SeekFrom::Start(tail))?;
    file.take(end - tail).read_to_end(&mut out)?;
    Ok(out)
}

const SELECT_FILE_STATE: &str = "SELECT file_id, offset FROM file_state WHERE path = ?1";

/// Estado de todos los archivos leídos, en una sola consulta.
pub fn load_file_states(conn: &Connection) -> Result<HashMap<String, FileState>> {
    let mut stmt = conn.prepare_cached(SELECT_FILE_STATES)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            FileState {
                file_id: r.get(1)?,
                offset: r.get(2)?,
            },
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Misma identidad y nada tras el offset guardado. Si no se puede consultar, no se da por
/// igual: la lectura dirá el error.
fn is_unchanged(seen: Option<&Seen>, prev: Option<&FileState>) -> bool {
    match (seen, prev) {
        (Some(Seen::Log(identity, len, _)), Some(prev)) => {
            *identity == prev.file_id && *len == prev.offset
        }
        _ => false,
    }
}

/// Lo nuevo de un archivo, ya parseado y listo para escribir.
#[derive(Debug, Default)]
pub struct ParsedFile {
    key: String,
    /// `None` en las bases SQLite (su identidad no se guarda).
    file_id: Option<String>,
    /// Huella de lo leído; `None` en documentos completos y bases SQLite, que no siguen a medias.
    fingerprint: Option<Vec<u8>>,
    size: i64,
    offset: i64,
    mtime: i64,
    records: Vec<Record>,
    lines: usize,
    bad_lines: usize,
}

/// Lee y parsea lo nuevo de `path` desde su estado anterior. `None` si no cambió (sin abrirlo).
#[tracing::instrument(name = "ingest_file", level = "debug", skip_all, fields(ruta = %path.display(), bytes = Empty, lines = Empty, records = Empty))]
pub fn read_file(
    provider: &dyn Provider,
    path: &Path,
    prev: Option<&FileState>,
) -> Result<Option<ParsedFile>> {
    let parsed = if provider.source() == Source::Sqlite {
        read_db(provider, path, prev)?
    } else {
        match read_jsonl(provider, path, prev)? {
            Some(p) => p,
            None => return Ok(None),
        }
    };
    let span = tracing::Span::current();
    span.record("lines", parsed.lines);
    span.record("records", parsed.records.len());
    Ok(Some(parsed))
}

fn read_jsonl(
    provider: &dyn Provider,
    path: &Path,
    prev: Option<&FileState>,
) -> Result<Option<ParsedFile>> {
    let meta = fs::metadata(path)?;
    let size = meta.len() as i64;
    let file_id = file_identity(&meta);
    let same_file = |s: &FileState| s.file_id == file_id && size >= s.offset;
    if prev.is_some_and(|s| s.file_id == file_id && s.offset == size) {
        return Ok(None);
    }
    // Un documento completo (no JSONL) se relee entero cada vez que cambia.
    let whole = provider.whole_file(path);
    let start = match prev {
        // A mitad de archivo solo si el proveedor conserva su estado; si no, se relee entero
        // (idempotente: llamadas, herramientas, turnos y eventos tienen id propio).
        Some(s) if !whole && same_file(s) && provider.knows(path) => s.offset,
        _ => 0,
    };
    if start == 0 {
        provider.reset(path);
    }

    let mut parsed = ParsedFile {
        key: path.to_string_lossy().to_string(),
        file_id: Some(file_id),
        size,
        mtime: mtime_ms(&meta),
        ..Default::default()
    };
    let feed = |line: &str, parsed: &mut ParsedFile| {
        parsed.lines += 1;
        match provider.parse_line(path, line) {
            Ok(records) => parsed.records.extend(records),
            Err(_) => parsed.bad_lines += 1,
        }
    };
    let mut reader = BufReader::with_capacity(READ_BUFFER, File::open(path)?);
    reader.seek(SeekFrom::Start(start as u64))?;
    let bytes;
    if whole {
        // Documento completo: todo el archivo es un único registro (aunque tenga saltos y no
        // acabe en salto de línea).
        let mut buf = Vec::new();
        bytes = reader.read_to_end(&mut buf)?;
        let text = String::from_utf8_lossy(&buf);
        let text = text.trim();
        if !text.is_empty() {
            feed(text, &mut parsed);
        }
        // Un documento que aún no parsea (escritura a medias) se reintenta desde 0.
        parsed.offset = if parsed.bad_lines > 0 {
            0
        } else {
            bytes as i64
        };
    } else {
        // Solo líneas completas; lo que quede tras el último \n espera a la siguiente pasada.
        let mut line = Vec::new();
        let mut consumed = 0;
        let mut read = 0;
        loop {
            line.clear();
            let n = reader.read_until(b'\n', &mut line)?;
            read += n;
            if n == 0 || line.last() != Some(&b'\n') {
                break;
            }
            consumed += n;
            let text = String::from_utf8_lossy(&line[..n - 1]);
            let text = text.trim();
            if !text.is_empty() {
                feed(text, &mut parsed);
            }
        }
        bytes = read;
        parsed.offset = start + consumed as i64;
        parsed.fingerprint = Some(fingerprint(path, parsed.offset)?);
    }
    tracing::Span::current().record("bytes", bytes);
    Ok(Some(parsed))
}

/// Base SQLite de un agente: el "offset" de `file_state` es el cursor de `time_updated`.
fn read_db(provider: &dyn Provider, path: &Path, prev: Option<&FileState>) -> Result<ParsedFile> {
    let meta = fs::metadata(path)?;
    let (records, cursor) = provider.read_db(path, prev.map_or(0, |s| s.offset))?;
    Ok(ParsedFile {
        key: path.to_string_lossy().to_string(),
        file_id: None,
        fingerprint: None,
        size: meta.len() as i64,
        offset: cursor,
        mtime: mtime_ms(&meta),
        lines: records.len(),
        records,
        bad_lines: 0,
    })
}

/// Lo que el escritor necesita de la base para calcular columnas derivadas sin consultarla en cada
/// registro: los precios, el catálogo vigente y la zona de la caché. Se carga una vez por lote.
pub struct WriteContext {
    prices: RefCell<PriceBook>,
    catalog: Arc<Catalog>,
    /// Modelos que no resuelven en el catálogo: no se repite la cascada en el lote.
    unpriced: RefCell<HashSet<String>>,
    zone: chrono_tz::Tz,
}

impl WriteContext {
    pub fn load(conn: &Connection) -> Result<Self> {
        Self::with_catalog(conn, crate::pricing::source::current().catalog.clone())
    }

    pub fn with_catalog(conn: &Connection, catalog: Arc<Catalog>) -> Result<Self> {
        Ok(Self {
            prices: RefCell::new(PriceBook::load(conn)?),
            catalog,
            unpriced: RefCell::default(),
            zone: crate::db::cache_zone(conn)?,
        })
    }

    /// Coste de una llamada; si su modelo aún no tiene precio materializado, lo resuelve con el
    /// catálogo y lo guarda en `prices` dentro de la transacción del lote.
    fn cost(&self, conn: &Connection, c: &CallRec) -> Result<CallCost> {
        let known = self.prices.borrow().contains(&c.model);
        if !known && !self.unpriced.borrow().contains(&c.model) {
            match crate::pricing::materialize_price(conn, &c.model, &self.catalog)? {
                Some(price) => self.prices.borrow_mut().insert(c.model.clone(), price),
                None => {
                    self.unpriced.borrow_mut().insert(c.model.clone());
                }
            }
        }
        Ok(self.prices.borrow().cost(c))
    }

    #[cfg(test)]
    fn is_unpriced(&self, model: &str) -> bool {
        self.unpriced.borrow().contains(model)
    }
}

/// Escribe un archivo parseado y su nuevo estado (dentro de la transacción del llamador).
#[tracing::instrument(name = "ingest.tx", level = "debug", skip_all, fields(records = Empty))]
pub fn write_file(
    conn: &Connection,
    provider: &dyn Provider,
    parsed: &ParsedFile,
    ctx: &WriteContext,
) -> Result<FileResult> {
    ensure_agent(conn, provider)?;
    let mut result = FileResult {
        lines: parsed.lines,
        bad_lines: parsed.bad_lines,
        ..Default::default()
    };
    // El estado del archivo va primero (en la misma transacción): su id enlaza sesiones y archivo.
    let now = now_ms();
    let file: i64 = match &parsed.file_id {
        Some(file_id) => conn.prepare_cached(UPSERT_FILE_STATE)?.query_row(
            params![
                parsed.key,
                provider.id(),
                file_id,
                parsed.size,
                parsed.offset,
                parsed.mtime,
                now,
                parsed.fingerprint
            ],
            |r| r.get(0),
        )?,
        None => conn.prepare_cached(UPSERT_DB_STATE)?.query_row(
            params![
                parsed.key,
                provider.id(),
                parsed.size,
                parsed.offset,
                parsed.mtime,
                now
            ],
            |r| r.get(0),
        )?,
    };
    let mut w = Writer::new(conn, provider.id(), ctx, file);
    for rec in &parsed.records {
        if let Some(id) = w.apply(rec)? {
            result.new_tool_calls.push(id);
        }
        result.records += 1;
    }
    w.finish()?;
    w.backfill_turns()?;
    tracing::Span::current().record("records", result.records);
    Ok(result)
}

/// Lee lo nuevo de un archivo y lo guarda en una transacción.
pub fn ingest_file(
    conn: &mut Connection,
    provider: &dyn Provider,
    path: &Path,
) -> Result<FileResult> {
    let prev = conn
        .prepare_cached(SELECT_FILE_STATE)?
        .query_row([path.to_string_lossy()], |r| {
            Ok(FileState {
                file_id: r.get(0)?,
                offset: r.get(1)?,
            })
        })
        .optional()?;
    let Some(parsed) = read_file(provider, path, prev.as_ref())? else {
        return Ok(FileResult::default());
    };
    let tx = conn.savepoint()?;
    let result = write_file(&tx, provider, &parsed, &WriteContext::load(&tx)?)?;
    crate::derived::refresh(&tx)?;
    tx.commit()?;
    Ok(result)
}

const READ_BUFFER: usize = 64 * 1024;

const UPSERT_FILE_STATE: &str =
    "INSERT INTO file_state (path, agent_id, file_id, size, offset, mtime, last_scan, fingerprint)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
     ON CONFLICT(path) DO UPDATE SET file_id = excluded.file_id, size = excluded.size,
       offset = excluded.offset, mtime = excluded.mtime, last_scan = excluded.last_scan,
       fingerprint = excluded.fingerprint
     RETURNING id";

const UPSERT_DB_STATE: &str =
    "INSERT INTO file_state (path, agent_id, file_id, size, offset, mtime, last_scan)
     VALUES (?1, ?2, 'sqlite', ?3, ?4, ?5, ?6)
     ON CONFLICT(path) DO UPDATE SET size = excluded.size, offset = excluded.offset,
       mtime = excluded.mtime, last_scan = excluded.last_scan
     RETURNING id";

const INSERT_PROJECT: &str =
    "INSERT INTO projects (name, cwd, repo_root) VALUES (?1, ?2, ?3) ON CONFLICT(cwd) DO NOTHING";

const SELECT_PROJECT: &str = "SELECT id FROM projects WHERE cwd = ?1";

const BACKFILL_CALLS: &str =
    "UPDATE calls SET turn_id = (SELECT id FROM turns t WHERE t.session_id = calls.session_id
       AND t.ts <= calls.ts ORDER BY t.ts DESC LIMIT 1)
     WHERE session_id = ?1 AND turn_id IS NULL AND ts >= ?2";

const BACKFILL_TOOL_CALLS: &str = "UPDATE tool_calls SET turn_id = (SELECT id FROM turns t WHERE t.session_id = tool_calls.session_id
       AND t.ts <= tool_calls.ts ORDER BY t.ts DESC LIMIT 1)
     WHERE session_id = ?1 AND turn_id IS NULL AND ts >= ?2";

const UPSERT_SESSION: &str =
    "INSERT INTO sessions (id, agent_id, project_id, git_branch, started_at, ended_at, is_subagent)
     VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)
     ON CONFLICT(id) DO UPDATE SET
       started_at = MIN(started_at, excluded.started_at),
       ended_at   = MAX(ended_at, excluded.ended_at),
       git_branch = COALESCE(excluded.git_branch, git_branch),
       project_id = COALESCE(project_id, excluded.project_id),
       is_subagent = MAX(is_subagent, excluded.is_subagent)";

/// Lo acumulado de los registros siguientes de una sesión en el mismo archivo (Claude Code
/// emite un registro de sesión por línea): se escribe con un único `UPSERT` al terminar.
const MERGE_SESSION: &str =
    "INSERT INTO sessions (id, agent_id, project_id, git_branch, started_at, ended_at, is_subagent)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
     ON CONFLICT(id) DO UPDATE SET
       started_at = MIN(started_at, excluded.started_at),
       ended_at   = MAX(ended_at, excluded.ended_at),
       git_branch = COALESCE(excluded.git_branch, git_branch),
       project_id = COALESCE(project_id, excluded.project_id),
       is_subagent = MAX(is_subagent, excluded.is_subagent)";

/// Inserta una llamada nueva con su coste ya calculado por `PriceBook` (sin disparadores de
/// inserción en `calls`: cada inserción es una sola escritura, sin subdiario de sentencia).
const INSERT_CALL: &str = "INSERT OR IGNORE INTO calls (message_id, session_id, ts, model, input_tokens, output_tokens,
        cache_read, cache_write, cache_write_1h, reasoning_tokens, activity, is_sidechain, agent_id, cost_reported, turn_id,
        has_price, cost_usd, cache_savings_usd, day)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, (SELECT id FROM turns
       WHERE session_id = ?2 AND ts <= ?3 ORDER BY ts DESC LIMIT 1), ?15, ?16, ?17, ?18)";

/// Una llamada ya guardada que vuelve a llegar (Claude Code repite el mensaje en cada bloque):
/// se combina como lo haría un `UPSERT`, pero solo se escribe si algo cambia.
const UPDATE_CALL: &str = "UPDATE calls SET
       ts = MIN(ts, ?3), model = ?4,
       input_tokens = ?5, output_tokens = ?6, cache_read = ?7, cache_write = ?8,
       cache_write_1h = ?9, reasoning_tokens = ?10,
       activity = COALESCE(?11, activity),
       is_sidechain = ?12, agent_id = COALESCE(?13, agent_id),
       cost_reported = COALESCE(?14, cost_reported),
       turn_id = COALESCE(turn_id, (SELECT id FROM turns WHERE session_id = ?2 AND ts <= ?3 ORDER BY ts DESC LIMIT 1))
     WHERE message_id = ?1 AND (ts > ?3 OR model IS NOT ?4
       OR input_tokens IS NOT ?5 OR output_tokens IS NOT ?6 OR cache_read IS NOT ?7
       OR cache_write IS NOT ?8 OR cache_write_1h IS NOT ?9 OR reasoning_tokens IS NOT ?10
       OR (?11 IS NOT NULL AND activity IS NOT ?11) OR is_sidechain IS NOT ?12
       OR (?13 IS NOT NULL AND agent_id IS NOT ?13) OR (?14 IS NOT NULL AND cost_reported IS NOT ?14)
       OR (turn_id IS NULL AND EXISTS (SELECT 1 FROM turns WHERE session_id = ?2 AND ts <= ?3)))";

const UPDATE_SESSION_MODEL: &str = "UPDATE sessions SET model = ?1 WHERE id = ?2";

const INSERT_TOOL_USE: &str =
    "INSERT INTO tool_calls (call_id, message_id, session_id, ts, tool, target, detail, turn_id, day)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, (SELECT id FROM turns
       WHERE session_id = ?3 AND ts <= ?4 ORDER BY ts DESC LIMIT 1), ?8)
     ON CONFLICT(call_id) DO NOTHING";

const REFRESH_TOOL_USE: &str = "UPDATE tool_calls SET detail = COALESCE(detail, ?1),
       turn_id = COALESCE(turn_id, (SELECT id FROM turns WHERE session_id = ?2 AND ts <= ?3 ORDER BY ts DESC LIMIT 1))
     WHERE call_id = ?4";

const SELECT_SESSION_EXISTS: &str = "SELECT 1 FROM sessions WHERE id = ?1";

const LINK_SESSION_FILE: &str =
    "INSERT OR IGNORE INTO session_files (session_id, file) VALUES (?1, ?2)";

/// Sesión y día de una herramienta: su resultado puede cambiar los errores de sus agregados.
const SELECT_TOOL_KEY: &str =
    "SELECT session_id, day, tool, ts, is_error FROM tool_calls WHERE call_id = ?1";

/// Lo que hace falta de una herramienta para sumar a sus agregados el cambio de su resultado.
struct ToolKey {
    session: String,
    day: Option<i64>,
    tool: String,
    ts: i64,
    is_error: bool,
}

const UPDATE_TOOL_RESULT: &str = "UPDATE tool_calls SET is_error = ?1, duration_ms = MAX(0, ?2 - ts), agent_id = COALESCE(?3, agent_id)
     WHERE call_id = ?4";

const UPSERT_TURN: &str = "INSERT INTO turns (id, session_id, ts, intent) VALUES (?1, ?2, ?3, ?4)
     ON CONFLICT(id) DO UPDATE SET ts = MIN(ts, excluded.ts), intent = COALESCE(intent, excluded.intent)
     RETURNING ts";

const INSERT_EVENT: &str =
    "INSERT OR IGNORE INTO events (session_id, ts, kind, payload_json) VALUES (?1, ?2, ?3, ?4)";

/// Aplica registros a la base dentro de una transacción.
struct Writer<'a> {
    tx: &'a Connection,
    ctx: &'a WriteContext,
    agent_id: &'static str,
    projects: HashMap<String, i64>,
    /// Sesiones ya escritas en este archivo, con lo acumulado de sus registros siguientes.
    sessions: HashMap<String, SessionAcc>,
    /// Último modelo (no de subagente) de cada sesión, para un único `UPDATE` al terminar.
    models: HashMap<String, String>,
    /// Por sesión, el `ts` mínimo de los turnos aplicados: solo las filas sin turno desde ahí
    /// pueden ganar uno.
    new_turns: HashMap<String, i64>,
    /// Llamadas ya escritas en este archivo con sus últimos valores: Claude Code repite el mismo
    /// mensaje en una línea por bloque de contenido y las repeticiones iguales no se reescriben
    /// (un turno que llegue entre medias lo asigna `backfill_turns` al terminar el archivo).
    calls_seen: HashMap<String, CallRec>,
    /// Lo insertado en este archivo, sumado por clave de agregado (no hay disparadores de
    /// inserción; ver `derived::Deltas`).
    deltas: crate::derived::Deltas,
    /// Clave de agregado y `is_error` de las herramientas vistas en este archivo, para aplicar el
    /// cambio de errores de su resultado sin buscarlas en la base.
    tool_keys: HashMap<String, ToolKey>,
    /// Sesiones que existen: escritas en este archivo o comprobadas una vez en la base. El
    /// escritor rechaza él los registros de una sesión inexistente, con o sin claves foráneas.
    known_sessions: HashSet<String>,
    /// Id de este archivo en `file_state` y sesiones ya enlazadas a él en `session_files`.
    file: i64,
    linked: HashSet<String>,
}

impl<'a> Writer<'a> {
    fn new(tx: &'a Connection, agent_id: &'static str, ctx: &'a WriteContext, file: i64) -> Self {
        Self {
            tx,
            ctx,
            agent_id,
            projects: HashMap::new(),
            sessions: HashMap::new(),
            models: HashMap::new(),
            new_turns: HashMap::new(),
            calls_seen: HashMap::new(),
            deltas: crate::derived::Deltas::default(),
            tool_keys: HashMap::new(),
            known_sessions: HashSet::new(),
            file,
            linked: HashSet::new(),
        }
    }

    fn run(&self, sql: &str, params: impl rusqlite::Params) -> Result<usize> {
        Ok(self.tx.prepare_cached(sql)?.execute(params)?)
    }

    fn project_id(&mut self, cwd: &str) -> Result<i64> {
        if let Some(id) = self.projects.get(cwd) {
            return Ok(*id);
        }
        let key = project_path::key(cwd);
        let known = self
            .tx
            .prepare_cached(SELECT_PROJECT)?
            .query_row([&key], |r| r.get(0))
            .optional()?;
        let id = match known {
            Some(id) => id,
            None => {
                let (_, root) = project_of(&project_path::normalize(cwd));
                let root = self.known_root(&root)?.unwrap_or(root);
                let (name, repo_root) = project_of(&root);
                self.run(INSERT_PROJECT, params![name, key, repo_root])?;
                self.tx
                    .prepare_cached(SELECT_PROJECT)?
                    .query_row([&key], |r| r.get(0))?
            }
        };
        self.projects.insert(cwd.to_string(), id);
        Ok(id)
    }

    /// Grafía ya guardada de la misma raíz: la primera vista da nombre y ruta al proyecto.
    fn known_root(&self, root: &str) -> Result<Option<String>> {
        let key = project_path::key(root);
        let mut stmt = self
            .tx
            .prepare_cached("SELECT repo_root FROM projects ORDER BY id")?;
        let roots = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for known in roots {
            let known = known?;
            if project_path::key(&known) == key {
                return Ok(Some(known));
            }
        }
        Ok(None)
    }

    /// Escribe lo acumulado de las sesiones y su último modelo.
    fn finish(&mut self) -> Result<()> {
        for (id, acc) in self.sessions.drain().filter(|(_, acc)| acc.merged) {
            self.tx.prepare_cached(MERGE_SESSION)?.execute(params![
                id,
                self.agent_id,
                acc.project,
                acc.branch,
                acc.started,
                acc.ended,
                acc.is_subagent
            ])?;
        }
        for (id, model) in self.models.drain() {
            self.tx
                .prepare_cached(UPDATE_SESSION_MODEL)?
                .execute(params![model, id])?;
        }
        self.deltas.apply(self.tx)?;
        Ok(())
    }

    /// Asigna turno a llamadas y herramientas que llegaron antes que él (p. ej. el archivo
    /// de un subagente leído antes que el de su sesión).
    fn backfill_turns(&self) -> Result<()> {
        for (sid, since) in &self.new_turns {
            for sql in [BACKFILL_CALLS, BACKFILL_TOOL_CALLS] {
                self.run(sql, params![sid, since])?;
            }
        }
        Ok(())
    }

    /// Error si la sesión no existe: el `SAVEPOINT` del archivo se deshace, como hacían las
    /// claves foráneas.
    fn require_session(&mut self, id: &str) -> Result<()> {
        if self.known_sessions.contains(id) {
            return Ok(());
        }
        let exists = self
            .tx
            .prepare_cached(SELECT_SESSION_EXISTS)?
            .exists([id])?;
        if !exists {
            return Err(anyhow!("registro de una sesión inexistente: {id}"));
        }
        self.known_sessions.insert(id.to_string());
        Ok(())
    }

    /// Anota que este archivo aporta datos a la sesión (una vez por par).
    fn link_session(&mut self, session: &str) -> Result<()> {
        if !self.linked.contains(session) {
            self.run(LINK_SESSION_FILE, params![session, self.file])?;
            self.linked.insert(session.to_string());
        }
        Ok(())
    }

    /// Devuelve el `call_id` si se insertó una tool call nueva.
    fn apply(&mut self, rec: &Record) -> Result<Option<String>> {
        let session = match rec {
            Record::Call(c) => Some(&c.session_id),
            Record::ToolUse(t) => Some(&t.session_id),
            Record::Turn(t) => Some(&t.session_id),
            Record::Event(e) => Some(&e.session_id),
            Record::Session(_) | Record::ToolResult { .. } => None,
        };
        if let Some(session) = session {
            self.require_session(session)?;
            self.link_session(session)?;
        }
        if let Record::Session(s) = rec {
            self.link_session(&s.id)?;
        }
        match rec {
            Record::Session(s) => {
                let project = match &s.cwd {
                    Some(cwd) => Some(self.project_id(cwd)?),
                    None => None,
                };
                match self.sessions.get_mut(&s.id) {
                    Some(acc) => acc.add(s, project),
                    None => {
                        self.run(
                            UPSERT_SESSION,
                            params![
                                s.id,
                                self.agent_id,
                                project,
                                s.git_branch,
                                s.ts,
                                s.is_subagent
                            ],
                        )?;
                        self.sessions.insert(s.id.clone(), SessionAcc::new(s.ts));
                        self.known_sessions.insert(s.id.clone());
                    }
                }
            }
            Record::Call(c) => {
                let seen = self.calls_seen.get(&c.message_id);
                if seen != Some(c) {
                    let written = seen.is_some();
                    let cost = self.ctx.cost(self.tx, c)?;
                    let day = crate::tz::day_number(c.ts, &self.ctx.zone);
                    let values = params![
                        c.message_id,
                        c.session_id,
                        c.ts,
                        c.model,
                        c.input_tokens,
                        c.output_tokens,
                        c.cache_read,
                        c.cache_write,
                        c.cache_write_1h,
                        c.reasoning_tokens,
                        c.activity,
                        c.is_sidechain,
                        c.agent_id,
                        c.cost_reported,
                        cost.has_price,
                        cost.cost_usd,
                        cost.cache_savings_usd,
                        day
                    ];
                    if written || self.run(INSERT_CALL, values)? == 0 {
                        self.run(UPDATE_CALL, &values[..14])?;
                    } else {
                        self.deltas.call(&crate::derived::NewCall {
                            day,
                            session: &c.session_id,
                            model: &c.model,
                            ts: c.ts,
                            input: c.input_tokens,
                            output: c.output_tokens,
                            cache_read: c.cache_read,
                            cache_write: c.cache_write,
                            has_price: cost.has_price,
                            cost: cost.cost_usd,
                            savings: cost.cache_savings_usd,
                        });
                    }
                    self.calls_seen.insert(c.message_id.clone(), c.clone());
                }
                if !c.is_sidechain {
                    self.models.insert(c.session_id.clone(), c.model.clone());
                }
            }
            Record::ToolUse(t) => {
                let day = crate::tz::day_number(t.ts, &self.ctx.zone);
                let n = self.run(
                    INSERT_TOOL_USE,
                    params![
                        t.call_id,
                        t.message_id,
                        t.session_id,
                        t.ts,
                        t.tool,
                        t.target,
                        t.detail,
                        day
                    ],
                )?;
                if n > 0 {
                    self.deltas.tool(day, &t.session_id, &t.tool, t.ts, 1, 0);
                    self.tool_keys.insert(
                        t.call_id.clone(),
                        ToolKey {
                            session: t.session_id.clone(),
                            day: Some(day),
                            tool: t.tool.clone(),
                            ts: t.ts,
                            is_error: false,
                        },
                    );
                    return Ok(Some(t.call_id.clone()));
                }
                // Ya existía (relectura): completa las columnas añadidas después.
                self.run(
                    REFRESH_TOOL_USE,
                    params![t.detail, t.session_id, t.ts, t.call_id],
                )?;
            }
            Record::ToolResult {
                call_id,
                ts,
                is_error,
                agent_id,
            } => {
                let known = match self.tool_keys.remove(call_id) {
                    Some(key) => Some(key),
                    None => self
                        .tx
                        .prepare_cached(SELECT_TOOL_KEY)?
                        .query_row([call_id], |r| {
                            Ok(ToolKey {
                                session: r.get(0)?,
                                day: r.get(1)?,
                                tool: r.get(2)?,
                                ts: r.get(3)?,
                                is_error: r.get(4)?,
                            })
                        })
                        .optional()?,
                };
                self.run(UPDATE_TOOL_RESULT, params![is_error, ts, agent_id, call_id])?;
                if let Some(mut key) = known {
                    // Una fila aún sin día la rehace entera `derived::refresh` al dárselo.
                    if let (Some(day), true) = (key.day, key.is_error != *is_error) {
                        let errors = i64::from(*is_error) - i64::from(key.is_error);
                        self.deltas
                            .tool(day, &key.session, &key.tool, key.ts, 0, errors);
                    }
                    key.is_error = *is_error;
                    self.tool_keys.insert(call_id.clone(), key);
                }
            }
            Record::Turn(t) => {
                let ts: i64 = self
                    .tx
                    .prepare_cached(UPSERT_TURN)?
                    .query_row(params![t.id, t.session_id, t.ts, t.intent], |r| r.get(0))?;
                self.new_turns
                    .entry(t.session_id.clone())
                    .and_modify(|min| *min = (*min).min(ts))
                    .or_insert(ts);
            }
            Record::Event(e) => {
                self.run(
                    INSERT_EVENT,
                    params![e.session_id, e.ts, e.kind, e.payload_json],
                )?;
            }
        }
        Ok(None)
    }
}

/// Registros de sesión siguientes al primero de un archivo, combinados como lo haría aplicar
/// cada uno con `UPSERT_SESSION`: fechas extremas, última rama, primer proyecto.
struct SessionAcc {
    started: i64,
    ended: i64,
    branch: Option<String>,
    project: Option<i64>,
    is_subagent: bool,
    merged: bool,
}

impl SessionAcc {
    fn new(ts: i64) -> Self {
        Self {
            started: ts,
            ended: ts,
            branch: None,
            project: None,
            is_subagent: false,
            merged: false,
        }
    }

    fn add(&mut self, s: &crate::providers::SessionRec, project: Option<i64>) {
        self.started = self.started.min(s.ts);
        self.ended = self.ended.max(s.ts);
        if s.git_branch.is_some() {
            self.branch.clone_from(&s.git_branch);
        }
        self.project = self.project.or(project);
        self.is_subagent |= s.is_subagent;
        self.merged = true;
    }
}

/// Nombre de proyecto y raíz del repo; los worktrees de `.claude/worktrees/` se agrupan bajo su repo.
pub fn project_of(cwd: &str) -> (String, String) {
    let norm = cwd.replace('\\', "/");
    let root = match norm.find("/.claude/worktrees/") {
        Some(i) => &cwd[..i],
        None => cwd,
    };
    let name = root
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(root)
        .to_string();
    (name, root.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::providers::claude_code::ClaudeCode;
    use std::io::Write;

    fn line(msg_id: &str, out: i64, ts: &str) -> String {
        format!(
            r#"{{"type":"assistant","sessionId":"s1","timestamp":"{ts}","cwd":"/h/Proyectos/AgentBoard","message":{{"model":"claude-sonnet-4-5","id":"{msg_id}","content":[],"usage":{{"input_tokens":10,"output_tokens":{out}}}}}}}"#
        )
    }

    fn count(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn setup() -> (tempfile::TempDir, PathBuf, ClaudeCode, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("projects");
        fs::create_dir_all(root.join("p")).unwrap();
        let file = root.join("p").join("s1.jsonl");
        let provider = ClaudeCode::with_roots(vec![root]);
        (dir, file, provider, db::open_in_memory().unwrap())
    }

    fn tool_line(i: usize) -> String {
        format!(
            r#"{{"type":"assistant","sessionId":"s1","timestamp":"2026-09-25T10:{:02}:{:02}Z","cwd":"/h/Proyectos/AgentBoard","message":{{"model":"claude-sonnet-4-5","id":"m{i}","content":[{{"type":"tool_use","id":"tu{i}","name":"Bash","input":{{"command":"ls"}}}}],"usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#,
            (i / 60) % 60,
            i % 60
        )
    }

    fn compiled(log: &[db::trace::Executed]) -> (usize, usize) {
        let distinct: std::collections::HashSet<&str> =
            log.iter().map(|e| e.sql.as_str()).collect();
        (log.iter().filter(|e| e.compiled).count(), distinct.len())
    }

    #[test]
    fn el_escritor_guarda_el_coste_de_la_formula_de_0004() {
        let (_d, file, p, mut conn) = setup();
        let haiku =
            line("h", 7, "2026-09-25T10:01:00Z").replace("claude-sonnet-4-5", "claude-haiku-4-5");
        let unknown = line("x", 7, "2026-09-25T10:02:00Z").replace("claude-sonnet-4-5", "modelo-x");
        let body = [line("a", 100, "2026-09-25T10:00:00Z"), haiku, unknown].join("\n") + "\n";
        fs::write(&file, body).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        crate::pricing::tests::assert_cost_matches_book(&conn);
        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{}", line("a", 300, "2026-09-25T09:00:00Z")).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        crate::pricing::tests::assert_cost_matches_book(&conn);
    }

    #[test]
    fn un_modelo_nuevo_toma_su_precio_del_catalogo_en_la_misma_transaccion() {
        let (_d, file, p, mut conn) = setup();
        let luna = |id: &str, out: i64| {
            line(id, out, "2026-09-25T10:00:00Z").replace("claude-sonnet-4-5", "gpt-5.6-luna")
        };
        let unknown =
            |id: &str| line(id, 7, "2026-09-25T10:01:00Z").replace("claude-sonnet-4-5", "modelo-x");
        let body = [luna("a", 100), luna("b", 200), unknown("x"), unknown("y")].join("\n") + "\n";
        fs::write(&file, body).unwrap();
        let catalog = crate::pricing::catalog::parse_litellm(
            r#"{"openai/gpt-5.6-luna": {"input_cost_per_token": 2e-7, "output_cost_per_token": 1.2e-6}}"#,
            crate::pricing::catalog::Origin::Litellm,
        )
        .unwrap();
        let parsed = read_file(&p, &file, None).unwrap().unwrap();
        let tx = conn.transaction().unwrap();
        let ctx = WriteContext::with_catalog(&tx, std::sync::Arc::new(catalog)).unwrap();
        let log = db::trace::start(&tx);
        write_file(&tx, &p, &parsed, &ctx).unwrap();
        let inserts = db::trace::take(log)
            .iter()
            .filter(|e| e.sql.trim_start().starts_with("INSERT INTO prices"))
            .count();
        assert_eq!(inserts, 1, "una fila de precio para las dos llamadas");
        assert_eq!(
            count(
                &tx,
                "SELECT COUNT(*) FROM prices WHERE model = 'gpt-5.6-luna'"
            ),
            1
        );
        assert_eq!(
            count(&tx, "SELECT COUNT(*) FROM prices WHERE model = 'modelo-x'"),
            0
        );
        assert_eq!(
            count(
                &tx,
                "SELECT COUNT(*) FROM calls WHERE model = 'gpt-5.6-luna' AND has_price = 1"
            ),
            2
        );
        let cost: f64 = tx
            .query_row(
                "SELECT cost_usd FROM calls WHERE message_id = 'a'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!((cost - (10.0 * 0.2 + 100.0 * 1.2) / 1e6).abs() < 1e-15);
        assert!(ctx.is_unpriced("modelo-x"));
        crate::derived::refresh(&tx).unwrap();
        crate::pricing::tests::assert_cost_matches_book(&tx);
    }

    #[test]
    fn releer_una_llamada_igual_no_recalcula_su_coste() {
        let (_d, file, p, mut conn) = setup();
        fs::write(&file, line("a", 100, "2026-09-25T10:00:00Z") + "\n").unwrap();
        crate::pricing::tests::spy(&conn);
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(
            crate::pricing::tests::spied(&conn).0,
            vec![],
            "la inserción ya trae el coste"
        );
        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{}", line("a", 100, "2026-09-25T10:00:00Z")).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(
            crate::pricing::tests::spied(&conn).0,
            vec![],
            "misma llamada otra vez"
        );
        writeln!(f, "{}", line("a", 101, "2026-09-25T10:00:00Z")).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(
            crate::pricing::tests::spied(&conn).0,
            vec![("claude-sonnet-4-5".to_string(), 1)],
            "cambian los tokens"
        );
        crate::pricing::tests::assert_cost_matches_book(&conn);
    }

    #[test]
    fn un_mensaje_repetido_en_el_mismo_archivo_se_escribe_una_vez() {
        let (_d, file, p, mut conn) = setup();
        let body = [
            line("a", 100, "2026-09-25T10:00:00Z"),
            line("a", 100, "2026-09-25T10:00:00Z"),
            line("a", 100, "2026-09-25T10:00:00Z"),
            line("a", 120, "2026-09-25T10:00:00Z"),
        ]
        .join("\n")
            + "\n";
        fs::write(&file, body).unwrap();
        let log = db::trace::start(&conn);
        ingest_file(&mut conn, &p, &file).unwrap();
        let log = db::trace::take(log);
        let runs = |prefix: &str| {
            log.iter()
                .filter(|e| e.sql.trim_start().starts_with(prefix))
                .count()
        };
        assert_eq!(runs("INSERT OR IGNORE INTO calls"), 1);
        assert_eq!(
            runs("UPDATE calls SET\n"),
            1,
            "solo cuando cambian los tokens"
        );
        assert_eq!(count(&conn, "SELECT output_tokens FROM calls"), 120);
        crate::pricing::tests::assert_cost_matches_book(&conn);
    }

    #[test]
    fn una_llamada_anterior_de_otro_archivo_pasa_a_ser_la_primera() {
        let (_d, file, p, mut conn) = setup();
        let dir = file.parent().unwrap().to_path_buf();
        let first = |conn: &Connection| -> Option<String> {
            conn.query_row(
                "SELECT first_call_id FROM sessions WHERE id = 's1'",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };
        fs::write(
            dir.join("a.jsonl"),
            line("tarde", 1, "2026-09-25T10:00:00Z") + "\n",
        )
        .unwrap();
        let providers: Vec<Box<dyn Provider>> =
            vec![Box::new(ClaudeCode::with_roots(p.log_roots()))];
        scan_all(&mut conn, &providers).unwrap();
        assert_eq!(first(&conn).as_deref(), Some("tarde"));
        fs::write(
            dir.join("b.jsonl"),
            line("pronto", 1, "2026-09-25T09:00:00Z") + "\n",
        )
        .unwrap();
        scan_all(&mut conn, &providers).unwrap();
        assert_eq!(first(&conn).as_deref(), Some("pronto"));
    }

    fn days(conn: &Connection, sql: &str) -> Vec<(String, Option<i64>)> {
        let mut stmt = conn.prepare(sql).unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    #[test]
    fn el_escritor_guarda_el_dia_local_de_la_zona_de_la_cache() {
        let (_d, file, p, mut conn) = setup();
        crate::db::set_cache_tz(&conn, "Europe/Madrid").unwrap();
        let body = [
            line("a", 1, "2026-07-15T21:59:59.999Z"),
            line("b", 1, "2026-07-15T22:00:00Z"),
            tool_line(0).replace("2026-09-25T10:00:00Z", "2026-03-28T23:00:00Z"),
        ]
        .join("\n")
            + "\n";
        fs::write(&file, body).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(
            days(&conn, "SELECT message_id, day FROM calls ORDER BY 1"),
            vec![
                ("a".to_string(), Some(20260715)),
                ("b".to_string(), Some(20260716)),
                ("m0".to_string(), Some(20260329))
            ]
        );
        assert_eq!(
            days(&conn, "SELECT call_id, day FROM tool_calls"),
            vec![("tu0".to_string(), Some(20260329))]
        );
        // La misma llamada llega antes (de otro día): gana la `ts` menor y su día.
        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{}", line("b", 1, "2026-07-14T10:00:00Z")).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(
            days(
                &conn,
                "SELECT message_id, day FROM calls WHERE message_id = 'b'"
            ),
            vec![("b".to_string(), Some(20260714))]
        );
    }

    #[test]
    fn las_filas_sin_dia_lo_reciben_al_refrescar_y_cambiar_de_zona_los_rehace() {
        let (_d, _file, _p, conn) = setup();
        crate::db::set_cache_tz(&conn, "Europe/Madrid").unwrap();
        conn.execute_batch(
            "INSERT INTO agents VALUES ('a','A','/',0);
             INSERT INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','a',0,0);
             INSERT INTO calls (message_id, session_id, ts, model) VALUES ('c', 's', 1784152800000, 'x');
             INSERT INTO tool_calls (call_id, session_id, ts, tool) VALUES ('t', 's', 1784152800000, 'Bash');",
        )
        .unwrap();
        crate::derived::refresh(&conn).unwrap();
        // 2026-07-15T22:00:00Z: el 16 en Madrid, el 15 en Nueva York.
        assert_eq!(
            days(&conn, "SELECT message_id, day FROM calls"),
            vec![("c".to_string(), Some(20260716))]
        );
        assert_eq!(
            days(&conn, "SELECT call_id, day FROM tool_calls"),
            vec![("t".to_string(), Some(20260716))]
        );
        crate::db::set_cache_tz(&conn, "America/New_York").unwrap();
        assert_eq!(
            days(&conn, "SELECT message_id, day FROM calls"),
            vec![("c".to_string(), Some(20260715))]
        );
        assert_eq!(
            days(&conn, "SELECT call_id, day FROM tool_calls"),
            vec![("t".to_string(), Some(20260715))]
        );
        assert_eq!(crate::db::cache_tz(&conn).unwrap(), "America/New_York");
        conn.execute(
            "UPDATE tool_calls SET ts = 1784073600000 WHERE call_id = 't'",
            [],
        )
        .unwrap();
        crate::derived::refresh(&conn).unwrap();
        assert_eq!(
            days(&conn, "SELECT call_id, day FROM tool_calls"),
            vec![("t".to_string(), Some(20260714))]
        );
    }

    #[test]
    fn el_relleno_de_turnos_no_recorre_las_tablas_grandes() {
        let (_d, _file, _p, conn) = setup();
        for sql in [
            BACKFILL_CALLS,
            BACKFILL_TOOL_CALLS,
            INSERT_CALL,
            UPDATE_CALL,
            INSERT_TOOL_USE,
        ] {
            assert_eq!(
                db::trace::full_scans(&conn, sql),
                Vec::<String>::new(),
                "{sql}"
            );
        }
    }

    #[test]
    fn un_lote_se_confirma_a_las_5000_filas_o_a_los_200_ms() {
        use std::time::Duration;
        let ms = Duration::from_millis;
        assert!(!batch_full(4_999, ms(199)));
        assert!(batch_full(5_000, ms(0)));
        assert!(batch_full(5_001, ms(0)));
        assert!(batch_full(1, ms(200)));
        assert!(batch_full(0, ms(201)));
    }

    // ---------------------------------------------------------------- caché fiel a los logs (D10)

    /// Todo lo importado, sin ids autoincrementales ni marcas de reloj: igual volcado, igual base.
    fn dump(conn: &Connection) -> String {
        let mut out = String::new();
        for sql in [
            "SELECT message_id, session_id, ts, model, input_tokens, output_tokens, turn_id, cost_usd, day FROM calls ORDER BY 1",
            "SELECT call_id, session_id, ts, tool, is_error, turn_id, day FROM tool_calls ORDER BY 1",
            "SELECT id, session_id, ts FROM turns ORDER BY 1",
            "SELECT id, agent_id, git_branch, started_at, ended_at, model, first_call_id FROM sessions ORDER BY 1",
            "SELECT day, session_id, model, calls, cost_usd, first_calls FROM daily_stats ORDER BY 1, 2, 3",
            "SELECT day, session_id, tool, uses, errors FROM tool_stats ORDER BY 1, 2, 3",
            "SELECT name, cwd FROM projects ORDER BY 2",
        ] {
            let mut stmt = conn.prepare(sql).unwrap();
            let n = stmt.column_count();
            let rows = stmt
                .query_map([], |r| {
                    (0..n)
                        .map(|i| r.get::<_, rusqlite::types::Value>(i).map(|v| format!("{v:?}")))
                        .collect::<rusqlite::Result<Vec<_>>>()
                })
                .unwrap();
            for row in rows {
                out.push_str(&row.unwrap().join("|"));
                out.push('\n');
            }
            out.push_str("--\n");
        }
        out
    }

    fn session_line(session: &str, msg_id: &str, ts: &str, cwd: &str) -> String {
        format!(
            r#"{{"type":"assistant","sessionId":"{session}","timestamp":"{ts}","cwd":"{cwd}","message":{{"model":"claude-sonnet-4-5","id":"{msg_id}","content":[{{"type":"tool_use","id":"t-{msg_id}","name":"Bash","input":{{"command":"ls"}}}}],"usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#
        ) + "\n"
    }

    /// Escanea `dir` (Claude Code) en `conn`.
    fn scan_dir(conn: &mut Connection, dir: &Path) -> ScanStats {
        let providers: Vec<Box<dyn Provider>> =
            vec![Box::new(ClaudeCode::with_roots(vec![dir.to_path_buf()]))];
        scan_all(conn, &providers).unwrap()
    }

    /// Lo que daría leer `dir` desde cero en una base nueva.
    fn from_scratch(dir: &Path) -> String {
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, dir);
        dump(&conn)
    }

    fn two_files(shared_session: bool) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("p");
        fs::create_dir_all(&p).unwrap();
        let (a, b) = (p.join("a.jsonl"), p.join("b.jsonl"));
        fs::write(
            &a,
            session_line("s1", "a1", "2026-09-25T10:00:00Z", "/h/uno")
                + &session_line("s1", "a2", "2026-09-26T10:00:00Z", "/h/uno"),
        )
        .unwrap();
        let other = if shared_session { "s1" } else { "s2" };
        fs::write(
            &b,
            session_line(other, "b1", "2026-09-20T09:00:00Z", "/h/dos")
                + &session_line(other, "b2", "2026-09-29T09:00:00Z", "/h/dos"),
        )
        .unwrap();
        (dir, a, b)
    }

    #[test]
    fn borrar_un_log_deja_lo_mismo_que_leer_los_que_quedan() {
        for shared in [false, true] {
            let (dir, _a, b) = two_files(shared);
            let mut conn = db::open_in_memory().unwrap();
            scan_dir(&mut conn, dir.path());
            fs::remove_file(&b).unwrap();
            scan_dir(&mut conn, dir.path());
            assert_eq!(
                dump(&conn),
                from_scratch(dir.path()),
                "sesión compartida: {shared}"
            );
            let (started, ended): (i64, i64) = conn
                .query_row(
                    "SELECT started_at, ended_at FROM sessions WHERE id = 's1'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            assert_eq!(
                (started, ended),
                (1_790_330_400_000, 1_790_416_800_000),
                "{shared}"
            );
        }
    }

    #[test]
    fn un_log_rotado_o_truncado_deja_lo_mismo_que_leer_desde_cero() {
        for shared in [false, true] {
            // Rotado: otro archivo con la misma ruta y otro contenido.
            let (dir, _a, b) = two_files(shared);
            let mut conn = db::open_in_memory().unwrap();
            scan_dir(&mut conn, dir.path());
            let tmp = b.with_extension("tmp");
            fs::write(
                &tmp,
                session_line("s3", "c1", "2026-09-27T09:00:00Z", "/h/tres"),
            )
            .unwrap();
            fs::rename(&tmp, &b).unwrap();
            scan_dir(&mut conn, dir.path());
            assert_eq!(
                dump(&conn),
                from_scratch(dir.path()),
                "rotado, compartida: {shared}"
            );

            // Truncado en el sitio: queda solo su primera línea.
            let (dir, _a, b) = two_files(shared);
            let mut conn = db::open_in_memory().unwrap();
            scan_dir(&mut conn, dir.path());
            let first = fs::read_to_string(&b)
                .unwrap()
                .lines()
                .next()
                .unwrap()
                .to_string()
                + "\n";
            fs::OpenOptions::new()
                .write(true)
                .truncate(true)
                .open(&b)
                .unwrap();
            fs::OpenOptions::new()
                .append(true)
                .open(&b)
                .unwrap()
                .write_all(first.as_bytes())
                .unwrap();
            scan_dir(&mut conn, dir.path());
            assert_eq!(
                dump(&conn),
                from_scratch(dir.path()),
                "truncado, compartida: {shared}"
            );
        }
    }

    /// Proveedor que cuenta qué rutas consulta (`matches`) y qué líneas parsea.
    struct Counting {
        inner: ClaudeCode,
        matched: std::sync::Arc<Mutex<Vec<PathBuf>>>,
        parsed: std::sync::Arc<Mutex<Vec<PathBuf>>>,
    }

    impl Provider for Counting {
        fn id(&self) -> &'static str {
            self.inner.id()
        }
        fn name(&self) -> &'static str {
            self.inner.name()
        }
        fn reset(&self, path: &Path) {
            self.inner.reset(path)
        }
        fn knows(&self, path: &Path) -> bool {
            self.inner.knows(path)
        }
        fn whole_file(&self, path: &Path) -> bool {
            self.inner.whole_file(path)
        }
        fn log_roots(&self) -> Vec<PathBuf> {
            self.inner.log_roots()
        }
        fn matches(&self, path: &Path) -> bool {
            self.matched.lock().unwrap().push(path.to_path_buf());
            self.inner.matches(path)
        }
        fn parse_line(&self, path: &Path, line: &str) -> Result<Vec<Record>> {
            self.parsed.lock().unwrap().push(path.to_path_buf());
            self.inner.parse_line(path, line)
        }
    }

    fn paths(list: &[&Path]) -> std::collections::BTreeSet<PathBuf> {
        list.iter().map(|p| p.to_path_buf()).collect()
    }

    #[test]
    fn la_relectura_dirigida_solo_mira_el_archivo_crecido() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("p");
        fs::create_dir_all(&p).unwrap();
        let files: Vec<PathBuf> = (0..5).map(|i| p.join(format!("f{i}.jsonl"))).collect();
        for (i, f) in files.iter().enumerate() {
            fs::write(
                f,
                session_line(
                    &format!("s{i}"),
                    &format!("m{i}"),
                    "2026-09-25T10:00:00Z",
                    "/h/a",
                ),
            )
            .unwrap();
        }
        let (matched, parsed) = (Default::default(), Default::default());
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(Counting {
            inner: ClaudeCode::with_roots(vec![dir.path().to_path_buf()]),
            matched: std::sync::Arc::clone(&matched),
            parsed: std::sync::Arc::clone(&parsed),
        })];
        let mut conn = db::open_in_memory().unwrap();
        scan_all(&mut conn, &providers).unwrap();
        matched.lock().unwrap().clear();
        parsed.lock().unwrap().clear();
        fs::OpenOptions::new()
            .append(true)
            .open(&files[2])
            .unwrap()
            .write_all(session_line("s2", "m2b", "2026-09-25T10:01:00Z", "/h/a").as_bytes())
            .unwrap();
        let stats = scan_paths(&mut conn, &providers, &paths(&[&files[2]])).unwrap();
        assert_eq!(
            (stats.files, stats.records > 0, stats.full),
            (1, true, false)
        );
        let matched: Vec<PathBuf> = matched.lock().unwrap().clone();
        assert!(matched.iter().all(|m| m == &files[2]), "{matched:?}");
        let parsed: Vec<PathBuf> = parsed.lock().unwrap().clone();
        assert!(
            !parsed.is_empty() && parsed.iter().all(|m| m == &files[2]),
            "{parsed:?}"
        );
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 6);
        assert_eq!(dump(&conn), from_scratch(dir.path()));
    }

    #[test]
    fn la_relectura_dirigida_ignora_rutas_no_reconocidas() {
        let (dir, a, _b) = two_files(false);
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, dir.path());
        let before = dump(&conn);
        let other = dir.path().join("p/notas.txt");
        fs::write(&other, "hola\n").unwrap();
        let outside = std::env::temp_dir().join("agentboard-fuera.jsonl");
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(ClaudeCode::with_roots(vec![dir
            .path()
            .to_path_buf()]))];
        let stats = scan_paths(&mut conn, &providers, &paths(&[&other, &outside])).unwrap();
        assert_eq!((stats.files, stats.records, stats.errors), (0, 0, 0));
        assert_eq!(dump(&conn), before);
        let stats = scan_paths(&mut conn, &providers, &paths(&[&a])).unwrap();
        assert_eq!((stats.files, stats.records), (1, 0), "sin cambios");
        assert!(scan_dir(&mut conn, dir.path()).full);
    }

    #[test]
    fn la_relectura_dirigida_de_un_log_borrado_rotado_o_truncado_deja_lo_mismo_que_desde_cero() {
        let rescan = |conn: &mut Connection, dir: &Path, path: &Path| {
            let providers: Vec<Box<dyn Provider>> =
                vec![Box::new(ClaudeCode::with_roots(vec![dir.to_path_buf()]))];
            scan_paths(conn, &providers, &paths(&[path])).unwrap()
        };
        for shared in [false, true] {
            let (dir, _a, b) = two_files(shared);
            let mut conn = db::open_in_memory().unwrap();
            scan_dir(&mut conn, dir.path());
            fs::remove_file(&b).unwrap();
            rescan(&mut conn, dir.path(), &b);
            assert_eq!(dump(&conn), from_scratch(dir.path()), "borrado {shared}");

            let (dir, _a, b) = two_files(shared);
            let mut conn = db::open_in_memory().unwrap();
            scan_dir(&mut conn, dir.path());
            let tmp = b.with_extension("tmp");
            fs::write(
                &tmp,
                session_line("s3", "c1", "2026-09-27T09:00:00Z", "/h/tres"),
            )
            .unwrap();
            fs::rename(&tmp, &b).unwrap();
            rescan(&mut conn, dir.path(), &b);
            assert_eq!(dump(&conn), from_scratch(dir.path()), "rotado {shared}");

            let (dir, _a, b) = two_files(shared);
            let mut conn = db::open_in_memory().unwrap();
            scan_dir(&mut conn, dir.path());
            let first = fs::read_to_string(&b)
                .unwrap()
                .lines()
                .next()
                .unwrap()
                .to_string()
                + "\n";
            fs::write(&b, first).unwrap();
            rescan(&mut conn, dir.path(), &b);
            assert_eq!(dump(&conn), from_scratch(dir.path()), "truncado {shared}");
        }
    }

    #[test]
    fn un_archivo_relacionado_que_tampoco_existe_no_se_intenta_leer() {
        let (dir, a, b) = two_files(true);
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(ClaudeCode::with_roots(vec![dir
            .path()
            .to_path_buf()]))];
        let mut conn = db::open_in_memory().unwrap();
        scan_all(&mut conn, &providers).unwrap();
        fs::remove_file(&a).unwrap();
        fs::remove_file(&b).unwrap();
        let stats = scan_paths(&mut conn, &providers, &paths(&[&a])).unwrap();
        assert_eq!((stats.errors, stats.files), (0, 0));
        scan_paths(&mut conn, &providers, &paths(&[&b])).unwrap();
        assert_eq!(dump(&conn), from_scratch(dir.path()));
    }

    #[test]
    fn una_base_de_opencode_sin_cambios_no_se_limpia_ni_se_relee() {
        use crate::providers::opencode::OpenCode;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("opencode");
        fs::create_dir_all(&root).unwrap();
        let sql = fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../tests/fixtures/opencode/opencode.sql"),
        )
        .unwrap();
        Connection::open(root.join("opencode.db"))
            .unwrap()
            .execute_batch(&sql)
            .unwrap();
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(OpenCode::with_roots(vec![root]))];
        let mut conn = db::open_in_memory().unwrap();
        let first = scan_all(&mut conn, &providers).unwrap();
        assert!(first.records > 0);
        let calls = count(&conn, "SELECT COUNT(*) FROM calls");
        // Su «offset» es un cursor de fechas, no un tamaño: no cuenta como encogido ni rotado.
        let again = scan_all(&mut conn, &providers).unwrap();
        assert!(
            again.records < first.records,
            "sin limpiar ni releer entero: {again:?}"
        );
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), calls);
        assert_eq!(
            count(&conn, "SELECT COUNT(*) FROM session_files"),
            count(
                &conn,
                "SELECT COUNT(DISTINCT session_id) FROM session_files"
            )
        );
    }

    #[test]
    fn opencode_en_la_ruta_xdg_con_un_modelo_gratuito_de_zen() {
        use crate::providers::opencode::OpenCode;
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join(".local").join("share").join("opencode");
        fs::create_dir_all(&root).unwrap();
        let oc = Connection::open(root.join("opencode.db")).unwrap();
        oc.execute_batch(
            r#"CREATE TABLE session (id TEXT PRIMARY KEY, parent_id TEXT, directory TEXT NOT NULL,
                 time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL);
               CREATE TABLE message (id TEXT PRIMARY KEY, session_id TEXT NOT NULL,
                 time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, data TEXT NOT NULL);
               CREATE TABLE part (id TEXT PRIMARY KEY, message_id TEXT NOT NULL,
                 session_id TEXT NOT NULL, time_created INTEGER NOT NULL,
                 time_updated INTEGER NOT NULL, data TEXT NOT NULL);
               INSERT INTO session VALUES ('s', NULL, '/p', 1790000000000, 1790000001000);
               INSERT INTO message VALUES ('m', 's', 1790000000500, 1790000000900,
                 '{"role":"assistant","providerID":"opencode","modelID":"big-pickle","cost":0,
                   "tokens":{"input":1200,"output":80,"reasoning":0,"cache":{"read":0,"write":0}},
                   "time":{"created":1790000000500}}');"#,
        )
        .unwrap();
        drop(oc);
        let roots =
            crate::providers::opencode::default_roots(None, Some(home.path().to_path_buf()), None);
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(OpenCode::with_roots(roots))];
        let mut conn = db::open_in_memory().unwrap();
        scan_all(&mut conn, &providers).unwrap();
        let catalog = crate::pricing::tests::old_table();
        crate::pricing::sync_prices(&conn, &catalog).unwrap();
        let (model, reported, has_price, cost): (String, f64, bool, f64) = conn
            .query_row(
                "SELECT model, cost_reported, has_price, cost_usd FROM call_costs",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(
            (model.as_str(), reported, has_price, cost),
            ("big-pickle", 0.0, true, 0.0)
        );
        let rows = crate::pricing::list_prices(&conn, &Default::default(), &catalog).unwrap();
        assert_eq!(rows[0].source, "free");
        let log_root: String = conn
            .query_row(
                "SELECT log_root FROM agents WHERE id = 'opencode'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(PathBuf::from(log_root), root);
    }

    fn result_line(tool_id: &str, is_error: bool, ts: &str) -> String {
        format!(
            r#"{{"type":"user","sessionId":"s1","timestamp":"{ts}","cwd":"/h/Proyectos/AgentBoard","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{tool_id}","is_error":{is_error},"content":"x"}}]}}}}"#
        ) + "\n"
    }

    #[test]
    fn los_errores_de_las_herramientas_llegan_a_sus_agregados() {
        let (_d, file, p, mut conn) = setup();
        let errors = |conn: &Connection| count(conn, "SELECT SUM(errors) FROM tool_stats");
        // Uso y resultado con error en el mismo archivo y pasada.
        fs::write(
            &file,
            tool_line(0) + "\n" + &result_line("tu0", true, "2026-09-25T10:00:05Z"),
        )
        .unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(errors(&conn), 1);
        // Otro uso en una pasada y su resultado en la siguiente; luego el primero se corrige.
        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{}", tool_line(1)).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(errors(&conn), 1);
        write!(f, "{}", result_line("tu1", true, "2026-09-25T10:00:09Z")).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(errors(&conn), 2);
        write!(f, "{}", result_line("tu0", false, "2026-09-25T10:00:10Z")).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(errors(&conn), 1);
        assert_eq!(
            count(&conn, "SELECT SUM(is_error) FROM tool_calls"),
            errors(&conn),
            "igual que contarlos desde las herramientas"
        );
    }

    #[test]
    fn la_limpieza_no_relee_los_archivos_que_no_le_afectan() {
        let (dir, _a, b) = two_files(false);
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, dir.path());
        fs::remove_file(&b).unwrap();
        let stats = scan_dir(&mut conn, dir.path());
        assert_eq!((stats.files, stats.lines), (1, 0), "a.jsonl no se relee");
        // Con la sesión repartida, a.jsonl sí se relee entero para rehacer la sesión.
        let (dir, _a, b) = two_files(true);
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, dir.path());
        fs::remove_file(&b).unwrap();
        let stats = scan_dir(&mut conn, dir.path());
        assert_eq!((stats.files, stats.lines), (1, 2));
    }

    #[test]
    fn la_limpieza_rehace_los_agregados_de_las_sesiones_afectadas() {
        let (dir, _a, b) = two_files(true);
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, dir.path());
        assert_eq!(count(&conn, "SELECT SUM(calls) FROM daily_stats"), 4);
        fs::remove_file(&b).unwrap();
        scan_dir(&mut conn, dir.path());
        assert_eq!(count(&conn, "SELECT SUM(calls) FROM daily_stats"), 2);
        assert_eq!(count(&conn, "SELECT SUM(uses) FROM tool_stats"), 2);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM session_files"), 1);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 1);
    }

    #[test]
    fn cada_sentencia_se_compila_como_mucho_una_vez_por_archivo() {
        let (_d, file, p, mut conn) = setup();
        let body: String = (0..200).map(|i| tool_line(i) + "\n").collect();
        fs::write(&file, body).unwrap();
        let log = db::trace::start(&conn);
        let r = ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(r.new_tool_calls.len(), 200);
        let (compiles, distinct) = compiled(&db::trace::take(log));
        assert!(
            compiles <= distinct,
            "{compiles} compilaciones para {distinct} sentencias distintas"
        );
    }

    fn prompt_line(prompt_id: &str, ts: &str) -> String {
        format!(
            r#"{{"type":"user","sessionId":"s1","promptId":"{prompt_id}","timestamp":"{ts}","cwd":"/h/Proyectos/AgentBoard","message":{{"role":"user","content":"hola"}}}}"#
        )
    }

    fn turn_of(conn: &Connection, msg_id: &str) -> Option<String> {
        conn.query_row(
            "SELECT turn_id FROM calls WHERE message_id = ?1",
            [msg_id],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn releer_sin_turnos_nuevos_no_rellena_turnos() {
        let (_d, file, p, mut conn) = setup();
        let body: String = (0..5).map(|i| tool_line(i) + "\n").collect();
        fs::write(&file, body).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        for i in 5..10 {
            writeln!(f, "{}", tool_line(i)).unwrap();
        }
        let log = db::trace::start(&conn);
        assert_eq!(ingest_file(&mut conn, &p, &file).unwrap().lines, 5);
        let backfills: Vec<_> = db::trace::take(log)
            .into_iter()
            .filter(|e| e.sql.contains("SET turn_id"))
            .collect();
        assert!(backfills.is_empty(), "{backfills:?}");
    }

    #[test]
    fn subagente_leido_antes_que_su_turno_queda_asignado() {
        let (_d, file, p, mut conn) = setup();
        let dir = file.parent().unwrap();
        let side = line("ms", 1, "2026-09-25T10:05:00Z").replace(
            r#""type":"assistant","#,
            r#""type":"assistant","isSidechain":true,"agentId":"a1","#,
        );
        fs::write(dir.join("a-subagente.jsonl"), side + "\n").unwrap();
        fs::write(
            dir.join("b-sesion.jsonl"),
            prompt_line("p1", "2026-09-25T10:00:00Z") + "\n",
        )
        .unwrap();
        scan_all(
            &mut conn,
            &[Box::new(ClaudeCode::with_roots(p.log_roots()))],
        )
        .unwrap();
        assert_eq!(turn_of(&conn, "ms").as_deref(), Some("p1"));
    }

    #[test]
    fn un_turno_nuevo_solo_rellena_las_filas_posteriores() {
        let (_d, file, p, mut conn) = setup();
        let body = [
            line("antes", 1, "2026-09-25T09:00:00Z"),
            line("despues", 1, "2026-09-25T10:05:00Z"),
        ]
        .join("\n")
            + "\n";
        fs::write(&file, body).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{}", prompt_line("p1", "2026-09-25T10:00:00Z")).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(turn_of(&conn, "despues").as_deref(), Some("p1"));
        assert_eq!(turn_of(&conn, "antes"), None);
    }

    // La identidad del archivo (dev:inodo) solo existe en Unix; en Windows la rotación se
    // detecta solo cuando el archivo encoge.
    #[cfg(unix)]
    #[test]
    fn archivo_rotado_se_relee_desde_cero_sin_duplicar() {
        let (_d, file, p, mut conn) = setup();
        let lines = |ids: &[&str]| -> String {
            ids.iter()
                .map(|id| line(id, 1, "2026-09-25T10:00:00Z") + "\n")
                .collect()
        };
        fs::write(&file, lines(&["m1", "m2"])).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        let rotated = file.with_extension("tmp");
        fs::write(&rotated, lines(&["m1", "m2", "m3"])).unwrap();
        fs::rename(&rotated, &file).unwrap();
        let r = ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(r.lines, 3, "otra identidad: se relee desde el byte 0");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 3);
    }

    #[cfg(unix)]
    #[test]
    fn archivo_sin_cambios_no_se_abre() {
        use std::os::unix::fs::PermissionsExt;
        let (_d, file, p, mut conn) = setup();
        fs::write(&file, line("m1", 1, "2026-09-25T10:00:00Z") + "\n").unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        if File::open(&file).is_ok() {
            return; // root ignora los permisos
        }
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(p)];
        let stats = scan_all(&mut conn, &providers).unwrap();
        assert_eq!((stats.files, stats.errors, stats.lines), (1, 0, 0));
    }

    #[test]
    fn el_estado_de_los_archivos_se_carga_una_vez_por_escaneo() {
        let (_d, file, p, mut conn) = setup();
        let dir = file.parent().unwrap();
        for (i, name) in ["a", "b", "c"].iter().enumerate() {
            let id = format!("m{i}");
            fs::write(
                dir.join(format!("{name}.jsonl")),
                line(&id, 1, "2026-09-25T10:00:00Z") + "\n",
            )
            .unwrap();
        }
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(p)];
        let log = db::trace::start(&conn);
        assert_eq!(scan_all(&mut conn, &providers).unwrap().files, 3);
        let selects = db::trace::take(log)
            .into_iter()
            .filter(|e| {
                e.sql.trim_start().starts_with("SELECT") && e.sql.contains("FROM file_state")
            })
            .count();
        assert_eq!(selects, 1);
    }

    #[cfg(unix)]
    #[test]
    fn archivo_ilegible_entre_validos_cuenta_un_error_y_el_resto_se_importa() {
        use std::os::unix::fs::PermissionsExt;
        let (_d, file, p, mut conn) = setup();
        let dir = file.parent().unwrap();
        for (i, name) in ["a", "b", "c"].iter().enumerate() {
            fs::write(
                dir.join(format!("{name}.jsonl")),
                line(&format!("m{i}"), 1, "2026-09-25T10:00:00Z") + "\n",
            )
            .unwrap();
        }
        let bad = dir.join("b.jsonl");
        fs::set_permissions(&bad, fs::Permissions::from_mode(0o000)).unwrap();
        if File::open(&bad).is_ok() {
            return; // root ignora los permisos
        }
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(p)];
        let mut stats = ScanStats::default();
        let out = crate::telemetry::tests::captured(None, || {
            stats = scan_all_with_threads(&mut conn, &providers, 4).unwrap();
        });
        assert_eq!((stats.files, stats.errors), (2, 1));
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 2);
        assert!(out.contains(&bad.display().to_string()), "{out}");
    }

    /// Proveedor de prueba: `ok <id>` crea sesión y llamada; `huerfana <id>` crea una llamada
    /// de una sesión inexistente (viola la clave foránea al escribir).
    struct Fake(PathBuf);

    impl Provider for Fake {
        fn id(&self) -> &'static str {
            "fake"
        }
        fn name(&self) -> &'static str {
            "Fake"
        }
        fn log_roots(&self) -> Vec<PathBuf> {
            vec![self.0.clone()]
        }
        fn matches(&self, path: &Path) -> bool {
            path.extension().is_some_and(|e| e == "log")
        }
        fn parse_line(&self, _path: &Path, line: &str) -> Result<Vec<Record>> {
            use crate::providers::{CallRec, SessionRec};
            let (kind, id) = line.split_once(' ').unwrap_or((line, ""));
            let call = |session: &str| {
                Record::Call(CallRec {
                    message_id: id.to_string(),
                    session_id: session.to_string(),
                    ts: 1,
                    model: "m".into(),
                    ..Default::default()
                })
            };
            Ok(match kind {
                "ok" => vec![
                    Record::Session(SessionRec {
                        id: format!("s-{id}"),
                        cwd: None,
                        git_branch: None,
                        ts: 1,
                        is_subagent: false,
                    }),
                    call(&format!("s-{id}")),
                ],
                "herramienta" => vec![Record::ToolUse(crate::providers::ToolUseRec {
                    call_id: id.to_string(),
                    message_id: id.to_string(),
                    session_id: "fantasma".into(),
                    ts: 1,
                    tool: "Bash".into(),
                    target: None,
                    detail: None,
                })],
                "turno" => vec![Record::Turn(crate::providers::TurnRec {
                    id: id.to_string(),
                    session_id: "fantasma".into(),
                    ts: 1,
                    intent: None,
                })],
                "evento" => vec![Record::Event(crate::providers::EventRec {
                    session_id: "fantasma".into(),
                    ts: 1,
                    kind: id.to_string(),
                    payload_json: None,
                })],
                // Llamada de una sesión escrita por otro archivo.
                "de" => vec![call(&format!("s-{}", id.split('-').next().unwrap_or(id)))],
                _ => vec![call("fantasma")],
            })
        }
    }

    #[test]
    fn un_fallo_al_escribir_deshace_solo_ese_archivo() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.log"), "ok a1\n").unwrap();
        fs::write(dir.path().join("b.log"), "ok b1\nhuerfana b2\n").unwrap();
        fs::write(dir.path().join("c.log"), "ok c1\n").unwrap();
        let mut conn = db::open_in_memory().unwrap();
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake(dir.path().to_path_buf()))];
        let stats = scan_all_with_threads(&mut conn, &providers, 2).unwrap();
        assert_eq!((stats.files, stats.errors), (2, 1));
        let ids: Vec<String> = conn
            .prepare("SELECT message_id FROM calls ORDER BY 1")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(ids, ["a1", "c1"]);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 2);
    }

    #[test]
    fn cada_proveedor_lleva_sus_archivos_sus_errores_y_el_tipo_del_ultimo() {
        use crate::sources::{ErrorKind, ProviderScan};
        let dir = tempfile::tempdir().unwrap();
        let (cc, fk) = (dir.path().join("cc"), dir.path().join("fk"));
        fs::create_dir_all(&cc).unwrap();
        fs::create_dir_all(&fk).unwrap();
        fs::write(
            cc.join("a.jsonl"),
            session_line("s1", "a1", "2026-09-25T10:00:00Z", "/h/uno"),
        )
        .unwrap();
        fs::write(
            cc.join("b.jsonl"),
            session_line("s2", "b1", "2026-09-25T11:00:00Z", "/h/dos"),
        )
        .unwrap();
        fs::write(fk.join("a.log"), "ok a1\n").unwrap();
        fs::write(fk.join("b.log"), "ok b1\nhuerfana b2\n").unwrap();
        let mut conn = db::open_in_memory().unwrap();
        let providers: Vec<Box<dyn Provider>> = vec![
            Box::new(ClaudeCode::with_roots(vec![cc])),
            Box::new(Fake(fk)),
        ];
        let expected = |stats: &ScanStats| {
            assert_eq!(
                stats.by_provider.get("claude-code"),
                Some(&ProviderScan {
                    files: 2,
                    ..Default::default()
                })
            );
            assert_eq!(
                stats.by_provider.get("fake"),
                Some(&ProviderScan {
                    files: 1,
                    errors: 1,
                    unreadable: 0,
                    last_error: Some(ErrorKind::Other),
                })
            );
        };
        let stats = scan_all_with_threads(&mut conn, &providers, 2).unwrap();
        assert_eq!((stats.files, stats.errors), (3, 1));
        expected(&stats);
        // Sin cambios: los archivos que no se abren cuentan igual.
        expected(&scan_all_with_threads(&mut conn, &providers, 2).unwrap());
    }

    #[test]
    fn un_proveedor_sin_archivos_no_aparece_en_el_recuento() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = db::open_in_memory().unwrap();
        let stats = scan_dir(&mut conn, dir.path());
        assert!(stats.by_provider.is_empty(), "{:?}", stats.by_provider);
    }

    #[test]
    fn una_relectura_dirigida_tambien_cuenta_por_proveedor() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("b.log");
        fs::write(&bad, "huerfana b2\n").unwrap();
        let mut conn = db::open_in_memory().unwrap();
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake(dir.path().to_path_buf()))];
        let stats = scan_paths(&mut conn, &providers, &BTreeSet::from([bad])).unwrap();
        assert!(!stats.full);
        assert_eq!(stats.by_provider.get("fake").map(|p| p.errors), Some(1));
    }

    #[test]
    fn sin_claves_foraneas_un_registro_de_sesion_inexistente_deshace_su_archivo() {
        for orphan in ["huerfana b2", "herramienta b2", "turno b2", "evento b2"] {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join("a.log"), "ok a1\n").unwrap();
            fs::write(dir.path().join("b.log"), format!("ok b1\n{orphan}\n")).unwrap();
            let mut conn = db::open_in_memory().unwrap();
            conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
            let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake(dir.path().to_path_buf()))];
            let stats = scan_all_with_threads(&mut conn, &providers, 1).unwrap();
            assert_eq!((stats.files, stats.errors), (1, 1), "{orphan}");
            for sql in [
                "SELECT COUNT(*) FROM calls WHERE session_id <> 's-a1'",
                "SELECT COUNT(*) FROM tool_calls",
                "SELECT COUNT(*) FROM turns",
                "SELECT COUNT(*) FROM events",
                "SELECT COUNT(*) FROM sessions WHERE id <> 's-a1'",
            ] {
                assert_eq!(count(&conn, sql), 0, "{orphan}: {sql}");
            }
            assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 1, "{orphan}");
        }
    }

    #[test]
    fn la_sesion_de_cada_registro_se_busca_como_mucho_una_vez_por_archivo() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.log"), "ok a1\n").unwrap();
        let body: String = (0..50).map(|i| format!("de a1-{i}\n")).collect();
        fs::write(dir.path().join("b.log"), format!("ok b1\n{body}")).unwrap();
        let mut conn = db::open_in_memory().unwrap();
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake(dir.path().to_path_buf()))];
        let log = db::trace::start(&conn);
        let stats = scan_all_with_threads(&mut conn, &providers, 1).unwrap();
        assert_eq!((stats.files, stats.errors), (2, 0));
        let lookups: Vec<String> = db::trace::take(log)
            .into_iter()
            .map(|e| e.sql)
            .filter(|s| s.starts_with("SELECT 1 FROM sessions"))
            .collect();
        assert_eq!(
            lookups.len(),
            1,
            "a.log no busca (su sesión llega en el archivo), b.log busca s-a una vez"
        );
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 52);
    }

    #[test]
    fn una_sesion_larga_se_escribe_con_un_insert_y_un_upsert_final() {
        let (_d, file, p, mut conn) = setup();
        let mut body = String::new();
        for i in 0..1000usize {
            let secs = (i * 7919) % 1000;
            let branch = match i % 3 {
                0 => String::new(),
                1 => r#""gitBranch":"","#.to_string(),
                _ => format!(r#""gitBranch":"b{i}","#),
            };
            let (model, side) = match i {
                998 => ("claude-opus-4-1", false),
                999 => ("claude-haiku-4-5", true),
                _ => ("claude-sonnet-4-5", false),
            };
            body.push_str(&format!(
                r#"{{"type":"assistant",{branch}"isSidechain":{side},"sessionId":"s1","timestamp":"2026-09-25T10:{:02}:{:02}Z","cwd":"/h/Proyectos/AgentBoard","message":{{"model":"{model}","id":"m{i}","content":[],"usage":{{"input_tokens":1,"output_tokens":1}}}}}}"#,
                secs / 60,
                secs % 60
            ));
            body.push('\n');
        }
        fs::write(&file, body).unwrap();
        let log = db::trace::start(&conn);
        ingest_file(&mut conn, &p, &file).unwrap();
        let log = db::trace::take(log);
        let runs = |prefix: &str| {
            log.iter()
                .filter(|e| e.sql.trim_start().starts_with(prefix))
                .count()
        };
        assert!(
            runs("INSERT INTO sessions") <= 2,
            "{}",
            runs("INSERT INTO sessions")
        );
        assert!(runs("UPDATE sessions SET model") <= 1);
        let row: (i64, i64, Option<String>, String, i64, String) = conn
            .query_row(
                "SELECT s.started_at, s.ended_at, s.git_branch, p.cwd, s.is_subagent, s.model
                 FROM sessions s JOIN projects p ON p.id = s.project_id",
                [],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .unwrap();
        let base = crate::providers::parse_ts("2026-09-25T10:00:00Z").unwrap();
        assert_eq!(
            row,
            (
                base,
                base + 999_000,
                Some("b998".to_string()),
                "/h/Proyectos/AgentBoard".to_string(),
                0,
                crate::pricing::normalize_model("claude-opus-4-1"),
            )
        );
    }

    #[test]
    fn la_sesion_acumulada_respeta_lo_que_ya_habia_en_la_base() {
        let (_d, file, p, mut conn) = setup();
        let with_branch = |id: &str, ts: &str, branch: &str| {
            line(id, 1, ts).replace(r#""cwd""#, &format!(r#""gitBranch":"{branch}","cwd""#))
        };
        fs::write(
            &file,
            with_branch("m1", "2026-09-25T10:00:00Z", "main") + "\n",
        )
        .unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{}", line("m2", 1, "2026-09-25T09:00:00Z")).unwrap();
        writeln!(f, "{}", line("m3", 1, "2026-09-25T11:00:00Z")).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        let row: (i64, i64, Option<String>) = conn
            .query_row(
                "SELECT started_at, ended_at, git_branch FROM sessions",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        let ts = |s: &str| crate::providers::parse_ts(s).unwrap();
        assert_eq!(
            row,
            (
                ts("2026-09-25T09:00:00Z"),
                ts("2026-09-25T11:00:00Z"),
                Some("main".to_string())
            ),
            "una pasada sin rama no borra la que había"
        );
    }

    #[test]
    fn hilos_por_defecto_los_del_procesador() {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        assert_eq!(default_threads(), cores);
    }

    #[test]
    fn la_ventana_retiene_a_los_lectores_adelantados() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        let window = std::sync::Arc::new(Window::new(2));
        assert!(
            window.wait_for(0) && window.wait_for(1),
            "dentro de la ventana"
        );
        let (tx, rx) = channel();
        let w = window.clone();
        let reader = std::thread::spawn(move || tx.send(w.wait_for(2)).unwrap());
        assert!(
            rx.recv_timeout(Duration::from_millis(200)).is_err(),
            "el archivo 2 espera a que se recoja el 0"
        );
        window.advance(1);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(true));
        reader.join().unwrap();

        let (tx, rx) = channel();
        let w = window.clone();
        let reader = std::thread::spawn(move || tx.send(w.wait_for(10)).unwrap());
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
        window.close();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)),
            Ok(false),
            "cerrada: no se lee más"
        );
        reader.join().unwrap();
        assert!(!window.wait_for(0), "tras cerrar, nada");
    }

    // La identidad del archivo (dev:inodo) solo existe en Unix; en Windows la rotación se
    // detecta solo cuando el archivo encoge.
    #[cfg(unix)]
    #[test]
    fn el_escaneo_lee_lo_anadido_y_los_archivos_rotados() {
        let (_d, file, p, mut conn) = setup();
        let providers: Vec<Box<dyn Provider>> =
            vec![Box::new(ClaudeCode::with_roots(p.log_roots()))];
        let one = line("m1", 1, "2026-09-25T10:00:00Z") + "\n";
        fs::write(&file, &one).unwrap();
        assert_eq!(scan_all(&mut conn, &providers).unwrap().lines, 1);
        assert_eq!(
            scan_all(&mut conn, &providers).unwrap().lines,
            0,
            "sin cambios"
        );

        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{}", line("m2", 1, "2026-09-25T10:01:00Z")).unwrap();
        drop(f);
        assert_eq!(
            scan_all(&mut conn, &providers).unwrap().lines,
            1,
            "solo lo añadido"
        );

        // Otro archivo con la misma ruta y el mismo tamaño: se relee entero.
        let rotated = file.with_extension("tmp");
        let same_size = [
            line("m3", 1, "2026-09-25T10:00:00Z"),
            line("m4", 1, "2026-09-25T10:01:00Z"),
        ]
        .join("\n")
            + "\n";
        assert_eq!(same_size.len() as u64, fs::metadata(&file).unwrap().len());
        fs::write(&rotated, same_size).unwrap();
        fs::rename(&rotated, &file).unwrap();
        assert_eq!(scan_all(&mut conn, &providers).unwrap().lines, 2);
        // Lo del archivo sustituido se retira: quedan las del archivo nuevo, sin duplicar.
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 2);
    }

    #[test]
    fn el_estado_guarda_tamano_y_fecha_y_el_resultado_las_lineas_malas() {
        let (_d, file, p, mut conn) = setup();
        let body = line("m1", 1, "2026-09-25T10:00:00Z") + "\n{roto\n";
        fs::write(&file, &body).unwrap();
        let r = ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!((r.lines, r.bad_lines, r.records), (2, 1, 2));
        let (size, offset, mtime): (i64, i64, i64) = conn
            .query_row("SELECT size, offset, mtime FROM file_state", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        assert_eq!((size, offset), (body.len() as i64, body.len() as i64));
        assert_eq!(mtime, mtime_ms(&fs::metadata(&file).unwrap()));
        assert!(mtime > 0);
    }

    #[test]
    fn la_sesion_acumulada_combina_como_los_upserts() {
        use crate::providers::SessionRec;
        let rec = |ts: i64, branch: Option<&str>, is_subagent: bool| SessionRec {
            id: "s".into(),
            cwd: None,
            git_branch: branch.map(str::to_string),
            ts,
            is_subagent,
        };
        let mut acc = SessionAcc::new(5);
        assert!(!acc.merged);
        acc.add(&rec(3, Some("a"), true), None);
        acc.add(&rec(9, None, false), Some(7));
        acc.add(&rec(4, Some("b"), false), Some(8));
        assert_eq!(
            (acc.started, acc.ended, acc.branch.as_deref(), acc.project),
            (3, 9, Some("b"), Some(7))
        );
        assert!(acc.is_subagent && acc.merged);
    }

    #[test]
    fn streaming_deja_una_llamada_con_los_ultimos_tokens() {
        let (_d, file, p, mut conn) = setup();
        let body = [
            line("m1", 10, "2026-09-25T10:00:00Z"),
            line("m1", 50, "2026-09-25T10:00:01Z"),
            line("m1", 138, "2026-09-25T10:00:02Z"),
        ]
        .join("\n")
            + "\n";
        fs::write(&file, body).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 1);
        assert_eq!(count(&conn, "SELECT output_tokens FROM calls"), 138);
    }

    #[test]
    fn reimportar_no_duplica_y_solo_lee_lo_nuevo() {
        let (_d, file, p, mut conn) = setup();
        fs::write(&file, line("m1", 1, "2026-09-25T10:00:00Z") + "\n").unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        let again = ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(again.lines, 0, "no hay nada nuevo que leer");

        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{}", line("m2", 1, "2026-09-25T10:01:00Z")).unwrap();
        let r = ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(r.lines, 1, "solo la línea añadida");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 2);
    }

    #[test]
    fn linea_incompleta_espera_a_la_siguiente_pasada() {
        let (_d, file, p, mut conn) = setup();
        let full = line("m1", 1, "2026-09-25T10:00:00Z");
        let (a, b) = full.split_at(40);
        fs::write(&file, a).unwrap();
        assert_eq!(ingest_file(&mut conn, &p, &file).unwrap().lines, 0);
        let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
        writeln!(f, "{b}").unwrap();
        assert_eq!(ingest_file(&mut conn, &p, &file).unwrap().lines, 1);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 1);
    }

    #[test]
    fn archivo_truncado_se_relee_sin_duplicar() {
        let (_d, file, p, mut conn) = setup();
        let two = [
            line("m1", 1, "2026-09-25T10:00:00Z"),
            line("m2", 1, "2026-09-25T10:01:00Z"),
        ]
        .join("\n")
            + "\n";
        fs::write(&file, two).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        fs::write(&file, line("m1", 1, "2026-09-25T10:00:00Z") + "\n").unwrap();
        let r = ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(r.lines, 1, "se releyó desde el byte 0");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 2);
    }

    #[test]
    fn borrar_el_original_retira_sus_filas() {
        let (_d, file, p, mut conn) = setup();
        fs::write(&file, line("m1", 1, "2026-09-25T10:00:00Z") + "\n").unwrap();
        scan_all(
            &mut conn,
            &[Box::new(ClaudeCode::with_roots(p.log_roots()))],
        )
        .unwrap();
        fs::remove_file(&file).unwrap();
        scan_all(
            &mut conn,
            &[Box::new(ClaudeCode::with_roots(p.log_roots()))],
        )
        .unwrap();
        // La caché refleja solo los logs presentes (antes, «nada se borra solo»).
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 0);
    }

    #[test]
    fn grafias_de_una_ruta_de_windows_son_un_solo_proyecto() {
        let (_d, file, p, mut conn) = setup();
        // Claude Code toma el primer `cwd` de cada archivo: una sesión por archivo.
        let json_cwds = [
            r"C:\\Users\\x\\Repo",
            "c:/Users/x/Repo/",
            r"c:\\users\\X\\repo",
            r"C:\\Users\\x\\Repo\\.claude\\worktrees\\feat",
            "/home/x/Repo",
            "/home/x/repo",
        ];
        for (i, json_cwd) in json_cwds.iter().enumerate() {
            let session = format!("s{i}");
            let path = file.with_file_name(format!("{session}.jsonl"));
            let text = line(&format!("m{i}"), 1, "2026-09-25T10:00:00Z")
                .replace("\"s1\"", &format!("\"{session}\""))
                .replace("/h/Proyectos/AgentBoard", json_cwd);
            fs::write(&path, text + "\n").unwrap();
            ingest_file(&mut conn, &p, &path).unwrap();
        }

        let rows = crate::queries::list_projects(&conn, &Default::default()).unwrap();
        let mut seen: Vec<(String, String, i64)> =
            rows.into_iter().map(|r| (r.name, r.cwd, r.calls)).collect();
        seen.sort();
        assert_eq!(
            seen,
            vec![
                ("Repo".into(), "/home/x/Repo".into(), 1),
                ("Repo".into(), r"C:\Users\x\Repo".into(), 4),
                ("repo".into(), "/home/x/repo".into(), 1),
            ]
        );
    }

    #[test]
    fn sesiones_de_la_misma_carpeta_comparten_proyecto() {
        let (_d, file, p, mut conn) = setup();
        let other = line("m2", 1, "2026-09-25T10:00:00Z").replace("\"s1\"", "\"s2\"");
        fs::write(
            &file,
            line("m1", 1, "2026-09-25T10:00:00Z") + "\n" + &other + "\n",
        )
        .unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sessions"), 2);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM projects"), 1);
        let name: String = conn
            .query_row("SELECT name FROM projects", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "AgentBoard");
    }

    #[test]
    fn nombre_de_proyecto_y_worktrees() {
        assert_eq!(project_of("/h/Proyectos/AgentBoard").0, "AgentBoard");
        assert_eq!(
            project_of("/h/repo/.claude/worktrees/feat-x"),
            ("repo".into(), "/h/repo".into())
        );
        assert_eq!(project_of("C:\\Users\\r\\code\\app").0, "app");
    }

    #[test]
    fn documento_json_completo_se_lee_y_relee() {
        use crate::providers::gemini::Gemini;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("tmp");
        fs::create_dir_all(root.join("h").join("chats")).unwrap();
        let file = root.join("h").join("chats").join("antigua.json");
        let p = Gemini::with_roots(vec![root]);
        let mut conn = db::open_in_memory().unwrap();
        let msg = |id: &str, out: i64| {
            format!(
                r#"{{"id":"{id}","timestamp":"2026-09-24T11:00:05.000Z","type":"gemini","content":"ok","model":"gemini-2.5-pro","tokens":{{"input":100,"output":{out},"cached":0,"total":100}}}}"#
            )
        };
        // Compacto y sin salto de línea final: antes la ingesta no entregaba nada.
        let doc = format!(r#"{{"sessionId":"g-old","messages":[{}]}}"#, msg("m1", 10));
        fs::write(&file, &doc).unwrap();
        let r = ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!((r.lines, r.bad_lines), (1, 0));
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 1);
        let again = ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(again.lines, 0, "sin cambios no se relee");
        // Reescrito con un mensaje más (sigue sin salto final): se relee entero sin duplicar.
        let doc2 = format!(
            r#"{{"sessionId":"g-old","messages":[{},{}]}}"#,
            msg("m1", 10),
            msg("m2", 20)
        );
        fs::write(&file, &doc2).unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 2);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sessions"), 1);
    }

    #[test]
    fn documento_json_formateado_en_varias_lineas() {
        use crate::providers::gemini::Gemini;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("tmp");
        fs::create_dir_all(root.join("h").join("chats")).unwrap();
        let file = root.join("h").join("chats").join("antigua.json");
        let p = Gemini::with_roots(vec![root]);
        let mut conn = db::open_in_memory().unwrap();
        let doc = "{\n  \"sessionId\": \"g-old\",\n  \"messages\": [\n    {\"id\": \"m1\", \"timestamp\": \"2026-09-24T11:00:05.000Z\", \"type\": \"gemini\", \"content\": \"ok\", \"model\": \"gemini-2.5-pro\", \"tokens\": {\"input\": 100, \"output\": 10, \"cached\": 0, \"total\": 110}}\n  ]\n}\n";
        fs::write(&file, doc).unwrap();
        let r = ingest_file(&mut conn, &p, &file).unwrap();
        assert_eq!(
            (r.lines, r.bad_lines),
            (1, 0),
            "el documento se parsea entero"
        );
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 1);
    }

    #[test]
    fn no_guarda_texto_de_mensajes() {
        let (_d, file, p, mut conn) = setup();
        let l = line("m1", 1, "2026-09-25T10:00:00Z").replace(
            "\"content\":[]",
            "\"content\":[{\"type\":\"text\",\"text\":\"SECRETO\"}]",
        );
        fs::write(&file, l + "\n").unwrap();
        ingest_file(&mut conn, &p, &file).unwrap();
        let dump: String = conn
            .query_row(
                "SELECT group_concat(quote(message_id)||quote(activity)) FROM calls",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!dump.contains("SECRETO"));
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM events"), 0);
    }

    #[cfg(unix)]
    #[test]
    fn archivo_ilegible_avisa_con_la_ruta_sin_configurar_nada() {
        use std::os::unix::fs::PermissionsExt;
        let (_dir, file, p, mut conn) = setup();
        fs::write(&file, line("m1", 1, "2026-09-25T10:00:00Z") + "\n").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        if File::open(&file).is_ok() {
            return; // root ignora los permisos: no hay forma de provocar el error
        }
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(p)];
        let mut stats = ScanStats::default();
        let out = crate::telemetry::tests::captured(None, || {
            stats = scan_all(&mut conn, &providers).unwrap();
        });
        assert_eq!(stats.errors, 1);
        assert!(out.contains("WARN"), "{out}");
        assert!(out.contains(&file.display().to_string()), "{out}");
        assert!(out.contains("error leyendo"), "{out}");
    }

    #[test]
    fn la_ingesta_emite_spans_de_escaneo_recorrido_archivo_e_insercion() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/claude_code");
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(ClaudeCode::with_roots(vec![root]))];
        let mut conn = db::open_in_memory().unwrap();
        let spans = crate::telemetry::tests::closed_spans(|| {
            scan_all(&mut conn, &providers).unwrap();
        });
        let named = |n: &str| spans.iter().filter(|s| s.name == n).collect::<Vec<_>>();
        let scan = named("scan_all");
        assert_eq!(scan.len(), 1, "{spans:?}");
        assert_eq!(scan[0].num("files"), 2);
        assert!(scan[0].num("records") > 0);
        assert_eq!(scan[0].num("errors"), 0);
        assert_eq!(named("walk").len(), 1, "{spans:?}");
        assert_eq!(named("walk")[0].num("files"), 2);
        let files = named("ingest_file");
        assert_eq!(files.len(), 2, "{spans:?}");
        for f in &files {
            assert!(f.fields.contains_key("ruta"), "{f:?}");
            assert!(
                f.num("bytes") > 0 && f.num("lines") > 0 && f.num("records") > 0,
                "{f:?}"
            );
        }
        assert_eq!(named("ingest.tx").len(), 2, "{spans:?}");
    }

    // ---------------------------------------------------------------- carpetas ilegibles

    fn denied() -> std::io::Error {
        std::io::Error::from(std::io::ErrorKind::PermissionDenied)
    }

    /// Lista de verdad salvo las carpetas de `fail`, que fallan como sin permiso.
    fn failing(fail: Vec<PathBuf>) -> impl Fn(&Path) -> Entries {
        move |dir| {
            if fail.iter().any(|f| f == dir) {
                Err(denied())
            } else {
                list_dir(dir)
            }
        }
    }

    /// `raiz/a/x.jsonl`, `raiz/b/y.jsonl` y `raiz/z.jsonl`.
    fn tree() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("raiz");
        for sub in ["a", "b"] {
            fs::create_dir_all(root.join(sub)).unwrap();
        }
        for f in ["a/x.jsonl", "b/y.jsonl", "z.jsonl"] {
            fs::write(root.join(f), "").unwrap();
        }
        (dir, root)
    }

    #[test]
    fn el_recorrido_sin_errores_no_anota_carpetas() {
        let (_d, root) = tree();
        let w = walk_with(&root, &list_dir);
        assert_eq!(
            w.files,
            vec![
                root.join("a").join("x.jsonl"),
                root.join("b").join("y.jsonl"),
                root.join("z.jsonl")
            ]
        );
        assert!(w.unreadable.is_empty());
    }

    #[test]
    fn el_recorrido_anota_la_subcarpeta_que_no_pudo_leer_y_sigue_con_el_resto() {
        let (_d, root) = tree();
        let w = walk_with(&root, &failing(vec![root.join("a")]));
        assert_eq!(
            w.files,
            vec![root.join("b").join("y.jsonl"), root.join("z.jsonl")]
        );
        assert_eq!(w.unreadable, vec![root.join("a")]);
    }

    #[test]
    fn el_recorrido_anota_la_raiz_que_no_pudo_leer() {
        let (_d, root) = tree();
        let w = walk_with(&root, &failing(vec![root.clone()]));
        assert_eq!(
            w,
            Walk {
                files: vec![],
                unreadable: vec![root]
            }
        );
    }

    #[test]
    fn una_entrada_ilegible_deja_incompleta_su_carpeta() {
        let root = PathBuf::from("raiz");
        let file = root.join("x.jsonl");
        let list = |dir: &Path| -> Entries {
            assert_eq!(dir, Path::new("raiz"));
            Ok(vec![
                Ok((PathBuf::from("raiz").join("x.jsonl"), Kind::File)),
                Err(denied()),
            ])
        };
        let w = walk_with(&root, &list);
        assert_eq!(
            w,
            Walk {
                files: vec![file],
                unreadable: vec![root]
            }
        );
    }

    #[test]
    fn una_raiz_o_subcarpeta_que_no_existe_no_es_ilegible() {
        let (d, root) = tree();
        let missing = walk_with(&d.path().join("no-existe"), &list_dir);
        assert_eq!(missing, Walk::default());
        // Un archivo donde se esperaba una carpeta tampoco: no hay nada que leer.
        let not_dir = walk_with(&root.join("z.jsonl"), &list_dir);
        assert_eq!(not_dir, Walk::default());
        // Una subcarpeta borrada entre listar su padre y leerla.
        let gone = |dir: &Path| -> Entries {
            if dir == Path::new("raiz") {
                Ok(vec![Ok((PathBuf::from("raiz").join("ida"), Kind::Dir))])
            } else {
                Err(std::io::Error::from(std::io::ErrorKind::NotFound))
            }
        };
        assert_eq!(walk_with(Path::new("raiz"), &gone), Walk::default());
    }

    /// `p/a.jsonl` (sesión s1) y `q/b.jsonl` (s2), en carpetas distintas.
    fn two_dirs() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let (p, q) = (dir.path().join("p"), dir.path().join("q"));
        fs::create_dir_all(&p).unwrap();
        fs::create_dir_all(&q).unwrap();
        let (a, b) = (p.join("a.jsonl"), q.join("b.jsonl"));
        fs::write(
            &a,
            session_line("s1", "a1", "2026-09-25T10:00:00Z", "/h/uno"),
        )
        .unwrap();
        fs::write(
            &b,
            session_line("s2", "b1", "2026-09-26T10:00:00Z", "/h/dos"),
        )
        .unwrap();
        (dir, a, b)
    }

    fn scan_listing(
        conn: &mut Connection,
        root: &Path,
        list: &dyn Fn(&Path) -> Entries,
    ) -> ScanStats {
        let providers: Vec<Box<dyn Provider>> =
            vec![Box::new(ClaudeCode::with_roots(vec![root.to_path_buf()]))];
        scan(
            &mut Sink { conn, hooks: None },
            &providers,
            1,
            list,
            Retention::FollowLogs,
        )
        .unwrap()
    }

    #[test]
    fn una_carpeta_ilegible_no_retira_los_datos_de_sus_archivos() {
        let (dir, a, _b) = two_dirs();
        let root = dir.path();
        let mut conn = db::open_in_memory().unwrap();
        scan_listing(&mut conn, root, &list_dir);
        let before = dump(&conn);
        assert!(before.contains("a1") && before.contains("b1"), "{before}");

        let stats = scan_listing(&mut conn, root, &failing(vec![root.join("p")]));
        assert_eq!(dump(&conn), before, "subcarpeta ilegible");
        assert_eq!((stats.unreadable, stats.errors), (1, 0));
        let cc = &stats.by_provider["claude-code"];
        assert_eq!((cc.unreadable, cc.files, cc.errors), (1, 1, 0));

        let stats = scan_listing(&mut conn, root, &failing(vec![root.to_path_buf()]));
        assert_eq!(dump(&conn), before, "raíz ilegible");
        assert_eq!(stats.unreadable, 1);

        // Legible otra vez y el log de verdad ya no está: se retira (caché fiel a los logs).
        fs::remove_file(&a).unwrap();
        let stats = scan_listing(&mut conn, root, &list_dir);
        assert_eq!(stats.unreadable, 0);
        assert_eq!(dump(&conn), from_scratch(root));
    }

    #[test]
    fn una_carpeta_ilegible_avisa_con_el_recuento_por_proveedor_sin_la_ruta() {
        let (dir, _a, _b) = two_dirs();
        let root = dir.path();
        let mut conn = db::open_in_memory().unwrap();
        scan_listing(&mut conn, root, &list_dir);
        let one = failing(vec![root.join("p")]);
        let out = crate::telemetry::tests::captured(None, || {
            scan_listing(&mut conn, root, &one);
        });
        assert!(out.contains("carpetas=1"), "{out}");
        let fail = failing(vec![root.join("p"), root.join("q")]);
        let out = crate::telemetry::tests::captured(None, || {
            scan_listing(&mut conn, root, &fail);
        });
        assert!(out.contains("WARN"), "{out}");
        assert!(out.contains("claude-code"), "{out}");
        assert!(out.contains("carpetas=2"), "{out}");
        assert!(!out.contains(&root.display().to_string()), "{out}");
    }

    // ---------------------------------------------------------------- relectura dirigida ilegible

    /// Comprueba de verdad salvo las rutas de `fail`, que fallan con `kind`.
    fn probing(
        fail: Vec<PathBuf>,
        kind: std::io::ErrorKind,
    ) -> impl Fn(&Path) -> std::io::Result<bool> {
        move |path| {
            if fail.iter().any(|f| f == path) {
                Err(std::io::Error::from(kind))
            } else {
                is_file(path)
            }
        }
    }

    fn rescan_probing(
        conn: &mut Connection,
        root: &Path,
        given: &[&Path],
        probe: &dyn Fn(&Path) -> std::io::Result<bool>,
    ) -> ScanStats {
        let providers: Vec<Box<dyn Provider>> =
            vec![Box::new(ClaudeCode::with_roots(vec![root.to_path_buf()]))];
        scan_given(
            &mut Sink { conn, hooks: None },
            &providers,
            &paths(given),
            probe,
            Retention::FollowLogs,
        )
        .unwrap()
    }

    #[test]
    fn la_relectura_dirigida_no_retira_un_log_que_no_pudo_comprobar() {
        for kind in [
            std::io::ErrorKind::PermissionDenied,
            std::io::ErrorKind::Other,
        ] {
            let (dir, a, _b) = two_dirs();
            let root = dir.path();
            let mut conn = db::open_in_memory().unwrap();
            scan_dir(&mut conn, root);
            let before = dump(&conn);
            // Aunque ya no esté, si no se pudo comprobar no se sabe: se conserva.
            fs::remove_file(&a).unwrap();
            let stats = rescan_probing(&mut conn, root, &[&a], &probing(vec![a.clone()], kind));
            assert_eq!(dump(&conn), before, "{kind:?}");
            assert_eq!(
                (stats.unreadable, stats.errors, stats.files),
                (1, 0, 0),
                "{kind:?}"
            );

            // Comprobable otra vez: se retira como cualquier log borrado.
            let stats = rescan_probing(&mut conn, root, &[&a], &is_file);
            assert_eq!(stats.unreadable, 0);
            assert_eq!(dump(&conn), from_scratch(root), "{kind:?}");
        }
    }

    #[test]
    fn la_relectura_dirigida_retira_un_log_que_no_existe() {
        for kind in [
            std::io::ErrorKind::NotFound,
            std::io::ErrorKind::NotADirectory,
        ] {
            let (dir, a, _b) = two_dirs();
            let root = dir.path();
            let mut conn = db::open_in_memory().unwrap();
            scan_dir(&mut conn, root);
            fs::remove_file(&a).unwrap();
            let stats = rescan_probing(&mut conn, root, &[&a], &probing(vec![a.clone()], kind));
            assert_eq!((stats.unreadable, stats.errors), (0, 0), "{kind:?}");
            assert_eq!(dump(&conn), from_scratch(root), "{kind:?}");
        }
    }

    #[test]
    fn la_relectura_dirigida_retira_un_log_que_ya_no_es_un_archivo() {
        let (dir, a, _b) = two_dirs();
        let root = dir.path();
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, root);
        fs::remove_file(&a).unwrap();
        fs::create_dir(&a).unwrap();
        let stats = rescan_probing(&mut conn, root, &[&a], &is_file);
        assert_eq!((stats.unreadable, stats.errors, stats.files), (0, 0, 0));
        assert_eq!(dump(&conn), from_scratch(root));
    }

    #[test]
    fn la_relectura_dirigida_no_cuenta_lo_que_ningun_proveedor_reconoce() {
        let (dir, a, _b) = two_dirs();
        let root = dir.path();
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, root);
        let before = dump(&conn);
        let other = root.join("p/notas.txt");
        let probe = probing(vec![other.clone()], std::io::ErrorKind::PermissionDenied);
        let stats = rescan_probing(&mut conn, root, &[&other, &a], &probe);
        assert_eq!((stats.unreadable, stats.files), (0, 1));
        assert_eq!(dump(&conn), before);
    }

    #[test]
    fn un_archivo_relacionado_que_no_se_pudo_comprobar_se_relee_despues() {
        let (dir, a, b) = two_files(true);
        let root = dir.path();
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, root);
        // `a` encoge: su sesión se rehace y `b`, que la comparte, tendría que releerse.
        fs::write(
            &a,
            session_line("s1", "a1", "2026-09-25T10:00:00Z", "/h/uno"),
        )
        .unwrap();
        let probe = probing(vec![b.clone()], std::io::ErrorKind::PermissionDenied);
        let stats = rescan_probing(&mut conn, root, &[&a], &probe);
        assert_eq!((stats.unreadable, stats.errors), (1, 0));
        rescan_probing(&mut conn, root, &[&b], &is_file);
        assert_eq!(dump(&conn), from_scratch(root));
    }

    #[test]
    fn la_relectura_dirigida_avisa_de_lo_que_no_pudo_comprobar_sin_la_ruta() {
        let (dir, a, b) = two_dirs();
        let root = dir.path();
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, root);
        let probe = probing(
            vec![a.clone(), b.clone()],
            std::io::ErrorKind::PermissionDenied,
        );
        let out = crate::telemetry::tests::captured(None, || {
            rescan_probing(&mut conn, root, &[&a, &b], &probe);
        });
        assert!(out.contains("WARN"), "{out}");
        assert!(out.contains("archivos=2"), "{out}");
        assert!(!out.contains(&root.display().to_string()), "{out}");
        let out = crate::telemetry::tests::captured(None, || {
            rescan_probing(&mut conn, root, &[&a, &b], &is_file);
        });
        assert!(!out.contains("WARN"), "{out}");
    }

    // ---------------------------------------------------------------- sustitución sin identidad

    /// Fecha de modificación fija: `s` segundos después de una base cualquiera.
    fn set_mtime(path: &Path, s: u64) {
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_790_294_400 + s);
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }

    /// Reescribe `path` en el sitio (misma entrada: en Windows y en Unix conserva la identidad).
    fn overwrite(path: &Path, body: &str, mtime: u64) {
        fs::write(path, body).unwrap();
        set_mtime(path, mtime);
    }

    fn call_ids(conn: &Connection) -> Vec<String> {
        let mut stmt = conn
            .prepare("SELECT message_id FROM calls ORDER BY 1")
            .unwrap();
        let rows = stmt.query_map([], |r| r.get(0)).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    }

    fn lines(ids: &[&str]) -> String {
        ids.iter()
            .enumerate()
            .map(|(i, id)| line(id, 1, &format!("2026-09-25T10:0{i}:00Z")) + "\n")
            .collect()
    }

    fn claude_at(p: &ClaudeCode) -> Vec<Box<dyn Provider>> {
        vec![Box::new(ClaudeCode::with_roots(p.log_roots()))]
    }

    #[test]
    fn un_log_sustituido_por_otro_del_mismo_tamano_se_relee() {
        let (_d, file, p, mut conn) = setup();
        let providers = claude_at(&p);
        let (old, new) = (lines(&["m1", "m2"]), lines(&["m3", "m4"]));
        assert_eq!(old.len(), new.len());
        overwrite(&file, &old, 0);
        scan_all(&mut conn, &providers).unwrap();
        overwrite(&file, &new, 60);
        assert_eq!(scan_all(&mut conn, &providers).unwrap().lines, 2);
        assert_eq!(call_ids(&conn), ["m3", "m4"]);
        assert_eq!(dump(&conn), from_scratch(&p.log_roots()[0]));
    }

    #[test]
    fn un_log_sustituido_por_otro_mayor_se_relee_desde_el_principio() {
        let (_d, file, p, mut conn) = setup();
        let providers = claude_at(&p);
        overwrite(&file, &lines(&["m1"]), 0);
        scan_all(&mut conn, &providers).unwrap();
        // Misma fecha: lo delata el tamaño, no el reloj.
        overwrite(&file, &lines(&["m3", "m4", "m5"]), 0);
        assert_eq!(scan_all(&mut conn, &providers).unwrap().lines, 3);
        assert_eq!(call_ids(&conn), ["m3", "m4", "m5"]);
        assert_eq!(dump(&conn), from_scratch(&p.log_roots()[0]));
    }

    /// Impide abrir `path` mientras viva lo devuelto; `None` si el sistema no deja provocarlo.
    #[cfg(windows)]
    fn unopenable(path: &Path) -> Option<Box<dyn std::any::Any>> {
        use std::os::windows::fs::OpenOptionsExt;
        let held = File::options().read(true).share_mode(0).open(path).unwrap();
        Some(Box::new(held))
    }

    #[cfg(unix)]
    fn unopenable(path: &Path) -> Option<Box<dyn std::any::Any>> {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
        // root ignora los permisos: no hay forma de provocar el error.
        File::open(path)
            .is_err()
            .then(|| Box::new(()) as Box<dyn std::any::Any>)
    }

    #[test]
    fn un_log_que_no_se_puede_abrir_no_se_da_por_sustituido() {
        let (_d, file, p, mut conn) = setup();
        let providers = claude_at(&p);
        overwrite(&file, &lines(&["m1"]), 0);
        scan_all(&mut conn, &providers).unwrap();
        overwrite(&file, &lines(&["m1", "m2"]), 60);
        let Some(_held) = unopenable(&file) else {
            return;
        };
        assert_eq!(scan_all(&mut conn, &providers).unwrap().errors, 1);
        assert_eq!(call_ids(&conn), ["m1"]);
    }

    #[test]
    fn la_escritura_incremental_sigue_desde_el_cursor() {
        let (_d, file, p, mut conn) = setup();
        let providers = claude_at(&p);
        overwrite(&file, &lines(&["m1"]), 0);
        scan_all(&mut conn, &providers).unwrap();
        overwrite(&file, &lines(&["m1", "m2"]), 60);
        assert_eq!(
            scan_all(&mut conn, &providers).unwrap().lines,
            1,
            "solo lo añadido"
        );
        assert_eq!(call_ids(&conn), ["m1", "m2"]);
        // Solo cambia la fecha: ni se relee ni se retira nada.
        set_mtime(&file, 120);
        assert_eq!(scan_all(&mut conn, &providers).unwrap().lines, 0);
        assert_eq!(call_ids(&conn), ["m1", "m2"]);
    }

    // ---------------------------------------------------------------- bajas en OpenCode

    const OC_SCHEMA: &str = "CREATE TABLE session (id TEXT PRIMARY KEY, parent_id TEXT,
          directory TEXT NOT NULL, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL);
        CREATE TABLE message (id TEXT PRIMARY KEY, session_id TEXT NOT NULL,
          time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, data TEXT NOT NULL);
        CREATE TABLE part (id TEXT PRIMARY KEY, message_id TEXT NOT NULL,
          session_id TEXT NOT NULL, time_created INTEGER NOT NULL,
          time_updated INTEGER NOT NULL, data TEXT NOT NULL);";

    /// Base sintética de OpenCode en `root` con una llamada por sesión: `(sesión, mensaje,
    /// tokens de salida, time_updated)`.
    fn opencode_db(root: &Path, rows: &[(&str, &str, i64, i64)]) {
        let path = root.join("opencode.db");
        let _ = fs::remove_file(&path);
        let oc = Connection::open(&path).unwrap();
        oc.execute_batch(OC_SCHEMA).unwrap();
        for (session, msg, out, updated) in rows {
            oc.execute(
                "INSERT OR REPLACE INTO session VALUES (?1, NULL, '/p', 1790000000000, ?2)",
                params![session, updated],
            )
            .unwrap();
            let data = format!(
                r#"{{"role":"assistant","providerID":"anthropic","modelID":"claude-sonnet-4-5",
                    "tokens":{{"input":10,"output":{out},"reasoning":0,"cache":{{"read":0,"write":0}}}},
                    "time":{{"created":1790000000500}}}}"#
            );
            oc.execute(
                "INSERT INTO message VALUES (?1, ?2, 1790000000500, ?3, ?4)",
                params![msg, session, updated, data],
            )
            .unwrap();
        }
    }

    fn opencode_at(root: &Path) -> Vec<Box<dyn Provider>> {
        vec![Box::new(crate::providers::opencode::OpenCode::with_roots(
            vec![root.to_path_buf()],
        ))]
    }

    fn opencode_from_scratch(root: &Path) -> String {
        let mut conn = db::open_in_memory().unwrap();
        scan_all(&mut conn, &opencode_at(root)).unwrap();
        dump(&conn)
    }

    #[test]
    fn una_sesion_borrada_en_opencode_se_retira() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let providers = opencode_at(&root);
        opencode_db(
            &root,
            &[
                ("s1", "m1", 5, 1790000009000),
                ("s2", "m2", 5, 1790000005000),
            ],
        );
        let mut conn = db::open_in_memory().unwrap();
        scan_all(&mut conn, &providers).unwrap();
        assert_eq!(call_ids(&conn), ["m1", "m2"]);
        let oc = Connection::open(root.join("opencode.db")).unwrap();
        oc.execute_batch(
            "DELETE FROM message WHERE session_id = 's2'; DELETE FROM session WHERE id = 's2';",
        )
        .unwrap();
        drop(oc);
        scan_all(&mut conn, &providers).unwrap();
        assert_eq!(call_ids(&conn), ["m1"]);
        assert_eq!(dump(&conn), opencode_from_scratch(&root));
    }

    #[test]
    fn una_base_de_opencode_restaurada_con_marcas_anteriores_se_relee_de_cero() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let providers = opencode_at(&root);
        opencode_db(&root, &[("s1", "m1", 80, 1790000009000)]);
        let mut conn = db::open_in_memory().unwrap();
        scan_all(&mut conn, &providers).unwrap();
        // Copia anterior: la misma sesión y el mismo mensaje, con otros tokens y marcas antiguas.
        opencode_db(&root, &[("s1", "m1", 40, 1790000003000)]);
        scan_all(&mut conn, &providers).unwrap();
        let out: i64 = conn
            .query_row("SELECT output_tokens FROM calls", [], |r| r.get(0))
            .unwrap();
        assert_eq!(out, 40);
        assert_eq!(dump(&conn), opencode_from_scratch(&root));
    }

    #[test]
    fn una_base_de_opencode_ilegible_no_retira_nada() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let providers = opencode_at(&root);
        opencode_db(&root, &[("s1", "m1", 5, 1790000009000)]);
        let mut conn = db::open_in_memory().unwrap();
        scan_all(&mut conn, &providers).unwrap();
        let before = dump(&conn);
        fs::write(root.join("opencode.db"), "no es una base SQLite").unwrap();
        let stats = scan_all(&mut conn, &providers).unwrap();
        assert_eq!(stats.errors, 1);
        assert_eq!(dump(&conn), before);
    }

    #[test]
    fn opencode_sin_bajas_sigue_desde_el_cursor() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let providers = opencode_at(&root);
        opencode_db(
            &root,
            &[
                ("s1", "m1", 5, 1790000001000),
                ("s2", "m2", 5, 1790000009000),
            ],
        );
        let mut conn = db::open_in_memory().unwrap();
        scan_all(&mut conn, &providers).unwrap();
        let again = scan_all(&mut conn, &providers).unwrap();
        // Solo la ventana de solape (la sesión y el mensaje más recientes), no la base entera.
        assert_eq!(again.records, 3, "{again:?}");
        assert_eq!(call_ids(&conn), ["m1", "m2"]);
    }

    // ---------------------------------------------------------------- conservar el historial

    fn claude_in(dir: &Path) -> Vec<Box<dyn Provider>> {
        vec![Box::new(ClaudeCode::with_roots(vec![dir.to_path_buf()]))]
    }

    /// Escaneo completo con «Conservar el historial» activado.
    fn keep(conn: &mut Connection, providers: &[Box<dyn Provider>]) -> ScanStats {
        keep_listing(conn, providers, &list_dir)
    }

    fn keep_listing(
        conn: &mut Connection,
        providers: &[Box<dyn Provider>],
        list: &dyn Fn(&Path) -> Entries,
    ) -> ScanStats {
        scan(
            &mut Sink { conn, hooks: None },
            providers,
            1,
            list,
            Retention::KeepHistory,
        )
        .unwrap()
    }

    /// Relectura dirigida de `path` con «Conservar el historial» activado.
    fn keep_path(conn: &mut Connection, dir: &Path, path: &Path) -> ScanStats {
        scan_given(
            &mut Sink { conn, hooks: None },
            &claude_in(dir),
            &paths(&[path]),
            &is_file,
            Retention::KeepHistory,
        )
        .unwrap()
    }

    /// Enlaces de sesión a archivos que ya no se rastrean (no debe quedar ninguno).
    fn dangling_links(conn: &Connection) -> i64 {
        count(
            conn,
            "SELECT COUNT(*) FROM session_files WHERE file NOT IN (SELECT id FROM file_state)",
        )
    }

    /// Escaneo completo con «Conservar el historial» dos veces: la segunda pasada ya descarta los
    /// proyectos sin sesiones (lo hace cualquier escaneo completo), y el volcado queda estable.
    fn keep_settled(conn: &mut Connection, providers: &[Box<dyn Provider>]) -> String {
        keep(conn, providers);
        keep(conn, providers);
        dump(conn)
    }

    /// Lo que daría leer a la vez los logs de `files` (nombre, contenido) en `p/`, ya estable.
    fn union_of(files: &[(&str, String)]) -> String {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("p");
        fs::create_dir_all(&p).unwrap();
        for (name, body) in files {
            fs::write(p.join(name), body).unwrap();
        }
        keep_settled(&mut db::open_in_memory().unwrap(), &claude_in(dir.path()))
    }

    #[test]
    fn con_conservar_un_log_borrado_deja_de_rastrearse_y_sus_datos_se_quedan() {
        for shared in [false, true] {
            let (dir, _a, b) = two_files(shared);
            let providers = claude_in(dir.path());
            let mut conn = db::open_in_memory().unwrap();
            let before = keep_settled(&mut conn, &providers);
            fs::remove_file(&b).unwrap();
            let stats = keep(&mut conn, &providers);
            assert_eq!(dump(&conn), before, "compartida: {shared}");
            assert_ne!(before, from_scratch(dir.path()), "{shared}");
            assert_eq!(stats.records, 0, "{shared}");
            assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 1);
            assert_eq!(dangling_links(&conn), 0, "{shared}");
            // Ya no se rastrea: las pasadas siguientes no lo miran ni retiran nada.
            keep(&mut conn, &providers);
            assert_eq!(dump(&conn), before, "{shared}");
            // Desactivar la opción no borra lo conservado (solo «Reconstruir caché»).
            scan_all(&mut conn, &providers).unwrap();
            assert_eq!(dump(&conn), before, "desactivado, {shared}");
        }
    }

    #[test]
    fn con_conservar_un_log_borrado_que_vuelve_se_relee_sin_duplicar() {
        let (dir, _a, b) = two_files(true);
        let providers = claude_in(dir.path());
        let mut conn = db::open_in_memory().unwrap();
        let before = keep_settled(&mut conn, &providers);
        let body = fs::read_to_string(&b).unwrap();
        fs::remove_file(&b).unwrap();
        keep(&mut conn, &providers);
        fs::write(&b, body).unwrap();
        let stats = keep(&mut conn, &providers);
        assert!(stats.records > 0, "{stats:?}");
        assert_eq!(keep_settled(&mut conn, &providers), before);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 2);
    }

    #[test]
    fn con_conservar_la_relectura_dirigida_de_un_log_borrado_no_retira_nada() {
        for shared in [false, true] {
            let (dir, _a, b) = two_files(shared);
            let mut conn = db::open_in_memory().unwrap();
            let before = keep_settled(&mut conn, &claude_in(dir.path()));
            fs::remove_file(&b).unwrap();
            keep_path(&mut conn, dir.path(), &b);
            assert_eq!(dump(&conn), before, "compartida: {shared}");
            assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 1);
            assert_eq!(dangling_links(&conn), 0);
        }
    }

    #[test]
    fn con_conservar_una_carpeta_ilegible_sigue_rastreando_sus_archivos() {
        let (dir, _a, _b) = two_dirs();
        let root = dir.path();
        let providers = claude_in(root);
        let mut conn = db::open_in_memory().unwrap();
        let before = keep_settled(&mut conn, &providers);
        let stats = keep_listing(&mut conn, &providers, &failing(vec![root.join("p")]));
        assert_eq!((stats.unreadable, stats.errors), (1, 0));
        assert_eq!(dump(&conn), before);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 2);
        // Legible otra vez: sigue desde su cursor, sin releer nada.
        assert_eq!(keep(&mut conn, &providers).records, 0);
        assert_eq!(dump(&conn), before);
    }

    #[test]
    fn con_conservar_un_log_rotado_guarda_lo_anterior_y_anade_lo_nuevo_sin_duplicar() {
        for shared in [false, true] {
            let (dir, a, b) = two_files(shared);
            let providers = claude_in(dir.path());
            let mut conn = db::open_in_memory().unwrap();
            keep(&mut conn, &providers);
            let old = fs::read_to_string(&b).unwrap();
            let new = session_line("s3", "c1", "2026-09-27T09:00:00Z", "/h/tres");
            let tmp = b.with_extension("tmp");
            fs::write(&tmp, &new).unwrap();
            fs::rename(&tmp, &b).unwrap();
            keep(&mut conn, &providers);
            let union = union_of(&[
                ("a.jsonl", fs::read_to_string(&a).unwrap()),
                ("b-anterior.jsonl", old),
                ("b.jsonl", new),
            ]);
            assert_eq!(dump(&conn), union, "compartida: {shared}");
            assert_eq!(dangling_links(&conn), 0);
            // El log sustituido solo queda enlazado a lo que trae ahora.
            let linked: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM session_files WHERE session_id <> 's3'
                       AND file = (SELECT id FROM file_state WHERE path = ?1)",
                    [b.to_string_lossy()],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(linked, 0, "{shared}");
            // Lo nuevo queda leído hasta el final: la pasada siguiente no relee nada.
            assert_eq!(keep(&mut conn, &providers).records, 0, "{shared}");
            assert_eq!(dump(&conn), union, "{shared}");
        }
    }

    #[test]
    fn con_conservar_un_log_truncado_no_pierde_ni_duplica_filas() {
        for shared in [false, true] {
            let (dir, _a, b) = two_files(shared);
            let providers = claude_in(dir.path());
            let mut conn = db::open_in_memory().unwrap();
            let before = keep_settled(&mut conn, &providers);
            let first = fs::read_to_string(&b)
                .unwrap()
                .lines()
                .next()
                .unwrap()
                .to_string()
                + "\n";
            fs::write(&b, first).unwrap();
            let stats = keep(&mut conn, &providers);
            assert!(stats.records > 0, "se relee: {stats:?}");
            assert_eq!(
                keep_settled(&mut conn, &providers),
                before,
                "compartida: {shared}"
            );
        }
    }

    #[test]
    fn con_conservar_la_relectura_dirigida_de_un_log_rotado_tambien_conserva() {
        let (dir, a, b) = two_files(true);
        let mut conn = db::open_in_memory().unwrap();
        keep(&mut conn, &claude_in(dir.path()));
        let old = fs::read_to_string(&b).unwrap();
        let new = session_line("s3", "c1", "2026-09-27T09:00:00Z", "/h/tres");
        let tmp = b.with_extension("tmp");
        fs::write(&tmp, &new).unwrap();
        fs::rename(&tmp, &b).unwrap();
        keep_path(&mut conn, dir.path(), &b);
        let union = union_of(&[
            ("a.jsonl", fs::read_to_string(&a).unwrap()),
            ("b-anterior.jsonl", old),
            ("b.jsonl", new),
        ]);
        assert_eq!(dump(&conn), union);
    }

    #[test]
    fn con_conservar_una_sesion_borrada_en_opencode_se_queda() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let providers = opencode_at(&root);
        opencode_db(
            &root,
            &[
                ("s1", "m1", 5, 1790000009000),
                ("s2", "m2", 5, 1790000005000),
            ],
        );
        let mut conn = db::open_in_memory().unwrap();
        let first = keep(&mut conn, &providers);
        let before = dump(&conn);
        let oc = Connection::open(root.join("opencode.db")).unwrap();
        oc.execute_batch(
            "DELETE FROM message WHERE session_id = 's2'; DELETE FROM session WHERE id = 's2';",
        )
        .unwrap();
        drop(oc);
        keep(&mut conn, &providers);
        assert_eq!(call_ids(&conn), ["m1", "m2"]);
        assert_eq!(dump(&conn), before);
        // La sesión borrada deja de rastrearse: no vuelve a forzar una relectura entera.
        assert_eq!(
            count(
                &conn,
                "SELECT COUNT(*) FROM session_files WHERE session_id = 's2'"
            ),
            0
        );
        let again = keep(&mut conn, &providers);
        assert!(again.records < first.records, "{again:?}");
        assert_eq!(dump(&conn), before);
    }

    #[test]
    fn con_conservar_una_base_de_opencode_restaurada_se_relee_sin_perder_sesiones() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let providers = opencode_at(&root);
        opencode_db(
            &root,
            &[
                ("s1", "m1", 80, 1790000009000),
                ("s2", "m2", 5, 1790000008000),
            ],
        );
        let mut conn = db::open_in_memory().unwrap();
        keep(&mut conn, &providers);
        // Copia anterior sin s2 y con m1 en un estado previo: lo leído de m1 se actualiza.
        opencode_db(&root, &[("s1", "m1", 40, 1790000003000)]);
        keep(&mut conn, &providers);
        assert_eq!(call_ids(&conn), ["m1", "m2"]);
        let out: i64 = conn
            .query_row(
                "SELECT output_tokens FROM calls WHERE message_id = 'm1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(out, 40);
    }
}
