//! Lectura y parseo de lo nuevo de cada archivo.

use super::state::{fingerprint, FileState};
use super::walk::{file_identity, mtime_ms};
use crate::providers::{Provider, Record, Source};
use anyhow::Result;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use tracing::field::Empty;

/// Lo nuevo de un archivo, ya parseado y listo para escribir.
#[derive(Debug, Default)]
pub struct ParsedFile {
    pub(super) key: String,
    /// `None` en las bases SQLite (su identidad no se guarda).
    pub(super) file_id: Option<String>,
    /// Huella de lo leído; `None` en documentos completos y bases SQLite, que no siguen a medias.
    pub(super) fingerprint: Option<Vec<u8>>,
    pub(super) size: i64,
    pub(super) offset: i64,
    pub(super) mtime: i64,
    pub(super) records: Vec<Record>,
    pub(super) lines: usize,
    pub(super) bad_lines: usize,
}

/// Lee y parsea lo nuevo de `path` desde su estado anterior. `None` si no cambió (sin abrirlo).
#[tracing::instrument(name = "ingest_file", level = "debug", skip_all, fields(ruta = %path.display(), bytes = Empty, lines = Empty, records = Empty))]
pub fn read_file(
    provider: &dyn Provider,
    path: &Path,
    prev: Option<&FileState>,
) -> Result<Option<ParsedFile>> {
    let parsed = if provider.source() == Source::Sqlite {
        read_db(provider, path, prev)?
    } else {
        match read_jsonl(provider, path, prev)? {
            Some(p) => p,
            None => return Ok(None),
        }
    };
    let span = tracing::Span::current();
    span.record("lines", parsed.lines);
    span.record("records", parsed.records.len());
    Ok(Some(parsed))
}

fn read_jsonl(
    provider: &dyn Provider,
    path: &Path,
    prev: Option<&FileState>,
) -> Result<Option<ParsedFile>> {
    let meta = fs::metadata(path)?;
    let size = meta.len() as i64;
    let file_id = file_identity(&meta);
    let same_file = |s: &FileState| s.file_id == file_id && size >= s.offset;
    if prev.is_some_and(|s| s.file_id == file_id && s.offset == size) {
        return Ok(None);
    }
    // Un documento completo (no JSONL) se relee entero cada vez que cambia.
    let whole = provider.whole_file(path);
    let start = match prev {
        // A mitad de archivo solo si el proveedor conserva su estado; si no, se relee entero
        // (idempotente: llamadas, herramientas, turnos y eventos tienen id propio).
        Some(s) if !whole && same_file(s) && provider.knows(path) => s.offset,
        _ => 0,
    };
    if start == 0 {
        provider.reset(path);
    }

    let mut parsed = ParsedFile {
        key: path.to_string_lossy().to_string(),
        file_id: Some(file_id),
        size,
        mtime: mtime_ms(&meta),
        ..Default::default()
    };
    let feed = |line: &str, parsed: &mut ParsedFile| {
        parsed.lines += 1;
        match provider.parse_line(path, line) {
            Ok(records) => parsed.records.extend(records),
            Err(_) => parsed.bad_lines += 1,
        }
    };
    let mut reader = BufReader::with_capacity(READ_BUFFER, File::open(path)?);
    reader.seek(SeekFrom::Start(start as u64))?;
    let bytes;
    if whole {
        // Documento completo: todo el archivo es un único registro (aunque tenga saltos y no
        // acabe en salto de línea).
        let mut buf = Vec::new();
        bytes = reader.read_to_end(&mut buf)?;
        let text = String::from_utf8_lossy(&buf);
        let text = text.trim();
        if !text.is_empty() {
            feed(text, &mut parsed);
        }
        // Un documento que aún no parsea (escritura a medias) se reintenta desde 0.
        parsed.offset = if parsed.bad_lines > 0 {
            0
        } else {
            bytes as i64
        };
    } else {
        // Solo líneas completas; lo que quede tras el último \n espera a la siguiente pasada.
        let mut line = Vec::new();
        let mut consumed = 0;
        let mut read = 0;
        loop {
            line.clear();
            let n = reader.read_until(b'\n', &mut line)?;
            read += n;
            if n == 0 || line.last() != Some(&b'\n') {
                break;
            }
            consumed += n;
            let text = String::from_utf8_lossy(&line[..n - 1]);
            let text = text.trim();
            if !text.is_empty() {
                feed(text, &mut parsed);
            }
        }
        bytes = read;
        parsed.offset = start + consumed as i64;
        parsed.fingerprint = Some(fingerprint(path, parsed.offset)?);
    }
    tracing::Span::current().record("bytes", bytes);
    Ok(Some(parsed))
}

/// Base SQLite de un agente: el "offset" de `file_state` es el cursor de `time_updated`.
fn read_db(provider: &dyn Provider, path: &Path, prev: Option<&FileState>) -> Result<ParsedFile> {
    let meta = fs::metadata(path)?;
    let (records, cursor) = provider.read_db(path, prev.map_or(0, |s| s.offset))?;
    Ok(ParsedFile {
        key: path.to_string_lossy().to_string(),
        file_id: None,
        fingerprint: None,
        size: meta.len() as i64,
        offset: cursor,
        mtime: mtime_ms(&meta),
        lines: records.len(),
        records,
        bad_lines: 0,
    })
}

const READ_BUFFER: usize = 64 * 1024;

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
