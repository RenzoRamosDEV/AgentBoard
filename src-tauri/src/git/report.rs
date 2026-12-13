//! Cálculo en memoria del resumen a partir de los repos leídos y de las llamadas de sus sesiones.

use super::repo::{newest_first, Repo, LATEST};
use super::{BranchStatus, GitBranchRow, GitCommitRow, GitDay};
use crate::tz;
use chrono_tz::Tz;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Un repo leído con éxito.
pub(super) struct ReadRepo {
    pub root: String,
    /// Carpetas `repo_root` de los proyectos que son este repo (la primera es `root`).
    pub folders: Vec<String>,
    pub project: String,
    pub repo: Repo,
}

/// Una llamada del periodo de una sesión de un repo leído.
pub(super) struct Call {
    pub root: String,
    pub branch: Option<String>,
    pub session: String,
    pub is_subagent: bool,
    pub ts: i64,
    pub cost_usd: f64,
}

/// Filas de las ramas locales no por defecto con commits o llamadas en el periodo, con la fecha
/// de su punta; por coste desc, última actividad desc y nombre.
pub(super) fn branch_rows(
    repos: &[ReadRepo],
    calls: &[Call],
    now: i64,
) -> Vec<(GitBranchRow, i64)> {
    let by_branch = by_branch(calls);
    let mut rows = Vec::new();
    for r in repos {
        let mut commits: HashMap<&str, Vec<i64>> = HashMap::new();
        for c in &r.repo.commits {
            if let Some(branch) = &c.branch {
                commits.entry(branch).or_default().push(c.ts);
            }
        }
        for b in &r.repo.branches {
            if r.repo.default_branch.as_deref() == Some(b.name.as_str()) {
                continue;
            }
            let branch_calls = by_branch.get(&(r.root.as_str(), b.name.as_str()));
            let commit_ts = commits.get(b.name.as_str());
            let call_ts = branch_calls.into_iter().flatten().map(|c| c.ts);
            let all_ts: Vec<i64> = call_ts
                .chain(commit_ts.into_iter().flatten().copied())
                .collect();
            let (Some(&first_ts), Some(&last_ts)) = (all_ts.iter().min(), all_ts.iter().max())
            else {
                continue;
            };
            let calls = branch_calls.map(Vec::as_slice).unwrap_or_default();
            let sessions: HashSet<&str> = calls
                .iter()
                .filter(|c| !c.is_subagent)
                .map(|c| c.session.as_str())
                .collect();
            rows.push((
                GitBranchRow {
                    project_key: r.root.clone(),
                    project: r.project.clone(),
                    branch: b.name.clone(),
                    commits: commit_ts.map_or(0, Vec::len) as i64,
                    cost_usd: total_cost(calls.iter().copied()),
                    sessions: sessions.len() as i64,
                    first_ts,
                    last_ts,
                    status: r.repo.status(b, now),
                },
                b.tip_ts,
            ));
        }
    }
    rows.sort_by(|(a, _), (b, _)| {
        b.cost_usd
            .total_cmp(&a.cost_usd)
            .then(b.last_ts.cmp(&a.last_ts))
            .then_with(|| a.branch.cmp(&b.branch))
    });
    rows
}

pub(super) fn count(rows: &[GitBranchRow], status: BranchStatus) -> i64 {
    rows.iter().filter(|r| r.status == status).count() as i64
}

/// Un punto por día local de `[from, to)` (sin `from`, desde la primera actividad; sin `to`,
/// hasta `now`), con los commits y el coste de cada día.
pub(super) fn daily(
    repos: &[ReadRepo],
    calls: &[Call],
    from: Option<i64>,
    to: Option<i64>,
    tz: &Tz,
    now: i64,
) -> Vec<GitDay> {
    let commit_ts = repos
        .iter()
        .flat_map(|r| r.repo.commits.iter().map(|c| c.ts));
    let first = from.or_else(|| commit_ts.clone().chain(calls.iter().map(|c| c.ts)).min());
    let Some(first) = first else {
        return Vec::new();
    };
    let last = tz::day_start(to.map_or(now, |t| t - 1), tz);
    let mut days = BTreeMap::new();
    let mut day = tz::day_start(first, tz);
    while day <= last {
        days.insert(day, (0, 0.0));
        // 36 h después del inicio siempre cae en el día siguiente, aunque dure 23 o 25 h.
        day = tz::day_start(day + 36 * 3_600_000, tz);
    }
    for ts in commit_ts {
        if let Some(d) = days.get_mut(&tz::day_start(ts, tz)) {
            d.0 += 1;
        }
    }
    for call in calls {
        if let Some(d) = days.get_mut(&tz::day_start(call.ts, tz)) {
            d.1 += call.cost_usd;
        }
    }
    days.into_iter()
        .map(|(ts, (commits, cost_usd))| GitDay {
            ts,
            commits,
            cost_usd,
        })
        .collect()
}

/// Suma de costes desde `+0.0`: `Sum` de `f64` vacía da `-0.0`, que la interfaz pinta «-$0.00».
pub(super) fn total_cost<'a>(calls: impl Iterator<Item = &'a Call>) -> f64 {
    calls.fold(0.0, |acc, c| acc + c.cost_usd)
}

/// `commits / días` con un decimal.
pub(super) fn per_day(commits: i64, days: usize) -> f64 {
    (commits as f64 / days.max(1) as f64 * 10.0).round() / 10.0
}

/// Los últimos commits del periodo con el coste de las llamadas de su rama entre la fecha de su
/// primer padre (excluida) y la suya (incluida).
pub(super) fn latest_commits(repos: &[ReadRepo], calls: &[Call]) -> Vec<GitCommitRow> {
    let by_branch = by_branch(calls);
    let mut all: Vec<_> = repos
        .iter()
        .flat_map(|r| r.repo.commits.iter().map(move |c| (r, c)))
        .collect();
    all.sort_by(|(_, a), (_, b)| newest_first(a, b));
    all.into_iter()
        .take(LATEST)
        .map(|(r, c)| {
            let cost_usd = c
                .branch
                .as_deref()
                .and_then(|b| by_branch.get(&(r.root.as_str(), b)))
                .and_then(|branch_calls| {
                    let after = c
                        .first_parent
                        .as_ref()
                        .and_then(|p| r.repo.commit_ts.get(p));
                    window_cost(branch_calls, after.copied(), c.ts)
                });
            GitCommitRow {
                hash: c.hash.clone(),
                short_hash: c.hash.chars().take(7).collect(),
                subject: c.subject.clone(),
                branch: c.branch.clone(),
                project_key: r.root.clone(),
                project: r.project.clone(),
                ts: c.ts,
                cost_usd,
            }
        })
        .collect()
}

/// Llamadas con rama por `(repo, rama)`, ordenadas por fecha.
fn by_branch(calls: &[Call]) -> HashMap<(&str, &str), Vec<&Call>> {
    let mut index: HashMap<(&str, &str), Vec<&Call>> = HashMap::new();
    for call in calls {
        if let Some(branch) = &call.branch {
            index.entry((&call.root, branch)).or_default().push(call);
        }
    }
    for branch_calls in index.values_mut() {
        branch_calls.sort_by_key(|c| c.ts);
    }
    index
}

/// Suma de las llamadas (ordenadas por fecha) en `(after, until]`; `None` si no hay ninguna.
fn window_cost(calls: &[&Call], after: Option<i64>, until: i64) -> Option<f64> {
    let start = after.map_or(0, |a| calls.partition_point(|c| c.ts <= a));
    let end = calls.partition_point(|c| c.ts <= until);
    let window = calls.get(start..end).filter(|w| !w.is_empty())?;
    Some(total_cost(window.iter().copied()))
}
