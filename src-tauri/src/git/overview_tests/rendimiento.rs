//! Rendimiento del informe: referencia fija del resultado, procesos `git` por repo, lectura en
//! paralelo y caché de repos.

use super::*;

const GOLDEN: &str = "src/git/testdata/overview_golden.json";

/// Mundo variado: repo con ramas fusionada, activa y abandonada, subcarpeta del mismo repo,
/// carpeta sin git, repo roto, repo que vence el plazo y repo con commits ajenos.
fn golden_world() -> (World, FakeGit) {
    let w = World::new();
    let atlas = w.root("atlas");
    let sub = w.root("atlas/app");
    let beta = w.root("beta");
    let plain = w.root("plain");
    let roto = w.root("roto");
    let lento = w.root("lento");
    w.project(1, "atlas", &atlas);
    w.project(2, "app", &sub);
    w.project(3, "beta", &beta);
    w.project(4, "plain", &plain);
    w.project(5, "roto", &roto);
    w.project(6, "lento", &lento);
    w.session_call("s1", "claude-code", 1, Some("feat/a"), NOW - 9 * DAY, 2.0);
    w.session_call("s1", "claude-code", 1, Some("feat/a"), NOW - 3 * DAY, 1.5);
    w.session_call("s2", "codex", 2, Some("feat/b"), NOW - 2 * HOUR, 0.75);
    w.session("s3", "claude-code", 1, Some("feat/b"), true);
    w.call("sub-call", "s3", NOW - HOUR, 0.25);
    w.session_call(
        "s4",
        "claude-code",
        1,
        Some("spike/old"),
        NOW - 40 * DAY,
        3.0,
    );
    w.session_call("s5", "claude-code", 3, Some("fix/x"), NOW - DAY, 0.5);
    w.session_call("s6", "claude-code", 4, None, NOW - DAY, 9.0);
    w.session_call("s7", "claude-code", 5, None, NOW - DAY, 1.0);
    w.session_call("s8", "claude-code", 6, None, NOW - DAY, 1.0);
    let git = RepoGit::new(&atlas)
        .branch("feat/a", NOW - 3 * DAY)
        .branch("feat/b", NOW - HOUR)
        .branch("spike/old", NOW - 40 * DAY)
        .merged("feat/a")
        .commit("a1", NOW - 10 * DAY, Some("feat/a"))
        .commit_after("a2", NOW - 3 * DAY, "a1", Some("feat/a"))
        .commit_after("b1", NOW - HOUR, "p0", Some("feat/b"))
        .commit("o1", NOW - 41 * DAY, Some("spike/old"))
        .commit("m1", NOW - 2 * DAY, Some("main"))
        .fake(FakeGit::default());
    let git = with_parents(git, &atlas, &[("p0", NOW - 5 * DAY)]).with(
        &sub,
        IS_REPO,
        Ok(format!("true\n{atlas}\n")),
    );
    let git = RepoGit::new(&beta)
        .branch("fix/x", NOW - DAY)
        .commit("x1", NOW - DAY, Some("fix/x"))
        .commit_by("x2", NOW - DAY, Some("fix/x"), "otro@x.com")
        .fake(git)
        .with(&plain, IS_REPO, Ok("false\n".into()))
        .with(&lento, IS_REPO, Err(GitError::Timeout));
    let git = git_repo(git, &roto).with(
        &roto,
        REFS,
        Err(GitError::Failed("fatal: bad config".into())),
    );
    (w, git)
}

/// Informe en JSON con la carpeta temporal, que cambia en cada prueba, sustituida por `<tmp>` y
/// con `/` como separador en cualquier sistema.
fn normalized(w: &World, overview: &GitOverview) -> String {
    let json = serde_json::to_string_pretty(overview).unwrap();
    let dir = serde_json::to_string(&w.dir.path().to_string_lossy()).unwrap();
    json.replace(&dir[1..dir.len() - 1], "<tmp>")
        .replace("<tmp>\\\\", "<tmp>/")
}

fn golden_filters() -> [(&'static str, Filter); 2] {
    [
        ("todo", Filter::default()),
        (
            "semana",
            Filter {
                from: Some(NOW - 7 * DAY),
                ..Filter::default()
            },
        ),
    ]
}

fn golden_report(report: impl Fn(&World, &FakeGit, &Filter) -> GitOverview) -> String {
    golden_filters()
        .iter()
        .map(|(name, filter)| {
            let (w, git) = golden_world();
            format!("// {name}\n{}\n", normalized(&w, &report(&w, &git, filter)))
        })
        .collect()
}

fn assert_golden(got: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(GOLDEN);
    if std::env::var_os("AGENTBOARD_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, got).unwrap();
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(got, expected);
}

#[test]
fn el_informe_secuencial_coincide_con_la_referencia() {
    assert_golden(&golden_report(|w, git, f| w.overview(git, f)));
}

/// Llamadas a git por repo con `n` ramas, cada una con un commit propio.
fn calls_with_branches(n: usize) -> usize {
    let w = World::new();
    let root = w.root("r");
    w.active_project(1, "r", &root);
    let names: Vec<String> = (0..n).map(|i| format!("feat/{i}")).collect();
    let hashes: Vec<String> = (0..n).map(|i| format!("h{i}")).collect();
    let mut repo = RepoGit::new(&root);
    for (name, hash) in names.iter().zip(&hashes) {
        repo = repo.branch(name, NOW).commit(hash, NOW - HOUR, Some(name));
    }
    let git = repo.fake(FakeGit::default());
    let o = w.overview(&git, &Filter::default());
    assert_eq!(o.branches.len(), n);
    git.calls().len()
}

#[test]
fn las_llamadas_a_git_por_repo_no_dependen_del_numero_de_ramas() {
    let calls: Vec<usize> = [1, 2, 60].map(calls_with_branches).to_vec();
    assert_eq!(calls, vec![calls[0]; 3]);
    assert!(calls[0] <= 7, "{calls:?}");
}
