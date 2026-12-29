//! Pull requests abiertas de los repos de GitHub de los proyectos y su detalle (API REST).

use super::http::{headers_for, GithubHttp};
use super::parse::{invalid, Failure};
use super::remote::RepoId;
use super::GithubError;
use super::{checked, conditional_get, Conditional};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRepo {
    pub project: String,
    pub repo: RepoId,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestRow {
    pub project: String,
    pub owner: String,
    pub repo: String,
    pub number: i64,
    pub title: String,
    pub author: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub draft: bool,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoFailure {
    pub project: String,
    pub repo: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestList {
    pub pulls: Vec<PullRequestRow>,
    pub repos: i64,
    pub failures: Vec<RepoFailure>,
    pub authenticated: bool,
    pub stale: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullLabel {
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullComment {
    pub kind: &'static str,
    pub author: Option<String>,
    pub created_at: i64,
    pub body: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullFile {
    pub filename: String,
    pub status: String,
    pub additions: i64,
    pub deletions: i64,
    pub patch: Option<String>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestDetail {
    pub owner: String,
    pub repo: String,
    pub number: i64,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub author: Option<String>,
    pub head: String,
    pub base: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub labels: Vec<PullLabel>,
    pub body: Option<String>,
    pub url: String,
    pub comments: Vec<PullComment>,
    pub files: Vec<PullFile>,
    pub files_truncated: bool,
    pub fetched_at: i64,
    pub stale: bool,
}

/// Lista de pull requests abiertas de un repo, compartida sin copiarla en cada acierto.
#[derive(Clone)]
struct ListEntry {
    fetched_at: i64,
    rows: Arc<Vec<PullRequestRow>>,
    /// `ETag` de la primera página si la lista cabe en ella: al caducar se pide condicional y
    /// un 304 renueva `fetched_at` sin volver a descargarla.
    etag: Option<String>,
}

/// Lo descargado de cada repo y de cada detalle durante la vida de la app, con un tope de
/// entradas por mapa (ver `insert_bounded`).
pub struct PullCache {
    lists: Mutex<HashMap<String, ListEntry>>,
    details: Mutex<HashMap<String, Arc<PullRequestDetail>>>,
    capacity: usize,
}

impl Default for PullCache {
    fn default() -> Self {
        Self::with_capacity(MAX_CACHED)
    }
}

/// Algo cacheado con su momento de descarga.
trait Fetched {
    fn fetched_at(&self) -> i64;
}

impl Fetched for ListEntry {
    fn fetched_at(&self) -> i64 {
        self.fetched_at
    }
}

impl Fetched for Arc<PullRequestDetail> {
    fn fetched_at(&self) -> i64 {
        self.as_ref().fetched_at
    }
}

/// Inserta en `map` sin pasar de `capacity`: si está lleno y `key` es nueva, descarta primero
/// las entradas vencidas y, si no basta, la más antigua.
fn insert_bounded<V: Fetched>(
    map: &mut HashMap<String, V>,
    capacity: usize,
    key: String,
    value: V,
    now: i64,
) {
    if map.len() >= capacity && !map.contains_key(&key) {
        map.retain(|_, v| now - v.fetched_at() < CACHE_TTL_MS);
        while map.len() >= capacity.max(1) {
            let Some(oldest) = map
                .iter()
                .min_by_key(|(_, v)| v.fetched_at())
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            map.remove(&oldest);
        }
    }
    map.insert(key, value);
}

const API: &str = "https://api.github.com/repos";
const PAGE_SIZE: usize = 100;
const MAX_LIST_PAGES: u32 = 10;
const MAX_COMMENT_PAGES: u32 = 10;
/// GitHub devuelve como mucho 3000 archivos por pull request.
const MAX_FILE_PAGES: u32 = 30;
const MAX_PATCH_BYTES: usize = 20_000;
const CACHE_TTL_MS: i64 = 5 * 60_000;
/// Entradas como mucho en cada mapa de la caché (listas de repos y detalles).
const MAX_CACHED: usize = 128;
/// Repos descargados a la vez al pedir la lista de pull requests.
const MAX_PARALLEL_REPOS: usize = 6;

#[derive(Deserialize)]
struct User {
    login: String,
}

#[derive(Deserialize)]
struct ApiPull {
    number: i64,
    title: String,
    user: Option<User>,
    created_at: String,
    updated_at: String,
    #[serde(default)]
    draft: bool,
}

#[derive(Deserialize)]
struct Branch {
    #[serde(rename = "ref")]
    name: String,
}

#[derive(Deserialize)]
struct ApiLabel {
    name: String,
    #[serde(default)]
    color: String,
}

#[derive(Deserialize)]
struct ApiPullDetail {
    #[serde(flatten)]
    pull: ApiPull,
    state: String,
    #[serde(default)]
    merged: bool,
    head: Branch,
    base: Branch,
    #[serde(default)]
    labels: Vec<ApiLabel>,
    body: Option<String>,
}

#[derive(Deserialize)]
struct ApiComment {
    user: Option<User>,
    created_at: String,
    body: Option<String>,
    #[serde(default)]
    path: Option<String>,
}

#[derive(Deserialize)]
struct ApiFile {
    filename: String,
    status: String,
    additions: i64,
    deletions: i64,
    #[serde(default)]
    patch: Option<String>,
}

fn timestamp(iso: &str) -> Result<i64, Failure> {
    chrono::DateTime::parse_from_rfc3339(iso)
        .map(|t| t.timestamp_millis())
        .map_err(invalid)
}

fn get_json<T: serde::de::DeserializeOwned>(
    http: &dyn GithubHttp,
    token: Option<&str>,
    url: &str,
) -> Result<T, Failure> {
    serde_json::from_str(&checked(http.get(url, &headers_for(url, token)))?).map_err(invalid)
}

/// Páginas de `per_page=100` mientras lleguen llenas, hasta `max_pages`; `bool` = quedaron
/// páginas sin leer (la última leída estaba llena).
fn paged<T: serde::de::DeserializeOwned>(
    http: &dyn GithubHttp,
    token: Option<&str>,
    url: &str,
    max_pages: u32,
) -> Result<(Vec<T>, bool), Failure> {
    paged_from(http, token, url, 1, max_pages)
}

/// URL de la página `page` de `url` con `per_page=100`.
fn page_url(url: &str, page: u32) -> String {
    let separator = if url.contains('?') { '&' } else { '?' };
    format!("{url}{separator}per_page={PAGE_SIZE}&page={page}")
}

/// Como `paged`, desde la página `first`.
fn paged_from<T: serde::de::DeserializeOwned>(
    http: &dyn GithubHttp,
    token: Option<&str>,
    url: &str,
    first: u32,
    max_pages: u32,
) -> Result<(Vec<T>, bool), Failure> {
    let mut items = Vec::new();
    for page in first..=max_pages {
        let batch: Vec<T> = get_json(http, token, &page_url(url, page))?;
        let full = batch.len() == PAGE_SIZE;
        items.extend(batch);
        if !full {
            return Ok((items, false));
        }
    }
    Ok((items, true))
}

fn login(user: Option<User>) -> Option<String> {
    user.map(|u| u.login)
}

fn row(repo: &RepoId, pull: ApiPull) -> Result<PullRequestRow, Failure> {
    Ok(PullRequestRow {
        project: String::new(),
        url: pull_url(repo, pull.number),
        owner: repo.owner.clone(),
        repo: repo.name.clone(),
        number: pull.number,
        title: pull.title,
        author: login(pull.user),
        created_at: timestamp(&pull.created_at)?,
        updated_at: timestamp(&pull.updated_at)?,
        draft: pull.draft,
    })
}

pub fn pull_url(repo: &RepoId, number: i64) -> String {
    format!("https://github.com/{}/pull/{number}", repo.full_name())
}

/// Lista descargada (con el `ETag` que la identifica, si lo hay) o sin cambios.
enum Listed {
    Fresh(Vec<PullRequestRow>, Option<String>),
    NotModified,
}

/// PRs abiertas de un repo. La primera página va con `If-None-Match: etag`; el `ETag` solo
/// identifica esa página, así que se devuelve únicamente si la lista cabe en ella.
fn download_list(
    http: &dyn GithubHttp,
    token: Option<&str>,
    repo: &RepoId,
    etag: Option<&str>,
) -> Result<Listed, Failure> {
    let url = format!("{API}/{}/pulls?state=open", repo.full_name());
    let (body, etag) = match conditional_get(http, token, &page_url(&url, 1), etag)? {
        Conditional::NotModified => return Ok(Listed::NotModified),
        Conditional::Fresh { body, etag } => (body, etag),
    };
    let mut pulls: Vec<ApiPull> = serde_json::from_str(&body).map_err(invalid)?;
    let etag = if pulls.len() == PAGE_SIZE {
        let (rest, _) = paged_from::<ApiPull>(http, token, &url, 2, MAX_LIST_PAGES)?;
        pulls.extend(rest);
        None
    } else {
        etag
    };
    let rows = pulls
        .into_iter()
        .map(|p| row(repo, p))
        .collect::<Result<_, _>>()?;
    Ok(Listed::Fresh(rows, etag))
}

fn reason(failure: Failure) -> String {
    GithubError::from(failure).to_string()
}

impl PullCache {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            lists: Mutex::default(),
            details: Mutex::default(),
            capacity,
        }
    }

    fn list(&self) -> std::sync::MutexGuard<'_, HashMap<String, ListEntry>> {
        self.lists.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn detail(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<PullRequestDetail>>> {
        self.details.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Al desconectar la cuenta no deben quedar en memoria las de repos privados.
    pub fn clear(&self) {
        self.list().clear();
        self.detail().clear();
    }
}

/// PRs de un repo: de la caché si es reciente (y sin `force`); si la descarga falla por red o
/// límite, la copia cacheada marcada como antigua.
fn repo_pulls(
    http: &dyn GithubHttp,
    token: Option<&str>,
    cache: &PullCache,
    repo: &RepoId,
    force: bool,
    now: i64,
) -> Result<(Arc<Vec<PullRequestRow>>, bool), Failure> {
    let cached = cache.list().get(&repo.key()).cloned();
    if let Some(entry) = &cached {
        if !force && now - entry.fetched_at < CACHE_TTL_MS {
            return Ok((entry.rows.clone(), false));
        }
    }
    let etag = cached.as_ref().and_then(|entry| entry.etag.as_deref());
    match download_list(http, token, repo, etag) {
        Ok(Listed::NotModified) => {
            // Solo hay 304 si se envió el ETag de la copia cacheada.
            let Some(entry) = cached else {
                return Err(Failure::Transient);
            };
            let rows = entry.rows.clone();
            let renewed = ListEntry {
                fetched_at: now,
                ..entry
            };
            insert_bounded(&mut cache.list(), cache.capacity, repo.key(), renewed, now);
            Ok((rows, false))
        }
        Ok(Listed::Fresh(rows, etag)) => {
            let rows = Arc::new(rows);
            let entry = ListEntry {
                fetched_at: now,
                rows: rows.clone(),
                etag,
            };
            insert_bounded(&mut cache.list(), cache.capacity, repo.key(), entry, now);
            Ok((rows, false))
        }
        Err(failure) => match cached {
            Some(entry) if failure.is_retryable() => Ok((entry.rows, true)),
            _ => Err(failure),
        },
    }
}

/// PRs abiertas de `repos` (cada repo una vez, con el proyecto del primero que lo nombra)
/// creadas en `[from, to)`, de la más reciente a la más antigua.
pub fn open_pulls(
    http: &dyn GithubHttp,
    token: Option<&str>,
    cache: &PullCache,
    repos: &[ProjectRepo],
    (from, to): (Option<i64>, Option<i64>),
    force: bool,
    now: i64,
) -> PullRequestList {
    let mut seen = std::collections::HashSet::new();
    let unique: Vec<&ProjectRepo> = repos.iter().filter(|r| seen.insert(r.repo.key())).collect();
    // Cada repo es una descarga independiente: en paralelo, con un tope de hilos. Los
    // resultados se recorren en el orden de `repos`, así fallos y conteos no dependen de qué
    // hilo termina antes.
    let results = super::parallel_map(&unique, MAX_PARALLEL_REPOS, |r| {
        repo_pulls(http, token, cache, &r.repo, force, now)
    });
    let mut out = PullRequestList {
        pulls: Vec::new(),
        repos: 0,
        failures: Vec::new(),
        authenticated: token.is_some(),
        stale: false,
    };
    for (ProjectRepo { project, repo }, result) in unique.into_iter().zip(results) {
        out.repos += 1;
        match result {
            Ok((rows, stale)) => {
                out.stale |= stale;
                out.pulls.extend(
                    rows.iter()
                        .filter(|r| {
                            from.is_none_or(|f| r.created_at >= f)
                                && to.is_none_or(|t| r.created_at < t)
                        })
                        .map(|r| PullRequestRow {
                            project: project.clone(),
                            ..r.clone()
                        }),
                );
            }
            Err(failure) => out.failures.push(RepoFailure {
                project: project.clone(),
                repo: repo.full_name(),
                reason: reason(failure),
            }),
        }
    }
    out.pulls.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| {
                a.owner
                    .to_ascii_lowercase()
                    .cmp(&b.owner.to_ascii_lowercase())
            })
            .then_with(|| {
                a.repo
                    .to_ascii_lowercase()
                    .cmp(&b.repo.to_ascii_lowercase())
            })
            .then_with(|| b.number.cmp(&a.number))
    });
    out
}

/// Parche recortado a `MAX_PATCH_BYTES` sin partir un carácter.
fn capped(patch: String) -> (String, bool) {
    if patch.len() <= MAX_PATCH_BYTES {
        return (patch, false);
    }
    let mut end = MAX_PATCH_BYTES;
    while !patch.is_char_boundary(end) {
        end -= 1;
    }
    (patch[..end].to_string(), true)
}

fn comment(kind: &'static str, c: ApiComment) -> Result<PullComment, Failure> {
    Ok(PullComment {
        kind,
        author: login(c.user),
        created_at: timestamp(&c.created_at)?,
        body: c.body.unwrap_or_default(),
        path: c.path,
    })
}

/// Resultado de una descarga lanzada en otro hilo; si el hilo entró en pánico, fallo
/// transitorio.
fn joined<T>(handle: std::thread::ScopedJoinHandle<'_, Result<T, Failure>>) -> Result<T, Failure> {
    handle.join().unwrap_or(Err(Failure::Transient))
}

fn download_detail(
    http: &dyn GithubHttp,
    token: Option<&str>,
    repo: &RepoId,
    number: i64,
    now: i64,
) -> Result<PullRequestDetail, Failure> {
    let base = format!("{API}/{}", repo.full_name());
    // Las cuatro descargas son independientes: en paralelo. Los errores se comprueban en el
    // mismo orden que antes (PR, comentarios, revisiones, archivos).
    let (pull, issue, review, files) = std::thread::scope(|s| {
        let issue = s.spawn(|| {
            paged::<ApiComment>(
                http,
                token,
                &format!("{base}/issues/{number}/comments"),
                MAX_COMMENT_PAGES,
            )
        });
        let review = s.spawn(|| {
            paged::<ApiComment>(
                http,
                token,
                &format!("{base}/pulls/{number}/comments"),
                MAX_COMMENT_PAGES,
            )
        });
        let files = s.spawn(|| {
            paged::<ApiFile>(
                http,
                token,
                &format!("{base}/pulls/{number}/files"),
                MAX_FILE_PAGES,
            )
        });
        let pull = get_json::<ApiPullDetail>(http, token, &format!("{base}/pulls/{number}"));
        (pull, joined(issue), joined(review), joined(files))
    });
    let pull = pull?;
    let (issue, _) = issue?;
    let (review, _) = review?;
    let (files, files_truncated) = files?;
    let mut comments = issue
        .into_iter()
        .map(|c| comment("comment", c))
        .chain(review.into_iter().map(|c| comment("review", c)))
        .collect::<Result<Vec<_>, _>>()?;
    comments.sort_by_key(|c| c.created_at);
    let state = if pull.merged {
        "merged".to_string()
    } else {
        pull.state
    };
    Ok(PullRequestDetail {
        owner: repo.owner.clone(),
        repo: repo.name.clone(),
        number,
        title: pull.pull.title,
        state,
        draft: pull.pull.draft,
        author: login(pull.pull.user),
        head: pull.head.name,
        base: pull.base.name,
        created_at: timestamp(&pull.pull.created_at)?,
        updated_at: timestamp(&pull.pull.updated_at)?,
        labels: pull
            .labels
            .into_iter()
            .map(|l| PullLabel {
                name: l.name,
                color: l.color,
            })
            .collect(),
        body: pull.body,
        url: pull_url(repo, number),
        comments,
        files: files
            .into_iter()
            .map(|f| {
                let (patch, truncated) = match f.patch.map(capped) {
                    Some((p, t)) => (Some(p), t),
                    None => (None, false),
                };
                PullFile {
                    filename: f.filename,
                    status: f.status,
                    additions: f.additions,
                    deletions: f.deletions,
                    patch,
                    truncated,
                }
            })
            .collect(),
        files_truncated,
        fetched_at: now,
        stale: false,
    })
}

/// Detalle de una PR con la misma política de caché que la lista.
pub fn pull_detail(
    http: &dyn GithubHttp,
    token: Option<&str>,
    cache: &PullCache,
    repo: &RepoId,
    number: i64,
    force: bool,
    now: i64,
) -> Result<PullRequestDetail, GithubError> {
    if number < 1 {
        return Err(GithubError::NotFound);
    }
    let key = format!("{}#{number}", repo.key());
    let cached = cache.detail().get(&key).cloned();
    if let Some(detail) = &cached {
        if !force && now - detail.fetched_at < CACHE_TTL_MS {
            return Ok(PullRequestDetail::clone(detail));
        }
    }
    match download_detail(http, token, repo, number, now) {
        Ok(detail) => {
            let shared = Arc::new(detail.clone());
            insert_bounded(&mut cache.detail(), cache.capacity, key, shared, now);
            Ok(detail)
        }
        Err(failure) => match cached {
            Some(detail) if failure.is_retryable() => Ok(PullRequestDetail {
                stale: true,
                ..PullRequestDetail::clone(&detail)
            }),
            _ => Err(failure.into()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::super::http::{Concurrent, FakeGithubHttp};
    use super::*;

    const NOW: i64 = 1_797_080_400_000; // 12 dic 2026 13:00 UTC
    const MINUTE: i64 = 60_000;
    const DEC_11_NOON: i64 = 1_796_990_400_000;
    const DEC_12_NOON: i64 = 1_797_076_800_000;
    const DEC_01_NOON: i64 = 1_796_126_400_000;
    const TOKEN: &str = "gho_secreto";
    const PULLS: &str = include_str!("fixtures/pulls-open.json");

    fn list_url(full: &str, page: u32) -> String {
        format!("https://api.github.com/repos/{full}/pulls?state=open&per_page=100&page={page}")
    }

    fn hello() -> ProjectRepo {
        ProjectRepo {
            project: "hello-app".into(),
            repo: RepoId::new("octo", "hello").unwrap(),
        }
    }

    fn other() -> ProjectRepo {
        ProjectRepo {
            project: "otro".into(),
            repo: RepoId::new("octo", "private").unwrap(),
        }
    }

    fn row(
        number: i64,
        title: &str,
        author: Option<&str>,
        created: i64,
        draft: bool,
    ) -> PullRequestRow {
        PullRequestRow {
            project: "hello-app".into(),
            owner: "octo".into(),
            repo: "hello".into(),
            number,
            title: title.into(),
            author: author.map(str::to_string),
            created_at: created,
            updated_at: if number == 12 { DEC_12_NOON } else { created },
            draft,
            url: format!("https://github.com/octo/hello/pull/{number}"),
        }
    }

    fn pr12() -> PullRequestRow {
        row(
            12,
            "feat: añade el modo oscuro",
            Some("hubot"),
            DEC_11_NOON,
            false,
        )
    }

    fn pr7() -> PullRequestRow {
        row(7, "wip: borrador sin autor", None, DEC_01_NOON, true)
    }

    fn all() -> (Option<i64>, Option<i64>) {
        (None, None)
    }

    fn list(
        http: &FakeGithubHttp,
        repos: &[ProjectRepo],
        range: (Option<i64>, Option<i64>),
    ) -> PullRequestList {
        open_pulls(
            http,
            Some(TOKEN),
            &PullCache::default(),
            repos,
            range,
            false,
            NOW,
        )
    }

    /// Página de `n` PRs con números `first..first+n`, creadas en `DEC_11_NOON`.
    fn page_of(first: i64, n: i64) -> String {
        let items: Vec<String> = (first..first + n)
            .map(|i| {
                format!(
                    r#"{{"number":{i},"title":"t{i}","user":{{"login":"u"}},"created_at":"2026-12-11T12:00:00Z","updated_at":"2026-12-11T12:00:00Z","draft":false}}"#
                )
            })
            .collect();
        format!("[{}]", items.join(","))
    }

    mod list {
        use super::*;

        #[test]
        fn mapea_las_prs_abiertas_de_mas_reciente_a_mas_antigua() {
            let http = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
            let got = list(&http, &[hello()], all());
            assert_eq!(
                got,
                PullRequestList {
                    pulls: vec![pr12(), pr7()],
                    repos: 1,
                    failures: vec![],
                    authenticated: true,
                    stale: false,
                }
            );
        }

        #[test]
        fn sin_repos_no_hay_peticiones() {
            let http = FakeGithubHttp::default();
            let got = list(&http, &[], all());
            assert_eq!((got.pulls.len(), got.repos), (0, 0));
            assert!(http.requests().is_empty());
        }

        #[test]
        fn una_lista_vacia_no_es_un_fallo() {
            let http = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, "[]");
            let got = list(&http, &[hello()], all());
            assert_eq!((got.pulls.len(), got.failures.len(), got.repos), (0, 0, 1));
        }

        #[test]
        fn con_token_lo_envia_solo_a_la_api_y_sin_token_va_anonimo() {
            let http = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
            list(&http, &[hello()], all());
            assert!(http.requests()[0]
                .headers
                .contains(&("Authorization", format!("Bearer {TOKEN}"))));
            let anon = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
            let got = open_pulls(
                &anon,
                None,
                &PullCache::default(),
                &[hello()],
                all(),
                false,
                NOW,
            );
            assert!(!got.authenticated);
            assert_eq!(got.pulls.len(), 2);
            assert!(anon.requests()[0]
                .headers
                .iter()
                .all(|(k, _)| *k != "Authorization"));
        }

        #[test]
        fn pagina_mientras_lleguen_100_y_para_con_una_pagina_incompleta() {
            let http = FakeGithubHttp::default()
                .on_get(&list_url("octo/hello", 1), 200, &page_of(1, 100))
                .on_get(&list_url("octo/hello", 2), 200, &page_of(101, 99));
            let got = list(&http, &[hello()], all());
            assert_eq!(got.pulls.len(), 199);
            assert_eq!(http.requests().len(), 2);
        }

        #[test]
        fn exactamente_100_pide_una_pagina_mas_que_llega_vacia() {
            let http = FakeGithubHttp::default()
                .on_get(&list_url("octo/hello", 1), 200, &page_of(1, 100))
                .on_get(&list_url("octo/hello", 2), 200, "[]");
            let got = list(&http, &[hello()], all());
            assert_eq!((got.pulls.len(), http.requests().len()), (100, 2));
        }

        #[test]
        fn la_paginacion_tiene_tope_de_10_paginas() {
            let mut http = FakeGithubHttp::default();
            for page in 1..=11 {
                http = http.on_get(
                    &list_url("octo/hello", page),
                    200,
                    &page_of(page as i64 * 1000, 100),
                );
            }
            let got = list(&http, &[hello()], all());
            assert_eq!((got.pulls.len(), http.requests().len()), (1000, 10));
        }

        #[test]
        fn filtra_por_fecha_de_creacion_con_inicio_inclusivo_y_fin_exclusivo() {
            let http = || FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
            let numbers = |range| -> Vec<i64> {
                list(&http(), &[hello()], range)
                    .pulls
                    .iter()
                    .map(|p| p.number)
                    .collect()
            };
            assert_eq!(numbers((Some(DEC_11_NOON), None)), [12]);
            assert_eq!(numbers((Some(DEC_11_NOON + 1), None)), Vec::<i64>::new());
            assert_eq!(numbers((None, Some(DEC_11_NOON))), [7]);
            assert_eq!(numbers((None, Some(DEC_11_NOON + 1))), [12, 7]);
            assert_eq!(numbers((Some(DEC_01_NOON), Some(DEC_11_NOON))), [7]);
            assert_eq!(numbers((None, None)), [12, 7]);
        }

        #[test]
        fn varios_repos_se_mezclan_por_fecha_y_cada_fila_lleva_su_proyecto() {
            let second = r#"[{"number":3,"title":"x","user":{"login":"a"},"created_at":"2026-12-05T12:00:00Z","updated_at":"2026-12-05T12:00:00Z","draft":false}]"#;
            let http = FakeGithubHttp::default()
                .on_get(&list_url("octo/hello", 1), 200, PULLS)
                .on_get(&list_url("octo/private", 1), 200, second);
            let got = list(&http, &[hello(), other()], all());
            let order: Vec<(&str, i64)> = got
                .pulls
                .iter()
                .map(|p| (p.project.as_str(), p.number))
                .collect();
            assert_eq!(order, [("hello-app", 12), ("otro", 3), ("hello-app", 7)]);
            assert_eq!(got.pulls[1].url, "https://github.com/octo/private/pull/3");
            assert_eq!(got.repos, 2);
        }

        #[test]
        fn en_empate_de_fecha_ordena_por_repo_y_numero_descendente() {
            let http = FakeGithubHttp::default()
                .on_get(&list_url("octo/hello", 1), 200, &page_of(1, 2))
                .on_get(&list_url("octo/private", 1), 200, &page_of(5, 1));
            let got = list(&http, &[other(), hello()], all());
            let order: Vec<(&str, i64)> = got
                .pulls
                .iter()
                .map(|p| (p.repo.as_str(), p.number))
                .collect();
            assert_eq!(order, [("hello", 2), ("hello", 1), ("private", 5)]);
        }

        #[test]
        fn los_repos_se_descargan_en_paralelo_y_los_fallos_salen_en_su_orden() {
            let repo = |i: usize| ProjectRepo {
                project: format!("p{i}"),
                repo: RepoId::new("octo", &format!("r{i}")).unwrap(),
            };
            let repos: Vec<ProjectRepo> = (0..8).map(repo).collect();
            let mut fake = FakeGithubHttp::default();
            for i in [0, 2, 4, 6] {
                fake = fake.on_get(
                    &list_url(&format!("octo/r{i}"), 1),
                    200,
                    &page_of(i as i64 + 1, 1),
                );
            }
            for i in [1, 5] {
                fake = fake.on_get(&list_url(&format!("octo/r{i}"), 1), 404, "");
            }
            // r3 y r7 sin respuesta: fallo de red.
            let http = Concurrent::new(fake);
            let got = open_pulls(
                &http,
                Some(TOKEN),
                &PullCache::default(),
                &repos,
                all(),
                false,
                NOW,
            );
            assert!(http.max_in_flight() > 1, "descargas en paralelo");
            assert!(http.max_in_flight() <= MAX_PARALLEL_REPOS);
            assert_eq!(got.repos, 8);
            let failed: Vec<(&str, &str)> = got
                .failures
                .iter()
                .map(|f| (f.project.as_str(), f.reason.as_str()))
                .collect();
            assert_eq!(
                failed,
                [
                    ("p1", "not_found"),
                    ("p3", "offline"),
                    ("p5", "not_found"),
                    ("p7", "offline")
                ]
            );
            assert_eq!(got.pulls.len(), 4);
        }

        #[test]
        fn un_mismo_repo_en_dos_proyectos_se_pide_una_vez() {
            let http = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
            let twin = ProjectRepo {
                project: "hello-worktree".into(),
                repo: RepoId::new("Octo", "Hello").unwrap(),
            };
            let got = list(&http, &[hello(), twin], all());
            assert_eq!(
                (http.requests().len(), got.repos, got.pulls.len()),
                (1, 1, 2)
            );
            assert!(got.pulls.iter().all(|p| p.project == "hello-app"));
        }
    }

    mod errors {
        use super::*;

        fn failure_of(status: u16, body: &str) -> PullRequestList {
            let http = FakeGithubHttp::default()
                .on_get(&list_url("octo/hello", 1), 200, PULLS)
                .on_get(&list_url("octo/private", 1), status, body);
            list(&http, &[hello(), other()], all())
        }

        fn reason(list: &PullRequestList) -> Vec<(String, String, String)> {
            list.failures
                .iter()
                .map(|f| (f.project.clone(), f.repo.clone(), f.reason.clone()))
                .collect()
        }

        #[test]
        fn un_repo_que_falla_no_impide_los_demas() {
            let cases = [
                (404, "{}", "not_found"),
                (401, "", "unauthorized"),
                (
                    403,
                    r#"{"message":"API rate limit exceeded"}"#,
                    "rate_limited",
                ),
                (429, "", "rate_limited"),
                (502, "", "offline"),
                (
                    403,
                    r#"{"message":"Resource not accessible"}"#,
                    "GitHub respondió 403",
                ),
            ];
            for (status, body, expected) in cases {
                let got = failure_of(status, body);
                assert_eq!(got.pulls, vec![pr12(), pr7()], "{status}");
                assert_eq!(
                    reason(&got),
                    [(
                        "otro".to_string(),
                        "octo/private".to_string(),
                        expected.to_string()
                    )],
                    "{status}"
                );
            }
        }

        #[test]
        fn sin_red_es_offline() {
            let http = FakeGithubHttp::default();
            assert_eq!(reason(&list(&http, &[hello()], all()))[0].2, "offline");
        }

        #[test]
        fn json_malformado_es_un_fallo_del_repo() {
            let got = failure_of(200, "{ no es json");
            assert_eq!(reason(&got)[0].2, "respuesta de GitHub no válida");
        }

        #[test]
        fn un_fallo_en_la_segunda_pagina_descarta_el_repo_entero() {
            let http = FakeGithubHttp::default()
                .on_get(&list_url("octo/hello", 1), 200, &page_of(1, 100))
                .on_get(&list_url("octo/hello", 2), 500, "");
            let got = list(&http, &[hello()], all());
            assert!(got.pulls.is_empty());
            assert_eq!(reason(&got)[0].2, "offline");
        }

        #[test]
        fn el_token_no_aparece_en_la_salida_ni_en_los_registros() {
            let logs = super::super::super::account::capture::logs(|| {
                tracing::info!("inicio");
                let got = failure_of(401, &format!("Bad credentials {TOKEN}"));
                let json = serde_json::to_string(&got).unwrap();
                assert!(!json.contains(TOKEN), "{json}");
            });
            assert!(logs.contains("inicio"), "{logs}");
            assert!(!logs.contains(TOKEN), "{logs}");
        }
    }

    mod cache {
        use super::*;

        fn if_none_match(r: &super::super::super::http::Recorded) -> Option<&str> {
            r.headers
                .iter()
                .find(|(k, _)| *k == "If-None-Match")
                .map(|(_, v)| v.as_str())
        }

        #[test]
        fn una_lista_vencida_se_pide_condicional_y_un_304_la_renueva() {
            let cache = PullCache::default();
            let http = FakeGithubHttp::default().on_get_with_etag(
                &list_url("octo/hello", 1),
                200,
                PULLS,
                "\"v1\"",
            );
            let run = |at| open_pulls(&http, Some(TOKEN), &cache, &[hello()], all(), false, at);
            let first = run(NOW);
            let later = run(NOW + 6 * MINUTE);
            assert_eq!((later.pulls.clone(), later.stale), (first.pulls, false));
            let asked = http.requests();
            assert_eq!(asked.len(), 2);
            assert_eq!(if_none_match(&asked[0]), None);
            assert_eq!(if_none_match(&asked[1]), Some("\"v1\""));
            // El 304 renovó la copia: dentro del nuevo plazo no hay peticiones.
            run(NOW + 10 * MINUTE);
            assert_eq!(http.requests().len(), 2);
        }

        #[test]
        fn una_lista_de_varias_paginas_no_se_pide_condicional() {
            let cache = PullCache::default();
            let http = FakeGithubHttp::default()
                .on_get_with_etag(&list_url("octo/hello", 1), 200, &page_of(1, 100), "\"v1\"")
                .on_get(&list_url("octo/hello", 2), 200, &page_of(101, 3));
            let run = |at| open_pulls(&http, Some(TOKEN), &cache, &[hello()], all(), false, at);
            assert_eq!(run(NOW).pulls.len(), 103);
            assert_eq!(run(NOW + 6 * MINUTE).pulls.len(), 103);
            let asked = http.requests();
            assert_eq!(asked.len(), 4);
            assert!(asked.iter().all(|r| if_none_match(r).is_none()));
        }

        #[test]
        fn dentro_del_plazo_no_vuelve_a_pedir_y_al_vencer_si() {
            let cache = PullCache::default();
            let http = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
            let run = |now| open_pulls(&http, Some(TOKEN), &cache, &[hello()], all(), false, now);
            run(NOW);
            run(NOW + 5 * MINUTE - 1);
            assert_eq!(http.requests().len(), 1);
            run(NOW + 5 * MINUTE);
            assert_eq!(http.requests().len(), 2);
        }

        #[test]
        fn forzar_ignora_la_cache() {
            let cache = PullCache::default();
            let http = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
            open_pulls(&http, Some(TOKEN), &cache, &[hello()], all(), false, NOW);
            open_pulls(&http, Some(TOKEN), &cache, &[hello()], all(), true, NOW + 1);
            assert_eq!(http.requests().len(), 2);
        }

        #[test]
        fn cambiar_de_periodo_filtra_lo_cacheado_sin_pedir() {
            let cache = PullCache::default();
            let http = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
            open_pulls(&http, Some(TOKEN), &cache, &[hello()], all(), false, NOW);
            let got = open_pulls(
                &http,
                Some(TOKEN),
                &cache,
                &[hello()],
                (Some(DEC_11_NOON), None),
                false,
                NOW,
            );
            assert_eq!(got.pulls, vec![pr12()]);
            assert_eq!(http.requests().len(), 1);
        }

        #[test]
        fn sin_red_o_con_limite_sirve_lo_cacheado_marcado_stale() {
            for status in [None, Some(500), Some(429)] {
                let cache = PullCache::default();
                let ok = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
                open_pulls(&ok, Some(TOKEN), &cache, &[hello()], all(), false, NOW);
                let failing = match status {
                    None => FakeGithubHttp::default(),
                    Some(s) => FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), s, ""),
                };
                let got = open_pulls(
                    &failing,
                    Some(TOKEN),
                    &cache,
                    &[hello()],
                    all(),
                    true,
                    NOW + 1,
                );
                assert_eq!(
                    (got.pulls.len(), got.stale, got.failures.len()),
                    (2, true, 0),
                    "{status:?}"
                );
            }
        }

        #[test]
        fn vaciar_la_cache_obliga_a_pedir_de_nuevo() {
            let cache = PullCache::default();
            let http = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
            open_pulls(&http, Some(TOKEN), &cache, &[hello()], all(), false, NOW);
            cache.clear();
            open_pulls(
                &http,
                Some(TOKEN),
                &cache,
                &[hello()],
                all(),
                false,
                NOW + 1,
            );
            assert_eq!(http.requests().len(), 2);
        }

        #[test]
        fn un_404_no_usa_lo_cacheado() {
            let cache = PullCache::default();
            let ok = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 200, PULLS);
            open_pulls(&ok, Some(TOKEN), &cache, &[hello()], all(), false, NOW);
            let gone = FakeGithubHttp::default().on_get(&list_url("octo/hello", 1), 404, "");
            let got = open_pulls(&gone, Some(TOKEN), &cache, &[hello()], all(), true, NOW + 1);
            assert_eq!(
                (got.pulls.len(), got.stale, got.failures[0].reason.as_str()),
                (0, false, "not_found")
            );
        }
    }

    mod detail {
        use super::*;

        const BASE: &str = "https://api.github.com/repos/octo/hello";

        fn urls() -> [String; 4] {
            [
                format!("{BASE}/pulls/12"),
                format!("{BASE}/issues/12/comments?per_page=100&page=1"),
                format!("{BASE}/pulls/12/comments?per_page=100&page=1"),
                format!("{BASE}/pulls/12/files?per_page=100&page=1"),
            ]
        }

        fn complete() -> FakeGithubHttp {
            let [pull, issue, review, files] = urls();
            FakeGithubHttp::default()
                .on_get(&pull, 200, include_str!("fixtures/pull.json"))
                .on_get(&issue, 200, include_str!("fixtures/issue-comments.json"))
                .on_get(&review, 200, include_str!("fixtures/review-comments.json"))
                .on_get(&files, 200, include_str!("fixtures/pull-files.json"))
        }

        fn id() -> RepoId {
            RepoId::new("octo", "hello").unwrap()
        }

        fn get(http: &FakeGithubHttp) -> Result<PullRequestDetail, GithubError> {
            pull_detail(
                http,
                Some(TOKEN),
                &PullCache::default(),
                &id(),
                12,
                false,
                NOW,
            )
        }

        #[test]
        fn coincide_con_el_archivo_dorado() {
            let got = serde_json::to_value(get(&complete()).unwrap()).unwrap();
            let golden: serde_json::Value =
                serde_json::from_str(include_str!("fixtures/pull-detail.golden.json")).unwrap();
            assert_eq!(got, golden);
        }

        #[test]
        fn pide_pr_comentarios_revisiones_y_archivos() {
            let http = complete();
            get(&http).unwrap();
            // En paralelo: el orden de llegada no está fijado.
            let mut asked: Vec<String> = http.requests().into_iter().map(|r| r.url).collect();
            asked.sort();
            let mut expected = urls().to_vec();
            expected.sort();
            assert_eq!(asked, expected);
        }

        #[test]
        fn las_cuatro_descargas_del_detalle_van_en_paralelo() {
            let http = Concurrent::new(complete());
            pull_detail(
                &http,
                Some(TOKEN),
                &PullCache::default(),
                &id(),
                12,
                false,
                NOW,
            )
            .unwrap();
            assert_eq!(http.max_in_flight(), 4);
        }

        #[test]
        fn estado_fusionada_y_cerrada_y_descripcion_nula() {
            let [pull, ..] = urls();
            let base = include_str!("fixtures/pull.json");
            let merged = base
                .replace("\"merged\": false", "\"merged\": true")
                .replace("\"state\": \"open\"", "\"state\": \"closed\"");
            let closed = base.replace("\"state\": \"open\"", "\"state\": \"closed\"");
            let no_body = base.replace(
                "\"body\": \"## Qué\\n\\nAñade el **modo oscuro**.\"",
                "\"body\": null",
            );
            for (json, state, body) in [
                (merged, "merged", true),
                (closed, "closed", true),
                (no_body, "open", false),
            ] {
                let http = complete().on_get(&pull, 200, &json);
                let got = get(&http).unwrap();
                assert_eq!((got.state.as_str(), got.body.is_some()), (state, body));
            }
        }

        #[test]
        fn un_parche_enorme_se_recorta_y_se_marca() {
            let [.., files] = urls();
            let patch = "+x\n".repeat(10_000);
            let json = serde_json::json!([
                {"filename": "big.txt", "status": "modified", "additions": 10000, "deletions": 0, "patch": patch},
                {"filename": "limit.txt", "status": "modified", "additions": 1, "deletions": 0, "patch": "a".repeat(20_000)}
            ])
            .to_string();
            let got = get(&complete().on_get(&files, 200, &json)).unwrap();
            let big = &got.files[0];
            assert!(big.truncated);
            assert_eq!(big.patch.as_ref().unwrap().len(), 20_000);
            let limit = &got.files[1];
            assert!(!limit.truncated);
            assert_eq!(limit.patch.as_ref().unwrap().len(), 20_000);
        }

        #[test]
        fn el_recorte_respeta_los_caracteres_multibyte() {
            let [.., files] = urls();
            let json = serde_json::json!([
                {"filename": "ñ.txt", "status": "modified", "additions": 1, "deletions": 0, "patch": "ñ".repeat(10_001)}
            ])
            .to_string();
            let got = get(&complete().on_get(&files, 200, &json)).unwrap();
            assert_eq!(got.files[0].patch.as_ref().unwrap().len(), 20_000);
            assert!(got.files[0].truncated);
        }

        #[test]
        fn pagina_los_archivos_y_avisa_si_hay_mas_de_los_que_se_leen() {
            let file = |i: i64| {
                format!(
                    r#"{{"filename":"f{i}","status":"added","additions":1,"deletions":0,"patch":"+"}}"#
                )
            };
            let page = |from: i64, n: i64| {
                format!(
                    "[{}]",
                    (from..from + n).map(file).collect::<Vec<_>>().join(",")
                )
            };
            let files_url = |p: u32| format!("{BASE}/pulls/12/files?per_page=100&page={p}");
            let http = complete().on_get(&files_url(1), 200, &page(0, 100)).on_get(
                &files_url(2),
                200,
                &page(100, 3),
            );
            let got = get(&http).unwrap();
            assert_eq!((got.files.len(), got.files_truncated), (103, false));
            let mut full = complete();
            for p in 1..=31 {
                full = full.on_get(&files_url(p), 200, &page(p as i64 * 100, 100));
            }
            let got = get(&full).unwrap();
            assert_eq!((got.files.len(), got.files_truncated), (3000, true));
        }

        #[test]
        fn errores_de_la_pr() {
            let [pull, ..] = urls();
            for (status, body, expected) in [
                (404, "", GithubError::NotFound),
                (401, "", GithubError::Unauthorized),
                (429, "", GithubError::RateLimited),
                (500, "", GithubError::Offline),
            ] {
                let http = complete().on_get(&pull, status, body);
                assert_eq!(get(&http), Err(expected), "{status}");
            }
            assert_eq!(get(&FakeGithubHttp::default()), Err(GithubError::Offline));
        }

        #[test]
        fn un_fallo_de_los_comentarios_o_archivos_falla_el_detalle() {
            let [_, issue, _, files] = urls();
            assert_eq!(
                get(&complete().on_get(&issue, 403, "rate limit")),
                Err(GithubError::RateLimited)
            );
            assert_eq!(
                get(&complete().on_get(&files, 502, "")),
                Err(GithubError::Offline)
            );
        }

        #[test]
        fn se_cachea_y_sin_red_sirve_la_copia_marcada_stale() {
            let cache = PullCache::default();
            let first =
                pull_detail(&complete(), Some(TOKEN), &cache, &id(), 12, false, NOW).unwrap();
            let offline = FakeGithubHttp::default();
            let fresh = pull_detail(
                &offline,
                Some(TOKEN),
                &cache,
                &id(),
                12,
                false,
                NOW + 5 * MINUTE - 1,
            )
            .unwrap();
            assert_eq!(fresh, first);
            assert!(offline.requests().is_empty());
            let stale = pull_detail(
                &offline,
                Some(TOKEN),
                &cache,
                &id(),
                12,
                false,
                NOW + 5 * MINUTE,
            )
            .unwrap();
            assert!(stale.stale);
            assert_eq!(stale.fetched_at, NOW);
            let other = pull_detail(&offline, Some(TOKEN), &cache, &id(), 13, false, NOW);
            assert_eq!(other, Err(GithubError::Offline));
        }

        #[test]
        fn forzar_vuelve_a_pedir_el_detalle() {
            let cache = PullCache::default();
            let http = complete();
            pull_detail(&http, Some(TOKEN), &cache, &id(), 12, false, NOW).unwrap();
            pull_detail(&http, Some(TOKEN), &cache, &id(), 12, true, NOW + 1).unwrap();
            assert_eq!(http.requests().len(), 8);
        }

        #[test]
        fn la_cache_de_detalles_tiene_tope_y_descarta_antes_lo_vencido() {
            let mut http = FakeGithubHttp::default();
            for n in 1..=4 {
                http = http
                    .on_get(
                        &format!("{BASE}/pulls/{n}"),
                        200,
                        include_str!("fixtures/pull.json"),
                    )
                    .on_get(
                        &format!("{BASE}/issues/{n}/comments?per_page=100&page=1"),
                        200,
                        "[]",
                    )
                    .on_get(
                        &format!("{BASE}/pulls/{n}/comments?per_page=100&page=1"),
                        200,
                        "[]",
                    )
                    .on_get(
                        &format!("{BASE}/pulls/{n}/files?per_page=100&page=1"),
                        200,
                        "[]",
                    );
            }
            let cache = PullCache::with_capacity(2);
            let fetch = |n: i64, at: i64| {
                pull_detail(&http, Some(TOKEN), &cache, &id(), n, false, at).unwrap();
            };
            fetch(1, NOW - 10 * MINUTE); // vencido
            fetch(2, NOW);
            fetch(3, NOW + 1); // lleno: sale el vencido (1), no el reciente (2)
            let keys = |cache: &PullCache| {
                let mut k: Vec<String> = cache.detail().keys().cloned().collect();
                k.sort();
                k
            };
            assert_eq!(keys(&cache), ["octo/hello#2", "octo/hello#3"]);
            fetch(4, NOW + 2); // sin vencidos: sale el más antiguo (2)
            assert_eq!(keys(&cache), ["octo/hello#3", "octo/hello#4"]);
        }

        #[test]
        fn un_acierto_de_la_cache_comparte_el_detalle_guardado() {
            let cache = PullCache::default();
            pull_detail(&complete(), Some(TOKEN), &cache, &id(), 12, false, NOW).unwrap();
            let stored = cache.detail().get("octo/hello#12").cloned().unwrap();
            let again = pull_detail(
                &FakeGithubHttp::default(),
                Some(TOKEN),
                &cache,
                &id(),
                12,
                false,
                NOW + 1,
            )
            .unwrap();
            assert_eq!(again, *stored);
            // Solo la caché y esta copia: el acierto no guarda más clones.
            assert_eq!(Arc::strong_count(&stored), 2);
        }

        #[test]
        fn numero_no_positivo_no_hace_peticiones() {
            let http = complete();
            for n in [0, -1] {
                assert_eq!(
                    pull_detail(
                        &http,
                        Some(TOKEN),
                        &PullCache::default(),
                        &id(),
                        n,
                        false,
                        NOW
                    ),
                    Err(GithubError::NotFound)
                );
            }
            assert!(http.requests().is_empty());
        }
    }
}
