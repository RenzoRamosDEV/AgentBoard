//! Adaptadores reales de red y reloj para `source`.

use super::source::{Clock, Fetcher};
use anyhow::{bail, Result};
use std::io::Read;
use std::time::Duration;

const LITELLM_URL: &str =
    "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";
const TIMEOUT: Duration = Duration::from_secs(8);
// El catálogo embebido ocupa unos 667 KiB. El JSON remoto también trae metadatos de modelos.
const MAX_CATALOG_BYTES: usize = 16 * 1024 * 1024;

pub(crate) fn read_limited(response: impl Read, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    response.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        bail!("la respuesta supera el límite de {limit} bytes");
    }
    Ok(bytes)
}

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

/// Cliente de reqwest para los precios, construido una vez (runtime y certificados).
fn shared_client() -> Result<reqwest::blocking::Client> {
    static CLIENT: std::sync::OnceLock<Option<reqwest::blocking::Client>> =
        std::sync::OnceLock::new();
    CLIENT
        .get_or_init(|| {
            install_crypto_provider();
            reqwest::blocking::Client::builder().build().ok()
        })
        .clone()
        .ok_or_else(|| anyhow::anyhow!("no se pudo crear el cliente HTTP"))
}

impl Fetcher for HttpFetcher {
    fn fetch(&self) -> Result<String> {
        let response = shared_client()?.get(&self.url).timeout(TIMEOUT).send()?;
        if response.status() != reqwest::StatusCode::OK {
            bail!("HTTP {}", response.status().as_u16());
        }
        let bytes = read_limited(response, MAX_CATALOG_BYTES)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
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
    fn serve_once(response: impl Into<String>) -> String {
        let response = response.into();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/precios.json", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 1024];
            let _ = stream.read(&mut request);
            let _ = stream.write_all(response.as_bytes());
        });
        url
    }

    #[test]
    fn el_catalogo_se_limita_sin_content_length() {
        let fetch = |size| {
            let url = serve_once(format!(
                "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{}",
                "x".repeat(size)
            ));
            HttpFetcher::new(url).fetch()
        };
        let limit = 16 * 1024 * 1024;
        assert_eq!(fetch(limit).unwrap().len(), limit);
        assert!(fetch(limit + 1).unwrap_err().to_string().contains("límite"));
    }

    #[test]
    fn la_lectura_solo_consume_un_byte_mas_que_el_limite() {
        let mut response = std::io::Cursor::new([0; 64]);
        assert!(read_limited(&mut response, 32).is_err());
        assert_eq!(response.position(), 33);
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
