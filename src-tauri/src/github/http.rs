//! Puerto HTTP hacia GitHub y cabeceras por host.

pub type Headers = [(&'static str, String)];

#[derive(Debug, Clone, PartialEq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Conexión, DNS, timeout o cuerpo ilegible. Sin mensaje para no filtrar URL ni cabeceras.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetError;

pub trait GithubHttp: Send + Sync {
    fn get(&self, url: &str, headers: &Headers) -> Result<HttpResponse, NetError>;
    fn post_json(&self, url: &str, headers: &Headers, body: &str)
        -> Result<HttpResponse, NetError>;
}

/// Prefijo exacto con barra: `api.github.com.evil.test` o `http://` no reciben el token.
const API_PREFIX: &str = "https://api.github.com/";

pub fn headers_for(url: &str, token: Option<&str>) -> Vec<(&'static str, String)> {
    let mut headers = vec![("User-Agent", "AgentBoard".to_string())];
    if url.starts_with(API_PREFIX) {
        headers.push(("Accept", "application/vnd.github+json".to_string()));
        headers.push(("X-GitHub-Api-Version", "2022-11-28".to_string()));
        if let Some(token) = token {
            headers.push(("Authorization", format!("Bearer {token}")));
        }
    }
    headers
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<String>,
}

#[cfg(test)]
#[derive(Default)]
pub struct FakeGithubHttp {
    responses: std::collections::HashMap<(&'static str, String), HttpResponse>,
    requests: std::sync::Mutex<Vec<Recorded>>,
}

#[cfg(test)]
impl FakeGithubHttp {
    fn on(mut self, method: &'static str, url: &str, status: u16, body: &str) -> Self {
        let response = HttpResponse {
            status,
            body: body.to_string(),
        };
        self.responses.insert((method, url.to_string()), response);
        self
    }

    pub fn on_get(self, url: &str, status: u16, body: &str) -> Self {
        self.on("GET", url, status, body)
    }

    pub fn on_post(self, url: &str, status: u16, body: &str) -> Self {
        self.on("POST", url, status, body)
    }

    pub fn requests(&self) -> Vec<Recorded> {
        self.requests.lock().unwrap().clone()
    }

    fn respond(
        &self,
        method: &'static str,
        url: &str,
        headers: &Headers,
        body: Option<&str>,
    ) -> Result<HttpResponse, NetError> {
        self.requests.lock().unwrap().push(Recorded {
            method,
            url: url.to_string(),
            headers: headers.to_vec(),
            body: body.map(str::to_string),
        });
        self.responses
            .get(&(method, url.to_string()))
            .cloned()
            .ok_or(NetError)
    }
}

#[cfg(test)]
impl GithubHttp for FakeGithubHttp {
    fn get(&self, url: &str, headers: &Headers) -> Result<HttpResponse, NetError> {
        self.respond("GET", url, headers, None)
    }

    fn post_json(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
    ) -> Result<HttpResponse, NetError> {
        self.respond("POST", url, headers, Some(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(headers: &[(&'static str, String)]) -> Vec<&'static str> {
        headers.iter().map(|(k, _)| *k).collect()
    }

    fn value<'a>(headers: &'a [(&'static str, String)], name: &str) -> Option<&'a str> {
        headers
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn la_api_sin_token_lleva_las_cabeceras_de_la_api_y_ninguna_autorizacion() {
        let headers = headers_for("https://api.github.com/users/octocat", None);
        assert_eq!(
            headers,
            vec![
                ("User-Agent", "AgentBoard".to_string()),
                ("Accept", "application/vnd.github+json".to_string()),
                ("X-GitHub-Api-Version", "2022-11-28".to_string()),
            ]
        );
    }

    #[test]
    fn la_api_con_token_anade_la_autorizacion() {
        let headers = headers_for("https://api.github.com/users/octocat", Some("ghp_x"));
        assert_eq!(value(&headers, "Authorization"), Some("Bearer ghp_x"));
        assert_eq!(
            names(&headers),
            [
                "User-Agent",
                "Accept",
                "X-GitHub-Api-Version",
                "Authorization"
            ]
        );
    }

    #[test]
    fn graphql_con_token_lleva_autorizacion() {
        let headers = headers_for("https://api.github.com/graphql", Some("ghp_x"));
        assert_eq!(value(&headers, "Authorization"), Some("Bearer ghp_x"));
    }

    #[test]
    fn la_web_de_github_con_token_solo_lleva_el_user_agent() {
        let headers = headers_for(
            "https://github.com/users/octocat/contributions",
            Some("ghp_x"),
        );
        assert_eq!(headers, vec![("User-Agent", "AgentBoard".to_string())]);
    }

    #[test]
    fn los_senuelos_de_la_api_no_reciben_el_token() {
        for url in [
            "https://api.github.com.evil.test/",
            "http://api.github.com/",
            "https://github.com/api.github.com/",
        ] {
            let headers = headers_for(url, Some("ghp_x"));
            assert_eq!(
                headers,
                vec![("User-Agent", "AgentBoard".to_string())],
                "{url}"
            );
        }
    }

    #[test]
    fn el_fake_responde_por_metodo_y_url() {
        let fake = FakeGithubHttp::default()
            .on_get("https://a.test/x", 200, "get")
            .on_post("https://a.test/x", 404, "post");
        let got = fake.get("https://a.test/x", &[]).unwrap();
        assert_eq!((got.status, got.body.as_str()), (200, "get"));
        let posted = fake.post_json("https://a.test/x", &[], "{}").unwrap();
        assert_eq!((posted.status, posted.body.as_str()), (404, "post"));
    }

    #[test]
    fn el_fake_sin_respuesta_configurada_es_fallo_de_red() {
        let fake = FakeGithubHttp::default().on_get("https://a.test/x", 200, "get");
        assert_eq!(fake.post_json("https://a.test/x", &[], "{}"), Err(NetError));
        assert_eq!(fake.get("https://a.test/y", &[]), Err(NetError));
    }

    #[test]
    fn el_fake_registra_las_peticiones_en_orden() {
        let fake = FakeGithubHttp::default();
        let _ = fake.get("https://a.test/1", &[("User-Agent", "AgentBoard".into())]);
        let _ = fake.post_json("https://a.test/2", &[], "{\"q\":1}");
        assert_eq!(
            fake.requests(),
            vec![
                Recorded {
                    method: "GET",
                    url: "https://a.test/1".into(),
                    headers: vec![("User-Agent", "AgentBoard".into())],
                    body: None,
                },
                Recorded {
                    method: "POST",
                    url: "https://a.test/2".into(),
                    headers: vec![],
                    body: Some("{\"q\":1}".into()),
                },
            ]
        );
    }
}
