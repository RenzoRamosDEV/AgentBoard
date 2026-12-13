//! Comandos Tauri: envoltorios finos sobre `queries` y `settings`.

use crate::db::ReadPool;
use crate::ingest::now_ms;
use crate::ingest_thread::{DataGeneration, IngestHandle};
use crate::insights::{self, ActivityDay, ActivityReport};
use crate::queries::{
    self, AgentRow, BreakdownRow, DataInfo, Filter, Point, ProjectRow, SeriesPoint, Summary,
};
use crate::result_cache::{self, ResultCache};
use crate::sessions::{self, Page, PageRequest, SessionOverview, SessionRow, TurnPage, TurnRow};
use crate::settings::{self, Settings};
use rusqlite::Connection;
use std::sync::Arc;

/// Lectores que usa la interfaz; una reconstrucción de la caché sustituye el conjunto y las
/// consultas en curso terminan con el anterior.
pub type Readers = crate::db::SharedReaders;

/// Estado de la app: lectores de la base, el hilo de ingesta (único escritor), la caché de
/// resultados con la generación de datos que la invalida, y los avisos.
pub struct AppState {
    pub readers: Readers,
    pub ingest: IngestHandle,
    pub generation: Arc<DataGeneration>,
    pub results: Arc<ResultCache>,
    pub alerts: std::sync::Arc<crate::alerts::Alerts>,
}

/// El conjunto de lectores vigente.
pub fn current(readers: &Readers) -> anyhow::Result<Arc<ReadPool>> {
    Ok(readers
        .read()
        .map_err(|e| anyhow::anyhow!("lectores envenenados: {e}"))?
        .clone())
}

type CmdResult<T> = Result<T, String>;

/// Ejecuta `f` en el pool de hilos bloqueantes: ni el hilo principal ni el ejecutor async
/// esperan a la base ni al disco.
async fn run_blocking<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

/// Como `with_reader`, pero a través de la caché de resultados con la clave `key`.
async fn cached<T: Clone + Send + Sync + 'static>(
    state: &AppState,
    key: String,
    f: impl FnOnce(&Connection) -> anyhow::Result<T> + Send + 'static,
) -> CmdResult<T> {
    let (readers, results, generation) = (
        state.readers.clone(),
        state.results.clone(),
        state.generation.clone(),
    );
    let ingest = state.ingest.clone();
    run_blocking(move || {
        let value = results
            .get_or_compute(&generation, key, || current(&readers)?.with(f))
            .inspect_err(|e| ingest.report(e))?;
        Ok(T::clone(&value))
    })
    .await
}

/// Ejecuta `f` con un lector, fuera del hilo llamador. Un error de base dañada pide reconstruir
/// la caché.
async fn with_reader<T: Send + 'static>(
    state: &AppState,
    f: impl FnOnce(&Connection) -> anyhow::Result<T> + Send + 'static,
) -> CmdResult<T> {
    let (readers, ingest) = (state.readers.clone(), state.ingest.clone());
    run_blocking(move || current(&readers)?.with(f).inspect_err(|e| ingest.report(e))).await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_summary", level = "info", skip_all)]
pub async fn get_summary(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
) -> CmdResult<Summary> {
    let (filter, now) = (filter.unwrap_or_default(), now_ms());
    let key = result_cache::key_at_minute("summary", &filter, now);
    cached(&state, key, move |c| queries::summary(c, &filter, now)).await
}

/// Todo el Resumen en una petición, sobre un mismo estado de los datos.
#[tauri::command]
#[tracing::instrument(name = "cmd.get_dashboard_snapshot", level = "info", skip_all)]
pub async fn get_dashboard_snapshot(
    state: tauri::State<'_, AppState>,
    request: crate::snapshot::DashboardRequest,
) -> CmdResult<crate::snapshot::DashboardSnapshot> {
    let now = now_ms();
    let (readers, results, generation) = (
        state.readers.clone(),
        state.results.clone(),
        state.generation.clone(),
    );
    let ingest = state.ingest.clone();
    run_blocking(move || {
        let value = crate::snapshot::cached(&results, &generation, &request, now, || {
            current(&readers)?.with(|c| crate::snapshot::dashboard(c, &request, now))
        })
        .inspect_err(|e| ingest.report(e))?;
        Ok(crate::snapshot::DashboardSnapshot::clone(&value))
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_timeseries", level = "info", skip_all)]
pub async fn get_timeseries(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
    bucket: String,
    tz: String,
) -> CmdResult<Vec<Point>> {
    let filter = filter.unwrap_or_default();
    let key = result_cache::key("timeseries", &(&filter, &bucket, &tz));
    cached(&state, key, move |c| {
        queries::timeseries(c, &filter, &bucket, &tz)
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_timeseries_by", level = "info", skip_all)]
pub async fn get_timeseries_by(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
    by: String,
    tz: String,
) -> CmdResult<Vec<SeriesPoint>> {
    let filter = filter.unwrap_or_default();
    let key = result_cache::key("timeseries_by", &(&filter, &by, &tz));
    cached(&state, key, move |c| {
        queries::timeseries_by(c, &filter, &by, &tz)
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_breakdown", level = "info", skip_all)]
pub async fn get_breakdown(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
    by: String,
) -> CmdResult<Vec<BreakdownRow>> {
    let filter = filter.unwrap_or_default();
    let key = result_cache::key("breakdown", &(&filter, &by));
    cached(&state, key, move |c| queries::breakdown(c, &filter, &by)).await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_activity", level = "info", skip_all)]
pub async fn get_activity(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
) -> CmdResult<ActivityReport> {
    let filter = filter.unwrap_or_default();
    let key = result_cache::key("activity", &filter);
    cached(&state, key, move |c| insights::activity(c, &filter)).await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_activity_daily", level = "info", skip_all)]
pub async fn get_activity_daily(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
    tz: String,
) -> CmdResult<Vec<ActivityDay>> {
    let filter = filter.unwrap_or_default();
    let key = result_cache::key("activity_daily", &(&filter, &tz));
    cached(&state, key, move |c| {
        insights::activity_daily(c, &filter, &tz)
    })
    .await
}

/// Avisos y recomendaciones del filtro, del más grave al menos.
#[tauri::command]
#[tracing::instrument(name = "cmd.get_insights", level = "info", skip_all)]
pub async fn get_insights(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
    tz: String,
) -> CmdResult<Vec<crate::findings::Finding>> {
    let (filter, now) = (filter.unwrap_or_default(), now_ms());
    let key = result_cache::key_at_minute("insights", &(&filter, &tz), now);
    cached(&state, key, move |c| insights_at(c, &filter, &tz, || now)).await
}

fn insights_at(
    conn: &Connection,
    filter: &Filter,
    tz: &str,
    clock: impl Fn() -> i64,
) -> anyhow::Result<Vec<crate::findings::Finding>> {
    crate::findings::compute(conn, filter, clock(), tz)
}

/// Coste en IA por rama y por commit de los repos locales del filtro.
#[tauri::command]
#[tracing::instrument(name = "cmd.get_git_overview", level = "info", skip_all)]
pub async fn get_git_overview(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
    tz: String,
) -> CmdResult<crate::git::GitOverview> {
    let filter = filter.unwrap_or_default();
    // Sin la caché de resultados: se invalida con los datos de la base y el estado de los
    // repos cambia sin que la base cambie.
    with_reader(&state, move |c| {
        git_overview_at(c, &crate::git::ProcessGit::default(), &filter, &tz, now_ms)
    })
    .await
}

fn git_overview_at(
    conn: &Connection,
    git: &dyn crate::git::GitCli,
    filter: &Filter,
    tz: &str,
    clock: impl Fn() -> i64,
) -> anyhow::Result<crate::git::GitOverview> {
    crate::git::overview(conn, git, filter, tz, clock())
}

/// Perfil de GitHub de la cuenta conectada; `None` = sin cuenta.
#[tauri::command]
#[tracing::instrument(name = "cmd.get_github_profile", level = "info", skip_all)]
pub async fn get_github_profile(force: bool) -> CmdResult<Option<crate::github::GithubProfile>> {
    use crate::pricing::source::Clock;
    run_blocking(move || {
        github_profile_for(
            &settings::load(),
            &crate::github::secrets::KeyringStore::default(),
            &crate::github::http::ReqwestGithubHttp::new(),
            crate::db::data_dir().as_deref(),
            force,
            crate::pricing::http::SystemClock.now_ms(),
        )
        .map_err(anyhow::Error::msg)
    })
    .await
}

/// El perfil con la caché que piden los ajustes: en memoria con «Solo memoria» o sin carpeta
/// de datos; si no, `github-cache.json` en `data_dir`.
fn github_profile_for(
    settings: &Settings,
    store: &dyn crate::github::secrets::SecretStore,
    http: &dyn crate::github::http::GithubHttp,
    data_dir: Option<&std::path::Path>,
    force: bool,
    now: i64,
) -> CmdResult<Option<crate::github::GithubProfile>> {
    use crate::github::cache::{DiskCache, MemoryCache, ProfileCache};
    let settings = settings.clone().normalized();
    let disk;
    let cache: &dyn ProfileCache = match data_dir {
        Some(dir) if !settings.memory_only => {
            disk = DiskCache::new(dir);
            &disk
        }
        _ => MemoryCache::global(),
    };
    let account = match (settings.github_user, store.get()) {
        (Some(login), Ok(Some(token))) => Some(crate::github::Account { login, token }),
        _ => None,
    };
    crate::github::profile(http, cache, account.as_ref(), force, now).map_err(|e| e.to_string())
}

/// Con «Solo memoria» no debe quedar en disco el perfil de GitHub cacheado.
fn forget_github_disk_cache(mode: &crate::db::CacheMode, data_dir: Option<&std::path::Path>) {
    if let (crate::db::CacheMode::Memoria, Some(dir)) = (mode, data_dir) {
        if crate::github::cache::remove_disk_cache(dir).is_err() {
            tracing::warn!("no se pudo borrar la caché del perfil de GitHub");
        }
    }
}

#[tauri::command]
#[tracing::instrument(name = "cmd.list_agents", level = "info", skip_all)]
pub async fn list_agents(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
) -> CmdResult<Vec<AgentRow>> {
    let filter = filter.unwrap_or_default();
    let key = result_cache::key("list_agents", &filter);
    cached(&state, key, move |c| queries::list_agents(c, &filter)).await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.list_projects", level = "info", skip_all)]
pub async fn list_projects(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
) -> CmdResult<Vec<ProjectRow>> {
    let filter = filter.unwrap_or_default();
    let key = result_cache::key("list_projects", &filter);
    cached(&state, key, move |c| queries::list_projects(c, &filter)).await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_data_info", level = "info", skip_all)]
pub async fn get_data_info(state: tauri::State<'_, AppState>) -> CmdResult<DataInfo> {
    with_reader(&state, queries::data_info).await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.export_data", level = "info", skip_all)]
pub async fn export_data(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
    format: String,
) -> CmdResult<String> {
    with_reader(&state, move |c| {
        queries::export(c, &filter.unwrap_or_default(), &format)
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.list_sessions", level = "info", skip_all)]
pub async fn list_sessions(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
    page: Option<PageRequest>,
    project_key: Option<String>,
) -> CmdResult<Page<SessionRow>> {
    with_reader(&state, move |c| {
        sessions::session_page(
            c,
            &filter.unwrap_or_default(),
            project_key.as_deref(),
            &page.unwrap_or_default(),
        )
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.list_project_summaries", level = "info", skip_all)]
pub async fn list_project_summaries(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
) -> CmdResult<Vec<sessions::ProjectSummary>> {
    with_reader(&state, move |c| {
        sessions::list_projects(c, &filter.unwrap_or_default())
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_project_detail", level = "info", skip_all)]
pub async fn get_project_detail(
    state: tauri::State<'_, AppState>,
    key: String,
    filter: Option<Filter>,
    tz: String,
) -> CmdResult<sessions::ProjectOverview> {
    with_reader(&state, move |c| {
        sessions::project_overview(c, &key, &filter.unwrap_or_default(), &tz)
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_session_detail", level = "info", skip_all)]
pub async fn get_session_detail(
    state: tauri::State<'_, AppState>,
    id: String,
) -> CmdResult<SessionOverview> {
    with_reader(&state, move |c| sessions::session_overview(c, &id)).await
}

/// Una página de los turnos de una sesión, en orden.
#[tauri::command]
#[tracing::instrument(name = "cmd.list_session_turns", level = "info", skip_all)]
pub async fn list_session_turns(
    state: tauri::State<'_, AppState>,
    id: String,
    page: Option<TurnPage>,
) -> CmdResult<Page<TurnRow>> {
    with_reader(&state, move |c| {
        sessions::session_turns(c, &id, &page.unwrap_or_default())
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.list_prices", level = "info", skip_all)]
pub async fn list_prices(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
) -> CmdResult<Vec<crate::pricing::PriceRow>> {
    with_reader(&state, move |c| {
        let catalog = crate::pricing::source::current();
        crate::pricing::list_prices(c, &filter.unwrap_or_default(), &catalog.catalog)
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.pricing_status", level = "info", skip_all)]
pub fn pricing_status() -> crate::pricing::source::PricingStatus {
    crate::pricing::source::current().status()
}

/// Descarga el catálogo de precios ignorando el TTL, lo instala y sincroniza los precios.
#[tauri::command]
#[tracing::instrument(name = "cmd.refresh_prices", level = "info", skip_all)]
pub async fn refresh_prices(
    state: tauri::State<'_, AppState>,
) -> CmdResult<crate::pricing::source::PricingStatus> {
    use crate::pricing::{http, source};
    let ingest = state.ingest.clone();
    run_blocking(move || {
        let dir = crate::db::data_dir()
            .ok_or_else(|| anyhow::anyhow!("no hay carpeta de datos para la caché de precios"))?;
        source::apply_forced_refresh(
            &http::HttpFetcher::litellm(),
            &http::SystemClock,
            &dir,
            source::set_current,
            || ingest.sync_prices(),
        )
        .map_err(anyhow::Error::msg)
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_settings", level = "info", skip_all)]
pub async fn get_settings() -> CmdResult<Settings> {
    run_blocking(|| Ok(settings::load())).await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.set_settings", level = "info", skip_all)]
pub async fn set_settings(
    state: tauri::State<'_, AppState>,
    settings: Settings,
) -> CmdResult<Settings> {
    let (previous, saved) = run_blocking(move || {
        let path = settings::default_path()
            .ok_or_else(|| anyhow::anyhow!("no se encontró la carpeta de configuración"))?;
        let previous = settings::load_from(&path);
        Ok((previous, save_from_interface(&path, settings)?))
    })
    .await?;
    // Al cambiar el presupuesto se vuelven a permitir los avisos.
    state.alerts.reset();
    if let Some(mode) = cache_mode_change(
        previous.memory_only,
        saved.memory_only,
        crate::db::default_cache_path(),
    ) {
        forget_github_disk_cache(&mode, crate::db::data_dir().as_deref());
        let ingest = state.ingest.clone();
        run_blocking(move || ingest.rebuild(Some(mode)).map_err(anyhow::Error::msg)).await?;
    }
    Ok(saved)
}

/// La interfaz no decide la cuenta de GitHub: `githubUser` y `githubEmails` se conservan del
/// archivo y solo los cambian los comandos de la cuenta.
fn save_from_interface(path: &std::path::Path, received: Settings) -> anyhow::Result<Settings> {
    let current = settings::load_from(path);
    let merged = Settings {
        github_user: current.github_user,
        github_emails: current.github_emails,
        ..received
    };
    settings::save_to(path, &merged)?;
    Ok(settings::load_from(path))
}

/// Modo al que pasa la caché si «Solo memoria» cambió: a memoria (la reconstrucción borra la del
/// disco) o de vuelta al disco. `None` si no cambió.
fn cache_mode_change(
    before: bool,
    now: bool,
    path: Option<std::path::PathBuf>,
) -> Option<crate::db::CacheMode> {
    use crate::db::CacheMode;
    if before == now {
        return None;
    }
    Some(match (now, path) {
        (false, Some(path)) => CacheMode::Disco(path),
        _ => CacheMode::Memoria,
    })
}

/// Vacía la caché (en disco o en memoria) y vuelve a leer todos los logs; al terminar llega
/// `ingest://done`.
#[tauri::command]
#[tracing::instrument(name = "cmd.rebuild_cache", level = "info", skip_all)]
pub async fn rebuild_cache(state: tauri::State<'_, AppState>) -> CmdResult<()> {
    let ingest = state.ingest.clone();
    run_blocking(move || ingest.rebuild(None).map_err(anyhow::Error::msg)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;

    fn block<T>(f: impl std::future::Future<Output = T>) -> T {
        tauri::async_runtime::block_on(f)
    }

    mod github_profile {
        use super::*;
        use crate::github::http::FakeGithubHttp;
        use crate::github::secrets::MemorySecretStore;

        const USER_URL: &str = "https://api.github.com/user";
        const GRAPHQL_URL: &str = "https://api.github.com/graphql";

        fn settings(user: Option<&str>, memory_only: bool) -> Settings {
            Settings {
                github_user: user.map(str::to_string),
                memory_only,
                ..Settings::default()
            }
        }

        fn working_http() -> FakeGithubHttp {
            FakeGithubHttp::default()
                .on_get(USER_URL, 200, include_str!("github/fixtures/user.json"))
                .on_post(
                    GRAPHQL_URL,
                    200,
                    include_str!("github/fixtures/graphql-calendar.json"),
                )
        }

        fn token() -> MemorySecretStore {
            MemorySecretStore::with("gho_x")
        }

        #[test]
        fn en_disco_guarda_github_cache_json_en_la_carpeta_de_datos() {
            let dir = tempfile::tempdir().unwrap();
            let http = working_http();
            let profile = github_profile_for(
                &settings(Some("octocat"), false),
                &token(),
                &http,
                Some(dir.path()),
                false,
                7,
            )
            .unwrap()
            .unwrap();
            assert_eq!((profile.login.as_str(), profile.fetched_at), ("octocat", 7));
            assert!(dir.path().join("github-cache.json").is_file());
            assert!(http.requests()[0]
                .headers
                .contains(&("Authorization", "Bearer gho_x".to_string())));
        }

        #[test]
        fn solo_memoria_no_escribe_en_disco() {
            let dir = tempfile::tempdir().unwrap();
            let profile = github_profile_for(
                &settings(Some("octocat"), true),
                &token(),
                &working_http(),
                Some(dir.path()),
                true,
                7,
            )
            .unwrap();
            assert!(profile.is_some());
            assert!(!dir.path().join("github-cache.json").exists());
        }

        #[test]
        fn sin_cuenta_conectada_no_hay_perfil_ni_peticiones() {
            let dir = tempfile::tempdir().unwrap();
            let cases: [(Option<&str>, MemorySecretStore); 4] = [
                (None, token()),
                (Some("  "), token()),
                (Some("octocat"), MemorySecretStore::default()),
                (Some("octocat"), MemorySecretStore::failing()),
            ];
            for (user, store) in cases {
                let http = working_http();
                let result = github_profile_for(
                    &settings(user, false),
                    &store,
                    &http,
                    Some(dir.path()),
                    false,
                    7,
                );
                assert_eq!(result, Ok(None), "{user:?}");
                assert!(http.requests().is_empty(), "{user:?}");
            }
        }

        #[test]
        fn los_errores_llegan_como_su_codigo() {
            let dir = tempfile::tempdir().unwrap();
            let result = github_profile_for(
                &settings(Some("octocat"), false),
                &token(),
                &FakeGithubHttp::default(),
                Some(dir.path()),
                false,
                7,
            );
            assert_eq!(result, Err("offline".to_string()));
        }

        #[test]
        fn al_pasar_a_solo_memoria_se_borra_la_cache_de_github() {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("github-cache.json");
            std::fs::write(&file, "{}").unwrap();
            forget_github_disk_cache(
                &crate::db::CacheMode::Disco(dir.path().join("c")),
                Some(dir.path()),
            );
            assert!(file.exists());
            forget_github_disk_cache(&crate::db::CacheMode::Memoria, Some(dir.path()));
            assert!(!file.exists());
            forget_github_disk_cache(&crate::db::CacheMode::Memoria, None);
        }
    }

    #[test]
    fn guardar_desde_la_interfaz_conserva_la_cuenta_de_github() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let account = Settings {
            github_user: Some("octocat".into()),
            github_emails: vec!["yo@x.com".into()],
            ..Settings::default()
        };
        settings::save_to(&path, &account).unwrap();
        let received = Settings {
            accent: "#3cc7c0".into(),
            github_user: None,
            github_emails: vec![],
            ..Settings::default()
        };
        let saved = save_from_interface(&path, received).unwrap();
        assert_eq!(
            (
                saved.accent.as_str(),
                saved.github_user.as_deref(),
                saved.github_emails.clone()
            ),
            ("#3cc7c0", Some("octocat"), vec!["yo@x.com".to_string()])
        );
        assert_eq!(settings::load_from(&path), saved);
        let intruder = Settings {
            github_user: Some("hubot".into()),
            github_emails: vec!["hubot@x.com".into()],
            ..Settings::default()
        };
        let saved = save_from_interface(&path, intruder).unwrap();
        assert_eq!(saved.github_user.as_deref(), Some("octocat"));
        assert_eq!(saved.github_emails, vec!["yo@x.com".to_string()]);
    }

    #[test]
    fn run_blocking_ejecuta_fuera_del_hilo_llamador_y_devuelve_el_resultado() {
        let caller = std::thread::current().id();
        let (worker, n) = block(run_blocking(|| Ok((std::thread::current().id(), 42)))).unwrap();
        assert_ne!(worker, caller);
        assert_eq!(n, 42);
    }

    #[test]
    fn run_blocking_formatea_los_errores_con_su_contexto() {
        let err = block(run_blocking(|| -> anyhow::Result<()> {
            Err(anyhow::anyhow!("sin columna")).context("falló la consulta")
        }))
        .unwrap_err();
        assert_eq!(err, "falló la consulta: sin columna");
    }

    #[test]
    fn cambiar_solo_memoria_cambia_el_modo_de_la_cache() {
        use crate::db::CacheMode;
        let path = std::path::PathBuf::from("/tmp/x/agentboard/cache.sqlite");
        assert_eq!(cache_mode_change(false, false, Some(path.clone())), None);
        assert_eq!(cache_mode_change(true, true, Some(path.clone())), None);
        assert_eq!(
            cache_mode_change(false, true, Some(path.clone())),
            Some(CacheMode::Memoria)
        );
        assert_eq!(
            cache_mode_change(true, false, Some(path.clone())),
            Some(CacheMode::Disco(path))
        );
        assert_eq!(
            cache_mode_change(true, false, None),
            Some(CacheMode::Memoria)
        );
    }

    #[test]
    fn el_lector_vigente_es_el_del_ultimo_conjunto_publicado() {
        use std::sync::RwLock;
        let target = crate::db::Target::shared_memory();
        let writer = crate::db::open_writer(&target).unwrap();
        let readers: Readers = Arc::new(RwLock::new(Arc::new(ReadPool::open(&target, 2).unwrap())));
        let count = |readers: &Readers| {
            current(readers)
                .unwrap()
                .with(|c| {
                    Ok(c.query_row("SELECT COUNT(*) FROM agents", [], |r| r.get::<_, i64>(0))?)
                })
                .unwrap()
        };
        assert_eq!(count(&readers), 0);
        // Otro conjunto (como tras reconstruir): las consultas siguientes lo usan.
        let other = crate::db::Target::shared_memory();
        let other_writer = crate::db::open_writer(&other).unwrap();
        other_writer
            .execute("INSERT INTO agents VALUES ('a','A','/',0)", [])
            .unwrap();
        *readers.write().unwrap() = Arc::new(ReadPool::open(&other, 1).unwrap());
        assert_eq!(count(&readers), 1);
        drop(writer);
    }
    #[test]
    fn los_insights_son_los_de_findings_con_el_reloj_dado() {
        let conn = crate::db::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO agents VALUES ('a','A','/',0);
             INSERT INTO sessions (id,agent_id,started_at,ended_at) VALUES ('s','a',0,0);
             INSERT INTO tool_calls (call_id,session_id,ts,tool,target,is_error) VALUES
               ('u1','s',1000,'Bash','npm test',1),('u2','s',1001,'Bash','npm test',1),
               ('u3','s',1002,'Bash','npm test',1),('u4','s',1003,'Bash','npm test',0);",
        )
        .unwrap();
        let f = Filter::default();
        let now = 5_000_000;
        let got = insights_at(&conn, &f, "UTC", || now).unwrap();
        let expected = crate::findings::compute(&conn, &f, now, "UTC").unwrap();
        assert_eq!(got, expected);
    }

    #[test]
    fn el_resumen_de_git_es_el_de_overview_con_el_reloj_dado() {
        let conn = crate::db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().into_owned();
        conn.execute_batch("INSERT INTO agents VALUES ('a','A','/',0);")
            .unwrap();
        conn.execute(
            "INSERT INTO projects (id,name,cwd,repo_root) VALUES (1,'p',?1,?1)",
            [&root],
        )
        .unwrap();
        conn.execute_batch(
            "INSERT INTO sessions (id,agent_id,project_id,started_at,ended_at) VALUES ('s','a',1,0,0);
             INSERT INTO calls (message_id,session_id,ts,model,cost_usd) VALUES ('m','s',1000,'x',1);",
        )
        .unwrap();
        let git = crate::git::readable_fake(&root);
        let (f, now) = (Filter::default(), 3 * 86_400_000);
        let got = git_overview_at(&conn, &git, &f, "UTC", || now).unwrap();
        let expected = crate::git::overview(&conn, &git, &f, "UTC", now).unwrap();
        assert_eq!(got, expected);
        assert_eq!((got.repos, got.daily.len()), (1, 4));
    }
}
