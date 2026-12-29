//! Puerto HTTP hacia GitHub y cabeceras por host.

use super::avatar::MAX_AVATAR_BYTES;
use crate::pricing::http::read_limited;
use std::time::Duration;

pub type Headers = [(&'static str, String)];

#[derive(Debug, Clone, PartialEq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    /// Cabecera `ETag`, para repetir la petición con `If-None-Match` y recibir un 304 si el
    /// recurso no cambió.
    pub etag: Option<String>,
}

impl HttpResponse {
    pub fn new(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            body: body.into(),
            etag: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinaryResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

/// Conexión, DNS, timeout o cuerpo ilegible. Sin mensaje para no filtrar URL ni cabeceras.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetError;

pub trait GithubHttp: Send + Sync {
    fn get(&self, url: &str, headers: &Headers) -> Result<HttpResponse, NetError>;
    fn post_json(&self, url: &str, headers: &Headers, body: &str)
        -> Result<HttpResponse, NetError>;
    fn get_bytes(&self, url: &str, headers: &Headers) -> Result<BinaryResponse, NetError>;
}

/// Prefijo exacto con barra: `api.github.com.evil.test` o `http://` no reciben el token.
const API_PREFIX: &str = "https://api.github.com/";
/// Device Flow: responde JSON con este `Accept` y nunca recibe el token.
const LOGIN_PREFIX: &str = "https://github.com/login/";
const MAX_JSON_BYTES: usize = 2 * 1024 * 1024;
/// Calendario de contribuciones y páginas de archivos de una pull request (con sus parches).
const MAX_CONTRIBUTIONS_BYTES: usize = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(8);

pub fn headers_for(url: &str, token: Option<&str>) -> Vec<(&'static str, String)> {
    let mut headers = vec![("User-Agent", "AgentBoard".to_string())];
    if url.starts_with(API_PREFIX) {
        headers.push(("Accept", "application/vnd.github+json".to_string()));
        headers.push(("X-GitHub-Api-Version", "2022-11-28".to_string()));
        if let Some(token) = token {
            headers.push(("Authorization", format!("Bearer {token}")));
        }
    } else if url.starts_with(LOGIN_PREFIX) {
        headers.push(("Accept", "application/json".to_string()));
    }
    headers
}

/// Cliente real: timeout de 8 s y sin redirecciones, para que el token no viaje a otro host.
pub struct ReqwestGithubHttp {
    client: Option<reqwest::blocking::Client>,
}

/// Veces que se ha construido el cliente de reqwest (debería ser una).
static CLIENT_BUILDS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Cliente de reqwest compartido por todos los comandos: cada cliente bloqueante arranca su
/// propio runtime y carga los certificados, y compartirlo mantiene vivas las conexiones
/// (keep-alive) entre comandos. Clonarlo es barato (un `Arc`).
fn shared_client() -> Option<reqwest::blocking::Client> {
    static CLIENT: std::sync::OnceLock<Option<reqwest::blocking::Client>> =
        std::sync::OnceLock::new();
    CLIENT
        .get_or_init(|| {
            CLIENT_BUILDS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            crate::pricing::http::install_crypto_provider();
            reqwest::blocking::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .ok()
        })
        .clone()
}

impl ReqwestGithubHttp {
    pub fn new() -> Self {
        Self {
            client: shared_client(),
        }
    }

    fn send(
        &self,
        request: impl FnOnce(&reqwest::blocking::Client) -> reqwest::blocking::RequestBuilder,
        headers: &Headers,
    ) -> Result<reqwest::blocking::Response, NetError> {
        let client = self.client.as_ref().ok_or(NetError)?;
        let request = headers
            .iter()
            .fold(request(client).timeout(TIMEOUT), |r, (name, value)| {
                r.header(*name, value)
            });
        request.send().map_err(|_| NetError)
    }

    fn send_text(
        &self,
        request: impl FnOnce(&reqwest::blocking::Client) -> reqwest::blocking::RequestBuilder,
        headers: &Headers,
        limit: usize,
    ) -> Result<HttpResponse, NetError> {
        let response = self.send(request, headers)?;
        let status = response.status().as_u16();
        let etag = response
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let bytes = read_limited(response, limit).map_err(|_| NetError)?;
        let body = String::from_utf8_lossy(&bytes).into_owned();
        Ok(HttpResponse { status, body, etag })
    }
}

impl GithubHttp for ReqwestGithubHttp {
    fn get(&self, url: &str, headers: &Headers) -> Result<HttpResponse, NetError> {
        let path = url.split_once('?').map_or(url, |(path, _)| path);
        let limit = if path.ends_with("/contributions") || path.ends_with("/files") {
            MAX_CONTRIBUTIONS_BYTES
        } else {
            MAX_JSON_BYTES
        };
        self.send_text(|c| c.get(url), headers, limit)
    }

    fn get_bytes(&self, url: &str, headers: &Headers) -> Result<BinaryResponse, NetError> {
        let response = self.send(|c| c.get(url), headers)?;
        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let body = read_limited(response, MAX_AVATAR_BYTES).map_err(|_| NetError)?;
        Ok(BinaryResponse {
            status,
            content_type,
            body,
        })
    }

    fn post_json(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
    ) -> Result<HttpResponse, NetError> {
        self.send_text(
            |c| {
                c.post(url)
                    .header("Content-Type", "application/json")
                    .body(body.to_string())
            },
            headers,
            MAX_JSON_BYTES,
        )
    }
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
type Answers = std::sync::Mutex<std::collections::VecDeque<Result<HttpResponse, NetError>>>;

#[cfg(test)]
#[derive(Default)]
pub struct FakeGithubHttp {
    responses: std::collections::HashMap<(&'static str, String), HttpResponse>,
    binaries: std::collections::HashMap<String, BinaryResponse>,
    /// Respuestas que se consumen en orden; agotadas, fallo de red.
    sequences: std::collections::HashMap<(&'static str, String), Answers>,
    requests: std::sync::Mutex<Vec<Recorded>>,
}

#[cfg(test)]
impl FakeGithubHttp {
    fn on(mut self, method: &'static str, url: &str, status: u16, body: &str) -> Self {
        self.responses
            .insert((method, url.to_string()), HttpResponse::new(status, body));
        self
    }

    /// Como `on_get`, con `ETag`: si la petición trae `If-None-Match` con ese valor, responde
    /// 304 sin cuerpo, como GitHub.
    pub fn on_get_with_etag(mut self, url: &str, status: u16, body: &str, etag: &str) -> Self {
        let response = HttpResponse {
            etag: Some(etag.to_string()),
            ..HttpResponse::new(status, body)
        };
        self.responses.insert(("GET", url.to_string()), response);
        self
    }

    pub fn on_get(self, url: &str, status: u16, body: &str) -> Self {
        self.on("GET", url, status, body)
    }

    pub fn on_post(self, url: &str, status: u16, body: &str) -> Self {
        self.on("POST", url, status, body)
    }

    pub fn on_post_sequence(
        mut self,
        url: &str,
        answers: Vec<Result<(u16, &str), NetError>>,
    ) -> Self {
        let answers = answers
            .into_iter()
            .map(|a| a.map(|(status, body)| HttpResponse::new(status, body)))
            .collect();
        self.sequences
            .insert(("POST", url.to_string()), std::sync::Mutex::new(answers));
        self
    }

    pub fn on_get_bytes(
        mut self,
        url: &str,
        status: u16,
        content_type: Option<&str>,
        body: &[u8],
    ) -> Self {
        let response = BinaryResponse {
            status,
            content_type: content_type.map(str::to_string),
            body: body.to_vec(),
        };
        self.binaries.insert(url.to_string(), response);
        self
    }

    pub fn requests(&self) -> Vec<Recorded> {
        self.requests.lock().unwrap().clone()
    }

    fn record(&self, method: &'static str, url: &str, headers: &Headers, body: Option<&str>) {
        self.requests.lock().unwrap().push(Recorded {
            method,
            url: url.to_string(),
            headers: headers.to_vec(),
            body: body.map(str::to_string),
        });
    }

    fn respond(
        &self,
        method: &'static str,
        url: &str,
        headers: &Headers,
        body: Option<&str>,
    ) -> Result<HttpResponse, NetError> {
        self.record(method, url, headers, body);
        if let Some(answers) = self.sequences.get(&(method, url.to_string())) {
            return answers.lock().unwrap().pop_front().unwrap_or(Err(NetError));
        }
        let response = self
            .responses
            .get(&(method, url.to_string()))
            .cloned()
            .ok_or(NetError)?;
        let asked = headers
            .iter()
            .find(|(name, _)| *name == "If-None-Match")
            .map(|(_, v)| v.as_str());
        match (&response.etag, asked) {
            (Some(etag), Some(asked)) if etag == asked => Ok(HttpResponse {
                etag: Some(etag.clone()),
                ..HttpResponse::new(304, "")
            }),
            _ => Ok(response),
        }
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

    fn get_bytes(&self, url: &str, headers: &Headers) -> Result<BinaryResponse, NetError> {
        self.record("GET", url, headers, None);
        self.binaries.get(url).cloned().ok_or(NetError)
    }
}

/// Doble que cuenta cuántas peticiones de texto llegan a la vez: cada una espera un poco antes
/// de delegar en `inner`.
#[cfg(test)]
pub struct Concurrent {
    inner: FakeGithubHttp,
    in_flight: std::sync::atomic::AtomicUsize,
    max: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl Concurrent {
    pub fn new(inner: FakeGithubHttp) -> Self {
        Self {
            inner,
            in_flight: Default::default(),
            max: Default::default(),
        }
    }

    pub fn max_in_flight(&self) -> usize {
        self.max.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn counted<T>(&self, call: impl FnOnce() -> T) -> T {
        use std::sync::atomic::Ordering::SeqCst;
        let now = self.in_flight.fetch_add(1, SeqCst) + 1;
        self.max.fetch_max(now, SeqCst);
        std::thread::sleep(Duration::from_millis(60));
        self.in_flight.fetch_sub(1, SeqCst);
        call()
    }
}

#[cfg(test)]
impl GithubHttp for Concurrent {
    fn get(&self, url: &str, headers: &Headers) -> Result<HttpResponse, NetError> {
        self.counted(|| self.inner.get(url, headers))
    }

    fn post_json(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
    ) -> Result<HttpResponse, NetError> {
        self.counted(|| self.inner.post_json(url, headers, body))
    }

    fn get_bytes(&self, url: &str, headers: &Headers) -> Result<BinaryResponse, NetError> {
        self.inner.get_bytes(url, headers)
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
    fn el_inicio_de_sesion_de_github_acepta_json_y_nunca_lleva_el_token() {
        for url in [
            "https://github.com/login/device/code",
            "https://github.com/login/oauth/access_token",
        ] {
            let headers = headers_for(url, Some("gho_x"));
            assert_eq!(
                headers,
                vec![
                    ("User-Agent", "AgentBoard".to_string()),
                    ("Accept", "application/json".to_string()),
                ],
                "{url}"
            );
        }
    }

    #[test]
    fn los_senuelos_del_inicio_de_sesion_solo_llevan_el_user_agent() {
        for url in [
            "https://github.com/loginx/device/code",
            "https://github.com.evil.test/login/device/code",
            "http://github.com/login/device/code",
        ] {
            let headers = headers_for(url, Some("gho_x"));
            assert_eq!(
                headers,
                vec![("User-Agent", "AgentBoard".to_string())],
                "{url}"
            );
        }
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
    fn el_fake_responde_en_orden_una_secuencia_y_despues_falla() {
        let fake = FakeGithubHttp::default().on_post_sequence(
            "https://a.test/t",
            vec![Ok((200, "uno")), Err(NetError), Ok((500, "dos"))],
        );
        let post = || fake.post_json("https://a.test/t", &[], "{}");
        assert_eq!(post().map(|r| r.body), Ok("uno".to_string()));
        assert_eq!(post(), Err(NetError));
        assert_eq!(post().map(|r| r.status), Ok(500));
        assert_eq!(post(), Err(NetError));
        assert_eq!(fake.requests().len(), 4);
    }

    #[test]
    fn el_fake_responde_bytes_con_su_tipo() {
        let fake = FakeGithubHttp::default().on_get_bytes(
            "https://a.test/i",
            200,
            Some("image/png"),
            b"foo",
        );
        assert_eq!(
            fake.get_bytes("https://a.test/i", &[]),
            Ok(BinaryResponse {
                status: 200,
                content_type: Some("image/png".into()),
                body: b"foo".to_vec(),
            })
        );
        assert_eq!(fake.get_bytes("https://a.test/otra", &[]), Err(NetError));
        assert_eq!(fake.requests()[0].method, "GET");
        assert_eq!(fake.requests()[0].url, "https://a.test/i");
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

    mod reqwest_adapter {
        use super::super::*;
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::mpsc;

        #[test]
        fn los_comandos_comparten_un_solo_cliente() {
            for _ in 0..3 {
                assert!(ReqwestGithubHttp::new().client.is_some());
            }
            assert_eq!(CLIENT_BUILDS.load(std::sync::atomic::Ordering::SeqCst), 1);
        }

        /// Servidor local de una respuesta; devuelve su URL y la petición recibida en crudo.
        fn serve_once(response: impl Into<String>) -> (String, mpsc::Receiver<String>) {
            let response = response.into();
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/ruta", listener.local_addr().unwrap());
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                    .unwrap();
                let mut request = Vec::new();
                let mut buf = [0u8; 4096];
                while let Ok(n) = stream.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    request.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&request);
                    if let Some(end) = text.find("\r\n\r\n") {
                        let length = text[..end]
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length: ")
                                    .map(|v| v.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        if request.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                let _ = stream.write_all(response.as_bytes());
                let _ = tx.send(String::from_utf8_lossy(&request).into_owned());
            });
            (url, rx)
        }

        fn serve_body(size: usize) -> String {
            serve_once(format!(
                "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{}",
                "x".repeat(size)
            ))
            .0
        }

        #[test]
        fn el_avatar_se_limita_durante_la_lectura() {
            let client = ReqwestGithubHttp::new();
            let limit = 256 * 1024;
            assert_eq!(
                client
                    .get_bytes(&serve_body(limit), &[])
                    .unwrap()
                    .body
                    .len(),
                limit
            );
            assert!(client.get_bytes(&serve_body(limit + 1), &[]).is_err());
        }

        #[test]
        fn json_y_calendario_tienen_topes_distintos() {
            let client = ReqwestGithubHttp::new();
            let json_limit = 2 * 1024 * 1024;
            let calendar_limit = 4 * 1024 * 1024;
            assert_eq!(
                client.get(&serve_body(json_limit), &[]).unwrap().body.len(),
                json_limit
            );
            assert!(client.get(&serve_body(json_limit + 1), &[]).is_err());
            assert!(client
                .post_json(&serve_body(json_limit + 1), &[], "{}")
                .is_err());
            let calendar_url = |size| {
                serve_body(size).replace("/ruta", "/users/octocat/contributions?from=2025-01-01")
            };
            assert_eq!(
                client
                    .get(&calendar_url(calendar_limit), &[])
                    .unwrap()
                    .body
                    .len(),
                calendar_limit
            );
            assert!(client.get(&calendar_url(calendar_limit + 1), &[]).is_err());
        }

        #[test]
        fn los_archivos_de_una_pull_request_tienen_el_tope_ancho() {
            let client = ReqwestGithubHttp::new();
            let limit = 4 * 1024 * 1024;
            let files_url = |size| {
                serve_body(size).replace("/ruta", "/repos/o/r/pulls/1/files?per_page=100&page=1")
            };
            assert_eq!(
                client.get(&files_url(limit), &[]).unwrap().body.len(),
                limit
            );
            assert!(client.get(&files_url(limit + 1), &[]).is_err());
        }

        #[test]
        fn get_devuelve_estado_y_cuerpo_con_200() {
            let (url, _) =
                serve_once("HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            let response = ReqwestGithubHttp::new().get(&url, &[]).unwrap();
            assert_eq!(response, HttpResponse::new(200, "ok"));
        }

        #[test]
        fn get_devuelve_el_etag_de_la_respuesta() {
            let (url, _) = serve_once(
                "HTTP/1.1 200 OK\r\nETag: W/\"abc\"\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
            );
            let response = ReqwestGithubHttp::new().get(&url, &[]).unwrap();
            assert_eq!(response.etag.as_deref(), Some("W/\"abc\""));
        }

        #[test]
        fn get_devuelve_un_404_sin_error() {
            let (url, _) = serve_once(
                "HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\nConnection: close\r\n\r\nno",
            );
            let response = ReqwestGithubHttp::new().get(&url, &[]).unwrap();
            assert_eq!(response, HttpResponse::new(404, "no"));
        }

        #[test]
        fn las_cabeceras_llegan_al_servidor() {
            let (url, rx) =
                serve_once("HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            ReqwestGithubHttp::new()
                .get(
                    &url,
                    &[
                        ("User-Agent", "AgentBoard".into()),
                        ("X-Prueba", "uno".into()),
                    ],
                )
                .unwrap();
            let request = rx.recv().unwrap().to_ascii_lowercase();
            assert!(request.starts_with("get /ruta "), "{request}");
            assert!(request.contains("user-agent: agentboard\r\n"), "{request}");
            assert!(request.contains("x-prueba: uno\r\n"), "{request}");
        }

        #[test]
        fn post_envia_el_cuerpo_como_json() {
            let (url, rx) =
                serve_once("HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
            let response = ReqwestGithubHttp::new()
                .post_json(&url, &[], "{\"a\":1}")
                .unwrap();
            assert_eq!(response.body, "{}");
            let request = rx.recv().unwrap();
            assert!(request.starts_with("POST /ruta "), "{request}");
            assert!(
                request
                    .to_ascii_lowercase()
                    .contains("content-type: application/json\r\n"),
                "{request}"
            );
            assert!(request.ends_with("\r\n\r\n{\"a\":1}"), "{request}");
        }

        #[test]
        fn get_bytes_devuelve_estado_tipo_y_bytes() {
            let (url, rx) = serve_once(
                "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 3\r\nConnection: close\r\n\r\nfoo",
            );
            let response = ReqwestGithubHttp::new()
                .get_bytes(&url, &[("User-Agent", "AgentBoard".into())])
                .unwrap();
            assert_eq!(
                response,
                BinaryResponse {
                    status: 200,
                    content_type: Some("image/png".into()),
                    body: b"foo".to_vec(),
                }
            );
            assert!(rx
                .recv()
                .unwrap()
                .to_ascii_lowercase()
                .contains("user-agent: agentboard\r\n"));
        }

        #[test]
        fn get_bytes_sin_tipo_y_sin_servidor() {
            let (url, _) = serve_once(
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            let response = ReqwestGithubHttp::new().get_bytes(&url, &[]).unwrap();
            assert_eq!((response.status, response.content_type), (404, None));
            let port = TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
            let refused = format!("http://127.0.0.1:{port}/x");
            assert_eq!(
                ReqwestGithubHttp::new().get_bytes(&refused, &[]),
                Err(NetError)
            );
        }

        #[test]
        fn una_redireccion_no_se_sigue() {
            let (url, _) = serve_once("HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:9/otra\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            let response = ReqwestGithubHttp::new().get(&url, &[]).unwrap();
            assert_eq!(response.status, 302);
        }

        #[test]
        fn sin_servidor_es_fallo_de_red() {
            let port = TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
            let url = format!("http://127.0.0.1:{port}/x");
            assert_eq!(ReqwestGithubHttp::new().get(&url, &[]), Err(NetError));
            assert_eq!(
                ReqwestGithubHttp::new().post_json(&url, &[], "{}"),
                Err(NetError)
            );
        }
    }
}
