//! Identidad de la cuenta conectada: login y emails propios para reconocer sus commits.

use super::device::LoginError;
use super::http::{headers_for, GithubHttp};
use serde::Deserialize;
use std::collections::BTreeSet;

const USER_URL: &str = "https://api.github.com/user";
const EMAILS_URL: &str = "https://api.github.com/user/emails";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub login: String,
    /// Verificados y noreply, en minúsculas, sin duplicados y ordenados.
    pub emails: Vec<String>,
}

#[derive(Deserialize)]
struct User {
    login: String,
    id: u64,
    email: Option<String>,
}

#[derive(Deserialize)]
struct Email {
    email: String,
    verified: bool,
}

pub fn fetch(http: &dyn GithubHttp, token: &str) -> Result<Identity, LoginError> {
    let user: User = parse(get(http, USER_URL, token)?.ok_or(LoginError::Unexpected)?)?;
    if !crate::settings::is_github_login(&user.login) {
        return Err(LoginError::Unexpected);
    }
    let mut emails: BTreeSet<String> = match get(http, EMAILS_URL, token)? {
        Some(body) => parse::<Vec<Email>>(body)?
            .into_iter()
            .filter(|e| e.verified)
            .map(|e| e.email.to_lowercase())
            .collect(),
        None => user.email.iter().map(|e| e.to_lowercase()).collect(),
    };
    emails.insert(format!("{}+{}@users.noreply.github.com", user.id, user.login).to_lowercase());
    Ok(Identity {
        login: user.login,
        emails: emails.into_iter().collect(),
    })
}

/// Cuerpo de un 200; `None` con 403 o 404 (sin permiso para ese recurso).
fn get(http: &dyn GithubHttp, url: &str, token: &str) -> Result<Option<String>, LoginError> {
    let response = http
        .get(url, &headers_for(url, Some(token)))
        .map_err(|_| LoginError::Offline)?;
    match response.status {
        200 => Ok(Some(response.body)),
        401 => Err(LoginError::Unauthorized),
        403 | 404 => Ok(None),
        500.. => Err(LoginError::Offline),
        _ => Err(LoginError::Unexpected),
    }
}

fn parse<T: serde::de::DeserializeOwned>(body: String) -> Result<T, LoginError> {
    serde_json::from_str(&body).map_err(|_| LoginError::Unexpected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::device::LoginError;
    use crate::github::http::FakeGithubHttp;

    const USER_URL: &str = "https://api.github.com/user";
    const EMAILS_URL: &str = "https://api.github.com/user/emails";
    const USER: &str = include_str!("fixtures/user.json");
    const EMAILS: &str = include_str!("fixtures/user-emails.json");
    const NOREPLY: &str = "583231+octocat@users.noreply.github.com";

    fn http(user: (u16, &str), emails: (u16, &str)) -> FakeGithubHttp {
        FakeGithubHttp::default()
            .on_get(USER_URL, user.0, user.1)
            .on_get(EMAILS_URL, emails.0, emails.1)
    }

    #[test]
    fn emails_verificados_en_minusculas_con_noreply_sin_duplicados_y_ordenados() {
        let identity = fetch(&http((200, USER), (200, EMAILS)), "gho_x").unwrap();
        assert_eq!(
            identity,
            Identity {
                login: "octocat".into(),
                emails: vec![NOREPLY.into(), "beta@x.com".into(), "octo@x.com".into()],
            }
        );
    }

    #[test]
    fn el_login_conserva_sus_mayusculas_y_el_noreply_va_en_minusculas() {
        let user = USER.replace("\"login\": \"octocat\"", "\"login\": \"Octocat\"");
        let emails =
            r#"[{"email":"Octo@X.com","verified":true},{"email":"otro@x.com","verified":false}]"#;
        let identity = fetch(&http((200, &user), (200, emails)), "gho_x").unwrap();
        assert_eq!(identity.login, "Octocat");
        assert_eq!(
            identity.emails,
            vec![NOREPLY.to_string(), "octo@x.com".into()]
        );
    }

    #[test]
    fn ambas_peticiones_llevan_el_token_solo_a_la_api() {
        let fake = http((200, USER), (200, EMAILS));
        fetch(&fake, "gho_x").unwrap();
        let requests = fake.requests();
        let urls: Vec<&str> = requests.iter().map(|r| r.url.as_str()).collect();
        assert_eq!(urls, [USER_URL, EMAILS_URL]);
        for request in &requests {
            assert!(request
                .headers
                .contains(&("Authorization", "Bearer gho_x".to_string())));
        }
    }

    #[test]
    fn sin_permiso_para_los_emails_usa_el_email_publico_y_el_noreply() {
        let user = USER.replace("\"email\": null", "\"email\": \"Pub@x.com\"");
        for status in [403, 404] {
            let identity = fetch(&http((200, &user), (status, "{}")), "gho_x").unwrap();
            assert_eq!(
                identity.emails,
                vec![NOREPLY.to_string(), "pub@x.com".into()],
                "{status}"
            );
        }
    }

    #[test]
    fn sin_permiso_y_sin_email_publico_solo_queda_el_noreply() {
        let identity = fetch(&http((200, USER), (404, "{}")), "gho_x").unwrap();
        assert_eq!(identity.emails, vec![NOREPLY.to_string()]);
    }

    #[test]
    fn un_401_es_no_autorizado() {
        assert_eq!(
            fetch(&http((401, "{}"), (200, EMAILS)), "gho_x"),
            Err(LoginError::Unauthorized)
        );
        assert_eq!(
            fetch(&http((200, USER), (401, "{}")), "gho_x"),
            Err(LoginError::Unauthorized)
        );
    }

    #[test]
    fn sin_red_o_con_5xx_es_offline() {
        assert_eq!(
            fetch(&FakeGithubHttp::default(), "gho_x"),
            Err(LoginError::Offline)
        );
        assert_eq!(
            fetch(&http((500, ""), (200, EMAILS)), "gho_x"),
            Err(LoginError::Offline)
        );
        assert_eq!(
            fetch(&http((200, USER), (503, "")), "gho_x"),
            Err(LoginError::Offline)
        );
        let only_user = FakeGithubHttp::default().on_get(USER_URL, 200, USER);
        assert_eq!(fetch(&only_user, "gho_x"), Err(LoginError::Offline));
    }

    #[test]
    fn respuestas_ilegibles_u_otros_estados_son_inesperados() {
        for (user, emails) in [
            ((200, "no json"), (200, EMAILS)),
            ((302, USER), (200, EMAILS)),
            ((200, USER), (200, "no json")),
            ((200, USER), (302, EMAILS)),
        ] {
            assert_eq!(
                fetch(&http(user, emails), "gho_x"),
                Err(LoginError::Unexpected),
                "{user:?} {emails:?}"
            );
        }
    }

    #[test]
    fn un_login_no_valido_es_inesperado() {
        for login in ["octo/../x", "-octo", ""] {
            let user = USER.replace("\"login\": \"octocat\"", &format!("\"login\": \"{login}\""));
            assert_eq!(
                fetch(&http((200, &user), (200, EMAILS)), "gho_x"),
                Err(LoginError::Unexpected),
                "{login}"
            );
        }
    }
}
