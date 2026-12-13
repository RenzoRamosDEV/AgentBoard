//! Perfil y calendario de contribuciones de GitHub del usuario configurado en los ajustes.

pub mod account;
mod avatar;
pub(crate) mod cache;
mod calendar;
pub mod clock;
pub mod device;
pub(crate) mod http;
pub mod identity;
mod parse;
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
    /// Calendario reconstruido a partir de `data-level` sin token: cifras aproximadas.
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
const GRAPHQL_URL: &str = "https://api.github.com/graphql";

/// `None` sin usuario configurado. Con caché fresca del mismo login (y sin `force`) no hay red;
/// si la descarga falla por red, 5xx o límite, se sirve la caché antigua marcada `stale`.
pub fn profile(
    http: &dyn GithubHttp,
    cache: &dyn ProfileCache,
    user: Option<&str>,
    token: Option<&str>,
    force: bool,
    now: i64,
) -> Result<Option<GithubProfile>, GithubError> {
    let Some(user) = user else {
        return Ok(None);
    };
    if !crate::settings::is_github_login(user) {
        return Err(GithubError::Message("usuario de GitHub no válido".into()));
    }
    let cached = cache.load().filter(|c| c.login.eq_ignore_ascii_case(user));
    if let Some(cached) = &cached {
        if !force && now - cached.fetched_at < CACHE_TTL_MS {
            return Ok(Some(cached.profile.clone()));
        }
    }
    match download(http, user, token, now) {
        Ok(profile) => {
            let entry = CachedProfile {
                login: profile.login.clone(),
                fetched_at: now,
                profile: profile.clone(),
            };
            if cache.save(&entry).is_err() {
                tracing::warn!("no se pudo guardar la caché del perfil de GitHub");
            }
            Ok(Some(profile))
        }
        Err(failure) => {
            let retryable = matches!(failure, Failure::Transient | Failure::RateLimited);
            match cached {
                Some(cached) if retryable => Ok(Some(GithubProfile {
                    stale: true,
                    ..cached.profile
                })),
                _ => Err(failure.into()),
            }
        }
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

fn checked(response: Result<HttpResponse, NetError>) -> Result<String, Failure> {
    let response = response.map_err(|NetError| Failure::Transient)?;
    parse::classify(response.status, &response.body)?;
    Ok(response.body)
}

fn download(
    http: &dyn GithubHttp,
    user: &str,
    token: Option<&str>,
    now: i64,
) -> Result<GithubProfile, Failure> {
    let user_url = format!("https://api.github.com/users/{user}");
    let rest = parse::parse_user(&checked(
        http.get(&user_url, &headers_for(&user_url, token)),
    )?)?;
    let avatar_data_url = rest
        .avatar_url
        .as_deref()
        .and_then(|url| download_avatar(http, url));
    let calendar = match token {
        Some(_) => parse::Calendar {
            days: parse::parse_graphql(&checked(http.post_json(
                GRAPHQL_URL,
                &headers_for(GRAPHQL_URL, token),
                &parse::graphql_body(user),
            ))?)?,
            approximate: false,
        },
        None => {
            let url = format!("https://github.com/users/{user}/contributions");
            parse::parse_contributions(&checked(http.get(&url, &headers_for(&url, token)))?)?
        }
    };
    let days = calendar::normalize(calendar.days);
    let (current_streak, longest_streak) = calendar::streaks(&days);
    Ok(GithubProfile {
        login: rest.login,
        name: rest.name,
        bio: rest.bio,
        public_repos: rest.public_repos,
        followers: rest.followers,
        total_last_year: calendar::total_last_year(&days),
        days,
        current_streak,
        longest_streak,
        approximate: calendar.approximate,
        fetched_at: now,
        stale: false,
        avatar_data_url,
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
    use super::http::{FakeGithubHttp, Recorded};
    use super::*;

    const NOW: i64 = 1_765_000_000_000;
    const HOUR: i64 = 3_600_000;
    const USER_URL: &str = "https://api.github.com/users/octocat";
    const HTML_URL: &str = "https://github.com/users/octocat/contributions";
    const GRAPHQL_URL: &str = "https://api.github.com/graphql";
    const AVATAR_URL: &str = "https://avatars.githubusercontent.com/u/1?v=4&s=96";
    const USER_JSON: &str = include_str!("fixtures/user.json");
    const HTML: &str = include_str!("fixtures/contributions-exact.html");
    const GRAPHQL: &str = include_str!("fixtures/graphql-calendar.json");

    fn day(date: &str, count: i64) -> ContributionDay {
        ContributionDay {
            date: date.into(),
            count,
        }
    }

    /// Perfil que sale de `user.json` y `contributions-exact.html`.
    fn expected_without_token(fetched_at: i64) -> GithubProfile {
        GithubProfile {
            login: "octocat".into(),
            name: Some("The Octocat".into()),
            bio: Some("Ejemplo".into()),
            public_repos: 8,
            followers: 3,
            days: vec![day("2026-12-03", 12), day("2026-12-04", 0)],
            total_last_year: 12,
            current_streak: 1,
            longest_streak: 1,
            approximate: false,
            fetched_at,
            stale: false,
            avatar_data_url: Some("data:image/png;base64,Zm9v".into()),
        }
    }

    fn without_token() -> FakeGithubHttp {
        FakeGithubHttp::default()
            .on_get(USER_URL, 200, USER_JSON)
            .on_get_bytes(AVATAR_URL, 200, Some("image/png"), b"foo")
            .on_get(HTML_URL, 200, HTML)
    }

    fn with_token() -> FakeGithubHttp {
        FakeGithubHttp::default()
            .on_get(USER_URL, 200, USER_JSON)
            .on_get_bytes(AVATAR_URL, 200, Some("image/png"), b"foo")
            .on_post(GRAPHQL_URL, 200, GRAPHQL)
    }

    fn cache_with(login: &str, fetched_at: i64) -> MemoryCache {
        let cache = MemoryCache::default();
        let mut profile = expected_without_token(fetched_at);
        profile.login = login.into();
        profile.bio = Some("de la caché".into());
        cache
            .save(&CachedProfile {
                login: login.into(),
                fetched_at,
                profile,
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

    mod orchestration {
        use super::*;

        #[test]
        fn sin_usuario_no_hay_perfil_ni_peticiones() {
            let http = without_token();
            let result = profile(&http, &cache_with("octocat", NOW), None, None, false, NOW);
            assert_eq!(result, Ok(None));
            assert!(http.requests().is_empty());
        }

        #[test]
        fn un_usuario_no_valido_se_rechaza_sin_peticiones() {
            for user in ["octo/../x", "-octo"] {
                let http = without_token();
                let result = profile(&http, &MemoryCache::default(), Some(user), None, false, NOW);
                assert_eq!(
                    result,
                    Err(GithubError::Message("usuario de GitHub no válido".into())),
                    "{user}"
                );
                assert!(http.requests().is_empty(), "{user}");
            }
        }

        #[test]
        fn sin_token_pide_el_perfil_y_la_pagina_de_contribuciones() {
            let http = without_token();
            let cache = MemoryCache::default();
            let result = profile(&http, &cache, Some("octocat"), None, false, NOW);
            assert_eq!(result, Ok(Some(expected_without_token(NOW))));
            assert_eq!(
                urls(&http),
                [
                    ("GET", USER_URL.to_string()),
                    ("GET", AVATAR_URL.to_string()),
                    ("GET", HTML_URL.to_string())
                ]
            );
            assert!(!http.requests().iter().any(has_authorization));
            for request in &http.requests()[1..] {
                assert_eq!(request.headers, [("User-Agent", "AgentBoard".to_string())]);
            }
            assert_eq!(
                cache.load(),
                Some(CachedProfile {
                    login: "octocat".into(),
                    fetched_at: NOW,
                    profile: expected_without_token(NOW),
                })
            );
        }

        #[test]
        fn con_token_pide_el_calendario_por_graphql_y_solo_a_la_api() {
            let http = with_token();
            let result = profile(
                &http,
                &MemoryCache::default(),
                Some("octocat"),
                Some("ghp_x"),
                false,
                NOW,
            )
            .unwrap()
            .unwrap();
            assert_eq!(
                result.days,
                vec![
                    day("2026-11-29", 0),
                    day("2026-11-30", 2),
                    day("2026-12-03", 12),
                    day("2026-12-04", 0),
                ]
            );
            assert_eq!(
                (
                    result.total_last_year,
                    result.current_streak,
                    result.longest_streak
                ),
                (14, 1, 1)
            );
            assert!(!result.approximate);
            let requests = http.requests();
            assert_eq!(
                urls(&http),
                [
                    ("GET", USER_URL.to_string()),
                    ("GET", AVATAR_URL.to_string()),
                    ("POST", GRAPHQL_URL.to_string())
                ]
            );
            let with_authorization: Vec<bool> = requests.iter().map(has_authorization).collect();
            assert_eq!(with_authorization, [true, false, true]);
            assert_eq!(
                result.avatar_data_url.as_deref(),
                Some("data:image/png;base64,Zm9v")
            );
            assert_eq!(
                requests[2].body.as_deref(),
                Some(parse::graphql_body("octocat").as_str())
            );
        }

        #[test]
        fn el_calendario_aproximado_se_marca() {
            let http = FakeGithubHttp::default()
                .on_get(USER_URL, 200, USER_JSON)
                .on_get(
                    HTML_URL,
                    200,
                    include_str!("fixtures/contributions-missing-tooltip.html"),
                );
            let result = profile(
                &http,
                &MemoryCache::default(),
                Some("octocat"),
                None,
                false,
                NOW,
            )
            .unwrap()
            .unwrap();
            assert!(result.approximate);
            assert_eq!(
                result.days,
                vec![day("2026-12-03", 7), day("2026-12-04", 0)]
            );
        }

        #[test]
        fn perfil_inexistente_no_pide_el_calendario() {
            let http = FakeGithubHttp::default().on_get(USER_URL, 404, "{}");
            let result = profile(
                &http,
                &MemoryCache::default(),
                Some("octocat"),
                None,
                false,
                NOW,
            );
            assert_eq!(result, Err(GithubError::NotFound));
            assert_eq!(urls(&http), [("GET", USER_URL.to_string())]);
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

    /// Red real contra el usuario público `octocat`, sin token. Manual:
    /// `cargo test --lib perfil_real_de_octocat -- --ignored --nocapture`.
    #[test]
    #[ignore = "usa la red real"]
    fn perfil_real_de_octocat() {
        let now = chrono::Utc::now().timestamp_millis();
        let http = http::ReqwestGithubHttp::new();
        let real = profile(
            &http,
            &MemoryCache::default(),
            Some("octocat"),
            None,
            true,
            now,
        )
        .expect("perfil de octocat")
        .expect("con usuario hay perfil");
        let avatar = real.avatar_data_url.as_deref().unwrap_or("");
        println!(
            "login={} repos={} seguidores={} dias={} total={} rachas=({}, {}) aprox={} avatar={}…",
            real.login,
            real.public_repos,
            real.followers,
            real.days.len(),
            real.total_last_year,
            real.current_streak,
            real.longest_streak,
            real.approximate,
            &avatar[..avatar.len().min(40)],
        );
        assert_eq!(real.login, "octocat");
        assert!(real.days.len() >= 365, "{}", real.days.len());
        assert!(avatar.starts_with("data:image/"), "{avatar:.40}");
    }

    mod avatar_download {
        use super::*;

        fn avatar_of(http: &FakeGithubHttp) -> GithubProfile {
            profile(
                http,
                &MemoryCache::default(),
                Some("octocat"),
                None,
                true,
                NOW,
            )
            .unwrap()
            .unwrap()
        }

        fn with_avatar(status: u16, content_type: Option<&str>, bytes: &[u8]) -> FakeGithubHttp {
            FakeGithubHttp::default()
                .on_get(USER_URL, 200, USER_JSON)
                .on_get_bytes(AVATAR_URL, status, content_type, bytes)
                .on_get(HTML_URL, 200, HTML)
        }

        #[test]
        fn un_avatar_que_falla_deja_el_perfil_sin_avatar() {
            let failures = [
                with_avatar(404, Some("image/png"), b"foo"),
                with_avatar(200, Some("text/html"), b"<html>"),
                with_avatar(200, Some("image/png"), &vec![0; 262_145]),
                FakeGithubHttp::default()
                    .on_get(USER_URL, 200, USER_JSON)
                    .on_get(HTML_URL, 200, HTML),
            ];
            for http in failures {
                let result = avatar_of(&http);
                assert_eq!(
                    result,
                    GithubProfile {
                        avatar_data_url: None,
                        ..expected_without_token(NOW)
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
                .on_get(HTML_URL, 200, HTML);
            assert_eq!(avatar_of(&http).avatar_data_url, None);
            assert_eq!(
                urls(&http),
                [("GET", USER_URL.to_string()), ("GET", HTML_URL.to_string())]
            );
        }

        #[test]
        fn sin_avatar_url_no_se_pide_avatar() {
            let user =
                r#"{"login":"octocat","name":null,"bio":null,"public_repos":0,"followers":0}"#;
            let http = FakeGithubHttp::default()
                .on_get(USER_URL, 200, user)
                .on_get(HTML_URL, 200, HTML);
            assert_eq!(avatar_of(&http).avatar_data_url, None);
            assert_eq!(http.requests().len(), 2);
        }

        #[test]
        fn el_avatar_se_guarda_en_la_cache_y_vuelve_sin_red() {
            let cache = MemoryCache::default();
            profile(&without_token(), &cache, Some("octocat"), None, false, NOW).unwrap();
            let offline = FakeGithubHttp::default();
            let cached = profile(&offline, &cache, Some("octocat"), None, false, NOW + 1)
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

        fn run(
            http: &FakeGithubHttp,
            cache: &MemoryCache,
            force: bool,
        ) -> Result<Option<GithubProfile>, GithubError> {
            profile(http, cache, Some("octocat"), None, force, NOW)
        }

        #[test]
        fn una_cache_fresca_se_devuelve_sin_peticiones() {
            let http = without_token();
            let cache = cache_with("octocat", NOW - (HOUR - 1));
            let result = run(&http, &cache, false).unwrap().unwrap();
            assert_eq!(result.bio.as_deref(), Some("de la caché"));
            assert_eq!((result.fetched_at, result.stale), (NOW - (HOUR - 1), false));
            assert!(http.requests().is_empty());
        }

        #[test]
        fn una_cache_de_una_hora_se_renueva() {
            let http = without_token();
            let cache = cache_with("octocat", NOW - HOUR);
            assert_eq!(
                run(&http, &cache, false),
                Ok(Some(expected_without_token(NOW)))
            );
            assert_eq!(cache.load().unwrap().fetched_at, NOW);
        }

        #[test]
        fn forzar_ignora_la_cache_fresca() {
            let http = without_token();
            let cache = cache_with("octocat", NOW - 1);
            assert_eq!(
                run(&http, &cache, true),
                Ok(Some(expected_without_token(NOW)))
            );
            assert_eq!(http.requests().len(), 3);
        }

        #[test]
        fn la_cache_no_distingue_mayusculas_del_login() {
            let http = without_token();
            let cache = cache_with("OctoCat", NOW - 1);
            let result = run(&http, &cache, false).unwrap().unwrap();
            assert_eq!(result.login, "OctoCat");
            assert!(http.requests().is_empty());
        }

        #[test]
        fn la_cache_de_otro_usuario_se_ignora_y_se_sustituye() {
            let http = without_token();
            let cache = cache_with("hubot", NOW - 1);
            assert_eq!(
                run(&http, &cache, false),
                Ok(Some(expected_without_token(NOW)))
            );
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
                    .on_get(HTML_URL, 503, ""),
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
                profile(
                    &graphql_401,
                    &old(),
                    Some("octocat"),
                    Some("ghp_x"),
                    false,
                    NOW
                ),
                Err(GithubError::Unauthorized)
            );
            let graphql_404 = FakeGithubHttp::default()
                .on_get(USER_URL, 200, USER_JSON)
                .on_post(
                    GRAPHQL_URL,
                    200,
                    include_str!("fixtures/graphql-not-found.json"),
                );
            assert_eq!(
                profile(
                    &graphql_404,
                    &old(),
                    Some("octocat"),
                    Some("ghp_x"),
                    false,
                    NOW
                ),
                Err(GithubError::NotFound)
            );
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
        use std::sync::{Arc, Mutex};

        #[derive(Clone, Default)]
        struct Captured(Arc<Mutex<Vec<u8>>>);

        impl std::io::Write for Captured {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        fn scenarios() -> Vec<FakeGithubHttp> {
            vec![
                with_token(),
                FakeGithubHttp::default(),
                FakeGithubHttp::default().on_get(USER_URL, 401, "Bad credentials ghp_x"),
                FakeGithubHttp::default()
                    .on_get(USER_URL, 200, USER_JSON)
                    .on_post(GRAPHQL_URL, 418, "ghp_x"),
            ]
        }

        #[test]
        fn el_token_no_llega_a_la_cache_ni_a_los_errores() {
            let dir = tempfile::tempdir().unwrap();
            let cache = DiskCache::new(dir.path());
            for http in scenarios() {
                let result = profile(&http, &cache, Some("octocat"), Some("ghp_x"), true, NOW);
                if let Err(e) = result {
                    assert!(!e.to_string().contains("ghp_x"), "{e}");
                }
            }
            let file = std::fs::read_to_string(dir.path().join("github-cache.json")).unwrap();
            assert!(!file.contains("ghp_x"));
        }

        #[test]
        fn el_token_no_llega_a_los_registros() {
            let captured = Captured::default();
            let writer = captured.clone();
            let subscriber = tracing_subscriber::fmt()
                .with_max_level(tracing::Level::TRACE)
                .with_writer(move || writer.clone())
                .finish();
            tracing::subscriber::with_default(subscriber, || {
                tracing::info!("inicio de la captura");
                for http in scenarios() {
                    let _ = profile(
                        &http,
                        &MemoryCache::default(),
                        Some("octocat"),
                        Some("ghp_x"),
                        true,
                        NOW,
                    );
                }
            });
            let logs = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
            assert!(logs.contains("inicio de la captura"), "{logs}");
            assert!(!logs.contains("ghp_x"), "{logs}");
        }
    }
}
