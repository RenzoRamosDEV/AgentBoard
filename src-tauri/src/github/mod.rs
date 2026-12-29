//! Cuenta de GitHub conectada: inicio de sesión, perfil y calendario de contribuciones.

pub mod account;
mod avatar;
pub(crate) mod cache;
mod calendar;
pub mod clock;
pub mod device;
pub(crate) mod http;
pub mod identity;
mod parse;
pub mod pulls;
pub mod remote;
pub mod secrets;

use cache::{CachedProfile, ProfileCache};
use http::{headers_for, GithubHttp, HttpResponse, NetError};
use parse::Failure;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContributionDay {
    /// `AAAA-MM-DD`.
    pub date: String,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubProfile {
    pub login: String,
    pub name: Option<String>,
    pub bio: Option<String>,
    pub public_repos: i64,
    pub followers: i64,
    pub days: Vec<ContributionDay>,
    pub total_last_year: i64,
    pub current_streak: i64,
    pub longest_streak: i64,
    /// Se mantiene en el contrato; el calendario de GraphQL es exacto y siempre vale `false`.
    pub approximate: bool,
    pub fetched_at: i64,
    /// Datos de la caché porque la última petición falló.
    pub stale: bool,
    /// `data:image/…;base64,…`; `None` si no se pudo descargar.
    pub avatar_data_url: Option<String>,
}

/// Error del perfil tal y como lo recibe la interfaz (`to_string()`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GithubError {
    Offline,
    NotFound,
    Unauthorized,
    RateLimited,
    Message(String),
}

impl std::fmt::Display for GithubError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            GithubError::Offline => "offline",
            GithubError::NotFound => "not_found",
            GithubError::Unauthorized => "unauthorized",
            GithubError::RateLimited => "rate_limited",
            GithubError::Message(message) => message,
        })
    }
}

const CACHE_TTL_MS: i64 = 3_600_000;
const USER_URL: &str = "https://api.github.com/user";
const GRAPHQL_URL: &str = "https://api.github.com/graphql";

/// Cuenta conectada: login de los ajustes y token del almacén de credenciales.
#[derive(Clone, PartialEq)]
pub struct Account {
    pub login: String,
    pub token: String,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account")
            .field("login", &self.login)
            .finish_non_exhaustive()
    }
}

/// `None` sin cuenta conectada. Con caché fresca del mismo login (y sin `force`) no hay red;
/// si la descarga falla por red, 5xx o límite, se sirve la caché antigua marcada `stale`.
pub fn profile(
    http: &dyn GithubHttp,
    cache: &dyn ProfileCache,
    account: Option<&Account>,
    force: bool,
    now: i64,
) -> Result<Option<GithubProfile>, GithubError> {
    let Some(account) = account else {
        return Ok(None);
    };
    let cached = cache
        .load()
        .filter(|c| c.login.eq_ignore_ascii_case(&account.login));
    if let Some(cached) = &cached {
        if !force && now - cached.fetched_at < CACHE_TTL_MS {
            return Ok(Some(cached.profile.clone()));
        }
    }
    match download(http, &account.token, now, cached.as_ref()) {
        Ok(Downloaded {
            profile,
            avatar_url,
            user_etag,
        }) => {
            let entry = CachedProfile {
                login: profile.login.clone(),
                fetched_at: now,
                profile: profile.clone(),
                avatar_url,
                user_etag,
            };
            if cache.save(&entry).is_err() {
                tracing::warn!("no se pudo guardar la caché del perfil de GitHub");
            }
            Ok(Some(profile))
        }
        Err(failure) => match cached {
            Some(cached) if failure.is_retryable() => Ok(Some(GithubProfile {
                stale: true,
                ..cached.profile
            })),
            _ => Err(failure.into()),
        },
    }
}

impl From<Failure> for GithubError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Transient => GithubError::Offline,
            Failure::NotFound => GithubError::NotFound,
            Failure::Unauthorized => GithubError::Unauthorized,
            Failure::RateLimited => GithubError::RateLimited,
            Failure::Message(message) => GithubError::Message(message),
        }
    }
}

/// `f` sobre cada elemento con hasta `max` hilos; los resultados salen en el orden de `items`.
pub(crate) fn parallel_map<T: Sync, R: Send>(
    items: &[T],
    max: usize,
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<R>>> = items.iter().map(|_| Mutex::new(None)).collect();
    let work = || loop {
        let i = next.fetch_add(1, Ordering::SeqCst);
        let Some(item) = items.get(i) else {
            break;
        };
        let result = f(item);
        *slots[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
    };
    std::thread::scope(|s| {
        for _ in 1..max.clamp(1, items.len().max(1)) {
            s.spawn(work);
        }
        work();
    });
    slots
        .into_iter()
        .filter_map(|slot| slot.into_inner().unwrap_or_else(|e| e.into_inner()))
        .collect()
}

/// Respuesta a un GET que puede ser condicional.
pub(super) enum Conditional {
    /// 304: la copia con el `ETag` enviado sigue valiendo.
    NotModified,
    Fresh {
        body: String,
        etag: Option<String>,
    },
}

/// GET con `If-None-Match: etag` si hay `etag`. Los 304 no gastan cuota de la API.
pub(super) fn conditional_get(
    http: &dyn GithubHttp,
    token: Option<&str>,
    url: &str,
    etag: Option<&str>,
) -> Result<Conditional, Failure> {
    let mut headers = headers_for(url, token);
    if let Some(etag) = etag {
        headers.push(("If-None-Match", etag.to_string()));
    }
    let response = http
        .get(url, &headers)
        .map_err(|NetError| Failure::Transient)?;
    if response.status == 304 && etag.is_some() {
        return Ok(Conditional::NotModified);
    }
    parse::classify(response.status, &response.body)?;
    Ok(Conditional::Fresh {
        body: response.body,
        etag: response.etag,
    })
}

pub(super) fn checked(response: Result<HttpResponse, NetError>) -> Result<String, Failure> {
    let response = response.map_err(|NetError| Failure::Transient)?;
    parse::classify(response.status, &response.body)?;
    Ok(response.body)
}

/// Perfil descargado con lo que se guarda en la caché para la próxima vez.
struct Downloaded {
    profile: GithubProfile,
    /// URL de la que salió el avatar (ver `CachedProfile::avatar_url`).
    avatar_url: Option<String>,
    /// `ETag` de `/user` (ver `CachedProfile::user_etag`).
    user_etag: Option<String>,
}

/// Perfil de `/user` y calendario de GraphQL, pedidos a la vez. `/user` es condicional con el
/// `ETag` de la caché: con un 304 se reutilizan sus datos. Si el avatar no cambió de URL, se
/// reutiliza el de `previous` sin descargarlo.
fn download(
    http: &dyn GithubHttp,
    token: &str,
    now: i64,
    previous: Option<&CachedProfile>,
) -> Result<Downloaded, Failure> {
    let sent_etag = previous.and_then(|p| p.user_etag.as_deref());
    let (user, graphql) = std::thread::scope(|s| {
        let graphql = s.spawn(|| {
            checked(http.post_json(
                GRAPHQL_URL,
                &headers_for(GRAPHQL_URL, Some(token)),
                &parse::graphql_body(),
            ))
        });
        let user = conditional_get(http, Some(token), USER_URL, sent_etag);
        (user, graphql.join().unwrap_or(Err(Failure::Transient)))
    });
    // Los errores, en el mismo orden que en serie: primero el perfil y luego el calendario.
    let (rest, user_etag) = match (user?, previous) {
        (Conditional::NotModified, Some(p)) => (
            parse::User {
                login: p.profile.login.clone(),
                name: p.profile.name.clone(),
                bio: p.profile.bio.clone(),
                public_repos: p.profile.public_repos,
                followers: p.profile.followers,
                avatar_url: p.avatar_url.clone(),
            },
            p.user_etag.clone(),
        ),
        (Conditional::NotModified, None) => return Err(Failure::Transient),
        (Conditional::Fresh { body, etag }, _) => (parse::parse_user(&body)?, etag),
    };
    let previous_avatar = previous.and_then(|p| p.profile.avatar_data_url.as_deref());
    let unchanged = previous
        .filter(|p| p.avatar_url.is_some() && p.avatar_url == rest.avatar_url)
        .and(previous_avatar);
    // La URL solo se guarda si el avatar salió de ella: si se conserva el anterior porque la
    // descarga falló, la próxima vez se vuelve a intentar.
    let (avatar_data_url, avatar_source) = match (unchanged, rest.avatar_url.as_deref()) {
        (Some(data), _) => (Some(data.to_owned()), rest.avatar_url.clone()),
        (None, None) => (None, None),
        (None, Some(url)) => match download_avatar(http, url) {
            Some(data) => (Some(data), rest.avatar_url.clone()),
            None => (previous_avatar.map(str::to_owned), None),
        },
    };
    let days = calendar::normalize(parse::parse_graphql(&graphql?)?);
    let (current_streak, longest_streak) = calendar::streaks(&days);
    let profile = GithubProfile {
        login: rest.login,
        name: rest.name,
        bio: rest.bio,
        public_repos: rest.public_repos,
        followers: rest.followers,
        total_last_year: calendar::total_last_year(&days),
        days,
        current_streak,
        longest_streak,
        approximate: false,
        fetched_at: now,
        stale: false,
        avatar_data_url,
    };
    // El ETag solo se guarda con el avatar resuelto: tras un 304 la URL del avatar sale de la
    // caché, y si su descarga falló hay que volver a pedir `/user` entero para reintentarla.
    let settled = avatar_source == rest.avatar_url;
    Ok(Downloaded {
        profile,
        avatar_url: avatar_source,
        user_etag: user_etag.filter(|_| settled),
    })
}

/// Sin token aunque lo haya: el host de avatares no es la API.
fn download_avatar(http: &dyn GithubHttp, avatar_url: &str) -> Option<String> {
    let url = avatar::avatar_request_url(avatar_url)?;
    let response = http.get_bytes(&url, &headers_for(&url, None)).ok()?;
    avatar::to_data_url(
        response.status,
        response.content_type.as_deref(),
        &response.body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_perfil_respeta_el_contrato() {
        let json = serde_json::to_value(GithubProfile {
            login: "octocat".into(),
            name: None,
            bio: Some("hola".into()),
            public_repos: 8,
            followers: 3,
            days: vec![ContributionDay {
                date: "2026-12-12".into(),
                count: 4,
            }],
            total_last_year: 4,
            current_streak: 1,
            longest_streak: 2,
            approximate: false,
            fetched_at: 99,
            stale: true,
            avatar_data_url: Some("data:image/png;base64,Zm9v".into()),
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "login": "octocat", "name": null, "bio": "hola", "publicRepos": 8, "followers": 3,
                "days": [{"date": "2026-12-12", "count": 4}], "totalLastYear": 4,
                "currentStreak": 1, "longestStreak": 2, "approximate": false,
                "fetchedAt": 99, "stale": true,
                "avatarDataUrl": "data:image/png;base64,Zm9v"
            })
        );
    }
}

#[cfg(test)]
mod profile_tests {
    use super::cache::{CachedProfile, DiskCache, MemoryCache, ProfileCache};
    use super::http::{Concurrent, FakeGithubHttp, Recorded};
    use super::*;

    const NOW: i64 = 1_765_000_000_000;
    const HOUR: i64 = 3_600_000;
    const USER_URL: &str = "https://api.github.com/user";
    const GRAPHQL_URL: &str = "https://api.github.com/graphql";
    const AVATAR_URL: &str = "https://avatars.githubusercontent.com/u/1?v=4&s=96";
    /// `avatar_url` de `user.json`.
    const AVATAR_SOURCE: &str = "https://avatars.githubusercontent.com/u/1?v=4";
    const USER_JSON: &str = include_str!("fixtures/user.json");
    const GRAPHQL: &str = include_str!("fixtures/graphql-calendar.json");
    const VIEWER_BODY: &str = r#"{"query":"query{viewer{contributionsCollection{contributionCalendar{totalContributions weeks{contributionDays{date contributionCount}}}}}}"}"#;

    fn day(date: &str, count: i64) -> ContributionDay {
        ContributionDay {
            date: date.into(),
            count,
        }
    }

    fn account() -> Account {
        Account {
            login: "octocat".into(),
            token: "gho_x".into(),
        }
    }

    fn run(
        http: &FakeGithubHttp,
        cache: &dyn ProfileCache,
        force: bool,
    ) -> Result<Option<GithubProfile>, GithubError> {
        profile(http, cache, Some(&account()), force, NOW)
    }

    /// Perfil que sale de `user.json` y `graphql-calendar.json`.
    fn expected(fetched_at: i64) -> GithubProfile {
        GithubProfile {
            login: "octocat".into(),
            name: Some("The Octocat".into()),
            bio: Some("Ejemplo".into()),
            public_repos: 8,
            followers: 3,
            days: vec![
                day("2026-11-29", 0),
                day("2026-11-30", 2),
                day("2026-12-03", 12),
                day("2026-12-04", 0),
            ],
            total_last_year: 14,
            current_streak: 1,
            longest_streak: 1,
            approximate: false,
            fetched_at,
            stale: false,
            avatar_data_url: Some("data:image/png;base64,Zm9v".into()),
        }
    }

    fn connected() -> FakeGithubHttp {
        FakeGithubHttp::default()
            .on_get(USER_URL, 200, USER_JSON)
            .on_get_bytes(AVATAR_URL, 200, Some("image/png"), b"foo")
            .on_post(GRAPHQL_URL, 200, GRAPHQL)
    }

    fn cache_with(login: &str, fetched_at: i64) -> MemoryCache {
        let cache = MemoryCache::default();
        let mut profile = expected(fetched_at);
        profile.login = login.into();
        profile.bio = Some("de la caché".into());
        cache
            .save(&CachedProfile {
                login: login.into(),
                fetched_at,
                profile,
                avatar_url: None,
                user_etag: None,
            })
            .unwrap();
        cache
    }

    fn urls(http: &FakeGithubHttp) -> Vec<(&'static str, String)> {
        http.requests()
            .into_iter()
            .map(|r| (r.method, r.url))
            .collect()
    }

    fn has_authorization(request: &Recorded) -> bool {
        request.headers.iter().any(|(k, _)| *k == "Authorization")
    }

    #[test]
    fn el_debug_de_la_cuenta_oculta_el_token() {
        let debug = format!("{:?}", account());
        assert!(debug.contains("octocat"), "{debug}");
        assert!(!debug.contains("gho_x"), "{debug}");
    }

    mod orchestration {
        use super::*;

        #[test]
        fn sin_cuenta_no_hay_perfil_ni_peticiones_ni_cache() {
            let http = connected();
            let result = profile(&http, &cache_with("octocat", NOW), None, false, NOW);
            assert_eq!(result, Ok(None));
            assert!(http.requests().is_empty());
        }

        #[test]
        fn con_cuenta_pide_el_usuario_autenticado_y_el_calendario_de_viewer() {
            let http = connected();
            let cache = MemoryCache::default();
            assert_eq!(run(&http, &cache, false), Ok(Some(expected(NOW))));
            // El calendario va en paralelo con el perfil: se ordenan por URL.
            let mut requests = http.requests();
            requests.sort_by(|a, b| a.url.cmp(&b.url));
            let asked: Vec<(&str, &str)> = requests
                .iter()
                .map(|r| (r.method, r.url.as_str()))
                .collect();
            assert_eq!(
                asked,
                [
                    ("POST", GRAPHQL_URL),
                    ("GET", USER_URL),
                    ("GET", AVATAR_URL)
                ]
            );
            let with_authorization: Vec<bool> = requests.iter().map(has_authorization).collect();
            assert_eq!(with_authorization, [true, true, false]);
            assert!(requests[1]
                .headers
                .contains(&("Authorization", "Bearer gho_x".to_string())));
            assert_eq!(
                requests[2].headers,
                [("User-Agent", "AgentBoard".to_string())]
            );
            assert_eq!(requests[0].body.as_deref(), Some(VIEWER_BODY));
            assert!(requests.iter().all(|r| !r.url.contains("octocat")));
            assert!(requests
                .iter()
                .all(|r| !r.url.starts_with("https://github.com/users/")));
            assert_eq!(
                cache.load(),
                Some(CachedProfile {
                    login: "octocat".into(),
                    fetched_at: NOW,
                    profile: expected(NOW),
                    avatar_url: Some(AVATAR_SOURCE.into()),
                    user_etag: None,
                })
            );
        }

        #[test]
        fn perfil_inexistente_es_no_encontrado_aunque_el_calendario_responda() {
            let http = FakeGithubHttp::default()
                .on_get(USER_URL, 404, "{}")
                .on_post(GRAPHQL_URL, 200, GRAPHQL);
            assert_eq!(
                run(&http, &MemoryCache::default(), false),
                Err(GithubError::NotFound)
            );
            // El calendario se pide a la vez que el perfil; el avatar ya no.
            assert!(http.requests().iter().all(|r| r.url != AVATAR_URL));
        }

        #[test]
        fn el_perfil_y_el_calendario_se_piden_a_la_vez() {
            let http = Concurrent::new(connected());
            profile(&http, &MemoryCache::default(), Some(&account()), false, NOW).unwrap();
            assert_eq!(http.max_in_flight(), 2);
        }

        #[test]
        fn los_errores_se_muestran_con_su_codigo() {
            assert_eq!(GithubError::Offline.to_string(), "offline");
            assert_eq!(GithubError::NotFound.to_string(), "not_found");
            assert_eq!(GithubError::Unauthorized.to_string(), "unauthorized");
            assert_eq!(GithubError::RateLimited.to_string(), "rate_limited");
            assert_eq!(GithubError::Message("hola".into()).to_string(), "hola");
        }
    }

    mod avatar_download {
        use super::*;

        #[test]
        fn un_avatar_demasiado_grande_conserva_el_anterior() {
            let cache = cache_with("octocat", NOW - HOUR);
            let http = with_avatar(200, Some("image/png"), &vec![0; 262_145]);
            assert_eq!(run(&http, &cache, true), Ok(Some(expected(NOW))));
            assert_eq!(cache.load().unwrap().profile, expected(NOW));
        }

        fn avatar_of(http: &FakeGithubHttp) -> GithubProfile {
            run(http, &MemoryCache::default(), true).unwrap().unwrap()
        }

        fn with_avatar(status: u16, content_type: Option<&str>, bytes: &[u8]) -> FakeGithubHttp {
            FakeGithubHttp::default()
                .on_get(USER_URL, 200, USER_JSON)
                .on_get_bytes(AVATAR_URL, status, content_type, bytes)
                .on_post(GRAPHQL_URL, 200, GRAPHQL)
        }

        #[test]
        fn un_avatar_que_falla_deja_el_perfil_sin_avatar() {
            let failures = [
                with_avatar(404, Some("image/png"), b"foo"),
                with_avatar(200, Some("text/html"), b"<html>"),
                with_avatar(200, Some("image/png"), &vec![0; 262_145]),
                FakeGithubHttp::default()
                    .on_get(USER_URL, 200, USER_JSON)
                    .on_post(GRAPHQL_URL, 200, GRAPHQL),
            ];
            for http in failures {
                assert_eq!(
                    avatar_of(&http),
                    GithubProfile {
                        avatar_data_url: None,
                        ..expected(NOW)
                    }
                );
            }
        }

        #[test]
        fn un_avatar_de_otro_host_no_se_pide() {
            let user = USER_JSON.replace(
                "https://avatars.githubusercontent.com/u/1?v=4",
                "https://evil.test/a.png",
            );
            let http = FakeGithubHttp::default()
                .on_get(USER_URL, 200, &user)
                .on_post(GRAPHQL_URL, 200, GRAPHQL);
            assert_eq!(avatar_of(&http).avatar_data_url, None);
            let mut asked = urls(&http);
            asked.sort();
            assert_eq!(
                asked,
                [
                    ("GET", USER_URL.to_string()),
                    ("POST", GRAPHQL_URL.to_string())
                ]
            );
        }

        /// Caché antigua con el avatar descargado de `source`.
        fn cache_with_avatar(source: Option<&str>) -> MemoryCache {
            let cache = MemoryCache::default();
            let mut profile = expected(NOW - 2 * HOUR);
            profile.avatar_data_url = Some("data:image/png;base64,YW50ZXJpb3I=".into());
            cache
                .save(&CachedProfile {
                    login: "octocat".into(),
                    fetched_at: NOW - 2 * HOUR,
                    profile,
                    avatar_url: source.map(str::to_string),
                    user_etag: None,
                })
                .unwrap();
            cache
        }

        #[test]
        fn un_avatar_con_la_misma_url_no_se_vuelve_a_descargar() {
            let http = connected();
            let cache = cache_with_avatar(Some(AVATAR_SOURCE));
            let got = run(&http, &cache, false).unwrap().unwrap();
            assert_eq!(
                got.avatar_data_url.as_deref(),
                Some("data:image/png;base64,YW50ZXJpb3I=")
            );
            assert!(http.requests().iter().all(|r| r.url != AVATAR_URL));
            assert_eq!(
                cache.load().unwrap().avatar_url.as_deref(),
                Some(AVATAR_SOURCE)
            );
        }

        #[test]
        fn un_avatar_con_otra_url_o_sin_url_guardada_se_descarga() {
            for source in [Some("https://avatars.githubusercontent.com/u/1?v=3"), None] {
                let http = connected();
                let cache = cache_with_avatar(source);
                assert_eq!(run(&http, &cache, false), Ok(Some(expected(NOW))));
                assert!(http.requests().iter().any(|r| r.url == AVATAR_URL));
                assert_eq!(
                    cache.load().unwrap().avatar_url.as_deref(),
                    Some(AVATAR_SOURCE)
                );
            }
        }

        #[test]
        fn si_el_avatar_nuevo_falla_no_se_guarda_su_url() {
            let http = with_avatar(404, Some("image/png"), b"");
            let cache = cache_with_avatar(Some("https://avatars.githubusercontent.com/u/1?v=3"));
            let got = run(&http, &cache, false).unwrap().unwrap();
            assert_eq!(
                got.avatar_data_url.as_deref(),
                Some("data:image/png;base64,YW50ZXJpb3I=")
            );
            assert_eq!(cache.load().unwrap().avatar_url, None);
        }

        fn if_none_match(r: &Recorded) -> Option<&str> {
            r.headers
                .iter()
                .find(|(k, _)| *k == "If-None-Match")
                .map(|(_, v)| v.as_str())
        }

        fn connected_with_etag() -> FakeGithubHttp {
            FakeGithubHttp::default()
                .on_get_with_etag(USER_URL, 200, USER_JSON, "\"u1\"")
                .on_get_bytes(AVATAR_URL, 200, Some("image/png"), b"foo")
                .on_post(GRAPHQL_URL, 200, GRAPHQL)
        }

        #[test]
        fn un_perfil_sin_cambios_responde_304_y_reutiliza_sus_datos() {
            let http = connected_with_etag();
            let cache = MemoryCache::default();
            run(&http, &cache, false).unwrap();
            assert_eq!(cache.load().unwrap().user_etag.as_deref(), Some("\"u1\""));
            let later = profile(&http, &cache, Some(&account()), true, NOW + 1)
                .unwrap()
                .unwrap();
            assert_eq!(later, expected(NOW + 1));
            let users: Vec<Recorded> = http
                .requests()
                .into_iter()
                .filter(|r| r.url == USER_URL)
                .collect();
            assert_eq!(users.len(), 2);
            assert_eq!(if_none_match(&users[0]), None);
            assert_eq!(if_none_match(&users[1]), Some("\"u1\""));
            // El avatar no se volvió a descargar.
            let avatars = http
                .requests()
                .iter()
                .filter(|r| r.url == AVATAR_URL)
                .count();
            assert_eq!(avatars, 1);
            let stored = cache.load().unwrap();
            assert_eq!(
                (stored.fetched_at, stored.user_etag.as_deref()),
                (NOW + 1, Some("\"u1\""))
            );
        }

        #[test]
        fn si_el_avatar_falla_no_se_guarda_el_etag_del_perfil() {
            let http = FakeGithubHttp::default()
                .on_get_with_etag(USER_URL, 200, USER_JSON, "\"u1\"")
                .on_get_bytes(AVATAR_URL, 404, Some("image/png"), b"")
                .on_post(GRAPHQL_URL, 200, GRAPHQL);
            let cache = MemoryCache::default();
            run(&http, &cache, false).unwrap();
            assert_eq!(cache.load().unwrap().user_etag, None);
        }

        #[test]
        fn una_cache_sin_url_del_avatar_se_sigue_leyendo() {
            let mut json = serde_json::to_value(CachedProfile {
                login: "octocat".into(),
                fetched_at: NOW,
                profile: expected(NOW),
                avatar_url: None,
                user_etag: None,
            })
            .unwrap();
            json.as_object_mut().unwrap().remove("avatarUrl");
            json.as_object_mut().unwrap().remove("userEtag");
            let back: CachedProfile = serde_json::from_value(json).unwrap();
            assert_eq!((back.avatar_url, back.user_etag), (None, None));
            assert_eq!(back.profile, expected(NOW));
        }

        #[test]
        fn sin_avatar_url_no_se_pide_avatar() {
            let user =
                r#"{"login":"octocat","name":null,"bio":null,"public_repos":0,"followers":0}"#;
            let http = FakeGithubHttp::default()
                .on_get(USER_URL, 200, user)
                .on_post(GRAPHQL_URL, 200, GRAPHQL);
            assert_eq!(avatar_of(&http).avatar_data_url, None);
            assert_eq!(http.requests().len(), 2);
        }

        #[test]
        fn el_avatar_se_guarda_en_la_cache_y_vuelve_sin_red() {
            let cache = MemoryCache::default();
            run(&connected(), &cache, false).unwrap();
            let offline = FakeGithubHttp::default();
            let cached = profile(&offline, &cache, Some(&account()), false, NOW + 1)
                .unwrap()
                .unwrap();
            assert_eq!(
                cached.avatar_data_url.as_deref(),
                Some("data:image/png;base64,Zm9v")
            );
            assert!(offline.requests().is_empty());
        }
    }

    mod cache_policy {
        use super::*;

        #[test]
        fn una_cache_fresca_se_devuelve_sin_peticiones() {
            let http = connected();
            let cache = cache_with("octocat", NOW - (HOUR - 1));
            let result = run(&http, &cache, false).unwrap().unwrap();
            assert_eq!(result.bio.as_deref(), Some("de la caché"));
            assert_eq!((result.fetched_at, result.stale), (NOW - (HOUR - 1), false));
            assert!(http.requests().is_empty());
        }

        #[test]
        fn una_cache_de_una_hora_se_renueva() {
            let http = connected();
            let cache = cache_with("octocat", NOW - HOUR);
            assert_eq!(run(&http, &cache, false), Ok(Some(expected(NOW))));
            assert_eq!(cache.load().unwrap().fetched_at, NOW);
        }

        #[test]
        fn forzar_ignora_la_cache_fresca() {
            let http = connected();
            let cache = cache_with("octocat", NOW - 1);
            assert_eq!(run(&http, &cache, true), Ok(Some(expected(NOW))));
            assert_eq!(http.requests().len(), 3);
        }

        #[test]
        fn la_cache_no_distingue_mayusculas_del_login() {
            let http = connected();
            let cache = cache_with("OctoCat", NOW - 1);
            let result = run(&http, &cache, false).unwrap().unwrap();
            assert_eq!(result.login, "OctoCat");
            assert!(http.requests().is_empty());
        }

        #[test]
        fn la_cache_de_otro_usuario_se_ignora_y_se_sustituye() {
            let http = connected();
            let cache = cache_with("hubot", NOW - 1);
            assert_eq!(run(&http, &cache, false), Ok(Some(expected(NOW))));
            assert_eq!(cache.load().unwrap().login, "octocat");
        }

        fn stale_from_cache(http: FakeGithubHttp) {
            let cache = cache_with("octocat", NOW - 2 * HOUR);
            let result = run(&http, &cache, false).unwrap().unwrap();
            assert_eq!(result.bio.as_deref(), Some("de la caché"));
            assert_eq!((result.fetched_at, result.stale), (NOW - 2 * HOUR, true));
            assert_eq!(cache.load().unwrap().fetched_at, NOW - 2 * HOUR);
        }

        #[test]
        fn sin_red_5xx_o_limite_se_sirve_la_cache_antigua() {
            stale_from_cache(FakeGithubHttp::default());
            stale_from_cache(FakeGithubHttp::default().on_get(USER_URL, 500, ""));
            stale_from_cache(FakeGithubHttp::default().on_get(USER_URL, 429, ""));
        }

        #[test]
        fn un_fallo_del_calendario_tras_el_perfil_tambien_usa_la_cache() {
            stale_from_cache(FakeGithubHttp::default().on_get(USER_URL, 200, USER_JSON));
            stale_from_cache(
                FakeGithubHttp::default()
                    .on_get(USER_URL, 200, USER_JSON)
                    .on_post(GRAPHQL_URL, 503, ""),
            );
        }

        #[test]
        fn sin_cache_los_fallos_transitorios_son_offline_o_limite() {
            let cache = MemoryCache::default();
            assert_eq!(
                run(&FakeGithubHttp::default(), &cache, false),
                Err(GithubError::Offline)
            );
            let server_error = FakeGithubHttp::default().on_get(USER_URL, 500, "");
            assert_eq!(run(&server_error, &cache, false), Err(GithubError::Offline));
            let limited = FakeGithubHttp::default().on_get(
                USER_URL,
                403,
                r#"{"message":"API rate limit exceeded for 1.2.3.4."}"#,
            );
            assert_eq!(run(&limited, &cache, false), Err(GithubError::RateLimited));
        }

        #[test]
        fn no_encontrado_y_no_autorizado_no_usan_la_cache() {
            let old = || cache_with("octocat", NOW - 2 * HOUR);
            let not_found = FakeGithubHttp::default().on_get(USER_URL, 404, "");
            assert_eq!(run(&not_found, &old(), false), Err(GithubError::NotFound));
            let unauthorized = FakeGithubHttp::default().on_get(USER_URL, 401, "");
            assert_eq!(
                run(&unauthorized, &old(), false),
                Err(GithubError::Unauthorized)
            );
            let graphql_401 = FakeGithubHttp::default()
                .on_get(USER_URL, 200, USER_JSON)
                .on_post(GRAPHQL_URL, 401, "");
            assert_eq!(
                run(&graphql_401, &old(), false),
                Err(GithubError::Unauthorized)
            );
            let graphql_404 = FakeGithubHttp::default()
                .on_get(USER_URL, 200, USER_JSON)
                .on_post(
                    GRAPHQL_URL,
                    200,
                    include_str!("fixtures/graphql-not-found.json"),
                );
            assert_eq!(run(&graphql_404, &old(), false), Err(GithubError::NotFound));
        }

        #[test]
        fn un_estado_inesperado_no_usa_la_cache() {
            let http = FakeGithubHttp::default().on_get(USER_URL, 302, "");
            assert_eq!(
                run(&http, &cache_with("octocat", NOW - 2 * HOUR), false),
                Err(GithubError::Message("GitHub respondió 302".into()))
            );
        }
    }

    mod privacy {
        use super::*;

        fn scenarios() -> Vec<FakeGithubHttp> {
            vec![
                connected(),
                FakeGithubHttp::default(),
                FakeGithubHttp::default().on_get(USER_URL, 401, "Bad credentials gho_x"),
                FakeGithubHttp::default()
                    .on_get(USER_URL, 200, USER_JSON)
                    .on_post(GRAPHQL_URL, 418, "gho_x"),
            ]
        }

        #[test]
        fn el_token_no_llega_a_la_cache_ni_a_los_errores() {
            let dir = tempfile::tempdir().unwrap();
            let cache = DiskCache::new(dir.path());
            for http in scenarios() {
                if let Err(e) = run(&http, &cache, true) {
                    assert!(!e.to_string().contains("gho_x"), "{e}");
                    assert!(!format!("{e:?}").contains("gho_x"), "{e:?}");
                }
            }
            let file = std::fs::read_to_string(dir.path().join("github-cache.json")).unwrap();
            assert!(!file.contains("gho_x"));
        }

        #[test]
        fn el_token_no_llega_a_los_registros() {
            let logs = super::super::account::capture::logs(|| {
                tracing::info!("inicio de la captura");
                for http in scenarios() {
                    let _ = run(&http, &MemoryCache::default(), true);
                }
            });
            assert!(logs.contains("inicio de la captura"), "{logs}");
            assert!(!logs.contains("gho_x"), "{logs}");
        }
    }
}
