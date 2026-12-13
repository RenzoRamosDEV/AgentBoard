//! Pruebas de `overview` con `FakeGit`, base en memoria y reloj fijo.

use super::cli::FakeGit;
use super::repo::fake::{readable, strs};
use super::repo::{log_args, EMAIL};
use super::*;
use crate::queries::Filter;
use rusqlite::{params, Connection};
use tempfile::TempDir;

const NOW: i64 = 1_797_076_800_000; // 12 dic 2026 12:00 UTC

struct World {
    conn: Connection,
    dir: TempDir,
}

impl World {
    fn new() -> Self {
        let conn = crate::db::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO agents VALUES ('claude-code','Claude Code','/c',0),('codex','Codex','/x',0);",
        )
        .unwrap();
        Self {
            conn,
            dir: tempfile::tempdir().unwrap(),
        }
    }

    /// Carpeta existente para un repo.
    fn root(&self, name: &str) -> String {
        let path = self.dir.path().join(name);
        std::fs::create_dir_all(&path).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn project(&self, id: i64, name: &str, root: &str) {
        self.conn
            .execute(
                "INSERT INTO projects (id,name,cwd,repo_root) VALUES (?1,?2,?3,?4)",
                params![id, name, format!("{root}#{id}"), root],
            )
            .unwrap();
    }

    fn session(&self, id: &str, agent: &str, project: i64, branch: Option<&str>, sub: bool) {
        self.conn
            .execute(
                "INSERT INTO sessions (id,agent_id,project_id,git_branch,started_at,ended_at,is_subagent)
                 VALUES (?1,?2,?3,?4,0,0,?5)",
                params![id, agent, project, branch, sub],
            )
            .unwrap();
    }

    fn call(&self, id: &str, session: &str, ts: i64, cost: f64) {
        self.conn
            .execute(
                "INSERT INTO calls (message_id,session_id,ts,model,cost_usd) VALUES (?1,?2,?3,'m',?4)",
                params![id, session, ts, cost],
            )
            .unwrap();
    }

    /// Proyecto con una sesión de Claude Code y una llamada una hora antes de `NOW`.
    fn active_project(&self, id: i64, name: &str, root: &str) {
        self.project(id, name, root);
        let session = format!("s{id}");
        self.session(&session, "claude-code", id, None, false);
        self.call(&format!("m{id}"), &session, NOW - 3_600_000, 1.0);
    }

    fn overview(&self, git: &FakeGit, filter: &Filter) -> GitOverview {
        overview(&self.conn, git, filter, "UTC", NOW).unwrap()
    }
}

/// Repo git legible sin ramas ni commits.
fn git_repo(git: FakeGit, root: &str) -> FakeGit {
    readable(git, root)
}

fn roots_invoked(git: &FakeGit) -> Vec<String> {
    let mut roots: Vec<String> = git.calls().into_iter().map(|(r, _)| r).collect();
    roots.dedup();
    roots
}

#[test]
fn sin_git_instalado_el_resumen_es_vacio_y_no_se_invoca_mas() {
    let w = World::new();
    let (a, b) = (w.root("a"), w.root("b"));
    w.active_project(1, "a", &a);
    w.active_project(2, "b", &b);
    let git = FakeGit::default()
        .with(
            &a,
            &["rev-parse", "--is-inside-work-tree"],
            Err(GitError::NotInstalled),
        )
        .with(
            &b,
            &["rev-parse", "--is-inside-work-tree"],
            Err(GitError::NotInstalled),
        );
    let o = w.overview(&git, &Filter::default());
    assert_eq!(
        o,
        GitOverview {
            git_available: false,
            ..GitOverview::empty()
        }
    );
    assert_eq!(git.calls().len(), 1);
}

#[test]
fn sin_proyectos_el_resumen_es_vacio_con_git_disponible() {
    let w = World::new();
    let git = FakeGit::default();
    assert_eq!(w.overview(&git, &Filter::default()), GitOverview::empty());
    assert!(git.calls().is_empty());
}

#[test]
fn una_ruta_que_no_es_directorio_se_ignora_sin_lanzar_git() {
    let w = World::new();
    let missing = w
        .dir
        .path()
        .join("no-existe")
        .to_string_lossy()
        .into_owned();
    w.active_project(1, "fantasma", &missing);
    let file = w.dir.path().join("fichero");
    std::fs::write(&file, "x").unwrap();
    w.active_project(2, "fichero", &file.to_string_lossy());
    let git = FakeGit::default();
    assert_eq!(w.overview(&git, &Filter::default()), GitOverview::empty());
    assert!(git.calls().is_empty());
}

#[test]
fn un_proyecto_que_no_es_repo_git_se_ignora_en_silencio() {
    let w = World::new();
    let (repo, plain) = (w.root("repo"), w.root("plain"));
    w.active_project(1, "repo", &repo);
    w.active_project(2, "plain", &plain);
    let git = git_repo(FakeGit::default(), &repo).with(
        &plain,
        &["rev-parse", "--is-inside-work-tree"],
        Err(GitError::Failed("fatal: not a git repository".into())),
    );
    let o = w.overview(&git, &Filter::default());
    assert_eq!((o.repos, o.skipped.clone()), (1, vec![]));
}

#[test]
fn una_salida_distinta_de_true_no_es_repo() {
    let w = World::new();
    let bare = w.root("bare");
    w.active_project(1, "bare", &bare);
    let git = FakeGit::default().with(
        &bare,
        &["rev-parse", "--is-inside-work-tree"],
        Ok("false\n".into()),
    );
    let o = w.overview(&git, &Filter::default());
    assert_eq!((o.repos, o.skipped.len()), (0, 0));
}

#[test]
fn dos_proyectos_del_mismo_repo_son_un_solo_repo() {
    let w = World::new();
    let root = w.root("mono");
    w.active_project(1, "mono", &root);
    w.active_project(2, "mono-worktree", &root);
    let git = git_repo(FakeGit::default(), &root);
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.repos, 1);
    assert_eq!(roots_invoked(&git), vec![root]);
}

#[test]
fn solo_cuentan_los_proyectos_con_sesiones_que_cumplen_el_filtro() {
    let w = World::new();
    let root = w.root("r");
    w.active_project(1, "r", &root);
    let other = w.root("otro");
    w.active_project(2, "otro", &other);
    let git = git_repo(git_repo(FakeGit::default(), &root), &other);
    for filter in [
        Filter {
            agents: Some(vec!["codex".into()]),
            ..Filter::default()
        },
        Filter {
            from: Some(NOW),
            ..Filter::default()
        },
        Filter {
            to: Some(NOW - 7_200_000),
            ..Filter::default()
        },
    ] {
        assert_eq!(w.overview(&git, &filter).repos, 0, "{filter:?}");
    }
    let only_other = Filter {
        projects: Some(vec![2]),
        ..Filter::default()
    };
    assert_eq!(w.overview(&git, &only_other).repos, 1);
    assert_eq!(roots_invoked(&git), vec![other]);
}

#[test]
fn un_repo_que_vence_el_plazo_se_omite_con_motivo_timeout() {
    let w = World::new();
    let (ok, slow) = (w.root("atlas-api"), w.root("ml-pipeline"));
    w.active_project(1, "atlas-api", &ok);
    w.active_project(2, "ml-pipeline", &slow);
    let git = git_repo(FakeGit::default(), &ok).with(
        &slow,
        &["rev-parse", "--is-inside-work-tree"],
        Err(GitError::Timeout),
    );
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.repos, 1);
    assert_eq!(
        o.skipped,
        vec![SkippedRepo {
            project: "ml-pipeline".into(),
            reason: "timeout".into()
        }]
    );
}

#[test]
fn el_repo_compartido_se_nombra_por_el_proyecto_de_su_carpeta_raiz() {
    let w = World::new();
    let root = w.root("mono");
    w.active_project(1, "mono-worktree", &root);
    w.conn
        .execute(
            "INSERT INTO projects (id,name,cwd,repo_root) VALUES (2,'mono',?1,?1)",
            [&root],
        )
        .unwrap();
    w.session("s2", "claude-code", 2, None, false);
    let git = FakeGit::default().with(
        &root,
        &["rev-parse", "--is-inside-work-tree"],
        Err(GitError::Timeout),
    );
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.skipped[0].project, "mono");
}

#[test]
fn un_repo_cuyo_log_vence_el_plazo_se_omite_y_el_resto_sale_completo() {
    let w = World::new();
    let (ok, slow) = (w.root("atlas-api"), w.root("ml-pipeline"));
    w.active_project(1, "atlas-api", &ok);
    w.active_project(2, "ml-pipeline", &slow);
    let log_args = log_args(&Filter::default());
    let log = strs(&log_args);
    let git = git_repo(git_repo(FakeGit::default(), &ok), &slow)
        .with(
            &ok,
            &log,
            Ok(format!("c1\x1f{}\x1f\x1fyo@x.com\x1fs\n", NOW / 1000 - 60)),
        )
        .with(&slow, &log, Err(GitError::Timeout));
    let o = w.overview(&git, &Filter::default());
    assert_eq!((o.repos, o.commits), (1, 1));
    assert_eq!(
        o.skipped,
        vec![SkippedRepo {
            project: "ml-pipeline".into(),
            reason: "timeout".into()
        }]
    );
}

#[test]
fn un_fallo_de_git_con_mensaje_omite_el_repo_con_ese_mensaje() {
    let w = World::new();
    let root = w.root("roto");
    w.active_project(1, "roto", &root);
    let git = git_repo(FakeGit::default(), &root).with(
        &root,
        EMAIL,
        Err(GitError::Failed("fatal: bad config line 1".into())),
    );
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.repos, 0);
    assert_eq!(
        o.skipped,
        vec![SkippedRepo {
            project: "roto".into(),
            reason: "fatal: bad config line 1".into()
        }]
    );
}
