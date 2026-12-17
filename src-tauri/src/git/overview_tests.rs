//! Pruebas de `overview` con `FakeGit`, base en memoria y reloj fijo.

use super::cli::FakeGit;
use super::repo::fake::{readable, refs_out, strs};
use super::repo::{log_args, merged_args, IS_REPO, NAME_REV, PARENTS, REFS};
use super::*;
use crate::queries::Filter;
use crate::tz;
use rusqlite::{params, Connection};
use tempfile::TempDir;

mod rendimiento;

const NOW: i64 = 1_797_076_800_000; // 12 dic 2026 12:00 UTC
/// Email propio de la cuenta de GitHub en las pruebas.
const OWN: &str = "yo@x.com";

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
        self.overview_of(git, filter, &[OWN])
    }

    fn overview_of(&self, git: &FakeGit, filter: &Filter, emails: &[&str]) -> GitOverview {
        let emails: Vec<String> = emails.iter().map(|e| e.to_string()).collect();
        overview(&self.conn, git, filter, &emails, "UTC", NOW).unwrap()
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
        .with(&a, IS_REPO, Err(GitError::NotInstalled))
        .with(&b, IS_REPO, Err(GitError::NotInstalled));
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
        IS_REPO,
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
    let git = FakeGit::default().with(&bare, IS_REPO, Ok("false\n".into()));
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
    let git = git_repo(FakeGit::default(), &ok).with(&slow, IS_REPO, Err(GitError::Timeout));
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
    let git = FakeGit::default().with(&root, IS_REPO, Err(GitError::Timeout));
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
        REFS,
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

const MIN: i64 = 60_000;
const HOUR: i64 = 3_600_000;
const DAY: i64 = 86_400_000;

/// Repo simulado: ramas locales con su punta, ramas fusionadas en `main` y commits con su rama.
struct RepoGit<'a> {
    root: &'a str,
    branches: Vec<(&'a str, i64)>,
    merged: Vec<&'a str>,
    commits: Vec<FakeCommit<'a>>,
}

struct FakeCommit<'a> {
    hash: &'a str,
    ts: i64,
    parent: Option<&'a str>,
    email: &'a str,
    branch: Option<&'a str>,
}

impl<'a> RepoGit<'a> {
    fn new(root: &'a str) -> Self {
        Self {
            root,
            branches: vec![("main", NOW)],
            merged: vec!["main"],
            commits: Vec::new(),
        }
    }

    fn branch(mut self, name: &'a str, tip: i64) -> Self {
        self.branches.push((name, tip));
        self
    }

    fn merged(mut self, name: &'a str) -> Self {
        self.merged.push(name);
        self
    }

    fn commit(self, hash: &'a str, ts: i64, branch: Option<&'a str>) -> Self {
        self.commit_by(hash, ts, branch, OWN)
    }

    fn commit_by(
        mut self,
        hash: &'a str,
        ts: i64,
        branch: Option<&'a str>,
        email: &'a str,
    ) -> Self {
        self.commits.push(FakeCommit {
            hash,
            ts,
            parent: None,
            email,
            branch,
        });
        self
    }

    fn fake(self, git: FakeGit) -> FakeGit {
        let root = self.root;
        let tips: Vec<(&str, i64)> = self
            .branches
            .iter()
            .map(|(n, tip)| (*n, tip / 1000))
            .collect();
        let refs = refs_out(&tips, None);
        let log: String = self
            .commits
            .iter()
            .map(|c| {
                format!(
                    "{}\x1f{}\x1f{}\x1f{}\x1fasunto {}\n",
                    c.hash,
                    c.ts / 1000,
                    c.parent.unwrap_or(""),
                    c.email,
                    c.hash
                )
            })
            .collect();
        let names: String = self
            .commits
            .iter()
            .map(|c| format!("{} {}\n", c.hash, c.branch.unwrap_or("undefined")))
            .collect();
        readable(git, root)
            .with(root, REFS, Ok(refs))
            .with(root, &strs(&log_args(&Filter::default())), Ok(log.clone()))
            .with_prefix(root, &["log", "--branches"], Ok(log))
            .with_prefix(root, NAME_REV, Ok(names))
            .with(
                root,
                &strs(&merged_args("main")),
                Ok(self.merged.join("\n")),
            )
    }
}

impl World {
    fn session_call(
        &self,
        session: &str,
        agent: &str,
        project: i64,
        branch: Option<&str>,
        ts: i64,
        cost: f64,
    ) {
        let exists: bool = self
            .conn
            .query_row(
                "SELECT COUNT(*) > 0 FROM sessions WHERE id = ?1",
                [session],
                |r| r.get(0),
            )
            .unwrap();
        if !exists {
            self.session(session, agent, project, branch, false);
        }
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM calls", [], |r| r.get(0))
            .unwrap();
        self.call(&format!("call{n}"), session, ts, cost);
    }
}

fn branch_rows(o: &GitOverview) -> Vec<(String, i64, f64)> {
    o.branches
        .iter()
        .map(|b| {
            (
                b.branch.clone(),
                b.commits,
                (b.cost_usd * 100.0).round() / 100.0,
            )
        })
        .collect()
}

#[test]
fn el_coste_de_la_rama_respeta_el_filtro_de_agentes_y_no_sus_commits() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    w.session_call("sc", "claude-code", 1, Some("feat/a"), NOW - 2 * HOUR, 2.0);
    w.session_call("sx", "codex", 1, Some("feat/a"), NOW - HOUR, 3.0);
    let git = RepoGit::new(&root)
        .branch("feat/a", NOW - HOUR)
        .commit("c1", NOW - 3 * HOUR, Some("feat/a"))
        .commit("c2", NOW - HOUR, Some("feat/a"))
        .fake(FakeGit::default());
    let all = w.overview(&git, &Filter::default());
    assert_eq!(branch_rows(&all), vec![("feat/a".into(), 2, 5.0)]);
    let codex = Filter {
        agents: Some(vec!["codex".into()]),
        ..Filter::default()
    };
    assert_eq!(
        branch_rows(&w.overview(&git, &codex)),
        vec![("feat/a".into(), 2, 3.0)]
    );
}

#[test]
fn los_subagentes_suman_coste_pero_no_cuentan_como_sesion() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    w.session_call(
        "main",
        "claude-code",
        1,
        Some("feat/a"),
        NOW - 2 * HOUR,
        1.0,
    );
    w.session("sub", "claude-code", 1, Some("feat/a"), true);
    w.call("msub", "sub", NOW - HOUR, 0.5);
    let git = RepoGit::new(&root)
        .branch("feat/a", NOW)
        .commit("c1", NOW - 3 * HOUR, Some("feat/a"))
        .fake(FakeGit::default());
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.branches.len(), 1);
    let row = &o.branches[0];
    assert_eq!((row.sessions, row.cost_usd, row.commits), (1, 1.5, 1));
    assert_eq!(
        (row.project_key.as_str(), row.project.as_str()),
        (root.as_str(), "atlas")
    );
}

#[test]
fn las_sesiones_sin_llamadas_en_el_periodo_no_cuentan() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    w.session_call(
        "vieja",
        "claude-code",
        1,
        Some("feat/a"),
        NOW - 10 * DAY,
        7.0,
    );
    w.session_call("nueva", "claude-code", 1, Some("feat/a"), NOW - HOUR, 1.0);
    let git = RepoGit::new(&root)
        .branch("feat/a", NOW)
        .commit("c1", NOW - 2 * HOUR, Some("feat/a"))
        .fake(FakeGit::default());
    let filter = Filter {
        from: Some(NOW - DAY),
        ..Filter::default()
    };
    let o = w.overview(&git, &filter);
    assert_eq!((o.branches[0].sessions, o.branches[0].cost_usd), (1, 1.0));
}

#[test]
fn primera_y_ultima_actividad_combinan_llamadas_y_commits() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    w.session_call("s", "claude-code", 1, Some("feat/a"), NOW - 4 * HOUR, 1.0);
    w.session_call("s", "claude-code", 1, Some("feat/a"), NOW - 2 * HOUR, 1.0);
    w.session_call("t", "claude-code", 1, Some("feat/b"), NOW - 3 * HOUR, 1.0);
    let git = RepoGit::new(&root)
        .branch("feat/a", NOW)
        .branch("feat/b", NOW)
        .commit("a1", NOW - 3 * HOUR, Some("feat/a"))
        .commit("a2", NOW - HOUR, Some("feat/a"))
        .commit("b1", NOW - 5 * HOUR, Some("feat/b"))
        .fake(FakeGit::default());
    let o = w.overview(&git, &Filter::default());
    let spans: Vec<(&str, i64, i64)> = o
        .branches
        .iter()
        .map(|b| (b.branch.as_str(), b.first_ts, b.last_ts))
        .collect();
    assert_eq!(
        spans,
        vec![
            ("feat/a", NOW - 4 * HOUR, NOW - HOUR),
            ("feat/b", NOW - 5 * HOUR, NOW - 3 * HOUR)
        ]
    );
}

#[test]
fn la_tabla_excluye_ramas_borradas_la_por_defecto_y_las_inactivas() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    w.session_call(
        "s1",
        "claude-code",
        1,
        Some("feat/borrada"),
        NOW - HOUR,
        1.0,
    );
    w.session_call("s2", "claude-code", 1, Some("main"), NOW - HOUR, 1.0);
    let git = RepoGit::new(&root)
        .branch("feat/quieta", NOW)
        .commit("m1", NOW - HOUR, Some("main"))
        .fake(FakeGit::default());
    let o = w.overview(&git, &Filter::default());
    assert!(o.branches.is_empty(), "{:?}", o.branches);
    assert_eq!(o.commits, 1);
}

#[test]
fn la_tabla_se_ordena_por_coste_despues_por_ultima_actividad_y_despues_por_nombre() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    w.session_call("s1", "claude-code", 1, Some("cara"), NOW - 3 * HOUR, 5.0);
    w.session_call("s2", "claude-code", 1, Some("reciente"), NOW - HOUR, 2.0);
    w.session_call("s3", "claude-code", 1, Some("antigua"), NOW - 2 * HOUR, 2.0);
    w.session_call("s4", "claude-code", 1, Some("b"), NOW - 2 * HOUR, 0.0);
    w.session_call("s5", "claude-code", 1, Some("a"), NOW - 2 * HOUR, 0.0);
    let mut repo = RepoGit::new(&root);
    let hashes = ["ca", "cb", "cantigua", "creciente", "ccara"];
    for (name, hash) in ["a", "b", "antigua", "reciente", "cara"]
        .into_iter()
        .zip(hashes)
    {
        repo = repo
            .branch(name, NOW)
            .commit(hash, NOW - 5 * HOUR, Some(name));
    }
    let o = w.overview(&repo.fake(FakeGit::default()), &Filter::default());
    let names: Vec<&str> = o.branches.iter().map(|b| b.branch.as_str()).collect();
    assert_eq!(names, ["cara", "reciente", "antigua", "a", "b"]);
}

#[test]
fn kpis_de_commits_estados_y_coste_medio() {
    let w = World::new();
    let (a, b) = (w.root("a"), w.root("b"));
    w.project(1, "a", &a);
    w.project(2, "b", &b);
    w.session_call("sa", "claude-code", 1, Some("feat/x"), NOW - HOUR, 2.0);
    w.session_call("sn", "claude-code", 1, None, NOW - HOUR, 1.0);
    w.session_call("sb", "claude-code", 2, Some("spike/old"), NOW - HOUR, 3.0);
    let git = RepoGit::new(&a)
        .branch("feat/x", NOW)
        .commit("a1", NOW - 2 * HOUR, Some("feat/x"))
        .commit("a2", NOW - 2 * HOUR, None)
        .fake(FakeGit::default());
    let git = RepoGit::new(&b)
        .branch("spike/old", NOW - 40 * DAY)
        .branch("fix/auth", NOW - 6 * DAY)
        .merged("fix/auth")
        .commit("b1", NOW - 3 * HOUR, Some("fix/auth"))
        .commit("b2", NOW - 3 * HOUR, Some("main"))
        .commit("b3", NOW - 3 * HOUR, Some("spike/old"))
        .fake(git);
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.repos, 2);
    assert_eq!(o.commits, 5);
    assert_eq!(
        (o.active_branches, o.merged_branches, o.abandoned_branches),
        (1, 1, 1)
    );
    assert_eq!(o.cost_per_commit_usd, Some(6.0 / 5.0));
}

#[test]
fn sin_commits_el_coste_por_commit_es_nulo_y_la_serie_tiene_ceros() {
    let w = World::new();
    let root = w.root("atlas");
    w.active_project(1, "atlas", &root);
    let git = RepoGit::new(&root).fake(FakeGit::default());
    let filter = Filter {
        from: Some(NOW - 2 * DAY),
        ..Filter::default()
    };
    let o = w.overview(&git, &filter);
    assert_eq!((o.commits, o.cost_per_commit_usd), (0, None));
    assert_eq!(o.daily.len(), 3);
    assert!(o.daily.iter().all(|d| d.commits == 0));
    assert_eq!(o.cost_per_merged_branch_usd, None);
}

#[test]
fn coste_medio_por_rama_fusionada_sin_limite_de_periodo_hasta_la_punta() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    let tip = NOW - 6 * DAY;
    w.session_call(
        "f1",
        "claude-code",
        1,
        Some("fix/auth"),
        tip - 20 * DAY,
        4.0,
    );
    w.session_call("f1", "claude-code", 1, Some("fix/auth"), tip, 2.0);
    w.session_call("f1", "claude-code", 1, Some("fix/auth"), tip + 1, 100.0);
    w.session_call("g1", "claude-code", 1, Some("fix/ui"), NOW - DAY, 3.0);
    w.session_call("x1", "codex", 1, Some("fix/ui"), NOW - DAY - 1, 50.0);
    let git = RepoGit::new(&root)
        .branch("fix/auth", tip)
        .branch("fix/ui", NOW - DAY)
        .merged("fix/auth")
        .merged("fix/ui")
        .commit("a1", tip, Some("fix/auth"))
        .commit("u1", NOW - DAY, Some("fix/ui"))
        .fake(FakeGit::default());
    let filter = Filter {
        from: Some(NOW - 7 * DAY),
        agents: Some(vec!["claude-code".into()]),
        ..Filter::default()
    };
    let o = w.overview(&git, &filter);
    // fix/auth cuenta también la llamada anterior al periodo; fix/ui, solo las de Claude Code.
    assert_eq!(o.merged_branches, 2);
    assert_eq!(o.cost_per_merged_branch_usd, Some((6.0 + 3.0) / 2.0));
    let only_period = Filter {
        from: Some(NOW - 2 * DAY),
        ..filter
    };
    let o = w.overview(&git, &only_period);
    assert_eq!(
        o.merged_branches, 1,
        "fix/auth no tiene actividad en el periodo"
    );
    assert_eq!(o.cost_per_merged_branch_usd, Some(3.0));
    let all = w.overview(&git, &Filter::default());
    assert_eq!(all.merged_branches, 2);
    assert_eq!(all.cost_per_merged_branch_usd, Some((6.0 + 53.0) / 2.0));
}

#[test]
fn media_diaria_de_commits_redondeada_a_un_decimal() {
    let w = World::new();
    let root = w.root("atlas");
    w.active_project(1, "atlas", &root);
    let mut repo = RepoGit::new(&root);
    let hashes: Vec<String> = (0..15).map(|i| format!("c{i:02}")).collect();
    for h in &hashes {
        repo = repo.commit(h, NOW - HOUR, None);
    }
    let git = repo.fake(FakeGit::default());
    let week = Filter {
        from: Some(tz::day_start(NOW - 6 * DAY, &chrono_tz::UTC)),
        ..Filter::default()
    };
    let o = w.overview(&git, &week);
    assert_eq!((o.daily.len(), o.commits_per_day), (7, 2.1));
    let all = w.overview(&git, &Filter::default());
    assert_eq!((all.daily.len(), all.commits_per_day), (1, 15.0));
}

#[test]
fn la_serie_diaria_tiene_todos_los_dias_del_periodo_en_orden() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    let start = tz::day_start(NOW - 6 * DAY, &chrono_tz::UTC);
    w.session_call(
        "s",
        "claude-code",
        1,
        Some("feat/a"),
        start + 2 * DAY + HOUR,
        1.5,
    );
    let git = RepoGit::new(&root)
        .branch("feat/a", NOW)
        .commit("c1", start + 2 * DAY + 2 * HOUR, Some("feat/a"))
        .commit("c2", NOW - HOUR, Some("feat/a"))
        .fake(FakeGit::default());
    let filter = Filter {
        from: Some(start),
        to: Some(start + 7 * DAY),
        ..Filter::default()
    };
    let o = w.overview(&git, &filter);
    let expected: Vec<GitDay> = (0..7)
        .map(|i| GitDay {
            ts: start + i * DAY,
            commits: [0, 0, 1, 0, 0, 0, 1][i as usize],
            cost_usd: if i == 2 { 1.5 } else { 0.0 },
        })
        .collect();
    assert_eq!(o.daily, expected);
}

#[test]
fn la_serie_usa_los_dias_locales_de_la_zona_y_tolera_el_cambio_de_hora() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    let madrid: chrono_tz::Tz = "Europe/Madrid".parse().unwrap();
    // 24-26 oct 2026: el 25 dura 25 h en Madrid.
    let d24 = tz::day_start(1_792_843_200_000, &madrid);
    let d25 = tz::day_start(d24 + 36 * HOUR, &madrid);
    let d26 = tz::day_start(d25 + 36 * HOUR, &madrid);
    assert_eq!(d26 - d25, 25 * HOUR);
    // El 25 dura 25 h: 24 h 30 min después de su inicio son las 23:30 locales (22:30 UTC).
    let late_25 = d25 + 24 * HOUR + 30 * MIN;
    // 00:30 locales del 26 = 23:30 UTC del 25.
    let early_26 = d26 + 30 * MIN;
    w.session_call("s", "claude-code", 1, None, late_25, 1.0);
    let git = RepoGit::new(&root)
        .commit("c1", late_25, None)
        .commit("c2", early_26, None)
        .fake(FakeGit::default());
    let filter = Filter {
        from: Some(d24),
        to: Some(d26 + DAY),
        ..Filter::default()
    };
    let o = overview(
        &w.conn,
        &git,
        &filter,
        &[OWN.to_string()],
        "Europe/Madrid",
        NOW,
    )
    .unwrap();
    let days: Vec<(i64, i64)> = o.daily.iter().map(|d| (d.ts, d.commits)).collect();
    assert_eq!(days, vec![(d24, 0), (d25, 1), (d26, 1)]);
}

#[test]
fn sin_inicio_de_periodo_la_serie_empieza_en_la_primera_actividad() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    let today = tz::day_start(NOW, &chrono_tz::UTC);
    w.session_call("s", "claude-code", 1, None, today - 2 * DAY + HOUR, 1.0);
    let git = RepoGit::new(&root)
        .commit("c1", today - 3 * DAY + HOUR, None)
        .fake(FakeGit::default());
    let o = w.overview(&git, &Filter::default());
    let days: Vec<i64> = o.daily.iter().map(|d| d.ts).collect();
    assert_eq!(
        days,
        (0..4).map(|i| today - (3 - i) * DAY).collect::<Vec<_>>()
    );
}

#[test]
fn las_llamadas_de_proyectos_sin_repo_no_cuentan() {
    let w = World::new();
    let (repo, plain) = (w.root("repo"), w.root("plain"));
    w.project(1, "repo", &repo);
    w.project(2, "plain", &plain);
    w.session_call("s1", "claude-code", 1, None, NOW - HOUR, 1.0);
    w.session_call("s2", "claude-code", 2, None, NOW - HOUR, 10.0);
    let git = RepoGit::new(&repo)
        .commit("c1", NOW - HOUR, None)
        .fake(FakeGit::default())
        .with(&plain, IS_REPO, Ok("false\n".into()));
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.cost_per_commit_usd, Some(1.0));
    assert_eq!(o.daily.iter().map(|d| d.cost_usd).sum::<f64>(), 1.0);
}

impl<'a> RepoGit<'a> {
    fn commit_after(
        self,
        hash: &'a str,
        ts: i64,
        parent: &'a str,
        branch: Option<&'a str>,
    ) -> Self {
        self.commit(hash, ts, branch)
            .set_last(|c| c.parent = Some(parent))
    }

    fn set_last(mut self, f: impl FnOnce(&mut FakeCommit<'a>)) -> Self {
        f(self.commits.last_mut().unwrap());
        self
    }
}

/// Respuesta a la lectura de fechas de padres: `hash\x1fsegundos` de cada `(hash, ms)`.
fn with_parents(git: FakeGit, root: &str, parents: &[(&str, i64)]) -> FakeGit {
    let out: String = parents
        .iter()
        .map(|(h, ts)| format!("{h}\x1f{}\n", ts / 1000))
        .collect();
    git.with_prefix(root, PARENTS, Ok(out))
}

fn parent_lookups(git: &FakeGit) -> Vec<Vec<String>> {
    git.calls()
        .into_iter()
        .map(|(_, args)| args)
        .filter(|args| args.starts_with(&strs_vec(PARENTS)))
        .collect()
}

fn strs_vec(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

fn latest_costs(o: &GitOverview) -> Vec<(&str, Option<f64>)> {
    o.commits_latest
        .iter()
        .map(|c| {
            (
                c.hash.as_str(),
                c.cost_usd.map(|v| (v * 100.0).round() / 100.0),
            )
        })
        .collect()
}

#[test]
fn coste_de_los_commits_de_atlas_api() {
    let w = World::new();
    let root = w.root("atlas-api");
    w.project(1, "atlas-api", &root);
    let day = tz::day_start(NOW, &chrono_tz::UTC);
    let at = |h: i64, m: i64| day + h * HOUR + m * MIN;
    w.session_call("s", "claude-code", 1, Some("feat/a"), at(10, 5), 0.40);
    w.session_call("s", "claude-code", 1, Some("feat/a"), at(10, 30), 0.60);
    w.session_call("s", "claude-code", 1, Some("feat/a"), at(11, 10), 1.00);
    let repo = RepoGit::new(&root)
        .branch("feat/a", at(11, 30))
        .commit_after("c1", at(10, 20), "p1", Some("feat/a"))
        .commit_after("c2", at(11, 30), "c1", Some("feat/a"))
        .commit_after("c3", at(9, 30), "p3", None);
    let git = with_parents(
        repo.fake(FakeGit::default()),
        &root,
        &[("p1", at(9, 0)), ("p3", at(8, 0))],
    );
    let o = w.overview(&git, &Filter::default());
    assert_eq!(
        latest_costs(&o),
        vec![("c2", Some(1.60)), ("c1", Some(0.40)), ("c3", None)]
    );
    assert_eq!(
        parent_lookups(&git),
        vec![[strs_vec(PARENTS), vec!["p1".into()]].concat()]
    );
    let c2 = &o.commits_latest[0];
    assert_eq!(
        c2,
        &GitCommitRow {
            hash: "c2".into(),
            short_hash: "c2".into(),
            subject: "asunto c2".into(),
            branch: Some("feat/a".into()),
            project_key: root.clone(),
            project: "atlas-api".into(),
            ts: at(11, 30),
            cost_usd: c2.cost_usd,
        }
    );
}

#[test]
fn ventanas_de_coste_en_sus_limites() {
    let w = World::new();
    let root = w.root("atlas");
    w.project(1, "atlas", &root);
    let t = NOW - DAY;
    w.session_call("s", "claude-code", 1, Some("feat/a"), t - 10 * DAY, 1.0);
    w.session_call("s", "claude-code", 1, Some("feat/a"), t, 2.0);
    w.session_call("z", "claude-code", 1, Some("feat/cero"), t, 0.0);
    w.session_call("b", "claude-code", 1, Some("feat/b"), t - HOUR, 4.0);
    w.session_call("b", "claude-code", 1, Some("feat/b"), t + HOUR, 8.0);
    let repo = RepoGit::new(&root)
        .branch("feat/a", t)
        .branch("feat/cero", t)
        .branch("feat/b", t + HOUR)
        .branch("feat/vacia", t)
        .commit("raiz", t, Some("feat/a"))
        .commit("cero", t, Some("feat/cero"))
        .commit_after("b2", t + HOUR, "b1", Some("feat/b"))
        .commit_after("b1", t - HOUR, "raiz", Some("feat/b"))
        .commit_after("vacia", t, "raiz", Some("feat/vacia"));
    let git = repo.fake(FakeGit::default());
    let o = w.overview(&git, &Filter::default());
    assert_eq!(
        latest_costs(&o),
        vec![
            ("b2", Some(8.0)),
            ("cero", Some(0.0)),
            ("raiz", Some(3.0)),
            ("vacia", None),
            ("b1", None),
        ]
    );
    assert!(parent_lookups(&git).is_empty());
}

#[test]
fn el_informe_muestra_50_commits_y_lee_las_fechas_de_todos_los_padres_en_una_sola_lectura() {
    let w = World::new();
    let root = w.root("atlas");
    w.active_project(1, "atlas", &root);
    let hashes: Vec<String> = (0..60).map(|i| format!("{i:040x}")).collect();
    let parents: Vec<String> = (0..60).map(|i| format!("p{i:039x}")).collect();
    let mut repo = RepoGit::new(&root).branch("feat/a", NOW);
    for (i, (h, p)) in hashes.iter().zip(&parents).enumerate() {
        let ts = NOW - DAY + (i as i64 / 2) * MIN;
        repo = repo.commit_after(h, ts, p, Some("feat/a"));
    }
    let git = repo.fake(FakeGit::default());
    let git = with_parents(git, &root, &[]);
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.commits, 60);
    assert_eq!(o.commits_latest.len(), 50);
    assert_eq!(o.commits_latest[0].hash, hashes[58]);
    assert_eq!(o.commits_latest[1].hash, hashes[59]);
    assert_eq!(o.commits_latest[0].short_hash, &hashes[58][..7]);
    let lookups = parent_lookups(&git);
    assert_eq!(lookups.len(), 1);
    // Los padres de los 60 commits, no solo de los 50 mostrados: sirven a cualquier subperiodo.
    assert_eq!(lookups[0].len(), PARENTS.len() + 60);
}

#[test]
fn diez_repos_con_500_commits_caben_en_el_presupuesto_de_tiempo_e_invocaciones() {
    const REPOS: i64 = 10;
    const COMMITS: usize = 500;
    let w = World::new();
    let roots: Vec<String> = (0..REPOS).map(|r| w.root(&format!("r{r}"))).collect();
    let hashes: Vec<Vec<String>> = (0..REPOS)
        .map(|r| (0..COMMITS).map(|i| format!("{r:02}{i:038x}")).collect())
        .collect();
    let mut git = FakeGit::default();
    for (r, root) in roots.iter().enumerate() {
        let id = r as i64 + 1;
        w.project(id, &format!("r{r}"), root);
        w.session_call(
            &format!("s{r}"),
            "claude-code",
            id,
            Some("feat/a"),
            NOW - HOUR,
            1.0,
        );
        let mut repo = RepoGit::new(root).branch("feat/a", NOW);
        let ours = &hashes[r];
        repo = repo.commit(&ours[0], NOW - DAY, Some("feat/a"));
        for i in 1..COMMITS {
            repo = repo.commit_after(
                &ours[i],
                NOW - DAY + i as i64 * MIN,
                &ours[i - 1],
                Some("feat/a"),
            );
        }
        git = repo.fake(git);
    }
    let start = std::time::Instant::now();
    let o = w.overview(&git, &Filter::default());
    let elapsed = start.elapsed();
    assert_eq!((o.repos, o.commits), (REPOS, REPOS * COMMITS as i64));
    assert!(elapsed.as_millis() < 500, "{elapsed:?}");
    let limit = 8 + COMMITS.div_ceil(200) * 2;
    for root in &roots {
        let calls = git.calls().iter().filter(|(r, _)| r == root).count();
        assert!(calls <= limit, "{root}: {calls} > {limit}");
    }
}

#[test]
fn dos_carpetas_del_mismo_repo_git_se_leen_una_sola_vez() {
    let w = World::new();
    let (top, sub) = (w.root("mono"), w.root("mono/src-tauri"));
    w.project(1, "mono", &top);
    w.project(2, "src-tauri", &sub);
    w.session_call("s1", "claude-code", 1, Some("feat/a"), NOW - 2 * HOUR, 1.0);
    w.session_call("s2", "claude-code", 2, Some("feat/a"), NOW - HOUR, 2.0);
    let git = RepoGit::new(&top)
        .branch("feat/a", NOW - HOUR)
        .merged("feat/a")
        .commit("c1", NOW - HOUR, Some("feat/a"))
        .fake(FakeGit::default())
        .with(&sub, IS_REPO, Ok(format!("true\n{top}\n")));
    let o = w.overview(&git, &Filter::default());
    assert_eq!((o.repos, o.commits), (1, 1));
    assert_eq!(branch_rows(&o), vec![("feat/a".into(), 1, 3.0)]);
    assert_eq!(o.branches[0].sessions, 2);
    assert_eq!(o.cost_per_merged_branch_usd, Some(3.0));
    assert_eq!(o.commits_latest[0].cost_usd, Some(3.0));
    assert_eq!(o.cost_per_commit_usd, Some(3.0));
    assert_eq!(git.calls().iter().filter(|(r, _)| r == &sub).count(), 1);
}

#[test]
fn el_repo_se_nombra_por_su_carpeta_raiz_con_su_grafia() {
    let w = World::new();
    let (top, sub) = (w.root("AgentBoard"), w.root("AgentBoard/src-tauri"));
    // El proyecto de la raíz con nombre en minúsculas (clave de ruta) y el de la subcarpeta.
    w.project(1, "agentboard", &top);
    w.project(2, "src-tauri", &sub);
    w.session_call("s2", "claude-code", 2, Some("feat/a"), NOW - HOUR, 2.0);
    let repo = |git: FakeGit| {
        RepoGit::new(&top)
            .branch("feat/a", NOW - HOUR)
            .commit("c1", NOW - HOUR, Some("feat/a"))
            .fake(git)
    };
    // Solo la subcarpeta tiene sesiones: es la primera (y única) carpeta vista del repo.
    let git = repo(readable(FakeGit::default(), &sub))
        .with(&sub, IS_REPO, Ok(format!("true\n{top}\n")))
        .with(
            &sub,
            REFS,
            Ok(refs_out(&[("feat/a", (NOW - HOUR) / 1000)], None)),
        )
        .with(
            &sub,
            &strs(&log_args(&Filter::default())),
            Ok(format!(
                "c1\x1f{}\x1f\x1f{OWN}\x1fasunto c1\n",
                (NOW - HOUR) / 1000
            )),
        )
        .with_prefix(&sub, &["log", "--branches"], Ok(String::new()))
        .with_prefix(&sub, NAME_REV, Ok("c1 feat/a\n".into()));
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.branches[0].project, "AgentBoard");
    assert_eq!(o.commits_latest[0].project, "AgentBoard");
    // Con sesiones también en la raíz manda el nombre de la carpeta, no el del proyecto.
    w.session_call("s1", "claude-code", 1, Some("feat/a"), NOW - 2 * HOUR, 1.0);
    let git = repo(FakeGit::default()).with(&sub, IS_REPO, Ok(format!("true\n{top}\n")));
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.repos, 1);
    assert_eq!(o.branches[0].project, "AgentBoard");
    assert_eq!(o.commits_latest[0].project, "AgentBoard");
}

#[test]
fn una_rama_sin_llamadas_cuesta_cero_positivo() {
    let w = World::new();
    let root = w.root("a");
    w.active_project(1, "a", &root);
    let git = RepoGit::new(&root)
        .branch("feat/a", NOW)
        .commit("c1", NOW - HOUR, Some("feat/a"))
        .fake(FakeGit::default());
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.branches.len(), 1);
    let json = serde_json::to_string(&o.branches).unwrap();
    assert!(!json.contains("-0.0"), "{json}");
}

mod own_emails {
    use super::*;

    fn world_with_branch(root_name: &str) -> (World, String) {
        let w = World::new();
        let root = w.root(root_name);
        w.project(1, root_name, &root);
        w.session_call("s", "claude-code", 1, Some("feat/a"), NOW - HOUR, 1.0);
        (w, root)
    }

    #[test]
    fn cuentan_los_commits_de_los_emails_de_la_cuenta_sin_distinguir_mayusculas() {
        let (w, root) = world_with_branch("atlas");
        let git = RepoGit::new(&root)
            .branch("feat/a", NOW)
            .commit_by("c1", NOW - 2 * HOUR, Some("feat/a"), "Yo@X.com")
            .commit_by(
                "c2",
                NOW - 2 * HOUR,
                Some("feat/a"),
                "583231+octocat@users.noreply.github.com",
            )
            .commit_by("c3", NOW - 2 * HOUR, Some("feat/a"), "otro@x.com")
            .fake(FakeGit::default());
        let o = w.overview_of(
            &git,
            &Filter::default(),
            &["583231+octocat@users.noreply.github.com", "YO@x.com"],
        );
        assert_eq!(o.commits, 2);
        assert_eq!(branch_rows(&o), vec![("feat/a".to_string(), 2, 1.0)]);
    }

    #[test]
    fn el_user_email_del_repo_no_cuenta_y_no_se_consulta() {
        let (w, root) = world_with_branch("atlas");
        let git = RepoGit::new(&root)
            .branch("feat/a", NOW)
            .commit_by("c1", NOW - 2 * HOUR, Some("feat/a"), "trabajo@empresa.com")
            .fake(FakeGit::default())
            .with(
                &root,
                &["config", "user.email"],
                Ok("trabajo@empresa.com\n".into()),
            );
        let o = w.overview(&git, &Filter::default());
        assert_eq!(o.commits, 0);
        assert!(git
            .calls()
            .iter()
            .all(|(_, args)| args[..] != ["config", "user.email"]));
    }

    #[test]
    fn una_rama_con_sesiones_y_sin_commits_propios_se_oculta() {
        let (w, root) = world_with_branch("atlas");
        w.session_call("t", "claude-code", 1, Some("feat/ajena"), NOW - HOUR, 2.0);
        let git = RepoGit::new(&root)
            .branch("feat/a", NOW)
            .branch("feat/ajena", NOW)
            .commit("c1", NOW - 2 * HOUR, Some("feat/a"))
            .commit_by("c2", NOW - 2 * HOUR, Some("feat/ajena"), "otro@x.com")
            .fake(FakeGit::default());
        let o = w.overview(&git, &Filter::default());
        assert_eq!(branch_rows(&o), vec![("feat/a".to_string(), 1, 1.0)]);
        assert_eq!(o.active_branches, 1);
    }

    #[test]
    fn sin_emails_el_resumen_es_vacio_sin_lanzar_git() {
        let (w, root) = world_with_branch("atlas");
        let git = RepoGit::new(&root)
            .branch("feat/a", NOW)
            .commit("c1", NOW - 2 * HOUR, Some("feat/a"))
            .fake(FakeGit::default());
        assert_eq!(
            w.overview_of(&git, &Filter::default(), &[]),
            GitOverview::empty()
        );
        assert!(git.calls().is_empty());
    }
}

mod lector_y_plazo {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    /// Lector que anota cuántas veces se presta y si está prestado ahora.
    struct WatchedReader<'a> {
        conn: &'a Connection,
        busy: Arc<AtomicBool>,
        borrows: AtomicUsize,
    }

    impl Reader for WatchedReader<'_> {
        fn read<T>(&self, f: impl FnOnce(&Connection) -> anyhow::Result<T>) -> anyhow::Result<T> {
            self.borrows.fetch_add(1, Ordering::SeqCst);
            self.busy.store(true, Ordering::SeqCst);
            let out = f(self.conn);
            self.busy.store(false, Ordering::SeqCst);
            out
        }
    }

    /// `FakeGit` que ejecuta `hook` antes de cada invocación.
    struct HookedGit {
        inner: FakeGit,
        hook: Box<dyn Fn() + Send + Sync>,
    }

    impl GitCli for HookedGit {
        fn run(&self, repo: &std::path::Path, args: &[&str]) -> Result<String, GitError> {
            (self.hook)();
            self.inner.run(repo, args)
        }
    }

    /// Reloj simulado en milisegundos y el plazo que lo lee.
    fn fake_clock(limit_ms: u64) -> (Arc<AtomicU64>, Budget) {
        let clock = Arc::new(AtomicU64::new(0));
        let read = clock.clone();
        let budget = Budget::new(
            Box::new(move || Duration::from_millis(read.load(Ordering::SeqCst))),
            Duration::from_millis(limit_ms),
        );
        (clock, budget)
    }

    /// Git que tarda `step_ms` del reloj simulado en cada invocación.
    fn slow_git(inner: FakeGit, clock: &Arc<AtomicU64>, step_ms: u64) -> HookedGit {
        let clock = clock.clone();
        HookedGit {
            inner,
            hook: Box::new(move || {
                clock.fetch_add(step_ms, Ordering::SeqCst);
            }),
        }
    }

    fn three_repos(w: &World) -> (String, String, String, FakeGit) {
        let (a, b, c) = (w.root("a"), w.root("b"), w.root("c"));
        w.active_project(1, "a", &a);
        w.active_project(2, "b", &b);
        w.active_project(3, "c", &c);
        let git = [&a, &b, &c]
            .iter()
            .fold(FakeGit::default(), |git, root| git_repo(git, root));
        (a, b, c, git)
    }

    fn within(w: &World, git: &dyn GitCli, budget: &Budget) -> GitOverview {
        overview_within(
            &w.conn,
            git,
            &Filter::default(),
            &[OWN.to_string()],
            "UTC",
            NOW,
            budget,
        )
        .unwrap()
    }

    #[test]
    fn el_lector_se_suelta_antes_de_lanzar_git_y_se_presta_dos_veces_como_mucho() {
        let w = World::new();
        let (_, _, _, inner) = three_repos(&w);
        let expected = w.overview(&inner, &Filter::default());
        let busy = Arc::new(AtomicBool::new(false));
        let held_during_git = Arc::new(AtomicUsize::new(0));
        let (seen_busy, held) = (busy.clone(), held_during_git.clone());
        let git = HookedGit {
            inner,
            hook: Box::new(move || {
                if seen_busy.load(Ordering::SeqCst) {
                    held.fetch_add(1, Ordering::SeqCst);
                }
            }),
        };
        let reader = WatchedReader {
            conn: &w.conn,
            busy,
            borrows: AtomicUsize::new(0),
        };
        let (_, budget) = fake_clock(u64::MAX);
        let o = overview_within(
            &reader,
            &git,
            &Filter::default(),
            &[OWN.to_string()],
            "UTC",
            NOW,
            &budget,
        )
        .unwrap();
        assert_eq!(o, expected);
        assert_eq!(o.repos, 3);
        assert_eq!(held_during_git.load(Ordering::SeqCst), 0);
        assert!(reader.borrows.load(Ordering::SeqCst) <= 2);
    }

    /// Sentencias que ejecuta la conexión mientras corre `f`.
    fn count_statements<T>(conn: &Connection, f: impl FnOnce() -> T) -> (T, usize) {
        use rusqlite::ffi;
        use std::os::raw::{c_int, c_uint, c_void};
        unsafe extern "C" fn on_statement(
            _: c_uint,
            ctx: *mut c_void,
            _: *mut c_void,
            _: *mut c_void,
        ) -> c_int {
            (*(ctx as *const AtomicUsize)).fetch_add(1, Ordering::SeqCst);
            0
        }
        let counter = AtomicUsize::new(0);
        let ctx = &counter as *const AtomicUsize as *mut c_void;
        unsafe {
            ffi::sqlite3_trace_v2(
                conn.handle(),
                ffi::SQLITE_TRACE_STMT as c_uint,
                Some(on_statement),
                ctx,
            );
        }
        let out = f();
        unsafe {
            ffi::sqlite3_trace_v2(conn.handle(), 0, None, std::ptr::null_mut());
        }
        (out, counter.load(Ordering::SeqCst))
    }

    /// Dos repos con la misma rama fusionada y costes distintos; uno con dos carpetas.
    fn merged_world() -> (World, FakeGit) {
        let w = World::new();
        let (a, b) = (w.root("a"), w.root("b"));
        let tip = NOW - DAY;
        w.project(1, "a", &a);
        w.project(2, "b", &b);
        w.project(3, "b-wt", &b);
        w.session_call("a1", "claude-code", 1, Some("fix/x"), tip - HOUR, 1.0);
        w.session_call("a2", "claude-code", 1, Some("fix/y"), tip - HOUR, 2.0);
        w.session_call("a2", "claude-code", 1, Some("fix/y"), tip + HOUR, 40.0);
        w.session_call("b1", "claude-code", 2, Some("fix/x"), tip - HOUR, 4.0);
        w.session_call("b2", "claude-code", 3, Some("fix/x"), tip - 2 * HOUR, 8.0);
        let git = RepoGit::new(&a)
            .branch("fix/x", tip)
            .branch("fix/y", tip)
            .merged("fix/x")
            .merged("fix/y")
            .commit("ax", tip, Some("fix/x"))
            .commit("ay", tip, Some("fix/y"))
            .fake(FakeGit::default());
        let git = RepoGit::new(&b)
            .branch("fix/x", tip)
            .merged("fix/x")
            .commit("bx", tip, Some("fix/x"))
            .fake(git);
        (w, git)
    }

    #[test]
    fn el_coste_de_ramas_fusionadas_de_varios_repos_se_suma_por_repo_y_rama() {
        let (w, git) = merged_world();
        let o = w.overview(&git, &Filter::default());
        assert_eq!(o.merged_branches, 3);
        // a/fix/x 1, a/fix/y 2 (la llamada tras la punta no cuenta), b/fix/x 4 + 8 (dos carpetas).
        assert_eq!(o.cost_per_merged_branch_usd, Some((1.0 + 2.0 + 12.0) / 3.0));
    }

    #[test]
    fn el_coste_de_las_ramas_fusionadas_se_calcula_en_una_sola_consulta() {
        let (w, git) = merged_world();
        let (o, statements) = count_statements(&w.conn, || w.overview(&git, &Filter::default()));
        assert_eq!(o.merged_branches, 3);
        // Candidatos, llamadas del periodo y costes de las fusionadas.
        assert_eq!(statements, 3);
    }

    #[test]
    fn el_plazo_se_agota_al_alcanzar_el_limite_y_no_antes() {
        for (elapsed, exhausted) in [(99, false), (100, true), (101, true)] {
            let (clock, budget) = fake_clock(100);
            clock.store(elapsed, Ordering::SeqCst);
            assert_eq!(budget.exhausted(), exhausted, "{elapsed} ms");
        }
    }

    #[test]
    fn el_pool_de_lectura_presta_una_de_sus_conexiones() {
        let storage = crate::db::Storage::open(crate::db::CacheMode::Memoria).unwrap();
        let pool = storage.readers(1).unwrap();
        let n: i64 = pool
            .read(|c| Ok(c.query_row("SELECT 7", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(n, 7);
    }

    #[test]
    fn el_plazo_real_cuenta_desde_su_creacion() {
        assert!(Budget::starting_now(Duration::ZERO).exhausted());
        assert!(!Budget::starting_now(Duration::from_secs(3600)).exhausted());
        let short = Budget::starting_now(Duration::from_millis(50));
        assert!(!short.exhausted());
        std::thread::sleep(Duration::from_millis(60));
        assert!(short.exhausted());
    }

    #[test]
    fn con_plazo_de_sobra_el_resumen_es_el_de_siempre_sin_pendientes() {
        let w = World::new();
        let (_, _, _, git) = three_repos(&w);
        let (_, budget) = fake_clock(60_000);
        let o = within(&w, &git, &budget);
        assert_eq!(o, w.overview(&git, &Filter::default()));
        assert_eq!(o.repos, 3);
        assert!(o.unread.is_empty());
    }

    #[test]
    fn al_agotarse_el_plazo_los_repos_restantes_se_devuelven_sin_leer() {
        let w = World::new();
        let (a, _, _, inner) = three_repos(&w);
        let (clock, budget) = fake_clock(1);
        let git = slow_git(inner, &clock, 1);
        let o = within(&w, &git, &budget);
        assert_eq!(o.repos, 1);
        assert_eq!(o.unread, vec!["b".to_string(), "c".to_string()]);
        assert_eq!(roots_invoked(&git.inner), vec![a]);
        assert_eq!(o.daily.iter().map(|d| d.cost_usd).sum::<f64>(), 1.0);
    }

    #[test]
    fn con_el_plazo_agotado_desde_el_inicio_no_se_lanza_git() {
        let w = World::new();
        let (_, _, _, git) = three_repos(&w);
        let (_, budget) = fake_clock(0);
        let o = within(&w, &git, &budget);
        assert_eq!(o.repos, 0);
        assert_eq!(o.unread, vec!["a", "b", "c"]);
        assert!(git.calls().is_empty());
    }

    #[test]
    fn las_carpetas_inexistentes_no_cuentan_como_pendientes() {
        let w = World::new();
        let (_, _, _, git) = three_repos(&w);
        w.active_project(4, "borrada", "/no/existe/agentboard");
        let (_, budget) = fake_clock(0);
        assert_eq!(within(&w, &git, &budget).unread, vec!["a", "b", "c"]);
    }
}
