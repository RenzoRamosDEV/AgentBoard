//! Estado guardado de cada archivo: cursor, identidad y huella.

use crate::providers::DbInventory;
use anyhow::Result;
use rusqlite::Connection;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Lo guardado de un archivo en la pasada anterior.
#[derive(Debug, Clone, PartialEq)]
pub struct FileState {
    pub file_id: String,
    pub offset: i64,
}

const SELECT_FILE_STATES: &str = "SELECT path, file_id, offset FROM file_state";

/// Lo que se ve de un archivo antes de leerlo.
pub(super) enum Seen {
    /// Log: identidad, tamaño y fecha.
    Log(String, i64, i64),
    /// Base SQLite: sesiones presentes y marca más reciente.
    Db(DbInventory),
}

/// Bytes del principio y del final de lo leído de un log que forman su huella.
const FINGERPRINT_BYTES: u64 = 256;

/// Primeros y últimos `FINGERPRINT_BYTES` antes de `offset` (menos si el archivo es más corto).
pub(super) fn fingerprint(path: &Path, offset: i64) -> std::io::Result<Vec<u8>> {
    let end = offset.max(0) as u64;
    let head = end.min(FINGERPRINT_BYTES);
    let tail = end.saturating_sub(FINGERPRINT_BYTES).max(head);
    let mut file = File::open(path)?;
    let mut out = Vec::new();
    file.by_ref().take(head).read_to_end(&mut out)?;
    file.seek(SeekFrom::Start(tail))?;
    file.take(end - tail).read_to_end(&mut out)?;
    Ok(out)
}

pub(super) const SELECT_FILE_STATE: &str = "SELECT file_id, offset FROM file_state WHERE path = ?1";

/// Estado de todos los archivos leídos, en una sola consulta.
pub fn load_file_states(conn: &Connection) -> Result<HashMap<String, FileState>> {
    let mut stmt = conn.prepare_cached(SELECT_FILE_STATES)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            FileState {
                file_id: r.get(1)?,
                offset: r.get(2)?,
            },
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Hace releer enteros los rollouts de Codex con llamadas guardadas sin modelo: una versión
/// anterior seguía a mitad de archivo con un estado que aún no conocía el modelo. La relectura
/// corrige esas filas en su sitio (mismos ids), sin borrar nada.
pub(super) fn reread_codex_without_model(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "UPDATE file_state SET offset = 0, file_id = '', fingerprint = NULL
           WHERE agent_id = 'codex'
             AND id IN (SELECT file FROM session_files
                        WHERE session_id IN (SELECT session_id FROM calls WHERE model = ''))",
    )?;
    Ok(())
}

/// Misma identidad y nada tras el offset guardado. Si no se puede consultar, no se da por
/// igual: la lectura dirá el error.
pub(super) fn is_unchanged(seen: Option<&Seen>, prev: Option<&FileState>) -> bool {
    match (seen, prev) {
        (Some(Seen::Log(identity, len, _)), Some(prev)) => {
            *identity == prev.file_id && *len == prev.offset
        }
        _ => false,
    }
}
