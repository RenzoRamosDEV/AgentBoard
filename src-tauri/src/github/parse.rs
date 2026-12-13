//! Parseo puro de las respuestas de GitHub: estado HTTP, JSON REST y GraphQL, HTML de contribuciones.

use super::ContributionDay;
use serde::Deserialize;
use std::collections::HashMap;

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

const INVALID_RESPONSE: &str = "respuesta de GitHub no válida";
const UNREADABLE_CALENDAR: &str = "no se pudo leer el calendario de GitHub";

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

fn invalid<E>(_: E) -> Failure {
    Failure::Message(INVALID_RESPONSE.into())
}

pub fn parse_user(body: &str) -> Result<User, Failure> {
    serde_json::from_str(body).map_err(invalid)
}

const CALENDAR_QUERY: &str = "query($login:String!){user(login:$login){contributionsCollection{contributionCalendar{totalContributions weeks{contributionDays{date contributionCount}}}}}}";

pub fn graphql_body(login: &str) -> String {
    serde_json::json!({ "query": CALENDAR_QUERY, "variables": { "login": login } }).to_string()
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
    user: Option<GraphqlUser>,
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
        .and_then(|d| d.user)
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

#[derive(Debug, Clone, PartialEq)]
pub struct Calendar {
    pub days: Vec<ContributionDay>,
    pub approximate: bool,
}

/// Celda `<td class="ContributionCalendar-day">` con fecha válida.
struct Cell<'a> {
    date: &'a str,
    id: Option<&'a str>,
    level: Option<&'a str>,
}

pub fn parse_contributions(html: &str) -> Result<Calendar, Failure> {
    let tooltips = tooltips(html);
    let cells = cells(html);
    let exact: Option<Vec<ContributionDay>> = cells
        .iter()
        .map(|cell| {
            let text = tooltips.get(cell.id?)?;
            Some(ContributionDay {
                date: cell.date.into(),
                count: tooltip_count(text)?,
            })
        })
        .collect();
    let calendar = match exact {
        Some(days) => Calendar {
            days,
            approximate: false,
        },
        None => Calendar {
            days: cells
                .iter()
                .filter_map(|cell| {
                    Some(ContributionDay {
                        date: cell.date.into(),
                        count: level_count(cell.level?)?,
                    })
                })
                .collect(),
            approximate: true,
        },
    };
    if calendar.days.is_empty() {
        return Err(Failure::Message(UNREADABLE_CALENDAR.into()));
    }
    Ok(calendar)
}

/// Etiquetas de apertura `<{name} …>` del HTML, con el texto que sigue a cada una.
fn tags<'a>(html: &'a str, name: &str) -> Vec<(&'a str, &'a str)> {
    let open = format!("<{name}");
    html.match_indices(&open)
        .filter_map(|(start, _)| {
            let rest = &html[start + open.len()..];
            if !rest.starts_with(|c: char| c.is_ascii_whitespace()) {
                return None;
            }
            let end = rest.find('>')?;
            Some((&rest[..end], &rest[end + 1..]))
        })
        .collect()
}

/// Valor de `name="…"` en una etiqueta; exige espacio delante para no leer `data-{name}`.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    tag.match_indices(&needle).find_map(|(at, _)| {
        if !tag[..at].ends_with(|c: char| c.is_ascii_whitespace()) {
            return None;
        }
        let rest = &tag[at + needle.len()..];
        rest.find('"').map(|end| &rest[..end])
    })
}

fn tooltips(html: &str) -> HashMap<&str, &str> {
    tags(html, "tool-tip")
        .into_iter()
        .filter_map(|(tag, after)| {
            let text = &after[..after.find("</tool-tip>")?];
            Some((attribute(tag, "for")?, text))
        })
        .collect()
}

fn cells(html: &str) -> Vec<Cell<'_>> {
    tags(html, "td")
        .into_iter()
        .filter_map(|(tag, _)| {
            let is_day = attribute(tag, "class")?
                .split_ascii_whitespace()
                .any(|class| class == "ContributionCalendar-day");
            let date = attribute(tag, "data-date")?;
            if !is_day || chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
                return None;
            }
            Some(Cell {
                date,
                id: attribute(tag, "id"),
                level: attribute(tag, "data-level"),
            })
        })
        .collect()
}

fn tooltip_count(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.starts_with("No contributions") {
        return Some(0);
    }
    let digits: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .filter(|c| *c != ',')
        .collect();
    digits.parse().ok()
}

fn level_count(level: &str) -> Option<i64> {
    match level {
        "0" => Some(0),
        "1" => Some(1),
        "2" => Some(4),
        "3" => Some(7),
        "4" => Some(11),
        _ => None,
    }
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
                parse_graphql(r#"{"data":{"user":null}}"#),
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
        fn el_cuerpo_graphql_escapa_el_login_con_serde() {
            let body: serde_json::Value = serde_json::from_str(&graphql_body("octocat")).unwrap();
            assert_eq!(
                body,
                serde_json::json!({
                    "query": "query($login:String!){user(login:$login){contributionsCollection{contributionCalendar{totalContributions weeks{contributionDays{date contributionCount}}}}}}",
                    "variables": {"login": "octocat"}
                })
            );
        }
    }

    mod html {
        use super::*;

        fn cell(attrs: &str) -> String {
            format!("<td {attrs} class=\"ContributionCalendar-day\"></td>")
        }

        fn tip(id: &str, text: &str) -> String {
            format!("<tool-tip id=\"t-{id}\" for=\"{id}\" class=\"sr-only\">{text}</tool-tip>")
        }

        fn exact(html: &str) -> Vec<ContributionDay> {
            let calendar = parse_contributions(html).unwrap();
            assert!(!calendar.approximate, "{html}");
            calendar.days
        }

        #[test]
        fn golden_con_tooltips() {
            let calendar = parse_contributions(include_str!("fixtures/contributions-exact.html"));
            assert_eq!(
                calendar,
                Ok(Calendar {
                    days: vec![day("2026-12-03", 12), day("2026-12-04", 0)],
                    approximate: false,
                })
            );
        }

        #[test]
        fn singular_y_miles_con_coma() {
            let html = [
                cell(r#"data-date="2026-03-01" id="a" data-level="4""#),
                cell(r#"data-date="2026-03-02" id="b" data-level="1""#),
                tip("a", "1,234 contributions on March 1st."),
                tip("b", "  1 contribution on March 2nd. "),
            ]
            .concat();
            assert_eq!(
                exact(&html),
                vec![day("2026-03-01", 1234), day("2026-03-02", 1)]
            );
        }

        #[test]
        fn el_orden_de_los_atributos_es_indiferente() {
            let html = [
                "<td class=\"ContributionCalendar-day\" data-level=\"2\" id=\"a\" data-date=\"2026-03-01\"></td>".to_string(),
                "<tool-tip class=\"x\" for=\"a\" id=\"t\">5 contributions on March 1st.</tool-tip>".to_string(),
            ]
            .concat();
            assert_eq!(exact(&html), vec![day("2026-03-01", 5)]);
        }

        #[test]
        fn los_senuelos_data_id_y_data_for_no_se_confunden() {
            let html = [
                cell(r#"data-id="falso" data-date="2026-03-01" id="a" data-level="1""#),
                "<tool-tip data-for=\"a\" for=\"otro\">9 contributions on March 1st.</tool-tip>"
                    .to_string(),
                "<tool-tip data-for=\"otro\" for=\"a\">3 contributions on March 1st.</tool-tip>"
                    .to_string(),
            ]
            .concat();
            assert_eq!(exact(&html), vec![day("2026-03-01", 3)]);
        }

        #[test]
        fn las_celdas_sin_la_clase_se_ignoran() {
            let html = [
                "<td class=\"ContributionCalendar-label\" data-date=\"2026-02-28\" id=\"z\" data-level=\"1\"></td>".to_string(),
                "<td class=\"ContributionCalendar-day-old\" data-date=\"2026-02-27\" id=\"y\" data-level=\"1\"></td>".to_string(),
                "<td data-date=\"2026-02-26\" id=\"x\" data-level=\"1\"></td>".to_string(),
                cell(r#"data-date="2026-03-01" id="a" data-level="0""#),
                tip("a", "No contributions on March 1st."),
            ]
            .concat();
            assert_eq!(exact(&html), vec![day("2026-03-01", 0)]);
        }

        #[test]
        fn una_etiqueta_que_solo_empieza_por_td_no_es_celda() {
            let html = [
                "<tdx class=\"ContributionCalendar-day\" data-date=\"2026-02-28\" id=\"z\" data-level=\"1\"></tdx>".to_string(),
                cell(r#"data-date="2026-03-01" id="a" data-level="0""#),
                tip("a", "No contributions on March 1st."),
            ]
            .concat();
            assert_eq!(exact(&html), vec![day("2026-03-01", 0)]);
        }

        #[test]
        fn golden_sin_un_tooltip_usa_los_niveles() {
            let calendar =
                parse_contributions(include_str!("fixtures/contributions-missing-tooltip.html"));
            assert_eq!(
                calendar,
                Ok(Calendar {
                    days: vec![day("2026-12-03", 7), day("2026-12-04", 0)],
                    approximate: true,
                })
            );
        }

        #[test]
        fn tabla_de_niveles_en_modo_aproximado() {
            let html: String = (0..=4)
                .map(|level| {
                    cell(&format!(
                        r#"data-date="2026-03-0{}" id="d{level}" data-level="{level}""#,
                        level + 1
                    ))
                })
                .collect();
            let calendar = parse_contributions(&html).unwrap();
            assert!(calendar.approximate);
            let counts: Vec<i64> = calendar.days.iter().map(|d| d.count).collect();
            assert_eq!(counts, [0, 1, 4, 7, 11]);
        }

        #[test]
        fn un_tooltip_ilegible_activa_el_modo_aproximado() {
            let html = [
                cell(r#"data-date="2026-03-01" id="a" data-level="2""#),
                tip("a", "muchas contributions"),
            ]
            .concat();
            assert_eq!(
                parse_contributions(&html),
                Ok(Calendar {
                    days: vec![day("2026-03-01", 4)],
                    approximate: true,
                })
            );
        }

        #[test]
        fn nivel_fuera_de_rango_o_ausente_descarta_la_celda_en_modo_aproximado() {
            let html = [
                cell(r#"data-date="2026-03-01" id="a" data-level="5""#),
                cell(r#"data-date="2026-03-02" id="b""#),
                cell(r#"data-date="2026-03-03" id="c" data-level="1""#),
            ]
            .concat();
            assert_eq!(
                parse_contributions(&html),
                Ok(Calendar {
                    days: vec![day("2026-03-03", 1)],
                    approximate: true,
                })
            );
        }

        #[test]
        fn una_fecha_invalida_descarta_la_celda() {
            let html = [
                cell(r#"data-date="2026-02-30" id="a" data-level="1""#),
                tip("a", "1 contribution on February 30th."),
                cell(r#"data-date="2026-03-01" id="b" data-level="1""#),
                tip("b", "2 contributions on March 1st."),
            ]
            .concat();
            assert_eq!(exact(&html), vec![day("2026-03-01", 2)]);
        }

        #[test]
        fn golden_sin_celdas_no_se_puede_leer() {
            assert_eq!(
                parse_contributions(include_str!("fixtures/contributions-empty.html")),
                Err(message("no se pudo leer el calendario de GitHub"))
            );
        }

        #[test]
        fn una_etiqueta_sin_cerrar_no_rompe_el_parseo() {
            assert_eq!(
                parse_contributions("<td class=\"ContributionCalendar-day\" data-date=\"2026-"),
                Err(message("no se pudo leer el calendario de GitHub"))
            );
            assert_eq!(
                parse_contributions(
                    &(cell(r#"data-date="2026-03-01" id="a" data-level="1""#)
                        + "<tool-tip for=\"a\">3 contrib")
                ),
                Ok(Calendar {
                    days: vec![day("2026-03-01", 1)],
                    approximate: true,
                })
            );
        }
    }
}
