//! Arranque: qué va en el camino crítico de `setup` y qué queda cuando algo falla.
//!
//! Orden de `lib.rs::run`:
//!
//! 1. Antes de Tauri: trazas y gancho de fallo fatal ([`install_fatal_hook`]).
//! 2. En `setup`, en el hilo principal (lo que hace falta para la ventana y la bandeja):
//!    borrar las bases heredadas, leer los ajustes, abrir la caché (en memoria si no se puede en
//!    disco, avisando con [`memory_fallback_notice`]) y sus lectores, la bandeja, el panel, el
//!    hilo de ingesta y el `AppState`.
//! 3. En segundo plano, sin retrasar la ventana:
//!    - hilo `github-token-migration`: mueve el token antiguo de `settings.json` al llavero
//!      ([`migrate_token_in_background`]); los ajustes ya se leyeron en el paso 2.
//!    - hilo `startup-prices`: lee la caché de precios del disco, la instala y encola la
//!      sincronización de precios y después el escaneo inicial ([`prices_then_scan`]). El hilo
//!      de ingesta atiende sus trabajos en orden, así que el escaneo nunca calcula costes con un
//!      catálogo sin instalar. Luego arranca el refresco periódico de precios (que parte del
//!      catálogo ya instalado) y el vigilante de logs, en el mismo orden que antes.

use crate::db::CacheMode;
use crate::github::secrets::SecretStore;
use crate::ingest_thread::{IngestHandle, Origen};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Lo que el arranque pide al hilo de ingesta (un doble en los tests).
pub trait IngestQueue {
    fn catalog_changed(&self);
    fn request(&self, origen: Origen);
}

impl IngestQueue for IngestHandle {
    fn catalog_changed(&self) {
        IngestHandle::catalog_changed(self)
    }
    fn request(&self, origen: Origen) {
        IngestHandle::request(self, origen)
    }
}

/// Instala el catálogo que da `load` y, por este orden, encola la sincronización de precios y el
/// escaneo inicial: la ingesta los atiende en orden, así que el escaneo ya ve los precios.
pub fn prices_then_scan<C>(
    load: impl FnOnce() -> C,
    install: impl FnOnce(C),
    ingest: &impl IngestQueue,
) {
    install(load());
    ingest.catalog_changed();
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

/// Archivo, en la carpeta de datos, donde queda constancia de un fallo fatal.
pub const FATAL_LOG: &str = "agentboard-error.log";

/// Añade `detail` con fecha a `dir/FATAL_LOG` (creando la carpeta). `None` si no se pudo.
pub fn write_fatal_log(dir: Option<&Path>, detail: &str) -> Option<PathBuf> {
    let dir = dir?;
    std::fs::create_dir_all(dir).ok()?;
    let path = dir.join(FATAL_LOG);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok()?;
    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    writeln!(file, "[{now}] {detail}").ok()?;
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
    use crate::github::secrets::{SecretError, SecretStore};
    use std::cell::RefCell;
    use std::sync::mpsc;
    use std::sync::Arc;
    use std::time::Duration;

    const WAIT: Duration = Duration::from_secs(5);

    #[derive(Debug, PartialEq)]
    enum Step {
        Install(&'static str),
        CatalogChanged,
        Scan(Origen),
    }

    #[derive(Default)]
    struct Recorder(RefCell<Vec<Step>>);

    impl IngestQueue for &Recorder {
        fn catalog_changed(&self) {
            self.0.borrow_mut().push(Step::CatalogChanged);
        }
        fn request(&self, origen: Origen) {
            self.0.borrow_mut().push(Step::Scan(origen));
        }
    }

    #[test]
    fn el_escaneo_inicial_se_pide_despues_de_instalar_y_sincronizar_los_precios() {
        let rec = Recorder::default();
        prices_then_scan(
            || "cache",
            |c| rec.0.borrow_mut().push(Step::Install(c)),
            &&rec,
        );
        assert_eq!(
            *rec.0.borrow(),
            vec![
                Step::Install("cache"),
                Step::CatalogChanged,
                Step::Scan(Origen::EscaneoInicial)
            ]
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
