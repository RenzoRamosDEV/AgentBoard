//! Parseo puro de las respuestas de GitHub: estado HTTP, JSON REST y GraphQL.

use super::ContributionDay;
use serde::Deserialize;

/// Motivo por el que una respuesta de GitHub no sirve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    NotFound,
    Unauthorized,
    RateLimited,
    /// 5xx: se trata igual que un fallo de red.
    Transient,
    Message(String),
}

impl Failure {
    /// Red, 5xx o límite: vale la pena servir una copia anterior.
    pub fn is_retryable(&self) -> bool {
        matches!(self, Failure::Transient | Failure::RateLimited)
    }
}

const INVALID_RESPONSE: &str = "respuesta de GitHub no válida";

pub fn classify(status: u16, body: &str) -> Result<(), Failure> {
    match status {
        200 => Ok(()),
        404 => Err(Failure::NotFound),
        401 => Err(Failure::Unauthorized),
        429 => Err(Failure::RateLimited),
        403 if body.to_ascii_lowercase().contains("rate limit") => Err(Failure::RateLimited),
        500..=599 => Err(Failure::Transient),
        _ => Err(Failure::Message(format!("GitHub respondió {status}"))),
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct User {
    pub login: String,
    pub name: Option<String>,
    pub bio: Option<String>,
    pub public_repos: i64,
    pub followers: i64,
    #[serde(default)]
    pub avatar_url: Option<String>,
}

pub(super) fn invalid<E>(_: E) -> Failure {
    Failure::Message(INVALID_RESPONSE.into())
}

pub fn parse_user(body: &str) -> Result<User, Failure> {
    serde_json::from_str(body).map_err(invalid)
}

const CALENDAR_QUERY: &str = "query{viewer{contributionsCollection{contributionCalendar{totalContributions weeks{contributionDays{date contributionCount}}}}}}";

pub fn graphql_body() -> String {
    serde_json::json!({ "query": CALENDAR_QUERY }).to_string()
}

#[derive(Deserialize)]
struct GraphqlResponse {
    data: Option<GraphqlData>,
    #[serde(default)]
    errors: Vec<GraphqlError>,
}

#[derive(Deserialize)]
struct GraphqlError {
    #[serde(rename = "type")]
    kind: Option<String>,
}

#[derive(Deserialize)]
struct GraphqlData {
    viewer: Option<GraphqlUser>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphqlUser {
    contributions_collection: GraphqlCollection,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphqlCollection {
    contribution_calendar: GraphqlCalendar,
}

#[derive(Deserialize)]
struct GraphqlCalendar {
    weeks: Vec<GraphqlWeek>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphqlWeek {
    contribution_days: Vec<GraphqlDay>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphqlDay {
    date: String,
    contribution_count: i64,
}

pub fn parse_graphql(body: &str) -> Result<Vec<ContributionDay>, Failure> {
    let response: GraphqlResponse = serde_json::from_str(body).map_err(invalid)?;
    if let Some(error) = response.errors.first() {
        return Err(match error.kind.as_deref() {
            Some("NOT_FOUND") => Failure::NotFound,
            Some("RATE_LIMITED") => Failure::RateLimited,
            _ => Failure::Message("GitHub respondió con errores".into()),
        });
    }
    let user = response
        .data
        .and_then(|d| d.viewer)
        .ok_or(Failure::NotFound)?;
    Ok(user
        .contributions_collection
        .contribution_calendar
        .weeks
        .into_iter()
        .flat_map(|w| w.contribution_days)
        .map(|d| ContributionDay {
            date: d.date,
            count: d.contribution_count,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(date: &str, count: i64) -> ContributionDay {
        ContributionDay {
            date: date.into(),
            count,
        }
    }

    fn message(text: &str) -> Failure {
        Failure::Message(text.into())
    }

    mod classify {
        use super::*;

        #[test]
        fn un_200_es_correcto() {
            assert_eq!(classify(200, ""), Ok(()));
        }

        #[test]
        fn los_estados_conocidos_tienen_su_fallo() {
            assert_eq!(classify(404, ""), Err(Failure::NotFound));
            assert_eq!(classify(401, ""), Err(Failure::Unauthorized));
            assert_eq!(classify(429, ""), Err(Failure::RateLimited));
        }

        #[test]
        fn un_403_con_limite_de_peticiones_es_limite() {
            let primary = r#"{"message":"API rate limit exceeded for 1.2.3.4."}"#;
            let secondary = r#"{"message":"You have exceeded a secondary rate limit."}"#;
            assert_eq!(classify(403, primary), Err(Failure::RateLimited));
            assert_eq!(classify(403, secondary), Err(Failure::RateLimited));
            assert_eq!(classify(403, "Rate Limit"), Err(Failure::RateLimited));
        }

        #[test]
        fn un_403_sin_limite_es_un_estado_inesperado() {
            let body = r#"{"message":"Resource not accessible by personal access token"}"#;
            assert_eq!(classify(403, body), Err(message("GitHub respondió 403")));
        }

        #[test]
        fn solo_los_5xx_son_transitorios() {
            assert_eq!(classify(499, ""), Err(message("GitHub respondió 499")));
            assert_eq!(classify(500, ""), Err(Failure::Transient));
            assert_eq!(classify(599, ""), Err(Failure::Transient));
            assert_eq!(classify(600, ""), Err(message("GitHub respondió 600")));
        }

        #[test]
        fn una_redireccion_es_un_estado_inesperado() {
            assert_eq!(classify(302, ""), Err(message("GitHub respondió 302")));
        }
    }

    mod json {
        use super::*;

        #[test]
        fn golden_del_usuario() {
            let user = parse_user(include_str!("fixtures/user.json")).unwrap();
            assert_eq!(
                user,
                User {
                    login: "octocat".into(),
                    name: Some("The Octocat".into()),
                    bio: Some("Ejemplo".into()),
                    public_repos: 8,
                    followers: 3,
                    avatar_url: Some("https://avatars.githubusercontent.com/u/1?v=4".into()),
                }
            );
        }

        #[test]
        fn nombre_y_bio_nulos_son_none() {
            let body =
                r#"{"login":"octocat","name":null,"bio":null,"public_repos":0,"followers":0}"#;
            let user = parse_user(body).unwrap();
            assert_eq!((user.name, user.bio, user.avatar_url), (None, None, None));
        }

        #[test]
        fn un_json_ilegible_no_es_valido() {
            assert_eq!(
                parse_user("<html>"),
                Err(message("respuesta de GitHub no válida"))
            );
            assert_eq!(
                parse_graphql("{"),
                Err(message("respuesta de GitHub no válida"))
            );
        }

        #[test]
        fn golden_del_calendario_graphql_en_el_orden_de_la_respuesta() {
            let days = parse_graphql(include_str!("fixtures/graphql-calendar.json")).unwrap();
            assert_eq!(
                days,
                vec![
                    day("2026-11-29", 0),
                    day("2026-11-30", 2),
                    day("2026-12-03", 12),
                    day("2026-12-04", 0),
                ]
            );
        }

        #[test]
        fn graphql_sin_usuario_es_no_encontrado() {
            assert_eq!(
                parse_graphql(include_str!("fixtures/graphql-not-found.json")),
                Err(Failure::NotFound)
            );
        }

        #[test]
        fn graphql_sin_usuario_ni_errores_es_no_encontrado() {
            assert_eq!(
                parse_graphql(r#"{"data":{"viewer":null}}"#),
                Err(Failure::NotFound)
            );
        }

        #[test]
        fn los_demas_errores_graphql() {
            let errors = |kind: &str| format!(r#"{{"data":null,"errors":[{{"type":"{kind}"}}]}}"#);
            assert_eq!(
                parse_graphql(&errors("RATE_LIMITED")),
                Err(Failure::RateLimited)
            );
            assert_eq!(
                parse_graphql(&errors("FORBIDDEN")),
                Err(message("GitHub respondió con errores"))
            );
            assert_eq!(
                parse_graphql(r#"{"errors":[{"message":"sin tipo"}]}"#),
                Err(message("GitHub respondió con errores"))
            );
        }

        #[test]
        fn el_cuerpo_graphql_pide_viewer_sin_variables() {
            assert_eq!(
                graphql_body(),
                r#"{"query":"query{viewer{contributionsCollection{contributionCalendar{totalContributions weeks{contributionDays{date contributionCount}}}}}}"}"#
            );
        }
    }
}
