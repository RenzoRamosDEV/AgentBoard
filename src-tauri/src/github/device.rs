//! OAuth Device Flow de GitHub: pedir el código de usuario y sondear el token respetando el
//! intervalo, `slow_down`, la caducidad y la cancelación.

use super::clock::{Cancel, LoginClock, Waited};
use super::http::{headers_for, GithubHttp, Headers, HttpResponse, NetError};
use serde::Deserialize;

/// Público por diseño en Device Flow: no hay secreto de cliente.
pub const CLIENT_ID: &str = match option_env!("AGENTBOARD_GITHUB_CLIENT_ID") {
    Some(id) => id,
    None => "Ov23libfMjeskbWAXMVm",
};
pub const VERIFICATION_URI: &str = "https://github.com/login/device";
const CODE_URL: &str = "https://github.com/login/device/code";
const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const SCOPE: &str = "read:user user:email";
const GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:device_code";
const SLOW_DOWN_STEP_MS: u64 = 5_000;
const MAX_CONSECUTIVE_FAILURES: u32 = 3;

/// Error del inicio de sesión tal y como lo recibe la interfaz (`to_string()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginError {
    Expired,
    Denied,
    Offline,
    Cancelled,
    Unauthorized,
    Keychain,
    Unexpected,
}

impl std::fmt::Display for LoginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            LoginError::Expired => "expired",
            LoginError::Denied => "denied",
            LoginError::Offline => "offline",
            LoginError::Cancelled => "cancelled",
            LoginError::Unauthorized => "unauthorized",
            LoginError::Keychain => "keychain",
            LoginError::Unexpected => "unexpected",
        })
    }
}

pub fn revoke_url() -> String {
    format!("https://github.com/settings/connections/applications/{CLIENT_ID}")
}

#[derive(Clone, PartialEq)]
pub struct DeviceCode {
    /// Secreto del sondeo: nunca sale del backend.
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    /// Epoch ms.
    pub expires_at: i64,
    pub interval_s: u64,
}

impl std::fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceCode")
            .field("user_code", &self.user_code)
            .field("verification_uri", &self.verification_uri)
            .field("expires_at", &self.expires_at)
            .field("interval_s", &self.interval_s)
            .finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
struct CodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: i64,
    interval: u64,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    error: Option<String>,
}

pub fn request_code(http: &dyn GithubHttp, now: i64) -> Result<DeviceCode, LoginError> {
    let body = serde_json::json!({ "client_id": CLIENT_ID, "scope": SCOPE }).to_string();
    let response = post(http, CODE_URL, &body).ok_or(LoginError::Offline)?;
    if response.status != 200 {
        return Err(LoginError::Unexpected);
    }
    let code: CodeResponse =
        serde_json::from_str(&response.body).map_err(|_| LoginError::Unexpected)?;
    if code.verification_uri != VERIFICATION_URI {
        return Err(LoginError::Unexpected);
    }
    Ok(DeviceCode {
        device_code: code.device_code,
        user_code: code.user_code,
        verification_uri: code.verification_uri,
        expires_at: now + code.expires_in * 1000,
        interval_s: code.interval,
    })
}

/// El token de acceso cuando el usuario autoriza. Espera `interval` antes de cada intento y
/// nunca sondea en la caducidad ni después.
pub fn poll(
    http: &dyn GithubHttp,
    clock: &dyn LoginClock,
    code: &DeviceCode,
    cancel: &Cancel,
) -> Result<String, LoginError> {
    let body = serde_json::json!({
        "client_id": CLIENT_ID,
        "device_code": code.device_code,
        "grant_type": GRANT_TYPE,
    })
    .to_string();
    let mut interval_ms = code.interval_s * 1000;
    let mut failures = 0;
    loop {
        let remaining = code.expires_at - clock.now_ms();
        if remaining <= interval_ms as i64 {
            return match clock.wait(remaining.max(0) as u64, cancel) {
                Waited::Cancelled => Err(LoginError::Cancelled),
                Waited::Elapsed => Err(LoginError::Expired),
            };
        }
        if clock.wait(interval_ms, cancel) == Waited::Cancelled {
            return Err(LoginError::Cancelled);
        }
        let response = post(http, TOKEN_URL, &body);
        if cancel.is_cancelled() {
            return Err(LoginError::Cancelled);
        }
        let Some(response) = response else {
            failures += 1;
            if failures >= MAX_CONSECUTIVE_FAILURES {
                return Err(LoginError::Offline);
            }
            continue;
        };
        failures = 0;
        let answer: TokenResponse =
            serde_json::from_str(&response.body).map_err(|_| LoginError::Unexpected)?;
        match (answer.access_token, answer.error.as_deref()) {
            (Some(token), _) => return Ok(token),
            (None, Some("authorization_pending")) => {}
            (None, Some("slow_down")) => interval_ms += SLOW_DOWN_STEP_MS,
            (None, Some("expired_token")) => return Err(LoginError::Expired),
            (None, Some("access_denied")) => return Err(LoginError::Denied),
            _ => return Err(LoginError::Unexpected),
        }
    }
}

/// `None` si falla la red o GitHub responde 5xx: errores transitorios.
fn post(http: &dyn GithubHttp, url: &str, body: &str) -> Option<HttpResponse> {
    let headers: &Headers = &headers_for(url, None);
    match http.post_json(url, headers, body) {
        Ok(response) if response.status < 500 => Some(response),
        Ok(_) | Err(NetError) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::clock::{Cancel, FakeLoginClock};
    use crate::github::http::{FakeGithubHttp, HttpResponse, NetError};

    const T: i64 = 1_765_000_000_000;
    const CODE_URL: &str = "https://github.com/login/device/code";
    const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
    const DEVICE_CODE: &str = include_str!("fixtures/device-code.json");
    const OK: &str = include_str!("fixtures/token-ok.json");
    const PENDING: &str = include_str!("fixtures/token-pending.json");
    const SLOW_DOWN: &str = include_str!("fixtures/token-slow-down.json");
    const EXPIRED: &str = include_str!("fixtures/token-expired.json");
    const DENIED: &str = include_str!("fixtures/token-denied.json");
    const UNKNOWN: &str = include_str!("fixtures/token-unknown.json");

    mod request_code {
        use super::*;

        #[test]
        fn envia_el_client_id_y_los_scopes_sin_secreto() {
            let http = FakeGithubHttp::default().on_post(CODE_URL, 200, DEVICE_CODE);
            request_code(&http, T).unwrap();
            let requests = http.requests();
            assert_eq!(requests.len(), 1);
            assert_eq!(requests[0].url, CODE_URL);
            assert_eq!(
                requests[0].body.as_deref(),
                Some(r#"{"client_id":"Ov23libfMjeskbWAXMVm","scope":"read:user user:email"}"#)
            );
            assert_eq!(
                requests[0].headers,
                vec![
                    ("User-Agent", "AgentBoard".to_string()),
                    ("Accept", "application/json".to_string()),
                ]
            );
        }

        #[test]
        fn un_200_devuelve_el_codigo_con_su_caducidad() {
            let http = FakeGithubHttp::default().on_post(CODE_URL, 200, DEVICE_CODE);
            let code = request_code(&http, T).unwrap();
            assert_eq!(code.device_code, "d1");
            assert_eq!(code.user_code, "WDJB-MJHT");
            assert_eq!(code.verification_uri, "https://github.com/login/device");
            assert_eq!(code.expires_at, T + 900_000);
            assert_eq!(code.interval_s, 5);
        }

        #[test]
        fn el_debug_del_codigo_no_muestra_el_device_code() {
            let http = FakeGithubHttp::default().on_post(CODE_URL, 200, DEVICE_CODE);
            let debug = format!("{:?}", request_code(&http, T).unwrap());
            assert!(!debug.contains("d1"), "{debug}");
            assert!(debug.contains("WDJB-MJHT"), "{debug}");
        }

        #[test]
        fn una_url_de_verificacion_distinta_es_inesperada() {
            for uri in [
                "https://evil.test/device",
                "https://github.com/login/device/",
                "http://github.com/login/device",
            ] {
                let body = DEVICE_CODE.replace("https://github.com/login/device", uri);
                let http = FakeGithubHttp::default().on_post(CODE_URL, 200, &body);
                assert_eq!(
                    request_code(&http, T).unwrap_err(),
                    LoginError::Unexpected,
                    "{uri}"
                );
            }
        }

        #[test]
        fn sin_red_o_con_5xx_es_offline() {
            assert_eq!(
                request_code(&FakeGithubHttp::default(), T).unwrap_err(),
                LoginError::Offline
            );
            for status in [500, 503, 599] {
                let http = FakeGithubHttp::default().on_post(CODE_URL, status, "");
                assert_eq!(request_code(&http, T).unwrap_err(), LoginError::Offline);
            }
        }

        #[test]
        fn un_json_ilegible_u_otro_estado_es_inesperado() {
            for (status, body) in [
                (200, "<html>"),
                (200, r#"{"user_code":"X"}"#),
                (404, DEVICE_CODE),
                (499, DEVICE_CODE),
            ] {
                let http = FakeGithubHttp::default().on_post(CODE_URL, status, body);
                assert_eq!(
                    request_code(&http, T).unwrap_err(),
                    LoginError::Unexpected,
                    "{status} {body}"
                );
            }
        }
    }

    mod poll {
        use super::*;
        use std::sync::Arc;

        fn code(expires_in_ms: i64) -> DeviceCode {
            DeviceCode {
                device_code: "d1".into(),
                user_code: "WDJB-MJHT".into(),
                verification_uri: "https://github.com/login/device".into(),
                expires_at: T + expires_in_ms,
                interval_s: 5,
            }
        }

        fn answers(bodies: &[&'static str]) -> FakeGithubHttp {
            FakeGithubHttp::default()
                .on_post_sequence(TOKEN_URL, bodies.iter().map(|b| Ok((200, *b))).collect())
        }

        fn run(
            http: &FakeGithubHttp,
            code: &DeviceCode,
        ) -> (Result<String, LoginError>, FakeLoginClock) {
            let clock = FakeLoginClock::new(T);
            let result = poll(http, &clock, code, &Cancel::default());
            (result, clock)
        }

        #[test]
        fn pendiente_y_despues_autorizado_sondea_en_t5_y_t10() {
            let http = answers(&[PENDING, OK]);
            let (result, clock) = run(&http, &code(900_000));
            assert_eq!(result, Ok("gho_x".to_string()));
            assert_eq!(clock.waits(), vec![5_000, 5_000]);
            assert_eq!(clock.now_ms(), T + 10_000);
            assert_eq!(http.requests().len(), 2);
        }

        #[test]
        fn el_cuerpo_es_el_del_device_flow_sin_secreto_ni_autorizacion() {
            let http = answers(&[OK]);
            run(&http, &code(900_000)).0.unwrap();
            let request = &http.requests()[0];
            assert_eq!(request.url, TOKEN_URL);
            assert_eq!(
                request.body.as_deref(),
                Some(
                    r#"{"client_id":"Ov23libfMjeskbWAXMVm","device_code":"d1","grant_type":"urn:ietf:params:oauth:grant-type:device_code"}"#
                )
            );
            assert!(!request.headers.iter().any(|(k, _)| *k == "Authorization"));
            assert!(!request.body.as_deref().unwrap().contains("secret"));
        }

        #[test]
        fn slow_down_suma_cinco_segundos_a_los_intentos_siguientes() {
            let http = answers(&[SLOW_DOWN, PENDING, OK]);
            let (result, clock) = run(&http, &code(900_000));
            assert_eq!(result, Ok("gho_x".to_string()));
            assert_eq!(clock.waits(), vec![5_000, 10_000, 10_000]);
            assert_eq!(clock.now_ms(), T + 25_000);
        }

        #[test]
        fn dos_slow_down_acumulan_diez_segundos() {
            let http = answers(&[SLOW_DOWN, SLOW_DOWN, OK]);
            let (_, clock) = run(&http, &code(900_000));
            assert_eq!(clock.waits(), vec![5_000, 10_000, 15_000]);
        }

        #[test]
        fn expired_token_y_access_denied_terminan_sin_mas_peticiones() {
            for (body, error) in [
                (EXPIRED, LoginError::Expired),
                (DENIED, LoginError::Denied),
                (UNKNOWN, LoginError::Unexpected),
                ("no es json", LoginError::Unexpected),
                (r#"{"token_type":"bearer"}"#, LoginError::Unexpected),
            ] {
                let http = answers(&[body, OK]);
                assert_eq!(run(&http, &code(900_000)).0, Err(error), "{body}");
                assert_eq!(http.requests().len(), 1, "{body}");
            }
        }

        #[test]
        fn al_llegar_a_la_caducidad_no_se_sondea_y_termina_caducado() {
            let http = answers(&[PENDING, PENDING, PENDING]);
            let (result, clock) = run(&http, &code(10_000));
            assert_eq!(result, Err(LoginError::Expired));
            assert_eq!(http.requests().len(), 1);
            assert_eq!(clock.waits(), vec![5_000, 5_000]);
            assert_eq!(clock.now_ms(), T + 10_000);
        }

        #[test]
        fn un_intento_un_milisegundo_antes_de_la_caducidad_se_hace() {
            let http = answers(&[PENDING, PENDING, PENDING]);
            let (result, clock) = run(&http, &code(10_001));
            assert_eq!(result, Err(LoginError::Expired));
            assert_eq!(http.requests().len(), 2);
            assert_eq!(clock.waits(), vec![5_000, 5_000, 1]);
            assert_eq!(clock.now_ms(), T + 10_001);
        }

        #[test]
        fn un_codigo_ya_caducado_termina_sin_peticiones() {
            let http = answers(&[OK]);
            let (result, _) = run(&http, &code(0));
            assert_eq!(result, Err(LoginError::Expired));
            assert!(http.requests().is_empty());
        }

        #[test]
        fn un_codigo_caducado_hace_tiempo_no_espera() {
            let http = answers(&[OK]);
            let (result, clock) = run(&http, &code(-60_000));
            assert_eq!(result, Err(LoginError::Expired));
            assert_eq!(clock.waits(), vec![0]);
        }

        #[test]
        fn fallos_de_red_aislados_se_reintentan_y_tres_seguidos_son_offline() {
            let http = FakeGithubHttp::default().on_post_sequence(
                TOKEN_URL,
                vec![
                    Err(NetError),
                    Ok((200, PENDING)),
                    Err(NetError),
                    Ok((502, "")),
                    Err(NetError),
                    Ok((200, OK)),
                ],
            );
            let (result, _) = run(&http, &code(900_000));
            assert_eq!(result, Err(LoginError::Offline));
            assert_eq!(http.requests().len(), 5);
        }

        #[test]
        fn dos_fallos_seguidos_no_bastan_para_offline() {
            let http = FakeGithubHttp::default()
                .on_post_sequence(TOKEN_URL, vec![Err(NetError), Ok((500, "")), Ok((200, OK))]);
            assert_eq!(run(&http, &code(900_000)).0, Ok("gho_x".to_string()));
        }

        #[test]
        fn cancelado_antes_de_la_espera_no_hace_peticiones() {
            let http = answers(&[OK]);
            let clock = FakeLoginClock::new(T);
            let cancel = Cancel::default();
            cancel.cancel();
            assert_eq!(
                poll(&http, &clock, &code(900_000), &cancel),
                Err(LoginError::Cancelled)
            );
            assert_eq!(
                poll(&http, &clock, &code(3_000), &cancel),
                Err(LoginError::Cancelled)
            );
            assert!(http.requests().is_empty());
        }

        /// Cancela en cuanto recibe la primera petición, como si el usuario pulsara «Cancelar»
        /// mientras el sondeo espera su siguiente intervalo.
        struct CancelAfterFirst {
            inner: FakeGithubHttp,
            cancel: Arc<Cancel>,
        }

        impl GithubHttp for CancelAfterFirst {
            fn get(&self, url: &str, headers: &Headers) -> Result<HttpResponse, NetError> {
                self.inner.get(url, headers)
            }
            fn post_json(
                &self,
                url: &str,
                headers: &Headers,
                body: &str,
            ) -> Result<HttpResponse, NetError> {
                self.cancel.cancel();
                self.inner.post_json(url, headers, body)
            }
            fn get_bytes(
                &self,
                url: &str,
                headers: &Headers,
            ) -> Result<crate::github::http::BinaryResponse, NetError> {
                self.inner.get_bytes(url, headers)
            }
        }

        #[test]
        fn cancelar_durante_el_post_no_devuelve_el_token() {
            let cancel = Arc::new(Cancel::default());
            let http = CancelAfterFirst {
                inner: answers(&[OK]),
                cancel: cancel.clone(),
            };
            assert_eq!(
                poll(&http, &FakeLoginClock::new(T), &code(900_000), &cancel),
                Err(LoginError::Cancelled)
            );
        }

        #[test]
        fn cancelar_durante_la_espera_termina_sin_mas_peticiones() {
            let cancel = Arc::new(Cancel::default());
            let http = CancelAfterFirst {
                inner: answers(&[PENDING, OK]),
                cancel: cancel.clone(),
            };
            let clock = FakeLoginClock::new(T);
            assert_eq!(
                poll(&http, &clock, &code(900_000), &cancel),
                Err(LoginError::Cancelled)
            );
            assert_eq!(http.inner.requests().len(), 1);
        }
    }

    #[test]
    fn los_errores_se_muestran_en_snake_case() {
        let all = [
            (LoginError::Expired, "expired"),
            (LoginError::Denied, "denied"),
            (LoginError::Offline, "offline"),
            (LoginError::Cancelled, "cancelled"),
            (LoginError::Unauthorized, "unauthorized"),
            (LoginError::Keychain, "keychain"),
            (LoginError::Unexpected, "unexpected"),
        ];
        for (error, text) in all {
            assert_eq!(error.to_string(), text);
        }
    }

    #[test]
    fn la_url_de_revocacion_usa_el_client_id() {
        assert_eq!(
            revoke_url(),
            "https://github.com/settings/connections/applications/Ov23libfMjeskbWAXMVm"
        );
    }

    /// Endpoint público real sin autenticación: solo pide un código (no inicia sesión con
    /// ninguna cuenta). Manual: `cargo test --lib codigo_real -- --ignored`.
    #[test]
    #[ignore = "usa la red real"]
    fn codigo_real_de_github() {
        let http = crate::github::http::ReqwestGithubHttp::new();
        let code = request_code(&http, 0).expect("código de dispositivo");
        assert_eq!(code.verification_uri, VERIFICATION_URI);
        assert!(code.interval_s >= 1);
    }
}
