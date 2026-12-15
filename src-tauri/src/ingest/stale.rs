//! Bajas: archivos desaparecidos o sustituidos y lo que se hace con lo leído de ellos.

use super::state::{fingerprint, Seen};
use super::Retention;
use crate::providers::{DbInventory, Provider};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Un archivo de `file_state`.
pub(super) struct Tracked {
    id: i64,
    pub(super) path: String,
    agent: String,
    pub(super) file_id: String,
    pub(super) offset: i64,
    mtime: i64,
    fingerprint: Option<Vec<u8>>,
}

const SELECT_TRACKED: &str =
    "SELECT id, path, agent_id, file_id, offset, mtime, fingerprint FROM file_state";

fn tracked_row(r: &rusqlite::Row) -> rusqlite::Result<Tracked> {
    Ok(Tracked {
        id: r.get(0)?,
        path: r.get(1)?,
        agent: r.get(2)?,
        file_id: r.get(3)?,
        offset: r.get(4)?,
        mtime: r.get(5)?,
        fingerprint: r.get(6)?,
    })
}

/// Los archivos de `file_state` con esas rutas.
pub(super) fn load_tracked_paths<'a>(
    conn: &Connection,
    paths: impl IntoIterator<Item = &'a PathBuf>,
) -> Result<Vec<Tracked>> {
    let mut stmt = conn.prepare_cached(&format!("{SELECT_TRACKED} WHERE path = ?1"))?;
    let mut out = Vec::new();
    for path in paths {
        let row = stmt
            .query_row([path.to_string_lossy()], tracked_row)
            .optional()?;
        out.extend(row);
    }
    Ok(out)
}

pub(super) fn load_tracked(conn: &Connection) -> Result<Vec<Tracked>> {
    let mut stmt = conn.prepare_cached(SELECT_TRACKED)?;
    let rows = stmt.query_map([], tracked_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Archivos leídos antes que ya no están, o que se sustituyeron (otra identidad) o encogieron:
/// sus datos se retiran y las sesiones a las que aportaban se rehacen leyendo de cero sus otros
/// archivos, para que la caché diga lo mismo que leer los logs presentes desde cero (D10). Solo
/// mira los archivos de los proveedores de este escaneo, y no da por desaparecidos los que están
/// bajo `unreadable`. Con `Retention::KeepHistory` no retira nada (ver `keep_stale_files`). Si
/// cambió algo, devuelve las rutas de los archivos relacionados que se releerán desde el principio.
pub(super) fn forget_stale_files(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    seen: &[Option<Seen>],
    index: &HashMap<&std::ffi::OsStr, usize>,
    unreadable: &[PathBuf],
    tracked: &[Tracked],
    retention: Retention,
) -> Result<Option<Vec<String>>> {
    let agents: Vec<&str> = providers.iter().map(|p| p.id()).collect();
    let (mut gone, mut changed) = (Vec::new(), Vec::new());
    for t in tracked {
        if !agents.contains(&t.agent.as_str()) {
            continue;
        }
        let replaced = match index.get(std::ffi::OsStr::new(&t.path)) {
            // Bajo una carpeta que no se pudo leer no se sabe si sigue: se conserva.
            None if unreadable.iter().any(|d| Path::new(&t.path).starts_with(d)) => false,
            None => {
                gone.push(t.id);
                false
            }
            Some(k) => match &seen[*k] {
                Some(Seen::Log(identity, len, mtime)) => {
                    (!t.file_id.is_empty() && *identity != t.file_id)
                        || *len < t.offset
                        || ((*len != t.offset || *mtime != t.mtime) && !same_content(t))
                }
                // Base restaurada (el cursor va por delante de todo lo que hay) o con sesiones
                // borradas: se relee de cero.
                Some(Seen::Db(inventory)) => {
                    inventory.newest < t.offset || lost_sessions(conn, t.id, inventory)?
                }
                None => false,
            },
        };
        if replaced {
            changed.push(t.id);
        }
    }
    if gone.is_empty() && changed.is_empty() {
        return Ok(None);
    }
    if retention == Retention::KeepHistory {
        keep_stale_files(conn, &gone, &changed)?;
        return Ok(Some(Vec::new()));
    }
    let tx = conn.savepoint()?;
    tx.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS stale_files (id INTEGER PRIMARY KEY);
         CREATE TEMP TABLE IF NOT EXISTS stale_sessions (id TEXT PRIMARY KEY);
         DELETE FROM stale_files; DELETE FROM stale_sessions;",
    )?;
    for id in gone.iter().chain(&changed) {
        tx.execute("INSERT OR IGNORE INTO stale_files VALUES (?1)", [id])?;
    }
    tx.execute_batch(
        "INSERT INTO stale_sessions
           SELECT DISTINCT session_id FROM session_files WHERE file IN (SELECT id FROM stale_files);",
    )?;
    let related: Vec<String> = tx
        .prepare(
            "SELECT path FROM file_state
             WHERE id IN (SELECT file FROM session_files
                          WHERE session_id IN (SELECT id FROM stale_sessions))
               AND id NOT IN (SELECT id FROM stale_files)",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute_batch(
        "-- Los demás archivos de esas sesiones se releen enteros.
         UPDATE file_state SET offset = 0, file_id = '', fingerprint = NULL
           WHERE id IN (SELECT file FROM session_files
                        WHERE session_id IN (SELECT id FROM stale_sessions))
              OR id IN (SELECT id FROM stale_files);
         DELETE FROM calls WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM tool_calls WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM turns WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM events WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM daily_stats WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM tool_stats WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM session_files WHERE session_id IN (SELECT id FROM stale_sessions);
         DELETE FROM sessions WHERE id IN (SELECT id FROM stale_sessions);",
    )?;
    for id in &gone {
        tx.execute("DELETE FROM file_state WHERE id = ?1", [id])?;
    }
    tx.execute_batch("DELETE FROM stale_files; DELETE FROM stale_sessions;")?;
    crate::derived::refresh(&tx)?;
    tx.commit()?;
    tracing::debug!(
        desaparecidos = gone.len(),
        cambiados = changed.len(),
        "agentboard: datos de logs retirados de la caché"
    );
    Ok(Some(related))
}

/// «Conservar el historial»: lo leído de archivos desaparecidos o sustituidos se queda como
/// histórico. Se desvinculan de sus sesiones (que así no se rehacen por ellos más adelante); los
/// desaparecidos dejan de rastrearse y los sustituidos o encogidos se releen de cero: lo nuevo se
/// suma por id, sin duplicar lo que ya estaba.
fn keep_stale_files(conn: &mut Connection, gone: &[i64], changed: &[i64]) -> Result<()> {
    let tx = conn.savepoint()?;
    for id in gone.iter().chain(changed) {
        tx.execute("DELETE FROM session_files WHERE file = ?1", [id])?;
    }
    for id in gone {
        tx.execute("DELETE FROM file_state WHERE id = ?1", [id])?;
    }
    for id in changed {
        tx.execute(
            "UPDATE file_state SET offset = 0, file_id = '', fingerprint = NULL WHERE id = ?1",
            [id],
        )?;
    }
    tx.commit()?;
    tracing::debug!(
        desaparecidos = gone.len(),
        cambiados = changed.len(),
        "agentboard: archivos de logs desvinculados; sus datos se conservan"
    );
    Ok(())
}

/// ¿Aportó el archivo `file` alguna sesión que ya no está en su base?
fn lost_sessions(conn: &Connection, file: i64, inventory: &DbInventory) -> Result<bool> {
    let mut stmt = conn.prepare_cached("SELECT session_id FROM session_files WHERE file = ?1")?;
    let mut rows = stmt.query([file])?;
    while let Some(row) = rows.next()? {
        if !inventory.sessions.contains(&row.get::<_, String>(0)?) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// ¿Sigue el archivo empezando por lo que se leyó? Sin huella, o si no se puede leer, no se da por
/// sustituido: la lectura dirá el error.
fn same_content(t: &Tracked) -> bool {
    t.fingerprint.as_ref().is_none_or(|known| {
        fingerprint(Path::new(&t.path), t.offset).map_or(true, |now| now == *known)
    })
}

#[cfg(test)]
#[path = "stale_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "retention_tests.rs"]
mod retention_tests;
