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
    /// Color de acento de la interfaz en `#RRGGBB`.
    #[serde(default = "default_accent")]
    pub accent: String,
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
            .field("accent", &self.accent)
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

fn default_accent() -> String {
    DEFAULT_ACCENT.into()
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
            accent: default_accent(),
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

    pub fn validate(&self) -> Result<()> {
        if self.accent != RAINBOW_ACCENT && !is_hex_color(&self.accent) {
            bail!("color de acento no válido");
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
        return Ok(Settings::default());
    };
    if let Ok(settings) = serde_json::from_slice(&bytes) {
        return Ok(settings);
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
    Ok(Settings::default())
}

pub fn load_from(path: &Path) -> Settings {
    let _guard = lock_file();
    read_settings(path).unwrap_or_else(|error| {
        tracing::warn!(%error, "se usarán los ajustes por defecto");
        Settings::default()
    })
}

fn parent_dir(path: &Path) -> &Path {
    path.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// El llamador mantiene el bloqueo del archivo hasta que se completa el reemplazo.
fn write_document(path: &Path, document: &impl Serialize) -> Result<()> {
    let json = serde_json::to_vec_pretty(document)?;
    let dir = parent_dir(path);
    fs::create_dir_all(dir).with_context(|| format!("no se pudo crear {}", dir.display()))?;
    let mut temporary = tempfile::NamedTempFile::new_in(dir)?;
    match fs::metadata(path) {
        Ok(metadata) => {
            let permissions = metadata.permissions();
            // Windows rechaza el reemplazo de un archivo de solo lectura.
            if cfg!(windows) && permissions.readonly() {
                bail!("los ajustes son de solo lectura");
            }
            temporary.as_file().set_permissions(permissions)?;
            #[cfg(windows)]
            copy_windows_dacl(path, temporary.path())
                .context("no se pudieron conservar los permisos de los ajustes")?;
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

#[cfg(windows)]
fn copy_windows_dacl(source: &Path, destination: &Path) -> std::io::Result<()> {
    use std::{io, os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::{
        Foundation::{LocalFree, ERROR_NOT_SUPPORTED, ERROR_SUCCESS},
        Security::{
            Authorization::{GetNamedSecurityInfoW, SetNamedSecurityInfoW, SE_FILE_OBJECT},
            GetSecurityDescriptorControl, DACL_SECURITY_INFORMATION,
            PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SE_DACL_PROTECTED,
            UNPROTECTED_DACL_SECURITY_INFORMATION,
        },
    };

    struct Descriptor(PSECURITY_DESCRIPTOR);

    impl Drop for Descriptor {
        fn drop(&mut self) {
            // GetNamedSecurityInfoW entrega un descriptor asignado con LocalAlloc.
            unsafe { LocalFree(self.0) };
        }
    }

    let wide = |path: &Path| -> io::Result<Vec<u16>> {
        Ok(fs::canonicalize(path)?
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect())
    };
    let source = wide(source)?;
    let destination = wide(destination)?;
    let mut descriptor = ptr::null_mut();
    let mut dacl = ptr::null_mut();
    // Los punteros de salida viven hasta liberar el descriptor.
    let error = unsafe {
        GetNamedSecurityInfoW(
            source.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut dacl,
            ptr::null_mut(),
            &mut descriptor,
        )
    };
    match error {
        ERROR_SUCCESS => {}
        ERROR_NOT_SUPPORTED => return Ok(()),
        error => return Err(io::Error::from_raw_os_error(error as i32)),
    }
    let descriptor = Descriptor(descriptor);
    let (mut control, mut revision) = (0, 0);
    // El descriptor original sigue vivo y Windows escribe el control y la revisión.
    if unsafe { GetSecurityDescriptorControl(descriptor.0, &mut control, &mut revision) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let inheritance = if control & SE_DACL_PROTECTED != 0 {
        PROTECTED_DACL_SECURITY_INFORMATION
    } else {
        UNPROTECTED_DACL_SECURITY_INFORMATION
    };
    // dacl apunta al descriptor vigente y destination termina en NUL.
    let error = unsafe {
        SetNamedSecurityInfoW(
            destination.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | inheritance,
            ptr::null_mut(),
            ptr::null_mut(),
            dacl,
            ptr::null(),
        )
    };
    if error != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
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
    fn guarda_conservando_la_acl_explicita() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, br#"{"language":"es"}"#).unwrap();
        let icacls = |args: &[&str]| {
            let result = std::process::Command::new("icacls")
                .arg(&path)
                .args(args)
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
            result.stdout
        };
        icacls(&["/inheritance:d", "/grant:r", "*S-1-5-32-545:(R)"]);
        let previous_acl = icacls(&[]);

        save_to(&path, &Settings::default()).unwrap();

        assert_eq!(icacls(&[]), previous_acl, "el archivo conserva su DACL");
        assert_eq!(load_from(&path), Settings::default());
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

            assert_eq!(load_from(&path), Settings::default());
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
  "accent": "#3cc7c0",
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
        assert!(out.contains("accent: \"#f2a33a\""), "{out}");
        let sin = format!("{:?}", Settings::default());
        assert!(sin.contains("github_token: None"), "{sin}");
    }
}
