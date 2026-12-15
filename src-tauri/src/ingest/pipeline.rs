//! Tubería de lectura en paralelo y escritura en orden, por lotes.

use super::read::{read_file, ParsedFile};
use super::state::{is_unchanged, FileState, Seen};
use super::write::{write_file, WriteContext};
use super::ScanStats;
use crate::providers::Provider;
use anyhow::{anyhow, Result};
use rusqlite::Connection;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Condvar, Mutex};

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
pub(super) struct Sink<'a> {
    pub(super) conn: &'a mut Connection,
    pub(super) hooks: Option<&'a mut dyn BatchHooks>,
}

impl Sink<'_> {
    pub(super) fn committed(&mut self, touched: &crate::derived::Touched) -> Result<()> {
        match self.hooks.as_deref_mut() {
            Some(h) => h.committed(self.conn, touched),
            None => Ok(()),
        }
    }

    pub(super) fn waiting(&mut self) -> Result<()> {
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

/// Lee los archivos con cambios con varios hilos y los escribe en el orden de `found`, por lotes.
pub(super) fn read_and_write(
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

#[cfg(test)]
#[path = "pipeline_tests.rs"]
mod tests;
