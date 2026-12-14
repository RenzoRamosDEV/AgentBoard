use agentboard_lib::{db, ingest, pricing, providers, queries};
use anyhow::{bail, Context, Result};
use rusqlite::{backup::Backup, backup::StepResult, Connection};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const REFRESH_INTERVAL: Duration = Duration::from_secs(30);

struct Snapshot {
    conn: Connection,
    completed_at: i64,
}

#[derive(Default)]
pub struct History {
    snapshot: Option<Snapshot>,
    last_attempt: Option<Instant>,
}

impl History {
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
            _ => super::run_tool(&snapshot.conn, name, args),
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

        // La ingesta confirma por lotes. La copia incluye file_state y solo se publica
        // cuando todos los lotes han terminado correctamente.
        let mut candidate = db::open_in_memory()?;
        if let Some(snapshot) = &self.snapshot {
            let backup = Backup::new(&snapshot.conn, &mut candidate)?;
            if backup.step(-1)? != StepResult::Done {
                bail!("No se pudo copiar la instantánea del historial");
            }
        }
        scan(&mut candidate, self.snapshot.is_some())
            .context("No se pudo escanear el historial")?;
        self.snapshot = Some(Snapshot {
            conn: candidate,
            completed_at: ingest::now_ms(),
        });
        Ok(true)
    }
}

pub fn local_scanner() -> impl FnMut(&mut Connection, bool) -> Result<()> {
    let mut readers = None;
    move |conn, incremental| {
        if !incremental {
            // Usa el catálogo local al arrancar: la caché de la app o el catálogo embebido.
            pricing::source::set_current(pricing::source::startup_catalog(
                db::data_dir().as_deref(),
            ));
            pricing::sync_prices(conn, &pricing::source::current().catalog)?;
        }
        let result = scan_logs(
            conn,
            readers.get_or_insert_with(providers::all),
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
