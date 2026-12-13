//! Puerto del almacén de credenciales del sistema donde vive el token de GitHub.

/// Fallo del almacén. Sin mensaje: el error de `keyring` podría incluir el valor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecretError;

impl std::fmt::Display for SecretError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("almacén de credenciales no disponible")
    }
}

pub trait SecretStore: Send + Sync {
    fn get(&self) -> Result<Option<String>, SecretError>;
    fn set(&self, value: &str) -> Result<(), SecretError>;
    /// Sin entrada no es error.
    fn delete(&self) -> Result<(), SecretError>;
}

pub const SERVICE: &str = "dev.renzoramos.agentboard";
const USER: &str = "github";

/// Entrada propia de AgentBoard en el almacén nativo (Windows, macOS o Secret Service).
pub struct KeyringStore {
    service: &'static str,
    user: &'static str,
}

impl Default for KeyringStore {
    fn default() -> Self {
        Self::with_entry(SERVICE, USER)
    }
}

impl KeyringStore {
    pub(crate) fn with_entry(service: &'static str, user: &'static str) -> Self {
        Self { service, user }
    }

    fn entry(&self) -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(self.service, self.user).map_err(|_| SecretError)
    }
}

impl SecretStore for KeyringStore {
    fn get(&self) -> Result<Option<String>, SecretError> {
        match self.entry()?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(SecretError),
        }
    }

    fn set(&self, value: &str) -> Result<(), SecretError> {
        self.entry()?.set_password(value).map_err(|_| SecretError)
    }

    fn delete(&self) -> Result<(), SecretError> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(SecretError),
        }
    }
}

#[cfg(test)]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex, MutexGuard,
};

/// Almacén en memoria; `fail(true)` simula un almacén no disponible.
#[cfg(test)]
#[derive(Default)]
pub struct MemorySecretStore {
    value: Mutex<Option<String>>,
    failing: AtomicBool,
}

#[cfg(test)]
impl MemorySecretStore {
    pub fn with(value: &str) -> Self {
        let store = Self::default();
        *store.value.lock().unwrap() = Some(value.to_string());
        store
    }

    pub fn failing() -> Self {
        let store = Self::default();
        store.fail(true);
        store
    }

    pub fn fail(&self, failing: bool) {
        self.failing.store(failing, Ordering::SeqCst);
    }

    fn slot(&self) -> Result<MutexGuard<'_, Option<String>>, SecretError> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(SecretError);
        }
        Ok(self.value.lock().unwrap())
    }
}

#[cfg(test)]
impl SecretStore for MemorySecretStore {
    fn get(&self) -> Result<Option<String>, SecretError> {
        Ok(self.slot()?.clone())
    }

    fn set(&self, value: &str) -> Result<(), SecretError> {
        *self.slot()? = Some(value.to_string());
        Ok(())
    }

    fn delete(&self) -> Result<(), SecretError> {
        *self.slot()? = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_entrada_get_devuelve_none() {
        assert_eq!(MemorySecretStore::default().get(), Ok(None));
    }

    #[test]
    fn set_y_get_devuelven_el_valor() {
        let store = MemorySecretStore::default();
        store.set("gho_x").unwrap();
        assert_eq!(store.get(), Ok(Some("gho_x".to_string())));
        store.set("gho_y").unwrap();
        assert_eq!(store.get(), Ok(Some("gho_y".to_string())));
    }

    #[test]
    fn delete_sin_entrada_no_falla_y_con_entrada_la_borra() {
        let store = MemorySecretStore::default();
        assert_eq!(store.delete(), Ok(()));
        store.set("gho_x").unwrap();
        assert_eq!(store.delete(), Ok(()));
        assert_eq!(store.get(), Ok(None));
    }

    #[test]
    fn en_modo_falla_todas_las_operaciones_dan_error() {
        let store = MemorySecretStore::failing();
        assert_eq!(store.get(), Err(SecretError));
        assert_eq!(store.set("gho_x"), Err(SecretError));
        assert_eq!(store.delete(), Err(SecretError));
    }

    #[test]
    fn el_modo_falla_conserva_el_valor_guardado_sin_exponerlo() {
        let store = MemorySecretStore::with("gho_x");
        store.fail(true);
        assert_eq!(store.get(), Err(SecretError));
        store.fail(false);
        assert_eq!(store.get(), Ok(Some("gho_x".to_string())));
    }

    #[test]
    fn el_error_no_contiene_el_valor() {
        let store = MemorySecretStore::failing();
        let error = store.set("gho_x").unwrap_err();
        assert_eq!(format!("{error:?}"), "SecretError");
        assert!(!error.to_string().contains("gho_x"));
    }

    /// Almacén real del sistema con una entrada de prueba propia (nunca la de la app). Manual:
    /// `cargo test --lib almacen_real -- --ignored`.
    #[test]
    #[ignore = "usa el almacén de credenciales real del sistema"]
    fn almacen_real_ida_y_vuelta() {
        let store = KeyringStore::with_entry(SERVICE, "agentboard-test-ida-y-vuelta");
        store.set("gho_prueba").expect("guardar");
        // Otra instancia: si el almacén fuera el simulado en memoria de `keyring` no lo vería.
        let other = KeyringStore::with_entry(SERVICE, "agentboard-test-ida-y-vuelta");
        assert_eq!(other.get(), Ok(Some("gho_prueba".to_string())));
        other.delete().expect("borrar");
        assert_eq!(store.get(), Ok(None));
    }
}
