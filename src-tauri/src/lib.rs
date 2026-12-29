//! Núcleo de AgentBoard: lee logs de agentes, los guarda en SQLite y los sirve a la UI.

pub mod alerts;
pub mod commands;
pub mod db;
pub mod derived;
pub mod git;
pub mod github;
pub mod ingest;
pub mod ingest_thread;
pub mod insights;
pub mod main_window;
pub mod notifier;
pub mod pricing;
pub mod project_merge;
pub mod project_path;
pub mod providers;
pub mod queries;
pub mod result_cache;
pub mod sessions;
pub mod settings;
pub mod snapshot;
pub mod sources;
pub mod startup;
pub mod telemetry;
pub mod tray;
pub mod tz;
pub mod visibility;
pub mod watcher;

use alerts::Alerts;
use commands::AppState;
use ingest_thread::{DataGeneration, IngestThread, Origen};
use std::sync::{Arc, RwLock};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use visibility::{webview_visibility, WindowChange};

/// Evento con el estado nuevo de las fuentes (tras cada escaneo o cambio del vigilante).
const SOURCES_STATUS: &str = "sources://status";

pub fn run() {
    telemetry::init();
    // Orden del arranque y qué va en segundo plano: ver `startup`.
    startup::install_fatal_hook();
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let settings_path = settings::default_path();
            // Antes de nada que escriba o borre en la carpeta de datos: lo que haya en ella distingue
            // una instalación nueva. También antes de que la migración del token reescriba el archivo.
            let loaded = settings_path
                .as_deref()
                .map(|path| settings::load_at_startup(path, db::data_dir().as_deref()))
                .unwrap_or_default();
            db::remove_legacy_db();
            startup::cleanup_atomic_temps(settings_path.as_deref(), db::data_dir().as_deref());
            let memory_only = loaded.memory_only;
            if let Some(path) = settings_path {
                startup::migrate_token_in_background(
                    Arc::new(github::secrets::KeyringStore::default()),
                    path,
                );
            }
            // Caché reconstruible en la carpeta de datos (en memoria si no se puede crear).
            let mode = db::startup_mode(memory_only, db::default_cache_path());
            let storage = db::Storage::open(mode)?;
            if let Some((title, body)) = startup::memory_fallback_notice(memory_only, &storage.mode)
            {
                tracing::warn!("agentboard: {body}");
                let _ = app.notification().builder().title(title).body(body).show();
            }
            let readers: commands::Readers =
                Arc::new(RwLock::new(Arc::new(storage.readers(db::ReadPool::SIZE)?)));
            let generation = Arc::new(DataGeneration::default());
            // Avisos y bandeja con los ajustes en memoria: no se relee el archivo con cada aviso.
            let alerts = Alerts::with_settings(loaded.clone());

            // Bandeja del sistema: tooltip con el gasto del mes y menú con el de hoy.
            let tray = build_tray(app.handle())?;

            // El panel emergente de la bandeja se crea la primera vez que se pide (`tray::show_panel`).

            // Refresca la bandeja (tooltip y menú) y los avisos de presupuesto: al terminar el
            // escaneo inicial y con cada `data:changed` (como mucho uno por segundo).
            let refresh_alerts = {
                let app = app.handle().clone();
                let readers = readers.clone();
                let alerts = alerts.clone();
                let tray = tray.clone();
                let menu = tray::LastApplied::default();
                Arc::new(move || {
                    if let Ok(pool) = commands::current(&readers) {
                        // Un solo cálculo del gasto para el tooltip, los avisos y el menú.
                        if let Some(spent) = alerts.refresh(&app, &pool, &tray) {
                            tray::refresh(&app, spent.today, &tray, &menu);
                        }
                    }
                })
            };

            // Precalentado de la caché de git en su propio hilo, con dos hilos de lectura: tras
            // el escaneo inicial (no compite con él) y, con proyectos nuevos, como mucho una vez
            // por minuto. Así la pantalla Git encuentra los repos ya leídos.
            let git_prewarm = {
                let (roots, warm) = (readers.clone(), readers.clone());
                git::prewarm::spawn(
                    git::prewarm::GAP,
                    move || {
                        commands::current(&roots)
                            .and_then(|pool| pool.with(git::project_roots))
                            .unwrap_or_default()
                    },
                    move || commands::prewarm_git(&warm),
                )
            };

            // Aviso de datos cambiados a la interfaz, con throttle de 1 por segundo.
            let changes = {
                let handle = app.handle().clone();
                let refresh_alerts = refresh_alerts.clone();
                let git_prewarm = git_prewarm.clone();
                notifier::spawn(move |payload| {
                    tracing::debug_span!("emit.data_changed", generation = payload.generation)
                        .in_scope(|| handle.emit("data:changed", &payload))
                        .ok();
                    refresh_alerts();
                    git_prewarm.send(git::prewarm::Event::Changed).ok();
                })
            };

            // Hilo de ingesta: escaneo inicial y relecturas del vigilante, fuera de la interfaz.
            // `ingest://done` solo marca el fin del escaneo inicial (o del de una reconstrucción).
            let handle = app.handle().clone();
            let sources = Arc::new(sources::SourcesMonitor::new(&providers::all()));
            let on_sources = sources.clone();
            let ingest = IngestThread::spawn_with_changes(
                storage,
                readers.clone(),
                providers::all(),
                generation.clone(),
                move |origen, stats| {
                    if let Some(status) = on_sources.record(stats, ingest::now_ms()) {
                        handle.emit(SOURCES_STATUS, status).ok();
                    }
                    if origen == Origen::EscaneoInicial {
                        tracing::debug_span!("emit.ingest_done", origen = "escaneo_inicial")
                            .in_scope(|| handle.emit("ingest://done", stats))
                            .ok();
                        refresh_alerts();
                        git_prewarm.send(git::prewarm::Event::InitialScan).ok();
                    }
                },
                move |generation, touched| changes.send(generation, touched.clone()),
            );
            let handle = app.handle().clone();
            ingest.on_rebuild_status(move |status| {
                handle.emit("rebuild://status", status).ok();
            });
            // Antes del escaneo inicial (lo pide el hilo de precios): ya escanea con la retención.
            ingest.set_retention(loaded.retention());
            ingest.set_merges(loaded.project_merges.clone());
            // Liberación de la ventana principal tras un rato en la bandeja (y su recreación).
            app.manage(main_window::MainWindow::new(app.handle()));
            app.manage(AppState {
                readers,
                ingest: ingest.clone(),
                generation,
                results: Arc::new(result_cache::ResultCache::default()),
                alerts,
                login: Arc::default(),
                sources: sources.clone(),
                tray: tray.clone(),
            });

            // Precios y escaneo inicial, fuera del camino de la ventana. El catálogo es la caché
            // sea cual sea su edad o el embebido; el escaneo inicial se pide cuando la ingesta
            // ya ha aplicado los precios.
            let handle = app.handle().clone();
            startup::in_background("startup-prices", move || {
                startup::prices_then_scan(
                    || pricing::source::startup_catalog(db::data_dir().as_deref()),
                    &ingest,
                );
                // Catálogo de precios: caché o descarga en segundo plano y comprobación cada 24 h.
                pricing::source::spawn_refresh_loop(ingest.clone());
                // Vigilante en vivo: pide relecturas cuando los agentes escriben en sus logs.
                watcher::spawn(Arc::new(providers::all), ingest, move |w| {
                    handle.emit(SOURCES_STATUS, sources.set_watcher(w)).ok();
                });
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            let change = match event {
                // Al cerrar la ventana, seguir en segundo plano (queda en la bandeja).
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    let _ = window.hide();
                    api.prevent_close();
                    // Si sigue oculta un rato, se libera su WebView2 (ver `main_window`).
                    if window.label() == main_window::MAIN {
                        if let Some(state) = window.try_state::<main_window::MainWindow>() {
                            state.hidden();
                        }
                    }
                    WindowChange::CloseToTray
                }
                // El panel se esconde solo al perder el foco, como los applets.
                tauri::WindowEvent::Focused(false) if window.label() == tray::PANEL => {
                    let _ = window.hide();
                    WindowChange::PanelLostFocus
                }
                tauri::WindowEvent::Resized(_) => WindowChange::Resized {
                    minimized: window.is_minimized().unwrap_or(false),
                    visible: window.is_visible().unwrap_or(true),
                },
                _ => WindowChange::Other,
            };
            if let (Some(visible), Some(w)) = (
                webview_visibility(change),
                window.get_webview_window(window.label()),
            ) {
                visibility::set_webview_visible(&w, visible);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_summary,
            commands::get_dashboard_snapshot,
            commands::get_agent_groups,
            commands::get_today_live,
            commands::get_timeseries,
            commands::get_breakdown,
            commands::get_git_overview,
            commands::get_github_profile,
            commands::github_login_start,
            commands::github_login_wait,
            commands::github_login_cancel,
            commands::github_account,
            commands::github_logout,
            commands::github_open,
            commands::get_pull_requests,
            commands::get_pull_request_detail,
            commands::list_agents,
            commands::list_projects,
            commands::get_data_info,
            commands::list_sessions,
            commands::get_session_detail,
            commands::list_session_turns,
            commands::list_project_summaries,
            commands::get_project_detail,
            commands::list_prices,
            commands::pricing_status,
            commands::refresh_prices,
            commands::get_settings,
            commands::set_settings,
            commands::export_settings_file,
            commands::rebuild_cache,
            commands::list_project_merges,
            commands::merge_projects,
            commands::separate_project,
            commands::rebuild_status,
            commands::sources_status,
            commands::rescan_sources,
            tray::show_main,
            main_window::main_ready,
        ])
        .build(tauri::generate_context!())
        .map(|app| {
            // Liberada la ventana principal, la app sigue en la bandeja sin ventanas: solo sale
            // con «Salir» o con el reinicio del actualizador.
            app.run(|_, event| {
                if let tauri::RunEvent::ExitRequested { code, api, .. } = event {
                    if main_window::keep_running_on_exit_request(code) {
                        api.prevent_exit();
                    }
                }
            })
        });
    if let Err(e) = built {
        startup::report_fatal(&format!("error al arrancar AgentBoard: {e}"));
        std::process::exit(1);
    }
}

fn build_tray(app: &tauri::AppHandle) -> tauri::Result<TrayIcon> {
    // Menú de arranque; tras el primer escaneo `tray::refresh` lo reconstruye con datos.
    let panel = MenuItem::with_id(app, "panel", "Panel de hoy", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "Mostrar AgentBoard", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&panel, &show, &quit])?;
    // En macOS, silueta plantilla que el sistema tiñe según el tema de la barra de menús.
    #[cfg(target_os = "macos")]
    let builder = TrayIconBuilder::with_id("main").icon_templated(tray::template_icon());
    #[cfg(not(target_os = "macos"))]
    let builder = TrayIconBuilder::with_id("main").icon(app.default_window_icon().unwrap().clone());
    builder
        .tooltip("AgentBoard")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "panel" => tray::show_panel(app),
            "show" => tray::show_main(app.clone()),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // Al pulsar el icono se abre el panel directamente, como un applet.
            // (En appindicator el clic no llega; queda «Panel de hoy» en el menú.)
            if let tauri::tray::TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event
            {
                tray::show_panel(tray.app_handle());
            }
        })
        .build(app)
}
