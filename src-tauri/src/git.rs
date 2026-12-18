//! Coste en IA por rama y por commit de los repos locales: lee los repos de los proyectos con
//! `git` en modo solo lectura (`GitCli`) y relaciona sus commits y ramas con las llamadas de las
//! sesiones.

mod cache;
mod cli;
#[cfg(test)]
mod overview_tests;
pub mod prewarm;
mod process;
mod repo;
mod report;

pub use cache::RepoCache;
#[cfg(test)]
pub(crate) use cli::FakeGit;
pub use cli::{GitCli, GitError};
pub use process::ProcessGit;

use crate::queries::Filter;
use report::{Call, ReadRepo};
use rusqlite::{params_from_iter, Connection};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BranchStatus {
    Active,
    Merged,
    Abandoned,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBranchRow {
    pub project_key: String,
    pub project: String,
    pub branch: String,
    pub commits: i64,
    pub cost_usd: f64,
    pub sessions: i64,
    pub first_ts: i64,
    pub last_ts: i64,
    pub status: BranchStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitRow {
    pub hash: String,
    pub short_hash: String,
    pub subject: String,
    pub branch: Option<String>,
    pub project_key: String,
    pub project: String,
    pub ts: i64,
    /// `None` = ninguna sesión de IA coincide con el commit.
    pub cost_usd: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitDay {
    pub ts: i64,
    pub commits: i64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedRepo {
    pub project: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitOverview {
    pub git_available: bool,
    pub repos: i64,
    pub commits: i64,
    pub commits_per_day: f64,
    pub active_branches: i64,
    pub merged_branches: i64,
    pub abandoned_branches: i64,
    pub cost_per_commit_usd: Option<f64>,
    pub cost_per_merged_branch_usd: Option<f64>,
    pub daily: Vec<GitDay>,
    pub branches: Vec<GitBranchRow>,
    pub commits_latest: Vec<GitCommitRow>,
    pub skipped: Vec<SkippedRepo>,
    pub unread: Vec<String>,
}

impl GitOverview {
    pub fn empty() -> Self {
        Self {
            git_available: true,
            repos: 0,
            commits: 0,
            commits_per_day: 0.0,
            active_branches: 0,
            merged_branches: 0,
            abandoned_branches: 0,
            cost_per_commit_usd: None,
            cost_per_merged_branch_usd: None,
            daily: Vec::new(),
            branches: Vec::new(),
            commits_latest: Vec::new(),
            skipped: Vec::new(),
            unread: Vec::new(),
        }
    }
}

/// Un repo candidato: su `repo_root` y el nombre del proyecto que lo representa.
struct Candidate {
    root: String,
    project: String,
}

/// Repos con sesiones que cumplen el filtro. Si varios proyectos comparten repo (worktrees), lo
/// representa el de la carpeta raíz o, si no, el más antiguo.
fn candidates(conn: &Connection, filter: &Filter) -> anyhow::Result<Vec<Candidate>> {
    let (w, args) = filter.sql("c.ts");
    let sql = format!(
        "SELECT r.repo_root,
           (SELECT q.name FROM projects q WHERE q.repo_root = r.repo_root
            ORDER BY q.cwd <> q.repo_root, q.id LIMIT 1)
         FROM (SELECT DISTINCT p.repo_root FROM call_costs c
               JOIN sessions s ON s.id = c.session_id
               JOIN projects p ON p.id = s.project_id
               WHERE {w}) r
         ORDER BY r.repo_root"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(args), |r| {
        Ok(Candidate {
            root: r.get(0)?,
            project: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Llamadas del periodo de las sesiones de los repos leídos.
fn period_calls(
    conn: &Connection,
    filter: &Filter,
    repos: &[ReadRepo],
) -> anyhow::Result<Vec<Call>> {
    let canonical: HashMap<&str, &str> = repos
        .iter()
        .flat_map(|r| r.folders.iter().map(|f| (f.as_str(), r.root.as_str())))
        .collect();
    let (w, args) = filter.sql("c.ts");
    let sql = format!(
        "SELECT p.repo_root, s.git_branch, s.id, s.is_subagent, c.ts, c.cost_usd
         FROM call_costs c
         JOIN sessions s ON s.id = c.session_id
         JOIN projects p ON p.id = s.project_id
         WHERE {w}"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(args), |r| {
        Ok(Call {
            root: r.get(0)?,
            branch: r.get(1)?,
            session: r.get(2)?,
            is_subagent: r.get(3)?,
            ts: r.get(4)?,
            cost_usd: r.get(5)?,
        })
    })?;
    let mut calls = Vec::new();
    for call in rows {
        let mut call = call?;
        if let Some(root) = canonical.get(call.root.as_str()) {
            call.root = root.to_string();
            calls.push(call);
        }
    }
    Ok(calls)
}

/// Coste de cada rama fusionada de `rows` con todas sus llamadas, sin límite de periodo, hasta
/// la fecha de su punta; en una sola consulta y en el orden de `rows`. `CROSS JOIN` fija el
/// orden rama → proyecto → sesión → llamadas: con pocas ramas SQLite prefería recorrer las
/// llamadas por fecha una vez por rama.
fn merged_branch_costs(
    conn: &Connection,
    filter: &Filter,
    repos: &[ReadRepo],
    rows: &[(GitBranchRow, i64)],
) -> anyhow::Result<Vec<f64>> {
    let merged: Vec<_> = rows
        .iter()
        .filter(|(row, _)| row.status == BranchStatus::Merged)
        .collect();
    let mut keys = Vec::new();
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    for (i, (row, tip)) in merged.iter().enumerate() {
        let folders = repos
            .iter()
            .find(|r| r.root == row.project_key)
            .map_or(&[][..], |r| r.folders.as_slice());
        for folder in folders {
            keys.push("(?,?,?,?)");
            args.extend([
                (i as i64).into(),
                folder.clone().into(),
                row.branch.clone().into(),
                (*tip).into(),
            ]);
        }
    }
    let mut costs = vec![0.0; merged.len()];
    if keys.is_empty() {
        return Ok(costs);
    }
    let unbounded = Filter {
        from: None,
        to: None,
        ..filter.clone()
    };
    let (w, filter_args) = unbounded.sql("c.ts");
    args.extend(filter_args);
    let sql = format!(
        "WITH m(i, folder, branch, tip) AS (VALUES {})
         SELECT m.i, COALESCE(SUM(c.cost_usd), 0)
         FROM m
         CROSS JOIN projects p ON p.repo_root = m.folder
         CROSS JOIN sessions s ON s.project_id = p.id AND s.git_branch = m.branch
         CROSS JOIN call_costs c ON c.session_id = s.id AND c.ts <= m.tip
         WHERE {w}
         GROUP BY m.i",
        keys.join(",")
    );
    let mut stmt = conn.prepare(&sql)?;
    let sums = stmt.query_map(params_from_iter(args), |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?))
    })?;
    for sum in sums {
        let (i, cost) = sum?;
        costs[i as usize] = cost;
    }
    Ok(costs)
}

/// Resultado de leer la carpeta de un candidato.
enum Outcome {
    Unread,
    NotRepo,
    Read(String, repo::Repo),
    /// Carpeta de un repo que lee otro candidato.
    Known(String),
    Failed(GitError),
}

/// Lo que comparten los hilos que leen los candidatos.
struct Shared<'a> {
    git: &'a dyn GitCli,
    filter: &'a Filter,
    own: &'a HashSet<String>,
    cache: Option<&'a RepoCache>,
    /// Carpetas raíz que ya lee algún candidato.
    claimed: Mutex<HashSet<String>>,
}

impl Shared<'_> {
    fn claim(&self, toplevel: &str) -> bool {
        self.claimed.lock().unwrap().insert(toplevel.to_string())
    }

    fn toplevel(&self, root: &str) -> Result<Option<String>, GitError> {
        if let Some(toplevel) = self.cache.and_then(|c| c.toplevel(root)) {
            return Ok(Some(toplevel));
        }
        let toplevel = repo::toplevel(self.git, Path::new(root))?;
        if let (Some(cache), Some(toplevel)) = (self.cache, &toplevel) {
            cache.remember_toplevel(root, toplevel);
        }
        Ok(toplevel)
    }

    fn read(&self, root: &str) -> Outcome {
        let toplevel = match self.toplevel(root) {
            Ok(Some(toplevel)) => toplevel,
            Ok(None) => return Outcome::NotRepo,
            Err(e) => return Outcome::Failed(e),
        };
        if !self.claim(&toplevel) {
            return Outcome::Known(toplevel);
        }
        let Some(cache) = self.cache else {
            return match repo::read(self.git, Path::new(root), self.filter, self.own) {
                Ok(repo) => Outcome::Read(toplevel, repo),
                Err(e) => self.fail(&toplevel, e),
            };
        };
        // Con caché se lee una ventana más ancha que el periodo, sin fin, y se recorta en
        // memoria: cambiar de periodo no vuelve a lanzar git.
        let key = cache::Key::new(&toplevel, self.own);
        if let Some(repo) = cache.repo(&key, self.filter.from) {
            return Outcome::Read(toplevel, repo.within(self.filter));
        }
        let fingerprint = cache::fingerprint(Path::new(&toplevel));
        let wide = repo::widened(self.filter);
        match repo::read(self.git, Path::new(root), &wide, self.own) {
            Ok(repo) => {
                if let Some(fingerprint) = fingerprint {
                    cache.put(key, wide.from, fingerprint, repo.clone());
                }
                Outcome::Read(toplevel, repo.within(self.filter))
            }
            Err(e) => self.fail(&toplevel, e),
        }
    }

    fn fail(&self, toplevel: &str, e: GitError) -> Outcome {
        // Otra carpeta del mismo repo puede volver a intentarlo, como en serie.
        self.claimed.lock().unwrap().remove(toplevel);
        Outcome::Failed(e)
    }
}

/// Lee los candidatos con `workers` hilos, en el orden de la lista; desde que se agota el plazo
/// o falta git, los que quedan salen sin leer.
fn read_all(
    shared: &Shared,
    candidates: &[Candidate],
    workers: usize,
    budget: &Budget,
) -> Vec<Outcome> {
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let outcomes: Vec<Mutex<Option<Outcome>>> =
        candidates.iter().map(|_| Mutex::new(None)).collect();
    let work = || loop {
        let i = next.fetch_add(1, Ordering::SeqCst);
        let Some(candidate) = candidates.get(i) else {
            break;
        };
        let outcome = if stop.load(Ordering::SeqCst) || budget.exhausted() {
            Outcome::Unread
        } else {
            shared.read(&candidate.root)
        };
        if matches!(outcome, Outcome::Failed(GitError::NotInstalled)) {
            stop.store(true, Ordering::SeqCst);
        }
        *outcomes[i].lock().unwrap() = Some(outcome);
    };
    std::thread::scope(|s| {
        for _ in 1..workers.clamp(1, candidates.len().max(1)) {
            s.spawn(work);
        }
        work();
    });
    outcomes
        .into_iter()
        .map(|o| o.into_inner().unwrap().unwrap_or(Outcome::Unread))
        .collect()
}

/// Repos leídos, omitidos y sin leer, en el orden de los candidatos.
struct Collected {
    repos: Vec<ReadRepo>,
    skipped: Vec<SkippedRepo>,
    unread: Vec<String>,
}

/// Reúne lo leído de cada candidato: un repo leído por varias carpetas se atribuye a la primera
/// de la lista, la lea quien la lea. `None` si falta git.
fn collect(candidates: Vec<Candidate>, mut outcomes: Vec<Outcome>) -> Option<Collected> {
    let mut read = HashMap::new();
    for outcome in &mut outcomes {
        match std::mem::replace(outcome, Outcome::NotRepo) {
            Outcome::Failed(GitError::NotInstalled) => return None,
            Outcome::Read(toplevel, repo) => {
                read.insert(toplevel.clone(), repo);
                *outcome = Outcome::Known(toplevel);
            }
            other => *outcome = other,
        }
    }
    let mut out = Collected {
        repos: Vec::new(),
        skipped: Vec::new(),
        unread: Vec::new(),
    };
    let mut by_toplevel = HashMap::new();
    for (candidate, outcome) in candidates.into_iter().zip(outcomes) {
        let reason = match outcome {
            Outcome::Known(toplevel) => {
                if let Some(&i) = by_toplevel.get(&toplevel) {
                    let known: &mut ReadRepo = &mut out.repos[i];
                    known.folders.push(candidate.root);
                } else if let Some(repo) = read.remove(&toplevel) {
                    let project = folder_name(&toplevel).unwrap_or(candidate.project);
                    by_toplevel.insert(toplevel, out.repos.len());
                    out.repos.push(ReadRepo {
                        folders: vec![candidate.root.clone()],
                        root: candidate.root,
                        project,
                        repo,
                    });
                }
                continue;
            }
            Outcome::Unread => {
                out.unread.push(candidate.project);
                continue;
            }
            Outcome::Failed(GitError::Timeout) => "timeout".to_string(),
            Outcome::Failed(GitError::Failed(reason)) => reason,
            Outcome::NotRepo | Outcome::Read(..) | Outcome::Failed(GitError::NotInstalled) => {
                continue
            }
        };
        out.skipped.push(SkippedRepo {
            project: candidate.project,
            reason,
        });
    }
    Some(out)
}

/// Nombre de la carpeta raíz del repo tal y como lo escribe git (con su grafía), y no el del
/// primer proyecto visto, que puede ser una subcarpeta o una clave de ruta en minúsculas.
fn folder_name(toplevel: &str) -> Option<String> {
    Path::new(toplevel)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

/// Préstamo breve de una conexión de lectura.
pub trait Reader {
    fn read<T>(&self, f: impl FnOnce(&Connection) -> anyhow::Result<T>) -> anyhow::Result<T>;
}

impl Reader for Connection {
    fn read<T>(&self, f: impl FnOnce(&Connection) -> anyhow::Result<T>) -> anyhow::Result<T> {
        f(self)
    }
}

impl Reader for crate::db::ReadPool {
    fn read<T>(&self, f: impl FnOnce(&Connection) -> anyhow::Result<T>) -> anyhow::Result<T> {
        self.with(f)
    }
}

/// Tiempo total del informe: cada proceso de git tiene su propio límite, pero con muchos repos
/// la suma no lo tendría.
pub const REPORT_BUDGET: Duration = Duration::from_secs(20);

/// Plazo del informe sobre un reloj inyectado.
pub struct Budget {
    elapsed: Box<dyn Fn() -> Duration + Send + Sync>,
    limit: Duration,
}

impl Budget {
    pub fn new(elapsed: Box<dyn Fn() -> Duration + Send + Sync>, limit: Duration) -> Self {
        Self { elapsed, limit }
    }

    pub fn starting_now(limit: Duration) -> Self {
        let start = Instant::now();
        Self::new(Box::new(move || start.elapsed()), limit)
    }

    pub fn exhausted(&self) -> bool {
        (self.elapsed)() >= self.limit
    }
}

/// `overview_within` sin plazo para las pruebas que no dependen del reloj.
#[cfg(test)]
pub(crate) fn overview(
    conn: &Connection,
    git: &dyn GitCli,
    filter: &Filter,
    own_emails: &[String],
    tz: &str,
    now: i64,
) -> anyhow::Result<GitOverview> {
    let unlimited = Budget::new(Box::new(|| Duration::ZERO), Duration::MAX);
    overview_within(conn, git, filter, own_emails, tz, now, &unlimited)
}

/// Cómo se leen los repos: plazo total, hilos y caché de repos.
pub struct Options<'a> {
    pub budget: &'a Budget,
    pub workers: usize,
    pub cache: Option<&'a RepoCache>,
}

/// `overview_with` en un solo hilo y sin caché.
pub fn overview_within<R: Reader + ?Sized>(
    reader: &R,
    git: &dyn GitCli,
    filter: &Filter,
    own_emails: &[String],
    tz: &str,
    now: i64,
    budget: &Budget,
) -> anyhow::Result<GitOverview> {
    let options = Options {
        budget,
        workers: 1,
        cache: None,
    };
    overview_with(reader, git, filter, own_emails, tz, now, &options)
}

/// Resumen de Git del filtro con los commits de `own_emails` (los de la cuenta de GitHub): CLI,
/// reloj, plazo, hilos y caché inyectados. Sin emails no se lanza git. El lector se presta solo
/// para leer la base, nunca mientras corre git; los repos que el plazo no deja leer salen en
/// `unread`.
pub fn overview_with<R: Reader + ?Sized>(
    reader: &R,
    git: &dyn GitCli,
    filter: &Filter,
    own_emails: &[String],
    tz: &str,
    now: i64,
    options: &Options,
) -> anyhow::Result<GitOverview> {
    if own_emails.is_empty() {
        return Ok(GitOverview::empty());
    }
    let Some(Collected {
        repos,
        skipped,
        unread,
    }) = read_repos(reader, git, filter, own_emails, options)?
    else {
        return Ok(GitOverview {
            git_available: false,
            ..GitOverview::empty()
        });
    };
    if repos.is_empty() {
        return Ok(GitOverview {
            skipped,
            unread,
            ..GitOverview::empty()
        });
    }
    let (calls, rows, merged_costs) = reader.read(|c| {
        let calls = period_calls(c, filter, &repos)?;
        let rows = report::branch_rows(&repos, &calls, now);
        let costs = merged_branch_costs(c, filter, &repos, &rows)?;
        Ok((calls, rows, costs))
    })?;
    let branches: Vec<GitBranchRow> = rows.into_iter().map(|(row, _)| row).collect();
    let daily = report::daily(
        &repos,
        &calls,
        filter.from,
        filter.to,
        &crate::tz::parse(tz),
        now,
    );
    let commits: i64 = repos.iter().map(|r| r.repo.commits.len() as i64).sum();
    let cost = report::total_cost(calls.iter());
    Ok(GitOverview {
        git_available: true,
        repos: repos.len() as i64,
        commits,
        commits_per_day: report::per_day(commits, daily.len()),
        active_branches: report::count(&branches, BranchStatus::Active),
        merged_branches: report::count(&branches, BranchStatus::Merged),
        abandoned_branches: report::count(&branches, BranchStatus::Abandoned),
        cost_per_commit_usd: (commits > 0).then(|| cost / commits as f64),
        cost_per_merged_branch_usd: (!merged_costs.is_empty())
            .then(|| merged_costs.iter().sum::<f64>() / merged_costs.len() as f64),
        daily,
        branches,
        commits_latest: report::latest_commits(&repos, &calls),
        skipped,
        unread,
    })
}

/// Repos de los candidatos del filtro leídos con git o tomados de la caché; `None` si falta git.
fn read_repos<R: Reader + ?Sized>(
    reader: &R,
    git: &dyn GitCli,
    filter: &Filter,
    own_emails: &[String],
    options: &Options,
) -> anyhow::Result<Option<Collected>> {
    let own: HashSet<String> = own_emails.iter().map(|e| e.to_lowercase()).collect();
    let candidates: Vec<Candidate> = reader
        .read(|c| candidates(c, filter))?
        .into_iter()
        .filter(|candidate| Path::new(&candidate.root).is_dir())
        .collect();
    let shared = Shared {
        git,
        filter,
        own: &own,
        cache: options.cache,
        claimed: Mutex::new(HashSet::new()),
    };
    let outcomes = read_all(&shared, &candidates, options.workers, options.budget);
    Ok(collect(candidates, outcomes))
}

/// Lee los repos del filtro solo para dejarlos en la caché de `options`; sin emails no hace
/// nada y con la caché al día no lanza git.
pub fn prewarm<R: Reader + ?Sized>(
    reader: &R,
    git: &dyn GitCli,
    filter: &Filter,
    own_emails: &[String],
    options: &Options,
) -> anyhow::Result<()> {
    if !own_emails.is_empty() {
        read_repos(reader, git, filter, own_emails, options)?;
    }
    Ok(())
}

/// Carpetas `repo_root` de todos los proyectos conocidos.
pub fn project_roots(conn: &Connection) -> anyhow::Result<std::collections::BTreeSet<String>> {
    let mut stmt = conn.prepare("SELECT DISTINCT repo_root FROM projects")?;
    let roots = stmt.query_map([], |r| r.get(0))?;
    Ok(roots.collect::<Result<_, _>>()?)
}

/// Repo legible y vacío en `root`, para las pruebas de otros módulos.
#[cfg(test)]
pub(crate) fn readable_fake(root: &str) -> FakeGit {
    repo::fake::readable(FakeGit::default(), root)
}

/// `readable_fake` que además responde al `log` de cualquier periodo: con caché se lee una
/// ventana más ancha que la del filtro.
#[cfg(test)]
pub(crate) fn readable_fake_for(root: &str, _filter: &Filter) -> FakeGit {
    readable_fake(root).with_prefix(root, &["log", "--branches"], Ok(String::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_resumen_vacio_respeta_el_contrato() {
        let json = serde_json::to_value(GitOverview::empty()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "gitAvailable": true, "repos": 0, "commits": 0, "commitsPerDay": 0.0,
                "activeBranches": 0, "mergedBranches": 0, "abandonedBranches": 0,
                "costPerCommitUsd": null, "costPerMergedBranchUsd": null,
                "daily": [], "branches": [], "commitsLatest": [], "skipped": [], "unread": []
            })
        );
    }

    #[test]
    fn filas_de_rama_commit_y_dia_con_sus_nombres() {
        let branch = serde_json::to_value(GitBranchRow {
            project_key: "/r".into(),
            project: "r".into(),
            branch: "main".into(),
            commits: 2,
            cost_usd: 1.5,
            sessions: 1,
            first_ts: 10,
            last_ts: 20,
            status: BranchStatus::Merged,
        })
        .unwrap();
        assert_eq!(
            branch,
            serde_json::json!({"projectKey": "/r", "project": "r", "branch": "main", "commits": 2,
                "costUsd": 1.5, "sessions": 1, "firstTs": 10, "lastTs": 20, "status": "merged"})
        );
        let commit = serde_json::to_value(GitCommitRow {
            hash: "abc123".into(),
            short_hash: "abc".into(),
            subject: "fix".into(),
            branch: None,
            project_key: "/r".into(),
            project: "r".into(),
            ts: 5,
            cost_usd: None,
        })
        .unwrap();
        assert_eq!(
            commit,
            serde_json::json!({"hash": "abc123", "shortHash": "abc", "subject": "fix", "branch": null,
                "projectKey": "/r", "project": "r", "ts": 5, "costUsd": null})
        );
        let day = serde_json::to_value(GitDay {
            ts: 1,
            commits: 3,
            cost_usd: 0.5,
        })
        .unwrap();
        assert_eq!(
            day,
            serde_json::json!({"ts": 1, "commits": 3, "costUsd": 0.5})
        );
        let skipped = serde_json::to_value(SkippedRepo {
            project: "r".into(),
            reason: "sin permisos".into(),
        })
        .unwrap();
        assert_eq!(
            skipped,
            serde_json::json!({"project": "r", "reason": "sin permisos"})
        );
        for (s, name) in [
            (BranchStatus::Active, "active"),
            (BranchStatus::Abandoned, "abandoned"),
        ] {
            assert_eq!(serde_json::to_value(s).unwrap(), name);
        }
    }

    #[test]
    fn el_modulo_no_registra_datos_de_git_por_encima_de_debug() {
        let sources = [
            include_str!("git.rs"),
            include_str!("git/cli.rs"),
            include_str!("git/process.rs"),
            include_str!("git/repo.rs"),
            include_str!("git/report.rs"),
        ];
        for level in ["info", "warn", "error"] {
            let call = format!("{level}!(");
            assert!(sources.iter().all(|s| !s.contains(&call)), "{call}");
        }
    }
}
