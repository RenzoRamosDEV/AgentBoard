use agentboard_lib::{db, ingest, pricing, providers, queries, settings};
use anyhow::{bail, Context, Result};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const REFRESH_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Default)]
pub enum DataSource {
    Local,
    #[default]
    Isolated,
}

impl DataSource {
    fn price_cache_dir(self) -> Option<PathBuf> {
        match self {
            Self::Local => db::data_dir(),
            Self::Isolated => None,
        }
    }

    fn providers(self) -> Vec<Box<dyn providers::Provider>> {
        match self {
            Self::Local => providers::all(),
            Self::Isolated => Vec::new(),
        }
    }

    pub fn settings_path(self) -> Option<PathBuf> {
        match self {
            Self::Local => settings::default_path(),
            Self::Isolated => None,
        }
    }
}

struct Snapshot {
    conn: Connection,
    completed_at: i64,
}

#[derive(Default)]
pub struct History {
    source: DataSource,
    snapshot: Option<Snapshot>,
    last_attempt: Option<Instant>,
}

impl History {
    pub fn new(source: DataSource) -> Self {
        Self {
            source,
            ..Self::default()
        }
    }

    pub fn call(
        &mut self,
        name: &str,
        args: &Value,
        now: Instant,
        scan: impl FnOnce(&mut Connection, bool) -> Result<()>,
    ) -> Result<Value> {
        let refreshed =
            (name == "refresh" || self.snapshot.is_none()) && self.refresh(now, scan)?;
        let snapshot = self.snapshot.as_ref().context(
            "El historial aún no está disponible. Espera 30 segundos y vuelve a intentarlo.",
        )?;
        match name {
            "refresh" => Ok(json!({
                "refreshed": refreshed,
                "lastScanCompletedAt": snapshot.completed_at,
            })),
            "get_data_info" => {
                let mut info = serde_json::to_value(queries::data_info(&snapshot.conn)?)?;
                info["lastScanCompletedAt"] = json!(snapshot.completed_at);
                Ok(info)
            }
            _ => super::run_tool(&snapshot.conn, name, args, self.source),
        }
    }

    fn refresh(
        &mut self,
        now: Instant,
        scan: impl FnOnce(&mut Connection, bool) -> Result<()>,
    ) -> Result<bool> {
        if self
            .last_attempt
            .is_some_and(|last| now.duration_since(last) < REFRESH_INTERVAL)
        {
            return Ok(false);
        }
        self.last_attempt = Some(now);

        // La ingesta confirma por lotes con SAVEPOINT. Un refresco incremental escribe en la base
        // publicada dentro de una transacción que solo se confirma si todos los lotes terminan: si
        // falla, ROLLBACK la deja como estaba. Así no hay dos copias de la base en memoria (el
        // diario de deshacer solo guarda las páginas modificadas). El servidor atiende una
        // petición cada vez, así que ninguna consulta ve el estado intermedio.
        if let Some(snapshot) = &mut self.snapshot {
            snapshot.conn.execute_batch("BEGIN")?;
            let scanned = scan(&mut snapshot.conn, true);
            if let Err(e) = scanned.and_then(|()| Ok(snapshot.conn.execute_batch("COMMIT")?)) {
                if !snapshot.conn.is_autocommit() {
                    snapshot.conn.execute_batch("ROLLBACK")?;
                }
                return Err(e.context("No se pudo escanear el historial"));
            }
            snapshot.completed_at = ingest::now_ms();
            return Ok(true);
        }
        let mut candidate = db::open_in_memory()?;
        scan(&mut candidate, false).context("No se pudo escanear el historial")?;
        self.snapshot = Some(Snapshot {
            conn: candidate,
            completed_at: ingest::now_ms(),
        });
        Ok(true)
    }
}

pub fn scanner(source: DataSource) -> impl FnMut(&mut Connection, bool) -> Result<()> {
    let mut readers = None;
    move |conn, incremental| {
        if !incremental {
            // Usa la caché del perfil local cuando corresponde y el catálogo embebido en su ausencia.
            pricing::source::set_current(pricing::source::startup_catalog(
                source.price_cache_dir().as_deref(),
            ));
            pricing::sync_prices(conn, &pricing::source::current().catalog)?;
        }
        let result = scan_logs(
            conn,
            readers.get_or_insert_with(|| source.providers()),
            incremental,
        );
        if result.is_err() {
            // El estado de los lectores puede haber avanzado más allá de la copia publicada.
            readers = None;
        }
        result
    }
}

fn scan_logs(
    conn: &mut Connection,
    readers: &[Box<dyn providers::Provider>],
    incremental: bool,
) -> Result<()> {
    let stats = ingest::scan_all(conn, readers)?;
    if incremental && stats.errors > 0 {
        bail!("El refresco registró errores en {} archivos", stats.errors);
    }
    Ok(())
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
