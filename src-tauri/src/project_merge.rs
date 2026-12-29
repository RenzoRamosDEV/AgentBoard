//! Fusiones de proyectos: un proyecto (p. ej. un worktree fuera de `.claude/worktrees/`) cuenta
//! como parte de otro, el principal. Se guardan en los ajustes y solo cambian a qué grupo
//! (`projects.repo_root`) pertenece cada carpeta en la caché; los logs de los agentes no se tocan.

use crate::{project_path, settings};
use anyhow::Result;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::RwLock;

/// `from` (raíz del repo de un proyecto) cuenta como parte de `into`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMerge {
    pub from: String,
    pub from_name: String,
    pub into: String,
    pub into_name: String,
}

/// Proyecto tal como lo leyó la ingesta, sin fusiones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub root: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeError {
    Empty,
    SelfMerge,
    Unknown(String),
    AlreadyMerged(String),
    NotMerged(String),
    Chain(String),
}

impl std::fmt::Display for MergeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => f.write_str("elige al menos un proyecto que fusionar"),
            Self::SelfMerge => f.write_str("un proyecto no se puede fusionar consigo mismo"),
            Self::Unknown(root) => write!(f, "proyecto desconocido: {root}"),
            Self::AlreadyMerged(root) => write!(f, "{root} ya está fusionado en otro proyecto"),
            Self::NotMerged(root) => write!(f, "{root} no está fusionado"),
            Self::Chain(root) => write!(f, "{root} está fusionado y no puede ser el principal"),
        }
    }
}

impl std::error::Error for MergeError {}

fn same(a: &str, b: &str) -> bool {
    project_path::same_key(a, b)
}

fn find<'a>(known: &'a [Project], root: &str) -> Result<&'a Project, MergeError> {
    known
        .iter()
        .find(|p| same(&p.root, root))
        .ok_or_else(|| MergeError::Unknown(root.to_string()))
}

/// Fusiona `from` en `into`. Lo que ya estaba fusionado en uno de `from` pasa a `into`, para que
/// nunca haya cadenas.
pub fn merge(
    current: &[ProjectMerge],
    known: &[Project],
    into: &str,
    from: &[String],
) -> Result<Vec<ProjectMerge>, MergeError> {
    let main = find(known, into)?;
    let mut sources: Vec<&Project> = Vec::new();
    for root in from {
        let source = find(known, root)?;
        if same(&source.root, &main.root) {
            return Err(MergeError::SelfMerge);
        }
        if !sources.iter().any(|s| same(&s.root, &source.root)) {
            sources.push(source);
        }
    }
    if sources.is_empty() {
        return Err(MergeError::Empty);
    }
    if current.iter().any(|m| same(&m.from, &main.root)) {
        return Err(MergeError::Chain(main.root.clone()));
    }
    if let Some(s) = sources
        .iter()
        .find(|s| current.iter().any(|m| same(&m.from, &s.root)))
    {
        return Err(MergeError::AlreadyMerged(s.root.clone()));
    }
    let mut merged: Vec<ProjectMerge> = current
        .iter()
        .cloned()
        .map(|mut m| {
            if sources.iter().any(|s| same(&s.root, &m.into)) {
                m.into.clone_from(&main.root);
                m.into_name.clone_from(&main.name);
            }
            m
        })
        .collect();
    merged.extend(sources.iter().map(|s| ProjectMerge {
        from: s.root.clone(),
        from_name: s.name.clone(),
        into: main.root.clone(),
        into_name: main.name.clone(),
    }));
    Ok(merged)
}

pub fn separate(current: &[ProjectMerge], from: &str) -> Result<Vec<ProjectMerge>, MergeError> {
    let index = current
        .iter()
        .position(|m| same(&m.from, from))
        .ok_or_else(|| MergeError::NotMerged(from.to_string()))?;
    let mut left = current.to_vec();
    left.remove(index);
    Ok(left)
}

/// Fusiones de un nivel: ninguna consigo mismo, ningún proyecto fusionado dos veces y ningún
/// principal fusionado a su vez.
pub fn validate(merges: &[ProjectMerge]) -> Result<(), MergeError> {
    for (i, m) in merges.iter().enumerate() {
        if same(&m.from, &m.into) {
            return Err(MergeError::SelfMerge);
        }
        if merges[..i].iter().any(|o| same(&o.from, &m.from)) {
            return Err(MergeError::AlreadyMerged(m.from.clone()));
        }
        if merges.iter().any(|o| same(&o.from, &m.into)) {
            return Err(MergeError::Chain(m.into.clone()));
        }
    }
    Ok(())
}

/// Raíz del grupo al que pertenece `root`. Un archivo editado a mano puede traer cadenas, que se
/// siguen, o ciclos, que dejan el proyecto sin fusionar.
pub fn resolve<'a>(merges: &'a [ProjectMerge], root: &'a str) -> &'a str {
    let mut at = root;
    for _ in 0..=merges.len() {
        match merges.iter().find(|m| same(&m.from, at)) {
            Some(m) if !same(&m.into, at) => at = &m.into,
            Some(_) => return root,
            None => return at,
        }
    }
    root
}

pub fn known_projects(conn: &Connection) -> Result<Vec<Project>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT COALESCE(own_root, repo_root), COALESCE(own_name, name)
         FROM projects ORDER BY 1",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Project {
            root: r.get(0)?,
            name: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[derive(PartialEq)]
struct Row {
    id: i64,
    root: String,
    name: String,
    own_root: Option<String>,
    own_name: Option<String>,
}

impl Row {
    fn natural(&self) -> Project {
        Project {
            root: self.own_root.clone().unwrap_or_else(|| self.root.clone()),
            name: self.own_name.clone().unwrap_or_else(|| self.name.clone()),
        }
    }
}

/// Fila de la carpeta `id` (de raíz y nombre propios `natural`) en su grupo: la del principal,
/// con la grafía y el nombre que ya tiene en la caché o, si no tiene filas, los de la fusión.
fn grouped(
    id: i64,
    natural: &Project,
    naturals: &HashMap<String, &Project>,
    merges: &[ProjectMerge],
) -> Row {
    let target = resolve(merges, &natural.root);
    if same(target, &natural.root) {
        return Row {
            id,
            root: natural.root.clone(),
            name: natural.name.clone(),
            own_root: None,
            own_name: None,
        };
    }
    let main = naturals
        .get(&project_path::key(target))
        .map(|p| (*p).clone())
        .unwrap_or_else(|| Project {
            root: target.to_string(),
            name: merges
                .iter()
                .find(|m| same(&m.into, target))
                .map_or_else(|| target.to_string(), |m| m.into_name.clone()),
        });
    Row {
        id,
        root: main.root,
        name: main.name,
        own_root: Some(natural.root.clone()),
        own_name: Some(natural.name.clone()),
    }
}

/// Lleva cada carpeta de la caché a su grupo según `merges` y devuelve si cambió alguna. Con
/// `merges` vacío todo vuelve a la raíz y el nombre que le dio la ingesta.
pub fn apply(conn: &Connection, merges: &[ProjectMerge]) -> Result<bool> {
    let rows: Vec<Row> = conn
        .prepare("SELECT id, repo_root, name, own_root, own_name FROM projects")?
        .query_map([], |r| {
            Ok(Row {
                id: r.get(0)?,
                root: r.get(1)?,
                name: r.get(2)?,
                own_root: r.get(3)?,
                own_name: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let naturals: Vec<Project> = rows.iter().map(Row::natural).collect();
    // Clave normalizada de cada raíz, calculada una vez (la primera fila gana, como `find`):
    // buscar el principal de cada carpeta fusionada no recorre todas las demás.
    let mut by_key: HashMap<String, &Project> = HashMap::with_capacity(naturals.len());
    for natural in &naturals {
        by_key
            .entry(project_path::key(&natural.root))
            .or_insert(natural);
    }
    let mut changed = false;
    for (row, natural) in rows.iter().zip(&naturals) {
        let wanted = grouped(row.id, natural, &by_key, merges);
        if wanted != *row {
            conn.prepare_cached(
                "UPDATE projects SET repo_root = ?1, name = ?2, own_root = ?3, own_name = ?4
                 WHERE id = ?5",
            )?
            .execute(rusqlite::params![
                wanted.root,
                wanted.name,
                wanted.own_root,
                wanted.own_name,
                wanted.id
            ])?;
            changed = true;
        }
    }
    Ok(changed)
}

static CURRENT: RwLock<Vec<ProjectMerge>> = RwLock::new(Vec::new());

/// Fusiones vigentes para la ingesta: una carpeta nueva de un proyecto fusionado entra ya en su
/// principal.
pub fn set_current(merges: Vec<ProjectMerge>) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = merges;
}

pub fn current() -> Vec<ProjectMerge> {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Las pruebas que cambian las fusiones vigentes no pueden solaparse.
#[cfg(test)]
pub(crate) fn lock_current_for_tests() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn save_merge(
    path: &Path,
    known: &[Project],
    into: &str,
    from: &[String],
) -> Result<Vec<ProjectMerge>> {
    let (_, saved) = settings::update(path, |s| {
        s.project_merges = merge(&s.project_merges, known, into, from)?;
        Ok(())
    })?;
    Ok(saved.project_merges)
}

pub fn save_separation(path: &Path, from: &str) -> Result<Vec<ProjectMerge>> {
    let (_, saved) = settings::update(path, |s| {
        s.project_merges = separate(&s.project_merges, from)?;
        Ok(())
    })?;
    Ok(saved.project_merges)
}

#[cfg(test)]
#[path = "project_merge_tests.rs"]
mod tests;
