//! Estado de las fuentes: por proveedor, qué dio el último escaneo completo (archivos leídos,
//! errores de lectura, carpetas ilegibles y el tipo del último error) y si el vigilante está en
//! marcha. Solo guarda contadores y tipos de error: ni rutas, ni proyectos, ni contenido de logs.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use crate::ingest::ScanStats;
use crate::providers::Provider;
use serde::Serialize;
use std::sync::Mutex;

/// Tipo genérico de un error de lectura, sin su mensaje (que puede llevar rutas o contenido).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    NotFound,
    PermissionDenied,
    InvalidData,
    Database,
    Io,
    Other,
}

/// El tipo de `e`: el primer error reconocible de su cadena.
pub fn classify(e: &anyhow::Error) -> ErrorKind {
    e.chain().find_map(kind_of).unwrap_or(ErrorKind::Other)
}

fn kind_of(e: &(dyn std::error::Error + 'static)) -> Option<ErrorKind> {
    if let Some(io) = e.downcast_ref::<std::io::Error>() {
        return Some(match io.kind() {
            std::io::ErrorKind::NotFound => ErrorKind::NotFound,
            std::io::ErrorKind::PermissionDenied => ErrorKind::PermissionDenied,
            std::io::ErrorKind::InvalidData | std::io::ErrorKind::UnexpectedEof => {
                ErrorKind::InvalidData
            }
            _ => ErrorKind::Io,
        });
    }
    if e.is::<rusqlite::Error>() {
        return Some(ErrorKind::Database);
    }
    e.is::<serde_json::Error>()
        .then_some(ErrorKind::InvalidData)
}

/// Lo que aportó un proveedor en un escaneo.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ProviderScan {
    pub files: usize,
    pub errors: usize,
    pub unreadable: usize,
    pub last_error: Option<ErrorKind>,
}

/// Resumen de una fuente para la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Health {
    /// Aún no terminó ningún escaneo completo.
    Pending,
    Ok,
    /// Hubo errores de lectura o carpetas ilegibles.
    Warning,
    /// Escaneada, sin archivos.
    Empty,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceHealth {
    pub id: String,
    pub name: String,
    pub health: Health,
    /// Fin del último escaneo completo (ms desde epoch).
    pub last_scan: Option<i64>,
    pub files: usize,
    pub errors: usize,
    pub unreadable: usize,
    pub last_error: Option<ErrorKind>,
}

/// Estado del vigilante en vivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum WatcherHealth {
    Starting,
    Active,
    Stopped,
    Failed { error: ErrorKind },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcesStatus {
    pub sources: Vec<SourceHealth>,
    pub watcher: WatcherHealth,
}

/// Estado vigente de las fuentes, compartido entre el hilo de ingesta, el vigilante y los comandos.
pub struct SourcesMonitor {
    status: Mutex<SourcesStatus>,
}

impl SourceHealth {
    fn pending(p: &dyn Provider) -> Self {
        Self {
            id: p.id().to_string(),
            name: p.name().to_string(),
            health: Health::Pending,
            last_scan: None,
            files: 0,
            errors: 0,
            unreadable: 0,
            last_error: None,
        }
    }

    fn assess(&mut self) {
        self.health = if self.errors > 0 || self.unreadable > 0 {
            Health::Warning
        } else if self.last_scan.is_none() {
            Health::Pending
        } else if self.files == 0 {
            Health::Empty
        } else {
            Health::Ok
        };
    }

    /// Cifras de un escaneo completo terminado en `now`.
    fn scanned(&mut self, scan: &ProviderScan, now: i64) {
        self.last_scan = Some(now);
        self.files = scan.files;
        self.errors = scan.errors;
        self.unreadable = scan.unreadable;
        self.last_error = scan.last_error;
        self.assess();
    }

    /// Errores de una relectura dirigida; `false` si no hubo.
    fn reread(&mut self, scan: &ProviderScan) -> bool {
        if scan.errors == 0 {
            return false;
        }
        self.errors += scan.errors;
        self.last_error = scan.last_error.or(self.last_error);
        self.assess();
        true
    }
}

impl SourcesMonitor {
    pub fn new(providers: &[Box<dyn Provider>]) -> Self {
        Self {
            status: Mutex::new(SourcesStatus {
                sources: providers
                    .iter()
                    .map(|p| SourceHealth::pending(p.as_ref()))
                    .collect(),
                watcher: WatcherHealth::Starting,
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SourcesStatus> {
        self.status.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn snapshot(&self) -> SourcesStatus {
        self.lock().clone()
    }

    /// Anota un escaneo terminado en `now`. Un escaneo completo sustituye las cifras de cada
    /// proveedor; una relectura dirigida solo suma sus errores. Devuelve el estado si cambió.
    pub fn record(&self, stats: &ScanStats, now: i64) -> Option<SourcesStatus> {
        let mut status = self.lock();
        let none = ProviderScan::default();
        let mut changed = false;
        for source in &mut status.sources {
            let scan = stats.by_provider.get(source.id.as_str()).unwrap_or(&none);
            if stats.full {
                source.scanned(scan, now);
                changed = true;
            } else {
                changed |= source.reread(scan);
            }
        }
        changed.then(|| status.clone())
    }

    /// Anota el estado del vigilante y devuelve el estado nuevo.
    pub fn set_watcher(&self, watcher: WatcherHealth) -> SourcesStatus {
        let mut status = self.lock();
        status.watcher = watcher;
        status.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;
    use std::io;
    use std::path::{Path, PathBuf};

    struct Named(&'static str, &'static str);

    impl Provider for Named {
        fn id(&self) -> &'static str {
            self.0
        }
        fn name(&self) -> &'static str {
            self.1
        }
        fn log_roots(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn matches(&self, _: &Path) -> bool {
            false
        }
        fn parse_line(&self, _: &Path, _: &str) -> anyhow::Result<Vec<crate::providers::Record>> {
            Ok(Vec::new())
        }
    }

    fn monitor() -> SourcesMonitor {
        let providers: Vec<Box<dyn Provider>> = vec![
            Box::new(Named("claude-code", "Claude Code")),
            Box::new(Named("codex", "Codex CLI")),
        ];
        SourcesMonitor::new(&providers)
    }

    fn scan(full: bool, by: &[(&'static str, ProviderScan)]) -> ScanStats {
        ScanStats {
            full,
            by_provider: by.iter().cloned().collect(),
            ..Default::default()
        }
    }

    fn counts(files: usize, errors: usize, unreadable: usize) -> ProviderScan {
        ProviderScan {
            files,
            errors,
            unreadable,
            last_error: (errors > 0).then_some(ErrorKind::InvalidData),
        }
    }

    fn source<'a>(s: &'a SourcesStatus, id: &str) -> &'a SourceHealth {
        s.sources.iter().find(|x| x.id == id).unwrap()
    }

    // ------------------------------------------------------------------ clasificación

    #[test]
    fn clasifica_los_errores_de_e_s_por_su_tipo() {
        let io_err = |k: io::ErrorKind| anyhow::Error::from(io::Error::from(k));
        assert_eq!(
            classify(&io_err(io::ErrorKind::NotFound)),
            ErrorKind::NotFound
        );
        assert_eq!(
            classify(&io_err(io::ErrorKind::PermissionDenied)),
            ErrorKind::PermissionDenied
        );
        assert_eq!(
            classify(&io_err(io::ErrorKind::InvalidData)),
            ErrorKind::InvalidData
        );
        assert_eq!(
            classify(&io_err(io::ErrorKind::UnexpectedEof)),
            ErrorKind::InvalidData
        );
        assert_eq!(classify(&io_err(io::ErrorKind::TimedOut)), ErrorKind::Io);
    }

    #[test]
    fn clasifica_por_la_causa_aunque_lleve_contexto() {
        let e = Err::<(), _>(io::Error::from(io::ErrorKind::PermissionDenied))
            .context("leyendo /home/ana/.claude/projects/secreto/a.jsonl")
            .unwrap_err();
        assert_eq!(classify(&e), ErrorKind::PermissionDenied);
    }

    #[test]
    fn clasifica_sqlite_json_y_lo_demas() {
        let sqlite = rusqlite::Connection::open_in_memory()
            .unwrap()
            .execute("SELECT * FROM no_existe", [])
            .unwrap_err();
        assert_eq!(classify(&sqlite.into()), ErrorKind::Database);
        let json = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        assert_eq!(classify(&json.into()), ErrorKind::InvalidData);
        assert_eq!(classify(&anyhow::anyhow!("otra cosa")), ErrorKind::Other);
    }

    // ------------------------------------------------------------------ estado por proveedor

    #[test]
    fn al_arrancar_cada_proveedor_esta_pendiente_y_el_vigilante_arrancando() {
        let s = monitor().snapshot();
        let ids: Vec<&str> = s.sources.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["claude-code", "codex"]);
        assert_eq!(s.sources[1].name, "Codex CLI");
        assert!(s
            .sources
            .iter()
            .all(|x| x.health == Health::Pending && x.last_scan.is_none() && x.files == 0));
        assert_eq!(s.watcher, WatcherHealth::Starting);
    }

    #[test]
    fn un_escaneo_completo_fija_las_cifras_y_la_fecha_de_cada_proveedor() {
        let m = monitor();
        let s = m
            .record(&scan(true, &[("claude-code", counts(3, 0, 0))]), 1_000)
            .unwrap();
        let cc = source(&s, "claude-code");
        assert_eq!((cc.files, cc.errors, cc.unreadable), (3, 0, 0));
        assert_eq!((cc.health, cc.last_scan), (Health::Ok, Some(1_000)));
        // Sin nada que aportar: escaneado y vacío.
        let codex = source(&s, "codex");
        assert_eq!(
            (codex.health, codex.last_scan),
            (Health::Empty, Some(1_000))
        );
        assert_eq!(m.snapshot(), s);
    }

    #[test]
    fn un_escaneo_completo_sustituye_las_cifras_del_anterior() {
        let m = monitor();
        m.record(&scan(true, &[("claude-code", counts(3, 2, 1))]), 1_000);
        let s = m
            .record(&scan(true, &[("claude-code", counts(4, 0, 0))]), 2_000)
            .unwrap();
        let cc = source(&s, "claude-code");
        assert_eq!((cc.files, cc.errors, cc.unreadable), (4, 0, 0));
        assert_eq!((cc.health, cc.last_error), (Health::Ok, None));
    }

    #[test]
    fn un_error_o_una_carpeta_ilegible_basta_para_avisar() {
        for (c, health) in [
            (counts(5, 0, 0), Health::Ok),
            (counts(5, 1, 0), Health::Warning),
            (counts(5, 0, 1), Health::Warning),
            (counts(0, 1, 0), Health::Warning),
            (counts(0, 0, 1), Health::Warning),
            (counts(1, 0, 0), Health::Ok),
            (counts(0, 0, 0), Health::Empty),
        ] {
            let m = monitor();
            let s = m.record(&scan(true, &[("codex", c.clone())]), 1).unwrap();
            assert_eq!(source(&s, "codex").health, health, "{c:?}");
        }
    }

    #[test]
    fn el_ultimo_error_es_solo_su_tipo() {
        let m = monitor();
        let mut c = counts(1, 1, 0);
        c.last_error = Some(ErrorKind::Database);
        let s = m.record(&scan(true, &[("codex", c)]), 1).unwrap();
        assert_eq!(source(&s, "codex").last_error, Some(ErrorKind::Database));
    }

    #[test]
    fn una_relectura_dirigida_suma_errores_sin_tocar_archivos_ni_fecha() {
        let m = monitor();
        m.record(&scan(true, &[("codex", counts(4, 1, 0))]), 1_000);
        let mut c = counts(1, 2, 0);
        c.last_error = Some(ErrorKind::PermissionDenied);
        let s = m.record(&scan(false, &[("codex", c)]), 2_000).unwrap();
        let codex = source(&s, "codex");
        assert_eq!(
            (codex.files, codex.errors, codex.last_scan),
            (4, 3, Some(1_000))
        );
        assert_eq!(codex.last_error, Some(ErrorKind::PermissionDenied));
        assert_eq!(codex.health, Health::Warning);
    }

    #[test]
    fn una_relectura_dirigida_sin_errores_no_cambia_nada() {
        let m = monitor();
        m.record(&scan(true, &[("codex", counts(4, 0, 0))]), 1_000);
        let before = m.snapshot();
        assert_eq!(
            m.record(&scan(false, &[("codex", counts(2, 0, 0))]), 2_000),
            None
        );
        assert_eq!(m.snapshot(), before);
    }

    #[test]
    fn un_proveedor_desconocido_no_aparece() {
        let m = monitor();
        let s = m
            .record(&scan(true, &[("otro", counts(9, 9, 9))]), 1)
            .unwrap();
        assert_eq!(s.sources.len(), 2);
        assert!(s.sources.iter().all(|x| x.files == 0 && x.errors == 0));
    }

    #[test]
    fn el_vigilante_pasa_por_sus_estados() {
        let m = monitor();
        assert_eq!(
            m.set_watcher(WatcherHealth::Active).watcher,
            WatcherHealth::Active
        );
        let failed = WatcherHealth::Failed {
            error: ErrorKind::Io,
        };
        assert_eq!(m.set_watcher(failed).watcher, failed);
        assert_eq!(m.snapshot().watcher, failed);
    }

    /// Base SQLite «dañada»: no se puede inventariar ni leer, y el error lleva su ruta y contenido.
    struct BrokenDb(PathBuf);

    impl Provider for BrokenDb {
        fn id(&self) -> &'static str {
            "opencode"
        }
        fn name(&self) -> &'static str {
            "OpenCode"
        }
        fn source(&self) -> crate::providers::Source {
            crate::providers::Source::Sqlite
        }
        fn db_inventory(
            &self,
            path: &Path,
        ) -> anyhow::Result<Option<crate::providers::DbInventory>> {
            anyhow::bail!("{}: contenido-privado", path.display())
        }
        fn read_db(
            &self,
            path: &Path,
            _: i64,
        ) -> anyhow::Result<(Vec<crate::providers::Record>, i64)> {
            Err(rusqlite::Error::InvalidQuery)
                .with_context(|| format!("abriendo {}: contenido-privado", path.display()))
        }
        fn log_roots(&self) -> Vec<PathBuf> {
            vec![self.0.clone()]
        }
        fn matches(&self, path: &Path) -> bool {
            path.extension().is_some_and(|e| e == "db")
        }
        fn parse_line(&self, _: &Path, _: &str) -> anyhow::Result<Vec<crate::providers::Record>> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn el_estado_no_lleva_rutas_ni_proyectos_ni_contenido_de_los_logs() {
        use crate::providers::claude_code::ClaudeCode;
        let dir = tempfile::tempdir().unwrap();
        let (logs, db) = (dir.path().join("proyecto-secreto"), dir.path().join("oc"));
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::create_dir_all(&db).unwrap();
        std::fs::write(
            logs.join("a.jsonl"),
            r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-09-25T10:00:00Z","cwd":"/home/ana/proyecto-secreto","message":{"model":"m","id":"a1","content":[{"type":"text","text":"contenido-privado"}],"usage":{"input_tokens":1,"output_tokens":1}}}"#,
        )
        .unwrap();
        std::fs::write(db.join("opencode.db"), "no es sqlite").unwrap();
        let providers: Vec<Box<dyn Provider>> = vec![
            Box::new(ClaudeCode::with_roots(vec![logs])),
            Box::new(BrokenDb(db)),
        ];
        let mut conn = crate::db::open_in_memory().unwrap();
        let stats = crate::ingest::scan_all(&mut conn, &providers).unwrap();
        let m = SourcesMonitor::new(&providers);
        let s = m.record(&stats, 1).unwrap();
        assert_eq!(source(&s, "claude-code").files, 1);
        let oc = source(&s, "opencode");
        assert_eq!((oc.errors, oc.last_error), (1, Some(ErrorKind::Database)));

        let json = serde_json::to_string(&s).unwrap();
        let root = dir.path().to_string_lossy().to_string();
        for secret in [
            root.as_str(),
            "proyecto-secreto",
            "contenido-privado",
            "/home/ana",
            "opencode.db",
        ] {
            assert!(!json.contains(secret), "{secret} en {json}");
        }
        assert!(!json.contains('/') && !json.contains('\\'), "{json}");
    }

    #[test]
    fn se_serializa_en_camel_case_con_el_estado_del_vigilante_etiquetado() {
        let m = monitor();
        m.record(&scan(true, &[("codex", counts(1, 1, 0))]), 7);
        let s = m.set_watcher(WatcherHealth::Failed {
            error: ErrorKind::PermissionDenied,
        });
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(
            json["watcher"],
            serde_json::json!({"state": "failed", "error": "permissionDenied"})
        );
        let codex = &json["sources"][1];
        assert_eq!(codex["lastScan"], 7);
        assert_eq!(codex["lastError"], "invalidData");
        assert_eq!(codex["health"], "warning");
        assert_eq!(json["sources"][0]["health"], "empty");
    }
}
