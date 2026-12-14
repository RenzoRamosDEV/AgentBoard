//! Coste en IA por rama y por commit de los repos locales: lee los repos de los proyectos con
//! `git` en modo solo lectura (`GitCli`) y relaciona sus commits y ramas con las llamadas de las
//! sesiones.

mod cli;
#[cfg(test)]
mod overview_tests;
mod process;
mod repo;
mod report;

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
/// la fecha de su punta; en una sola consulta y en el orden de `rows`.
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
         JOIN projects p ON p.repo_root = m.folder
         JOIN sessions s ON s.project_id = p.id AND s.git_branch = m.branch
         JOIN call_costs c ON c.session_id = s.id AND c.ts <= m.tip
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

/// Qué es la carpeta de un candidato para git.
enum Lookup {
    NotRepo,
    /// Otra carpeta del repo leído en esa posición.
    Known(usize),
    Read(String, repo::Repo),
}

fn lookup(
    git: &dyn GitCli,
    root: &Path,
    filter: &Filter,
    own: &HashSet<String>,
    known: &HashMap<String, usize>,
) -> Result<Lookup, GitError> {
    let Some(toplevel) = repo::toplevel(git, root)? else {
        return Ok(Lookup::NotRepo);
    };
    if let Some(&i) = known.get(&toplevel) {
        return Ok(Lookup::Known(i));
    }
    Ok(Lookup::Read(toplevel, repo::read(git, root, filter, own)?))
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

/// `overview_within` sin plazo y con la conexión dada (el servidor MCP no tiene otras pantallas
/// esperando lectores).
pub fn overview(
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

/// Resumen de Git del filtro con los commits de `own_emails` (los de la cuenta de GitHub): CLI,
/// reloj y plazo inyectados. Sin emails no se lanza git. El lector se presta solo para leer la
/// base, nunca mientras corre git; los repos que el plazo no deja leer salen en `unread`.
pub fn overview_within<R: Reader + ?Sized>(
    reader: &R,
    git: &dyn GitCli,
    filter: &Filter,
    own_emails: &[String],
    tz: &str,
    now: i64,
    budget: &Budget,
) -> anyhow::Result<GitOverview> {
    if own_emails.is_empty() {
        return Ok(GitOverview::empty());
    }
    let own: HashSet<String> = own_emails.iter().map(|e| e.to_lowercase()).collect();
    let mut repos: Vec<ReadRepo> = Vec::new();
    let mut by_toplevel = HashMap::new();
    let mut skipped = Vec::new();
    let mut pending = reader
        .read(|c| candidates(c, filter))?
        .into_iter()
        .filter(|candidate| Path::new(&candidate.root).is_dir());
    let mut unread = Vec::new();
    for candidate in pending.by_ref() {
        if budget.exhausted() {
            unread.push(candidate.project);
            break;
        }
        let root = Path::new(&candidate.root);
        let reason = match lookup(git, root, filter, &own, &by_toplevel) {
            Ok(Lookup::Read(toplevel, repo)) => {
                let project = folder_name(&toplevel).unwrap_or(candidate.project);
                by_toplevel.insert(toplevel, repos.len());
                repos.push(ReadRepo {
                    folders: vec![candidate.root.clone()],
                    root: candidate.root,
                    project,
                    repo,
                });
                continue;
            }
            Ok(Lookup::Known(i)) => {
                repos[i].folders.push(candidate.root);
                continue;
            }
            Ok(Lookup::NotRepo) => continue,
            Err(GitError::NotInstalled) => {
                return Ok(GitOverview {
                    git_available: false,
                    ..GitOverview::empty()
                })
            }
            Err(GitError::Timeout) => "timeout".to_string(),
            Err(GitError::Failed(reason)) => reason,
        };
        skipped.push(SkippedRepo {
            project: candidate.project,
            reason,
        });
    }
    unread.extend(pending.map(|candidate| candidate.project));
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

/// Repo legible y vacío en `root`, para las pruebas de otros módulos.
#[cfg(test)]
pub(crate) fn readable_fake(root: &str) -> FakeGit {
    repo::fake::readable(FakeGit::default(), root)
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
