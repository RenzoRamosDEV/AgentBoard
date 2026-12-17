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
    // Como con git real, leer el repo desde su subcarpeta da lo mismo que desde su raíz.
    let git = [&atlas, &sub].iter().fold(FakeGit::default(), |git, root| {
        let git = RepoGit::new(root)
            .branch("feat/a", NOW - 3 * DAY)
            .branch("feat/b", NOW - HOUR)
            .branch("spike/old", NOW - 40 * DAY)
            .merged("feat/a")
            .commit("a1", NOW - 10 * DAY, Some("feat/a"))
            .commit_after("a2", NOW - 3 * DAY, "a1", Some("feat/a"))
            .commit_after("b1", NOW - HOUR, "p0", Some("feat/b"))
            .commit("o1", NOW - 41 * DAY, Some("spike/old"))
            .commit("m1", NOW - 2 * DAY, Some("main"))
            .fake(git);
        with_parents(git, root, &[("p0", NOW - 5 * DAY)])
    });
    let git = git.with(&sub, IS_REPO, Ok(format!("true\n{atlas}\n")));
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
    assert!(calls[0] <= 5, "{calls:?}");
}

fn unlimited() -> Budget {
    Budget::new(Box::new(|| Duration::ZERO), Duration::MAX)
}

/// Informe con `workers` hilos y, si se da, la caché de repos.
fn fast(
    w: &World,
    git: &dyn GitCli,
    filter: &Filter,
    workers: usize,
    cache: Option<&RepoCache>,
) -> GitOverview {
    fast_with(w, git, filter, &[OWN], workers, cache, &unlimited())
}

fn fast_with(
    w: &World,
    git: &dyn GitCli,
    filter: &Filter,
    emails: &[&str],
    workers: usize,
    cache: Option<&RepoCache>,
    budget: &Budget,
) -> GitOverview {
    let emails: Vec<String> = emails.iter().map(|e| e.to_string()).collect();
    let options = Options {
        budget,
        workers,
        cache,
    };
    overview_with(&w.conn, git, filter, &emails, "UTC", NOW, &options).unwrap()
}

/// Carpeta `.git` mínima en `root`: `HEAD` y la rama `main`.
fn fake_git_dir(root: &str) -> std::path::PathBuf {
    let git_dir = Path::new(root).join(".git");
    std::fs::create_dir_all(git_dir.join("refs/heads")).unwrap();
    std::fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(git_dir.join("refs/heads/main"), "aaa\n").unwrap();
    git_dir
}

#[test]
fn en_paralelo_el_informe_coincide_con_la_referencia() {
    for workers in [1, 2, 4] {
        assert_golden(&golden_report(|w, git, f| fast(w, git, f, workers, None)));
    }
}

#[test]
fn con_cache_fria_y_caliente_el_informe_coincide_con_la_referencia() {
    let report = |w: &World, git: &FakeGit, f: &Filter| {
        for name in ["atlas", "beta", "roto"] {
            fake_git_dir(&w.root(name));
        }
        let cache = RepoCache::default();
        let cold = fast(w, git, f, 4, Some(&cache));
        let warm = fast(w, git, f, 4, Some(&cache));
        assert_eq!(cold, warm);
        warm
    };
    assert_golden(&golden_report(report));
}

/// Git que tarda `delay` en cada invocación y anota el máximo de invocaciones simultáneas.
struct ConcurrentGit {
    inner: FakeGit,
    delay: Duration,
    running: std::sync::atomic::AtomicUsize,
    peak: std::sync::atomic::AtomicUsize,
}

impl GitCli for ConcurrentGit {
    fn run(&self, repo: &Path, args: &[&str]) -> Result<String, GitError> {
        use std::sync::atomic::Ordering::SeqCst;
        let now = self.running.fetch_add(1, SeqCst) + 1;
        self.peak.fetch_max(now, SeqCst);
        std::thread::sleep(self.delay);
        self.running.fetch_sub(1, SeqCst);
        self.inner.run(repo, args)
    }
}

fn many_repos(w: &World, n: usize) -> FakeGit {
    (0..n).fold(FakeGit::default(), |git, i| {
        let name = format!("r{i}");
        let root = w.root(&name);
        w.active_project(i as i64 + 1, &name, &root);
        git_repo(git, &root)
    })
}

#[test]
fn los_repos_se_leen_a_la_vez_sin_pasar_del_numero_de_hilos() {
    for (workers, peak) in [(1, 1), (3, 3)] {
        let w = World::new();
        let git = ConcurrentGit {
            inner: many_repos(&w, 6),
            delay: Duration::from_millis(15),
            running: Default::default(),
            peak: Default::default(),
        };
        let o = fast(&w, &git, &Filter::default(), workers, None);
        assert_eq!(o.repos, 6);
        assert_eq!(git.peak.into_inner(), peak, "{workers} hilos");
    }
}

#[test]
fn en_paralelo_sin_git_instalado_el_resumen_lo_indica() {
    let w = World::new();
    let git = many_repos(&w, 4);
    let roots: Vec<String> = (0..4).map(|i| w.root(&format!("r{i}"))).collect();
    let git = roots.iter().fold(git, |git, root| {
        git.with(root, IS_REPO, Err(GitError::NotInstalled))
    });
    let o = fast(&w, &git, &Filter::default(), 4, None);
    assert_eq!(
        o,
        GitOverview {
            git_available: false,
            ..GitOverview::empty()
        }
    );
}

#[test]
fn en_paralelo_con_el_plazo_agotado_quedan_todos_sin_leer_en_orden() {
    let w = World::new();
    let git = many_repos(&w, 5);
    let spent = Budget::new(Box::new(|| Duration::ZERO), Duration::ZERO);
    let o = fast_with(&w, &git, &Filter::default(), &[OWN], 4, None, &spent);
    assert_eq!(o.unread, ["r0", "r1", "r2", "r3", "r4"]);
    assert!(git.calls().is_empty());
}

/// Repo leído con caché: mundo, raíz, carpeta `.git`, git y caché ya caliente.
fn cached_repo() -> (World, String, std::path::PathBuf, FakeGit, RepoCache) {
    let w = World::new();
    let root = w.root("r");
    w.active_project(1, "r", &root);
    let git_dir = fake_git_dir(&root);
    let git = RepoGit::new(&root)
        .branch("feat/a", NOW)
        .commit("c1", NOW - HOUR, Some("feat/a"))
        .fake(FakeGit::default());
    let cache = RepoCache::default();
    fast(&w, &git, &Filter::default(), 2, Some(&cache));
    (w, root, git_dir, git, cache)
}

#[test]
fn con_la_cache_caliente_y_el_repo_sin_cambios_no_se_lanza_git() {
    let (w, _, _, git, cache) = cached_repo();
    let before = git.calls().len();
    let o = fast(&w, &git, &Filter::default(), 2, Some(&cache));
    assert_eq!(git.calls().len(), before);
    assert_eq!(o, w.overview(&git, &Filter::default()));
}

#[test]
fn cualquier_cambio_de_refs_o_head_vuelve_a_lanzar_git() {
    type Change = (&'static str, fn(&Path));
    let changes: [Change; 6] = [
        ("HEAD", |d| {
            std::fs::write(d.join("HEAD"), "ref: refs/heads/feat/a\n").unwrap()
        }),
        ("rama", |d| {
            std::fs::write(d.join("refs/heads/main"), "bbbb\n").unwrap()
        }),
        ("rama anidada nueva", |d| {
            std::fs::create_dir_all(d.join("refs/heads/feat")).unwrap();
            std::fs::write(d.join("refs/heads/feat/a"), "ccc\n").unwrap()
        }),
        ("rama borrada", |d| {
            std::fs::remove_file(d.join("refs/heads/main")).unwrap()
        }),
        ("packed-refs", |d| {
            std::fs::write(d.join("packed-refs"), "ddd refs/heads/x\n").unwrap()
        }),
        ("origin/HEAD", |d| {
            std::fs::create_dir_all(d.join("refs/remotes/origin")).unwrap();
            std::fs::write(
                d.join("refs/remotes/origin/HEAD"),
                "ref: refs/remotes/origin/main\n",
            )
            .unwrap()
        }),
    ];
    for (name, change) in changes {
        let (w, root, git_dir, git, cache) = cached_repo();
        change(&git_dir);
        let before = git.calls().len();
        fast(&w, &git, &Filter::default(), 2, Some(&cache));
        let relaunched = git.calls()[before..]
            .iter()
            .filter(|(r, _)| r == &root)
            .count();
        assert!(relaunched > 0, "{name}");
    }
}

#[test]
fn un_cambio_en_una_rama_anidada_existente_vuelve_a_lanzar_git() {
    let (w, root, git_dir, git, _) = cached_repo();
    std::fs::create_dir_all(git_dir.join("refs/heads/feat")).unwrap();
    std::fs::write(git_dir.join("refs/heads/feat/a"), "ccc\n").unwrap();
    let cache = RepoCache::default();
    fast(&w, &git, &Filter::default(), 2, Some(&cache));
    std::fs::write(git_dir.join("refs/heads/feat/a"), "cccc\n").unwrap();
    let before = git.calls().len();
    fast(&w, &git, &Filter::default(), 2, Some(&cache));
    assert!(git.calls()[before..].iter().any(|(r, _)| r == &root));
}

#[test]
fn otro_periodo_dentro_de_lo_leido_usa_la_cache_y_otros_emails_no() {
    let week = Filter {
        from: Some(NOW - 7 * DAY),
        ..Filter::default()
    };
    let until = Filter {
        to: Some(NOW + DAY),
        ..Filter::default()
    };
    let (w, _, _, git, cache) = cached_repo();
    for filter in [&week, &until] {
        let before = git.calls().len();
        let o = fast(&w, &git, filter, 2, Some(&cache));
        assert_eq!(git.calls().len(), before, "{filter:?}");
        let own = vec![OWN.to_string()];
        assert_eq!(
            o,
            overview(&w.conn, &git, filter, &own, "UTC", NOW).unwrap()
        );
    }
    let before = git.calls().len();
    fast_with(
        &w,
        &git,
        &Filter::default(),
        &["otro@x.com"],
        2,
        Some(&cache),
        &unlimited(),
    );
    assert!(git.calls().len() > before);
}

#[test]
fn la_cache_sirve_a_los_periodos_que_empiezan_despues_de_lo_leido_y_relee_con_los_anteriores() {
    let (w, _, _, git, _) = cached_repo();
    let cache = RepoCache::default();
    let from = |days: i64| Filter {
        from: Some(NOW - days * DAY),
        ..Filter::default()
    };
    fast(&w, &git, &from(7), 2, Some(&cache));
    let before = git.calls().len();
    // La lectura de 7 días se amplía 75: 30 y 60 días caben en ella.
    for days in [7, 30, 60] {
        fast(&w, &git, &from(days), 2, Some(&cache));
        assert_eq!(git.calls().len(), before, "{days} días");
    }
    fast(&w, &git, &from(365), 2, Some(&cache));
    assert!(
        git.calls().len() > before,
        "365 días empiezan antes de lo leído"
    );
}

#[test]
fn sin_carpeta_git_o_con_error_no_se_guarda_en_cache() {
    let w = World::new();
    let (plain, roto) = (w.root("sin-git"), w.root("roto"));
    w.active_project(1, "sin-git", &plain);
    w.active_project(2, "roto", &roto);
    fake_git_dir(&roto);
    let git = git_repo(git_repo(FakeGit::default(), &plain), &roto).with(
        &roto,
        REFS,
        Err(GitError::Failed("fatal: x".into())),
    );
    let cache = RepoCache::default();
    fast(&w, &git, &Filter::default(), 2, Some(&cache));
    let before = git.calls().len();
    let o = fast(&w, &git, &Filter::default(), 2, Some(&cache));
    let again: HashSet<String> = git.calls()[before..]
        .iter()
        .map(|(r, _)| r.clone())
        .collect();
    assert_eq!(again, [plain, roto].into_iter().collect());
    assert_eq!(o.skipped.len(), 1);
}

#[test]
fn un_arbol_de_trabajo_enlazado_se_invalida_con_las_refs_comunes() {
    let w = World::new();
    let main = w.root("main");
    let linked = w.root("linked");
    w.active_project(1, "linked", &linked);
    let common = fake_git_dir(&main);
    let own = common.join("worktrees/linked");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("HEAD"), "ref: refs/heads/feat/a\n").unwrap();
    std::fs::write(own.join("commondir"), "../..\n").unwrap();
    std::fs::write(
        Path::new(&linked).join(".git"),
        format!("gitdir: {}\n", own.display()),
    )
    .unwrap();
    let git = git_repo(FakeGit::default(), &linked);
    let cache = RepoCache::default();
    fast(&w, &git, &Filter::default(), 2, Some(&cache));
    let before = git.calls().len();
    fast(&w, &git, &Filter::default(), 2, Some(&cache));
    assert_eq!(git.calls().len(), before, "sin cambios");
    std::fs::write(common.join("refs/heads/main"), "otro hash\n").unwrap();
    fast(&w, &git, &Filter::default(), 2, Some(&cache));
    assert!(git.calls().len() > before, "rama común cambiada");
}

#[test]
fn la_cache_llena_se_vacia_antes_de_guardar_otro_repo() {
    for (capacity, relaunched) in [(1, true), (2, false)] {
        let w = World::new();
        let git = many_repos(&w, 2);
        for i in 0..2 {
            fake_git_dir(&w.root(&format!("r{i}")));
        }
        let cache = RepoCache::with_capacity(capacity);
        fast(&w, &git, &Filter::default(), 1, Some(&cache));
        let before = git.calls().len();
        fast(&w, &git, &Filter::default(), 1, Some(&cache));
        assert_eq!(git.calls().len() > before, relaunched, "{capacity}");
    }
}

#[test]
fn una_subcarpeta_que_pasa_a_tener_su_propio_git_vuelve_a_preguntar_a_git() {
    let w = World::new();
    let (top, sub) = (w.root("mono"), w.root("mono/pkg"));
    w.active_project(1, "pkg", &sub);
    fake_git_dir(&top);
    let git = git_repo(FakeGit::default(), &top).with(&sub, IS_REPO, Ok(format!("true\n{top}\n")));
    let cache = RepoCache::default();
    fast(&w, &git, &Filter::default(), 1, Some(&cache));
    fake_git_dir(&sub);
    let before = git.calls().len();
    fast(&w, &git, &Filter::default(), 1, Some(&cache));
    assert!(git.calls()[before..]
        .iter()
        .any(|(r, a)| r == &sub && a == &strs_vec(IS_REPO)));
}

#[test]
fn si_falla_la_lectura_desde_una_carpeta_la_siguiente_del_mismo_repo_lo_intenta() {
    let w = World::new();
    let (top, sub) = (w.root("mono"), w.root("mono/pkg"));
    w.active_project(1, "mono", &top);
    w.active_project(2, "pkg", &sub);
    let git = git_repo(git_repo(FakeGit::default(), &top), &sub)
        .with(&top, REFS, Err(GitError::Failed("fatal: x".into())))
        .with(&sub, IS_REPO, Ok(format!("true\n{top}\n")));
    let o = fast(&w, &git, &Filter::default(), 1, None);
    assert_eq!(o.repos, 1);
    assert_eq!(
        o.skipped,
        vec![SkippedRepo {
            project: "mono".into(),
            reason: "fatal: x".into()
        }]
    );
}

#[test]
fn el_mismo_tamano_o_la_misma_fecha_no_bastan_para_dar_el_repo_por_igual() {
    let (w, root, git_dir, git, cache) = cached_repo();
    let main = git_dir.join("refs/heads/main");
    let modified = std::fs::metadata(&main).unwrap().modified().unwrap();
    std::fs::write(&main, "otro hash mas largo\n").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&main)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let before = git.calls().len();
    fast(&w, &git, &Filter::default(), 2, Some(&cache));
    assert!(git.calls()[before..].iter().any(|(r, _)| r == &root));
}

#[test]
fn los_mismos_emails_en_otro_orden_usan_la_cache() {
    let emails: Vec<String> = (0..8).map(|i| format!("yo{i}@x.com")).collect();
    let mut emails: Vec<&str> = emails.iter().map(String::as_str).collect();
    emails.push(OWN);
    let (w, _, _, git, _) = cached_repo();
    let cache = RepoCache::default();
    let filter = Filter::default();
    fast_with(&w, &git, &filter, &emails, 2, Some(&cache), &unlimited());
    let before = git.calls().len();
    emails.reverse();
    fast_with(&w, &git, &filter, &emails, 2, Some(&cache), &unlimited());
    assert_eq!(git.calls().len(), before);
}

/// Texto de las sentencias que ejecuta `conn` mientras corre `f`.
fn statements<T>(conn: &Connection, f: impl FnOnce() -> T) -> (T, Vec<String>) {
    use rusqlite::ffi;
    use std::os::raw::{c_char, c_int, c_uint, c_void};
    use std::sync::Mutex;
    unsafe extern "C" fn on_statement(
        _: c_uint,
        ctx: *mut c_void,
        _: *mut c_void,
        sql: *mut c_void,
    ) -> c_int {
        let sql = std::ffi::CStr::from_ptr(sql as *const c_char);
        (*(ctx as *const Mutex<Vec<String>>))
            .lock()
            .unwrap()
            .push(sql.to_string_lossy().into_owned());
        0
    }
    let seen = Mutex::new(Vec::new());
    let ctx = &seen as *const Mutex<Vec<String>> as *mut c_void;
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
    (out, seen.into_inner().unwrap())
}

fn plan(conn: &Connection, sql: &str) -> Vec<String> {
    let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
    let nulls = vec![rusqlite::types::Value::Null; stmt.parameter_count()];
    stmt.query_map(rusqlite::params_from_iter(nulls), |r| r.get::<_, String>(3))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn el_coste_de_las_ramas_fusionadas_busca_las_llamadas_por_sesion_y_no_por_fecha() {
    let (w, git) = golden_world();
    let (o, sqls) = statements(&w.conn, || w.overview(&git, &Filter::default()));
    assert_eq!(o.cost_per_merged_branch_usd, Some(3.5));
    let merged = sqls
        .iter()
        .find(|s| s.trim_start().starts_with("WITH m("))
        .expect("consulta de ramas fusionadas");
    let plan = plan(&w.conn, merged);
    assert!(
        plan.iter()
            .any(|step| step.contains("calls USING") && step.contains("session_id=?")),
        "{plan:?}"
    );
}

#[test]
fn precalentar_deja_la_cache_lista_para_el_informe_sin_volver_a_lanzar_git() {
    let (w, root, _, _, _) = cached_repo();
    let git = RepoGit::new(&root)
        .branch("feat/a", NOW)
        .commit("c1", NOW - HOUR, Some("feat/a"))
        .fake(FakeGit::default());
    let cache = RepoCache::default();
    let budget = unlimited();
    let options = Options {
        budget: &budget,
        workers: 2,
        cache: Some(&cache),
    };
    let emails = [OWN.to_string()];
    prewarm(&w.conn, &git, &Filter::default(), &emails, &options).unwrap();
    let launched = git.calls().len();
    assert!(launched > 0);
    let o = fast(&w, &git, &Filter::default(), 2, Some(&cache));
    assert_eq!(git.calls().len(), launched);
    prewarm(&w.conn, &git, &Filter::default(), &emails, &options).unwrap();
    assert_eq!(
        git.calls().len(),
        launched,
        "con la caché caliente no hace nada"
    );
    assert_eq!(o, w.overview(&git, &Filter::default()));
}

#[test]
fn precalentar_sin_emails_no_lanza_git() {
    let (w, _, _, git, _) = cached_repo();
    let before = git.calls().len();
    let cache = RepoCache::default();
    let budget = unlimited();
    let options = Options {
        budget: &budget,
        workers: 2,
        cache: Some(&cache),
    };
    prewarm(&w.conn, &git, &Filter::default(), &[], &options).unwrap();
    assert_eq!(git.calls().len(), before);
}

#[test]
fn las_carpetas_de_los_proyectos_salen_sin_repetir() {
    let w = World::new();
    w.project(1, "a", "/r/a");
    w.project(2, "a-wt", "/r/a");
    w.project(3, "b", "/r/b");
    assert_eq!(
        project_roots(&w.conn).unwrap(),
        ["/r/a", "/r/b"].map(String::from).into_iter().collect()
    );
}
