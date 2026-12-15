//! Lectura incremental de logs: offset por archivo, upsert por id y nada se borra solo.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

mod pipeline;
mod read;
mod scan;
mod stale;
mod state;
#[cfg(test)]
mod test_support;
mod walk;
mod write;

pub use pipeline::BatchHooks;
pub use read::{read_file, ParsedFile};
pub use scan::{
    default_threads, scan_all, scan_all_with_threads, scan_paths, scan_paths_with_hooks,
    scan_with_hooks,
};
pub use state::{load_file_states, FileState};
pub use walk::walk;
pub use write::{ingest_file, project_of, write_file, WriteContext};

use crate::providers::Provider;
use anyhow::Result;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanStats {
    pub files: usize,
    pub lines: usize,
    pub records: usize,
    pub errors: usize,
    /// Carpetas de logs (o raíces) que no se pudieron leer enteras: sus archivos se conservan.
    pub unreadable: usize,
    /// Escaneo completo de las raíces (`false` en una relectura dirigida).
    pub full: bool,
    /// Lo mismo por proveedor (por su id), para el estado de las fuentes.
    #[serde(skip)]
    pub by_provider: BTreeMap<&'static str, crate::sources::ProviderScan>,
}

impl ScanStats {
    /// Un archivo de `provider` leído (o sin cambios).
    fn file_read(&mut self, provider: &'static str) {
        self.files += 1;
        self.by_provider.entry(provider).or_default().files += 1;
    }

    /// Un archivo de `provider` que no se pudo leer o escribir; del error solo queda su tipo.
    fn file_failed(&mut self, provider: &'static str, e: &anyhow::Error) {
        self.errors += 1;
        let p = self.by_provider.entry(provider).or_default();
        p.errors += 1;
        p.last_error = Some(crate::sources::classify(e));
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct FileResult {
    pub lines: usize,
    pub records: usize,
    pub bad_lines: usize,
    /// Tool calls nuevas de esta pasada (para el feed en vivo).
    pub new_tool_calls: Vec<String>,
}

/// Qué se hace con lo leído de un log que desaparece o se sustituye.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Retention {
    /// La caché dice lo mismo que leer desde cero los logs presentes: se retira (D10).
    #[default]
    FollowLogs,
    /// «Conservar el historial»: lo ya leído se queda aunque su log o su sesión desaparezcan.
    KeepHistory,
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Registra cada agente instalado o con carpeta de logs (aunque aún no tenga sesiones).
pub fn register_agents(conn: &Connection, providers: &[Box<dyn Provider>]) -> Result<()> {
    for p in providers {
        let roots = p.log_roots();
        let existing = roots.iter().find(|r| r.is_dir());
        if existing.is_none() && !p.installed() {
            continue;
        }
        let root = existing
            .or(roots.first())
            .map(|r| r.to_string_lossy().to_string())
            .unwrap_or_default();
        conn.execute(
            "INSERT INTO agents (id, name, log_root, first_seen) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET log_root = excluded.log_root",
            params![p.id(), p.name(), root, now_ms()],
        )?;
    }
    Ok(())
}

/// Garantiza la fila del agente (las sesiones la referencian).
fn ensure_agent(conn: &Connection, p: &dyn Provider) -> Result<()> {
    let root = p
        .log_roots()
        .first()
        .map(|r| r.to_string_lossy().to_string())
        .unwrap_or_default();
    conn.prepare_cached(
        "INSERT OR IGNORE INTO agents (id, name, log_root, first_seen) VALUES (?1, ?2, ?3, ?4)",
    )?
    .execute(params![p.id(), p.name(), root, now_ms()])?;
    Ok(())
}
