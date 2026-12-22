//! Cálculo en memoria del resumen a partir de los repos leídos y de las llamadas de sus sesiones.

use super::repo::Repo;
use super::{BranchStatus, GitDay};
use crate::tz;
use chrono_tz::Tz;
use std::collections::{BTreeMap, HashSet};

/// Un repo leído con éxito.
pub(super) struct ReadRepo {
    pub root: String,
    /// Carpetas `repo_root` de los proyectos que son este repo (la primera es `root`).
    pub folders: Vec<String>,
    pub repo: Repo,
}

/// Una llamada del periodo de una sesión de un repo leído.
pub(super) struct Call {
    pub root: String,
    pub ts: i64,
    pub cost_usd: f64,
}

/// Estado de cada rama local no por defecto con commits propios en el periodo.
pub(super) fn branch_statuses(repos: &[ReadRepo], now: i64) -> Vec<BranchStatus> {
    repos
        .iter()
        .flat_map(|r| {
            let with_commits: HashSet<&str> = r
                .repo
                .commits
                .iter()
                .filter_map(|c| c.branch.as_deref())
                .collect();
            r.repo
                .branches
                .iter()
                .filter(move |b| r.repo.default_branch.as_deref() != Some(b.name.as_str()))
                .filter(move |b| with_commits.contains(b.name.as_str()))
                .map(move |b| r.repo.status(b, now))
        })
        .collect()
}

pub(super) fn count(statuses: &[BranchStatus], status: BranchStatus) -> i64 {
    statuses.iter().filter(|s| **s == status).count() as i64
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
