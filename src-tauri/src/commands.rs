//! Comandos Tauri: envoltorios finos sobre `queries` y `settings`.

use crate::db::ReadPool;
use crate::ingest::now_ms;
use crate::ingest_thread::{DataGeneration, IngestHandle, Origen, RebuildStatus};
use crate::project_merge::{self, ProjectMerge};
use crate::queries::{
    self, AgentRow, BreakdownRow, DataInfo, Filter, Point, ProjectRow, SeriesPoint, Summary,
};
use crate::result_cache::{self, ResultCache};
use crate::sessions::{self, Page, PageRequest, SessionOverview, SessionRow, TurnPage, TurnRow};
use crate::settings::{self, Settings};
use rusqlite::Connection;
use serde_json::{Map, Value};
use std::sync::{Arc, OnceLock};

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
    /// Inicio de sesión con GitHub en curso; solo hay uno.
    pub login: Arc<LoginSlot>,
    /// Estado de las fuentes de datos y del vigilante.
    pub sources: Arc<crate::sources::SourcesMonitor>,
    /// Icono de la bandeja, para actualizar su tooltip al guardar ajustes.
    pub tray: tauri::tray::TrayIcon,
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
    // repos cambia sin que la base cambie; lo leído de cada repo se guarda en `GIT_CACHE`
    // mientras no cambien sus refs. El informe toma el lector solo para leer la base, no
    // mientras corre git, para no dejar sin lectores al resto de pantallas.
    let (readers, ingest) = (state.readers.clone(), state.ingest.clone());
    run_blocking(move || {
        let emails = settings::load().github_emails;
        let pool = current(&readers)?;
        git_overview_at(
            &*pool,
            &crate::git::ProcessGit::default(),
            &GIT_CACHE,
            &filter,
            &emails,
            &tz,
            now_ms,
        )
        .inspect_err(|e| ingest.report(e))
    })
    .await
}

/// Filtro con el que la pantalla Git pide el informe al abrirse por primera vez: los últimos 30
/// días locales (hoy incluido), sin filtros de agente ni de proyecto.
fn git_default_filter(now: i64, tz: &str) -> Filter {
    Filter {
        from: crate::tz::period_start(now, 29, &crate::tz::parse(tz)),
        ..Filter::default()
    }
}

/// Lee en segundo plano, con dos hilos, los repos del periodo por defecto de la pantalla Git
/// para que al abrirla ya estén en la caché.
pub fn prewarm_git(readers: &Readers) {
    let emails = settings::load().github_emails;
    let tz = crate::tz::system_name();
    let outcome = current(readers).and_then(|pool| {
        prewarm_git_at(
            &*pool,
            &crate::git::ProcessGit::default(),
            &GIT_CACHE,
            &emails,
            now_ms(),
            &tz,
        )
    });
    if let Err(e) = outcome {
        tracing::debug!("precalentado de git: {e:#}");
    }
}

fn prewarm_git_at<R: crate::git::Reader + ?Sized>(
    reader: &R,
    git: &dyn crate::git::GitCli,
    cache: &crate::git::RepoCache,
    own_emails: &[String],
    now: i64,
    tz: &str,
) -> anyhow::Result<()> {
    let budget = crate::git::Budget::starting_now(crate::git::REPORT_BUDGET);
    let options = crate::git::Options {
        budget: &budget,
        workers: 2,
        cache: Some(cache),
    };
    let filter = git_default_filter(now, tz);
    crate::git::prewarm(reader, git, &filter, own_emails, &options)
}

/// Repos leídos por el informe de Git durante la vida de la aplicación.
static GIT_CACHE: std::sync::LazyLock<crate::git::RepoCache> =
    std::sync::LazyLock::new(crate::git::RepoCache::default);

/// Hilos que leen repos a la vez: cada `git` es un proceso y en Windows arrancarlo ya cuesta
/// decenas de ms.
fn git_workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(4))
}

fn git_overview_at<R: crate::git::Reader + ?Sized>(
    reader: &R,
    git: &dyn crate::git::GitCli,
    cache: &crate::git::RepoCache,
    filter: &Filter,
    own_emails: &[String],
    tz: &str,
    clock: impl Fn() -> i64,
) -> anyhow::Result<crate::git::GitOverview> {
    let budget = crate::git::Budget::starting_now(crate::git::SCREEN_BUDGET);
    let options = crate::git::Options {
        budget: &budget,
        workers: git_workers(),
        cache: Some(cache),
    };
    crate::git::overview_with(reader, git, filter, own_emails, tz, clock(), &options)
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
            &|| settings::load().memory_only,
            force,
            crate::pricing::http::SystemClock.now_ms(),
        )
        .map_err(anyhow::Error::msg)
    })
    .await
}

/// El perfil con la caché que piden los ajustes: en memoria con «Solo memoria» o sin carpeta
/// de datos; si no, `github-cache.json` en `data_dir`. `memory_only` se consulta al leer y al
/// guardar la caché (el modo puede cambiar durante la descarga).
fn github_profile_for(
    settings: &Settings,
    store: &dyn crate::github::secrets::SecretStore,
    http: &dyn crate::github::http::GithubHttp,
    data_dir: Option<&std::path::Path>,
    memory_only: &(dyn Fn() -> bool + Sync),
    force: bool,
    now: i64,
) -> CmdResult<Option<crate::github::GithubProfile>> {
    use crate::github::cache::{MemoryCache, ModeCache};
    let cache = ModeCache::new(data_dir, memory_only, MemoryCache::global());
    let account = connected_account(settings, store);
    crate::github::profile(http, &cache, account.as_ref(), force, now).map_err(|e| e.to_string())
}

/// Código de dispositivo y su cancelación; el `device_code` no sale del backend.
pub struct LoginSession {
    code: OnceLock<crate::github::device::DeviceCode>,
    cancel: crate::github::clock::Cancel,
}

pub type LoginSlot = std::sync::Mutex<Option<Arc<LoginSession>>>;

/// Lo que la interfaz recibe al empezar a conectar la cuenta.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeView {
    user_code: String,
    verification_uri: String,
    expires_at: i64,
}

fn lock(slot: &LoginSlot) -> std::sync::MutexGuard<'_, Option<Arc<LoginSession>>> {
    slot.lock().unwrap_or_else(|e| e.into_inner())
}

/// Cancela el inicio anterior (si lo hay) y pide un código nuevo.
fn login_start_for(
    slot: &LoginSlot,
    http: &dyn crate::github::http::GithubHttp,
    now: i64,
) -> CmdResult<DeviceCodeView> {
    use crate::github::device::{request_code, LoginError};
    let session = Arc::new(LoginSession {
        code: OnceLock::new(),
        cancel: Default::default(),
    });
    {
        let mut current = lock(slot);
        cancel_session(&mut current);
        *current = Some(session.clone());
    }

    let code = request_code(http, now);
    let mut current = lock(slot);
    if !is_current_login(&current, &session) {
        return Err(LoginError::Cancelled.to_string());
    }
    let code = code.map_err(|e| {
        *current = None;
        e.to_string()
    })?;
    let view = DeviceCodeView {
        user_code: code.user_code.clone(),
        verification_uri: code.verification_uri.clone(),
        expires_at: code.expires_at,
    };
    session
        .code
        .set(code)
        .map_err(|_| LoginError::Unexpected.to_string())?;
    Ok(view)
}

fn is_current_login(current: &Option<Arc<LoginSession>>, session: &Arc<LoginSession>) -> bool {
    current.as_ref().is_some_and(|s| Arc::ptr_eq(s, session)) && !session.cancel.is_cancelled()
}

/// Sondea hasta que el usuario autoriza y conecta la cuenta; la sesión se libera al terminar.
fn login_wait_for(
    slot: &LoginSlot,
    http: &dyn crate::github::http::GithubHttp,
    clock: &dyn crate::github::clock::LoginClock,
    store: &dyn crate::github::secrets::SecretStore,
    settings_path: &std::path::Path,
) -> CmdResult<crate::github::account::GithubAccount> {
    use crate::github::{account, device, identity};
    let session = lock(slot)
        .clone()
        .ok_or(device::LoginError::Unexpected.to_string())?;
    let code = session
        .code
        .get()
        .ok_or(device::LoginError::Unexpected.to_string())?;
    let result = device::poll(http, clock, code, &session.cancel)
        .and_then(|token| identity::fetch(http, &token).map(|identity| (token, identity)));

    // Cancelar y desconectar usan el mismo bloqueo que confirma la cuenta.
    let mut current = lock(slot);
    if !is_current_login(&current, &session) {
        return Err(device::LoginError::Cancelled.to_string());
    }
    let saved = result.and_then(|(token, identity)| {
        account::complete_login(store, settings_path, &token, identity)
    });
    *current = None;
    saved.map_err(|e| e.to_string())
}

fn cancel_session(current: &mut Option<Arc<LoginSession>>) {
    if let Some(session) = current.take() {
        session.cancel.cancel();
    }
}

fn login_cancel_for(slot: &LoginSlot) {
    cancel_session(&mut lock(slot));
}

/// `owner/repo/número` validados como página de una pull request en github.com.
fn pull_page_url(path: &str) -> Option<String> {
    let mut parts = path.split('/');
    let (owner, repo, number) = (parts.next()?, parts.next()?, parts.next()?);
    let number: i64 = number.parse().ok().filter(|n| *n > 0)?;
    let repo = crate::github::remote::RepoId::new(owner, repo)?;
    parts
        .next()
        .is_none()
        .then(|| crate::github::pulls::pull_url(&repo, number))
}

/// Las únicas URLs que la app abre en el navegador del sistema: las del inicio de sesión y las
/// de las pull requests de los proyectos.
fn github_url(target: &str) -> CmdResult<String> {
    use crate::github::device;
    match target {
        "device" => Ok(device::VERIFICATION_URI.to_string()),
        "revoke" => Ok(device::revoke_url()),
        _ => target
            .strip_prefix("pull:")
            .and_then(pull_page_url)
            .ok_or_else(|| device::LoginError::Unexpected.to_string()),
    }
}

/// Cuenta conectada: login de los ajustes y token del almacén. Sin ella, las peticiones a GitHub
/// van sin autenticar y solo ven repos públicos.
fn connected_account(
    settings: &Settings,
    store: &dyn crate::github::secrets::SecretStore,
) -> Option<crate::github::Account> {
    // Primero el login: sin cuenta no se consulta el llavero (D-Bus en Linux).
    let login = settings.clone().normalized().github_user?;
    match store.get() {
        Ok(Some(token)) => Some(crate::github::Account { login, token }),
        _ => None,
    }
}

fn github_token(
    settings: &Settings,
    store: &dyn crate::github::secrets::SecretStore,
) -> Option<String> {
    connected_account(settings, store).map(|account| account.token)
}

#[allow(clippy::too_many_arguments)]
fn pull_requests_for<R: crate::git::Reader + ?Sized>(
    reader: &R,
    git: &dyn crate::git::GitCli,
    store: &dyn crate::github::secrets::SecretStore,
    settings: &Settings,
    http: &dyn crate::github::http::GithubHttp,
    cache: &crate::github::pulls::PullCache,
    filter: &Filter,
    force: bool,
    now: i64,
) -> anyhow::Result<crate::github::pulls::PullRequestList> {
    let repos = crate::git::origins::origin_repos(reader, git, filter)?;
    let token = github_token(settings, store);
    Ok(crate::github::pulls::open_pulls(
        http,
        token.as_deref(),
        cache,
        &repos,
        (filter.from, filter.to),
        force,
        now,
    ))
}

#[allow(clippy::too_many_arguments)]
fn pull_detail_for(
    store: &dyn crate::github::secrets::SecretStore,
    settings: &Settings,
    http: &dyn crate::github::http::GithubHttp,
    cache: &crate::github::pulls::PullCache,
    owner: &str,
    repo: &str,
    number: i64,
    force: bool,
    now: i64,
) -> CmdResult<crate::github::pulls::PullRequestDetail> {
    use crate::github::GithubError;
    let repo = crate::github::remote::RepoId::new(owner, repo)
        .ok_or_else(|| GithubError::NotFound.to_string())?;
    let token = github_token(settings, store);
    crate::github::pulls::pull_detail(http, token.as_deref(), cache, &repo, number, force, now)
        .map_err(|e| e.to_string())
}

/// Pull requests descargadas durante la vida de la app; nunca en disco.
static PULL_CACHE: std::sync::LazyLock<crate::github::pulls::PullCache> =
    std::sync::LazyLock::new(crate::github::pulls::PullCache::default);

/// Pull requests abiertas de los repos de GitHub de los proyectos del filtro.
#[tauri::command]
#[tracing::instrument(name = "cmd.get_pull_requests", level = "info", skip_all)]
pub async fn get_pull_requests(
    state: tauri::State<'_, AppState>,
    filter: Option<Filter>,
    force: bool,
) -> CmdResult<crate::github::pulls::PullRequestList> {
    use crate::pricing::source::Clock;
    let filter = filter.unwrap_or_default();
    let readers = state.readers.clone();
    run_blocking(move || {
        let pool = current(&readers)?;
        pull_requests_for(
            &*pool,
            &crate::git::ProcessGit::default(),
            &crate::github::secrets::KeyringStore::default(),
            &settings::load(),
            &crate::github::http::ReqwestGithubHttp::new(),
            &PULL_CACHE,
            &filter,
            force,
            crate::pricing::http::SystemClock.now_ms(),
        )
    })
    .await
}

/// Detalle de una pull request: descripción, comentarios y archivos con su diff.
#[tauri::command]
#[tracing::instrument(name = "cmd.get_pull_request_detail", level = "info", skip_all)]
pub async fn get_pull_request_detail(
    owner: String,
    repo: String,
    number: i64,
    force: bool,
) -> CmdResult<crate::github::pulls::PullRequestDetail> {
    use crate::pricing::source::Clock;
    run_blocking(move || {
        pull_detail_for(
            &crate::github::secrets::KeyringStore::default(),
            &settings::load(),
            &crate::github::http::ReqwestGithubHttp::new(),
            &PULL_CACHE,
            &owner,
            &repo,
            number,
            force,
            crate::pricing::http::SystemClock.now_ms(),
        )
        .map_err(anyhow::Error::msg)
    })
    .await
}

fn settings_path() -> anyhow::Result<std::path::PathBuf> {
    settings::default_path()
        .ok_or_else(|| anyhow::anyhow!("no se encontró la carpeta de configuración"))
}

#[tauri::command]
#[tracing::instrument(name = "cmd.github_login_start", level = "info", skip_all)]
pub async fn github_login_start(state: tauri::State<'_, AppState>) -> CmdResult<DeviceCodeView> {
    use crate::pricing::source::Clock;
    let slot = state.login.clone();
    tauri::async_runtime::spawn_blocking(move || {
        login_start_for(
            &slot,
            &crate::github::http::ReqwestGithubHttp::new(),
            crate::pricing::http::SystemClock.now_ms(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[tracing::instrument(name = "cmd.github_login_wait", level = "info", skip_all)]
pub async fn github_login_wait(
    state: tauri::State<'_, AppState>,
) -> CmdResult<crate::github::account::GithubAccount> {
    let slot = state.login.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let path = settings_path().map_err(|_| "unexpected".to_string())?;
        login_wait_for(
            &slot,
            &crate::github::http::ReqwestGithubHttp::new(),
            &crate::github::clock::SystemLoginClock,
            &crate::github::secrets::KeyringStore::default(),
            &path,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[tracing::instrument(name = "cmd.github_login_cancel", level = "info", skip_all)]
pub async fn github_login_cancel(state: tauri::State<'_, AppState>) -> CmdResult<()> {
    // El candado de la sesión lo retienen también las escrituras al llavero al confirmar o
    // desconectar la cuenta: se espera en una hebra aparte, no en la de la interfaz.
    let slot = state.login.clone();
    tauri::async_runtime::spawn_blocking(move || login_cancel_for(&slot))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[tracing::instrument(name = "cmd.github_account", level = "info", skip_all)]
pub async fn github_account() -> CmdResult<Option<crate::github::account::GithubAccount>> {
    run_blocking(|| {
        Ok(crate::github::account::account_status(
            &crate::github::http::ReqwestGithubHttp::new(),
            &crate::github::secrets::KeyringStore::default(),
            &settings_path()?,
        ))
    })
    .await
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoutView {
    revoke_url: String,
}

#[tauri::command]
#[tracing::instrument(name = "cmd.github_logout", level = "info", skip_all)]
pub async fn github_logout(state: tauri::State<'_, AppState>) -> CmdResult<LogoutView> {
    let slot = state.login.clone();
    run_blocking(move || {
        let revoke_url = login_logout_for(
            &slot,
            &crate::github::secrets::KeyringStore::default(),
            &settings_path()?,
            crate::db::data_dir().as_deref(),
            crate::github::cache::MemoryCache::global(),
        )
        .map_err(anyhow::Error::msg)?;
        Ok(LogoutView { revoke_url })
    })
    .await
}

fn login_logout_for(
    slot: &LoginSlot,
    store: &dyn crate::github::secrets::SecretStore,
    path: &std::path::Path,
    data_dir: Option<&std::path::Path>,
    memory: &crate::github::cache::MemoryCache,
) -> Result<String, crate::github::device::LoginError> {
    let mut current = lock(slot);
    cancel_session(&mut current);
    PULL_CACHE.clear();
    crate::github::account::logout(store, path, data_dir, memory)
}

#[tauri::command]
#[tracing::instrument(name = "cmd.github_open", level = "info", skip_all)]
pub fn github_open(app: tauri::AppHandle, target: String) -> CmdResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let url = github_url(&target)?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "unexpected".to_string())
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

/// Descarga el catálogo de precios ignorando el TTL y lo publica con los costes sincronizados.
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
            |candidate| ingest.apply_catalog(candidate),
        )
        .map_err(anyhow::Error::msg)
    })
    .await
}

#[derive(Clone, Copy, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentGroup {
    Hour,
    Tool,
    Model,
}

#[derive(Clone, serde::Serialize)]
#[serde(untagged)]
pub enum AgentGroups {
    Hourly(Vec<SeriesPoint>),
    Categories(std::collections::BTreeMap<String, Vec<String>>),
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_agent_groups", level = "info", skip_all)]
pub async fn get_agent_groups(
    state: tauri::State<'_, AppState>,
    filter: Filter,
    group: AgentGroup,
    tz: Option<String>,
) -> CmdResult<AgentGroups> {
    let key = result_cache::key("agent_groups", &(&filter, group, &tz));
    cached(&state, key, move |c| match group {
        AgentGroup::Hour => queries::hourly_by_agent(c, &filter, tz.as_deref().unwrap_or("UTC"))
            .map(AgentGroups::Hourly),
        AgentGroup::Tool => {
            queries::categories_by_agent(c, &filter, "tool").map(AgentGroups::Categories)
        }
        AgentGroup::Model => {
            queries::categories_by_agent(c, &filter, "model").map(AgentGroups::Categories)
        }
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_today_live", level = "info", skip_all)]
pub async fn get_today_live(
    state: tauri::State<'_, AppState>,
    filter: Filter,
    at: i64,
    tz: String,
) -> CmdResult<queries::TodayLive> {
    with_reader(&state, move |c| queries::today_live(c, &filter, at, &tz)).await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.get_settings", level = "info", skip_all)]
pub async fn get_settings() -> CmdResult<Settings> {
    run_blocking(|| Ok(settings::load())).await
}

/// Pide dónde guardar la copia de ajustes con el diálogo nativo (desde la carpeta de descargas)
/// y la escribe allí. Devuelve la ruta, o `None` si se cancela el diálogo.
#[tauri::command]
#[tracing::instrument(name = "cmd.export_settings_file", level = "info", skip_all)]
pub async fn export_settings_file(
    app: tauri::AppHandle,
    contents: String,
) -> CmdResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    run_blocking(move || {
        let mut dialog = app
            .dialog()
            .file()
            .set_file_name(settings::EXPORT_FILE_NAME)
            .add_filter("JSON", &["json"]);
        if let Some(dir) = dirs::download_dir().or_else(dirs::home_dir) {
            dialog = dialog.set_directory(dir);
        }
        let Some(choice) = dialog.blocking_save_file() else {
            return Ok(None);
        };
        let path = choice.into_path()?;
        settings::write_export(&path, &contents)?;
        Ok(Some(path.display().to_string()))
    })
    .await
}

#[tauri::command]
#[tracing::instrument(name = "cmd.set_settings", level = "info", skip_all)]
pub async fn set_settings(
    state: tauri::State<'_, AppState>,
    settings: Map<String, Value>,
) -> CmdResult<Settings> {
    let (previous, saved) =
        run_blocking(move || save_from_interface(&settings_path()?, settings)).await?;
    // Ajustes en memoria de los avisos y la bandeja; con ellos se vuelven a permitir los avisos.
    state.alerts.set_settings(saved.clone());
    state.ingest.set_retention(saved.retention());
    if previous.tray_shows_today != saved.tray_shows_today {
        // El tooltip enseña (o deja de enseñar) el gasto de hoy sin esperar al siguiente escaneo.
        // Los ajustes ya están guardados: si no se puede refrescar ahora, lo hará el siguiente
        // escaneo, y el guardado no se da por fallido.
        let (alerts, tray) = (state.alerts.clone(), state.tray.clone());
        if let Ok(readers) = current(&state.readers) {
            let refreshed = run_blocking(move || {
                alerts.refresh_tooltip(&readers, &tray);
                Ok(())
            })
            .await;
            if let Err(e) = refreshed {
                tracing::debug!("tooltip de la bandeja: {e}");
            }
        }
    }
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
fn save_from_interface(
    path: &std::path::Path,
    mut patch: Map<String, Value>,
) -> anyhow::Result<(Settings, Settings)> {
    for field in ["githubUser", "githubEmails", "githubToken", "projectMerges"] {
        patch.remove(field);
    }
    settings::update(path, |current| {
        let mut fields: Map<String, Value> =
            serde_json::to_value(&*current).and_then(serde_json::from_value)?;
        fields.extend(patch);
        *current = serde_json::from_value(Value::Object(fields))?;
        Ok(())
    })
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
/// `ingest://done`. Si ya hay una reconstrucción en curso no lanza otra.
#[tauri::command]
#[tracing::instrument(name = "cmd.rebuild_cache", level = "info", skip_all)]
pub async fn rebuild_cache(state: tauri::State<'_, AppState>) -> CmdResult<()> {
    let ingest = state.ingest.clone();
    run_blocking(move || ingest.rebuild_cache().map_err(anyhow::Error::msg)).await
}

/// Fusiones de proyectos guardadas en los ajustes.
#[tauri::command]
#[tracing::instrument(name = "cmd.list_project_merges", level = "info", skip_all)]
pub async fn list_project_merges() -> CmdResult<Vec<ProjectMerge>> {
    run_blocking(|| Ok(settings::load().project_merges)).await
}

/// Fusiona `from` (raíces de repo) en `into` y responde cuando la caché ya lo refleja.
#[tauri::command]
#[tracing::instrument(name = "cmd.merge_projects", level = "info", skip_all)]
pub async fn merge_projects(
    state: tauri::State<'_, AppState>,
    into: String,
    from: Vec<String>,
) -> CmdResult<Vec<ProjectMerge>> {
    let known = with_reader(&state, project_merge::known_projects).await?;
    let saved =
        run_blocking(move || project_merge::save_merge(&settings_path()?, &known, &into, &from))
            .await?;
    apply_merges(&state, saved).await
}

/// Deshace la fusión de `from`: sus datos vuelven a su propio proyecto.
#[tauri::command]
#[tracing::instrument(name = "cmd.separate_project", level = "info", skip_all)]
pub async fn separate_project(
    state: tauri::State<'_, AppState>,
    from: String,
) -> CmdResult<Vec<ProjectMerge>> {
    let saved =
        run_blocking(move || project_merge::save_separation(&settings_path()?, &from)).await?;
    apply_merges(&state, saved).await
}

async fn apply_merges(state: &AppState, saved: Vec<ProjectMerge>) -> CmdResult<Vec<ProjectMerge>> {
    let ingest = state.ingest.clone();
    let merges = saved.clone();
    run_blocking(move || ingest.apply_merges(merges).map_err(anyhow::Error::msg)).await?;
    Ok(saved)
}

/// Estado de la reconstrucción de la caché; cada cambio llega también con `rebuild://status`.
#[tauri::command]
pub fn rebuild_status(state: tauri::State<'_, AppState>) -> RebuildStatus {
    state.ingest.rebuild_status()
}

/// Estado de cada fuente de datos (contadores y tipos de error, sin rutas) y del vigilante.
#[tauri::command]
#[tracing::instrument(name = "cmd.sources_status", level = "info", skip_all)]
pub fn sources_status(state: tauri::State<'_, AppState>) -> crate::sources::SourcesStatus {
    state.sources.snapshot()
}

/// Encola un escaneo completo de las fuentes, sin vaciar la caché; al terminar llega
/// `sources://status`.
#[tauri::command]
#[tracing::instrument(name = "cmd.rescan_sources", level = "info", skip_all)]
pub fn rescan_sources(state: tauri::State<'_, AppState>) {
    state.ingest.request(Origen::Vigilante);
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
        use crate::github::secrets::{MemorySecretStore, SecretError, SecretStore};

        /// Almacén que cuenta las lecturas del llavero.
        #[derive(Default)]
        struct CountingStore {
            inner: MemorySecretStore,
            reads: std::sync::atomic::AtomicUsize,
        }

        impl SecretStore for CountingStore {
            fn get(&self) -> Result<Option<String>, SecretError> {
                self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                self.inner.get()
            }
            fn set(&self, value: &str) -> Result<(), SecretError> {
                self.inner.set(value)
            }
            fn delete(&self) -> Result<(), SecretError> {
                self.inner.delete()
            }
        }

        #[test]
        fn sin_login_no_se_lee_el_llavero() {
            let store = CountingStore::default();
            store.inner.set("gho_x").unwrap();
            assert_eq!(connected_account(&settings(None, false), &store), None);
            assert_eq!(store.reads.load(std::sync::atomic::Ordering::SeqCst), 0);
            let account = connected_account(&settings(Some("octocat"), false), &store);
            assert_eq!(account.map(|a| a.token), Some("gho_x".to_string()));
            assert_eq!(store.reads.load(std::sync::atomic::Ordering::SeqCst), 1);
        }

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
                &|| false,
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
                &|| true,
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
                    &|| false,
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
                &|| false,
                false,
                7,
            );
            assert_eq!(result, Err("offline".to_string()));
        }

        /// Activa «Solo memoria» mientras se descarga el calendario.
        struct SwitchesMode<'a> {
            inner: FakeGithubHttp,
            memory_only: &'a std::sync::atomic::AtomicBool,
        }

        impl crate::github::http::GithubHttp for SwitchesMode<'_> {
            fn get(
                &self,
                url: &str,
                headers: &crate::github::http::Headers,
            ) -> Result<crate::github::http::HttpResponse, crate::github::http::NetError>
            {
                self.inner.get(url, headers)
            }
            fn post_json(
                &self,
                url: &str,
                headers: &crate::github::http::Headers,
                body: &str,
            ) -> Result<crate::github::http::HttpResponse, crate::github::http::NetError>
            {
                self.memory_only
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                self.inner.post_json(url, headers, body)
            }
            fn get_bytes(
                &self,
                url: &str,
                headers: &crate::github::http::Headers,
            ) -> Result<crate::github::http::BinaryResponse, crate::github::http::NetError>
            {
                self.inner.get_bytes(url, headers)
            }
        }

        #[test]
        fn una_descarga_que_termina_tras_pasar_a_solo_memoria_no_escribe_en_disco() {
            let dir = tempfile::tempdir().unwrap();
            let memory_only = std::sync::atomic::AtomicBool::new(false);
            let http = SwitchesMode {
                inner: working_http(),
                memory_only: &memory_only,
            };
            let profile = github_profile_for(
                &settings(Some("octocat"), false),
                &token(),
                &http,
                Some(dir.path()),
                &|| memory_only.load(std::sync::atomic::Ordering::SeqCst),
                true,
                7,
            )
            .unwrap();
            assert!(profile.is_some());
            assert!(!dir.path().join("github-cache.json").exists());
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

    mod github_login {
        use super::*;
        use crate::github::clock::FakeLoginClock;
        use crate::github::http::{
            BinaryResponse, FakeGithubHttp, GithubHttp, Headers, HttpResponse, NetError,
        };
        use crate::github::secrets::{MemorySecretStore, SecretStore};
        use std::{sync::mpsc, time::Duration};

        const CODE_URL: &str = "https://github.com/login/device/code";
        const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
        const USER_URL: &str = "https://api.github.com/user";
        const HTTP_TIMEOUT: Duration = Duration::from_secs(5);
        const T: i64 = 1_000;

        fn http() -> FakeGithubHttp {
            FakeGithubHttp::default()
                .on_post(
                    CODE_URL,
                    200,
                    include_str!("github/fixtures/device-code.json"),
                )
                .on_post(
                    TOKEN_URL,
                    200,
                    include_str!("github/fixtures/token-ok.json"),
                )
                .on_get(USER_URL, 200, include_str!("github/fixtures/user.json"))
                .on_get(
                    "https://api.github.com/user/emails",
                    200,
                    include_str!("github/fixtures/user-emails.json"),
                )
        }

        #[test]
        fn empezar_devuelve_el_codigo_sin_el_device_code() {
            let slot = LoginSlot::default();
            let view = login_start_for(&slot, &http(), T).unwrap();
            assert_eq!(
                serde_json::to_value(&view).unwrap(),
                serde_json::json!({
                    "userCode": "WDJB-MJHT",
                    "verificationUri": "https://github.com/login/device",
                    "expiresAt": T + 900_000,
                })
            );
            assert!(!serde_json::to_string(&view).unwrap().contains("d1"));
        }

        #[test]
        fn empezar_otra_vez_cancela_la_espera_anterior() {
            let slot = LoginSlot::default();
            login_start_for(&slot, &http(), T).unwrap();
            let first = slot.lock().unwrap().clone().unwrap();
            login_start_for(&slot, &http(), T).unwrap();
            assert!(first.cancel.is_cancelled());
            let second = slot.lock().unwrap().clone().unwrap();
            assert!(!Arc::ptr_eq(&first, &second));
            assert!(!second.cancel.is_cancelled());
            assert_eq!(
                crate::github::device::poll(
                    &http(),
                    &FakeLoginClock::new(T),
                    first.code.get().unwrap(),
                    &first.cancel
                ),
                Err(crate::github::device::LoginError::Cancelled)
            );
        }

        #[test]
        fn un_fallo_al_empezar_deja_sin_sesion() {
            let slot = LoginSlot::default();
            login_start_for(&slot, &http(), T).unwrap();
            let first = slot.lock().unwrap().clone().unwrap();
            assert_eq!(
                login_start_for(&slot, &FakeGithubHttp::default(), T).unwrap_err(),
                "offline"
            );
            assert!(first.cancel.is_cancelled());
            assert!(slot.lock().unwrap().is_none());
        }

        #[test]
        fn esperar_sin_sesion_es_inesperado() {
            let dir = tempfile::tempdir().unwrap();
            let result = login_wait_for(
                &LoginSlot::default(),
                &http(),
                &FakeLoginClock::new(T),
                &MemorySecretStore::default(),
                &dir.path().join("settings.json"),
            );
            assert_eq!(result, Err("unexpected".to_string()));
        }

        #[test]
        fn esperar_completa_la_conexion_y_libera_la_sesion() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            let slot = LoginSlot::default();
            let store = MemorySecretStore::default();
            login_start_for(&slot, &http(), T).unwrap();
            let account =
                login_wait_for(&slot, &http(), &FakeLoginClock::new(T), &store, &path).unwrap();
            assert_eq!(account.login, "octocat");
            assert_eq!(store.get(), Ok(Some("gho_x".to_string())));
            assert!(slot.lock().unwrap().is_none());
        }

        #[test]
        fn una_espera_cancelada_termina_en_cancelled() {
            let dir = tempfile::tempdir().unwrap();
            let slot = LoginSlot::default();
            login_start_for(&slot, &http(), T).unwrap();
            let session = slot.lock().unwrap().clone().unwrap();
            login_cancel_for(&slot);
            assert!(session.cancel.is_cancelled());
            assert!(slot.lock().unwrap().is_none());
            *slot.lock().unwrap() = Some(session);
            let result = login_wait_for(
                &slot,
                &http(),
                &FakeLoginClock::new(T),
                &MemorySecretStore::default(),
                &dir.path().join("settings.json"),
            );
            assert_eq!(result, Err("cancelled".to_string()));
        }

        #[test]
        fn cancelar_sin_sesion_no_falla() {
            login_cancel_for(&LoginSlot::default());
        }

        #[test]
        fn cancelar_no_bloquea_la_hebra_de_la_interfaz() {
            // En Windows el checkout puede traer CRLF.
            let src = include_str!("commands.rs").replace("\r\n", "\n");
            let start = src.find("pub async fn github_login_cancel(").unwrap();
            let body = &src[start..start + src[start..].find("\n}\n").unwrap()];
            assert!(body.contains("spawn_blocking"), "{body}");
        }

        struct BlockingHttp {
            inner: FakeGithubHttp,
            blocked_url: &'static str,
            entered: mpsc::Sender<()>,
            resume: std::sync::Mutex<mpsc::Receiver<()>>,
        }

        impl BlockingHttp {
            fn at(url: &'static str) -> (Self, mpsc::Receiver<()>, mpsc::Sender<()>) {
                let (entered, waiting) = mpsc::channel();
                let (release, resume) = mpsc::channel();
                let http = Self {
                    inner: http(),
                    blocked_url: url,
                    entered,
                    resume: std::sync::Mutex::new(resume),
                };
                (http, waiting, release)
            }

            fn wait_if_blocked(&self, url: &str) {
                if url == self.blocked_url {
                    self.entered.send(()).unwrap();
                    self.resume
                        .lock()
                        .unwrap()
                        .recv_timeout(HTTP_TIMEOUT)
                        .unwrap();
                }
            }
        }

        impl GithubHttp for BlockingHttp {
            fn get(&self, url: &str, headers: &Headers) -> Result<HttpResponse, NetError> {
                self.wait_if_blocked(url);
                self.inner.get(url, headers)
            }

            fn post_json(
                &self,
                url: &str,
                headers: &Headers,
                body: &str,
            ) -> Result<HttpResponse, NetError> {
                self.wait_if_blocked(url);
                self.inner.post_json(url, headers, body)
            }

            fn get_bytes(&self, url: &str, headers: &Headers) -> Result<BinaryResponse, NetError> {
                self.inner.get_bytes(url, headers)
            }
        }

        fn interrumpir_login(blocked_url: &'static str, logout: bool) {
            use crate::github::cache::MemoryCache;
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            let slot = LoginSlot::default();
            let store = MemorySecretStore::default();
            let (http, waiting, release) = BlockingHttp::at(blocked_url);
            login_start_for(&slot, &http, T).unwrap();
            std::thread::scope(|scope| {
                let worker = scope
                    .spawn(|| login_wait_for(&slot, &http, &FakeLoginClock::new(T), &store, &path));
                waiting.recv_timeout(HTTP_TIMEOUT).unwrap();
                if logout {
                    login_logout_for(&slot, &store, &path, None, &MemoryCache::default()).unwrap();
                } else {
                    login_cancel_for(&slot);
                }
                release.send(()).unwrap();
                assert_eq!(worker.join().unwrap(), Err("cancelled".into()));
            });
            assert_eq!(store.get(), Ok(None));
            assert_eq!(settings::load_from(&path).github_user, None);
        }

        #[test]
        fn cancelar_mientras_se_pide_el_codigo_invalida_el_intento() {
            let slot = LoginSlot::default();
            let (http, waiting, release) = BlockingHttp::at(CODE_URL);
            std::thread::scope(|scope| {
                let worker = scope.spawn(|| login_start_for(&slot, &http, T));
                waiting.recv_timeout(HTTP_TIMEOUT).unwrap();
                login_cancel_for(&slot);
                release.send(()).unwrap();
                assert_eq!(worker.join().unwrap(), Err("cancelled".into()));
            });
            assert!(slot.lock().unwrap().is_none());
        }

        #[test]
        fn cancelar_durante_el_post_descarta_el_token() {
            interrumpir_login(TOKEN_URL, false);
        }

        #[test]
        fn cancelar_durante_la_identidad_descarta_el_token() {
            interrumpir_login(USER_URL, false);
        }

        #[test]
        fn desconectar_durante_la_identidad_descarta_el_token() {
            interrumpir_login(USER_URL, true);
        }

        #[test]
        fn desconectar_durante_la_consulta_de_cuenta_no_restaura_la_identidad() {
            use crate::github::{account, cache::MemoryCache};
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            let store = MemorySecretStore::with("gho_x");
            let (http, waiting, release) = BlockingHttp::at(USER_URL);
            std::thread::scope(|scope| {
                let worker = scope.spawn(|| account::account_status(&http, &store, &path));
                waiting.recv_timeout(HTTP_TIMEOUT).unwrap();
                account::logout(&store, &path, None, &MemoryCache::default()).unwrap();
                release.send(()).unwrap();
                assert_eq!(worker.join().unwrap(), None);
            });
            assert_eq!(settings::load_from(&path).github_user, None);
        }

        #[test]
        fn solo_se_abren_las_dos_urls_fijas() {
            assert_eq!(
                github_url("device"),
                Ok("https://github.com/login/device".to_string())
            );
            assert_eq!(
                github_url("revoke"),
                Ok(
                    "https://github.com/settings/connections/applications/Ov23libfMjeskbWAXMVm"
                        .to_string()
                )
            );
            for other in ["https://evil.test", "", "DEVICE"] {
                assert_eq!(github_url(other), Err("unexpected".to_string()), "{other}");
            }
        }

        #[test]
        fn una_pull_request_valida_abre_su_pagina_en_github() {
            assert_eq!(
                github_url("pull:octo/hello.app/12"),
                Ok("https://github.com/octo/hello.app/pull/12".to_string())
            );
            for bad in [
                "pull:",
                "pull:octo/hello",
                "pull:octo/hello/0",
                "pull:octo/hello/-1",
                "pull:octo/hello/12x",
                "pull:octo/hello/12/files",
                "pull:../hello/12",
                "pull:octo/../12",
                "pull:evil.test/x/1",
                "pull:octo/he llo/1",
                "pull:octo/hello/99999999999999999999",
                "PULL:octo/hello/1",
            ] {
                assert_eq!(github_url(bad), Err("unexpected".to_string()), "{bad}");
            }
        }
    }

    mod pull_requests {
        use super::*;
        use crate::github::http::FakeGithubHttp;
        use crate::github::pulls::PullCache;
        use crate::github::secrets::MemorySecretStore;

        const NOW: i64 = 1_797_080_400_000;
        const LIST: &str =
            "https://api.github.com/repos/octo/hello/pulls?state=open&per_page=100&page=1";

        fn world() -> (Connection, tempfile::TempDir, crate::git::FakeGit) {
            let conn = crate::db::open_in_memory().unwrap();
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().to_string_lossy().into_owned();
            conn.execute(
                "INSERT INTO projects (id,name,cwd,repo_root) VALUES (1,'hello',?1,?1)",
                [&root],
            )
            .unwrap();
            let git = crate::git::FakeGit::default().with(
                &root,
                crate::git::origins::ORIGIN_URL,
                Ok("git@github.com:octo/hello.git\n".into()),
            );
            (conn, dir, git)
        }

        fn settings(user: Option<&str>) -> Settings {
            Settings {
                github_user: user.map(str::to_string),
                ..Settings::default()
            }
        }

        fn http() -> FakeGithubHttp {
            FakeGithubHttp::default().on_get(
                LIST,
                200,
                include_str!("github/fixtures/pulls-open.json"),
            )
        }

        #[test]
        fn con_cuenta_pide_las_prs_del_origin_con_el_token() {
            let (conn, _dir, git) = world();
            let http = http();
            let got = pull_requests_for(
                &conn,
                &git,
                &MemorySecretStore::with("gho_x"),
                &settings(Some("octocat")),
                &http,
                &PullCache::default(),
                &Filter::default(),
                false,
                NOW,
            )
            .unwrap();
            assert_eq!((got.pulls.len(), got.authenticated), (2, true));
            assert_eq!(got.pulls[0].project, "hello");
            assert!(http.requests()[0]
                .headers
                .contains(&("Authorization", "Bearer gho_x".to_string())));
        }

        #[test]
        fn sin_cuenta_o_sin_token_pide_de_forma_anonima() {
            for (user, store) in [
                (None, MemorySecretStore::with("gho_x")),
                (Some("octocat"), MemorySecretStore::default()),
            ] {
                let (conn, _dir, git) = world();
                let http = http();
                let got = pull_requests_for(
                    &conn,
                    &git,
                    &store,
                    &settings(user),
                    &http,
                    &PullCache::default(),
                    &Filter::default(),
                    false,
                    NOW,
                )
                .unwrap();
                assert!(!got.authenticated);
                assert_eq!(got.pulls.len(), 2);
                assert!(http.requests()[0]
                    .headers
                    .iter()
                    .all(|(k, _)| *k != "Authorization"));
            }
        }

        #[test]
        fn el_detalle_valida_owner_y_repo_antes_de_pedir() {
            let http = FakeGithubHttp::default();
            let got = pull_detail_for(
                &MemorySecretStore::with("gho_x"),
                &settings(Some("octocat")),
                &http,
                &PullCache::default(),
                "../x",
                "hello",
                1,
                false,
                NOW,
            );
            assert_eq!(got, Err("not_found".to_string()));
            assert!(http.requests().is_empty());
        }

        #[test]
        fn el_detalle_devuelve_el_codigo_de_error() {
            let got = pull_detail_for(
                &MemorySecretStore::with("gho_x"),
                &settings(Some("octocat")),
                &FakeGithubHttp::default(),
                &PullCache::default(),
                "octo",
                "hello",
                12,
                false,
                NOW,
            );
            assert_eq!(got, Err("offline".to_string()));
        }
    }

    #[test]
    fn dos_parches_concurrentes_de_campos_distintos_persisten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for value in [
                serde_json::json!({"language": "fr"}),
                serde_json::json!({"dailyBudget": 15}),
            ] {
                let (barrier, path) = (&barrier, &path);
                scope.spawn(move || {
                    let patch = serde_json::from_value(value).unwrap();
                    barrier.wait();
                    save_from_interface(path, patch).unwrap();
                });
            }
        });
        let saved = settings::load_from(&path);
        assert_eq!(
            (saved.language.as_str(), saved.daily_budget),
            ("fr", Some(15.0))
        );
    }

    #[test]
    fn el_tema_se_cambia_desde_la_interfaz_y_uno_desconocido_se_rechaza() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r##"{"accent":"#3cc7c0"}"##).unwrap();
        let patch = |v: Value| serde_json::from_value(v).unwrap();
        let (previous, saved) =
            save_from_interface(&path, patch(serde_json::json!({ "theme": "piedra" }))).unwrap();
        assert_eq!(
            (
                previous.theme.as_str(),
                saved.theme.as_str(),
                saved.accent.as_str()
            ),
            ("oscuro", "piedra", "#3cc7c0")
        );
        let error = save_from_interface(&path, patch(serde_json::json!({ "theme": "dark" })))
            .unwrap_err()
            .to_string();
        assert_eq!(error, "tema no válido");
        assert_eq!(settings::load_from(&path).theme, "piedra");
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
        let received = serde_json::from_value(serde_json::json!({
            "accent": "#3cc7c0", "githubUser": null, "githubEmails": []
        }))
        .unwrap();
        let (_, saved) = save_from_interface(&path, received).unwrap();
        assert_eq!(
            (
                saved.accent.as_str(),
                saved.github_user.as_deref(),
                saved.github_emails.clone()
            ),
            ("#3cc7c0", Some("octocat"), vec!["yo@x.com".to_string()])
        );
        assert_eq!(settings::load_from(&path), saved);
        let intruder = serde_json::from_value(serde_json::json!({
            "githubUser": "hubot", "githubEmails": ["hubot@x.com"], "githubToken": "fake"
        }))
        .unwrap();
        let (_, saved) = save_from_interface(&path, intruder).unwrap();
        assert_eq!(saved.github_token, None);
        assert_eq!(saved.github_user.as_deref(), Some("octocat"));
        assert_eq!(saved.github_emails, vec!["yo@x.com".to_string()]);
    }

    #[test]
    fn guardar_desde_la_interfaz_no_cambia_las_fusiones_de_proyectos() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let merge = crate::project_merge::ProjectMerge {
            from: "/b".into(),
            from_name: "b".into(),
            into: "/a".into(),
            into_name: "a".into(),
        };
        let merged = Settings {
            project_merges: vec![merge.clone()],
            ..Settings::default()
        };
        settings::save_to(&path, &merged).unwrap();
        let intruder = serde_json::from_value(serde_json::json!({
            "language": "fr", "projectMerges": []
        }))
        .unwrap();
        let (_, saved) = save_from_interface(&path, intruder).unwrap();
        assert_eq!(saved.language, "fr");
        assert_eq!(saved.project_merges, vec![merge]);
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
        let emails = vec!["yo@x.com".to_string()];
        let cache = crate::git::RepoCache::default();
        let got = git_overview_at(&conn, &git, &cache, &f, &emails, "UTC", || now).unwrap();
        let expected = crate::git::overview(&conn, &git, &f, &emails, "UTC", now).unwrap();
        assert_eq!(got, expected);
        assert_eq!((got.repos, got.daily.len()), (1, 4));
    }

    #[test]
    fn el_periodo_precalentado_es_el_de_30_dias_de_la_pantalla() {
        // 12 dic 2026 22:00 en Madrid: la pantalla pide desde el 13 nov a las 00:00 locales.
        let now = 1_797_109_200_000;
        let filter = git_default_filter(now, "Europe/Madrid");
        assert_eq!(filter.from, Some(1_794_524_400_000));
        assert_eq!(
            (filter.to, filter.agents, filter.projects, filter.no_project),
            (None, None, None, false)
        );
    }

    #[test]
    fn precalentar_git_deja_listo_el_informe_de_la_pantalla() {
        let conn = crate::db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().into_owned();
        std::fs::create_dir_all(dir.path().join(".git/refs/heads")).unwrap();
        std::fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let now = 1_797_109_200_000;
        conn.execute_batch("INSERT INTO agents VALUES ('a','A','/',0);")
            .unwrap();
        conn.execute(
            "INSERT INTO projects (id,name,cwd,repo_root) VALUES (1,'p',?1,?1)",
            [&root],
        )
        .unwrap();
        conn.execute_batch(&format!(
            "INSERT INTO sessions (id,agent_id,project_id,started_at,ended_at) VALUES ('s','a',1,0,0);
             INSERT INTO calls (message_id,session_id,ts,model,cost_usd) VALUES ('m','s',{},'x',1);",
            now - 3_600_000
        ))
        .unwrap();
        let filter = git_default_filter(now, "UTC");
        let git = crate::git::readable_fake_for(&root, &filter);
        let cache = crate::git::RepoCache::default();
        let emails = vec!["yo@x.com".to_string()];
        prewarm_git_at(&conn, &git, &cache, &emails, now, "UTC").unwrap();
        let launched = git.calls().len();
        assert!(launched > 0);
        let o = git_overview_at(&conn, &git, &cache, &filter, &emails, "UTC", || now).unwrap();
        assert_eq!(o.repos, 1);
        assert_eq!(git.calls().len(), launched);
    }

    #[test]
    fn el_informe_de_git_usa_hasta_cuatro_hilos() {
        let cpus = std::thread::available_parallelism().unwrap().get();
        assert_eq!(git_workers(), cpus.min(4));
    }

    #[test]
    fn el_resumen_de_git_reutiliza_la_cache_si_el_repo_no_cambia() {
        let conn = crate::db::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().into_owned();
        std::fs::create_dir_all(dir.path().join(".git/refs/heads")).unwrap();
        std::fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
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
        let cache = crate::git::RepoCache::default();
        let emails = vec!["yo@x.com".to_string()];
        let run = || {
            git_overview_at(
                &conn,
                &git,
                &cache,
                &Filter::default(),
                &emails,
                "UTC",
                || 0,
            )
        };
        let first = run().unwrap();
        let launched = git.calls().len();
        assert_eq!(run().unwrap(), first);
        assert_eq!(git.calls().len(), launched);
    }
}
