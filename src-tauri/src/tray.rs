//! Bandeja del sistema: menú con el gasto de hoy y las acciones «Panel de hoy»,
//! «Mostrar AgentBoard» y «Salir», y el panel emergente (ventana `panel`) con la UI
//! real de AgentBoard, al estilo de los applets: se abre pegado al cursor desde el
//! menú y se esconde al perder el foco (ver `on_window_event` en `lib.rs`). El panel se
//! crea la primera vez que se pide, con su propia página (`tray.html`). El menú se
//! reconstruye tras un escaneo solo si cambia su contenido.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::image::Image;
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIcon;
use tauri::{Emitter, Manager, Wry};

use crate::visibility::set_webview_visible;

/// Etiqueta de la ventana del panel emergente.
pub const PANEL: &str = "panel";

/// «Hoy: $12.34», la línea informativa del menú.
pub fn today_line(today_usd: f64) -> String {
    format!("Hoy: ${today_usd:.2}")
}

/// Icono de la barra de menús de macOS: silueta negra de 22 pt @2x en RGBA crudo, que el
/// sistema pinta como plantilla según el tema. `tray-template.png` es la misma imagen.
pub fn template_icon() -> Image<'static> {
    Image::new(include_bytes!("../icons/tray-template.rgba"), 44, 44)
}

/// Último valor aplicado a la bandeja (línea del menú, tooltip): solo se vuelve a aplicar
/// si cambia. Si aplicarlo falla, se reintenta con el siguiente aviso.
pub struct LastApplied<T>(Mutex<Option<T>>);

impl<T> Default for LastApplied<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T: PartialEq> LastApplied<T> {
    /// Llama a `apply` con `value` si es distinto del último aplicado con éxito (`true`).
    pub fn apply_if_changed(&self, value: T, apply: impl FnOnce(&T) -> bool) {
        let Ok(mut last) = self.0.lock() else {
            return;
        };
        if last.as_ref() == Some(&value) {
            return;
        }
        if apply(&value) {
            *last = Some(value);
        }
    }
}

/// Reconstruye el menú de la bandeja con el gasto de hoy, solo si su línea cambió.
pub fn refresh(
    app: &tauri::AppHandle,
    readers: &crate::db::ReadPool,
    tray: &TrayIcon,
    menu: &LastApplied<String>,
) {
    let Ok(today) = readers.with(|conn| Ok(crate::alerts::today_spent(conn).unwrap_or(0.0))) else {
        return;
    };
    menu.apply_if_changed(today_line(today), |line| match build_menu(app, line) {
        Ok(menu) => tray.set_menu(Some(menu)).is_ok(),
        Err(e) => {
            tracing::warn!("agentboard: no se pudo reconstruir el menú de la bandeja: {e}");
            false
        }
    });
}

/// Menú de la bandeja: el gasto de hoy (informativo) y las acciones de siempre,
/// con los mismos ids que maneja `build_tray` («panel», «show», «quit»).
fn build_menu(app: &tauri::AppHandle, today: &str) -> tauri::Result<Menu<Wry>> {
    let today = MenuItem::new(app, today, false, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let panel = MenuItem::with_id(app, "panel", "Panel de hoy", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "Mostrar AgentBoard", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?;
    let items: [&dyn IsMenuItem<Wry>; 5] = [&today, &sep, &panel, &show, &quit];
    Menu::with_items(app, &items)
}

/// Enseña la ventana principal (la recrea si se liberó en la bandeja) y esconde el panel si
/// estaba abierto. También es el comando `show_main` que invoca el propio panel («Abrir
/// AgentBoard», sesiones).
#[tauri::command]
pub fn show_main(app: tauri::AppHandle) {
    if let Some(panel) = app.get_webview_window(PANEL) {
        let _ = panel.hide();
        set_webview_visible(&panel, false);
    }
    crate::main_window::show(&app);
}

/// Panel en construcción: los clics que lleguen mientras tanto no crean otro.
static PANEL_CREATING: AtomicBool = AtomicBool::new(false);

/// Abre el panel emergente junto al cursor (el clic viene del menú de la bandeja) y lo
/// enfoca; al perder el foco se esconde solo. La primera vez lo crea.
pub fn show_panel(app: &tauri::AppHandle) {
    request_panel(
        app.get_webview_window(PANEL),
        &PANEL_CREATING,
        |panel| reveal_panel(app, &panel),
        || {
            let app = app.clone();
            // WebView2 se bloquea si se crea una ventana desde un evento en el hilo de la
            // interfaz: se crea desde otro hilo y Tauri la construye en el suyo.
            let spawned = std::thread::Builder::new()
                .name("tray-panel".into())
                .spawn(move || {
                    finish_panel(&PANEL_CREATING, build_panel(&app), |panel| {
                        reveal_panel(&app, &panel)
                    })
                });
            if let Err(e) = spawned {
                PANEL_CREATING.store(false, Ordering::SeqCst);
                tracing::warn!("agentboard: no se pudo crear el panel de la bandeja: {e}");
            }
        },
    );
}

/// Enseña el panel si ya existe; si no, pide crearlo (`create`) salvo que ya se esté creando.
fn request_panel<P>(
    existing: Option<P>,
    creating: &AtomicBool,
    reveal: impl FnOnce(P),
    create: impl FnOnce(),
) {
    if let Some(panel) = existing {
        reveal(panel);
    } else if !creating.swap(true, Ordering::SeqCst) {
        create();
    }
}

/// Fin de la creación del panel: se puede volver a pedir y, si se creó, se enseña.
fn finish_panel<P, E: std::fmt::Display>(
    creating: &AtomicBool,
    built: Result<P, E>,
    reveal: impl FnOnce(P),
) {
    creating.store(false, Ordering::SeqCst);
    match built {
        Ok(panel) => reveal(panel),
        Err(e) => tracing::warn!("agentboard: no se pudo crear el panel de la bandeja: {e}"),
    }
}

/// Ventana del panel, como un applet: sin bordes, encima de todo y fuera de la barra de
/// tareas. Nace oculta y `reveal_panel` la coloca y la enseña.
fn build_panel(app: &tauri::AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    tauri::WebviewWindowBuilder::new(app, PANEL, tauri::WebviewUrl::App("tray.html".into()))
        .title("AgentBoard — Hoy")
        .inner_size(360.0, 480.0)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .build()
}

fn reveal_panel(app: &tauri::AppHandle, panel: &tauri::WebviewWindow) {
    position_panel(app, panel);
    set_webview_visible(panel, true);
    let _ = panel.show();
    let _ = panel.set_focus();
    // El panel se refresca nada más abrirse, sin esperar a su recarga periódica.
    let _ = app.emit_to(PANEL, "panel://shown", ());
}

/// Separación entre el panel y los bordes del área útil del monitor.
const PANEL_MARGIN: i32 = 12;

/// Área útil de un monitor (sin la barra de tareas), en píxeles físicos.
#[derive(Clone, Copy)]
struct WorkArea {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl WorkArea {
    fn of(m: &tauri::Monitor) -> Self {
        let r = m.work_area();
        Self {
            x: r.position.x,
            y: r.position.y,
            width: r.size.width as i32,
            height: r.size.height as i32,
        }
    }
}

/// Coloca el panel junto al cursor dentro del área útil de su monitor, como un menú
/// flotante de la bandeja: encima del cursor si no cabe debajo y a su izquierda si no
/// cabe a la derecha, sin tapar nunca la barra de tareas. Sin cursor (Wayland), arriba
/// a la derecha del monitor primario; sin monitor, se queda donde esté.
fn position_panel(app: &tauri::AppHandle, panel: &tauri::WebviewWindow) {
    let (w, h) = panel
        .outer_size()
        .map(|s| (s.width as i32, s.height as i32))
        .unwrap_or((360, 500));
    let pos = if let Ok(cursor) = app.cursor_position() {
        let (cx, cy) = (cursor.x as i32, cursor.y as i32);
        if let Ok(Some(m)) = app.monitor_from_point(cursor.x, cursor.y) {
            Some(panel_origin((cx, cy), (w, h), WorkArea::of(&m)))
        } else {
            Some(((cx - w).max(0), (cy - h).max(0)))
        }
    } else if let Ok(Some(m)) = app.primary_monitor() {
        let area = WorkArea::of(&m);
        let x = area.x + area.width - w - PANEL_MARGIN;
        Some((x.max(area.x), area.y + PANEL_MARGIN))
    } else {
        None
    };
    if let Some((x, y)) = pos {
        let _ = panel.set_position(tauri::PhysicalPosition::new(x, y));
    }
}

/// Origen del panel: en el cursor si cabe, si no al otro lado de él, y siempre dentro
/// del área útil con `PANEL_MARGIN` de holgura.
fn panel_origin(cursor: (i32, i32), panel: (i32, i32), area: WorkArea) -> (i32, i32) {
    (
        axis_origin(cursor.0, panel.0, area.x, area.width),
        axis_origin(cursor.1, panel.1, area.y, area.height),
    )
}

fn axis_origin(cursor: i32, size: i32, start: i32, len: i32) -> i32 {
    let far = start + len - PANEL_MARGIN;
    let preferred = if cursor + size <= far {
        cursor
    } else {
        cursor - size
    };
    // Si no cabe con márgenes, manda el borde lejano (la barra de tareas suele estar
    // abajo/derecha) salvo que el panel se saliera por el inicio del área.
    preferred
        .max(start + PANEL_MARGIN)
        .min(far - size)
        .max(start)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[test]
    fn el_menu_solo_se_aplica_si_cambia_su_contenido() {
        let last = LastApplied::default();
        let applied = RefCell::new(Vec::new());
        let apply = |v: &String| {
            applied.borrow_mut().push(v.clone());
            true
        };
        last.apply_if_changed(today_line(1.0), apply);
        last.apply_if_changed(today_line(1.0), apply);
        last.apply_if_changed(today_line(1.001), apply);
        last.apply_if_changed(today_line(2.0), apply);
        assert_eq!(*applied.borrow(), ["Hoy: $1.00", "Hoy: $2.00"]);
    }

    #[test]
    fn si_aplicar_falla_se_reintenta_con_el_siguiente_aviso() {
        let last = LastApplied::default();
        let calls = Cell::new(0);
        last.apply_if_changed("a".to_string(), |_| {
            calls.set(calls.get() + 1);
            false
        });
        last.apply_if_changed("a".to_string(), |_| {
            calls.set(calls.get() + 1);
            true
        });
        last.apply_if_changed("a".to_string(), |_| {
            calls.set(calls.get() + 1);
            true
        });
        assert_eq!(calls.get(), 2);
    }

    /// Doble del panel: cuenta cuántas veces se enseña y se crea.
    #[derive(Default)]
    struct FakeHost {
        shown: Cell<u32>,
        created: Cell<u32>,
    }

    #[test]
    fn panel_existente_se_ensena_sin_crearlo() {
        let host = FakeHost::default();
        let creating = AtomicBool::new(false);
        request_panel(
            Some(()),
            &creating,
            |_| host.shown.set(host.shown.get() + 1),
            || host.created.set(host.created.get() + 1),
        );
        assert_eq!((host.shown.get(), host.created.get()), (1, 0));
        assert!(!creating.load(Ordering::SeqCst));
    }

    #[test]
    fn sin_panel_se_crea_una_sola_vez_aunque_lleguen_varios_clics() {
        let host = FakeHost::default();
        let creating = AtomicBool::new(false);
        for _ in 0..3 {
            request_panel(
                None::<()>,
                &creating,
                |_| host.shown.set(host.shown.get() + 1),
                || host.created.set(host.created.get() + 1),
            );
        }
        assert_eq!((host.shown.get(), host.created.get()), (0, 1));
        assert!(creating.load(Ordering::SeqCst));
    }

    #[test]
    fn al_terminar_de_crearlo_se_ensena_y_se_puede_volver_a_pedir() {
        let creating = AtomicBool::new(true);
        let shown = Cell::new(0);
        finish_panel(&creating, Ok::<_, &str>(()), |_| shown.set(shown.get() + 1));
        assert_eq!(shown.get(), 1);
        assert!(!creating.load(Ordering::SeqCst));
    }

    #[test]
    fn si_falla_la_creacion_se_puede_volver_a_intentar() {
        let creating = AtomicBool::new(true);
        let shown = Cell::new(0);
        finish_panel(&creating, Err::<(), _>("sin webview"), |_| {
            shown.set(shown.get() + 1)
        });
        assert_eq!(shown.get(), 0);
        assert!(!creating.load(Ordering::SeqCst));
        let created = Cell::new(0);
        request_panel(
            None::<()>,
            &creating,
            |_| {},
            || created.set(created.get() + 1),
        );
        assert_eq!(created.get(), 1);
    }

    #[test]
    fn el_panel_no_se_crea_al_arrancar() {
        let lib = include_str!("lib.rs");
        assert!(
            !lib.contains("WebviewWindowBuilder"),
            "el panel se crea bajo demanda en tray.rs"
        );
    }

    #[test]
    fn gasto_de_hoy_con_dos_decimales() {
        assert_eq!(today_line(12.339), "Hoy: $12.34");
        assert_eq!(today_line(0.0), "Hoy: $0.00");
    }

    const PANEL_SIZE: (i32, i32) = (360, 500);

    /// 1920x1080 con la barra de tareas abajo (40 px): área útil 1920x1040.
    fn bottom_taskbar() -> WorkArea {
        WorkArea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        }
    }

    #[test]
    fn barra_abajo_cursor_en_la_bandeja_abre_encima_sin_tapar_la_barra() {
        let (x, y) = panel_origin((1800, 1060), PANEL_SIZE, bottom_taskbar());
        assert_eq!((x, y), (1800 - 360, 1040 - 12 - 500));
        assert!(y + PANEL_SIZE.1 <= 1040 - 12);
        assert!(y + PANEL_SIZE.1 < 1060);
    }

    #[test]
    fn barra_arriba_cursor_en_la_bandeja_abre_debajo_de_la_barra() {
        let area = WorkArea {
            x: 0,
            y: 40,
            width: 1920,
            height: 1040,
        };
        assert_eq!(
            panel_origin((1800, 20), PANEL_SIZE, area),
            (1800 - 360, 40 + 12)
        );
    }

    #[test]
    fn barra_a_la_derecha_abre_a_la_izquierda_del_cursor() {
        let area = WorkArea {
            x: 0,
            y: 0,
            width: 1860,
            height: 1080,
        };
        assert_eq!(
            panel_origin((1890, 1000), PANEL_SIZE, area),
            (1860 - 12 - 360, 1000 - 500)
        );
    }

    #[test]
    fn barra_a_la_izquierda_abre_a_la_derecha_de_la_barra() {
        let area = WorkArea {
            x: 60,
            y: 0,
            width: 1860,
            height: 1080,
        };
        assert_eq!(
            panel_origin((30, 1000), PANEL_SIZE, area),
            (60 + 12, 1000 - 500)
        );
    }

    #[test]
    fn cursor_en_medio_abre_en_el_cursor() {
        assert_eq!(
            panel_origin((900, 400), PANEL_SIZE, bottom_taskbar()),
            (900, 400)
        );
    }

    #[test]
    fn panel_que_cabe_justo_a_la_derecha_y_debajo_abre_en_el_cursor() {
        let cursor = (1920 - 12 - 360, 1040 - 12 - 500);
        assert_eq!(panel_origin(cursor, PANEL_SIZE, bottom_taskbar()), cursor);
    }

    #[test]
    fn un_pixel_de_mas_abre_al_otro_lado_del_cursor() {
        let cursor = (1920 - 12 - 360 + 1, 1040 - 12 - 500 + 1);
        assert_eq!(
            panel_origin(cursor, PANEL_SIZE, bottom_taskbar()),
            (cursor.0 - 360, cursor.1 - 500)
        );
    }

    #[test]
    fn panel_que_ocupa_el_area_justa_con_margenes() {
        let area = WorkArea {
            x: 0,
            y: 0,
            width: 360 + 24,
            height: 500 + 24,
        };
        assert_eq!(panel_origin((300, 300), PANEL_SIZE, area), (12, 12));
    }

    #[test]
    fn panel_un_pixel_mayor_que_el_area_con_margenes_respeta_el_borde_lejano() {
        let area = WorkArea {
            x: 0,
            y: 0,
            width: 360 + 23,
            height: 500 + 23,
        };
        assert_eq!(panel_origin((300, 300), PANEL_SIZE, area), (11, 11));
    }

    #[test]
    fn panel_mayor_que_el_area_se_queda_en_su_origen() {
        let area = WorkArea {
            x: 100,
            y: 50,
            width: 300,
            height: 400,
        };
        assert_eq!(panel_origin((350, 420), PANEL_SIZE, area), (100, 50));
    }

    #[test]
    fn monitor_secundario_a_la_izquierda_con_origen_negativo() {
        let area = WorkArea {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1040,
        };
        assert_eq!(
            panel_origin((-100, 1060), PANEL_SIZE, area),
            (-100 - 360, 1040 - 12 - 500)
        );
        assert_eq!(panel_origin((-1900, 10), PANEL_SIZE, area), (-1900, 12));
        assert_eq!(
            panel_origin((-1915, 10), PANEL_SIZE, area),
            (-1920 + 12, 12)
        );
    }

    #[test]
    fn el_icono_plantilla_mide_44_por_44_en_rgba() {
        let icon = template_icon();
        assert_eq!((icon.width(), icon.height()), (44, 44));
        assert_eq!(icon.rgba().len(), 44 * 44 * 4);
    }

    #[test]
    fn el_icono_plantilla_es_una_silueta_negra_sobre_transparente() {
        let icon = template_icon();
        let (pixels, rest) = icon.rgba().as_chunks::<4>();
        assert!(rest.is_empty());
        assert!(
            pixels.iter().any(|p| p[3] == 0),
            "sin píxeles transparentes"
        );
        assert!(pixels.iter().any(|p| p[3] == 255), "sin píxeles opacos");
        assert!(
            pixels
                .iter()
                .filter(|p| p[3] > 0)
                .all(|p| p[..3] == [0, 0, 0]),
            "una plantilla solo usa el alfa: todo píxel visible debe ser negro"
        );
    }

    #[test]
    fn el_icono_plantilla_son_los_bytes_de_icons_tray_template_rgba() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/icons/tray-template.rgba");
        let expected = std::fs::read(path).expect("falta icons/tray-template.rgba");
        assert_eq!(template_icon().rgba(), expected.as_slice());
    }
}
