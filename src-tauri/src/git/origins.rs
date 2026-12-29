//! Repos de GitHub de los proyectos: el remoto `origin` de cada carpeta raíz.

use super::{GitCli, GitError, Reader};
use crate::github::pulls::ProjectRepo;
use crate::github::remote::parse_remote;
use crate::queries::Filter;
use rusqlite::{params_from_iter, Connection};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

pub const ORIGIN_URL: &[&str] = &["config", "--get", "remote.origin.url"];

/// Carpetas raíz de los proyectos del filtro (todas sus carpetas, como en `Filter::sql`) con el
/// nombre del proyecto que las representa: el de la propia raíz o, si no, el más antiguo.
fn roots(conn: &Connection, filter: &Filter) -> anyhow::Result<Vec<(String, String)>> {
    let (only, ids) = match &filter.projects {
        Some(ids) => (
            format!(
                "WHERE r.repo_root IN (SELECT repo_root FROM projects WHERE id IN ({}))",
                vec!["?"; ids.len()].join(",")
            ),
            ids.clone(),
        ),
        None => (String::new(), Vec::new()),
    };
    let sql = format!(
        "SELECT r.repo_root,
           (SELECT q.name FROM projects q WHERE q.repo_root = r.repo_root
            ORDER BY q.cwd <> q.repo_root, q.id LIMIT 1)
         FROM (SELECT DISTINCT repo_root FROM projects) r {only}
         ORDER BY r.repo_root"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(ids), |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Máximo de carpetas raíz recordadas en la caché de remotos.
const ORIGIN_CAPACITY: usize = 512;

/// Fecha de modificación y tamaño de `.git/config`.
type Fingerprint = (SystemTime, u64);

/// Remoto leído de una raíz: `Ok(None)` si git falló (sin `origin`).
type Origin = Result<Option<String>, GitError>;

/// Huella de `<raíz>/.git/config`: fecha de modificación y tamaño. Si `.git` es un archivo
/// (worktree enlazado) o no se puede leer, no hay huella y se pregunta siempre a git.
fn config_fingerprint(root: &Path) -> Option<Fingerprint> {
    let meta = std::fs::metadata(root.join(".git").join("config")).ok()?;
    if !meta.is_file() {
        return None;
    }
    Some((meta.modified().ok()?, meta.len()))
}

/// Salida de `git config --get remote.origin.url` por carpeta raíz, válida mientras no cambie
/// `.git/config`: `get_pull_requests` no vuelve a lanzar un proceso por raíz en cada llamada.
/// Guarda también los fallos de git (raíz sin `origin`), no la falta de git ni los plazos.
#[derive(Default)]
pub struct OriginCache {
    entries: Mutex<HashMap<String, (Fingerprint, Option<String>)>>,
}

impl OriginCache {
    /// La caché compartida por los comandos.
    pub fn global() -> &'static Self {
        static CACHE: LazyLock<OriginCache> = LazyLock::new(OriginCache::default);
        &CACHE
    }

    fn get(&self, root: &str, fingerprint: Option<Fingerprint>) -> Option<Option<String>> {
        let fingerprint = fingerprint?;
        let entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        entries
            .get(root)
            .filter(|(at, _)| *at == fingerprint)
            .map(|(_, url)| url.clone())
    }

    fn put(&self, root: &str, fingerprint: Option<Fingerprint>, url: Option<String>) {
        let Some(fingerprint) = fingerprint else {
            return;
        };
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        super::cache::bounded_insert(
            &mut entries,
            ORIGIN_CAPACITY,
            root.to_string(),
            (fingerprint, url),
        );
    }
}

/// Hilos para lanzar los `git config` que falten.
fn origin_workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(4))
}

/// Remoto de una raíz: de la caché o lanzando git (y guardándolo si procede).
fn read_origin(
    git: &dyn GitCli,
    cache: &OriginCache,
    root: &str,
    fingerprint: Option<Fingerprint>,
) -> Origin {
    match git.run(Path::new(root), ORIGIN_URL) {
        Ok(url) => {
            cache.put(root, fingerprint, Some(url.clone()));
            Ok(Some(url))
        }
        Err(GitError::Failed(_)) => {
            cache.put(root, fingerprint, None);
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

/// Repos de GitHub de los proyectos del filtro, cada uno una vez. El periodo no cuenta: las pull
/// requests se filtran por su fecha de creación.
pub fn origin_repos<R: Reader + ?Sized>(
    reader: &R,
    git: &dyn GitCli,
    filter: &Filter,
) -> anyhow::Result<Vec<ProjectRepo>> {
    origin_repos_cached(reader, git, filter, OriginCache::global())
}

/// Como `origin_repos`, con la caché de remotos dada. Las raíces que no están en la caché se
/// leen en paralelo; la primera, sola, para no lanzar más procesos si falta git.
pub fn origin_repos_cached<R: Reader + ?Sized>(
    reader: &R,
    git: &dyn GitCli,
    filter: &Filter,
    cache: &OriginCache,
) -> anyhow::Result<Vec<ProjectRepo>> {
    if filter.no_project {
        return Ok(Vec::new());
    }
    let roots: Vec<(String, String)> = reader
        .read(|c| roots(c, filter))?
        .into_iter()
        .filter(|(root, _)| Path::new(root).is_dir())
        .collect();
    let fingerprints: Vec<_> = roots
        .iter()
        .map(|(root, _)| config_fingerprint(Path::new(root)))
        .collect();
    // `None` = sin leer todavía; `Some(Err(NotInstalled))` corta la lista, como en serie.
    let urls: Vec<Mutex<Option<Origin>>> = roots
        .iter()
        .zip(&fingerprints)
        .map(|((root, _), fp)| Mutex::new(cache.get(root, *fp).map(Ok)))
        .collect();
    let pending: Vec<usize> = (0..roots.len())
        .filter(|&i| urls[i].lock().is_ok_and(|u| u.is_none()))
        .collect();
    let stop = AtomicBool::new(false);
    let run = |i: usize| {
        let result = read_origin(git, cache, &roots[i].0, fingerprints[i]);
        if matches!(result, Err(GitError::NotInstalled)) {
            stop.store(true, Ordering::SeqCst);
        }
        if let Ok(mut slot) = urls[i].lock() {
            *slot = Some(result);
        }
    };
    if let Some((&first, rest)) = pending.split_first() {
        run(first);
        let next = AtomicUsize::new(0);
        let work = || loop {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let Some(&i) = rest.get(next.fetch_add(1, Ordering::SeqCst)) else {
                break;
            };
            run(i);
        };
        std::thread::scope(|s| {
            for _ in 1..origin_workers().clamp(1, rest.len().max(1)) {
                s.spawn(work);
            }
            work();
        });
    }
    let mut seen = HashSet::new();
    let mut repos = Vec::new();
    for ((_, project), url) in roots.into_iter().zip(urls) {
        let url = match url.into_inner().unwrap_or_else(|e| e.into_inner()) {
            Some(Ok(Some(url))) => url,
            // Sin leer solo queda lo que sigue a la falta de git.
            Some(Err(GitError::NotInstalled)) | None => break,
            Some(Ok(None)) | Some(Err(_)) => continue,
        };
        if let Some(repo) = parse_remote(&url) {
            if seen.insert(repo.key()) {
                repos.push(ProjectRepo { project, repo });
            }
        }
    }
    Ok(repos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::{FakeGit, GitError};
    use crate::github::remote::RepoId;
    use rusqlite::{params, Connection};
    use tempfile::TempDir;

    struct World {
        conn: Connection,
        dir: TempDir,
    }

    impl World {
        fn new() -> Self {
            Self {
                conn: crate::db::open_in_memory().unwrap(),
                dir: tempfile::tempdir().unwrap(),
            }
        }

        fn root(&self, name: &str) -> String {
            let path = self.dir.path().join(name);
            std::fs::create_dir_all(&path).unwrap();
            path.to_string_lossy().into_owned()
        }

        fn project(&self, id: i64, name: &str, cwd: &str, root: &str) {
            self.conn
                .execute(
                    "INSERT INTO projects (id,name,cwd,repo_root) VALUES (?1,?2,?3,?4)",
                    params![id, name, cwd, root],
                )
                .unwrap();
        }

        fn repos(&self, git: &FakeGit, filter: &Filter) -> Vec<(String, String)> {
            origin_repos(&self.conn, git, filter)
                .unwrap()
                .into_iter()
                .map(|r| (r.project, r.repo.full_name()))
                .collect()
        }
    }

    fn origin(git: FakeGit, root: &str, url: &str) -> FakeGit {
        git.with(root, ORIGIN_URL, Ok(format!("{url}\n")))
    }

    fn pair(project: &str, full: &str) -> (String, String) {
        (project.to_string(), full.to_string())
    }

    #[test]
    fn lee_el_origin_de_cada_carpeta_raiz() {
        let w = World::new();
        let (a, b) = (w.root("a"), w.root("b"));
        w.project(1, "alpha", &a, &a);
        w.project(2, "beta", &b, &b);
        let git = origin(
            origin(FakeGit::default(), &a, "git@github.com:octo/alpha.git"),
            &b,
            "https://github.com/octo/beta",
        );
        assert_eq!(
            w.repos(&git, &Filter::default()),
            [pair("alpha", "octo/alpha"), pair("beta", "octo/beta")]
        );
    }

    #[test]
    fn los_worktrees_de_un_repo_se_leen_una_vez_con_el_nombre_de_la_raiz() {
        let w = World::new();
        let a = w.root("a");
        w.project(1, "alpha-wt", &format!("{a}/wt"), &a);
        w.project(2, "alpha", &a, &a);
        let git = origin(FakeGit::default(), &a, "git@github.com:octo/alpha.git");
        assert_eq!(
            w.repos(&git, &Filter::default()),
            [pair("alpha", "octo/alpha")]
        );
        assert_eq!(git.calls().len(), 1);
    }

    #[test]
    fn dos_carpetas_con_el_mismo_remoto_cuentan_una_vez() {
        let w = World::new();
        let (a, b) = (w.root("a"), w.root("b"));
        w.project(1, "alpha", &a, &a);
        w.project(2, "alpha-copia", &b, &b);
        let git = origin(
            origin(FakeGit::default(), &a, "git@github.com:octo/alpha.git"),
            &b,
            "https://github.com/Octo/Alpha",
        );
        assert_eq!(
            w.repos(&git, &Filter::default()),
            [pair("alpha", "octo/alpha")]
        );
    }

    #[test]
    fn sin_origin_fuera_de_github_o_sin_carpeta_se_omite() {
        let w = World::new();
        let (a, b, c) = (w.root("a"), w.root("b"), w.root("c"));
        let gone = w.dir.path().join("borrada").to_string_lossy().into_owned();
        w.project(1, "sin-origin", &a, &a);
        w.project(2, "gitlab", &b, &b);
        w.project(3, "rara", &c, &c);
        w.project(4, "borrada", &gone, &gone);
        let git = FakeGit::default()
            .with(&a, ORIGIN_URL, Err(GitError::Failed(String::new())))
            .with(&b, ORIGIN_URL, Ok("git@gitlab.com:octo/b.git\n".into()))
            .with(&c, ORIGIN_URL, Ok("no es una url\n".into()));
        assert!(w.repos(&git, &Filter::default()).is_empty());
        assert!(git.calls().iter().all(|(root, _)| root != &gone));
    }

    #[test]
    fn sin_git_instalado_no_sigue_lanzando_git() {
        let w = World::new();
        let (a, b) = (w.root("a"), w.root("b"));
        w.project(1, "a", &a, &a);
        w.project(2, "b", &b, &b);
        let git = FakeGit::default()
            .with(&a, ORIGIN_URL, Err(GitError::NotInstalled))
            .with(&b, ORIGIN_URL, Err(GitError::NotInstalled));
        assert!(w.repos(&git, &Filter::default()).is_empty());
        assert_eq!(git.calls().len(), 1);
    }

    #[test]
    fn respeta_el_filtro_de_proyectos_con_sus_worktrees() {
        let w = World::new();
        let (a, b) = (w.root("a"), w.root("b"));
        w.project(1, "alpha", &a, &a);
        w.project(2, "alpha-wt", &format!("{a}/wt"), &a);
        w.project(3, "beta", &b, &b);
        let git = origin(
            origin(FakeGit::default(), &a, "git@github.com:octo/alpha.git"),
            &b,
            "git@github.com:octo/beta.git",
        );
        let only = |ids: Vec<i64>| Filter {
            projects: Some(ids),
            ..Filter::default()
        };
        assert_eq!(w.repos(&git, &only(vec![2])), [pair("alpha", "octo/alpha")]);
        assert_eq!(w.repos(&git, &only(vec![3])), [pair("beta", "octo/beta")]);
        assert!(w.repos(&git, &only(vec![])).is_empty());
        let no_project = Filter {
            no_project: true,
            ..Filter::default()
        };
        assert!(w.repos(&git, &no_project).is_empty());
    }

    #[test]
    fn el_periodo_no_limita_los_proyectos() {
        let w = World::new();
        let a = w.root("a");
        w.project(1, "alpha", &a, &a);
        let git = origin(FakeGit::default(), &a, "git@github.com:octo/alpha.git");
        let recent = Filter {
            from: Some(i64::MAX - 1),
            ..Filter::default()
        };
        assert_eq!(w.repos(&git, &recent), [pair("alpha", "octo/alpha")]);
    }

    /// Crea `<raíz>/.git/config` con `content` y fecha de modificación `secs` (epoch).
    fn git_config(root: &str, content: &str, secs: u64) {
        let dir = Path::new(root).join(".git");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config");
        std::fs::write(&file, content).unwrap();
        let at = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(at)
            .unwrap();
    }

    #[test]
    fn el_origin_se_recuerda_mientras_no_cambie_el_config_del_repo() {
        let w = World::new();
        let a = w.root("a");
        w.project(1, "alpha", &a, &a);
        git_config(&a, "[remote]", 1_000);
        let cache = OriginCache::default();
        let git = origin(FakeGit::default(), &a, "git@github.com:octo/alpha.git");
        let read = || {
            origin_repos_cached(&w.conn, &git, &Filter::default(), &cache)
                .unwrap()
                .into_iter()
                .map(|r| r.repo.full_name())
                .collect::<Vec<_>>()
        };
        assert_eq!(read(), ["octo/alpha"]);
        assert_eq!(read(), ["octo/alpha"]);
        assert_eq!(git.calls().len(), 1, "la segunda vez sale de la caché");
        git_config(&a, "[remote]", 2_000);
        assert_eq!(read(), ["octo/alpha"]);
        assert_eq!(git.calls().len(), 2, "config cambiado: se vuelve a leer");
    }

    #[test]
    fn sin_config_legible_como_en_un_worktree_se_pregunta_siempre_a_git() {
        let w = World::new();
        let a = w.root("a");
        w.project(1, "alpha", &a, &a);
        // En un worktree enlazado `.git` es un archivo.
        std::fs::write(Path::new(&a).join(".git"), "gitdir: /otro/sitio").unwrap();
        let cache = OriginCache::default();
        let git = origin(FakeGit::default(), &a, "git@github.com:octo/alpha.git");
        for _ in 0..2 {
            origin_repos_cached(&w.conn, &git, &Filter::default(), &cache).unwrap();
        }
        assert_eq!(git.calls().len(), 2);
    }

    #[test]
    fn la_falta_de_git_no_se_recuerda() {
        let w = World::new();
        let a = w.root("a");
        w.project(1, "alpha", &a, &a);
        git_config(&a, "[remote]", 1_000);
        let cache = OriginCache::default();
        let missing = FakeGit::default().with(&a, ORIGIN_URL, Err(GitError::NotInstalled));
        assert!(
            origin_repos_cached(&w.conn, &missing, &Filter::default(), &cache)
                .unwrap()
                .is_empty()
        );
        let git = origin(FakeGit::default(), &a, "git@github.com:octo/alpha.git");
        assert_eq!(
            origin_repos_cached(&w.conn, &git, &Filter::default(), &cache)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn muchas_raices_se_leen_en_paralelo_sin_cambiar_el_orden() {
        let w = World::new();
        let mut git = FakeGit::default();
        let mut expected = Vec::new();
        for i in 0..12 {
            let name = format!("r{i:02}");
            let root = w.root(&name);
            w.project(i + 1, &name, &root, &root);
            git = origin(git, &root, &format!("git@github.com:octo/{name}.git"));
            expected.push(pair(&name, &format!("octo/{name}")));
        }
        assert_eq!(w.repos(&git, &Filter::default()), expected);
        assert_eq!(git.calls().len(), 12);
    }

    #[test]
    fn el_repo_lleva_owner_y_nombre_validados() {
        let w = World::new();
        let a = w.root("a");
        w.project(1, "alpha", &a, &a);
        let git = origin(FakeGit::default(), &a, "git@github.com:octo/alpha.git");
        let repos = origin_repos(&w.conn, &git, &Filter::default()).unwrap();
        assert_eq!(repos[0].repo, RepoId::new("octo", "alpha").unwrap());
    }
}
