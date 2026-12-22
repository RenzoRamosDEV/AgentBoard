//! Medición del informe de Git sobre repos sintéticos creados con `git fast-import` en una
//! carpeta temporal (nunca los repos ni los datos reales): tiempo total, procesos `git` por repo
//! y por subcomando, y tiempo en git frente a tiempo en SQL.
//!
//! Uso (desde `src-tauri/`):
//!   cargo run --release --example git_overview -- [--repos 8] [--branches 45] [--runs 3]
//!     [--workers 1] [--cache 0|1]   (vuelta 0 en frío; las siguientes, con la caché caliente)
//!     [--prewarm 0|1]               (precalienta la caché con 2 hilos antes de la vuelta 0)

use agentboard_lib::db;
use agentboard_lib::git::{
    overview_with, prewarm, Budget, GitCli, GitError, Options, ProcessGit, Reader, RepoCache,
};
use agentboard_lib::queries::Filter;
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const OWN: &str = "yo@x.com";
const DAY_S: i64 = 86_400;

fn arg(name: &str, default: usize) -> usize {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn git(dir: &Path, args: &[&str], stdin: Option<&[u8]>) -> Result<()> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(input) = stdin {
        child.stdin.take().unwrap().write_all(input)?;
    }
    let out = child.wait_with_output()?;
    if !out.status.success() {
        bail!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }
    Ok(())
}

/// Flujo de `fast-import`: `main` con `main_commits` commits y una rama cada pocos commits de
/// `main`, con 2–5 commits propios; una de cada tres se fusiona en `main`. Las ramas empiezan
/// hace 120 días, así que las primeras sin fusionar quedan abandonadas.
fn stream(now_s: i64, main_commits: usize, branches: usize) -> (Vec<u8>, Vec<String>) {
    let mut out = String::new();
    let mut mark = 0usize;
    let mut names = Vec::new();
    let every = (main_commits / branches.max(1)).max(1);
    let span = 120 * DAY_S;
    let ts = |i: usize, extra: i64| now_s - span + (i as i64 * span) / main_commits as i64 + extra;
    let mut commit = |out: &mut String,
                      branch: &str,
                      when: i64,
                      email: &str,
                      msg: &str,
                      from: Option<usize>,
                      merge: Option<usize>| {
        mark += 1;
        out.push_str(&format!(
            "commit refs/heads/{branch}\nmark :{mark}\ncommitter Yo <{email}> {when} +0000\n\
             data {}\n{msg}\n",
            msg.len()
        ));
        if let Some(f) = from {
            out.push_str(&format!("from :{f}\n"));
        }
        if let Some(m) = merge {
            out.push_str(&format!("merge :{m}\n"));
        }
        out.push_str(&format!(
            "M 644 inline f{}.txt\ndata 2\n{}\n\n",
            mark % 50,
            mark % 10
        ));
        mark
    };
    let mut main_tip = None;
    let mut pending_merge = None;
    for i in 0..main_commits {
        let email = if i % 4 == 0 { "otro@x.com" } else { OWN };
        let tip = commit(
            &mut out,
            "main",
            ts(i, 0),
            email,
            &format!("main {i}"),
            main_tip,
            pending_merge.take(),
        );
        main_tip = Some(tip);
        if i % every == every - 1 && names.len() < branches {
            let b = names.len();
            let name = format!("feat/b{b:03}");
            let mut from = Some(tip);
            for k in 0..(2 + b % 4) {
                from = Some(commit(
                    &mut out,
                    &name,
                    ts(i, 60 * (k as i64 + 1)),
                    OWN,
                    &format!("{name} {k}"),
                    from,
                    None,
                ));
            }
            if b % 3 == 0 {
                pending_merge = from;
            }
            names.push(name);
        }
    }
    (out.into_bytes(), names)
}

/// `git` real que cuenta procesos y tiempo por (repo, subcomando).
struct CountingGit {
    inner: ProcessGit,
    stats: Mutex<BTreeMap<(String, String), (usize, Duration)>>,
}

impl GitCli for CountingGit {
    fn run(&self, repo: &Path, args: &[&str]) -> Result<String, GitError> {
        let t = Instant::now();
        let out = self.inner.run(repo, args);
        let key = (
            repo.to_string_lossy().into_owned(),
            args.first().copied().unwrap_or_default().to_string(),
        );
        let mut stats = self.stats.lock().unwrap();
        let entry = stats.entry(key).or_default();
        entry.0 += 1;
        entry.1 += t.elapsed();
        out
    }
}

/// Conexión que mide el tiempo que pasa prestada.
struct TimedReader {
    conn: Connection,
    spent: Mutex<Duration>,
}

impl Reader for TimedReader {
    fn read<T>(&self, f: impl FnOnce(&Connection) -> anyhow::Result<T>) -> anyhow::Result<T> {
        let t = Instant::now();
        let out = f(&self.conn);
        *self.spent.lock().unwrap() += t.elapsed();
        out
    }
}

fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

fn main() -> Result<()> {
    let repos = arg("--repos", 8);
    let branches = arg("--branches", 45);
    let main_commits = arg("--commits", 300);
    let runs = arg("--runs", 3);
    let workers = arg("--workers", 1);
    let cached = arg("--cache", 0) == 1;
    let warm_first = arg("--prewarm", 0) == 1;
    let now_s = chrono::Utc::now().timestamp();
    let dir = tempfile::tempdir()?;
    let conn = db::open_in_memory()?;
    conn.execute_batch("INSERT INTO agents VALUES ('claude-code','Claude Code','/c',0);")?;
    let setup = Instant::now();
    for r in 0..repos {
        let root = dir.path().join(format!("repo{r}"));
        std::fs::create_dir_all(&root)?;
        git(&root, &["init", "-q", "-b", "main"], None)?;
        let (input, names) = stream(now_s, main_commits, branches);
        git(&root, &["fast-import", "--quiet"], Some(&input))?;
        git(&root, &["reset", "-q", "--hard", "main"], None)?;
        let root_s = root.to_string_lossy().into_owned();
        let id = r as i64 + 1;
        conn.execute(
            "INSERT INTO projects (id,name,cwd,repo_root) VALUES (?1,?2,?3,?3)",
            params![id, format!("repo{r}"), root_s],
        )?;
        for (b, name) in names.iter().enumerate() {
            let session = format!("s{r}-{b}");
            conn.execute(
                "INSERT INTO sessions (id,agent_id,project_id,git_branch,started_at,ended_at)
                 VALUES (?1,'claude-code',?2,?3,0,0)",
                params![session, id, name],
            )?;
            for c in 0..20i64 {
                let ts = (now_s - 120 * DAY_S + (b as i64 * 120 * DAY_S) / names.len() as i64)
                    * 1000
                    + c * 60_000;
                conn.execute(
                    "INSERT INTO calls (message_id,session_id,ts,model,cost_usd)
                     VALUES (?1,?2,?3,'m',0.01)",
                    params![format!("{session}-{c}"), session, ts],
                )?;
            }
        }
    }
    println!(
        "{repos} repos x ({main_commits} commits en main + {branches} ramas) creados en {}",
        ms(setup.elapsed())
    );
    let reader = TimedReader {
        conn,
        spent: Mutex::new(Duration::ZERO),
    };
    let git = CountingGit {
        inner: ProcessGit::default(),
        stats: Mutex::new(BTreeMap::new()),
    };
    let emails = vec![OWN.to_string()];
    let cache = RepoCache::default();
    println!("hilos {workers} · caché {cached}");
    let periods = [
        ("30d", Some((now_s - 30 * DAY_S) * 1000)),
        ("7d", Some((now_s - 7 * DAY_S) * 1000)),
        ("60d", Some((now_s - 60 * DAY_S) * 1000)),
        ("90d", Some((now_s - 90 * DAY_S) * 1000)),
        ("all", None),
    ];
    for (label, from) in periods {
        let filter = Filter {
            from,
            ..Filter::default()
        };
        if warm_first {
            let budget = Budget::starting_now(Duration::from_secs(600));
            let options = Options {
                budget: &budget,
                workers: 2,
                cache: Some(&cache),
            };
            let t = Instant::now();
            prewarm(&reader, &git, &filter, &emails, &options).context("prewarm")?;
            println!(
                "periodo {label} · precalentado (2 hilos): {}",
                ms(t.elapsed())
            );
        }
        for run in 0..runs {
            git.stats.lock().unwrap().clear();
            *reader.spent.lock().unwrap() = Duration::ZERO;
            let budget = Budget::starting_now(Duration::from_secs(600));
            let options = Options {
                budget: &budget,
                workers,
                cache: cached.then_some(&cache),
            };
            let t = Instant::now();
            let o = overview_with(
                &reader,
                &git,
                &filter,
                &emails,
                "UTC",
                now_s * 1000,
                &options,
            )
            .context("overview")?;
            let total = t.elapsed();
            let stats = git.stats.lock().unwrap();
            let procs: usize = stats.values().map(|(n, _)| n).sum();
            let git_time: Duration = stats.values().map(|(_, d)| *d).sum();
            let mut by_sub: BTreeMap<&str, (usize, String)> = BTreeMap::new();
            let mut time_by_sub: BTreeMap<&str, Duration> = BTreeMap::new();
            for ((_, sub), (n, d)) in stats.iter() {
                by_sub.entry(sub).or_default().0 += n;
                *time_by_sub.entry(sub).or_default() += *d;
            }
            for (sub, (_, t)) in by_sub.iter_mut() {
                *t = ms(time_by_sub[sub]);
            }
            println!(
                "periodo {label} · vuelta {run}: total {} | repos {} commits {} ramas {} | \
                 procesos git {procs} ({:.1}/repo) | git (suma) {} | SQL {}",
                ms(total),
                o.repos,
                o.commits,
                o.active_branches + o.merged_branches + o.abandoned_branches,
                procs as f64 / repos.max(1) as f64,
                ms(git_time),
                ms(*reader.spent.lock().unwrap()),
            );
            if run == 0 {
                println!("  por subcomando (todos los repos): {by_sub:?}");
            }
        }
    }
    Ok(())
}
