//! Adaptadores reales de red y reloj para `source`.

use super::source::{Clock, Fetcher};
use anyhow::{bail, Result};
use std::time::Duration;

const LITELLM_URL: &str =
    "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";
const TIMEOUT: Duration = Duration::from_secs(8);

/// GET anónimo, sin cabeceras propias, con timeout total de 8 s.
pub struct HttpFetcher {
    url: String,
}

impl HttpFetcher {
    pub fn new(url: impl Into<String>) -> Self {
        Self { url: url.into() }
    }

    pub fn litellm() -> Self {
        Self::new(LITELLM_URL)
    }
}

/// reqwest se compila sin proveedor criptográfico y comparte con el updater el de *ring*, el
/// único compilado (aws-lc añadiría otro backend); rustls 0.23.48 lo marca obsoleto por no
/// traer post-cuántico, igual que hace el updater al instalarlo.
#[allow(deprecated)]
pub(crate) fn install_crypto_provider() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

impl Fetcher for HttpFetcher {
    fn fetch(&self) -> Result<String> {
        install_crypto_provider();
        let response = reqwest::blocking::Client::builder()
            .timeout(TIMEOUT)
            .build()?
            .get(&self.url)
            .send()?;
        if response.status() != reqwest::StatusCode::OK {
            bail!("HTTP {}", response.status().as_u16());
        }
        Ok(response.text()?)
    }
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        chrono::Utc::now().timestamp_millis()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Servidor HTTP local de una sola respuesta; devuelve su URL.
    fn serve_once(response: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/precios.json", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 1024];
            let _ = stream.read(&mut request);
            stream.write_all(response.as_bytes()).unwrap();
        });
        url
    }

    #[test]
    fn devuelve_el_cuerpo_con_estado_200() {
        let url = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
        assert_eq!(HttpFetcher::new(url).fetch().unwrap(), "{}");
    }

    #[test]
    fn un_estado_distinto_de_200_es_error_con_el_codigo() {
        let url = serve_once(
            "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
        );
        let err = HttpFetcher::new(url).fetch().unwrap_err();
        assert!(err.to_string().contains("503"), "{err}");
    }

    #[test]
    fn un_204_tampoco_vale() {
        let url = serve_once("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
        assert!(HttpFetcher::new(url).fetch().is_err());
    }

    #[test]
    fn apunta_al_json_de_litellm_y_el_reloj_es_el_del_sistema() {
        assert_eq!(
            HttpFetcher::litellm().url,
            "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json"
        );
        let now = SystemClock.now_ms();
        assert!((chrono::Utc::now().timestamp_millis() - now).abs() < 60_000);
    }
}
