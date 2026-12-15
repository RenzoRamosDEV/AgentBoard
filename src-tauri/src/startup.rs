//! Arranque: qué va en el camino crítico de `setup` y qué queda cuando algo falla.
//!
//! Orden de `lib.rs::run`:
//!
//! 1. Antes de Tauri: trazas y gancho de fallo fatal ([`install_fatal_hook`]).
//! 2. En `setup`, en el hilo principal (lo que hace falta para la ventana y la bandeja):
//!    leer los ajustes antes de tocar la carpeta de datos (sin `settings.json` y con esa carpeta
//!    vacía o sin crear es una instalación nueva y solo entonces se guarda su semilla de gris
//!    piedra; ver `settings::load_at_startup`), borrar las bases heredadas y los temporales de
//!    escrituras interrumpidas, abrir la caché (en memoria si no se puede en disco, avisando con
//!    [`memory_fallback_notice`])
//!    y sus lectores, la bandeja, el panel, el hilo de ingesta y el `AppState`.
//! 3. En segundo plano, sin retrasar la ventana:
//!    - hilo `github-token-migration`: mueve el token antiguo de `settings.json` al llavero
//!      ([`migrate_token_in_background`]); los ajustes ya se leyeron en el paso 2.
//!    - hilo `startup-prices`: lee la caché de precios del disco, pide a la ingesta que la
//!      aplique (sincroniza los precios y, si lo consigue, la publica) y, cuando responde,
//!      encola el escaneo inicial ([`prices_then_scan`]); así el escaneo nunca calcula costes con
//!      un catálogo sin aplicar. Luego arranca el refresco periódico de precios (que parte del
//!      catálogo ya publicado) y el vigilante de logs, en el mismo orden que antes.

use crate::db::CacheMode;
use crate::github::secrets::SecretStore;
use crate::ingest_thread::{IngestHandle, Origen};
use crate::pricing::source::CatalogState;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Lo que el arranque pide al hilo de ingesta (un doble en los tests).
pub trait IngestQueue<C> {
    /// Aplica el catálogo `candidate` y espera a que la ingesta responda.
    fn apply_catalog(&self, candidate: C) -> Result<(), String>;
    fn request(&self, origen: Origen);
}

impl IngestQueue<CatalogState> for IngestHandle {
    fn apply_catalog(&self, candidate: CatalogState) -> Result<(), String> {
        IngestHandle::apply_catalog(self, candidate)
    }
    fn request(&self, origen: Origen) {
        IngestHandle::request(self, origen)
    }
}

/// Aplica el catálogo que da `load` (sincroniza los precios y lo publica) y, después, encola el
/// escaneo inicial, que así ya ve los precios. Si no se pudo aplicar, el escaneo se pide igual.
pub fn prices_then_scan<C>(load: impl FnOnce() -> C, ingest: &impl IngestQueue<C>) {
    if let Err(e) = ingest.apply_catalog(load()) {
        tracing::warn!("agentboard: no se pudieron sincronizar los precios: {e}");
    }
    ingest.request(Origen::EscaneoInicial);
}

/// Tarea que se lanza una sola vez, en otro hilo o aquí mismo.
type Task = Box<dyn FnOnce() + Send>;

/// Corre `task` en un hilo llamado `name`; si no se puede crear, aquí mismo (devuelve `None`).
pub fn in_background(name: &str, task: impl FnOnce() + Send + 'static) -> Option<JoinHandle<()>> {
    let thread = name.to_string();
    spawn_or_inline(
        move |t| std::thread::Builder::new().name(thread).spawn(t),
        name,
        task,
    )
}

/// [`in_background`] con el lanzador inyectado. Un fallo al lanzar no pierde la tarea.
pub fn spawn_or_inline(
    spawn: impl FnOnce(Task) -> std::io::Result<JoinHandle<()>>,
    name: &str,
    task: impl FnOnce() + Send + 'static,
) -> Option<JoinHandle<()>> {
    let slot: Arc<Mutex<Option<Task>>> = Arc::new(Mutex::new(Some(Box::new(task))));
    let take = |slot: &Mutex<Option<Task>>| slot.lock().unwrap_or_else(|e| e.into_inner()).take();
    let theirs = slot.clone();
    match spawn(Box::new(move || {
        if let Some(task) = take(&theirs) {
            task();
        }
    })) {
        Ok(handle) => Some(handle),
        Err(e) => {
            tracing::warn!("agentboard: no se pudo crear el hilo {name}; se hace ahora: {e}");
            if let Some(task) = take(&slot) {
                task();
            }
            None
        }
    }
}

/// Mueve el token antiguo de los ajustes al llavero en otro hilo: un llavero lento no retrasa
/// la ventana.
pub fn migrate_token_in_background(
    store: Arc<dyn SecretStore>,
    settings_path: PathBuf,
) -> Option<JoinHandle<()>> {
    in_background("github-token-migration", move || {
        crate::github::account::migrate_plaintext_token(store.as_ref(), &settings_path)
    })
}

/// Aviso (título, texto) si la caché quedó en memoria sin que se pidiera «Solo en memoria».
pub fn memory_fallback_notice(
    memory_only: bool,
    actual: &CacheMode,
) -> Option<(&'static str, &'static str)> {
    (!memory_only && *actual == CacheMode::Memoria).then_some((
        "AgentBoard: caché solo en memoria",
        "No se pudo abrir la caché en disco. Esta sesión guarda los datos solo en memoria y la \
         próxima vez se volverán a leer todos los logs.",
    ))
}

/// Limpia los restos de reemplazos atómicos antes de lanzar los hilos que escriben esos archivos.
pub(crate) fn cleanup_atomic_temps(settings: Option<&Path>, data: Option<&Path>) {
    if let Some(path) = settings {
        crate::settings::cleanup_atomic_temps(path);
    }
    if let Some(dir) = data {
        for name in [
            crate::github::cache::TMP_NAME,
            crate::pricing::source::CACHE_TMP,
        ] {
            let path = dir.join(name);
            if path
                .symlink_metadata()
                .is_ok_and(|meta| meta.file_type().is_file())
            {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

/// Archivo, en la carpeta de datos, donde queda constancia de un fallo fatal.
pub const FATAL_LOG: &str = "agentboard-error.log";
const FATAL_LOG_BACKUP: &str = "agentboard-error.log.1";
const FATAL_LOG_LIMIT: usize = 1024 * 1024;
static FATAL_LOG_LOCK: Mutex<()> = Mutex::new(());

/// Añade `detail` con fecha a `dir/FATAL_LOG` (creando la carpeta). `None` si no se pudo.
pub fn write_fatal_log(dir: Option<&Path>, detail: &str) -> Option<PathBuf> {
    let dir = dir?;
    let _lock = FATAL_LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::create_dir_all(dir).ok()?;
    let path = dir.join(FATAL_LOG);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok()?;
    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    let prefix = format!("[{now}] ");
    let available = FATAL_LOG_LIMIT - prefix.len() - 1;
    let suffix = if detail.len() > available {
        " [detalle truncado]"
    } else {
        ""
    };
    let mut end = detail.len().min(available - suffix.len());
    while !detail.is_char_boundary(end) {
        end -= 1;
    }
    let entry = format!("{prefix}{}{suffix}\n", &detail[..end]);
    let file_size = file.metadata().ok()?.len();
    if file_size > (FATAL_LOG_LIMIT - entry.len()) as u64 {
        drop(file);
        // Acota también un log creado antes de que existiera la rotación.
        if file_size > FATAL_LOG_LIMIT as u64 {
            std::fs::OpenOptions::new()
                .write(true)
                .open(&path)
                .ok()?
                .set_len(FATAL_LOG_LIMIT as u64)
                .ok()?;
        }
        std::fs::rename(&path, dir.join(FATAL_LOG_BACKUP)).ok()?;
        file = std::fs::OpenOptions::new()
            .create_new(true)
            .append(true)
            .open(&path)
            .ok()?;
    }
    file.write_all(entry.as_bytes()).ok()?;
    Some(path)
}

/// Texto para la persona: qué pasó y, si se pudo guardar, dónde está el detalle.
pub fn fatal_message(log: Option<&Path>, detail: &str) -> String {
    let mut text = format!("AgentBoard se ha cerrado por un error:\n\n{detail}");
    if let Some(log) = log {
        text.push_str(&format!("\n\nDetalle guardado en:\n{}", log.display()));
    }
    text
}

/// Deja constancia de un fallo fatal: stderr, log en la carpeta de datos y, en Windows, un
/// diálogo nativo (sin dependencias: `MessageBoxW` de user32).
pub fn report_fatal(detail: &str) {
    report(detail, true);
}

fn report(detail: &str, dialog: bool) {
    let log = write_fatal_log(crate::db::data_dir().as_deref(), detail);
    let text = fatal_message(log.as_deref(), detail);
    eprintln!("{text}");
    if dialog {
        show_dialog(&text);
    }
}

/// ¿Cierra la app un pánico en el hilo `thread`? Con `panic = "abort"` (release), en cualquiera;
/// si no, solo en el principal (un hilo de fondo que muere no cierra la ventana).
pub fn panic_closes_app(aborts: bool, thread: Option<&str>) -> bool {
    aborts || thread == Some("main")
}

/// Con `panic = "abort"` (release) un pánico cierra la app sin más: antes, este gancho deja
/// constancia (log siempre; diálogo si la app se cierra). Tauri convierte en pánico un error de
/// `setup`.
pub fn install_fatal_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        let closes = panic_closes_app(cfg!(panic = "abort"), std::thread::current().name());
        report(&info.to_string(), closes);
    }));
}

#[cfg(windows)]
fn show_dialog(text: &str) {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    const MB_ICONERROR: u32 = 0x10;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, caption) = (wide(text), wide("AgentBoard"));
    // SAFETY: cadenas UTF-16 terminadas en 0 que viven hasta que vuelve la llamada; sin ventana
    // dueña (null), que user32 admite.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn show_dialog(_text: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_ajustes_se_deciden_antes_de_tocar_la_carpeta_de_datos() {
        let lib = include_str!("lib.rs");
        let setup = lib.find(".setup(|app| {").unwrap();
        let read = lib
            .find("settings::load_at_startup(path, db::data_dir().as_deref())")
            .expect("setup decide con la carpeta de datos si la instalación es nueva");
        assert!(setup < read);
        for step in [
            "db::remove_legacy_db()",
            "startup::cleanup_atomic_temps(",
            "db::Storage::open(",
            "pricing::source::startup_catalog(",
        ] {
            let at = lib.find(step).unwrap_or_else(|| panic!("{step} en lib.rs"));
            assert!(read < at, "los ajustes se leen antes de {step}");
        }
    }
    use crate::github::secrets::{SecretError, SecretStore};
    use std::cell::RefCell;
    use std::sync::mpsc;
    use std::sync::Arc;
    use std::time::Duration;

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn el_log_fatal_rota_antes_de_superar_un_mib() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join(FATAL_LOG);
        let backup = dir.path().join("agentboard-error.log.1");
        let limit = 1024 * 1024;
        let full = vec![b'a'; limit];
        std::fs::write(&log, &full).unwrap();
        std::fs::write(&backup, b"rotacion antigua").unwrap();

        assert_eq!(
            write_fatal_log(Some(dir.path()), "error nuevo"),
            Some(log.clone())
        );
        eprintln!("log tras append: {} bytes", log.metadata().unwrap().len());
        assert!(log.metadata().unwrap().len() <= limit as u64);
        assert_eq!(std::fs::read(&backup).unwrap(), full);
        assert!(std::fs::read_to_string(&log)
            .unwrap()
            .ends_with("error nuevo\n"));

        write_fatal_log(Some(dir.path()), &"á".repeat(limit)).unwrap();
        let oversized = std::fs::read_to_string(&log).unwrap();
        assert!(oversized.len() <= limit);
        assert!(oversized.ends_with("\n"));
        assert!(std::fs::read_to_string(&backup)
            .unwrap()
            .ends_with("error nuevo\n"));
        eprintln!(
            "log truncado: {} bytes, copia: {} bytes",
            oversized.len(),
            backup.metadata().unwrap().len()
        );

        std::fs::write(&log, vec![b'x'; limit + 1]).unwrap();
        write_fatal_log(Some(dir.path()), "tras actualizar").unwrap();
        assert_eq!(backup.metadata().unwrap().len(), limit as u64);
        assert!(std::fs::read_to_string(&log)
            .unwrap()
            .ends_with("tras actualizar\n"));
    }

    #[test]
    fn limpia_solo_los_temporales_propios_en_su_carpeta() {
        let config = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let settings = config.path().join("settings.json");
        let owned = [
            config.path().join("settings.json.Abc123xY.tmp"),
            data.path().join("github-cache.json.tmp"),
            data.path().join("pricing-cache.json.tmp"),
        ];
        let kept = [
            settings.clone(),
            config.path().join(".tmpAbc123"),
            config.path().join("settings.json.Abc123x.tmp"),
            config.path().join("settings.json.Abc_23xY.tmp"),
            config.path().join("pricing-cache.json.tmp"),
            data.path().join("settings.json.Abc123xY.tmp"),
            data.path().join("github-cache.json.tmp.bak"),
            data.path().join("pricing-cache.json"),
        ];
        for path in owned.iter().chain(&kept) {
            std::fs::write(path, b"fixture").unwrap();
        }
        cleanup_atomic_temps(Some(&settings), Some(data.path()));
        assert!(owned.iter().all(|p| !p.exists()));
        assert!(kept.iter().all(|p| std::fs::read(p).unwrap() == b"fixture"));
        // Los nombres exactos tampoco autorizan a borrar un directorio.
        std::fs::create_dir(&owned[2]).unwrap();
        cleanup_atomic_temps(Some(&settings), Some(data.path()));
        assert!(owned[2].is_dir());
    }

    #[derive(Debug, PartialEq)]
    enum Step {
        Apply(&'static str),
        Scan(Origen),
    }

    #[derive(Default)]
    struct Recorder {
        steps: RefCell<Vec<Step>>,
        fails: bool,
    }

    impl IngestQueue<&'static str> for &Recorder {
        fn apply_catalog(&self, candidate: &'static str) -> Result<(), String> {
            self.steps.borrow_mut().push(Step::Apply(candidate));
            if self.fails {
                Err("sin escritor".into())
            } else {
                Ok(())
            }
        }
        fn request(&self, origen: Origen) {
            self.steps.borrow_mut().push(Step::Scan(origen));
        }
    }

    #[test]
    fn el_escaneo_inicial_se_pide_despues_de_aplicar_los_precios() {
        let rec = Recorder::default();
        prices_then_scan(|| "cache", &&rec);
        assert_eq!(
            *rec.steps.borrow(),
            vec![Step::Apply("cache"), Step::Scan(Origen::EscaneoInicial)]
        );
    }

    #[test]
    fn si_no_se_pueden_aplicar_los_precios_el_escaneo_inicial_se_pide_igual() {
        let rec = Recorder {
            fails: true,
            ..Recorder::default()
        };
        prices_then_scan(|| "cache", &&rec);
        assert_eq!(
            *rec.steps.borrow(),
            vec![Step::Apply("cache"), Step::Scan(Origen::EscaneoInicial)]
        );
    }

    #[test]
    fn una_tarea_lenta_en_segundo_plano_no_bloquea_al_que_la_lanza() {
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let (done_tx, done_rx) = mpsc::channel();
        let handle = in_background("prueba-lenta", move || {
            release_rx.recv_timeout(WAIT).unwrap();
            done_tx
                .send(std::thread::current().name().map(String::from))
                .unwrap();
        });
        assert!(handle.is_some(), "va en su propio hilo");
        assert!(done_rx.try_recv().is_err(), "no esperó a la tarea");
        release_tx.send(()).unwrap();
        assert_eq!(
            done_rx.recv_timeout(WAIT).unwrap().as_deref(),
            Some("prueba-lenta")
        );
    }

    #[test]
    fn si_no_se_puede_crear_el_hilo_la_tarea_corre_en_el_momento() {
        let ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = ran.clone();
        let handle = spawn_or_inline(
            |_| Err(std::io::Error::other("sin hilos")),
            "prueba",
            move || flag.store(true, std::sync::atomic::Ordering::SeqCst),
        );
        assert!(handle.is_none());
        assert!(ran.load(std::sync::atomic::Ordering::SeqCst));
    }

    /// Llavero que tarda hasta que se le deja seguir, o que falla.
    struct SlowKeyring {
        release: std::sync::Mutex<mpsc::Receiver<()>>,
        fail: bool,
        saved: std::sync::Mutex<Option<String>>,
    }

    impl SecretStore for SlowKeyring {
        fn get(&self) -> Result<Option<String>, SecretError> {
            Ok(self.saved.lock().unwrap().clone())
        }
        fn set(&self, value: &str) -> Result<(), SecretError> {
            self.release.lock().unwrap().recv_timeout(WAIT).unwrap();
            if self.fail {
                return Err(SecretError);
            }
            *self.saved.lock().unwrap() = Some(value.into());
            Ok(())
        }
        fn delete(&self) -> Result<(), SecretError> {
            Ok(())
        }
    }

    fn legacy_settings() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"githubToken":"ghp_prueba","language":"es"}"#).unwrap();
        (dir, path)
    }

    fn migrate_with(fail: bool) -> (Arc<SlowKeyring>, PathBuf, tempfile::TempDir) {
        let (dir, path) = legacy_settings();
        let (release_tx, release_rx) = mpsc::channel();
        let store = Arc::new(SlowKeyring {
            release: std::sync::Mutex::new(release_rx),
            fail,
            saved: Default::default(),
        });
        let handle = migrate_token_in_background(store.clone(), path.clone());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("githubToken"),
            "el arranque no esperó al llavero"
        );
        release_tx.send(()).unwrap();
        handle.expect("en su propio hilo").join().unwrap();
        (store, path, dir)
    }

    #[test]
    fn un_llavero_lento_no_retrasa_el_arranque_y_el_token_acaba_en_el_llavero() {
        let (store, path, _dir) = migrate_with(false);
        assert_eq!(store.get().unwrap().as_deref(), Some("ghp_prueba"));
        assert!(!std::fs::read_to_string(&path)
            .unwrap()
            .contains("githubToken"));
    }

    #[test]
    fn con_un_llavero_que_falla_el_token_sale_igualmente_de_los_ajustes() {
        let (store, path, _dir) = migrate_with(true);
        assert_eq!(store.get().unwrap(), None);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("githubToken"));
        assert!(text.contains("language"), "el resto de ajustes se queda");
    }

    #[test]
    fn la_caché_en_memoria_sin_pedirla_avisa_y_pedida_o_en_disco_no() {
        assert!(memory_fallback_notice(false, &CacheMode::Memoria).is_some());
        assert_eq!(memory_fallback_notice(true, &CacheMode::Memoria), None);
        let disk = CacheMode::Disco(PathBuf::from("cache.sqlite"));
        assert_eq!(memory_fallback_notice(false, &disk), None);
        assert_eq!(memory_fallback_notice(true, &disk), None);
    }

    #[test]
    fn un_disco_que_no_se_puede_abrir_arranca_en_memoria_y_avisa() {
        let dir = tempfile::tempdir().unwrap();
        // La carpeta de la caché es un archivo: SQLite no puede crear la base.
        let blocker = dir.path().join("no-es-carpeta");
        std::fs::write(&blocker, "x").unwrap();
        let storage = crate::db::Storage::open(CacheMode::Disco(blocker.join("cache.sqlite")))
            .expect("en memoria, sin abortar");
        assert_eq!(storage.mode, CacheMode::Memoria);
        let (title, body) = memory_fallback_notice(false, &storage.mode).unwrap();
        assert!(!title.is_empty());
        assert!(body.contains("memoria"), "{body}");
    }

    #[test]
    fn el_fallo_fatal_queda_en_un_log_de_la_carpeta_de_datos_y_se_acumula() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("agentboard");
        let log = write_fatal_log(Some(&data), "primero").expect("crea la carpeta");
        assert_eq!(log, data.join(FATAL_LOG));
        write_fatal_log(Some(&data), "segundo\ncon dos líneas").unwrap();
        let text = std::fs::read_to_string(&log).unwrap();
        let first = text.find("primero").unwrap();
        let second = text.find("segundo\ncon dos líneas").unwrap();
        assert!(first < second, "{text}");
        assert_eq!(text.lines().filter(|l| l.starts_with('[')).count(), 2);
    }

    #[test]
    fn sin_carpeta_de_datos_o_sin_poder_escribir_no_hay_log_pero_no_falla() {
        assert_eq!(write_fatal_log(None, "x"), None);
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("archivo");
        std::fs::write(&file, "x").unwrap();
        assert_eq!(write_fatal_log(Some(&file), "x"), None);
    }

    #[test]
    fn el_dialogo_sale_solo_si_el_panico_cierra_la_app() {
        assert!(panic_closes_app(true, Some("ingest")));
        assert!(panic_closes_app(true, None));
        assert!(panic_closes_app(false, Some("main")));
        assert!(!panic_closes_app(false, Some("ingest")));
        assert!(!panic_closes_app(false, None));
    }

    #[test]
    fn el_mensaje_fatal_dice_que_pasó_y_dónde_está_el_log() {
        let log = Path::new("/datos/agentboard").join(FATAL_LOG);
        let text = fatal_message(Some(&log), "no hay bandeja");
        assert!(text.contains("no hay bandeja"), "{text}");
        assert!(text.contains(&log.display().to_string()), "{text}");
        let text = fatal_message(None, "no hay bandeja");
        assert!(text.contains("no hay bandeja"), "{text}");
        assert!(!text.contains(FATAL_LOG), "{text}");
    }
}
