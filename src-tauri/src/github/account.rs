//! Casos de uso de la cuenta de GitHub: conectar, consultar, desconectar y migrar el token
//! antiguo. Orquestan la identidad, el almacén de credenciales y los ajustes.

use super::cache::{remove_disk_cache, MemoryCache};
use super::device::{revoke_url, LoginError};
use super::http::GithubHttp;
use super::identity::{self, Identity};
use super::secrets::SecretStore;
use crate::settings::{self, load_from};
use serde::Serialize;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

static ACCOUNT: Mutex<()> = Mutex::new(());

fn lock_account() -> MutexGuard<'static, ()> {
    ACCOUNT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Cuenta conectada tal y como la recibe la interfaz.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubAccount {
    pub login: String,
    pub emails: Vec<String>,
}

/// Tras consultar la identidad, guarda el token en el almacén y la identidad en los ajustes.
/// Si algo falla no queda nada guardado de la cuenta.
pub fn complete_login(
    store: &dyn SecretStore,
    settings_path: &Path,
    token: &str,
    identity: Identity,
) -> Result<GithubAccount, LoginError> {
    let _guard = lock_account();
    store.set(token).map_err(|_| LoginError::Keychain)?;
    save_identity(settings_path, identity).inspect_err(|_| {
        let _ = store.delete();
    })
}

/// `None` sin token en el almacén (o si falla). Con token pero sin emails guardados, completa la
/// identidad; si eso falla, sigue conectada con los emails vacíos.
pub fn account_status(
    http: &dyn GithubHttp,
    store: &dyn SecretStore,
    settings_path: &Path,
) -> Option<GithubAccount> {
    let (token, settings) = {
        let _guard = lock_account();
        (store.get().ok().flatten()?, load_from(settings_path))
    };
    if let (Some(login), false) = (&settings.github_user, settings.github_emails.is_empty()) {
        return Some(GithubAccount {
            login: login.clone(),
            emails: settings.github_emails,
        });
    }
    let identity = identity::fetch(http, &token).ok();
    let _guard = lock_account();
    if store.get().ok().flatten().as_deref() != Some(token.as_str()) {
        return None;
    }
    identity
        .and_then(|identity| save_identity(settings_path, identity).ok())
        .or(Some(GithubAccount {
            login: settings.github_user.unwrap_or_default(),
            emails: Vec::new(),
        }))
}

/// Borra el token, la cuenta de los ajustes y las cachés del perfil; devuelve la URL para
/// revocar la app en GitHub. Si el token no se puede borrar no cambia nada.
pub fn logout(
    store: &dyn SecretStore,
    settings_path: &Path,
    data_dir: Option<&Path>,
    memory: &MemoryCache,
) -> Result<String, LoginError> {
    let _guard = lock_account();
    store.delete().map_err(|_| LoginError::Keychain)?;
    if settings::update(settings_path, |settings| {
        settings.github_user = None;
        settings.github_emails.clear();
        Ok(())
    })
    .is_err()
    {
        tracing::warn!("no se pudo quitar la cuenta de GitHub de los ajustes");
    }
    if let Some(dir) = data_dir {
        if remove_disk_cache(dir).is_err() {
            tracing::warn!("no se pudo borrar la caché del perfil de GitHub");
        }
    }
    memory.clear();
    Ok(revoke_url())
}

fn save_identity(settings_path: &Path, identity: Identity) -> Result<GithubAccount, LoginError> {
    settings::update(settings_path, |settings| {
        settings.github_user = Some(identity.login.clone());
        settings.github_emails.clone_from(&identity.emails);
        Ok(())
    })
    .map_err(|_| LoginError::Unexpected)?;
    Ok(GithubAccount {
        login: identity.login,
        emails: identity.emails,
    })
}

/// Mueve un `githubToken` en texto plano de `settings.json` al almacén y lo borra del archivo,
/// aunque el almacén falle: no se dejan secretos en disco. Sin token no toca el archivo.
pub fn migrate_plaintext_token(store: &dyn SecretStore, settings_path: &Path) {
    let _guard = lock_account();
    if let Err(error) = settings::migrate_legacy_token(settings_path, |token| {
        if store.set(token).is_err() {
            tracing::warn!(
                "no se pudo guardar el token de GitHub en el almacén de credenciales; la cuenta queda desconectada"
            );
        }
    }) {
        tracing::warn!(%error, "no se pudo quitar el token de GitHub de los ajustes");
    }
}

#[cfg(test)]
pub(crate) mod capture {
    use std::sync::{Arc, Mutex};

    /// Registros de `tracing` al nivel más detallado escritos mientras corre `f`.
    pub fn logs(f: impl FnOnce()) -> String {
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

        let captured = Captured::default();
        let writer = captured.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, f);
        let bytes = captured.0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;
    use crate::github::secrets::{MemorySecretStore, SecretStore};

    const OLD: &str = r##"{
  "language": "fr",
  "monthlyBudget": 40.0,
  "accent": "#3cc7c0",
  "githubUser": "octocat",
  "githubToken": "ghp_x"
}"##;

    fn file_with(content: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, content).unwrap();
        (dir, path)
    }

    fn json(path: &std::path::Path) -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn el_token_antiguo_pasa_al_almacen_y_desaparece_del_archivo() {
        let (_dir, path) = file_with(OLD);
        let store = MemorySecretStore::default();
        migrate_plaintext_token(&store, &path);
        assert_eq!(store.get(), Ok(Some("ghp_x".to_string())));
        assert_eq!(
            json(&path),
            serde_json::json!({
                "language": "fr",
                "monthlyBudget": 40.0,
                "accent": "#3cc7c0",
                "githubUser": "octocat"
            })
        );
    }

    #[test]
    fn sin_almacen_el_token_se_borra_igualmente_y_se_avisa_sin_el_valor() {
        let (_dir, path) = file_with(OLD);
        let store = MemorySecretStore::failing();
        let logs = super::capture::logs(|| migrate_plaintext_token(&store, &path));
        let file = std::fs::read_to_string(&path).unwrap();
        assert!(!file.contains("ghp_x"), "{file}");
        assert!(!file.contains("githubToken"), "{file}");
        store.fail(false);
        assert_eq!(store.get(), Ok(None));
        assert!(logs.contains("WARN"), "{logs}");
        assert!(!logs.contains("ghp_x"), "{logs}");
    }

    #[test]
    fn sin_token_el_archivo_no_se_toca() {
        for content in [
            r#"{"language":"es"}"#,
            r#"{"language":"es","githubToken":null}"#,
            r#"{"language":"es","githubToken":"  "}"#,
        ] {
            let (_dir, path) = file_with(content);
            let before = std::fs::metadata(&path).unwrap().modified().unwrap();
            let store = MemorySecretStore::default();
            std::thread::sleep(std::time::Duration::from_millis(15));
            migrate_plaintext_token(&store, &path);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), content);
            assert_eq!(
                std::fs::metadata(&path).unwrap().modified().unwrap(),
                before
            );
            assert_eq!(store.get(), Ok(None), "{content}");
        }
    }

    #[test]
    fn sin_archivo_o_ilegible_no_falla_ni_crea_nada() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("settings.json");
        migrate_plaintext_token(&MemorySecretStore::default(), &missing);
        assert!(!missing.exists());
        let (_dir, path) = file_with("no es json ghp_x");
        migrate_plaintext_token(&MemorySecretStore::default(), &path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "no es json ghp_x");
    }

    #[test]
    fn una_segunda_ejecucion_no_cambia_nada() {
        let (_dir, path) = file_with(OLD);
        let store = MemorySecretStore::default();
        migrate_plaintext_token(&store, &path);
        let after_first = std::fs::read_to_string(&path).unwrap();
        migrate_plaintext_token(&store, &path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), after_first);
        assert_eq!(store.get(), Ok(Some("ghp_x".to_string())));
    }
}

#[cfg(test)]
mod account_tests {
    use super::*;

    fn login(
        http: &dyn GithubHttp,
        store: &dyn SecretStore,
        settings_path: &Path,
        token: &str,
    ) -> Result<GithubAccount, LoginError> {
        super::complete_login(store, settings_path, token, identity::fetch(http, token)?)
    }

    use crate::github::cache::{CachedProfile, MemoryCache, ProfileCache};
    use crate::github::device::LoginError;
    use crate::github::http::FakeGithubHttp;
    use crate::github::secrets::MemorySecretStore;
    use crate::settings::{load_from, save_to, Settings};

    const USER_URL: &str = "https://api.github.com/user";
    const EMAILS_URL: &str = "https://api.github.com/user/emails";
    const USER: &str = include_str!("fixtures/user.json");
    const EMAILS: &str = include_str!("fixtures/user-emails.json");
    const NOREPLY: &str = "583231+octocat@users.noreply.github.com";

    fn identity_ok() -> FakeGithubHttp {
        FakeGithubHttp::default()
            .on_get(USER_URL, 200, USER)
            .on_get(EMAILS_URL, 200, EMAILS)
    }

    fn octocat_emails() -> Vec<String> {
        vec![NOREPLY.into(), "beta@x.com".into(), "octo@x.com".into()]
    }

    struct Folder {
        _dir: tempfile::TempDir,
        data: std::path::PathBuf,
        settings: std::path::PathBuf,
    }

    fn folder(settings: Settings) -> Folder {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().to_path_buf();
        let path = data.join("settings.json");
        save_to(&path, &settings).unwrap();
        Folder {
            _dir: dir,
            data,
            settings: path,
        }
    }

    fn connected() -> Settings {
        Settings {
            accent: "#3cc7c0".into(),
            github_user: Some("octocat".into()),
            github_emails: vec!["yo@x.com".into()],
            ..Settings::default()
        }
    }

    fn other_settings() -> Settings {
        Settings {
            accent: "#3cc7c0".into(),
            ..Settings::default()
        }
    }

    mod complete_login {
        use super::*;

        #[test]
        fn guarda_el_token_en_el_almacen_y_la_identidad_en_los_ajustes() {
            let f = folder(other_settings());
            let store = MemorySecretStore::default();
            let account = login(&identity_ok(), &store, &f.settings, "gho_x").unwrap();
            assert_eq!(
                account,
                GithubAccount {
                    login: "octocat".into(),
                    emails: octocat_emails(),
                }
            );
            assert_eq!(store.get(), Ok(Some("gho_x".to_string())));
            let saved = load_from(&f.settings);
            assert_eq!(saved.github_user.as_deref(), Some("octocat"));
            assert_eq!(saved.github_emails, octocat_emails());
            assert_eq!(saved.accent, "#3cc7c0");
            assert!(!std::fs::read_to_string(&f.settings)
                .unwrap()
                .contains("gho_x"));
        }

        #[test]
        fn sin_almacen_falla_con_keychain_y_los_ajustes_no_cambian() {
            let f = folder(other_settings());
            let before = std::fs::read_to_string(&f.settings).unwrap();
            let store = MemorySecretStore::failing();
            assert_eq!(
                login(&identity_ok(), &store, &f.settings, "gho_x"),
                Err(LoginError::Keychain)
            );
            assert_eq!(std::fs::read_to_string(&f.settings).unwrap(), before);
        }

        #[test]
        fn si_los_ajustes_no_se_pueden_guardar_el_token_se_retira() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            std::fs::write(&path, r#"{"accent":"no es un color"}"#).unwrap();
            let store = MemorySecretStore::default();
            assert_eq!(
                login(&identity_ok(), &store, &path, "gho_x"),
                Err(LoginError::Unexpected)
            );
            assert_eq!(store.get(), Ok(None));
        }

        #[test]
        fn si_la_identidad_falla_no_se_guarda_nada() {
            for (http, error) in [
                (
                    FakeGithubHttp::default().on_get(USER_URL, 401, "{}"),
                    LoginError::Unauthorized,
                ),
                (FakeGithubHttp::default(), LoginError::Offline),
            ] {
                let f = folder(other_settings());
                let before = std::fs::read_to_string(&f.settings).unwrap();
                let store = MemorySecretStore::default();
                assert_eq!(login(&http, &store, &f.settings, "gho_x"), Err(error));
                assert_eq!(store.get(), Ok(None));
                assert_eq!(std::fs::read_to_string(&f.settings).unwrap(), before);
            }
        }
    }

    mod account_status {
        use super::*;

        #[test]
        fn sin_token_esta_desconectada_aunque_haya_usuario() {
            let f = folder(connected());
            let http = identity_ok();
            assert_eq!(
                account_status(&http, &MemorySecretStore::default(), &f.settings),
                None
            );
            assert!(http.requests().is_empty());
        }

        #[test]
        fn con_token_y_emails_esta_conectada_sin_red() {
            let f = folder(connected());
            let http = FakeGithubHttp::default();
            assert_eq!(
                account_status(&http, &MemorySecretStore::with("gho_x"), &f.settings),
                Some(GithubAccount {
                    login: "octocat".into(),
                    emails: vec!["yo@x.com".into()],
                })
            );
            assert!(http.requests().is_empty());
        }

        #[test]
        fn con_token_sin_emails_completa_la_identidad_y_la_guarda() {
            let f = folder(other_settings());
            let account = account_status(
                &identity_ok(),
                &MemorySecretStore::with("gho_x"),
                &f.settings,
            );
            assert_eq!(
                account,
                Some(GithubAccount {
                    login: "octocat".into(),
                    emails: octocat_emails(),
                })
            );
            let saved = load_from(&f.settings);
            assert_eq!(saved.github_user.as_deref(), Some("octocat"));
            assert_eq!(saved.github_emails, octocat_emails());
            assert_eq!(saved.accent, "#3cc7c0");
        }

        #[test]
        fn si_completar_falla_esta_conectada_con_emails_vacios() {
            let f = folder(Settings {
                github_user: Some("octocat".into()),
                ..Settings::default()
            });
            assert_eq!(
                account_status(
                    &FakeGithubHttp::default(),
                    &MemorySecretStore::with("gho_x"),
                    &f.settings
                ),
                Some(GithubAccount {
                    login: "octocat".into(),
                    emails: vec![],
                })
            );
            assert!(load_from(&f.settings).github_emails.is_empty());
        }

        #[test]
        fn un_almacen_que_falla_deja_la_cuenta_desconectada() {
            let f = folder(connected());
            assert_eq!(
                account_status(&identity_ok(), &MemorySecretStore::failing(), &f.settings),
                None
            );
        }
    }

    mod logout {
        use super::*;

        fn cached() -> CachedProfile {
            CachedProfile {
                login: "octocat".into(),
                fetched_at: 1,
                profile: crate::github::GithubProfile {
                    login: "octocat".into(),
                    name: None,
                    bio: None,
                    public_repos: 0,
                    followers: 0,
                    days: vec![],
                    total_last_year: 0,
                    current_streak: 0,
                    longest_streak: 0,
                    approximate: false,
                    fetched_at: 1,
                    stale: false,
                    avatar_data_url: None,
                },
                avatar_url: None,
                user_etag: None,
            }
        }

        #[test]
        fn borra_token_cuenta_y_caches_y_devuelve_la_url_de_revocacion() {
            let f = folder(connected());
            let disk = crate::github::cache::DiskCache::new(&f.data);
            disk.save(&cached()).unwrap();
            let memory = MemoryCache::default();
            memory.save(&cached()).unwrap();
            let store = MemorySecretStore::with("gho_x");
            assert_eq!(
                logout(&store, &f.settings, Some(&f.data), &memory),
                Ok(
                    "https://github.com/settings/connections/applications/Ov23libfMjeskbWAXMVm"
                        .to_string()
                )
            );
            assert_eq!(store.get(), Ok(None));
            let saved = load_from(&f.settings);
            assert_eq!(saved.github_user, None);
            assert!(saved.github_emails.is_empty());
            assert_eq!(saved.accent, "#3cc7c0");
            assert!(!f.data.join("github-cache.json").exists());
            assert_eq!(memory.load(), None);
        }

        #[test]
        fn sin_carpeta_de_datos_vacia_la_memoria_igualmente() {
            let f = folder(connected());
            let memory = MemoryCache::default();
            memory.save(&cached()).unwrap();
            logout(
                &MemorySecretStore::with("gho_x"),
                &f.settings,
                None,
                &memory,
            )
            .unwrap();
            assert_eq!(memory.load(), None);
        }

        #[test]
        fn si_el_almacen_falla_no_cambia_nada() {
            let f = folder(connected());
            let disk = crate::github::cache::DiskCache::new(&f.data);
            disk.save(&cached()).unwrap();
            let before = std::fs::read_to_string(&f.settings).unwrap();
            let memory = MemoryCache::default();
            memory.save(&cached()).unwrap();
            assert_eq!(
                logout(
                    &MemorySecretStore::failing(),
                    &f.settings,
                    Some(&f.data),
                    &memory
                ),
                Err(LoginError::Keychain)
            );
            assert_eq!(std::fs::read_to_string(&f.settings).unwrap(), before);
            assert!(f.data.join("github-cache.json").exists());
            assert!(memory.load().is_some());
        }
    }

    /// Un inicio de sesión completo, uno fallido y una desconexión con registros al nivel más
    /// detallado: ni el token ni el `device_code` aparecen en registros, archivos ni errores.
    #[test]
    fn los_secretos_no_salen_a_registros_archivos_ni_errores() {
        use crate::github::clock::{Cancel, FakeLoginClock};
        use crate::github::device;

        const CODE_URL: &str = "https://github.com/login/device/code";
        const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
        let f = folder(other_settings());
        let store = MemorySecretStore::default();
        let mut errors = Vec::new();
        let logs = super::capture::logs(|| {
            tracing::trace!("inicio de la captura");
            let ok = identity_ok()
                .on_post(CODE_URL, 200, include_str!("fixtures/device-code.json"))
                .on_post(TOKEN_URL, 200, include_str!("fixtures/token-ok.json"));
            let code = device::request_code(&ok, 0).unwrap();
            let token =
                device::poll(&ok, &FakeLoginClock::new(0), &code, &Cancel::default()).unwrap();
            login(&ok, &store, &f.settings, &token).unwrap();
            errors.push(format!("{code:?}"));

            let denied = FakeGithubHttp::default()
                .on_post(CODE_URL, 200, include_str!("fixtures/device-code.json"))
                .on_post(TOKEN_URL, 200, include_str!("fixtures/token-denied.json"))
                .on_get(USER_URL, 401, r#"{"message":"Bad credentials gho_x"}"#);
            let code = device::request_code(&denied, 0).unwrap();
            let failed = device::poll(&denied, &FakeLoginClock::new(0), &code, &Cancel::default())
                .unwrap_err();
            errors.push(format!("{failed} {failed:?}"));
            let unauthorized =
                login(&denied, &MemorySecretStore::failing(), &f.settings, "gho_x").unwrap_err();
            errors.push(format!("{unauthorized} {unauthorized:?}"));
            let keychain =
                login(&ok, &MemorySecretStore::failing(), &f.settings, "gho_x").unwrap_err();
            errors.push(format!("{keychain} {keychain:?}"));
            account_status(&ok, &store, &f.settings);
            let revoke = logout(&store, &f.settings, Some(&f.data), &MemoryCache::default());
            errors.push(format!("{revoke:?}"));
        });
        assert!(logs.contains("inicio de la captura"), "{logs}");
        for secret in ["gho_x", "\"d1\"", "d1,"] {
            assert!(!logs.contains(secret), "{secret}: {logs}");
            for error in &errors {
                assert!(!error.contains(secret), "{secret}: {error}");
            }
        }
        for file in std::fs::read_dir(&f.data).unwrap() {
            let content = std::fs::read_to_string(file.unwrap().path()).unwrap_or_default();
            assert!(!content.contains("gho_x"), "{content}");
            assert!(!content.contains("d1"), "{content}");
        }
    }
}
