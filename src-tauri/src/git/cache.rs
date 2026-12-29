//! Caché en memoria de los repos leídos, válida mientras no cambien `HEAD` ni las refs que lee
//! el informe, comprobado con metadatos de archivos y sin lanzar `git`.

use super::repo::Repo;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

const CAPACITY: usize = 256;

/// Fecha de modificación y tamaño de cada archivo vigilado; `None` si no existe.
type Fingerprint = Vec<(PathBuf, Option<(SystemTime, u64)>)>;

/// Repo (por su carpeta raíz según git) y emails propios con que se leyó. El periodo no forma
/// parte de la clave: cada entrada recuerda desde cuándo se leyó (`Stored::since`) y sirve a
/// cualquier periodo que empiece después, recortado en memoria.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Key {
    toplevel: String,
    own: Vec<String>,
}

impl Key {
    pub(super) fn new(toplevel: &str, own: &HashSet<String>) -> Self {
        let mut own: Vec<String> = own.iter().cloned().collect();
        own.sort();
        Self {
            toplevel: toplevel.to_string(),
            own,
        }
    }
}

/// Lo guardado de un repo: huella de sus refs, desde cuándo se leyeron sus commits (`None` =
/// todo el historial) y los datos.
struct Stored {
    fingerprint: Fingerprint,
    since: Option<i64>,
    repo: Repo,
}

/// Una lectura desde `since` sirve para un periodo que empieza en `from` si no empieza antes.
fn covers(since: Option<i64>, from: Option<i64>) -> bool {
    match (since, from) {
        (None, _) => true,
        (Some(since), Some(from)) => from >= since,
        (Some(_), None) => false,
    }
}

/// Carpeta raíz según git de una carpeta de proyecto y la carpeta con `.git` que la contenía.
struct Alias {
    toplevel: String,
    holder: PathBuf,
}

pub struct RepoCache {
    capacity: usize,
    toplevels: Mutex<HashMap<String, Alias>>,
    repos: Mutex<HashMap<Key, Stored>>,
}

impl Default for RepoCache {
    fn default() -> Self {
        Self::with_capacity(CAPACITY)
    }
}

/// Inserta en `map` vaciándolo antes si está lleno y `key` es nueva.
pub(crate) fn bounded_insert<K: Eq + std::hash::Hash, V>(
    map: &mut HashMap<K, V>,
    capacity: usize,
    key: K,
    value: V,
) {
    if map.len() >= capacity && !map.contains_key(&key) {
        map.clear();
    }
    map.insert(key, value);
}

impl RepoCache {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            capacity,
            toplevels: Mutex::new(HashMap::new()),
            repos: Mutex::new(HashMap::new()),
        }
    }

    /// Carpeta raíz de `root` si sigue dentro de la misma carpeta con `.git`.
    pub(super) fn toplevel(&self, root: &str) -> Option<String> {
        let holder = git_holder(Path::new(root))?;
        let toplevels = self.toplevels.lock().unwrap();
        let alias = toplevels.get(root)?;
        (alias.holder == holder).then(|| alias.toplevel.clone())
    }

    pub(super) fn remember_toplevel(&self, root: &str, toplevel: &str) {
        let Some(holder) = git_holder(Path::new(root)) else {
            return;
        };
        let alias = Alias {
            toplevel: toplevel.to_string(),
            holder,
        };
        let mut toplevels = self.toplevels.lock().unwrap();
        bounded_insert(&mut toplevels, self.capacity, root.to_string(), alias);
    }

    /// Datos guardados para `key` si las refs del repo no han cambiado desde que se leyó y la
    /// lectura cubre un periodo que empieza en `from`.
    pub(super) fn repo(&self, key: &Key, from: Option<i64>) -> Option<Repo> {
        let (saved, repo) = {
            let repos = self.repos.lock().unwrap();
            let stored = repos.get(key)?;
            if !covers(stored.since, from) {
                return None;
            }
            (stored.fingerprint.clone(), stored.repo.clone())
        };
        (fingerprint(Path::new(&key.toplevel))? == saved).then_some(repo)
    }

    /// Guarda `repo`, leído desde `since`, con la huella tomada antes de leerlo, para que un
    /// cambio durante la lectura invalide la entrada.
    pub(super) fn put(&self, key: Key, since: Option<i64>, fingerprint: Fingerprint, repo: Repo) {
        let mut repos = self.repos.lock().unwrap();
        let stored = Stored {
            fingerprint,
            since,
            repo,
        };
        bounded_insert(&mut repos, self.capacity, key, stored);
    }
}

/// La carpeta más cercana, `dir` incluida, que contiene `.git`.
fn git_holder(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|d| d.join(".git").exists())
        .map(Path::to_path_buf)
}

/// Huella del estado de las refs del repo de `toplevel`; `None` si no se reconoce su carpeta
/// `.git` (directorio, o archivo `gitdir:` de un árbol de trabajo enlazado).
pub(super) fn fingerprint(toplevel: &Path) -> Option<Fingerprint> {
    let (git_dir, common) = git_dirs(toplevel)?;
    let mut files = vec![
        git_dir.join("HEAD"),
        common.join("packed-refs"),
        common.join("refs/remotes/origin/HEAD"),
    ];
    collect_files(&common.join("refs/heads"), &mut files);
    Some(
        files
            .into_iter()
            .map(|path| {
                let meta = std::fs::metadata(&path).ok();
                let stamp = meta.and_then(|m| Some((m.modified().ok()?, m.len())));
                (path, stamp)
            })
            .collect(),
    )
}

fn git_dirs(toplevel: &Path) -> Option<(PathBuf, PathBuf)> {
    let dot_git = toplevel.join(".git");
    let git_dir = if dot_git.is_dir() {
        dot_git
    } else {
        let text = std::fs::read_to_string(&dot_git).ok()?;
        toplevel.join(text.trim().strip_prefix("gitdir:")?.trim())
    };
    let common = match std::fs::read_to_string(git_dir.join("commondir")) {
        Ok(text) => git_dir.join(text.trim()),
        Err(_) => git_dir.clone(),
    };
    Some((git_dir, common))
}

/// Archivos bajo `dir`.
fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for path in read.flatten().map(|e| e.path()) {
        if path.is_dir() {
            collect_files(&path, out);
        } else {
            out.push(path);
        }
    }
}
