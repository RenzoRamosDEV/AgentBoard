//! Base SQLite: caché reconstruible en disco o solo en memoria, lectores aparte del escritor y
//! migraciones versionadas.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use anyhow::{Context, Result};
use rusqlite::config::DbConfig;
use rusqlite::{Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, RwLock};
use std::time::Duration;

/// Migraciones en orden; la versión aplicada se guarda en `PRAGMA user_version`.
const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/0001_inicial.sql")),
    (2, include_str!("../migrations/0002_ajustes_y_ahorro.sql")),
    (
        3,
        include_str!("../migrations/0003_turnos_y_subagentes.sql"),
    ),
    (4, include_str!("../migrations/0004_coste_reportado.sql")),
    (5, include_str!("../migrations/0005_coste_precalculado.sql")),
    (6, include_str!("../migrations/0006_primera_llamada.sql")),
    (7, include_str!("../migrations/0007_dia_local.sql")),
    (8, include_str!("../migrations/0008_agregados_diarios.sql")),
    (9, include_str!("../migrations/0009_indices.sql")),
    (10, include_str!("../migrations/0010_cache_fiel.sql")),
    (
        11,
        include_str!("../migrations/0011_sin_llamadas_vacias.sql"),
    ),
    (12, include_str!("../migrations/0012_tramos_de_precio.sql")),
    (13, include_str!("../migrations/0013_rutas_de_windows.sql")),
    (
        14,
        include_str!("../migrations/0014_huella_de_archivos.sql"),
    ),
    (
        15,
        include_str!("../migrations/0015_fusiones_de_proyectos.sql"),
    ),
];

/// Versión de esquema que espera esta versión de la app (la de la última migración).
pub const LATEST: i64 = MIGRATIONS[MIGRATIONS.len() - 1].0;

/// Sentencias preparadas que la conexión conserva compiladas.
pub const STATEMENT_CACHE: usize = 64;

/// Carpeta de datos de la app (`~/.local/share/agentboard` en Linux).
pub fn data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("agentboard"))
}

/// Ruta de la caché en disco.
pub fn default_cache_path() -> Option<PathBuf> {
    data_dir().map(|d| d.join("cache.sqlite"))
}

/// Versiones anteriores guardaban una base en la carpeta de datos; se elimina si sigue ahí.
pub fn remove_legacy_db() {
    if let Some(dir) = data_dir() {
        remove_legacy_db_in(&dir);
    }
}

/// Borra las bases heredadas de `dir` y sus auxiliares; la caché y la carpeta se quedan.
pub fn remove_legacy_db_in(dir: &Path) {
    for name in ["agentboard.db", "agentburn.db"] {
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(dir.join(format!("{name}{suffix}")));
        }
    }
}

/// Dónde guarda la app los datos leídos de los logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheMode {
    /// Caché reconstruible en este archivo (en WAL).
    Disco(PathBuf),
    /// Solo en memoria: al abrir la app se vuelven a leer todos los logs.
    Memoria,
}

/// Modo de la caché al arrancar. Con «Solo memoria» se borra cualquier caché que haya quedado en
/// disco (p. ej. si al activarla no se pudo borrar porque un lector la tenía abierta).
pub fn startup_mode(memory_only: bool, path: Option<PathBuf>) -> CacheMode {
    match (memory_only, path) {
        (true, Some(path)) => {
            delete_cache_files(&path);
            CacheMode::Memoria
        }
        (false, Some(path)) => CacheMode::Disco(path),
        (_, None) => CacheMode::Memoria,
    }
}

/// Marca de la caché en `cache_meta`: una base sin ella no la creó esta app.
const CACHE_FORMAT: &str = "agentboard-cache";

/// La base abierta: la conexión del escritor y dónde vive, para abrir lectores sobre ella.
pub struct Storage {
    pub writer: Connection,
    pub target: Target,
    pub mode: CacheMode,
}

impl Storage {
    /// Abre la caché pedida. En disco, una caché que no se puede abrir, no es una base SQLite,
    /// está dañada o es de otra versión de esquema se borra y se crea vacía; si ni así se puede
    /// (permisos, disco lleno), la sesión sigue en memoria. Avisa por stderr en ambos casos. Solo
    /// falla si SQLite no puede abrir ni una base en memoria.
    pub fn open(mode: CacheMode) -> Result<Storage> {
        if let CacheMode::Disco(path) = &mode {
            match open_disk(path) {
                Ok(writer) => {
                    return Ok(Storage {
                        writer,
                        target: Target::File(path.clone()),
                        mode,
                    })
                }
                Err(e) => tracing::warn!(
                    "agentboard: no se pudo crear la caché en {}; los datos quedan en memoria: {e:#}",
                    path.display()
                ),
            }
        }
        Self::memory()
    }

    fn memory() -> Result<Storage> {
        let target = Target::shared_memory();
        Ok(Storage {
            writer: open_writer(&target)?,
            target,
            mode: CacheMode::Memoria,
        })
    }

    /// Lectores sobre esta base.
    pub fn readers(&self, size: usize) -> Result<ReadPool> {
        ReadPool::open(&self.target, size)
    }
}

/// Borra la caché y sus auxiliares (WAL, memoria compartida y diario) y devuelve los que siguen
/// en disco (si no existían, nada).
pub fn delete_cache_files(path: &Path) -> Vec<PathBuf> {
    let left = remove_cache_files(path);
    for file in &left {
        tracing::warn!("agentboard: no se pudo borrar {}", file.display());
    }
    left
}

fn remove_cache_files(path: &Path) -> Vec<PathBuf> {
    ["", "-wal", "-shm", "-journal"]
        .into_iter()
        .map(|suffix| PathBuf::from(format!("{}{suffix}", path.display())))
        .filter(|file| {
            let _ = std::fs::remove_file(file);
            // Se comprueba después: en Windows un borrado aceptado puede dejar el archivo
            // pendiente mientras otro lo tenga abierto.
            file.try_exists().unwrap_or(true)
        })
        .collect()
}

/// Cada cuánto se reintenta el borrado mientras quedan lectores antiguos.
const RETRY_DELETE: Duration = Duration::from_millis(20);

/// Borra la caché cuando se suelten los lectores antiguos (`old`): Windows no deja borrar una
/// base abierta y las consultas en curso la mantienen abierta hasta terminar. Espera como mucho
/// `timeout`; si al vencer quedan archivos, lo registra y devuelve `false` (el siguiente arranque
/// con «Solo memoria» los borra).
pub fn delete_cache_files_when_released<T>(
    path: &Path,
    old: &std::sync::Weak<T>,
    timeout: Duration,
) -> bool {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        let expired = std::time::Instant::now() >= deadline;
        if old.strong_count() == 0 || expired {
            let left = if expired {
                delete_cache_files(path)
            } else {
                remove_cache_files(path)
            };
            if left.is_empty() {
                return true;
            }
            if expired {
                tracing::warn!(
                    "agentboard: quedan restos de la caché en disco; se borrarán al arrancar"
                );
                return false;
            }
        }
        std::thread::sleep(RETRY_DELETE);
    }
}

/// ¿Es una caché válida de esta versión? Lee lo justo para fallar si no es SQLite, si la versión
/// de esquema o la marca no cuadran o si las primeras páginas están dañadas.
fn validate(path: &Path) -> Result<()> {
    let conn = Connection::open(path)?;
    let version = schema_version(&conn)?;
    anyhow::ensure!(
        version == LATEST,
        "versión de esquema {version}, se espera {LATEST}"
    );
    let format: String = conn.query_row(
        "SELECT value FROM cache_meta WHERE key = 'format'",
        [],
        |r| r.get(0),
    )?;
    anyhow::ensure!(format == CACHE_FORMAT, "marca desconocida: {format}");
    let _: i64 = conn.query_row("SELECT COUNT(*) FROM file_state", [], |r| r.get(0))?;
    Ok(())
}

fn open_disk(path: &Path) -> Result<Connection> {
    let dir = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("ruta sin carpeta: {}", path.display()))?;
    create_private_dir(dir)?;
    if path.exists() {
        if let Err(e) = validate(path) {
            tracing::warn!(
                "agentboard: la caché {} no vale ({e:#}); se borra y se reconstruye desde los logs",
                path.display()
            );
            delete_cache_files(path);
        }
    }
    let fresh = !path.exists();
    if fresh {
        create_private_file(path)?;
    }
    let attempt = || -> Result<Connection> {
        let conn = open_writer(&Target::File(path.to_path_buf()))?;
        conn.execute(
            "INSERT OR IGNORE INTO cache_meta (key, value) VALUES ('format', ?1)",
            [CACHE_FORMAT],
        )?;
        Ok(conn)
    };
    match attempt() {
        Ok(conn) => Ok(conn),
        // Dañada más allá de lo que mira `validate`: se borra y se crea de nuevo una vez.
        Err(e) if !fresh => {
            tracing::warn!("agentboard: la caché no se pudo abrir ({e:#}); se reconstruye");
            delete_cache_files(path);
            create_private_file(path)?;
            attempt()
        }
        Err(e) => Err(e),
    }
}

/// Carpeta de datos solo para el usuario (`0700` en Unix).
fn create_private_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("no se pudo crear {}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Archivo vacío solo para el usuario (`0600` en Unix): SQLite crea `-wal` y `-shm` con los
/// permisos del archivo principal.
fn create_private_file(path: &Path) -> Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(path)
        .with_context(|| format!("no se pudo crear {}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

/// Dónde vive la base: un archivo (en WAL) o una base en memoria con caché compartida, a la que
/// se conectan por nombre el escritor y los lectores; existe mientras viva la del escritor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    File(PathBuf),
    SharedMemory(String),
}

impl Target {
    /// Base en memoria compartida con un nombre que no repite ninguna otra de este proceso.
    pub fn shared_memory() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Self::SharedMemory(format!(
            "file:agentboard-{}-{n}?mode=memory&cache=shared",
            std::process::id()
        ))
    }

    fn connect(&self) -> Result<Connection> {
        match self {
            Self::File(path) => Connection::open(path)
                .with_context(|| format!("no se pudo abrir {}", path.display())),
            Self::SharedMemory(uri) => {
                Connection::open(uri).with_context(|| format!("no se pudo abrir {uri}"))
            }
        }
    }
}

/// Abre la conexión de escritura y deja la base lista (migraciones, zona y derivados); los
/// precios los materializa después `pricing::sync_prices`.
pub fn open_writer(target: &Target) -> Result<Connection> {
    let conn = target.connect()?;
    configure_writer(&conn, matches!(target, Target::File(_)))?;
    prepare(&conn)?;
    Ok(conn)
}

/// Abre una base en un archivo y aplica las migraciones pendientes.
pub fn open(path: &Path) -> Result<Connection> {
    open_writer(&Target::File(path.to_path_buf()))
}

/// Conjunto de lectores vigente, compartido por la interfaz, la bandeja, los avisos y el escritor
/// (que lo sustituye al reconstruir la caché).
pub type SharedReaders = std::sync::Arc<std::sync::RwLock<std::sync::Arc<ReadPool>>>;

/// ¿El error viene de una base dañada o que no es SQLite? Entonces hay que reconstruir la caché.
pub fn is_corruption(e: &anyhow::Error) -> bool {
    e.chain().any(|cause| {
        matches!(
            cause.downcast_ref::<rusqlite::Error>(),
            Some(rusqlite::Error::SqliteFailure(f, _))
                if matches!(f.code, rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase)
        )
    })
}

/// Conexiones de solo lectura para la interfaz, la bandeja y los avisos. En WAL ven el último
/// lote confirmado mientras el escritor trabaja, con una pausa de admisión al truncar bajo
/// presión. En memoria compartida esperan a que se confirme el lote (`unlock_notify`).
pub struct ReadPool {
    /// Lectores libres; quien no encuentra ninguno espera en `freed` al primero que se libere.
    idle: Mutex<Vec<Connection>>,
    freed: Condvar,
    // El escritor cierra la entrada antes de esperar a las consultas en curso. Así una cadena de
    // lecturas solapadas no mantiene vivo el WAL indefinidamente.
    admission: Mutex<()>,
    active: RwLock<()>,
}

impl ReadPool {
    /// Lectores por defecto: los comandos ya van a hebras aparte y casi todos responden en ms.
    pub const SIZE: usize = 2;

    /// Abre `size` lectores sobre una base que el escritor ya dejó preparada.
    pub fn open(target: &Target, size: usize) -> Result<Self> {
        let conns = (0..size.max(1))
            .map(|_| {
                let conn = target.connect()?;
                configure_reader(&conn)?;
                Ok(conn)
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            idle: Mutex::new(conns),
            freed: Condvar::new(),
            admission: Mutex::new(()),
            active: RwLock::new(()),
        })
    }

    /// Ejecuta `f` con un lector libre o, si están todos ocupados, con el primero que se libere.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let lease = self.acquire();
        let admission = self.admission.lock().unwrap_or_else(|e| e.into_inner());
        let _active = self.active.read().unwrap_or_else(|e| e.into_inner());
        drop(admission);
        f(lease.conn())
    }

    /// Saca un lector libre, esperando si hace falta; vuelve a la lista al soltar el préstamo.
    fn acquire(&self) -> Lease<'_> {
        let mut idle = self.idle.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(conn) = idle.pop() {
                return Lease {
                    pool: self,
                    conn: Some(conn),
                };
            }
            idle = self.freed.wait(idle).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Si el WAL alcanza el umbral entre lotes, deja terminar las consultas activas y lo trunca
    /// antes del siguiente lote. Las consultas nuevas esperan en sus propios hilos.
    pub fn checkpoint_under_pressure(
        &self,
        conn: &Connection,
        target: &Target,
    ) -> Result<Checkpoint> {
        if wal_size(target) < WAL_PRESSURE_BYTES {
            return Ok(Checkpoint::NotNeeded);
        }
        let _admission = self.admission.lock().unwrap_or_else(|e| e.into_inner());
        let _quiet = self.active.write().unwrap_or_else(|e| e.into_inner());
        truncate_wal(conn)
    }
}

/// Lector prestado por `ReadPool::acquire`. Al soltarlo (también si `f` entra en pánico)
/// vuelve a la lista y despierta a uno de los que esperan.
struct Lease<'a> {
    pool: &'a ReadPool,
    conn: Option<Connection>,
}

impl Lease<'_> {
    fn conn(&self) -> &Connection {
        // Solo `drop` lo saca.
        self.conn.as_ref().unwrap_or_else(|| unreachable!())
    }
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        if let Some(conn) = self.conn.take() {
            self.pool
                .idle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(conn);
            self.pool.freed.notify_one();
        }
    }
}

/// Migraciones, zona de la caché (la del sistema) y derivados pendientes.
fn prepare(conn: &Connection) -> Result<()> {
    migrate(conn)?;
    set_cache_tz(conn, &crate::tz::system_name())?;
    crate::derived::refresh(conn)?;
    Ok(())
}

/// Base privada en memoria, sin lectores aparte (tests, `perf_scan`).
pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    configure_writer(&conn, false)?;
    prepare(&conn)?;
    Ok(conn)
}

/// PRAGMAs del escritor (D3). En archivo, WAL con `synchronous=NORMAL`: un corte pierde como mucho
/// los últimos lotes, y `file_state` va en la misma transacción que sus filas, así que se releen.
fn configure_writer(conn: &Connection, file: bool) -> Result<()> {
    if file {
        // journal_mode devuelve una fila, así que se lee con query_row.
        let _: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "cache_size", -65_536)?;
        // PASSIVE periódico en COMMIT. El límite se aplica al reutilizar el WAL, y el pool
        // fuerza un hueco entre lecturas si los checkpoints pasivos no permiten reiniciarlo.
        conn.pragma_update(None, "wal_autocheckpoint", 1_000)?;
        conn.pragma_update(None, "journal_size_limit", JOURNAL_SIZE_LIMIT)?;
        let _: i64 = conn.query_row(&format!("PRAGMA mmap_size={MMAP_SIZE}"), [], |r| r.get(0))?;
    } else {
        conn.pragma_update(None, "synchronous", "OFF")?;
    }
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    // Claves foráneas activas: desactivarlas no mejoró el escaneo frío (paso 7, medido A/B) una vez
    // que el escritor inserta sin disparadores. El escritor además rechaza él los registros de una
    // sesión inexistente (`ingest::Writer`), así que el resultado no depende de este PRAGMA.
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(WRITE_WAIT)?;
    // La ingesta reutiliza ~16 sentencias y las consultas otras tantas (rusqlite trae 16).
    conn.set_prepared_statement_cache_capacity(STATEMENT_CACHE);
    // Desde SQLite 3.54 las sentencias con parámetros en el WHERE (p. ej. la búsqueda del turno
    // de cada llamada) se recompilan en cada uso de la caché: rusqlite limpia los parámetros al
    // devolverlas y eso las invalida. Sin ANALYZE el plan no depende de los valores.
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG, true)?;
    Ok(())
}

/// Bytes del WAL que se conservan tras un checkpoint.
const JOURNAL_SIZE_LIMIT: i64 = 8 * 1024 * 1024;
/// Umbral entre transacciones: una transacción en curso puede añadir sus propias páginas al WAL.
const WAL_PRESSURE_BYTES: u64 = 32 * 1024 * 1024;
const WRITE_WAIT: Duration = Duration::from_secs(5);

/// Resultado de un intento de checkpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checkpoint {
    /// En memoria o con el WAL por debajo de su límite.
    NotNeeded,
    /// WAL copiado a la base y truncado.
    Done,
    /// Un lector lo impidió; se reintenta en el siguiente hueco.
    Busy,
}

/// Aprovecha el reposo del escritor para truncar el WAL grande si no hay lectores activos.
pub fn checkpoint_if_large(conn: &Connection, target: &Target) -> Result<Checkpoint> {
    if wal_size(target) <= JOURNAL_SIZE_LIMIT as u64 {
        return Ok(Checkpoint::NotNeeded);
    }
    truncate_wal(conn)
}

fn wal_size(target: &Target) -> u64 {
    let Target::File(path) = target else { return 0 };
    let mut name = path.as_os_str().to_owned();
    name.push("-wal");
    std::fs::metadata(name).map_or(0, |m| m.len())
}

fn truncate_wal(conn: &Connection) -> Result<Checkpoint> {
    conn.busy_timeout(Duration::ZERO)?;
    let result = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
        r.get::<_, i64>(0)
    });
    conn.busy_timeout(WRITE_WAIT)?;
    Ok(match result? {
        0 => Checkpoint::Done,
        _ => Checkpoint::Busy,
    })
}
/// Bytes de la caché en disco que se leen por `mmap`: los lectores pierden su caché de páginas
/// con cada lote del escritor (WAL) y releerla del sistema de archivos página a página es lo que
/// más cuesta; con `mmap` vienen de la caché del sistema sin copiarse.
const MMAP_SIZE: i64 = 1024 * 1024 * 1024;

fn configure_reader(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "query_only", 1)?;
    // En memoria no hace nada; en un archivo, ver `MMAP_SIZE`.
    let _: Option<i64> = conn
        .query_row(&format!("PRAGMA mmap_size={MMAP_SIZE}"), [], |r| r.get(0))
        .optional()?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.pragma_update(None, "cache_size", -16_384)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.set_prepared_statement_cache_capacity(STATEMENT_CACHE);
    Ok(())
}

/// Zona IANA con la que se guardan los días locales (`calls.day`, `tool_calls.day`).
pub fn cache_tz(conn: &Connection) -> Result<String> {
    Ok(conn
        .prepare_cached("SELECT value FROM cache_meta WHERE key = 'tz'")?
        .query_row([], |r| r.get(0))
        .optional()?
        .unwrap_or_default())
}

pub fn cache_zone(conn: &Connection) -> Result<chrono_tz::Tz> {
    Ok(crate::tz::parse(&cache_tz(conn)?))
}

/// Fija la zona de la caché. Si cambia, todos los días quedan pendientes y se recalculan, y con
/// ellos todos los agregados diarios.
pub fn set_cache_tz(conn: &Connection, name: &str) -> Result<()> {
    if cache_tz(conn)? == name {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO cache_meta (key, value) VALUES ('tz', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [name],
    )?;
    tx.execute_batch(
        "DELETE FROM daily_stats; DELETE FROM tool_stats;
         UPDATE calls SET day = NULL; UPDATE tool_calls SET day = NULL;",
    )?;
    crate::derived::refresh(&tx)?;
    tx.commit()?;
    Ok(())
}

pub fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
}

pub fn migrate(conn: &Connection) -> Result<()> {
    let current = schema_version(conn)?;
    for (version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v > current) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)
            .with_context(|| format!("falló la migración {version}"))?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}

/// Registro de las sentencias que ejecuta una conexión (solo tests): SQL y si el objeto de
/// sentencia se ejecutaba por primera vez, es decir, si acababa de compilarse.
#[cfg(test)]
pub mod trace {
    use rusqlite::{ffi, Connection};
    use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
    use std::sync::Mutex;

    #[derive(Debug, Clone, PartialEq)]
    pub struct Executed {
        pub sql: String,
        pub compiled: bool,
    }

    pub type Log = Mutex<Vec<Executed>>;

    unsafe extern "C" fn on_statement(
        _mask: c_uint,
        ctx: *mut c_void,
        stmt: *mut c_void,
        text: *mut c_void,
    ) -> c_int {
        // Al entrar en un disparador SQLite avisa con la sentencia de fuera y el texto
        // «-- TRIGGER nombre»: no es otra ejecución de esa sentencia.
        if !text.is_null()
            && CStr::from_ptr(text as *const c_char)
                .to_bytes()
                .starts_with(b"--")
        {
            return 0;
        }
        let log = &*(ctx as *const Log);
        let stmt = stmt as *mut ffi::sqlite3_stmt;
        let sql = CStr::from_ptr(ffi::sqlite3_sql(stmt))
            .to_string_lossy()
            .into_owned();
        let runs = ffi::sqlite3_stmt_status(stmt, ffi::SQLITE_STMTSTATUS_RUN, 0);
        if let Ok(mut v) = log.lock() {
            v.push(Executed {
                sql,
                compiled: runs == 0,
            });
        }
        0
    }

    /// Empieza a registrar; el registro vive lo que el proceso de test (se filtra a propósito
    /// para que la conexión nunca apunte a memoria liberada).
    pub fn start(conn: &Connection) -> &'static Log {
        let log: &'static Log = Box::leak(Box::default());
        unsafe {
            ffi::sqlite3_trace_v2(
                conn.handle(),
                ffi::SQLITE_TRACE_STMT as c_uint,
                Some(on_statement),
                log as *const Log as *mut c_void,
            );
        }
        log
    }

    pub fn take(log: &Log) -> Vec<Executed> {
        std::mem::take(&mut *log.lock().unwrap())
    }

    const KEYWORDS: &[&str] = &[
        "where", "join", "left", "cross", "on", "group", "order", "limit", "set", "as", "inner",
    ];

    /// Nombres con los que `sql` usa `calls` o `tool_calls` (la tabla, la vista `call_costs` o
    /// un alias).
    fn big_table_names(sql: &str) -> Vec<String> {
        let words: Vec<String> = sql
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect();
        let mut names = vec![
            "calls".to_string(),
            "tool_calls".to_string(),
            "call_costs".to_string(),
        ];
        for (i, w) in words.iter().enumerate() {
            if names[..3].contains(w) {
                let mut j = i + 1;
                if words.get(j).map(String::as_str) == Some("as") {
                    j += 1;
                }
                if let Some(alias) = words.get(j).filter(|a| !KEYWORDS.contains(&a.as_str())) {
                    names.push(alias.clone());
                }
            }
        }
        names
    }

    /// Líneas del plan de `sql` que recorren `calls` o `tool_calls` enteras (con o sin índice),
    /// salvo los índices parciales de filas pendientes, que solo tienen lo de un lote.
    pub fn full_scans(conn: &Connection, sql: &str) -> Vec<String> {
        let names = big_table_names(sql);
        let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let nulls = vec![rusqlite::types::Value::Null; stmt.parameter_count()];
        let detail: Vec<String> = stmt
            .query_map(rusqlite::params_from_iter(nulls), |r| r.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        detail
            .into_iter()
            .filter(|d| {
                let mut w = d.split_whitespace();
                w.next() == Some("SCAN")
                    && w.next().is_some_and(|t| names.contains(&t.to_lowercase()))
                    && !d.contains("_pending")
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// SQLite 3.54 marca `?1` de esta consulta (la del turno de cada llamada en la ingesta) como
    /// parámetro que puede cambiar el plan, y la caché de rusqlite limpia los parámetros al
    /// devolver la sentencia: sin la garantía de plan estable, cada uso la recompilaba.
    #[test]
    fn el_escritor_reutiliza_sin_recompilar_la_busqueda_del_turno() {
        let conn = open_in_memory().unwrap();
        let sql =
            "SELECT id FROM turns WHERE session_id = ?1 AND ts <= ?2 ORDER BY ts DESC LIMIT 1";
        for (session, ts) in [("a", 1_i64), ("b", 2), ("a", 3)] {
            conn.prepare_cached(sql)
                .unwrap()
                .query_row(rusqlite::params![session, ts], |r| r.get::<_, String>(0))
                .optional()
                .unwrap();
        }
        let stmt = conn.prepare_cached(sql).unwrap();
        assert_eq!(
            stmt.get_status(rusqlite::StatementStatus::RePrepare),
            0,
            "la sentencia de la caché se recompiló"
        );
    }

    #[test]
    fn la_traza_distingue_compilar_de_reutilizar() {
        let conn = open_in_memory().unwrap();
        let log = trace::start(&conn);
        for _ in 0..3 {
            conn.execute("UPDATE settings SET value = 'x' WHERE key = 'k'", [])
                .unwrap();
        }
        assert_eq!(
            trace::take(log).iter().filter(|e| e.compiled).count(),
            3,
            "execute compila cada vez"
        );
        for _ in 0..3 {
            conn.prepare_cached("UPDATE settings SET value = 'y' WHERE key = 'k'")
                .unwrap()
                .execute([])
                .unwrap();
        }
        let runs = trace::take(log);
        assert_eq!(runs.len(), 3);
        assert_eq!(runs.iter().filter(|e| e.compiled).count(), 1);
        assert!(runs[0].sql.starts_with("UPDATE settings"));
    }

    #[test]
    fn los_precios_tienen_columnas_de_tramo_nulables() {
        let conn = open_in_memory().unwrap();
        let mut stmt = conn
            .prepare("SELECT name, type, \"notnull\" FROM pragma_table_info('prices') WHERE name LIKE 'tier_%' ORDER BY cid")
            .unwrap();
        let columns: Vec<(String, String, bool)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let expected = [
            ("tier_threshold", "INTEGER"),
            ("tier_input", "REAL"),
            ("tier_output", "REAL"),
            ("tier_cache_read", "REAL"),
            ("tier_cache_write", "REAL"),
            ("tier_cache_write_1h", "REAL"),
        ]
        .map(|(n, t)| (n.to_string(), t.to_string(), false));
        assert_eq!(columns, expected);
    }

    #[test]
    fn migrar_dos_veces_no_falla() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let conn = open(&path).unwrap();
        conn.execute(
            "INSERT INTO agents (id, name, log_root, first_seen) VALUES ('x', 'X', '/', 0)",
            [],
        )
        .unwrap();
        drop(conn);
        let conn = open(&path).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.last().unwrap().0);
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM agents", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "los datos existentes se conservan");
    }

    #[test]
    fn base_de_fase_0_migra_sin_perder_datos() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(MIGRATIONS[0].1).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        conn.execute_batch(
            "INSERT INTO agents VALUES ('a','A','/',0);
             INSERT INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','a',0,0);
             INSERT INTO calls (message_id, session_id, ts, model, cache_read) VALUES ('m','s',1,'x',10);",
        )
        .unwrap();
        migrate(&conn).unwrap();
        let (n, savings): (i64, f64) = conn
            .query_row(
                "SELECT COUNT(*), SUM(cache_savings_usd) FROM call_costs",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((n, savings), (1, 0.0));
        assert_eq!(schema_version(&conn).unwrap(), MIGRATIONS.last().unwrap().0);
    }

    #[test]
    fn la_vista_de_costes_existe() {
        let conn = open_in_memory().unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='view' AND name='call_costs'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
    }

    fn calls(conn: &Connection) -> i64 {
        conn.query_row("SELECT COUNT(*) FROM calls", [], |r| r.get(0))
            .unwrap()
    }

    fn insert_batch(conn: &Connection, from: usize, n: usize) {
        conn.execute_batch(
            "INSERT OR IGNORE INTO agents VALUES ('a','A','/',0);
             INSERT OR IGNORE INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','a',0,0);",
        )
        .unwrap();
        for i in from..from + n {
            conn.execute(
                "INSERT INTO calls (message_id, session_id, ts, model) VALUES (?1, 's', 1, 'm')",
                [format!("m{i}")],
            )
            .unwrap();
        }
    }

    #[test]
    fn en_archivo_una_lectura_larga_no_frena_al_escritor_y_ve_su_foto() {
        let dir = tempfile::tempdir().unwrap();
        let target = Target::File(dir.path().join("cache.sqlite"));
        let writer = open_writer(&target).unwrap();
        insert_batch(&writer, 0, 10);
        let pool = std::sync::Arc::new(ReadPool::open(&target, 2).unwrap());
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let reader = {
            let pool = pool.clone();
            std::thread::spawn(move || {
                pool.with(|c| {
                    c.execute_batch("BEGIN")?;
                    let before = calls(c);
                    started_tx.send(()).unwrap();
                    go_rx.recv().unwrap();
                    let during = calls(c);
                    c.execute_batch("COMMIT")?;
                    Ok((before, during, calls(c)))
                })
                .unwrap()
            })
        };
        started_rx.recv().unwrap();
        // Lote del escritor con la lectura abierta: confirma sin esperar.
        let t = std::time::Instant::now();
        let tx = writer.unchecked_transaction().unwrap();
        insert_batch(&tx, 10, 5);
        tx.commit().unwrap();
        assert!(
            t.elapsed() < Duration::from_secs(1),
            "el escritor esperó a la lectura"
        );
        go_tx.send(()).unwrap();
        assert_eq!(reader.join().unwrap(), (10, 10, 15));
    }

    #[test]
    fn en_memoria_compartida_el_lector_espera_al_lote_y_lo_ve_entero() {
        let target = Target::shared_memory();
        let writer = open_writer(&target).unwrap();
        insert_batch(&writer, 0, 10);
        let pool = std::sync::Arc::new(ReadPool::open(&target, 1).unwrap());
        assert_eq!(pool.with(|c| Ok(calls(c))).unwrap(), 10);
        let tx = writer.unchecked_transaction().unwrap();
        insert_batch(&tx, 10, 5);
        let reader = {
            let pool = pool.clone();
            std::thread::spawn(move || {
                let t = std::time::Instant::now();
                let n = pool.with(|c| Ok(calls(c)));
                (n.map_err(|e| e.to_string()), t.elapsed())
            })
        };
        std::thread::sleep(Duration::from_millis(300));
        tx.commit().unwrap();
        let (n, waited) = reader.join().unwrap();
        assert_eq!(n, Ok(15), "sin SQLITE_LOCKED y con el lote entero");
        assert!(waited >= Duration::from_millis(250), "{waited:?}");
    }

    #[test]
    fn con_los_lectores_ocupados_se_usa_el_primero_que_se_libera() {
        use std::sync::mpsc::channel;
        let target = Target::shared_memory();
        let writer = open_writer(&target).unwrap();
        insert_batch(&writer, 0, 3);
        let pool = std::sync::Arc::new(ReadPool::open(&target, 2).unwrap());
        // Ocupa un lector hasta que se le diga y devuelve aviso al tenerlo.
        let hold = |release: std::sync::mpsc::Receiver<()>| {
            let pool = pool.clone();
            let (held_tx, held_rx) = channel();
            let handle = std::thread::spawn(move || {
                pool.with(|_| {
                    held_tx.send(()).unwrap();
                    release.recv().ok();
                    Ok(())
                })
                .unwrap()
            });
            held_rx.recv().unwrap();
            handle
        };
        let (release_long, long_rx) = channel();
        let (release_short, short_rx) = channel();
        let long = hold(long_rx);
        let short = hold(short_rx);
        let (done_tx, done_rx) = channel();
        let third = {
            let pool = pool.clone();
            std::thread::spawn(move || {
                let n = pool.with(|c| Ok(calls(c))).unwrap();
                done_tx.send(n).unwrap();
            })
        };
        std::thread::sleep(Duration::from_millis(50));
        assert!(
            done_rx.try_recv().is_err(),
            "los dos lectores están ocupados"
        );
        // Se libera el segundo lector prestado: el tercer hilo no espera al primero.
        release_short.send(()).unwrap();
        let got = done_rx.recv_timeout(Duration::from_secs(5));
        release_long.send(()).unwrap();
        assert_eq!(got, Ok(3), "el tercero obtiene el lector que se liberó");
        for h in [long, short, third] {
            h.join().unwrap();
        }
    }

    #[test]
    fn un_panico_en_la_consulta_devuelve_el_lector() {
        let target = Target::shared_memory();
        let _writer = open_writer(&target).unwrap();
        let pool = std::sync::Arc::new(ReadPool::open(&target, 1).unwrap());
        let p = pool.clone();
        let _ = std::thread::spawn(move || p.with::<()>(|_| panic!("consulta rota"))).join();
        assert_eq!(pool.with(|_| Ok(1)).unwrap(), 1);
    }

    #[test]
    fn los_lectores_no_pueden_escribir() {
        for target in [
            Target::shared_memory(),
            Target::File(tempfile::tempdir().unwrap().keep().join("c.sqlite")),
        ] {
            let _writer = open_writer(&target).unwrap();
            let pool = ReadPool::open(&target, 2).unwrap();
            let err = pool
                .with(|c| Ok(c.execute("INSERT INTO agents VALUES ('x','X','/',0)", [])?))
                .unwrap_err();
            assert!(format!("{err:#}").contains("readonly"), "{err:#}");
        }
    }

    // ------------------------------------------------------------ caché en disco (D2)

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn cache_in(dir: &Path) -> PathBuf {
        dir.join("datos").join("agentboard").join("cache.sqlite")
    }

    #[test]
    fn la_cache_en_disco_se_crea_en_wal_y_solo_para_el_usuario() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_in(dir.path());
        let storage = Storage::open(CacheMode::Disco(path.clone())).unwrap();
        assert_eq!(storage.mode, CacheMode::Disco(path.clone()));
        let journal: String = storage
            .writer
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(journal, "wal");
        insert_batch(&storage.writer, 0, 3);
        let _readers = storage.readers(1).unwrap();
        #[cfg(unix)]
        {
            assert_eq!(mode(&path), 0o600);
            for aux in ["-wal", "-shm"] {
                let aux = PathBuf::from(format!("{}{aux}", path.display()));
                assert!(aux.exists(), "{}", aux.display());
                assert_eq!(mode(&aux), 0o600, "{}", aux.display());
            }
            assert_eq!(mode(path.parent().unwrap()), 0o700);
        }
    }

    #[test]
    fn reabrir_la_cache_conserva_los_datos_y_el_estado_de_lectura() {
        use crate::providers::{claude_code::ClaudeCode, Provider};
        let dir = tempfile::tempdir().unwrap();
        let path = cache_in(dir.path());
        let fx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/claude_code");
        let providers: Vec<Box<dyn Provider>> =
            vec![Box::new(ClaudeCode::with_roots(vec![fx.clone()]))];
        let first = {
            let mut storage = Storage::open(CacheMode::Disco(path.clone())).unwrap();
            let stats = crate::ingest::scan_all(&mut storage.writer, &providers).unwrap();
            assert!(stats.records > 0);
            (calls(&storage.writer), stats.files)
        };
        let mut storage = Storage::open(CacheMode::Disco(path.clone())).unwrap();
        assert_eq!(calls(&storage.writer), first.0, "los datos siguen ahí");
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(ClaudeCode::with_roots(vec![fx]))];
        let again = crate::ingest::scan_all(&mut storage.writer, &providers).unwrap();
        assert_eq!(
            (again.files, again.lines, again.records),
            (first.1, 0, 0),
            "no lee nada"
        );
    }

    #[test]
    fn una_cache_danada_o_de_otra_version_se_borra_y_se_recrea_vacia() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_in(dir.path());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let wal = PathBuf::from(format!("{}-wal", path.display()));
        type Damage<'a> = (&'a str, &'a dyn Fn(&Path));
        let damage: [Damage; 3] = [
            ("bytes basura", &|p: &Path| {
                std::fs::write(
                    p,
                    b"esto no es una base SQLite, son bytes de relleno ".repeat(200),
                )
                .unwrap()
            }),
            ("base truncada", &|p: &Path| {
                let len = std::fs::metadata(p).unwrap().len();
                std::fs::OpenOptions::new()
                    .write(true)
                    .open(p)
                    .unwrap()
                    .set_len(len / 3)
                    .unwrap();
            }),
            ("otra versión", &|p: &Path| {
                Connection::open(p)
                    .unwrap()
                    .pragma_update(None, "user_version", 99)
                    .unwrap();
            }),
        ];
        for (what, damage) in damage {
            {
                let storage = Storage::open(CacheMode::Disco(path.clone())).unwrap();
                insert_batch(&storage.writer, 0, 2000);
                storage
                    .writer
                    .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
                    .unwrap();
            }
            let _ = std::fs::remove_file(&wal);
            damage(&path);
            let storage = Storage::open(CacheMode::Disco(path.clone())).unwrap();
            assert_eq!(storage.mode, CacheMode::Disco(path.clone()), "{what}");
            assert_eq!(calls(&storage.writer), 0, "{what}: recreada vacía");
            assert_eq!(schema_version(&storage.writer).unwrap(), LATEST, "{what}");
        }
    }

    #[test]
    fn la_cache_va_en_la_carpeta_de_datos_de_agentboard() {
        // Solo la ruta: el test no toca la carpeta de datos real.
        let path = default_cache_path().unwrap();
        assert!(
            path.ends_with("agentboard/cache.sqlite"),
            "{}",
            path.display()
        );
        assert_eq!(path.parent(), data_dir().as_deref());
        assert!(path.is_absolute());
    }

    #[test]
    fn una_cache_que_valida_pero_no_abre_se_recrea_en_disco() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_in(dir.path());
        {
            let storage = Storage::open(CacheMode::Disco(path.clone())).unwrap();
            insert_batch(&storage.writer, 0, 3);
            // Le falta una tabla que `validate` no mira pero el escritor usa al abrir.
            storage
                .writer
                .execute_batch("DROP TABLE daily_stats")
                .unwrap();
        }
        let storage = Storage::open(CacheMode::Disco(path.clone())).unwrap();
        assert_eq!(storage.mode, CacheMode::Disco(path), "sigue en disco");
        assert_eq!(calls(&storage.writer), 0, "recreada vacía");
    }

    #[cfg(unix)]
    #[test]
    fn sin_permiso_de_escritura_la_cache_queda_en_memoria() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let locked = dir.path().join("bloqueada");
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
        let path = locked.join("agentboard").join("cache.sqlite");
        let storage = Storage::open(CacheMode::Disco(path.clone())).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(storage.mode, CacheMode::Memoria);
        insert_batch(&storage.writer, 0, 1);
        assert_eq!(
            storage.readers(1).unwrap().with(|c| Ok(calls(c))).unwrap(),
            1
        );
        assert!(!path.exists());
    }

    #[test]
    fn la_limpieza_de_bases_heredadas_conserva_la_cache_y_la_carpeta() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("agentboard");
        std::fs::create_dir_all(&data).unwrap();
        for name in ["agentboard.db", "agentburn.db"] {
            for suffix in ["", "-wal", "-shm"] {
                std::fs::write(data.join(format!("{name}{suffix}")), b"x").unwrap();
            }
        }
        std::fs::write(data.join("cache.sqlite"), b"x").unwrap();
        remove_legacy_db_in(&data);
        let left: Vec<String> = std::fs::read_dir(&data)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, vec!["cache.sqlite".to_string()]);
    }

    #[test]
    fn con_solo_memoria_al_arrancar_se_borra_la_cache_que_quede() {
        let dir = tempfile::tempdir().unwrap();
        let path = cache_in(dir.path());
        drop(Storage::open(CacheMode::Disco(path.clone())).unwrap());
        std::fs::write(format!("{}-wal", path.display()), b"x").unwrap();
        assert_eq!(
            startup_mode(false, Some(path.clone())),
            CacheMode::Disco(path.clone())
        );
        assert!(path.exists());
        assert_eq!(startup_mode(true, Some(path.clone())), CacheMode::Memoria);
        assert!(!path.exists());
        assert!(!PathBuf::from(format!("{}-wal", path.display())).exists());
        assert_eq!(startup_mode(false, None), CacheMode::Memoria);
    }

    fn sidecars(path: &Path) -> Vec<PathBuf> {
        ["", "-wal", "-shm", "-journal"]
            .iter()
            .map(|s| PathBuf::from(format!("{}{s}", path.display())))
            .collect()
    }

    #[test]
    fn borrar_la_cache_quita_tambien_el_diario_y_no_deja_restos() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.sqlite");
        for file in sidecars(&path) {
            std::fs::write(&file, b"x").unwrap();
        }
        assert_eq!(delete_cache_files(&path), Vec::<PathBuf>::new());
        for file in sidecars(&path) {
            assert!(!file.exists(), "{}", file.display());
        }
        // Sin archivos no hay nada que borrar ni restos.
        assert!(delete_cache_files(&path).is_empty());
    }

    #[test]
    fn lo_que_no_se_puede_borrar_queda_como_resto() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.sqlite");
        // Una carpeta con el nombre del -wal no se borra con remove_file en ningún sistema.
        let wal = PathBuf::from(format!("{}-wal", path.display()));
        std::fs::create_dir_all(&wal).unwrap();
        std::fs::write(&path, b"x").unwrap();
        assert_eq!(delete_cache_files(&path), vec![wal]);
        assert!(!path.exists());
    }

    #[test]
    fn el_borrado_espera_a_que_se_suelten_los_lectores_antiguos() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.sqlite");
        let storage = Storage::open(CacheMode::Disco(path.clone())).unwrap();
        let old = Arc::new(storage.readers(1).unwrap());
        drop(storage);
        let weak = Arc::downgrade(&old);
        let released = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader = {
            let released = released.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                released.store(true, Ordering::SeqCst);
                drop(old);
            })
        };
        assert!(delete_cache_files_when_released(
            &path,
            &weak,
            Duration::from_secs(10)
        ));
        assert!(released.load(Ordering::SeqCst), "esperó al lector");
        for file in sidecars(&path) {
            assert!(!file.exists(), "{}", file.display());
        }
        reader.join().unwrap();
    }

    #[test]
    fn el_borrado_no_espera_mas_que_su_plazo() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.sqlite");
        let wal = PathBuf::from(format!("{}-wal", path.display()));
        std::fs::create_dir_all(&wal).unwrap();
        let alive = Arc::new(());
        let start = std::time::Instant::now();
        assert!(!delete_cache_files_when_released(
            &path,
            &Arc::downgrade(&alive),
            Duration::from_millis(100)
        ));
        let waited = start.elapsed();
        assert!(waited >= Duration::from_millis(100), "{waited:?}");
        assert!(waited < Duration::from_secs(5), "{waited:?}");
    }

    #[test]
    fn sin_lectores_vivos_se_borra_sin_esperar() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.sqlite");
        std::fs::write(&path, b"x").unwrap();
        let start = std::time::Instant::now();
        assert!(delete_cache_files_when_released(
            &path,
            &std::sync::Weak::<()>::new(),
            Duration::from_secs(10)
        ));
        assert!(start.elapsed() < Duration::from_secs(1));
        assert!(!path.exists());
    }

    #[test]
    fn modo_wal_en_archivo() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("t.db")).unwrap();
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }

    // ------------------------------------------------------------ checkpoint del WAL (D8)

    fn wal_len(path: &Path) -> u64 {
        std::fs::metadata(format!("{}-wal", path.display()))
            .map(|m| m.len())
            .unwrap_or(0)
    }

    const BIG_TX: &str = "BEGIN;
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 160)
           INSERT INTO junk SELECT randomblob(65536) FROM n;
         COMMIT;";

    fn disk_with_junk() -> (tempfile::TempDir, Storage, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.sqlite");
        let storage = Storage::open(CacheMode::Disco(path.clone())).unwrap();
        storage
            .writer
            .execute_batch("CREATE TABLE junk (b BLOB);")
            .unwrap();
        (dir, storage, path)
    }

    /// Caché en disco con un WAL por encima de su límite (una transacción de 10 MiB).
    fn big_wal() -> (tempfile::TempDir, Storage, PathBuf) {
        let (dir, storage, path) = disk_with_junk();
        storage.writer.execute_batch(BIG_TX).unwrap();
        assert!(
            wal_len(&path) > JOURNAL_SIZE_LIMIT as u64,
            "{}",
            wal_len(&path)
        );
        (dir, storage, path)
    }

    #[test]
    fn sin_lectores_el_checkpoint_deja_el_wal_por_debajo_del_limite() {
        let (_dir, storage, path) = big_wal();
        assert_eq!(
            checkpoint_if_large(&storage.writer, &storage.target).unwrap(),
            Checkpoint::Done
        );
        assert!(
            wal_len(&path) <= JOURNAL_SIZE_LIMIT as u64,
            "{}",
            wal_len(&path)
        );
        assert_eq!(
            checkpoint_if_large(&storage.writer, &storage.target).unwrap(),
            Checkpoint::NotNeeded,
            "ya está por debajo"
        );
    }

    #[test]
    fn con_un_lector_abierto_no_bloquea_y_se_completa_al_cerrarse() {
        let (_dir, storage, path) = disk_with_junk();
        let reader = ReadPool::open(&storage.target, 1).unwrap();
        let (hold_tx, hold_rx) = std::sync::mpsc::channel::<()>();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<()>();
        let pool = std::sync::Arc::new(reader);
        let p2 = pool.clone();
        let holder = std::thread::spawn(move || {
            p2.with(|c| {
                c.execute_batch("BEGIN")?;
                let _: i64 = c.query_row("SELECT COUNT(*) FROM junk", [], |r| r.get(0))?;
                ready_tx.send(()).ok();
                hold_rx.recv().ok();
                c.execute_batch("COMMIT")?;
                Ok(())
            })
            .unwrap();
        });
        ready_rx.recv().unwrap();
        // El lote llega con el lector a mitad de su lectura: el WAL no se puede reiniciar.
        storage.writer.execute_batch(BIG_TX).unwrap();
        assert!(wal_len(&path) > JOURNAL_SIZE_LIMIT as u64);
        let t = std::time::Instant::now();
        let first = checkpoint_if_large(&storage.writer, &storage.target).unwrap();
        let blocked = t.elapsed();
        assert_eq!(first, Checkpoint::Busy);
        // Muy por debajo de la espera normal de 5 s; holgado para runners lentos (macOS en CI).
        assert!(blocked < Duration::from_millis(1500), "{blocked:?}");
        // El escritor sigue con su espera normal para lo demás.
        storage
            .writer
            .execute("INSERT INTO junk VALUES (x'00')", [])
            .unwrap();
        hold_tx.send(()).unwrap();
        holder.join().unwrap();
        assert_eq!(
            checkpoint_if_large(&storage.writer, &storage.target).unwrap(),
            Checkpoint::Done
        );
        assert!(wal_len(&path) <= JOURNAL_SIZE_LIMIT as u64);
    }

    #[test]
    fn en_memoria_no_se_intenta() {
        let storage = Storage::open(CacheMode::Memoria).unwrap();
        assert_eq!(
            checkpoint_if_large(&storage.writer, &storage.target).unwrap(),
            Checkpoint::NotNeeded
        );
    }

    #[test]
    fn el_wal_no_se_acumula_con_trabajo_y_lectores_continuos() {
        let (_dir, storage, path) = disk_with_junk();
        storage.writer.execute_batch(BIG_TX).unwrap();
        let pool = std::sync::Arc::new(storage.readers(2).unwrap());
        let (ready, active) = std::sync::mpsc::sync_channel(0);
        let finished = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader = {
            let pool = pool.clone();
            let finished = finished.clone();
            std::thread::spawn(move || {
                pool.with(|conn| {
                    conn.execute_batch("BEGIN")?;
                    let _: i64 = conn.query_row("SELECT COUNT(*) FROM junk", [], |r| r.get(0))?;
                    ready.send(())?;
                    // La consulta solapa los lotes hasta que el escritor pide un hueco. Si no
                    // hay coordinación, mantiene fijado el WAL durante toda la tanda.
                    let deadline = std::time::Instant::now() + Duration::from_secs(15);
                    while !finished.load(Ordering::Acquire) && pool.admission.try_lock().is_ok() {
                        assert!(
                            std::time::Instant::now() < deadline,
                            "el escritor no avanzó"
                        );
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    conn.execute_batch("COMMIT")?;
                    Ok(())
                })
                .unwrap();
            })
        };
        active.recv_timeout(Duration::from_secs(5)).unwrap();
        let mut peak = 0;
        let mut truncated = 0;
        for _ in 0..12 {
            storage
                .writer
                .execute("UPDATE junk SET b = randomblob(65536)", [])
                .unwrap();
            peak = peak.max(wal_len(&path));
            match pool
                .checkpoint_under_pressure(&storage.writer, &storage.target)
                .unwrap()
            {
                Checkpoint::Done => {
                    assert_eq!(wal_len(&path), 0);
                    truncated += 1;
                }
                Checkpoint::NotNeeded => {}
                Checkpoint::Busy => panic!("el pool debía liberar todas sus lecturas"),
            }
        }
        finished.store(true, Ordering::Release);
        reader.join().unwrap();
        eprintln!("WAL máximo bajo contención: {peak} bytes");
        assert!(peak <= 48 * 1024 * 1024);
        assert!((1..12).contains(&truncated), "{truncated} truncados");
        assert_eq!(
            pool.with(
                |c| Ok(c.query_row("SELECT COUNT(*) FROM junk", [], |r| r.get::<_, i64>(0))?)
            )
            .unwrap(),
            160
        );
    }
}
