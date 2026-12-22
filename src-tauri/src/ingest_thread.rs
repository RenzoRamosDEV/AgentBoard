//! Hilo de ingesta: el único escritor de la base. Es dueño de la conexión de escritura y atiende
//! por canal los escaneos (inicial y del vigilante, que se agrupan), las sincronizaciones de
//! precios, que se aplican entre dos lotes aunque haya un escaneo en curso, y las reconstrucciones de la caché
//! (pedidas por el usuario o tras detectar una base dañada). Tras cada `COMMIT` sube la
//! generación de datos, que invalida la caché de resultados.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use crate::db::{CacheMode, Checkpoint, ReadPool, SharedReaders, Storage, Target};
use crate::derived::Touched;
use crate::ingest::{self, BatchHooks, Retention, ScanStats};
use crate::pricing::source::{CatalogState, PricingStatus};
use crate::project_merge::ProjectMerge;
use crate::providers::Provider;
use anyhow::Result;
use rusqlite::Connection;
use std::collections::{BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Quién pide el escaneo: decide qué aviso recibe la interfaz al terminar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origen {
    EscaneoInicial,
    Vigilante,
}

/// Respuesta de un trabajo a quien lo pidió.
pub type Reply = Sender<Result<(), String>>;

/// Trabajos del escritor.
pub enum Job {
    Scan(Origen),
    /// Relectura dirigida de los archivos que avisó el vigilante.
    Rescan(BTreeSet<PathBuf>),
    /// Sincroniza los precios con el catálogo candidato o con el vigente.
    SincronizarPrecios {
        candidate: Option<CatalogState>,
        reply: Option<Reply>,
    },
    /// Vacía la caché (en el modo pedido o, sin él, el actual) y vuelve a leer todos los logs.
    Reconstruir(Option<CacheMode>, Option<Reply>),
    /// Qué hacer en los escaneos siguientes con lo leído de logs que desaparecen.
    Retencion(Retention),
    /// Fusiones de proyectos vigentes: se aplican a la caché y a lo que se lea después.
    Fusiones(Vec<ProjectMerge>, Option<Reply>),
}

/// Contador que sube tras cada transacción confirmada por el escritor (lote, precios…). Una
/// lectura hecha con la misma generación de principio a fin ve los mismos datos.
#[derive(Debug, Default)]
pub struct DataGeneration(AtomicU64);

impl DataGeneration {
    pub fn get(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    fn bump(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }

    #[cfg(test)]
    pub fn bump_for_tests(&self) {
        self.bump();
    }
}

/// Estado de la reconstrucción de la caché, para la interfaz.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum RebuildStatus {
    Idle,
    Running,
    Done,
    Failed { error: String },
}

type StatusListener = dyn Fn(&RebuildStatus) + Send + Sync;

/// Estado de la reconstrucción en curso (pedida o por una base dañada) y a quién avisar de cada
/// cambio. El aviso se hace con el estado bloqueado, así llegan en orden; no puede consultarlo.
pub struct RebuildTracker {
    status: Mutex<RebuildStatus>,
    listener: Mutex<Option<Box<StatusListener>>>,
}

impl Default for RebuildTracker {
    fn default() -> Self {
        Self {
            status: Mutex::new(RebuildStatus::Idle),
            listener: Mutex::new(None),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl RebuildTracker {
    pub fn status(&self) -> RebuildStatus {
        lock(&self.status).clone()
    }

    pub fn on_change(&self, f: impl Fn(&RebuildStatus) + Send + Sync + 'static) {
        *lock(&self.listener) = Some(Box::new(f));
    }

    /// Cambia el estado y avisa, salvo que ya fuera ese.
    fn set(&self, next: RebuildStatus) {
        let mut status = lock(&self.status);
        if *status != next {
            *status = next;
            self.notify(&status);
        }
    }

    /// Pasa a «en curso» si no lo estaba ya; devuelve si lo hizo.
    fn try_start(&self) -> bool {
        let mut status = lock(&self.status);
        if *status == RebuildStatus::Running {
            return false;
        }
        *status = RebuildStatus::Running;
        self.notify(&status);
        true
    }

    /// Fin de la relectura que sigue a vaciar la caché.
    fn scan_finished(&self, error: Option<&anyhow::Error>) {
        self.set(match error {
            None => RebuildStatus::Done,
            Some(e) => RebuildStatus::Failed {
                error: format!("{e:#}"),
            },
        });
    }

    fn notify(&self, status: &RebuildStatus) {
        if let Some(f) = lock(&self.listener).as_ref() {
            f(status);
        }
    }
}

/// Para pedir trabajos al hilo de ingesta desde cualquier hebra.
#[derive(Clone)]
pub struct IngestHandle {
    jobs: Sender<Job>,
    tracker: Arc<RebuildTracker>,
}

impl IngestHandle {
    /// Encola un escaneo. Si el hilo ya terminó no hay nada que hacer.
    pub fn request(&self, origen: Origen) {
        let _ = self.jobs.send(Job::Scan(origen));
    }

    /// Encola la relectura dirigida de `paths` (del vigilante).
    pub fn rescan(&self, paths: BTreeSet<PathBuf>) {
        let _ = self.jobs.send(Job::Rescan(paths));
    }

    /// Sincroniza los precios con el catálogo vigente y espera a que estén confirmados (bloquea:
    /// desde un comando, dentro de `spawn_blocking`).
    pub fn sync_prices(&self) -> Result<(), String> {
        self.send_price_job(None)
    }

    /// Confirma los precios y costes y publica el catálogo en el propio escritor.
    pub fn apply_catalog(&self, candidate: CatalogState) -> Result<(), String> {
        self.send_price_job(Some(candidate))
    }

    fn send_price_job(&self, candidate: Option<CatalogState>) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.jobs
            .send(Job::SincronizarPrecios {
                candidate,
                reply: Some(tx),
            })
            .map_err(|_| "el hilo de ingesta no está en marcha".to_string())?;
        rx.recv()
            .map_err(|_| "el hilo de ingesta no respondió".to_string())?
    }

    /// Reconstruye la caché en `mode` (o en el actual) y espera a que esté vacía y lista; el
    /// escaneo completo sigue después y avisa con `ingest://done`.
    pub fn rebuild(&self, mode: Option<CacheMode>) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.jobs
            .send(Job::Reconstruir(mode, Some(tx)))
            .map_err(|_| "el hilo de ingesta no está en marcha".to_string())?;
        rx.recv()
            .map_err(|_| "el hilo de ingesta no respondió".to_string())?
    }

    /// Reconstrucción pedida por el usuario: como `rebuild(None)`, pero si ya hay una en curso
    /// no lanza otra.
    pub fn rebuild_cache(&self) -> Result<(), String> {
        if !self.tracker.try_start() {
            return Ok(());
        }
        self.rebuild(None).inspect_err(|e| {
            // Si el hilo no llegó a atenderla, nadie más la da por fallida.
            if self.tracker.status() == RebuildStatus::Running {
                self.tracker.set(RebuildStatus::Failed { error: e.clone() });
            }
        })
    }

    /// Fusiones vigentes para los escaneos siguientes, sin esperar (al arrancar).
    pub fn set_merges(&self, merges: Vec<ProjectMerge>) {
        let _ = self.jobs.send(Job::Fusiones(merges, None));
    }

    /// Aplica las fusiones a la caché y espera a que estén confirmadas (bloquea: desde un
    /// comando, dentro de `spawn_blocking`).
    pub fn apply_merges(&self, merges: Vec<ProjectMerge>) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.jobs
            .send(Job::Fusiones(merges, Some(tx)))
            .map_err(|_| "el hilo de ingesta no está en marcha".to_string())?;
        rx.recv()
            .map_err(|_| "el hilo de ingesta no respondió".to_string())?
    }

    pub fn rebuild_status(&self) -> RebuildStatus {
        self.tracker.status()
    }

    /// Avisa a `f` de cada cambio del estado de la reconstrucción.
    pub fn on_rebuild_status(&self, f: impl Fn(&RebuildStatus) + Send + Sync + 'static) {
        self.tracker.on_change(f);
    }

    /// Fija la política de los escaneos siguientes (los ya encolados también la usan).
    pub fn set_retention(&self, retention: Retention) {
        let _ = self.jobs.send(Job::Retencion(retention));
    }

    /// Si `e` es de una base dañada, pide reconstruir la caché (sin esperar).
    pub fn report(&self, e: &anyhow::Error) {
        if crate::db::is_corruption(e) {
            tracing::warn!(
                "agentboard: la caché está dañada; se reconstruye desde los logs: {e:#}"
            );
            let _ = self.jobs.send(Job::Reconstruir(None, None));
        }
    }
}

/// Lo que posee el escritor: la base, el conjunto de lectores que publica y a quién avisa.
struct WriterState {
    storage: Storage,
    readers: SharedReaders,
    on_change: Box<OnChange>,
    catalog: CatalogSync,
    retention: Retention,
}

/// De dónde saca el escritor el catálogo vigente.
type CatalogSource = dyn Fn() -> Arc<CatalogState> + Send;

/// Sincronización de `prices` con el catálogo vigente, recordando con qué catálogo se hizo la
/// última: un catálogo nuevo cambia el origen y la fecha que muestra la vista Precios aunque no
/// cambie ningún precio, así que también se avisa.
struct CatalogSync {
    current: Box<CatalogSource>,
    synced: PricingStatus,
}

impl CatalogSync {
    fn of_current() -> Self {
        Self {
            current: Box::new(crate::pricing::source::current),
            synced: crate::pricing::source::current().status(),
        }
    }

    /// Sincroniza en `conn` y devuelve si escribió algo o si el catálogo es otro.
    fn sync(&mut self, conn: &Connection) -> Result<bool> {
        let catalog = (self.current)();
        self.sync_state(conn, &catalog)
    }

    fn sync_state(&mut self, conn: &Connection, catalog: &CatalogState) -> Result<bool> {
        let wrote = crate::pricing::sync_prices(conn, &catalog.catalog)?;
        let changed = catalog.status() != self.synced;
        self.synced = catalog.status();
        Ok(wrote || changed)
    }
}

/// Aviso tras cada transacción confirmada con cambios: generación nueva y lo que cambió.
type OnChange = dyn FnMut(u64, &Touched) + Send;

impl WriterState {
    /// Sube la generación y, si cambió algo, avisa.
    fn changed(&mut self, generation: &DataGeneration, touched: &Touched) {
        generation.bump();
        if !touched.is_empty() {
            (self.on_change)(generation.get(), touched);
        }
    }

    fn sync_prices(
        &mut self,
        candidate: Option<CatalogState>,
        reply: Option<Reply>,
        generation: &DataGeneration,
    ) {
        sync_catalog(
            &mut self.catalog,
            &self.storage.writer,
            candidate,
            reply,
            generation,
            &mut *self.on_change,
        );
        checkpoint_after_write(&self.storage.writer, &self.storage.target, &self.readers);
    }
}

pub struct IngestThread;

impl IngestThread {
    /// Lanza el hilo con la conexión de escritura y un único conjunto de proveedores para toda la
    /// vida de la app (el estado entre líneas se conserva entre escaneos). `on_done` se llama
    /// tras cada escaneo.
    pub fn spawn(
        storage: Storage,
        readers: SharedReaders,
        providers: Vec<Box<dyn Provider>>,
        generation: Arc<DataGeneration>,
        on_done: impl FnMut(Origen, &ScanStats) + Send + 'static,
    ) -> IngestHandle {
        Self::spawn_with_changes(storage, readers, providers, generation, on_done, |_, _| {})
    }

    /// `spawn` avisando a `on_change` tras cada transacción confirmada con cambios, con la
    /// generación nueva y lo que cambió.
    pub fn spawn_with_changes(
        storage: Storage,
        readers: SharedReaders,
        providers: Vec<Box<dyn Provider>>,
        generation: Arc<DataGeneration>,
        on_done: impl FnMut(Origen, &ScanStats) + Send + 'static,
        on_change: impl FnMut(u64, &Touched) + Send + 'static,
    ) -> IngestHandle {
        let (tx, rx) = mpsc::channel();
        let state = WriterState {
            storage,
            readers,
            on_change: Box::new(on_change),
            catalog: CatalogSync::of_current(),
            retention: Retention::default(),
        };
        let tracker = Arc::new(RebuildTracker::default());
        let shared = tracker.clone();
        std::thread::spawn(move || run(rx, state, &providers, &generation, &shared, on_done));
        IngestHandle { jobs: tx, tracker }
    }
}

/// Lo que el escritor atiende entre lotes de un escaneo: precios en el momento; los escaneos y
/// reconstrucciones pedidos mientras tanto, al terminar.
struct Between<'a> {
    rx: &'a Receiver<Job>,
    catalog: &'a mut CatalogSync,
    generation: &'a DataGeneration,
    deferred: &'a mut VecDeque<Job>,
    on_change: &'a mut OnChange,
    target: &'a Target,
    readers: &'a SharedReaders,
}

impl Between<'_> {
    fn changed(&mut self, touched: &Touched) {
        self.generation.bump();
        if !touched.is_empty() {
            (self.on_change)(self.generation.get(), touched);
        }
    }
}

impl BatchHooks for Between<'_> {
    fn committed(&mut self, conn: &mut Connection, touched: &Touched) -> Result<()> {
        checkpoint_after_write(conn, self.target, self.readers);
        self.changed(touched);
        self.waiting(conn)
    }

    fn waiting(&mut self, conn: &mut Connection) -> Result<()> {
        while let Ok(job) = self.rx.try_recv() {
            match job {
                Job::SincronizarPrecios { candidate, reply } => {
                    sync_catalog(
                        self.catalog,
                        conn,
                        candidate,
                        reply,
                        self.generation,
                        self.on_change,
                    );
                    checkpoint_after_write(conn, self.target, self.readers);
                }
                Job::Fusiones(merges, reply) => {
                    apply_merges(conn, merges, reply, self.generation, self.on_change);
                }
                other => self.deferred.push_back(other),
            }
        }
        Ok(())
    }
}

/// Aplica el candidato antes de publicarlo. Avisa de los cambios antes de responder, para que
/// las consultas iniciadas tras la respuesta usen la nueva generación.
fn sync_catalog(
    catalog: &mut CatalogSync,
    conn: &Connection,
    candidate: Option<CatalogState>,
    reply: Option<Reply>,
    generation: &DataGeneration,
    on_change: &mut OnChange,
) {
    let result = match candidate {
        Some(state) => catalog
            .sync_state(conn, &state)
            .inspect(|_| crate::pricing::source::set_current(state)),
        None => catalog.sync(conn),
    };
    match &result {
        Ok(true) => {
            generation.bump();
            on_change(generation.get(), &Touched::everything());
        }
        Ok(false) => {}
        Err(e) => tracing::error!("agentboard: no se pudieron sincronizar los precios: {e:#}"),
    }
    if let Some(reply) = reply {
        let _ = reply.send(result.map(|_| ()).map_err(|e| format!("{e:#}")));
    }
}

/// Publica las fusiones para la ingesta y las aplica a la caché en una transacción; avisa solo si
/// cambió algo, antes de responder.
fn apply_merges(
    conn: &Connection,
    merges: Vec<ProjectMerge>,
    reply: Option<Reply>,
    generation: &DataGeneration,
    on_change: &mut OnChange,
) {
    crate::project_merge::set_current(merges.clone());
    let result = conn
        .unchecked_transaction()
        .map_err(anyhow::Error::from)
        .and_then(|tx| {
            let changed = crate::project_merge::apply(&tx, &merges)?;
            tx.commit()?;
            Ok(changed)
        });
    match &result {
        Ok(true) => {
            generation.bump();
            on_change(generation.get(), &Touched::everything());
        }
        Ok(false) => {}
        Err(e) => tracing::error!("agentboard: no se pudieron aplicar las fusiones: {e:#}"),
    }
    if let Some(reply) = reply {
        let _ = reply.send(result.map(|_| ()).map_err(|e| format!("{e:#}")));
    }
}

/// Lo que se espera, como mucho, a que terminen las consultas que aún usan la caché en disco
/// antes de dar por imposible su borrado (el siguiente arranque lo reintenta).
const RELEASE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Vacía la caché: crea la base nueva (borrando antes los archivos si había caché en disco),
/// aplica los precios, publica sus lectores (las consultas en curso terminan con los anteriores)
/// y suelta la anterior. El escaneo completo lo hace después el llamador.
fn rebuild(
    state: &mut WriterState,
    mode: Option<CacheMode>,
    generation: &DataGeneration,
) -> Result<()> {
    let mode = mode.unwrap_or_else(|| state.storage.mode.clone());
    if let CacheMode::Disco(old) = state.storage.mode.clone() {
        // Windows no deja borrar una base abierta: se sueltan antes el escritor y los lectores
        // publicados, pasando por una base vacía en memoria.
        // Las consultas en curso conservan los anteriores: se espera a que terminen.
        let old_readers = Arc::downgrade(&*state.readers.read().unwrap_or_else(|e| e.into_inner()));
        let placeholder = Storage::open(CacheMode::Memoria)?;
        publish(state, Arc::new(placeholder.readers(1)?));
        state.storage = placeholder;
        crate::db::delete_cache_files_when_released(&old, &old_readers, RELEASE_TIMEOUT);
    }
    let storage = Storage::open(mode)?;
    state.catalog.sync(&storage.writer)?;
    publish(state, Arc::new(storage.readers(ReadPool::SIZE)?));
    state.storage = storage;
    state.changed(generation, &Touched::everything());
    Ok(())
}

/// Publica los lectores de la base vigente; las consultas en curso terminan con los anteriores.
fn publish(state: &WriterState, pool: Arc<ReadPool>) {
    match state.readers.write() {
        Ok(mut current) => *current = pool,
        Err(poisoned) => *poisoned.into_inner() = pool,
    }
}

/// Comprueba el WAL entre lotes aunque haya trabajo en cola.
fn checkpoint_after_write(conn: &Connection, target: &Target, readers: &SharedReaders) {
    let pool = readers.read().unwrap_or_else(|e| e.into_inner()).clone();
    match pool.checkpoint_under_pressure(conn, target) {
        Ok(Checkpoint::Busy) => {
            tracing::warn!("agentboard: un lector ajeno al pool impide truncar el WAL")
        }
        Ok(_) => {}
        Err(e) => tracing::warn!("agentboard: falló el checkpoint del WAL: {e:#}"),
    }
}

/// Intenta truncar un WAL grande durante el reposo. Solo hay temporizador si quedó pendiente.
fn recv_idle(rx: &Receiver<Job>, storage: &Storage) -> Option<Job> {
    match rx.try_recv() {
        Ok(job) => return Some(job),
        Err(TryRecvError::Disconnected) => return None,
        Err(TryRecvError::Empty) => {}
    }
    loop {
        match crate::db::checkpoint_if_large(&storage.writer, &storage.target) {
            Ok(Checkpoint::Busy) => {}
            Ok(_) => return rx.recv().ok(),
            Err(e) => {
                tracing::warn!("agentboard: falló el checkpoint del WAL: {e:#}");
                return rx.recv().ok();
            }
        }
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(job) => return Some(job),
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Lectura pendiente: un escaneo completo o la relectura dirigida de unas rutas.
enum Pending {
    Full(Origen),
    Paths(BTreeSet<PathBuf>),
}

impl Pending {
    /// Une otra petición: las rutas se suman, un escaneo completo absorbe las relecturas y el
    /// escaneo inicial tiene prioridad para el aviso.
    fn absorb(self, other: Pending) -> Pending {
        match (self, other) {
            (Pending::Paths(mut a), Pending::Paths(b)) => {
                a.extend(b);
                Pending::Paths(a)
            }
            (Pending::Full(a), Pending::Full(b)) => Pending::Full(
                if a == Origen::EscaneoInicial || b == Origen::EscaneoInicial {
                    Origen::EscaneoInicial
                } else {
                    a
                },
            ),
            (Pending::Full(o), Pending::Paths(_)) | (Pending::Paths(_), Pending::Full(o)) => {
                Pending::Full(o)
            }
        }
    }

    fn origen(&self) -> Origen {
        match self {
            Pending::Full(o) => *o,
            Pending::Paths(_) => Origen::Vigilante,
        }
    }

    fn into_job(self) -> Job {
        match self {
            Pending::Full(o) => Job::Scan(o),
            Pending::Paths(p) => Job::Rescan(p),
        }
    }
}

/// Atiende trabajos hasta que se cierra el canal. Los escaneos y relecturas acumulados se agrupan
/// en una pasada (son idempotentes); el escaneo inicial tiene prioridad para el aviso.
fn run(
    rx: Receiver<Job>,
    mut state: WriterState,
    providers: &[Box<dyn Provider>],
    generation: &DataGeneration,
    tracker: &RebuildTracker,
    mut on_done: impl FnMut(Origen, &ScanStats),
) {
    let mut deferred: VecDeque<Job> = VecDeque::new();
    // Vaciada la caché, la siguiente lectura completa termina la reconstrucción.
    let mut rebuilding = false;
    loop {
        let Some(job) = deferred
            .pop_front()
            .or_else(|| recv_idle(&rx, &state.storage))
        else {
            return;
        };
        let mut pending = match job {
            Job::Scan(origen) => Pending::Full(origen),
            Job::Rescan(paths) => Pending::Paths(paths),
            Job::SincronizarPrecios { candidate, reply } => {
                state.sync_prices(candidate, reply, generation);
                continue;
            }
            Job::Retencion(r) => {
                state.retention = r;
                continue;
            }
            Job::Fusiones(merges, reply) => {
                apply_merges(
                    &state.storage.writer,
                    merges,
                    reply,
                    generation,
                    &mut *state.on_change,
                );
                continue;
            }
            Job::Reconstruir(mode, reply) => {
                tracker.set(RebuildStatus::Running);
                let result = rebuild(&mut state, mode, generation);
                if let Err(e) = &result {
                    tracing::error!("agentboard: no se pudo reconstruir la caché: {e:#}");
                    tracker.set(RebuildStatus::Failed {
                        error: format!("{e:#}"),
                    });
                }
                let ok = result.is_ok();
                rebuilding |= ok;
                if let Some(reply) = reply {
                    let _ = reply.send(result.map_err(|e| format!("{e:#}")));
                }
                if ok {
                    deferred.push_front(Job::Scan(Origen::EscaneoInicial));
                }
                continue;
            }
        };
        // Agrupa los escaneos y relecturas pendientes; precios y reconstrucciones van antes.
        let mut later = VecDeque::new();
        for job in deferred.drain(..).chain(rx.try_iter()) {
            match job {
                Job::Scan(o) => pending = pending.absorb(Pending::Full(o)),
                Job::Rescan(paths) => pending = pending.absorb(Pending::Paths(paths)),
                Job::Retencion(r) => state.retention = r,
                Job::SincronizarPrecios { candidate, reply } => {
                    state.sync_prices(candidate, reply, generation)
                }
                Job::Fusiones(merges, reply) => apply_merges(
                    &state.storage.writer,
                    merges,
                    reply,
                    generation,
                    &mut *state.on_change,
                ),
                other => later.push_back(other),
            }
        }
        if !later.is_empty() {
            // Una reconstrucción pendiente va primero; la lectura pedida se hace después.
            deferred = later;
            deferred.push_back(pending.into_job());
            continue;
        }
        let origen = pending.origen();
        let mut hooks = Between {
            rx: &rx,
            catalog: &mut state.catalog,
            generation,
            deferred: &mut deferred,
            on_change: &mut *state.on_change,
            target: &state.storage.target,
            readers: &state.readers,
        };
        let conn = &mut state.storage.writer;
        let result = match &pending {
            Pending::Full(_) => {
                ingest::scan_with_hooks(conn, providers, &mut hooks, state.retention)
            }
            Pending::Paths(paths) => {
                ingest::scan_paths_with_hooks(conn, providers, paths, &mut hooks, state.retention)
            }
        };
        match result {
            Ok(stats) => {
                on_done(origen, &stats);
                if std::mem::take(&mut rebuilding) {
                    tracker.scan_finished(None);
                }
            }
            Err(e) => {
                tracing::error!(?origen, "agentboard: falló el escaneo: {e:#}");
                if crate::db::is_corruption(&e) {
                    tracing::warn!(
                        "agentboard: la caché está dañada; se reconstruye desde los logs"
                    );
                    deferred.push_front(Job::Reconstruir(None, None));
                } else if std::mem::take(&mut rebuilding) {
                    tracker.scan_finished(Some(&e));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::providers::{CallRec, Provider, Record, SessionRec};
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::Duration;

    const WAIT: Duration = Duration::from_secs(20);

    /// Aviso de «empiezo a parsear» y permiso para seguir.
    type Gate = (Mutex<mpsc::Sender<String>>, Mutex<mpsc::Receiver<()>>);

    /// Proveedor de prueba: cada línea `<id>` es una sesión con una llamada. Si tiene `gate`,
    /// avisa al empezar a parsear las líneas que empiezan por `espera` y espera permiso.
    struct Fake {
        root: PathBuf,
        gate: Option<Gate>,
        delay: Duration,
    }

    impl Provider for Fake {
        fn id(&self) -> &'static str {
            "fake"
        }
        fn name(&self) -> &'static str {
            "Fake"
        }
        fn log_roots(&self) -> Vec<PathBuf> {
            vec![self.root.clone()]
        }
        fn matches(&self, path: &Path) -> bool {
            path.extension().is_some_and(|e| e == "log")
        }
        fn parse_line(&self, _path: &Path, line: &str) -> anyhow::Result<Vec<Record>> {
            std::thread::sleep(self.delay);
            if let (Some((started, proceed)), true) = (&self.gate, line.starts_with("espera")) {
                started.lock().unwrap().send(line.to_string()).unwrap();
                proceed.lock().unwrap().recv().unwrap();
            }
            Ok(vec![
                Record::Session(SessionRec {
                    id: format!("s-{line}"),
                    cwd: None,
                    git_branch: None,
                    ts: 1,
                    is_subagent: false,
                }),
                Record::Call(CallRec {
                    message_id: line.to_string(),
                    session_id: format!("s-{line}"),
                    ts: 1,
                    model: "claude-sonnet-4-5".into(),
                    input_tokens: 1_000_000,
                    ..Default::default()
                }),
            ])
        }
    }

    struct Fixture {
        _dir: tempfile::TempDir,
        root: PathBuf,
        target: db::Target,
    }

    fn fixture(files: &[(&str, &str)]) -> (Fixture, Storage) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("logs");
        std::fs::create_dir_all(&root).unwrap();
        for (name, body) in files {
            std::fs::write(root.join(name), body).unwrap();
        }
        let storage = Storage::open(CacheMode::Disco(dir.path().join("cache.sqlite"))).unwrap();
        (
            Fixture {
                _dir: dir,
                root,
                target: storage.target.clone(),
            },
            storage,
        )
    }

    fn readers_of(storage: &Storage) -> SharedReaders {
        Arc::new(std::sync::RwLock::new(Arc::new(
            storage.readers(1).unwrap(),
        )))
    }

    fn spawn(
        storage: Storage,
        providers: Vec<Box<dyn Provider>>,
        generation: Arc<DataGeneration>,
        on_done: impl FnMut(Origen, &ScanStats) + Send + 'static,
    ) -> IngestHandle {
        let readers = readers_of(&storage);
        IngestThread::spawn(storage, readers, providers, generation, on_done)
    }

    fn fake(fx: &Fixture) -> Vec<Box<dyn Provider>> {
        vec![Box::new(Fake {
            root: fx.root.clone(),
            gate: None,
            delay: Duration::ZERO,
        })]
    }

    fn calls(fx: &Fixture) -> i64 {
        db::ReadPool::open(&fx.target, 1)
            .unwrap()
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM calls", [], |r| r.get(0))?))
            .unwrap()
    }

    /// Precio de entrada de `claude-sonnet-4-5` (el modelo del proveedor de prueba) en el catálogo.
    fn sonnet_catalog_input() -> f64 {
        crate::pricing::source::current()
            .catalog
            .resolve("claude-sonnet-4-5")
            .unwrap()
            .rates[0]
    }

    /// Cambia por fuera del escritor el precio guardado de `claude-sonnet-4-5`, como una caché de
    /// otra versión: la siguiente sincronización tiene que reescribirlo.
    fn tamper_sonnet_price(fx: &Fixture) {
        let db::Target::File(path) = &fx.target else {
            unreachable!("la caché del fixture está en disco")
        };
        rusqlite::Connection::open(path)
            .unwrap()
            .execute(
                "UPDATE prices SET input = 99 WHERE model = 'claude-sonnet-4-5'",
                [],
            )
            .unwrap();
    }

    fn group_of(fx: &Fixture, id: i64) -> (String, String) {
        db::ReadPool::open(&fx.target, 1)
            .unwrap()
            .with(|c| {
                Ok(c.query_row(
                    "SELECT repo_root, name FROM projects WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .unwrap()
    }

    #[test]
    fn las_fusiones_se_aplican_en_la_cache_y_avisan_solo_si_cambian() {
        let _current = crate::project_merge::lock_current_for_tests();
        let (fx, writer) = fixture(&[]);
        writer
            .writer
            .execute_batch(
                "INSERT INTO projects (id,name,cwd,repo_root) VALUES
                   (1,'a','/hilo/a','/hilo/a'),(2,'b','/hilo/b','/hilo/b');",
            )
            .unwrap();
        let generation = Arc::new(DataGeneration::default());
        let handle = spawn(writer, Vec::new(), generation.clone(), |_, _| {});
        let merges = vec![crate::project_merge::ProjectMerge {
            from: "/hilo/b".into(),
            from_name: "b".into(),
            into: "/hilo/a".into(),
            into_name: "a".into(),
        }];

        let before = generation.get();
        handle.apply_merges(merges.clone()).unwrap();
        assert!(generation.get() > before);
        assert_eq!(group_of(&fx, 2), ("/hilo/a".into(), "a".into()));
        assert_eq!(crate::project_merge::current(), merges);

        let merged = generation.get();
        handle.apply_merges(merges).unwrap();
        assert_eq!(generation.get(), merged);

        handle.apply_merges(Vec::new()).unwrap();
        assert!(generation.get() > merged);
        assert_eq!(group_of(&fx, 2), ("/hilo/b".into(), "b".into()));
        assert_eq!(crate::project_merge::current(), vec![]);
    }

    #[test]
    fn el_escaneo_inicial_avisa_con_sus_estadisticas() {
        let (fx, writer) = fixture(&[("a.log", "m1\nm2\n")]);
        let (tx, rx) = mpsc::channel();
        let handle = spawn(
            writer,
            fake(&fx),
            Default::default(),
            move |origen, stats| {
                tx.send((origen, stats.clone())).unwrap();
            },
        );
        handle.request(Origen::EscaneoInicial);
        let (origen, stats) = rx.recv_timeout(WAIT).unwrap();
        assert_eq!(origen, Origen::EscaneoInicial);
        assert_eq!((stats.files, stats.records, stats.errors), (1, 4, 0));
        assert_eq!(calls(&fx), 2);
    }

    #[test]
    fn el_escritor_conserva_el_historial_solo_si_se_le_pide() {
        for (retention, full, given) in [(None, 1, 0), (Some(Retention::KeepHistory), 2, 2)] {
            let (fx, writer) = fixture(&[("a.log", "m1\n"), ("b.log", "m2\n")]);
            let (tx, rx) = mpsc::channel();
            let handle = spawn(writer, fake(&fx), Default::default(), move |_, _| {
                tx.send(()).unwrap();
            });
            if let Some(r) = retention {
                handle.set_retention(r);
            }
            handle.request(Origen::EscaneoInicial);
            rx.recv_timeout(WAIT).unwrap();
            std::fs::remove_file(fx.root.join("b.log")).unwrap();
            handle.request(Origen::Vigilante);
            rx.recv_timeout(WAIT).unwrap();
            assert_eq!(calls(&fx), full, "escaneo completo, {retention:?}");
            std::fs::remove_file(fx.root.join("a.log")).unwrap();
            handle.rescan([fx.root.join("a.log")].into());
            rx.recv_timeout(WAIT).unwrap();
            assert_eq!(calls(&fx), given, "relectura dirigida, {retention:?}");
        }
    }

    #[test]
    fn la_retencion_pedida_tras_un_escaneo_encolado_vale_para_el() {
        let (fx, mut writer) = fixture(&[("a.log", "m1\n"), ("b.log", "m2\n")]);
        crate::ingest::scan_all(&mut writer.writer, &fake(&fx)).unwrap();
        std::fs::remove_file(fx.root.join("b.log")).unwrap();
        let done = run_jobs(
            &fx,
            writer,
            vec![
                Job::Scan(Origen::Vigilante),
                Job::Retencion(Retention::KeepHistory),
            ],
        );
        assert_eq!(done.len(), 1);
        assert_eq!(calls(&fx), 2);
    }

    #[test]
    fn las_peticiones_acumuladas_se_agrupan_en_un_escaneo() {
        let (fx, writer) = fixture(&[("a.log", "m1\n")]);
        let (tx, rx) = mpsc::channel();
        tx.send(Job::Scan(Origen::Vigilante)).unwrap();
        tx.send(Job::Scan(Origen::EscaneoInicial)).unwrap();
        tx.send(Job::Scan(Origen::Vigilante)).unwrap();
        drop(tx);
        let mut done = Vec::new();
        let readers = readers_of(&writer);
        let writer = WriterState {
            storage: writer,
            readers,
            on_change: Box::new(|_, _| {}),
            catalog: CatalogSync::of_current(),
            retention: Retention::default(),
        };
        run(
            rx,
            writer,
            &fake(&fx),
            &DataGeneration::default(),
            &RebuildTracker::default(),
            |origen, _| done.push(origen),
        );
        assert_eq!(
            done,
            vec![Origen::EscaneoInicial],
            "un escaneo, con el aviso inicial"
        );
    }

    fn run_jobs(fx: &Fixture, writer: Storage, jobs: Vec<Job>) -> Vec<(Origen, ScanStats)> {
        let (tx, rx) = mpsc::channel();
        for job in jobs {
            tx.send(job).unwrap();
        }
        drop(tx);
        let mut done = Vec::new();
        let readers = readers_of(&writer);
        let writer = WriterState {
            storage: writer,
            readers,
            on_change: Box::new(|_, _| {}),
            catalog: CatalogSync::of_current(),
            retention: Retention::default(),
        };
        run(
            rx,
            writer,
            &fake(fx),
            &DataGeneration::default(),
            &RebuildTracker::default(),
            |origen, stats| done.push((origen, stats.clone())),
        );
        done
    }

    fn rescan(paths: &[&Path]) -> Job {
        Job::Rescan(paths.iter().map(|p| p.to_path_buf()).collect())
    }

    #[test]
    fn las_relecturas_pendientes_se_unen_en_una_pasada_dirigida() {
        let (fx, writer) = fixture(&[("a.log", "m1\n"), ("b.log", "m2\n"), ("c.log", "m3\n")]);
        let (a, b) = (fx.root.join("a.log"), fx.root.join("b.log"));
        let done = run_jobs(&fx, writer, vec![rescan(&[&a]), rescan(&[&b, &a])]);
        assert_eq!(done.len(), 1, "una pasada");
        let (origen, stats) = &done[0];
        assert_eq!(*origen, Origen::Vigilante);
        assert!(!stats.full, "relectura dirigida");
        assert_eq!(stats.files, 2, "a y b, sin c");
        assert_eq!(calls(&fx), 2);
    }

    #[test]
    fn un_escaneo_completo_pendiente_absorbe_las_relecturas() {
        let (fx, writer) = fixture(&[("a.log", "m1\n"), ("b.log", "m2\n"), ("c.log", "m3\n")]);
        let (a, b) = (fx.root.join("a.log"), fx.root.join("b.log"));
        let done = run_jobs(
            &fx,
            writer,
            vec![rescan(&[&a]), Job::Scan(Origen::Vigilante), rescan(&[&b])],
        );
        assert_eq!(done.len(), 1, "una pasada");
        assert!(done[0].1.full);
        assert_eq!(done[0].1.files, 3);
        assert_eq!(calls(&fx), 3);
    }

    #[test]
    fn un_commit_sin_cambios_no_avisa_y_los_precios_avisan_de_todo() {
        let (fx, storage) = fixture(&[("a.log", "m1\n")]);
        let readers = readers_of(&storage);
        let (done_tx, done_rx) = mpsc::channel();
        let (change_tx, change_rx) = mpsc::channel();
        let handle = IngestThread::spawn_with_changes(
            storage,
            readers,
            fake(&fx),
            Default::default(),
            move |_, s| done_tx.send(s.clone()).unwrap(),
            move |generation, touched| change_tx.send((generation, touched.clone())).unwrap(),
        );
        handle.request(Origen::EscaneoInicial);
        done_rx.recv_timeout(WAIT).unwrap();
        let (generation, touched) = change_rx.recv_timeout(WAIT).unwrap();
        assert!(generation >= 1);
        assert_eq!(touched.agents, ["fake".to_string()].into());
        assert!(!touched.all);
        // Media línea: se lee el archivo y se confirma su estado, pero no hay datos nuevos.
        use std::io::Write;
        std::fs::OpenOptions::new()
            .append(true)
            .open(fx.root.join("a.log"))
            .unwrap()
            .write_all(b"m2")
            .unwrap();
        handle.rescan([fx.root.join("a.log")].into());
        let stats = done_rx.recv_timeout(WAIT).unwrap();
        assert_eq!(stats.records, 0);
        assert!(change_rx.try_recv().is_err(), "sin cambios no se avisa");
        tamper_sonnet_price(&fx);
        handle.sync_prices().unwrap();
        let (_, touched) = change_rx.recv_timeout(WAIT).unwrap();
        assert!(touched.all, "los precios pueden cambiar todo");
    }

    #[test]
    fn el_wal_grande_se_trunca_cuando_el_escritor_queda_libre_y_no_hay_lectores() {
        let (fx, storage) = fixture(&[("a.log", "m1\n")]);
        let path = match &storage.mode {
            CacheMode::Disco(p) => p.clone(),
            CacheMode::Memoria => unreachable!(),
        };
        let wal = || {
            std::fs::metadata(format!("{}-wal", path.display()))
                .map(|m| m.len())
                .unwrap_or(0)
        };
        const LIMIT: u64 = 8 * 1024 * 1024;
        // Un lector a mitad de su lectura mientras llega un lote de 10 MiB: el WAL no se reinicia.
        let (hold_tx, hold_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<()>();
        let target = fx.target.clone();
        let holder = std::thread::spawn(move || {
            db::ReadPool::open(&target, 1)
                .unwrap()
                .with(|c| {
                    c.execute_batch("BEGIN")?;
                    let _: i64 = c.query_row("SELECT COUNT(*) FROM calls", [], |r| r.get(0))?;
                    ready_tx.send(()).ok();
                    hold_rx.recv().ok();
                    c.execute_batch("COMMIT")?;
                    Ok(())
                })
                .unwrap();
        });
        ready_rx.recv().unwrap();
        storage
            .writer
            .execute_batch(
                "CREATE TABLE junk (b BLOB);
                 BEGIN;
                 WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 160)
                   INSERT INTO junk SELECT randomblob(65536) FROM n;
                 COMMIT;",
            )
            .unwrap();
        let (tx, rx) = mpsc::channel();
        let handle = spawn(storage, fake(&fx), Default::default(), move |_, _| {
            tx.send(()).unwrap();
        });
        handle.request(Origen::EscaneoInicial);
        rx.recv_timeout(WAIT).unwrap();
        assert!(wal() > LIMIT, "con el lector abierto no se puede");
        hold_tx.send(()).unwrap();
        holder.join().unwrap();
        // El siguiente trabajo no escribe nada (archivo sin cambios), pero deja al escritor libre.
        handle.rescan([fx.root.join("a.log")].into());
        rx.recv_timeout(WAIT).unwrap();
        let deadline = std::time::Instant::now() + WAIT;
        while wal() > LIMIT {
            assert!(
                std::time::Instant::now() < deadline,
                "el WAL sigue en {}",
                wal()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn los_precios_se_aplican_entre_lotes_de_un_escaneo_en_curso() {
        let (fx, writer) = fixture(&[("a.log", "m1\n"), ("b.log", "espera\n")]);
        let (started_tx, started_rx) = mpsc::channel();
        let (proceed_tx, proceed_rx) = mpsc::channel();
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake {
            root: fx.root.clone(),
            gate: Some((Mutex::new(started_tx), Mutex::new(proceed_rx))),
            delay: Duration::ZERO,
        })];
        let (done_tx, done_rx) = mpsc::channel();
        let generation = Arc::new(DataGeneration::default());
        let handle = spawn(writer, providers, generation.clone(), move |_, s| {
            done_tx.send(s.clone()).unwrap();
        });
        handle.request(Origen::EscaneoInicial);
        assert_eq!(started_rx.recv_timeout(WAIT).unwrap(), "espera");
        // Espera a que a.log esté confirmado: el trabajo llega con el escritor ya esperando a b.log.
        let deadline = std::time::Instant::now() + WAIT;
        while calls(&fx) < 1 {
            assert!(std::time::Instant::now() < deadline, "a.log no se confirmó");
            std::thread::sleep(Duration::from_millis(10));
        }
        // El escaneo está parado a mitad (b.log): la sincronización de precios no espera a que acabe.
        tamper_sonnet_price(&fx);
        let (reply_tx, reply_rx) = mpsc::channel();
        let h = handle.clone();
        std::thread::spawn(move || reply_tx.send(h.sync_prices()).unwrap());
        assert_eq!(reply_rx.recv_timeout(WAIT).unwrap(), Ok(()));
        let cost: f64 = db::ReadPool::open(&fx.target, 1)
            .unwrap()
            .with(|c| Ok(c.query_row("SELECT SUM(cost_usd) FROM calls", [], |r| r.get(0))?))
            .unwrap();
        assert!(
            (cost - sonnet_catalog_input()).abs() < 1e-9,
            "m1 ya con el precio del catálogo: {cost}"
        );
        proceed_tx.send(()).unwrap();
        let stats = done_rx.recv_timeout(WAIT).unwrap();
        assert_eq!((stats.files, stats.errors), (2, 0));
        assert_eq!(calls(&fx), 2, "sin perder ni duplicar");
    }

    #[test]
    fn la_generacion_sube_tras_cada_commit_y_no_antes() {
        let files: Vec<(String, String)> = (0..5)
            .map(|i| (format!("{i}.log"), format!("m{i}\n")))
            .collect();
        let refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let (fx, mut writer) = fixture(&refs);
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake {
            root: fx.root.clone(),
            gate: None,
            delay: Duration::from_millis(30),
        })];
        let generation = DataGeneration::default();
        let (dummy_tx, rx) = mpsc::channel();
        let mut deferred = VecDeque::new();
        struct Check<'a> {
            inner: Between<'a>,
            fx: &'a Fixture,
            seen: Vec<(u64, i64)>,
        }
        impl BatchHooks for Check<'_> {
            fn committed(&mut self, conn: &mut Connection, touched: &Touched) -> Result<()> {
                let before = self.inner.generation.get();
                let visible = calls(self.fx);
                self.inner.committed(conn, touched)?;
                self.seen
                    .push((self.inner.generation.get() - before, visible));
                Ok(())
            }
            fn waiting(&mut self, conn: &mut Connection) -> Result<()> {
                self.inner.waiting(conn)
            }
        }
        let mut catalog = CatalogSync::of_current();
        let readers = readers_of(&writer);
        let mut check = Check {
            inner: Between {
                rx: &rx,
                catalog: &mut catalog,
                generation: &generation,
                deferred: &mut deferred,
                on_change: &mut |_, _| {},
                target: &fx.target,
                readers: &readers,
            },
            fx: &fx,
            seen: Vec::new(),
        };
        crate::ingest::scan_with_hooks(
            &mut writer.writer,
            &providers,
            &mut check,
            Retention::FollowLogs,
        )
        .unwrap();
        drop(dummy_tx);
        let seen = check.seen;
        assert!(!seen.is_empty());
        // Cada aviso llega con el lote ya visible para un lector, y sube la generación en 1.
        let mut last = 0;
        for (bumped, visible) in &seen {
            assert_eq!(*bumped, 1);
            assert!(*visible > last, "{seen:?}");
            last = *visible;
        }
        assert_eq!(generation.get(), seen.len() as u64);
        assert_eq!(last, 5);
    }

    fn corrupt() -> anyhow::Error {
        anyhow::Error::new(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT),
            Some("database disk image is malformed".into()),
        ))
        .context("falló la consulta")
    }

    #[test]
    fn una_base_danada_se_reconstruye_y_la_app_sigue() {
        assert!(db::is_corruption(&corrupt()));
        assert!(!db::is_corruption(&anyhow::anyhow!("otro error")));
        let (fx, storage) = fixture(&[("a.log", "m1\nm2\n")]);
        let readers = readers_of(&storage);
        let (tx, rx) = mpsc::channel();
        let handle = IngestThread::spawn(
            storage,
            readers.clone(),
            fake(&fx),
            Default::default(),
            move |origen, stats| tx.send((origen, stats.records)).unwrap(),
        );
        handle.request(Origen::EscaneoInicial);
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), (Origen::EscaneoInicial, 4));
        // Sin retener los lectores viejos: en Windows impedirían borrar la caché.
        let before = Arc::downgrade(&crate::commands::current(&readers).unwrap());
        // Un lector se encuentra la base dañada: se pide reconstruir y se relee todo.
        handle.report(&corrupt());
        handle.report(&anyhow::anyhow!("un error cualquiera no reconstruye"));
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), (Origen::EscaneoInicial, 4));
        let after = crate::commands::current(&readers).unwrap();
        assert!(
            !std::ptr::eq(before.as_ptr(), Arc::as_ptr(&after)),
            "lectores nuevos"
        );
        assert_eq!(calls(&fx), 2);
        assert!(
            rx.recv_timeout(Duration::from_millis(300)).is_err(),
            "una sola reconstrucción"
        );
    }

    /// Volcado de los datos importados por un lector del conjunto vigente.
    fn snapshot(readers: &SharedReaders) -> String {
        crate::commands::current(readers)
            .unwrap()
            .with(|c| {
                let mut stmt = c.prepare(
                    "SELECT message_id, session_id, ts, cost_usd, day FROM calls ORDER BY 1",
                )?;
                let rows = stmt
                    .query_map([], |r| {
                        Ok(format!(
                            "{}|{}|{}|{}|{}",
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, i64>(2)?,
                            r.get::<_, f64>(3)?,
                            r.get::<_, i64>(4)?
                        ))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                Ok(rows.join("\n"))
            })
            .unwrap()
    }

    #[test]
    fn reconstruir_en_memoria_o_en_disco_deja_los_mismos_datos() {
        let (fx, storage) = fixture(&[("a.log", "m1\nm2\n"), ("b.log", "m3\n")]);
        let path = match &storage.mode {
            CacheMode::Disco(p) => p.clone(),
            CacheMode::Memoria => unreachable!(),
        };
        let readers = readers_of(&storage);
        let (tx, rx) = mpsc::channel();
        let handle = IngestThread::spawn(
            storage,
            readers.clone(),
            fake(&fx),
            Default::default(),
            move |origen, stats| tx.send((origen, stats.records)).unwrap(),
        );
        handle.request(Origen::EscaneoInicial);
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), (Origen::EscaneoInicial, 6));
        let reference = snapshot(&readers);

        // A memoria: la caché en disco desaparece y los datos se vuelven a leer.
        handle.rebuild(Some(CacheMode::Memoria)).unwrap();
        assert!(!path.exists(), "caché borrada");
        for suffix in ["-wal", "-shm"] {
            assert!(!PathBuf::from(format!("{}{suffix}", path.display())).exists());
        }
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), (Origen::EscaneoInicial, 6));
        assert_eq!(snapshot(&readers), reference);

        // De vuelta a disco: se crea y se rellena.
        handle
            .rebuild(Some(CacheMode::Disco(path.clone())))
            .unwrap();
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), (Origen::EscaneoInicial, 6));
        assert!(path.exists());
        assert_eq!(snapshot(&readers), reference);
        assert_eq!(calls(&fx), 3, "en el archivo nuevo");
    }

    #[test]
    fn pasar_a_memoria_con_una_consulta_en_curso_borra_la_cache_al_terminar_esta() {
        let (fx, storage) = fixture(&[("a.log", "m1\n")]);
        let path = match &storage.mode {
            CacheMode::Disco(p) => p.clone(),
            CacheMode::Memoria => unreachable!(),
        };
        let readers = readers_of(&storage);
        let (tx, rx) = mpsc::channel();
        let handle = IngestThread::spawn(
            storage,
            readers.clone(),
            fake(&fx),
            Default::default(),
            move |origen, _| tx.send(origen).unwrap(),
        );
        handle.request(Origen::EscaneoInicial);
        rx.recv_timeout(WAIT).unwrap();
        // Una consulta que empezó antes del cambio conserva los lectores de la base en disco.
        let in_flight = crate::commands::current(&readers).unwrap();
        let finished = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let query = {
            let finished = finished.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(200));
                finished.store(true, std::sync::atomic::Ordering::SeqCst);
                drop(in_flight);
            })
        };
        handle.rebuild(Some(CacheMode::Memoria)).unwrap();
        assert!(finished.load(std::sync::atomic::Ordering::SeqCst));
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let file = PathBuf::from(format!("{}{suffix}", path.display()));
            assert!(!file.exists(), "{}", file.display());
        }
        query.join().unwrap();
    }

    #[test]
    fn las_consultas_responden_durante_la_reconstruccion() {
        let files: Vec<(String, String)> = (0..20)
            .map(|i| (format!("{i}.log"), format!("m{i}\n")))
            .collect();
        let refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let (fx, storage) = fixture(&refs);
        let readers = readers_of(&storage);
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake {
            root: fx.root.clone(),
            gate: None,
            delay: Duration::from_millis(20),
        })];
        let (tx, rx) = mpsc::channel();
        let handle = IngestThread::spawn(
            storage,
            readers.clone(),
            providers,
            Default::default(),
            move |origen, _| tx.send(origen).unwrap(),
        );
        handle.request(Origen::EscaneoInicial);
        rx.recv_timeout(WAIT).unwrap();
        handle.rebuild(None).unwrap();
        // Mientras relee los 20 archivos, las consultas responden (con lo releído hasta ahora).
        let mut answered = 0;
        while rx.try_recv().is_err() {
            let n = crate::commands::current(&readers)
                .unwrap()
                .with(
                    |c| Ok(c.query_row("SELECT COUNT(*) FROM calls", [], |r| r.get::<_, i64>(0))?),
                )
                .expect("la consulta responde sin error");
            assert!((0..=20).contains(&n));
            answered += 1;
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(answered > 0);
    }

    #[test]
    fn un_trabajo_fallido_no_detiene_el_hilo() {
        let (fx, writer) = fixture(&[("a.log", "m1\n")]);
        writer
            .writer
            .execute_batch(
                "INSERT INTO prices (model, valid_from, input, output) VALUES ('modelo-viejo', 0, 1, 1);
                 CREATE TRIGGER sin_borrar BEFORE DELETE ON prices
                   BEGIN SELECT RAISE(ABORT, 'no'); END;",
            )
            .unwrap();
        let (tx, rx) = mpsc::channel();
        let generation = Arc::new(DataGeneration::default());
        let handle = spawn(writer, fake(&fx), generation.clone(), move |origen, _| {
            tx.send(origen).unwrap();
        });
        let current = crate::pricing::source::current();
        let candidate = CatalogState {
            updated_at: current.updated_at + 1,
            ..(*current).clone()
        };
        assert!(
            handle.apply_catalog(candidate).is_err(),
            "el precio sin uso no se puede borrar"
        );
        assert_eq!(crate::pricing::source::current().status(), current.status());
        assert_eq!(generation.get(), 0);
        handle.request(Origen::Vigilante);
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), Origen::Vigilante);
        assert_eq!(calls(&fx), 1);
    }

    /// Catálogos que devuelve el escritor en cada sincronización, en orden.
    fn catalogs(states: Vec<CatalogState>) -> Box<CatalogSource> {
        let queue = Mutex::new(VecDeque::from(states));
        Box::new(move || Arc::new(queue.lock().unwrap().pop_front().unwrap()))
    }

    #[test]
    fn un_catalogo_nuevo_avisa_aunque_no_cambie_ningun_precio() {
        let (fx, writer) = fixture(&[("a.log", "m1\n")]);
        let vigente = crate::pricing::source::embedded_state();
        let misma_fecha = vigente.clone();
        let otra_fecha = CatalogState {
            updated_at: vigente.updated_at + 1,
            ..vigente.clone()
        };
        let otro_tipo = CatalogState {
            kind: crate::pricing::source::CatalogKind::Cache,
            ..otra_fecha.clone()
        };
        let (tx, rx) = mpsc::channel();
        for _ in 0..4 {
            tx.send(Job::SincronizarPrecios {
                candidate: None,
                reply: None,
            })
            .unwrap();
        }
        drop(tx);
        let changes = Arc::new(Mutex::new(Vec::new()));
        let seen = changes.clone();
        let readers = readers_of(&writer);
        let state = WriterState {
            storage: writer,
            readers,
            on_change: Box::new(move |_, touched| seen.lock().unwrap().push(touched.all)),
            catalog: CatalogSync {
                current: catalogs(vec![misma_fecha, otra_fecha, otro_tipo.clone(), otro_tipo]),
                synced: vigente.status(),
            },
            retention: Retention::default(),
        };
        run(
            rx,
            state,
            &fake(&fx),
            &DataGeneration::default(),
            &RebuildTracker::default(),
            |_, _| {},
        );
        assert_eq!(
            *changes.lock().unwrap(),
            vec![true, true],
            "el mismo catálogo no avisa; otra fecha u otro tipo, sí y de todo; repetido, ya no"
        );
    }

    #[test]
    fn sincronizar_precios_con_el_catalogo_vigente_sube_la_generacion_solo_si_escribe() {
        let (fx, writer) = fixture(&[("a.log", "m1\n")]);
        let generation = Arc::new(DataGeneration::default());
        let (tx, rx) = mpsc::channel();
        let handle = spawn(writer, fake(&fx), generation.clone(), move |origen, _| {
            tx.send(origen).unwrap();
        });
        handle.request(Origen::EscaneoInicial);
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), Origen::EscaneoInicial);
        let price = || -> f64 {
            db::ReadPool::open(&fx.target, 1)
                .unwrap()
                .with(|c| {
                    Ok(c.query_row(
                        "SELECT input FROM prices WHERE model = 'claude-sonnet-4-5'",
                        [],
                        |r| r.get(0),
                    )?)
                })
                .unwrap()
        };
        let expected = sonnet_catalog_input();
        assert_eq!(price(), expected, "la ingesta materializó el precio");
        tamper_sonnet_price(&fx);
        let before = generation.get();
        handle.sync_prices().unwrap();
        assert_eq!(price(), expected);
        assert!(generation.get() > before, "escribió: generación nueva");
        let before = generation.get();
        handle.sync_prices().unwrap();
        assert_eq!(
            generation.get(),
            before,
            "sin cambios no sube la generación"
        );
    }

    /// Estados que recibe el aviso de la reconstrucción, en orden.
    fn recorder(tracker: &RebuildTracker) -> Arc<Mutex<Vec<RebuildStatus>>> {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        tracker.on_change(move |s| sink.lock().unwrap().push(s.clone()));
        seen
    }

    fn failed(error: &str) -> RebuildStatus {
        RebuildStatus::Failed {
            error: error.into(),
        }
    }

    #[test]
    fn la_reconstruccion_solo_empieza_si_no_hay_otra_en_curso() {
        let tracker = RebuildTracker::default();
        let seen = recorder(&tracker);
        assert_eq!(tracker.status(), RebuildStatus::Idle);
        assert!(tracker.try_start());
        assert!(!tracker.try_start(), "ya hay una en curso");
        assert_eq!(tracker.status(), RebuildStatus::Running);
        tracker.scan_finished(None);
        assert_eq!(tracker.status(), RebuildStatus::Done);
        assert!(tracker.try_start(), "terminada, se puede volver a pedir");
        tracker.scan_finished(Some(
            &anyhow::anyhow!("sin disco").context("falló el escaneo"),
        ));
        assert_eq!(tracker.status(), failed("falló el escaneo: sin disco"));
        assert!(tracker.try_start(), "tras un fallo se puede reintentar");
        assert_eq!(
            *seen.lock().unwrap(),
            [
                RebuildStatus::Running,
                RebuildStatus::Done,
                RebuildStatus::Running,
                failed("falló el escaneo: sin disco"),
                RebuildStatus::Running,
            ]
        );
    }

    #[test]
    fn el_estado_de_la_reconstruccion_solo_avisa_si_cambia() {
        let tracker = RebuildTracker::default();
        let seen = recorder(&tracker);
        tracker.set(RebuildStatus::Running);
        tracker.set(RebuildStatus::Running);
        tracker.set(failed("x"));
        tracker.set(failed("x"));
        tracker.set(failed("y"));
        assert_eq!(
            *seen.lock().unwrap(),
            [RebuildStatus::Running, failed("x"), failed("y")]
        );
    }

    #[test]
    fn el_estado_de_la_reconstruccion_se_serializa_con_su_etiqueta() {
        let json = |s: RebuildStatus| serde_json::to_value(s).unwrap();
        assert_eq!(
            json(RebuildStatus::Idle),
            serde_json::json!({ "state": "idle" })
        );
        assert_eq!(
            json(RebuildStatus::Running),
            serde_json::json!({ "state": "running" })
        );
        assert_eq!(
            json(RebuildStatus::Done),
            serde_json::json!({ "state": "done" })
        );
        assert_eq!(
            json(failed("sin disco")),
            serde_json::json!({ "state": "failed", "error": "sin disco" })
        );
    }

    #[test]
    fn reconstruir_la_cache_pasa_por_en_curso_y_termina_tras_releer() {
        let (fx, writer) = fixture(&[("a.log", "m1\n")]);
        let (tx, rx) = mpsc::channel();
        let handle = spawn(writer, fake(&fx), Default::default(), move |origen, _| {
            tx.send(origen).unwrap();
        });
        handle.request(Origen::EscaneoInicial);
        rx.recv_timeout(WAIT).unwrap();
        assert_eq!(
            handle.rebuild_status(),
            RebuildStatus::Idle,
            "el escaneo inicial no es una reconstrucción"
        );
        let (status_tx, status_rx) = mpsc::channel();
        handle.on_rebuild_status(move |s| status_tx.send(s.clone()).unwrap());
        handle.rebuild_cache().unwrap();
        assert_eq!(
            status_rx.recv_timeout(WAIT).unwrap(),
            RebuildStatus::Running
        );
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), Origen::EscaneoInicial);
        assert_eq!(status_rx.recv_timeout(WAIT).unwrap(), RebuildStatus::Done);
        assert_eq!(handle.rebuild_status(), RebuildStatus::Done);
        handle.request(Origen::Vigilante);
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), Origen::Vigilante);
        assert!(
            status_rx.try_recv().is_err(),
            "un escaneo normal no toca el estado"
        );
    }

    #[test]
    fn pedir_otra_reconstruccion_en_curso_no_relee_otra_vez() {
        let (fx, writer) = fixture(&[("a.log", "espera\n")]);
        let (started_tx, started_rx) = mpsc::channel();
        let (proceed_tx, proceed_rx) = mpsc::channel();
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake {
            root: fx.root.clone(),
            gate: Some((Mutex::new(started_tx), Mutex::new(proceed_rx))),
            delay: Duration::ZERO,
        })];
        let (tx, rx) = mpsc::channel();
        let handle = spawn(writer, providers, Default::default(), move |origen, _| {
            tx.send(origen).unwrap();
        });
        handle.request(Origen::EscaneoInicial);
        started_rx.recv_timeout(WAIT).unwrap();
        proceed_tx.send(()).unwrap();
        rx.recv_timeout(WAIT).unwrap();

        handle.rebuild_cache().unwrap();
        started_rx.recv_timeout(WAIT).unwrap();
        handle.rebuild_cache().unwrap();
        assert_eq!(handle.rebuild_status(), RebuildStatus::Running);
        proceed_tx.send(()).unwrap();
        assert_eq!(rx.recv_timeout(WAIT).unwrap(), Origen::EscaneoInicial);
        assert!(
            started_rx.recv_timeout(Duration::from_millis(300)).is_err(),
            "una sola relectura"
        );
        assert_eq!(handle.rebuild_status(), RebuildStatus::Done);
    }

    #[test]
    fn la_reconstruccion_por_base_danada_tambien_se_ve_en_curso_y_terminada() {
        let (fx, writer) = fixture(&[("a.log", "m1\n")]);
        let (tx, rx) = mpsc::channel();
        let handle = spawn(writer, fake(&fx), Default::default(), move |origen, _| {
            tx.send(origen).unwrap();
        });
        handle.request(Origen::EscaneoInicial);
        rx.recv_timeout(WAIT).unwrap();
        let (status_tx, status_rx) = mpsc::channel();
        handle.on_rebuild_status(move |s| status_tx.send(s.clone()).unwrap());
        handle.report(&corrupt());
        assert_eq!(
            status_rx.recv_timeout(WAIT).unwrap(),
            RebuildStatus::Running
        );
        assert_eq!(status_rx.recv_timeout(WAIT).unwrap(), RebuildStatus::Done);
    }

    #[test]
    fn si_el_hilo_no_esta_en_marcha_la_reconstruccion_queda_fallida() {
        let (tx, rx) = mpsc::channel();
        drop(rx);
        let handle = IngestHandle {
            jobs: tx,
            tracker: Arc::default(),
        };
        let err = handle.rebuild_cache().unwrap_err();
        assert_eq!(err, "el hilo de ingesta no está en marcha");
        assert_eq!(handle.rebuild_status(), failed(&err));
        assert!(handle.rebuild_cache().is_err(), "se puede reintentar");
    }
}
