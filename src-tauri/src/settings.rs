//! Preferencias del usuario en `settings.json` dentro de la carpeta de configuración
//! (`~/.config/agentboard/` en Linux). Lo demás que la app escribe es la caché reconstruible de
//! `db` (salvo con «Solo memoria»).

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

static SETTINGS_FILE: Mutex<()> = Mutex::new(());

/// Sin `deny_unknown_fields`: un `settings.json` antiguo con campos retirados (como
/// `priceOverrides`) se sigue leyendo; esos campos se ignoran y no se vuelven a escribir.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// `system`, `es`, `en`, `pt` o `fr`.
    #[serde(default = "default_system")]
    pub language: String,
    /// Presupuesto mensual en USD; `None` = sin presupuesto.
    pub monthly_budget: Option<f64>,
    /// Presupuesto del día local en USD; `None` = sin presupuesto.
    pub daily_budget: Option<f64>,
    /// Presupuestos mensuales de un proyecto o un agente.
    pub budgets: Vec<ScopedBudget>,
    /// Avisar al llegar al 80 % de un presupuesto.
    #[serde(default = "yes")]
    pub alert_at_80: bool,
    /// Avisar al llegar al 100 % de un presupuesto.
    #[serde(default = "yes")]
    pub alert_at_100: bool,
    /// La bandeja muestra también el gasto de hoy.
    pub tray_shows_today: bool,
    /// No guardar la caché en disco: los datos viven solo en memoria y al abrir la app se
    /// vuelven a leer todos los logs.
    pub memory_only: bool,
    /// Conservar en la caché lo leído de logs que luego se borran (o de sesiones que OpenCode
    /// elimina) en vez de retirarlo; «Reconstruir caché» lo pierde igualmente.
    pub keep_history: bool,
    /// Color de acento de la interfaz en `#RRGGBB`.
    #[serde(default = "default_accent")]
    pub accent: String,
    /// `piedra` u `oscuro`. Un archivo sin el campo es de antes de que hubiera temas: `oscuro`.
    #[serde(default = "legacy_theme")]
    pub theme: String,
    /// Login de la cuenta de GitHub conectada; solo lo cambian los comandos de la cuenta.
    pub github_user: Option<String>,
    /// Emails verificados y noreply de la cuenta, en minúsculas: identifican los commits propios.
    pub github_emails: Vec<String>,
    /// Token en texto plano de versiones anteriores: se lee para migrarlo al almacén de
    /// credenciales del sistema y nunca se vuelve a escribir.
    #[serde(skip_serializing)]
    pub github_token: Option<String>,
}

/// A mano para que el token nunca acabe en logs ni en mensajes de error.
impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("language", &self.language)
            .field("monthly_budget", &self.monthly_budget)
            .field("daily_budget", &self.daily_budget)
            .field("budgets", &self.budgets)
            .field("alert_at_80", &self.alert_at_80)
            .field("alert_at_100", &self.alert_at_100)
            .field("tray_shows_today", &self.tray_shows_today)
            .field("memory_only", &self.memory_only)
            .field("keep_history", &self.keep_history)
            .field("accent", &self.accent)
            .field("theme", &self.theme)
            .field("github_user", &self.github_user)
            .field("github_emails", &self.github_emails)
            .field("github_token", &MaskedToken(self.github_token.is_some()))
            .finish()
    }
}

struct MaskedToken(bool);

impl std::fmt::Debug for MaskedToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0 { "\"***\"" } else { "None" })
    }
}

pub const DEFAULT_ACCENT: &str = "#f2a33a";
/// Acento que recorre el círculo cromático poco a poco.
pub const RAINBOW_ACCENT: &str = "rainbow";
/// Acento y tema de una instalación nueva, sin `settings.json`.
const NEW_INSTALL_ACCENT: &str = "#ffffff";
const NEW_INSTALL_THEME: &str = "piedra";
const LEGACY_THEME: &str = "oscuro";
const THEMES: [&str; 2] = [NEW_INSTALL_THEME, LEGACY_THEME];

fn default_accent() -> String {
    DEFAULT_ACCENT.into()
}

fn legacy_theme() -> String {
    LEGACY_THEME.into()
}

/// Lo que se lee de una instalación que ya existía: sin `settings.json` una vez arrancada la app
/// (una nueva recibe su semilla en [`load_at_startup`]) o con uno dañado o ilegible.
fn existing_install() -> Settings {
    Settings {
        accent: default_accent(),
        theme: legacy_theme(),
        ..Settings::default()
    }
}

fn yes() -> bool {
    true
}

/// Presupuesto mensual acotado a un proyecto (`key` = raíz del repo) o a un agente (`key` = id).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScopedBudget {
    /// `project` o `agent`.
    pub kind: String,
    pub key: String,
    /// Nombre para mostrar (el proyecto o agente puede no estar cargado).
    pub label: String,
    pub monthly: f64,
}

fn default_system() -> String {
    "system".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: default_system(),
            monthly_budget: None,
            daily_budget: None,
            budgets: Vec::new(),
            alert_at_80: true,
            alert_at_100: true,
            tray_shows_today: false,
            memory_only: false,
            keep_history: false,
            accent: NEW_INSTALL_ACCENT.into(),
            theme: NEW_INSTALL_THEME.into(),
            github_user: None,
            github_emails: Vec::new(),
            github_token: None,
        }
    }
}

impl Settings {
    /// Usuario y token vacíos (o solo espacios) equivalen a no tenerlos.
    pub fn normalized(mut self) -> Self {
        let blank_to_none = |v: Option<String>| v.filter(|x| !x.trim().is_empty());
        self.github_user = blank_to_none(self.github_user);
        self.github_token = blank_to_none(self.github_token);
        self
    }

    /// Política de la ingesta con lo leído de logs que desaparecen.
    pub fn retention(&self) -> crate::ingest::Retention {
        if self.keep_history {
            crate::ingest::Retention::KeepHistory
        } else {
            crate::ingest::Retention::FollowLogs
        }
    }

    /// Un tema que esta versión no conoce (como el `dark` de versiones antiguas) se lee como el
    /// de siempre, sin tocar el archivo; guardarlo sí se rechaza en `validate`.
    fn with_known_theme(mut self) -> Self {
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = legacy_theme();
        }
        self
    }

    pub fn validate(&self) -> Result<()> {
        if self.accent != RAINBOW_ACCENT && !is_hex_color(&self.accent) {
            bail!("color de acento no válido");
        }
        if !THEMES.contains(&self.theme.as_str()) {
            bail!("tema no válido");
        }
        if self
            .github_user
            .as_deref()
            .is_some_and(|u| !is_github_login(u))
        {
            bail!("usuario de GitHub no válido");
        }
        if !matches!(self.language.as_str(), "system" | "es" | "en" | "pt" | "fr") {
            bail!("idioma desconocido: {}", self.language);
        }
        for b in [self.monthly_budget, self.daily_budget]
            .into_iter()
            .flatten()
        {
            if !b.is_finite() || b < 0.0 {
                bail!("el presupuesto debe ser un número mayor o igual que 0");
            }
        }
        for b in &self.budgets {
            if !matches!(b.kind.as_str(), "project" | "agent") {
                bail!("tipo de presupuesto desconocido: {}", b.kind);
            }
            if b.key.trim().is_empty() {
                bail!("el presupuesto necesita un proyecto o agente");
            }
            if !b.monthly.is_finite() || b.monthly <= 0.0 {
                bail!("el presupuesto de {} debe ser mayor que 0", b.label);
            }
        }
        Ok(())
    }
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Reglas de GitHub: 1–39 caracteres alfanuméricos ASCII o guiones, sin guion al principio,
/// al final ni dos seguidos.
pub(crate) fn is_github_login(s: &str) -> bool {
    (1..=39).contains(&s.len())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
}

pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("agentboard").join("settings.json"))
}

fn lock_file() -> MutexGuard<'static, ()> {
    SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner())
}

fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("no se pudo leer {}", path.display())),
    }
}

fn read_settings(path: &Path) -> Result<Settings> {
    let Some(bytes) = read_bytes(path)? else {
        return Ok(existing_install());
    };
    if let Ok(settings) = serde_json::from_slice::<Settings>(&bytes) {
        return Ok(settings.with_known_theme());
    }

    let mut name = path
        .file_name()
        .context("ruta de ajustes sin archivo")?
        .to_owned();
    name.push(format!(
        ".corrupto-{}-",
        chrono::Utc::now().timestamp_millis()
    ));
    let backup = tempfile::Builder::new()
        .prefix(&name)
        .rand_bytes(8)
        .tempfile_in(parent_dir(path))
        .with_context(|| {
            format!(
                "no se pudo reservar una copia para los ajustes dañados {}",
                path.display()
            )
        })?
        .into_temp_path()
        .keep()
        .context("no se pudo reservar el nombre de la copia de los ajustes dañados")?;
    if let Err(error) = fs::rename(path, &backup) {
        let _ = fs::remove_file(&backup);
        return Err(error).with_context(|| {
            format!(
                "no se pudieron preservar los ajustes dañados {}",
                path.display()
            )
        });
    }
    tracing::warn!(path = %path.display(), backup = %backup.display(), "ajustes dañados conservados");
    Ok(existing_install())
}

/// La carpeta de datos es solo de la app: cualquier cosa en ella (caché, bases antiguas, cachés de
/// precios o de GitHub, el log de fallos) es de un uso anterior. Si no se puede leer, se supone
/// que la hay, para no escribir nada en una instalación existente.
fn has_previous_data(dir: &Path) -> bool {
    match fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_some(),
        Err(e) => e.kind() != ErrorKind::NotFound,
    }
}

/// Ajustes al abrir la app, antes de que nada escriba o borre en la carpeta de datos. Sin
/// `settings.json` y sin datos de un uso anterior es una instalación nueva: se guarda solo la
/// semilla de gris piedra, porque al siguiente arranque la carpeta ya tendrá datos y sin ella
/// pasaría por una instalación antigua. En cualquier otro caso no se escribe nada.
pub fn load_at_startup(path: &Path, data_dir: Option<&Path>) -> Settings {
    let _guard = lock_file();
    let new_install =
        matches!(path.try_exists(), Ok(false)) && !data_dir.is_some_and(has_previous_data);
    if new_install {
        let seed = serde_json::json!({ "theme": NEW_INSTALL_THEME, "accent": NEW_INSTALL_ACCENT });
        if let Err(error) = write_document(path, &seed) {
            tracing::warn!(%error, "no se pudieron guardar los ajustes de la instalación nueva");
            return Settings::default();
        }
    }
    read_settings(path).unwrap_or_else(|error| {
        tracing::warn!(%error, "se usarán los ajustes de siempre");
        existing_install()
    })
}

pub fn load_from(path: &Path) -> Settings {
    let _guard = lock_file();
    read_settings(path).unwrap_or_else(|error| {
        tracing::warn!(%error, "se usarán los ajustes de siempre");
        existing_install()
    })
}

fn parent_dir(path: &Path) -> &Path {
    path.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

const TEMP_RANDOM_LEN: usize = 8;
const TEMP_SUFFIX: &str = ".tmp";

fn temp_prefix(path: &Path) -> Result<std::ffi::OsString> {
    let mut name = path
        .file_name()
        .context("ruta de ajustes sin archivo")?
        .to_owned();
    name.push(".");
    Ok(name)
}

/// Retira los temporales de escritura de este archivo que sobrevivieron a un cierre abrupto.
pub(crate) fn cleanup_atomic_temps(path: &Path) {
    let _guard = lock_file();
    let Ok(prefix) = temp_prefix(path) else {
        return;
    };
    let Some(prefix) = prefix.to_str() else {
        return;
    };
    let Ok(entries) = fs::read_dir(parent_dir(path)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let random = name
            .to_str()
            .and_then(|name| name.strip_prefix(prefix))
            .and_then(|name| name.strip_suffix(TEMP_SUFFIX));
        if random.is_some_and(|s| {
            s.len() == TEMP_RANDOM_LEN && s.bytes().all(|b| b.is_ascii_alphanumeric())
        }) && entry.file_type().is_ok_and(|kind| kind.is_file())
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// El llamador mantiene el bloqueo del archivo hasta que se completa el reemplazo.
fn write_document(path: &Path, document: &impl Serialize) -> Result<()> {
    let json = serde_json::to_vec_pretty(document)?;
    let dir = parent_dir(path);
    fs::create_dir_all(dir).with_context(|| format!("no se pudo crear {}", dir.display()))?;
    let mut temporary = tempfile::Builder::new()
        .prefix(&temp_prefix(path)?)
        .rand_bytes(TEMP_RANDOM_LEN)
        .suffix(TEMP_SUFFIX)
        .tempfile_in(dir)?;
    match fs::metadata(path) {
        Ok(metadata) => {
            let permissions = metadata.permissions();
            // Windows rechaza el reemplazo de un archivo de solo lectura.
            if cfg!(windows) && permissions.readonly() {
                bail!("los ajustes son de solo lectura");
            }
            temporary.as_file().set_permissions(permissions)?;
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    temporary.write_all(&json)?;
    temporary.as_file().sync_all()?;
    fs::rename(temporary.into_temp_path(), path)
        .with_context(|| format!("no se pudo reemplazar {}", path.display()))?;
    Ok(())
}

pub(crate) fn update(
    path: &Path,
    edit: impl FnOnce(&mut Settings) -> Result<()>,
) -> Result<(Settings, Settings)> {
    let _guard = lock_file();
    let previous = read_settings(path)?;
    let mut saved = previous.clone();
    edit(&mut saved)?;
    let mut saved = saved.normalized();
    saved.validate()?;
    saved.github_token = None;
    write_document(path, &saved)?;
    Ok((previous, saved))
}

pub(crate) fn migrate_legacy_token(path: &Path, migrate: impl FnOnce(&str)) -> Result<()> {
    let _guard = lock_file();
    let Some(bytes) = read_bytes(path)? else {
        return Ok(());
    };
    let Ok(mut fields) = serde_json::from_slice::<Map<String, Value>>(&bytes) else {
        // La lectura normal de ajustes conserva el archivo dañado y registra el aviso.
        return Ok(());
    };
    let Some(Value::String(token)) = fields.remove("githubToken") else {
        return Ok(());
    };
    if token.trim().is_empty() {
        return Ok(());
    }
    migrate(&token);
    write_document(path, &fields)
}

pub fn save_to(path: &Path, s: &Settings) -> Result<()> {
    update(path, |saved| {
        saved.clone_from(s);
        Ok(())
    })?;
    Ok(())
}

/// Tope de la copia de ajustes exportada: una real ocupa unos pocos KB.
pub const MAX_EXPORT_BYTES: usize = 1024 * 1024;
const EXPORT_STEM: &str = "agentboard-ajustes";
const EXPORT_MAX_COPIES: usize = 1000;

/// Escribe la copia de ajustes en `dir` sin pisar ninguna anterior: `agentboard-ajustes.json`,
/// si ya existe `agentboard-ajustes (1).json`, y así sucesivamente.
pub fn write_export(dir: &Path, contents: &str) -> Result<PathBuf> {
    if contents.len() > MAX_EXPORT_BYTES {
        bail!("la copia de ajustes es demasiado grande");
    }
    fs::create_dir_all(dir).with_context(|| format!("no se pudo crear {}", dir.display()))?;
    for n in 0..EXPORT_MAX_COPIES {
        let name = match n {
            0 => format!("{EXPORT_STEM}.json"),
            n => format!("{EXPORT_STEM} ({n}).json"),
        };
        let path = dir.join(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                file.write_all(contents.as_bytes())
                    .with_context(|| format!("no se pudo escribir {}", path.display()))?;
                return Ok(path);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(e).with_context(|| format!("no se pudo crear {}", path.display()))
            }
        }
    }
    bail!("hay demasiadas copias de ajustes en {}", dir.display())
}

pub fn load() -> Settings {
    default_path().map(|p| load_from(&p)).unwrap_or_default()
}

pub fn save(s: &Settings) -> Result<()> {
    let path = default_path().context("no se encontró la carpeta de configuración")?;
    save_to(&path, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarda_por_reemplazo_sin_modificar_el_archivo_anterior() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let previous = dir.path().join("anterior.json");
        std::fs::write(&path, br#"{"language":"es"}"#).unwrap();
        std::fs::hard_link(&path, &previous).unwrap();

        save_to(&path, &Settings::default()).unwrap();

        assert_eq!(std::fs::read(&previous).unwrap(), br#"{"language":"es"}"#);
        assert_eq!(load_from(&path), Settings::default());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[cfg(windows)]
    #[test]
    fn rechaza_un_archivo_de_solo_lectura_y_limpia_el_temporal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let original = br#"{"language":"es"}"#;
        fs::write(&path, original).unwrap();
        let original_permissions = fs::metadata(&path).unwrap().permissions();
        let mut permissions = original_permissions.clone();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();

        let result = save_to(&path, &Settings::default());

        let readonly = fs::metadata(&path).unwrap().permissions().readonly();
        fs::set_permissions(&path, original_permissions).unwrap();
        assert_eq!(
            result.unwrap_err().to_string(),
            "los ajustes son de solo lectura"
        );
        assert!(readonly);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn guarda_conservando_el_modo_restrictivo() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, br#"{"language":"es"}"#).unwrap();
        std::fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();

        save_to(&path, &Settings::default()).unwrap();

        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o400
        );
    }

    #[test]
    fn conserva_el_archivo_corrupto_antes_del_siguiente_guardado() {
        for bytes in [b"[\"language\":".as_slice(), b"\xff"] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            std::fs::write(&path, bytes).unwrap();

            assert_eq!(load_from(&path), existing_install());
            assert!(!path.exists());
            save_to(&path, &Settings::default()).unwrap();

            let backup = std::fs::read_dir(dir.path())
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .find(|path| {
                    path.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("settings.json.corrupto-")
                })
                .expect("copia del archivo dañado");
            assert_eq!(std::fs::read(backup).unwrap(), bytes);
        }
    }

    #[test]
    fn presupuesto_persiste() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cfg").join("settings.json");
        save_to(
            &path,
            &Settings {
                language: "fr".into(),
                monthly_budget: Some(50.0),
                ..Default::default()
            },
        )
        .unwrap();
        let loaded = load_from(&path);
        assert_eq!(
            (loaded.language.as_str(), loaded.monthly_budget),
            ("fr", Some(50.0))
        );
        assert!(save_to(
            &path,
            &Settings {
                language: "de".into(),
                ..Default::default()
            }
        )
        .is_err());
    }

    #[test]
    fn presupuestos_del_usuario() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let s = Settings {
            daily_budget: Some(30.0),
            budgets: vec![ScopedBudget {
                kind: "agent".into(),
                key: "codex".into(),
                label: "Codex CLI".into(),
                monthly: 60.0,
            }],
            ..Default::default()
        };
        save_to(&path, &s).unwrap();
        assert_eq!(load_from(&path), s);

        let bad = |f: &dyn Fn(&mut Settings)| {
            let mut x = s.clone();
            f(&mut x);
            save_to(&path, &x).is_err()
        };
        assert!(bad(&|x| x.budgets[0].monthly = 0.0));
        assert!(bad(&|x| x.budgets[0].kind = "rama".into()));
        assert!(bad(&|x| x.daily_budget = Some(f64::NAN)));
        assert_eq!(
            load_from(&path),
            s,
            "un ajuste inválido no pisa el anterior"
        );
    }

    #[test]
    fn ajustes_antiguos_se_leen_sin_los_campos_nuevos() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"theme":"dark","language":"es","monthlyBudget":40}"#,
        )
        .unwrap();
        let s = load_from(&path);
        assert_eq!(
            (s.monthly_budget, s.daily_budget, s.budgets.len()),
            (Some(40.0), None, 0)
        );
    }

    #[test]
    fn ajustes_con_precios_editados_se_leen_y_al_guardar_se_descartan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            include_str!("../tests/data/settings-con-precios-editados.json"),
        )
        .unwrap();
        let loaded = load_from(&path);
        assert_eq!(
            loaded,
            Settings {
                language: "es".into(),
                monthly_budget: Some(40.0),
                budgets: vec![ScopedBudget {
                    kind: "agent".into(),
                    key: "codex".into(),
                    label: "Codex CLI".into(),
                    monthly: 60.0,
                }],
                alert_at_100: false,
                tray_shows_today: true,
                accent: DEFAULT_ACCENT.into(),
                theme: "oscuro".into(),
                ..Default::default()
            },
            "el resto de ajustes se conserva"
        );
        save_to(&path, &loaded).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(!saved.contains("priceOverrides"), "{saved}");
        assert!(!saved.contains("kimi-k2"), "{saved}");
        assert_eq!(load_from(&path), loaded);
    }

    #[test]
    fn solo_memoria_esta_desactivado_por_defecto_y_se_guarda() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"theme":"dark"}"#).unwrap();
        assert!(!load_from(&path).memory_only);
        save_to(
            &path,
            &Settings {
                memory_only: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(load_from(&path).memory_only);
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("\"memoryOnly\": true"));
    }

    #[test]
    fn conservar_el_historial_esta_desactivado_por_defecto_y_se_guarda() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        // Un settings.json anterior a la opción: sin el campo es `false`.
        std::fs::write(&path, r#"{"language":"es","memoryOnly":true}"#).unwrap();
        let old = load_from(&path);
        assert!(!old.keep_history);
        assert!(old.memory_only, "el resto del archivo se sigue leyendo");
        assert!(!Settings::default().keep_history);
        save_to(
            &path,
            &Settings {
                keep_history: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(load_from(&path).keep_history);
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("\"keepHistory\": true"));
        assert!(format!("{:?}", load_from(&path)).contains("keep_history: true"));
    }

    #[test]
    fn la_retencion_de_la_ingesta_sale_de_conservar_el_historial() {
        use crate::ingest::Retention;
        assert_eq!(Settings::default().retention(), Retention::FollowLogs);
        let keep = Settings {
            keep_history: true,
            ..Default::default()
        };
        assert_eq!(keep.retention(), Retention::KeepHistory);
    }

    #[test]
    fn negativo_se_rechaza_y_se_mantiene_el_anterior() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        save_to(
            &path,
            &Settings {
                monthly_budget: Some(50.0),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(save_to(
            &path,
            &Settings {
                monthly_budget: Some(-1.0),
                ..Default::default()
            }
        )
        .is_err());
        assert_eq!(load_from(&path).monthly_budget, Some(50.0));
        assert_eq!(
            load_from(&dir.path().join("no-existe.json")).monthly_budget,
            None
        );
    }
    #[test]
    fn archivo_antiguo_sin_acento_ni_github_usa_los_valores_por_defecto() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"language":"es","monthlyBudget":40}"#).unwrap();
        let s = load_from(&path);
        assert_eq!(
            (s.accent.as_str(), s.github_user, s.github_token),
            ("#f2a33a", None, None)
        );
        assert!(s.github_emails.is_empty());
    }

    #[test]
    fn acento_y_cuenta_de_github_se_guardan_y_se_leen_sin_el_token() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let s = Settings {
            accent: "#3cc7c0".into(),
            github_user: Some("octocat".into()),
            github_emails: vec!["583231+octocat@users.noreply.github.com".into()],
            github_token: Some("ghp_x".into()),
            ..Default::default()
        };
        save_to(&path, &s).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            saved,
            r##"{
  "language": "system",
  "monthlyBudget": null,
  "dailyBudget": null,
  "budgets": [],
  "alertAt80": true,
  "alertAt100": true,
  "trayShowsToday": false,
  "memoryOnly": false,
  "keepHistory": false,
  "accent": "#3cc7c0",
  "theme": "piedra",
  "githubUser": "octocat",
  "githubEmails": [
    "583231+octocat@users.noreply.github.com"
  ]
}"##
        );
        assert_eq!(
            load_from(&path),
            Settings {
                github_token: None,
                ..s
            }
        );
    }

    #[test]
    fn un_archivo_con_token_en_texto_plano_se_lee_sin_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"language":"es","githubUser":"octocat","githubToken":"ghp_x"}"#,
        )
        .unwrap();
        let s = load_from(&path);
        assert_eq!(
            (
                s.language.as_str(),
                s.github_user.as_deref(),
                s.github_token.as_deref()
            ),
            ("es", Some("octocat"), Some("ghp_x"))
        );
        assert!(s.github_emails.is_empty());
    }

    fn error_de(s: Settings) -> Option<String> {
        s.normalized().validate().err().map(|e| e.to_string())
    }

    fn con_acento(a: &str) -> Settings {
        Settings {
            accent: a.into(),
            ..Default::default()
        }
    }

    fn con_usuario(u: &str) -> Settings {
        Settings {
            github_user: Some(u.into()),
            ..Default::default()
        }
    }

    #[test]
    fn acento_valido_en_minusculas_o_mayusculas() {
        assert_eq!(error_de(con_acento("#f2a33a")), None);
        assert_eq!(error_de(con_acento("#F2A33A")), None);
    }

    #[test]
    fn acento_arcoiris_es_valido_solo_en_minusculas_y_sin_espacios() {
        assert_eq!(error_de(con_acento(RAINBOW_ACCENT)), None);
        assert_eq!(RAINBOW_ACCENT, "rainbow");
        for a in [
            "Rainbow", "RAINBOW", " rainbow", "rainbow ", "rainbo", "rainbows",
        ] {
            assert_eq!(
                error_de(con_acento(a)).as_deref(),
                Some("color de acento no válido"),
                "{a}"
            );
        }
    }

    #[test]
    fn acento_arcoiris_se_guarda_y_se_lee() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        save_to(&path, &con_acento("rainbow")).unwrap();
        assert_eq!(load_from(&path).accent, "rainbow");
    }

    #[test]
    fn acento_mal_formado_se_rechaza() {
        for a in ["#f2a33", "f2a33a", "ff2a33a", "#gggggg", "#f2a33a0", ""] {
            assert_eq!(
                error_de(con_acento(a)).as_deref(),
                Some("color de acento no válido"),
                "{a}"
            );
        }
    }

    #[test]
    fn usuarios_de_github_validos() {
        for u in ["a", &"a".repeat(39), "a-b", "Octo-Cat9"] {
            assert_eq!(error_de(con_usuario(u)), None, "{u}");
        }
    }

    #[test]
    fn usuarios_de_github_no_validos() {
        for u in ["-a", "a-", "a--b", &"a".repeat(40), "a_b", "a b", "ñ"] {
            assert_eq!(
                error_de(con_usuario(u)).as_deref(),
                Some("usuario de GitHub no válido"),
                "{u}"
            );
        }
    }

    #[test]
    fn usuario_y_token_vacios_se_normalizan_a_none() {
        let s = Settings {
            github_user: Some("".into()),
            github_token: Some("  ".into()),
            ..Default::default()
        }
        .normalized();
        assert_eq!((s.github_user, s.github_token), (None, None));
    }

    #[test]
    fn guardar_normaliza_los_vacios() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        save_to(
            &path,
            &Settings {
                github_user: Some("".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(load_from(&path).github_user, None);
    }
    fn con_tema(t: &str) -> Settings {
        Settings {
            theme: t.into(),
            ..Default::default()
        }
    }

    /// Carpetas de ajustes y de datos dentro de un `tempdir`: separadas como en Linux o la misma,
    /// como en Windows y macOS.
    struct Install {
        _dir: tempfile::TempDir,
        settings: PathBuf,
        data: PathBuf,
    }

    fn install() -> Install {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir
            .path()
            .join("config")
            .join("agentboard")
            .join("settings.json");
        let data = dir.path().join("data").join("agentboard");
        Install {
            _dir: dir,
            settings,
            data,
        }
    }

    fn shared_install() -> Install {
        let i = install();
        let data = i.settings.parent().unwrap().to_path_buf();
        Install { data, ..i }
    }

    fn create(path: &Path, content: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn look(s: &Settings) -> (&str, &str) {
        (s.theme.as_str(), s.accent.as_str())
    }

    fn seed_of(i: &Install) -> Value {
        serde_json::from_slice(&std::fs::read(&i.settings).unwrap()).unwrap()
    }

    #[test]
    fn instalacion_nueva_sin_carpeta_de_datos_empieza_en_gris_piedra_y_guarda_la_semilla() {
        let i = install();
        assert_eq!(
            look(&load_at_startup(&i.settings, Some(&i.data))),
            ("piedra", "#ffffff")
        );
        assert_eq!(
            seed_of(&i),
            serde_json::json!({ "theme": "piedra", "accent": "#ffffff" })
        );
        assert!(!i.data.exists());
    }

    #[test]
    fn instalacion_nueva_con_la_carpeta_de_datos_vacia_tambien_es_gris_piedra() {
        let i = install();
        std::fs::create_dir_all(&i.data).unwrap();
        assert_eq!(
            look(&load_at_startup(&i.settings, Some(&i.data))),
            ("piedra", "#ffffff")
        );
    }

    #[test]
    fn sin_carpeta_de_datos_conocida_es_nueva() {
        let i = install();
        assert_eq!(
            look(&load_at_startup(&i.settings, None)),
            ("piedra", "#ffffff")
        );
    }

    #[test]
    fn cualquier_archivo_de_la_app_en_la_carpeta_de_datos_delata_una_instalacion_existente() {
        for name in [
            "cache.sqlite",
            "agentboard.db",
            "agentburn.db",
            "pricing-cache.json",
            "github-cache.json",
            "agentboard-error.log",
        ] {
            let i = install();
            create(&i.data.join(name), "x");
            let s = load_at_startup(&i.settings, Some(&i.data));
            assert_eq!(look(&s), ("oscuro", "#f2a33a"), "{name}");
            assert!(
                !i.settings.parent().unwrap().exists(),
                "{name}: no se escribe nada"
            );
            assert_eq!(std::fs::read_to_string(i.data.join(name)).unwrap(), "x");
        }
    }

    #[test]
    fn una_carpeta_de_datos_ilegible_se_trata_como_existente_y_no_se_escribe() {
        let i = install();
        create(&i.data, "no es una carpeta");
        assert_eq!(
            look(&load_at_startup(&i.settings, Some(&i.data))),
            ("oscuro", "#f2a33a")
        );
        assert!(!i.settings.exists());
    }

    #[test]
    fn tras_la_semilla_los_siguientes_arranques_siguen_en_gris_piedra() {
        for i in [install(), shared_install()] {
            load_at_startup(&i.settings, Some(&i.data));
            create(&i.data.join("cache.sqlite"), "caché del primer escaneo");
            create(&i.data.join("pricing-cache.json"), "{}");
            assert_eq!(
                look(&load_at_startup(&i.settings, Some(&i.data))),
                ("piedra", "#ffffff")
            );
            assert_eq!(look(&load_from(&i.settings)), ("piedra", "#ffffff"));
        }
    }

    #[test]
    fn carpeta_compartida_con_ajustes_y_datos_nueva_y_existente() {
        let i = shared_install();
        assert_eq!(
            look(&load_at_startup(&i.settings, Some(&i.data))),
            ("piedra", "#ffffff")
        );
        let i = shared_install();
        create(&i.data.join("cache.sqlite"), "caché");
        assert_eq!(
            look(&load_at_startup(&i.settings, Some(&i.data))),
            ("oscuro", "#f2a33a")
        );
        assert!(!i.settings.exists());
    }

    #[test]
    fn un_archivo_de_ajustes_danado_es_de_una_instalacion_existente_oscuro_y_con_copia() {
        for data_present in [false, true] {
            let i = install();
            create(&i.settings, "[\"language\":");
            if data_present {
                create(&i.data.join("cache.sqlite"), "caché");
            }
            let s = load_at_startup(&i.settings, Some(&i.data));
            assert_eq!(look(&s), ("oscuro", "#f2a33a"), "datos={data_present}");
            assert!(!i.settings.exists(), "no se reescribe el archivo dañado");
            let backups: Vec<_> = std::fs::read_dir(i.settings.parent().unwrap())
                .unwrap()
                .map(|e| e.unwrap())
                .filter(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .starts_with("settings.json.corrupto-")
                })
                .collect();
            assert_eq!(backups.len(), 1);
            assert_eq!(std::fs::read(backups[0].path()).unwrap(), b"[\"language\":");
        }
    }

    #[test]
    fn unos_ajustes_que_existen_pero_no_se_pueden_leer_son_de_una_instalacion_existente() {
        let i = install();
        std::fs::create_dir_all(&i.settings).unwrap();
        assert_eq!(
            look(&load_at_startup(&i.settings, Some(&i.data))),
            ("oscuro", "#f2a33a")
        );
        assert_eq!(look(&load_from(&i.settings)), ("oscuro", "#f2a33a"));
        assert!(i.settings.is_dir());
    }

    #[test]
    fn sin_archivo_a_mitad_de_sesion_se_leen_los_valores_de_siempre() {
        let i = install();
        assert_eq!(look(&load_from(&i.settings)), ("oscuro", "#f2a33a"));
    }

    #[test]
    fn el_primer_guardado_de_un_usuario_existente_sin_ajustes_conserva_oscuro() {
        let i = install();
        create(&i.data.join("cache.sqlite"), "caché");
        load_at_startup(&i.settings, Some(&i.data));
        let (_, saved) = update(&i.settings, |s| {
            s.monthly_budget = Some(10.0);
            Ok(())
        })
        .unwrap();
        assert_eq!(look(&saved), ("oscuro", "#f2a33a"));
        assert_eq!(look(&load_from(&i.settings)), ("oscuro", "#f2a33a"));
    }

    #[test]
    fn con_ajustes_manda_el_archivo_haya_o_no_datos_y_no_se_reescribe() {
        for (content, with_data, expected) in [
            (r##"{"accent":"#3cc7c0"}"##, false, ("oscuro", "#3cc7c0")),
            (r##"{"accent":"#3cc7c0"}"##, true, ("oscuro", "#3cc7c0")),
            ("{}", false, ("oscuro", "#f2a33a")),
            (r#"{"theme":"piedra"}"#, true, ("piedra", "#f2a33a")),
            (
                r##"{"theme":"piedra","accent":"#ffffff"}"##,
                true,
                ("piedra", "#ffffff"),
            ),
            (r#"{"theme":"oscuro"}"#, false, ("oscuro", "#f2a33a")),
        ] {
            let i = install();
            create(&i.settings, content);
            if with_data {
                create(&i.data.join("cache.sqlite"), "caché");
            }
            let s = load_at_startup(&i.settings, Some(&i.data));
            assert_eq!(look(&s), expected, "{content} datos={with_data}");
            assert_eq!(std::fs::read_to_string(&i.settings).unwrap(), content);
        }
    }

    #[test]
    fn si_no_se_puede_escribir_la_semilla_la_sesion_sigue_en_gris_piedra() {
        let i = install();
        let dir = i.settings.parent().unwrap();
        // En Windows un archivo en lugar de la carpeta hace que `try_exists` dé `Ok(false)` y la
        // escritura falle. En Unix daría `ENOTDIR`, así que se usa una carpeta sin escritura.
        #[cfg(windows)]
        create(dir, "no es una carpeta");
        #[cfg(unix)]
        let _restore = {
            use std::os::unix::fs::PermissionsExt;

            struct Restore<'a>(&'a Path);
            impl Drop for Restore<'_> {
                fn drop(&mut self) {
                    let _ =
                        std::fs::set_permissions(self.0, std::fs::Permissions::from_mode(0o755));
                }
            }

            std::fs::create_dir_all(dir).unwrap();
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o555)).unwrap();
            let restore = Restore(dir);
            // Como root los permisos no impiden escribir y la prueba no demostraría nada.
            let probe = dir.join("sonda");
            if std::fs::write(&probe, "").is_ok() {
                let _ = std::fs::remove_file(&probe);
                return;
            }
            restore
        };
        assert_eq!(
            look(&load_at_startup(&i.settings, Some(&i.data))),
            ("piedra", "#ffffff")
        );
    }

    #[test]
    fn un_archivo_sin_tema_sigue_en_oscuro_con_su_acento_y_no_se_reescribe() {
        for (content, accent) in [
            (r##"{"accent":"#3cc7c0"}"##, "#3cc7c0"),
            (r#"{"accent":"rainbow"}"#, "rainbow"),
            (r#"{"language":"es","monthlyBudget":40}"#, "#f2a33a"),
            ("{}", "#f2a33a"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            std::fs::write(&path, content).unwrap();
            let s = load_from(&path);
            assert_eq!(
                (s.theme.as_str(), s.accent.as_str()),
                ("oscuro", accent),
                "{content}"
            );
            assert_eq!(std::fs::read_to_string(&path).unwrap(), content);
        }
    }

    #[test]
    fn un_tema_desconocido_en_el_archivo_se_lee_como_oscuro() {
        for t in ["dark", "Piedra", "OSCURO", " piedra", "piedra ", ""] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            std::fs::write(&path, format!(r#"{{"theme":"{t}","language":"fr"}}"#)).unwrap();
            let s = load_from(&path);
            assert_eq!(
                (s.theme.as_str(), s.language.as_str()),
                ("oscuro", "fr"),
                "{t:?}"
            );
        }
    }

    #[test]
    fn solo_se_aceptan_los_temas_conocidos_al_guardar() {
        assert_eq!(error_de(con_tema("piedra")), None);
        assert_eq!(error_de(con_tema("oscuro")), None);
        for t in ["dark", "Piedra", " oscuro", "oscuros", ""] {
            assert_eq!(
                error_de(con_tema(t)).as_deref(),
                Some("tema no válido"),
                "{t:?}"
            );
        }
    }

    #[test]
    fn el_tema_se_guarda_y_se_lee() {
        for t in ["piedra", "oscuro"] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            save_to(&path, &con_tema(t)).unwrap();
            assert!(std::fs::read_to_string(&path)
                .unwrap()
                .contains(&format!(r#""theme": "{t}""#)));
            assert_eq!(load_from(&path).theme, t);
        }
    }

    #[test]
    fn un_tema_invalido_no_pisa_el_guardado() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        save_to(&path, &con_tema("oscuro")).unwrap();
        assert!(save_to(&path, &con_tema("dark")).is_err());
        assert_eq!(load_from(&path).theme, "oscuro");
    }

    #[test]
    fn debug_oculta_el_token() {
        let s = Settings {
            github_token: Some("ghp_secreto".into()),
            ..Default::default()
        };
        let s = Settings {
            github_emails: vec!["yo@x.com".into()],
            ..s
        };
        let out = format!("{s:?}");
        assert!(out.contains(r#"github_token: "***""#), "{out}");
        assert!(out.contains(r#"github_emails: ["yo@x.com"]"#), "{out}");
        assert!(!out.contains("ghp_secreto"), "{out}");
        assert!(out.contains("accent: \"#ffffff\""), "{out}");
        assert!(out.contains("theme: \"piedra\""), "{out}");
        let sin = format!("{:?}", Settings::default());
        assert!(sin.contains("github_token: None"), "{sin}");
    }

    #[test]
    fn la_copia_exportada_va_a_la_carpeta_sin_pisar_otra_anterior() {
        let dir = tempfile::tempdir().unwrap();
        let primera = write_export(dir.path(), "{\"a\":1}").unwrap();
        assert_eq!(primera, dir.path().join("agentboard-ajustes.json"));
        let segunda = write_export(dir.path(), "{\"a\":2}").unwrap();
        assert_eq!(segunda, dir.path().join("agentboard-ajustes (1).json"));
        assert_eq!(std::fs::read_to_string(&primera).unwrap(), "{\"a\":1}");
        assert_eq!(std::fs::read_to_string(&segunda).unwrap(), "{\"a\":2}");
    }

    #[test]
    fn la_copia_exportada_rechaza_contenidos_de_mas_de_un_mib() {
        let dir = tempfile::tempdir().unwrap();
        assert!(write_export(dir.path(), &" ".repeat(MAX_EXPORT_BYTES)).is_ok());
        assert!(write_export(dir.path(), &" ".repeat(MAX_EXPORT_BYTES + 1)).is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
