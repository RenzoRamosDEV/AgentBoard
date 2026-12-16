//! Escaneos: completo de las raíces o dirigido a unas rutas, con la misma tubería.

use super::pipeline::{read_and_write, BatchHooks, Sink};
use super::stale::{forget_stale_files, load_tracked, load_tracked_paths};
use super::state::{load_file_states, reread_codex_without_model, FileState, Seen};
use super::walk::{file_identity, is_file, is_missing, list_dir, mtime_ms, walk_with, Entries};
use super::{register_agents, Retention, ScanStats};
use crate::providers::{Provider, Source};
use anyhow::Result;
use rusqlite::Connection;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use tracing::field::Empty;

/// Escaneo completo: importa todo lo que haya en disco (solo lo nuevo si ya se importó).
pub fn scan_all(conn: &mut Connection, providers: &[Box<dyn Provider>]) -> Result<ScanStats> {
    scan_all_with_threads(conn, providers, default_threads())
}

/// `scan_all` leyendo y parseando con `threads` hilos (el resultado no depende de cuántos).
pub fn scan_all_with_threads(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    threads: usize,
) -> Result<ScanStats> {
    scan(
        &mut Sink { conn, hooks: None },
        providers,
        threads,
        &list_dir,
        Retention::FollowLogs,
    )
}

/// `scan_all` avisando a `hooks` entre lotes: tras confirmar cada uno y mientras se espera a los
/// lectores de archivos (el hilo de ingesta atiende ahí otros trabajos, como un cambio de precios).
pub fn scan_with_hooks(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    hooks: &mut dyn BatchHooks,
    retention: Retention,
) -> Result<ScanStats> {
    scan(
        &mut Sink {
            conn,
            hooks: Some(hooks),
        },
        providers,
        default_threads(),
        &list_dir,
        retention,
    )
}

/// Relectura dirigida: solo las rutas dadas (y los archivos relacionados que su limpieza obligue a
/// releer), con la misma tubería que el escaneo completo.
pub fn scan_paths(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    paths: &BTreeSet<PathBuf>,
) -> Result<ScanStats> {
    scan_given(
        &mut Sink { conn, hooks: None },
        providers,
        paths,
        &is_file,
        Retention::FollowLogs,
    )
}

/// `scan_paths` avisando a `hooks` entre lotes, como `scan_with_hooks`.
pub fn scan_paths_with_hooks(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    paths: &BTreeSet<PathBuf>,
    hooks: &mut dyn BatchHooks,
    retention: Retention,
) -> Result<ScanStats> {
    scan_given(
        &mut Sink {
            conn,
            hooks: Some(hooks),
        },
        providers,
        paths,
        &is_file,
        retention,
    )
}

pub fn default_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

#[tracing::instrument(name = "scan_all", level = "info", skip_all, fields(files = Empty, lines = Empty, records = Empty, errors = Empty))]
pub(super) fn scan(
    db: &mut Sink,
    providers: &[Box<dyn Provider>],
    threads: usize,
    list: &dyn Fn(&Path) -> Entries,
    retention: Retention,
) -> Result<ScanStats> {
    let mut found: Vec<(usize, PathBuf)> = Vec::new();
    let mut unreadable: Vec<PathBuf> = Vec::new();
    let mut unreadable_by: Vec<(&'static str, usize)> = Vec::new();
    for (i, p) in providers.iter().enumerate() {
        let before = unreadable.len();
        for root in p.log_roots() {
            let w = walk_with(&root, list);
            found.extend(
                w.files
                    .into_iter()
                    .filter(|path| p.matches(path))
                    .map(|path| (i, path)),
            );
            unreadable.extend(w.unreadable);
        }
        let failed = unreadable.len() - before;
        if failed > 0 {
            unreadable_by.push((p.id(), failed));
            tracing::warn!(
                proveedor = p.id(),
                carpetas = failed,
                "agentboard: carpetas de logs que no se pudieron leer; sus datos se conservan"
            );
        }
    }
    let seen = identities(providers, &found);
    let index = path_index(&found);
    let states = {
        let conn = &mut *db.conn;
        register_agents(conn, providers)?;
        reread_codex_without_model(conn)?;
        let tracked = load_tracked(conn)?;
        let forgot = forget_stale_files(
            conn,
            providers,
            &seen,
            &index,
            &unreadable,
            &tracked,
            retention,
        )?;
        let states = if forgot.is_some() {
            load_file_states(conn)?
        } else {
            tracked
                .into_iter()
                .map(|t| {
                    (
                        t.path,
                        FileState {
                            file_id: t.file_id,
                            offset: t.offset,
                        },
                    )
                })
                .collect()
        };
        forget_unused_projects(conn)?;
        (states, forgot.is_some())
    };
    let (states, forgot) = states;
    if forgot {
        db.committed(&crate::derived::Touched::everything())?;
    }
    let mut stats = read_and_write(db, providers, found, seen, &states, threads)?;
    for (provider, failed) in unreadable_by {
        stats.by_provider.entry(provider).or_default().unreadable = failed;
    }
    Ok(ScanStats {
        full: true,
        unreadable: unreadable.len(),
        ..stats
    })
}

#[tracing::instrument(name = "scan_paths", level = "debug", skip_all, fields(paths = paths.len(), files = Empty, lines = Empty, records = Empty, errors = Empty))]
pub(super) fn scan_given(
    db: &mut Sink,
    providers: &[Box<dyn Provider>],
    paths: &BTreeSet<PathBuf>,
    probe: &dyn Fn(&Path) -> std::io::Result<bool>,
    retention: Retention,
) -> Result<ScanStats> {
    let roots: Vec<Vec<PathBuf>> = providers.iter().map(|p| p.log_roots()).collect();
    let mut unreadable: Vec<PathBuf> = Vec::new();
    let mut found = existing(plan_paths(providers, &roots, paths), probe, &mut unreadable);
    let mut seen = identities(providers, &found);
    let forgot = {
        let conn = &mut *db.conn;
        let tracked = load_tracked_paths(conn, paths.iter())?;
        let index = path_index(&found);
        if let Some(related) = forget_stale_files(
            conn,
            providers,
            &seen,
            &index,
            &unreadable,
            &tracked,
            retention,
        )? {
            let extra: Vec<PathBuf> = related
                .into_iter()
                .map(PathBuf::from)
                .filter(|p| !paths.contains(p))
                .collect();
            let extra = existing(
                plan_paths(providers, &roots, &extra),
                probe,
                &mut unreadable,
            );
            if !extra.is_empty() {
                found = plan_paths(
                    providers,
                    &roots,
                    found.iter().chain(&extra).map(|(_, p)| p),
                );
                seen = identities(providers, &found);
            }
            forget_unused_projects(conn)?;
            true
        } else {
            false
        }
    };
    if !unreadable.is_empty() {
        tracing::warn!(
            archivos = unreadable.len(),
            "agentboard: archivos de logs que no se pudieron comprobar; sus datos se conservan"
        );
    }
    if forgot {
        db.committed(&crate::derived::Touched::everything())?;
    }
    let states = load_tracked_paths(db.conn, found.iter().map(|(_, p)| p))?
        .into_iter()
        .map(|t| {
            (
                t.path,
                FileState {
                    file_id: t.file_id,
                    offset: t.offset,
                },
            )
        })
        .collect();
    let threads = default_threads();
    let stats = read_and_write(db, providers, found, seen, &states, threads)?;
    Ok(ScanStats {
        unreadable: unreadable.len(),
        ..stats
    })
}

/// Las rutas de `planned` que son archivos. Las que no se pudieron comprobar (por un error que no
/// dice que no existen) van a `unreadable`: no se sabe si siguen, así que no se dan de baja.
fn existing(
    planned: Vec<(usize, PathBuf)>,
    probe: &dyn Fn(&Path) -> std::io::Result<bool>,
    unreadable: &mut Vec<PathBuf>,
) -> Vec<(usize, PathBuf)> {
    planned
        .into_iter()
        .filter(|(_, path)| match probe(path) {
            Ok(file) => file,
            Err(e) if is_missing(&e) => false,
            Err(_) => {
                unreadable.push(path.clone());
                false
            }
        })
        .collect()
}

/// Cada ruta con el primer proveedor que la reconoce bajo una de sus raíces, en el orden del
/// escaneo completo (proveedor, raíz, ruta); las que ninguno reconoce se descartan.
fn plan_paths<'a>(
    providers: &[Box<dyn Provider>],
    roots: &[Vec<PathBuf>],
    paths: impl IntoIterator<Item = &'a PathBuf>,
) -> Vec<(usize, PathBuf)> {
    let mut planned: Vec<(usize, usize, PathBuf)> = paths
        .into_iter()
        .filter_map(|path| {
            providers.iter().enumerate().find_map(|(i, p)| {
                let r = roots[i].iter().position(|root| path.starts_with(root))?;
                p.matches(path).then(|| (i, r, path.clone()))
            })
        })
        .collect();
    planned.sort();
    planned.dedup();
    planned.into_iter().map(|(i, _, path)| (i, path)).collect()
}

/// Lo que se ve de cada archivo, una sola vez: lo usan la limpieza y el plan. `None` si no se pudo
/// consultar (la lectura dirá el error).
fn identities(providers: &[Box<dyn Provider>], found: &[(usize, PathBuf)]) -> Vec<Option<Seen>> {
    found
        .iter()
        .map(|(i, path)| match providers[*i].source() {
            Source::Jsonl => fs::metadata(path)
                .ok()
                .map(|m| Seen::Log(file_identity(&m), m.len() as i64, mtime_ms(&m))),
            Source::Sqlite => providers[*i]
                .db_inventory(path)
                .ok()
                .flatten()
                .map(Seen::Db),
        })
        .collect()
}

fn path_index(found: &[(usize, PathBuf)]) -> HashMap<&std::ffi::OsStr, usize> {
    found
        .iter()
        .enumerate()
        .map(|(k, (_, path))| (path.as_os_str(), k))
        .collect()
}

/// Proyectos creados por un `cwd` pasajero (versiones anteriores) que ninguna sesión usa.
fn forget_unused_projects(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM projects WHERE id NOT IN (SELECT project_id FROM sessions WHERE project_id IS NOT NULL)", [])?;
    Ok(())
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
