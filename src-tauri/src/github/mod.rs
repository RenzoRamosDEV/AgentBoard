//! Perfil y calendario de contribuciones de GitHub del usuario configurado en los ajustes.

#[allow(dead_code)]
mod cache;
#[allow(dead_code)]
mod calendar;
#[allow(dead_code)]
mod http;
#[allow(dead_code)]
mod parse;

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
}

/// `None` = sin cuenta de GitHub. `force` pide saltarse la caché.
pub fn profile(_force: bool) -> Option<GithubProfile> {
    None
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
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "login": "octocat", "name": null, "bio": "hola", "publicRepos": 8, "followers": 3,
                "days": [{"date": "2026-12-12", "count": 4}], "totalLastYear": 4,
                "currentStreak": 1, "longestStreak": 2, "approximate": false,
                "fetchedAt": 99, "stale": true
            })
        );
    }

    #[test]
    fn sin_backend_todavia_no_hay_perfil() {
        assert_eq!(profile(false), None);
        assert_eq!(profile(true), None);
    }
}
