//! Ventana principal liberada en la bandeja: al cerrarla se oculta como siempre y, si sigue
//! oculta pasado `RELEASE_AFTER`, se destruye para liberar su WebView2 (unos 150–200 MB). El
//! backend (ingesta, vigilante, cachés, bandeja y panel) sigue vivo. Al volver a pedirla se
//! recrea con la configuración de `tauri.conf.json`, el tamaño y la posición que tenía, y se
//! enseña cuando el frontend avisa de su primera pintura (`main_ready`), sin flash blanco.
//!
//! Medición: `AGENTBOARD_RELEASE_AFTER_SECS` acorta la espera (solo para medir; sin ella, 3 min).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::Manager;

use crate::visibility::set_webview_visible;

/// Etiqueta de la ventana principal (la de `tauri.conf.json`).
pub const MAIN: &str = "main";

/// Tiempo oculta antes de liberar la ventana.
pub const RELEASE_AFTER: Duration = Duration::from_secs(180);

/// Variable de entorno, solo para medir, que acorta `RELEASE_AFTER` (en segundos).
pub const RELEASE_AFTER_ENV: &str = "AGENTBOARD_RELEASE_AFTER_SECS";

/// Si el frontend no avisa de su primera pintura, la ventana recreada se enseña igualmente.
const READY_FALLBACK: Duration = Duration::from_secs(3);

/// Fondo de la ventana recreada mientras carga (`--bg` de `tokens.css`): sin flash blanco.
const BACKGROUND: tauri::window::Color = tauri::window::Color(0x0f, 0x0f, 0x10, 0xff);

/// Espera hasta liberar: `RELEASE_AFTER` salvo un valor válido de `RELEASE_AFTER_ENV`.
pub fn release_after(env: Option<String>) -> Duration {
    env.and_then(|v| v.trim().parse::<u64>().ok())
        .map_or(RELEASE_AFTER, Duration::from_secs)
}

/// La app sigue viva al cerrarse su última ventana (queda en la bandeja); solo sale con una
/// salida pedida por código (`Salir` de la bandeja, reinicio del actualizador).
pub fn keep_running_on_exit_request(code: Option<i32>) -> bool {
    code.is_none()
}

/// Plazo pendiente para liberar la ventana.
#[derive(Debug, Default)]
pub struct ReleaseState {
    deadline: Option<Instant>,
}

impl ReleaseState {
    /// La ventana se ocultó en `now`: se libera en `now + after` (un nuevo cierre reinicia el plazo).
    pub fn hidden(&mut self, now: Instant, after: Duration) {
        self.deadline = Some(now + after);
    }

    /// La ventana se volvió a enseñar: no hay nada que liberar.
    pub fn shown(&mut self) {
        self.deadline = None;
    }

    /// Cuánto falta para el plazo (`None` sin plazo).
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.deadline.map(|d| d.saturating_duration_since(now))
    }

    /// `true` si el plazo venció en `now`, y lo consume.
    pub fn take_due(&mut self, now: Instant) -> bool {
        match self.deadline {
            Some(d) if d <= now => {
                self.deadline = None;
                true
            }
            _ => false,
        }
    }
}

/// Temporizador de liberación: un solo hilo para toda la vida de la app, sin importar
/// cuántas veces se cierre y se abra la ventana.
pub struct ReleaseTimer {
    shared: Arc<(Mutex<ReleaseState>, Condvar)>,
    after: Duration,
}

impl ReleaseTimer {
    /// Arranca el hilo; `release` se llama en él cada vez que vence un plazo.
    pub fn spawn(after: Duration, release: impl Fn() + Send + 'static) -> std::io::Result<Self> {
        let shared = Arc::new((Mutex::new(ReleaseState::default()), Condvar::new()));
        let worker = shared.clone();
        std::thread::Builder::new()
            .name("main-window-release".into())
            .spawn(move || run(&worker, release))?;
        Ok(Self { shared, after })
    }

    pub fn hidden(&self) {
        self.update(|s| s.hidden(Instant::now(), self.after));
    }

    pub fn shown(&self) {
        self.update(ReleaseState::shown);
    }

    fn update(&self, f: impl FnOnce(&mut ReleaseState)) {
        let (state, cv) = &*self.shared;
        let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut s);
        cv.notify_one();
    }
}

fn run(shared: &(Mutex<ReleaseState>, Condvar), release: impl Fn()) {
    let (state, cv) = shared;
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        let now = Instant::now();
        if s.take_due(now) {
            drop(s);
            release();
            s = state.lock().unwrap_or_else(|e| e.into_inner());
            continue;
        }
        s = match s.wait(now) {
            None => cv.wait(s).unwrap_or_else(|e| e.into_inner()),
            Some(d) => cv.wait_timeout(s, d).unwrap_or_else(|e| e.into_inner()).0,
        };
    }
}

/// Tamaño, posición y estado de la ventana al liberarla, para recrearla igual.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Geometry {
    position: tauri::PhysicalPosition<i32>,
    size: tauri::PhysicalSize<u32>,
    maximized: bool,
}

/// Estado de la ventana principal que comparten la bandeja, los eventos de ventana y `main_ready`.
pub struct MainWindow {
    timer: Option<ReleaseTimer>,
    geometry: Mutex<Option<Geometry>>,
    /// Desde cuándo se está recreando, hasta que se enseña.
    recreating_since: Mutex<Option<Instant>>,
    creating: AtomicBool,
}

impl MainWindow {
    /// Estado con su temporizador; sin hilo (raro), la ventana simplemente no se libera.
    pub fn new(app: &tauri::AppHandle) -> Self {
        let after = release_after(std::env::var(RELEASE_AFTER_ENV).ok());
        let handle = app.clone();
        let timer = ReleaseTimer::spawn(after, move || {
            let app = handle.clone();
            let _ = handle.run_on_main_thread(move || release(&app));
        })
        .map_err(|e| tracing::warn!("agentboard: sin temporizador para liberar la ventana: {e}"))
        .ok();
        Self {
            timer,
            geometry: Mutex::new(None),
            recreating_since: Mutex::new(None),
            creating: AtomicBool::new(false),
        }
    }

    /// La ventana principal se cerró a la bandeja.
    pub fn hidden(&self) {
        if let Some(t) = &self.timer {
            t.hidden();
        }
    }

    fn shown(&self) {
        if let Some(t) = &self.timer {
            t.shown();
        }
    }
}

/// Libera la ventana principal si sigue oculta (en el hilo de la interfaz, como `show_main`,
/// así que no puede cruzarse con una reapertura).
fn release(app: &tauri::AppHandle) {
    let Some(w) = app.get_webview_window(MAIN) else {
        return;
    };
    if w.is_visible().unwrap_or(true) {
        return;
    }
    if let (Some(state), Ok(position), Ok(size)) = (
        app.try_state::<MainWindow>(),
        w.outer_position(),
        w.inner_size(),
    ) {
        let maximized = w.is_maximized().unwrap_or(false);
        *state.geometry.lock().unwrap_or_else(|e| e.into_inner()) = Some(Geometry {
            position,
            size,
            maximized,
        });
    }
    match w.destroy() {
        Ok(()) => tracing::info!("agentboard: ventana principal liberada"),
        Err(e) => tracing::warn!("agentboard: no se pudo liberar la ventana principal: {e}"),
    }
}

/// Enseña la ventana principal; si se liberó, la recrea (y se enseña al pintarse).
pub fn show(app: &tauri::AppHandle) {
    let state = app.try_state::<MainWindow>();
    if let Some(s) = &state {
        s.shown();
    }
    if let Some(w) = app.get_webview_window(MAIN) {
        // Recreándose: la enseña `main_ready` (o el plazo de respaldo) ya pintada.
        let pending = state.as_ref().is_some_and(|s| {
            s.recreating_since
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some()
        });
        if !pending {
            reveal(&w);
        }
        return;
    }
    let Some(s) = state else {
        return;
    };
    if s.creating.swap(true, Ordering::SeqCst) {
        return;
    }
    *s.recreating_since.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    let app = app.clone();
    // WebView2 se bloquea si se crea una ventana desde un evento o un comando síncrono en el
    // hilo de la interfaz: se crea desde otro hilo y Tauri la construye en el suyo.
    let spawned = std::thread::Builder::new()
        .name("main-window-create".into())
        .spawn(move || {
            let built = build(&app);
            if let Some(s) = app.try_state::<MainWindow>() {
                s.creating.store(false, Ordering::SeqCst);
            }
            match built {
                Ok(_) => {
                    // Respaldo: si el frontend no avisa, se enseña igualmente.
                    std::thread::sleep(READY_FALLBACK);
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || ready(&handle));
                }
                Err(e) => {
                    if let Some(s) = app.try_state::<MainWindow>() {
                        *s.recreating_since.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    }
                    tracing::warn!("agentboard: no se pudo recrear la ventana principal: {e}");
                }
            }
        });
    if let Err(e) = spawned {
        s.creating.store(false, Ordering::SeqCst);
        *s.recreating_since.lock().unwrap_or_else(|e| e.into_inner()) = None;
        tracing::warn!("agentboard: no se pudo recrear la ventana principal: {e}");
    }
}

/// La ventana de `tauri.conf.json`, oculta y con fondo oscuro hasta su primera pintura, con
/// `?restore=1` para que el frontend recupere el filtro de la sesión, y donde estaba.
fn build(app: &tauri::AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    let mut config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == MAIN)
        .cloned()
        .unwrap_or_default();
    config.label = MAIN.into();
    config.url = tauri::WebviewUrl::App("index.html?restore=1".into());
    config.visible = false;
    let w = tauri::WebviewWindowBuilder::from_config(app, &config)?
        .background_color(BACKGROUND)
        .build()?;
    let geometry = app
        .try_state::<MainWindow>()
        .and_then(|s| *s.geometry.lock().unwrap_or_else(|e| e.into_inner()));
    if let Some(g) = geometry {
        let _ = w.set_size(g.size);
        let _ = w.set_position(g.position);
        if g.maximized {
            let _ = w.maximize();
        }
    }
    Ok(w)
}

/// La ventana recreada ya está pintada: se enseña (una sola vez) y se registra cuánto tardó.
fn ready(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<MainWindow>() else {
        return;
    };
    let Some(since) = state
        .recreating_since
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
    else {
        return;
    };
    if let Some(w) = app.get_webview_window(MAIN) {
        reveal(&w);
        tracing::info!(
            "agentboard: ventana recreada en {} ms",
            since.elapsed().as_millis()
        );
    }
}

fn reveal(w: &tauri::WebviewWindow) {
    set_webview_visible(w, true);
    let _ = w.show();
    let _ = w.unminimize();
    let _ = w.set_focus();
}

/// El frontend de la ventana principal ya pintó su primer fotograma.
#[tauri::command]
pub fn main_ready(app: tauri::AppHandle) {
    ready(&app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    const AFTER: Duration = Duration::from_secs(180);

    #[test]
    fn sin_variable_de_entorno_espera_tres_minutos() {
        assert_eq!(RELEASE_AFTER, Duration::from_secs(180));
        assert_eq!(release_after(None), RELEASE_AFTER);
        assert_eq!(release_after(Some("abc".into())), RELEASE_AFTER);
        assert_eq!(release_after(Some("-5".into())), RELEASE_AFTER);
        assert_eq!(release_after(Some(" 5 ".into())), Duration::from_secs(5));
        assert_eq!(release_after(Some("0".into())), Duration::ZERO);
    }

    #[test]
    fn solo_sale_con_una_salida_pedida_por_codigo() {
        assert!(keep_running_on_exit_request(None));
        assert!(!keep_running_on_exit_request(Some(0)));
        assert!(!keep_running_on_exit_request(Some(1)));
    }

    #[test]
    fn se_libera_pasado_el_plazo() {
        let t0 = Instant::now();
        let mut s = ReleaseState::default();
        assert_eq!(s.wait(t0), None);
        s.hidden(t0, AFTER);
        assert_eq!(s.wait(t0), Some(AFTER));
        assert!(!s.take_due(t0 + AFTER - Duration::from_millis(1)));
        assert!(s.take_due(t0 + AFTER));
        assert!(!s.take_due(t0 + AFTER * 2), "se libera una sola vez");
        assert_eq!(s.wait(t0 + AFTER), None);
    }

    #[test]
    fn reabrir_antes_cancela_la_liberacion() {
        let t0 = Instant::now();
        let mut s = ReleaseState::default();
        s.hidden(t0, AFTER);
        s.shown();
        assert!(!s.take_due(t0 + AFTER * 2));
        assert_eq!(s.wait(t0), None);
    }

    #[test]
    fn otro_cierre_reinicia_el_plazo() {
        let t0 = Instant::now();
        let mut s = ReleaseState::default();
        s.hidden(t0, AFTER);
        s.shown();
        s.hidden(t0 + Duration::from_secs(100), AFTER);
        assert!(!s.take_due(t0 + AFTER));
        assert!(s.take_due(t0 + Duration::from_secs(100) + AFTER));
    }

    #[test]
    fn plazo_vencido_no_espera() {
        let t0 = Instant::now();
        let mut s = ReleaseState::default();
        s.hidden(t0, AFTER);
        assert_eq!(s.wait(t0 + AFTER * 2), Some(Duration::ZERO));
    }

    fn wait_for(cond: impl Fn() -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            if cond() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        cond()
    }

    #[test]
    fn el_hilo_libera_tras_el_plazo_y_reabrir_antes_lo_cancela() {
        let fired = Arc::new(AtomicUsize::new(0));
        let counter = fired.clone();
        let timer = ReleaseTimer::spawn(Duration::from_millis(40), move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();

        timer.hidden();
        timer.shown();
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(fired.load(Ordering::SeqCst), 0, "reabrir antes lo cancela");

        timer.hidden();
        assert!(wait_for(|| fired.load(Ordering::SeqCst) == 1));
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(
            fired.load(Ordering::SeqCst),
            1,
            "una sola liberación por cierre"
        );
    }

    #[test]
    fn varios_cierres_y_aperturas_seguidos_liberan_una_vez() {
        let fired = Arc::new(AtomicUsize::new(0));
        let counter = fired.clone();
        let timer = ReleaseTimer::spawn(Duration::from_millis(40), move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        for _ in 0..50 {
            timer.hidden();
            timer.shown();
        }
        timer.hidden();
        assert!(wait_for(|| fired.load(Ordering::SeqCst) == 1));
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(fired.load(Ordering::SeqCst), 1);
        // Tras liberarla, otro cierre (de la ventana recreada) vuelve a programarla.
        timer.hidden();
        assert!(wait_for(|| fired.load(Ordering::SeqCst) == 2));
    }

    #[test]
    fn la_ventana_recreada_usa_la_configuracion_y_se_ensena_al_pintarse() {
        let src = include_str!("main_window.rs");
        let build = &src[src.find("fn build(").unwrap()..src.find("fn ready(").unwrap()];
        for needle in [
            ".windows",
            "config.visible = false",
            "index.html?restore=1",
            "background_color(BACKGROUND)",
            "set_position",
            "set_size",
        ] {
            assert!(build.contains(needle), "falta {needle}");
        }
    }

    #[test]
    fn el_backend_no_depende_de_que_exista_la_ventana_principal() {
        for (name, src) in [
            ("lib.rs", include_str!("lib.rs")),
            ("tray.rs", include_str!("tray.rs")),
            ("alerts.rs", include_str!("alerts.rs")),
            ("commands.rs", include_str!("commands.rs")),
        ] {
            for (i, line) in src.lines().enumerate() {
                let window = line.contains("get_webview_window") || line.contains(".emit(");
                assert!(
                    !(window && (line.contains(".unwrap()") || line.contains(".expect("))),
                    "{name}:{}: {line}",
                    i + 1
                );
            }
        }
    }
}
