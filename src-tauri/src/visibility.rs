//! Visibilidad de las webviews: WebView2 solo la fija al crearlas, así que al ocultar o
//! minimizar una ventana hay que marcarla no visible para que su documento pase a oculto
//! y Chromium deje de pintarlo.

/// Lo que importa de un evento de ventana para decidir la visibilidad de su webview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowChange {
    /// Cierre de la ventana principal, que se oculta en la bandeja.
    CloseToTray,
    /// El panel de la bandeja pierde el foco y se oculta.
    PanelLostFocus,
    /// Cambio de tamaño (también al minimizar y restaurar).
    Resized {
        minimized: bool,
        visible: bool,
    },
    Other,
}

/// `Some(v)` si la webview debe marcarse visible (`v`) o no tras `change`; `None` si no cambia.
pub fn webview_visibility(change: WindowChange) -> Option<bool> {
    match change {
        WindowChange::CloseToTray | WindowChange::PanelLostFocus => Some(false),
        WindowChange::Resized { minimized, visible } => Some(visible && !minimized),
        WindowChange::Other => None,
    }
}

/// Marca la webview de `window` visible o no. Solo hace falta en Windows (WebView2).
#[cfg(windows)]
pub fn set_webview_visible(window: &tauri::WebviewWindow, visible: bool) {
    let _ = window.with_webview(move |w| {
        // SAFETY: el controlador es válido mientras vive la webview y `with_webview` corre
        // en el hilo de la interfaz, el que exige WebView2.
        unsafe {
            let _ = w.controller().SetIsVisible(visible);
        }
    });
}

#[cfg(not(windows))]
pub fn set_webview_visible(_window: &tauri::WebviewWindow, _visible: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocultar_la_ventana_marca_la_webview_no_visible() {
        assert_eq!(webview_visibility(WindowChange::CloseToTray), Some(false));
        assert_eq!(
            webview_visibility(WindowChange::PanelLostFocus),
            Some(false)
        );
    }

    #[test]
    fn minimizar_la_marca_no_visible_y_restaurar_visible() {
        let resized =
            |minimized, visible| webview_visibility(WindowChange::Resized { minimized, visible });
        assert_eq!(resized(true, true), Some(false));
        assert_eq!(resized(false, true), Some(true));
    }

    #[test]
    fn un_cambio_de_tamano_con_la_ventana_oculta_no_la_marca_visible() {
        let resized =
            |minimized, visible| webview_visibility(WindowChange::Resized { minimized, visible });
        assert_eq!(resized(false, false), Some(false));
        assert_eq!(resized(true, false), Some(false));
    }

    #[test]
    fn otros_eventos_no_cambian_nada() {
        assert_eq!(webview_visibility(WindowChange::Other), None);
    }
}
