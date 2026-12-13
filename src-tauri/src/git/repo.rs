//! Lectura de un repo con `GitCli`: rama por defecto, ramas locales y commits del periodo.

use super::cli::{GitCli, GitError};
use crate::queries::Filter;
use std::collections::HashSet;
use std::path::Path;

const SEP: char = '\x1f';
pub(super) const IS_REPO: &[&str] = &["rev-parse", "--is-inside-work-tree"];
pub(super) const EMAIL: &[&str] = &["config", "user.email"];
pub(super) const ORIGIN_HEAD: &[&str] = &[
    "symbolic-ref",
    "--quiet",
    "--short",
    "refs/remotes/origin/HEAD",
];
pub(super) const REFS: &[&str] = &[
    "for-each-ref",
    "--format=%(refname:short)%1f%(committerdate:unix)",
    "refs/heads",
];
pub(super) const CURRENT: &[&str] = &["rev-parse", "--abbrev-ref", "HEAD"];
const LOG: &[&str] = &[
    "log",
    "--branches",
    "--no-merges",
    "--format=%H%x1f%ct%x1f%P%x1f%ae%x1f%s",
];

#[derive(Debug, Clone, PartialEq)]
pub(super) struct LocalBranch {
    pub name: String,
    /// Fecha de commit de la punta, epoch ms.
    pub tip_ts: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Commit {
    pub hash: String,
    /// Fecha de commit, epoch ms.
    pub ts: i64,
    pub first_parent: Option<String>,
    pub email: String,
    pub subject: String,
    pub branch: Option<String>,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Repo {
    pub default_branch: Option<String>,
    pub branches: Vec<LocalBranch>,
    /// Commits del usuario en el periodo, sin duplicados.
    pub commits: Vec<Commit>,
}

/// Datos de git del repo; `None` si `root` no es un árbol de trabajo de git.
pub(super) fn read(
    git: &dyn GitCli,
    root: &Path,
    filter: &Filter,
) -> Result<Option<Repo>, GitError> {
    match git.run(root, IS_REPO) {
        Ok(out) if out.trim() == "true" => {}
        Ok(_) | Err(GitError::Failed(_)) => return Ok(None),
        Err(e) => return Err(e),
    }
    let email = optional(git.run(root, EMAIL))?.map(|e| e.to_lowercase());
    let origin_head = optional(git.run(root, ORIGIN_HEAD))?;
    let branches = parse_refs(&git.run(root, REFS)?);
    let default_branch = default_branch(origin_head.as_deref(), &branches, || {
        let current = git.run(root, CURRENT)?;
        Ok(Some(current.trim().to_string()).filter(|c| c != "HEAD"))
    })?;
    let log = git.run(
        root,
        &log_args(filter)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    )?;
    let commits = own_commits(parse_log(&log), email.as_deref(), filter);
    Ok(Some(Repo {
        default_branch,
        branches,
        commits,
    }))
}

/// Salida de un paso cuyo fallo sin mensaje significa «no hay valor» (git sale con 1 y stderr
/// vacío): `config` sin `user.email`, `symbolic-ref --quiet` sin `origin/HEAD`.
fn optional(result: Result<String, GitError>) -> Result<Option<String>, GitError> {
    match result {
        Ok(out) => Ok(Some(out.trim().to_string()).filter(|v| !v.is_empty())),
        Err(GitError::Failed(msg)) if msg.is_empty() => Ok(None),
        Err(e) => Err(e),
    }
}

/// Rama de `origin/HEAD` si existe en local; si no, `main` o `master`; si no, la actual.
fn default_branch(
    origin_head: Option<&str>,
    branches: &[LocalBranch],
    current: impl FnOnce() -> Result<Option<String>, GitError>,
) -> Result<Option<String>, GitError> {
    let exists = |name: &&str| branches.iter().any(|b| b.name == *name);
    match origin_head
        .and_then(|h| h.strip_prefix("origin/"))
        .into_iter()
        .chain(["main", "master"])
        .find(exists)
    {
        Some(name) => Ok(Some(name.to_string())),
        None => current(),
    }
}

/// `git log` de las ramas locales, acotado por el periodo (en segundos; los extremos exactos
/// se filtran después en ms).
pub(super) fn log_args(filter: &Filter) -> Vec<String> {
    let mut args: Vec<String> = LOG.iter().map(|a| a.to_string()).collect();
    if let Some(from) = filter.from {
        args.push(format!("--since=@{}", from / 1000));
    }
    if let Some(to) = filter.to {
        args.push(format!("--until=@{}", to / 1000));
    }
    args
}

/// Commits del periodo exacto del autor `email` (todos si no hay email), sin duplicados.
fn own_commits(commits: Vec<Commit>, email: Option<&str>, filter: &Filter) -> Vec<Commit> {
    let mut seen = HashSet::new();
    commits
        .into_iter()
        .filter(|c| email.is_none_or(|e| c.email.to_lowercase() == e))
        .filter(|c| filter.from.is_none_or(|from| c.ts >= from))
        .filter(|c| filter.to.is_none_or(|to| c.ts < to))
        .filter(|c| seen.insert(c.hash.clone()))
        .collect()
}

fn secs_to_ms(secs: &str) -> Option<i64> {
    secs.trim().parse::<i64>().ok().map(|s| s * 1000)
}

/// Líneas `nombre\x1ffecha` de `for-each-ref`; se descartan las mal formadas.
fn parse_refs(out: &str) -> Vec<LocalBranch> {
    out.lines()
        .filter_map(|line| {
            let (name, ts) = line.split_once(SEP)?;
            Some(LocalBranch {
                name: name.to_string(),
                tip_ts: secs_to_ms(ts)?,
            })
        })
        .collect()
}

/// Líneas `hash\x1ffecha\x1fpadres\x1femail\x1fasunto` de `log`; una línea con otro número de
/// campos (un asunto con el separador) se descarta.
fn parse_log(out: &str) -> Vec<Commit> {
    out.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(SEP).collect();
            let [hash, ts, parents, email, subject] = fields[..] else {
                return None;
            };
            Some(Commit {
                hash: hash.to_string(),
                ts: secs_to_ms(ts)?,
                first_parent: parents.split_whitespace().next().map(str::to_string),
                email: email.to_string(),
                subject: subject.to_string(),
                branch: None,
            })
        })
        .collect()
}

#[cfg(test)]
pub(super) mod fake {
    use super::*;
    use crate::git::cli::FakeGit;

    pub(in crate::git) fn strs(args: &[String]) -> Vec<&str> {
        args.iter().map(String::as_str).collect()
    }

    /// Repo legible sin `user.email`, sin `origin`, sin ramas, en HEAD separado y sin commits.
    pub(in crate::git) fn readable(git: FakeGit, root: &str) -> FakeGit {
        git.with(root, IS_REPO, Ok("true\n".into()))
            .with(root, EMAIL, Err(GitError::Failed(String::new())))
            .with(root, ORIGIN_HEAD, Err(GitError::Failed(String::new())))
            .with(root, REFS, Ok(String::new()))
            .with(root, CURRENT, Ok("HEAD\n".into()))
            .with(
                root,
                &strs(&log_args(&Filter::default())),
                Ok(String::new()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{readable, strs};
    use super::*;
    use crate::git::cli::FakeGit;

    const R: &str = "/r";

    fn read_ok(git: &FakeGit, filter: &Filter) -> Repo {
        read(git, Path::new(R), filter).unwrap().unwrap()
    }

    fn log_line(hash: &str, secs: i64, parents: &str, email: &str, subject: &str) -> String {
        format!("{hash}\x1f{secs}\x1f{parents}\x1f{email}\x1f{subject}\n")
    }

    fn with_log(git: FakeGit, out: &str) -> FakeGit {
        git.with(R, &strs(&log_args(&Filter::default())), Ok(out.into()))
    }

    #[test]
    fn parse_refs_lee_nombre_y_fecha_y_salta_lineas_vacias_o_mal_formadas() {
        let out = "main\x1f1700000000\n\nfeat/a\x1f1700000100\nroto\nmal\x1fx\n";
        assert_eq!(
            parse_refs(out),
            vec![
                LocalBranch {
                    name: "main".into(),
                    tip_ts: 1_700_000_000_000
                },
                LocalBranch {
                    name: "feat/a".into(),
                    tip_ts: 1_700_000_100_000
                },
            ]
        );
    }

    #[test]
    fn parse_log_lee_los_campos_y_el_primer_padre() {
        let out = [
            log_line("aaa", 10, "", "yo@x.com", "raiz"),
            String::new(),
            log_line("bbb", 20, "p1 p2", "yo@x.com", "fusion: a y b"),
            "ccc\x1f30\x1f\x1fyo@x.com\x1fasunto\x1fcon separador\n".into(),
        ]
        .concat();
        assert_eq!(
            parse_log(&out),
            vec![
                Commit {
                    hash: "aaa".into(),
                    ts: 10_000,
                    first_parent: None,
                    email: "yo@x.com".into(),
                    subject: "raiz".into(),
                    branch: None,
                },
                Commit {
                    hash: "bbb".into(),
                    ts: 20_000,
                    first_parent: Some("p1".into()),
                    email: "yo@x.com".into(),
                    subject: "fusion: a y b".into(),
                    branch: None,
                },
            ]
        );
    }

    fn with_refs(git: FakeGit, names: &[&str]) -> FakeGit {
        let out: String = names.iter().map(|n| format!("{n}\x1f1\n")).collect();
        git.with(R, REFS, Ok(out))
    }

    #[test]
    fn la_rama_por_defecto_es_la_de_origin_head_si_existe_en_local() {
        let git = with_refs(readable(FakeGit::default(), R), &["dev", "main", "trunk"]).with(
            R,
            ORIGIN_HEAD,
            Ok("origin/trunk\n".into()),
        );
        assert_eq!(
            read_ok(&git, &Filter::default()).default_branch.as_deref(),
            Some("trunk")
        );
        assert!(!git.calls().iter().any(|(_, a)| a == &strs_owned(CURRENT)));
    }

    fn strs_owned(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn si_origin_head_no_existe_en_local_cae_a_main_y_despues_a_master() {
        let git = with_refs(readable(FakeGit::default(), R), &["main", "master"]).with(
            R,
            ORIGIN_HEAD,
            Ok("origin/trunk\n".into()),
        );
        assert_eq!(
            read_ok(&git, &Filter::default()).default_branch.as_deref(),
            Some("main")
        );
        let git = with_refs(readable(FakeGit::default(), R), &["feat/x", "master"]);
        assert_eq!(
            read_ok(&git, &Filter::default()).default_branch.as_deref(),
            Some("master")
        );
    }

    #[test]
    fn sin_candidatos_la_rama_por_defecto_es_la_actual() {
        let git = with_refs(readable(FakeGit::default(), R), &["dev"]).with(
            R,
            CURRENT,
            Ok("dev\n".into()),
        );
        assert_eq!(
            read_ok(&git, &Filter::default()).default_branch.as_deref(),
            Some("dev")
        );
    }

    #[test]
    fn en_head_separado_sin_candidatos_no_hay_rama_por_defecto() {
        let git = with_refs(readable(FakeGit::default(), R), &["dev"]);
        let repo = read_ok(&git, &Filter::default());
        assert_eq!(repo.default_branch, None);
        assert_eq!(repo.branches.len(), 1);
    }

    #[test]
    fn el_log_acota_el_periodo_en_segundos() {
        let filter = Filter {
            from: Some(1_000_500),
            to: Some(2_000_000),
            ..Filter::default()
        };
        let args = log_args(&filter);
        assert_eq!(
            &args[args.len() - 2..],
            ["--since=@1000".to_string(), "--until=@2000".to_string()]
        );
        assert!(!log_args(&Filter::default())
            .iter()
            .any(|a| a.starts_with("--since") || a.starts_with("--until")));
    }

    #[test]
    fn los_commits_fuera_del_periodo_exacto_se_descartan() {
        let filter = Filter {
            from: Some(1_000_000),
            to: Some(2_000_000),
            ..Filter::default()
        };
        let out = [
            log_line("antes", 999, "", "a@x", "s"),
            log_line("inicio", 1000, "", "a@x", "s"),
            log_line("ultimo", 1999, "", "a@x", "s"),
            log_line("fin", 2000, "", "a@x", "s"),
        ]
        .concat();
        let git = readable(FakeGit::default(), R).with(R, &strs(&log_args(&filter)), Ok(out));
        let hashes: Vec<String> = read_ok(&git, &filter)
            .commits
            .into_iter()
            .map(|c| c.hash)
            .collect();
        assert_eq!(hashes, ["inicio", "ultimo"]);
    }

    #[test]
    fn solo_cuentan_los_commits_del_email_configurado_sin_distinguir_mayusculas() {
        let out = [
            log_line("mio", 10, "", "Yo@X.com", "s"),
            log_line("ajeno", 20, "", "otro@x.com", "s"),
        ]
        .concat();
        let git =
            with_log(readable(FakeGit::default(), R), &out).with(R, EMAIL, Ok("yo@x.com\n".into()));
        let repo = read_ok(&git, &Filter::default());
        assert_eq!(repo.commits.len(), 1);
        assert_eq!(repo.commits[0].hash, "mio");
        assert_eq!(repo.commits[0].ts, 10_000);
    }

    #[test]
    fn sin_user_email_cuentan_todos_los_autores_y_sin_duplicados() {
        let out = [
            log_line("a", 10, "", "uno@x.com", "s"),
            log_line("b", 20, "", "dos@x.com", "s"),
            log_line("a", 10, "", "uno@x.com", "s"),
        ]
        .concat();
        let git = with_log(readable(FakeGit::default(), R), &out);
        assert_eq!(read_ok(&git, &Filter::default()).commits.len(), 2);
    }

    #[test]
    fn un_fallo_con_mensaje_en_un_paso_corta_la_lectura() {
        let git = readable(FakeGit::default(), R).with(
            R,
            EMAIL,
            Err(GitError::Failed("fatal: bad config".into())),
        );
        assert_eq!(
            read(&git, Path::new(R), &Filter::default()),
            Err(GitError::Failed("fatal: bad config".into()))
        );
    }
}
