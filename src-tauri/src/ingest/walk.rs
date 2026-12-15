//! Recorrido y sondeo del sistema de archivos.

use std::fs;
use std::path::{Path, PathBuf};
use tracing::field::Empty;

/// Qué es una entrada de carpeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Dir,
    File,
    Other,
}

/// Lo que da listar una carpeta: la carpeta entera puede fallar, o solo alguna entrada.
pub(super) type Entries = std::io::Result<Vec<std::io::Result<(PathBuf, Kind)>>>;

/// Archivos encontrados y carpetas que no se pudieron leer enteras.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Walk {
    pub(super) files: Vec<PathBuf>,
    pub(super) unreadable: Vec<PathBuf>,
}

/// ¿Es `path` un archivo (siguiendo enlaces)? `Err` si no se pudo comprobar o no existe.
pub(super) fn is_file(path: &Path) -> std::io::Result<bool> {
    fs::metadata(path).map(|m| m.is_file())
}

/// Lista `dir` en el sistema de archivos, sin seguir enlaces.
pub(super) fn list_dir(dir: &Path) -> Entries {
    Ok(fs::read_dir(dir)?
        .map(|e| {
            let e = e?;
            let t = e.file_type()?;
            let kind = if t.is_dir() {
                Kind::Dir
            } else if t.is_file() {
                Kind::File
            } else {
                Kind::Other
            };
            Ok((e.path(), kind))
        })
        .collect())
}

/// Archivos bajo `root`, recursivo, sin seguir enlaces.
pub fn walk(root: &Path) -> Vec<PathBuf> {
    walk_with(root, &list_dir).files
}

/// Recorre `root` listando con `list`.
#[tracing::instrument(name = "walk", level = "debug", skip_all, fields(raiz = %root.display(), files = Empty))]
pub(super) fn walk_with(root: &Path, list: &dyn Fn(&Path) -> Entries) -> Walk {
    let mut out = Walk::default();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match list(&dir) {
            Ok(entries) => entries,
            // Lo que no existe (o no es carpeta) no tiene archivos que conservar.
            Err(e) if is_missing(&e) => continue,
            Err(_) => {
                out.unreadable.push(dir);
                continue;
            }
        };
        let mut complete = true;
        for entry in entries {
            match entry {
                Ok((path, Kind::Dir)) => stack.push(path),
                Ok((path, Kind::File)) => out.files.push(path),
                Ok((_, Kind::Other)) => {}
                Err(_) => complete = false,
            }
        }
        if !complete {
            out.unreadable.push(dir);
        }
    }
    out.files.sort();
    out.unreadable.sort();
    tracing::Span::current().record("files", out.files.len());
    out
}

/// ¿Dice el error que la ruta no existe (o que no es carpeta una de sus partes)?
pub(super) fn is_missing(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    )
}

#[cfg(unix)]
pub(super) fn file_identity(meta: &fs::Metadata) -> String {
    use std::os::unix::fs::MetadataExt;
    format!("{}:{}", meta.dev(), meta.ino())
}

#[cfg(not(unix))]
pub(super) fn file_identity(_meta: &fs::Metadata) -> String {
    // Sin identidad estable en std: la sustitución la delatan el tamaño y la huella del contenido.
    String::new()
}

pub(super) fn mtime_ms(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
#[path = "walk_tests.rs"]
mod tests;
