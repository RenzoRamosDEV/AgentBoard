//! Repos de GitHub de los proyectos: el remoto `origin` de cada carpeta raíz.

use super::{GitCli, GitError, Reader};
use crate::github::pulls::ProjectRepo;
use crate::github::remote::parse_remote;
use crate::queries::Filter;
use rusqlite::{params_from_iter, Connection};
use std::collections::HashSet;
use std::path::Path;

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

/// Repos de GitHub de los proyectos del filtro, cada uno una vez. El periodo no cuenta: las pull
/// requests se filtran por su fecha de creación.
pub fn origin_repos<R: Reader + ?Sized>(
    reader: &R,
    git: &dyn GitCli,
    filter: &Filter,
) -> anyhow::Result<Vec<ProjectRepo>> {
    if filter.no_project {
        return Ok(Vec::new());
    }
    let roots = reader.read(|c| roots(c, filter))?;
    let mut seen = HashSet::new();
    let mut repos = Vec::new();
    for (root, project) in roots {
        if !Path::new(&root).is_dir() {
            continue;
        }
        let url = match git.run(Path::new(&root), ORIGIN_URL) {
            Ok(url) => url,
            Err(GitError::NotInstalled) => break,
            Err(_) => continue,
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
