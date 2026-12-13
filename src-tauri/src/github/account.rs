//! Casos de uso de la cuenta de GitHub: conectar, consultar, desconectar y migrar el token
//! antiguo. Orquestan la identidad, el almacén de credenciales y los ajustes.

use super::secrets::SecretStore;
use std::path::Path;

const TOKEN_FIELD: &str = "githubToken";

/// Mueve un `githubToken` en texto plano de `settings.json` al almacén y lo borra del archivo,
/// aunque el almacén falle: no se dejan secretos en disco. Sin token no toca el archivo.
pub fn migrate_plaintext_token(store: &dyn SecretStore, settings_path: &Path) {
    let Ok(text) = std::fs::read_to_string(settings_path) else {
        return;
    };
    let Ok(serde_json::Value::Object(mut fields)) = serde_json::from_str(&text) else {
        return;
    };
    let token = match fields.get(TOKEN_FIELD) {
        Some(serde_json::Value::String(t)) if !t.trim().is_empty() => t.clone(),
        _ => return,
    };
    if store.set(&token).is_err() {
        tracing::warn!(
            "no se pudo guardar el token de GitHub en el almacén de credenciales; la cuenta queda desconectada"
        );
    }
    fields.remove(TOKEN_FIELD);
    let written = serde_json::to_string_pretty(&fields)
        .map_err(std::io::Error::other)
        .and_then(|json| std::fs::write(settings_path, json));
    if written.is_err() {
        tracing::warn!("no se pudo quitar el token de GitHub de los ajustes");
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
