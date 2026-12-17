//! Lectura de un repo con `GitCli`: rama por defecto, ramas locales y su estado, y commits del
//! periodo con su rama.

use super::cli::{GitCli, GitError};
use super::BranchStatus;
use crate::queries::Filter;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const SEP: char = '\x1f';
/// Hashes por invocación: acota la línea de órdenes (límite de Windows) y el número de procesos.
pub(super) const BATCH: usize = 200;
const ABANDONED_AFTER_MS: i64 = 30 * 86_400_000;
/// Filas de `commitsLatest`.
pub(super) const LATEST: usize = 15;
pub(super) const IS_REPO: &[&str] = &["rev-parse", "--is-inside-work-tree", "--show-toplevel"];
const ORIGIN_HEAD: &str = "refs/remotes/origin/HEAD";
/// Ramas locales y `origin/HEAD` (con la rama a la que apunta) en un solo proceso.
pub(super) const REFS: &[&str] = &[
    "for-each-ref",
    "--format=%(refname)%1f%(committerdate:unix)%1f%(symref:short)",
    "refs/heads",
    ORIGIN_HEAD,
];
pub(super) const CURRENT: &[&str] = &["rev-parse", "--abbrev-ref", "HEAD"];
pub(super) const NAME_REV: &[&str] = &["name-rev", "--refs=refs/heads/*"];
pub(super) const PARENTS: &[&str] = &["log", "--no-walk=unsorted", "--format=%H%x1f%ct"];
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

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Repo {
    pub default_branch: Option<String>,
    pub branches: Vec<LocalBranch>,
    /// Ramas locales que son ancestro de la rama por defecto (incluida ella).
    pub merged: HashSet<String>,
    /// Commits del usuario en el periodo, sin duplicados.
    pub commits: Vec<Commit>,
    /// Fecha (epoch ms) de los commits leídos de cualquier autor y de los padres que hacen
    /// falta para las ventanas de coste de los últimos commits.
    pub commit_ts: HashMap<String, i64>,
}

/// Carpeta raíz del árbol de trabajo que contiene `root`; `None` si no es un repo git.
pub(super) fn toplevel(git: &dyn GitCli, root: &Path) -> Result<Option<String>, GitError> {
    match git.run(root, IS_REPO) {
        Ok(out) => {
            let mut lines = out.lines().map(str::trim);
            Ok(
                (lines.next() == Some("true"))
                    .then(|| lines.next().unwrap_or_default().to_string()),
            )
        }
        Err(GitError::Failed(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Datos de git del repo de `root`, que debe ser un árbol de trabajo; los commits propios son
/// los de `own` (emails en minúsculas).
pub(super) fn read(
    git: &dyn GitCli,
    root: &Path,
    filter: &Filter,
    own: &HashSet<String>,
) -> Result<Repo, GitError> {
    let Refs {
        branches,
        origin_head,
    } = parse_refs(&git.run(root, REFS)?);
    let default_branch = default_branch(origin_head.as_deref(), &branches, || {
        let current = git.run(root, CURRENT)?;
        Ok(Some(current.trim().to_string()).filter(|c| c != "HEAD"))
    })?;
    let log = git.run(root, &strs(&log_args(filter)))?;
    let listed = parse_log(&log);
    let mut commit_ts: HashMap<String, i64> =
        listed.iter().map(|c| (c.hash.clone(), c.ts)).collect();
    let mut commits = own_commits(listed, own, filter);
    attribute(git, root, &mut commits)?;
    read_parent_dates(git, root, &commits, &mut commit_ts)?;
    let merged = match &default_branch {
        Some(default) => git
            .run(root, &strs(&merged_args(default)))?
            .lines()
            .map(str::to_string)
            .collect(),
        None => HashSet::new(),
    };
    Ok(Repo {
        default_branch,
        branches,
        merged,
        commits,
        commit_ts,
    })
}

/// Orden de `commitsLatest`: el más reciente primero y, en empate, por hash.
pub(super) fn newest_first(a: &Commit, b: &Commit) -> Ordering {
    b.ts.cmp(&a.ts).then_with(|| a.hash.cmp(&b.hash))
}

/// Fechas de los primeros padres desconocidos de los commits con rama: sirven para la ventana de
/// coste de cualquier subperiodo de lo leído. Los padres ya listados por `log` no se piden, así
/// que solo faltan los del borde de la ventana.
fn read_parent_dates(
    git: &dyn GitCli,
    root: &Path,
    commits: &[Commit],
    known: &mut HashMap<String, i64>,
) -> Result<(), GitError> {
    let mut missing: Vec<&str> = Vec::new();
    let mut seen = HashSet::new();
    for parent in commits
        .iter()
        .filter(|c| c.branch.is_some())
        .filter_map(|c| c.first_parent.as_deref())
    {
        if !known.contains_key(parent) && seen.insert(parent) {
            missing.push(parent);
        }
    }
    for chunk in missing.chunks(BATCH) {
        let mut args = PARENTS.to_vec();
        args.extend(chunk);
        for line in git.run(root, &args)?.lines() {
            if let Some((hash, ts)) = line
                .split_once(SEP)
                .and_then(|(h, s)| Some((h, secs_to_ms(s)?)))
            {
                known.insert(hash.to_string(), ts);
            }
        }
    }
    Ok(())
}

/// Margen con el que se lee un repo para la caché: cubre también los periodos predefinidos más
/// largos (de 30 a 90 días) sin volver a lanzar git.
const WIDEN_MS: i64 = 75 * 86_400_000;

/// Filtro con el que se lee un repo para la caché: desde antes que `filter` y sin fin; el periodo
/// exacto se aplica después, en memoria, con `Repo::within`.
pub(super) fn widened(filter: &Filter) -> Filter {
    Filter {
        from: filter.from.map(|from| from.saturating_sub(WIDEN_MS)),
        to: None,
        ..filter.clone()
    }
}

impl Repo {
    /// Los mismos datos con solo los commits del periodo exacto de `filter`.
    pub(super) fn within(mut self, filter: &Filter) -> Self {
        self.commits.retain(|c| in_period(c.ts, filter));
        self
    }

    /// Fusionada si es ancestro de la rama por defecto; si no, abandonada si su punta tiene más
    /// de 30 días.
    pub(super) fn status(&self, branch: &LocalBranch, now: i64) -> BranchStatus {
        if self.merged.contains(&branch.name) {
            BranchStatus::Merged
        } else if branch.tip_ts < now - ABANDONED_AFTER_MS {
            BranchStatus::Abandoned
        } else {
            BranchStatus::Active
        }
    }
}

pub(super) fn strs(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

pub(super) fn merged_args(default: &str) -> Vec<String> {
    [
        "for-each-ref",
        "--merged",
        default,
        "--format=%(refname:short)",
        "refs/heads",
    ]
    .map(String::from)
    .to_vec()
}

/// Rama de cada commit según `name-rev` sobre las ramas locales, por lotes.
fn attribute(git: &dyn GitCli, root: &Path, commits: &mut [Commit]) -> Result<(), GitError> {
    for chunk in commits.chunks_mut(BATCH) {
        let mut args = NAME_REV.to_vec();
        args.extend(chunk.iter().map(|c| c.hash.as_str()));
        let names = parse_name_rev(&git.run(root, &args)?);
        for commit in chunk {
            commit.branch = names.get(&commit.hash).cloned().flatten();
        }
    }
    Ok(())
}

/// Líneas `hash nombre` de `name-rev` (el formato con hash evita desalinear la salida si git
/// salta algún objeto).
fn parse_name_rev(out: &str) -> HashMap<String, Option<String>> {
    out.lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(hash, name)| (hash.to_string(), branch_of(name)))
        .collect()
}

/// `feat/a~1^2` → `feat/a`; `undefined` → sin rama.
fn branch_of(name: &str) -> Option<String> {
    let name = name.trim();
    let base = name.split(['~', '^']).next().unwrap_or_default();
    (!base.is_empty() && name != "undefined").then(|| base.to_string())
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

/// `from` incluido, `to` excluido, como en `Filter`.
fn in_period(ts: i64, filter: &Filter) -> bool {
    filter.from.is_none_or(|from| ts >= from) && filter.to.is_none_or(|to| ts < to)
}

/// Commits del periodo exacto de los autores `own`, sin duplicados.
fn own_commits(commits: Vec<Commit>, own: &HashSet<String>, filter: &Filter) -> Vec<Commit> {
    let mut seen = HashSet::new();
    commits
        .into_iter()
        .filter(|c| own.contains(&c.email.to_lowercase()))
        .filter(|c| in_period(c.ts, filter))
        .filter(|c| seen.insert(c.hash.clone()))
        .collect()
}

fn secs_to_ms(secs: &str) -> Option<i64> {
    secs.trim().parse::<i64>().ok().map(|s| s * 1000)
}

#[derive(Debug, PartialEq)]
struct Refs {
    branches: Vec<LocalBranch>,
    /// Rama remota a la que apunta `origin/HEAD` (p. ej. `origin/main`).
    origin_head: Option<String>,
}

/// Líneas `ref\x1ffecha\x1fdestino` de `for-each-ref`; se descartan las mal formadas.
fn parse_refs(out: &str) -> Refs {
    let mut refs = Refs {
        branches: Vec::new(),
        origin_head: None,
    };
    for line in out.lines() {
        let mut fields = line.split(SEP);
        let (Some(name), Some(ts), Some(target)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if name == ORIGIN_HEAD {
            refs.origin_head = Some(target.to_string()).filter(|t| !t.is_empty());
        } else if let (Some(branch), Some(tip_ts)) =
            (name.strip_prefix("refs/heads/"), secs_to_ms(ts))
        {
            refs.branches.push(LocalBranch {
                name: branch.to_string(),
                tip_ts,
            });
        }
    }
    refs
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

    pub(in crate::git) use super::strs;

    /// Salida de `REFS`: ramas locales `(nombre, segundos)` y, si se da, `origin/HEAD` apuntando
    /// a `origin_head` (p. ej. `origin/main`).
    pub(in crate::git) fn refs_out(branches: &[(&str, i64)], origin_head: Option<&str>) -> String {
        let mut out: String = branches
            .iter()
            .map(|(name, secs)| format!("refs/heads/{name}\x1f{secs}\x1f\n"))
            .collect();
        if let Some(head) = origin_head {
            out.push_str(&format!("refs/remotes/origin/HEAD\x1f1\x1f{head}\n"));
        }
        out
    }

    /// Repo legible sin `origin`, sin ramas, en HEAD separado, sin commits y sin nombres de
    /// `name-rev` ni ramas fusionadas.
    pub(in crate::git) fn readable(git: FakeGit, root: &str) -> FakeGit {
        git.with(root, IS_REPO, Ok(format!("true\n{root}\n")))
            .with(root, REFS, Ok(String::new()))
            .with(root, CURRENT, Ok("HEAD\n".into()))
            .with_prefix(root, NAME_REV, Ok(String::new()))
            .with_prefix(root, &["for-each-ref", "--merged"], Ok(String::new()))
            .with(
                root,
                &strs(&log_args(&Filter::default())),
                Ok(String::new()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{readable, refs_out, strs};
    use super::*;
    use crate::git::cli::FakeGit;

    const R: &str = "/r";

    /// Emails propios con los que se leen los repos de prueba.
    fn own(emails: &[&str]) -> HashSet<String> {
        emails.iter().map(|e| e.to_string()).collect()
    }

    fn read_ok(git: &FakeGit, filter: &Filter) -> Repo {
        read(git, Path::new(R), filter, &own(&["a@x", "yo@x.com"])).unwrap()
    }

    fn log_line(hash: &str, secs: i64, parents: &str, email: &str, subject: &str) -> String {
        format!("{hash}\x1f{secs}\x1f{parents}\x1f{email}\x1f{subject}\n")
    }

    fn with_log(git: FakeGit, out: &str) -> FakeGit {
        git.with(R, &strs(&log_args(&Filter::default())), Ok(out.into()))
    }

    #[test]
    fn parse_refs_lee_ramas_locales_y_origin_head_y_salta_lineas_mal_formadas() {
        let out = "refs/heads/main\x1f1700000000\x1f\n\n\
                   refs/heads/feat/a\x1f1700000100\x1f\n\
                   refs/remotes/origin/HEAD\x1f1700000000\x1forigin/main\n\
                   refs/heads/roto\n\
                   refs/heads/mal\x1fx\x1f\n\
                   refs/tags/v1\x1f1700000000\x1f\n";
        assert_eq!(
            parse_refs(out),
            Refs {
                branches: vec![
                    LocalBranch {
                        name: "main".into(),
                        tip_ts: 1_700_000_000_000
                    },
                    LocalBranch {
                        name: "feat/a".into(),
                        tip_ts: 1_700_000_100_000
                    },
                ],
                origin_head: Some("origin/main".into()),
            }
        );
    }

    #[test]
    fn un_origin_head_que_no_es_simbolico_no_cuenta() {
        let out = "refs/remotes/origin/HEAD\x1f1700000000\x1f\n";
        assert_eq!(parse_refs(out).origin_head, None);
    }

    #[test]
    fn una_rama_local_llamada_origin_head_es_una_rama_mas() {
        let out = "refs/heads/origin/HEAD\x1f1700000000\x1f\n";
        let refs = parse_refs(out);
        assert_eq!(refs.branches[0].name, "origin/HEAD");
        assert_eq!(refs.origin_head, None);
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
        with_origin_refs(git, names, None)
    }

    fn with_origin_refs(git: FakeGit, names: &[&str], origin_head: Option<&str>) -> FakeGit {
        let branches: Vec<(&str, i64)> = names.iter().map(|n| (*n, 1)).collect();
        git.with(R, REFS, Ok(refs_out(&branches, origin_head)))
    }

    #[test]
    fn la_rama_por_defecto_es_la_de_origin_head_si_existe_en_local() {
        let git = with_origin_refs(
            readable(FakeGit::default(), R),
            &["dev", "main", "trunk"],
            Some("origin/trunk"),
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
        let git = with_origin_refs(
            readable(FakeGit::default(), R),
            &["main", "master"],
            Some("origin/trunk"),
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
    fn solo_cuentan_los_commits_de_los_emails_propios_sin_distinguir_mayusculas() {
        let out = [
            log_line("mio", 10, "", "Yo@X.com", "s"),
            log_line(
                "noreply",
                15,
                "",
                "583231+octocat@users.noreply.github.com",
                "s",
            ),
            log_line("ajeno", 20, "", "otro@x.com", "s"),
        ]
        .concat();
        let git = with_log(readable(FakeGit::default(), R), &out);
        let emails = own(&["yo@x.com", "583231+octocat@users.noreply.github.com"]);
        let repo = read(&git, Path::new(R), &Filter::default(), &emails).unwrap();
        let hashes: Vec<&str> = repo.commits.iter().map(|c| c.hash.as_str()).collect();
        assert_eq!(hashes, ["mio", "noreply"]);
        assert_eq!(repo.commits[0].ts, 10_000);
    }

    #[test]
    fn el_user_email_del_repo_no_se_consulta_ni_decide() {
        let out = log_line("trabajo", 10, "", "trabajo@empresa.com", "s");
        let git = with_log(readable(FakeGit::default(), R), &out).with(
            R,
            &["config", "user.email"],
            Ok("trabajo@empresa.com\n".into()),
        );
        let repo = read(&git, Path::new(R), &Filter::default(), &own(&["yo@x.com"])).unwrap();
        assert!(repo.commits.is_empty());
        assert!(git
            .calls()
            .iter()
            .all(|(_, args)| args[..] != ["config", "user.email"]));
    }

    #[test]
    fn los_commits_repetidos_cuentan_una_vez() {
        let out = [
            log_line("a", 10, "", "uno@x.com", "s"),
            log_line("b", 20, "", "dos@x.com", "s"),
            log_line("a", 10, "", "uno@x.com", "s"),
        ]
        .concat();
        let git = with_log(readable(FakeGit::default(), R), &out);
        let repo = read(
            &git,
            Path::new(R),
            &Filter::default(),
            &own(&["uno@x.com", "dos@x.com"]),
        )
        .unwrap();
        assert_eq!(repo.commits.len(), 2);
    }

    #[test]
    fn un_fallo_con_mensaje_en_un_paso_corta_la_lectura() {
        let git = readable(FakeGit::default(), R).with(
            R,
            REFS,
            Err(GitError::Failed("fatal: bad config".into())),
        );
        assert_eq!(
            read(&git, Path::new(R), &Filter::default(), &own(&["yo@x.com"])),
            Err(GitError::Failed("fatal: bad config".into()))
        );
    }

    fn hashes(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("{i:040x}")).collect()
    }

    /// Repo con `n` commits del periodo y `name-rev` configurado por lotes de `BATCH`.
    fn with_commits(n: usize) -> FakeGit {
        let all = hashes(n);
        let log: String = all
            .iter()
            .map(|h| log_line(h, 10, "", "a@x", "s"))
            .collect();
        let mut git = with_log(readable(FakeGit::default(), R), &log);
        for chunk in all.chunks(BATCH) {
            let mut args = strs_owned(NAME_REV);
            args.extend(chunk.iter().cloned());
            let out: String = chunk.iter().map(|h| format!("{h} feat/a\n")).collect();
            git = git.with(R, &strs(&args), Ok(out));
        }
        git
    }

    fn name_rev_calls(git: &FakeGit) -> usize {
        git.calls()
            .iter()
            .filter(|(_, a)| a[0] == "name-rev")
            .count()
    }

    #[test]
    fn branch_of_quita_los_sufijos_de_ancestro() {
        for (name, branch) in [
            ("feat/a~1", Some("feat/a")),
            ("feat/a^2", Some("feat/a")),
            ("feat/a~3^2~1", Some("feat/a")),
            ("feat/a", Some("feat/a")),
            ("undefined", None),
            ("", None),
        ] {
            assert_eq!(branch_of(name).as_deref(), branch, "{name}");
        }
    }

    #[test]
    fn cada_commit_toma_la_rama_que_le_asigna_name_rev() {
        let log = [
            log_line("c1", 10, "", "a@x", "s"),
            log_line("c2", 20, "c1", "a@x", "s"),
            log_line("c3", 30, "", "a@x", "s"),
        ]
        .concat();
        let mut args = strs_owned(NAME_REV);
        args.extend(["c1", "c2", "c3"].map(String::from));
        let git = with_log(readable(FakeGit::default(), R), &log).with(
            R,
            &strs(&args),
            Ok("c1 feat/a~1\nc2 feat/a\nc3 undefined\n".into()),
        );
        let branches: Vec<Option<String>> = read_ok(&git, &Filter::default())
            .commits
            .into_iter()
            .map(|c| c.branch)
            .collect();
        assert_eq!(
            branches,
            [Some("feat/a".to_string()), Some("feat/a".to_string()), None]
        );
    }

    #[test]
    fn name_rev_se_invoca_en_lotes_de_200() {
        for (n, calls) in [(0, 0), (199, 1), (200, 1), (201, 2)] {
            let git = with_commits(n);
            let repo = read_ok(&git, &Filter::default());
            assert_eq!(name_rev_calls(&git), calls, "{n}");
            assert!(repo
                .commits
                .iter()
                .all(|c| c.branch.as_deref() == Some("feat/a")));
        }
    }

    const DAY: i64 = 86_400_000;
    const NOW: i64 = 1_797_076_800_000; // 12 dic 2026 12:00 UTC

    fn branch(name: &str, tip_ts: i64) -> LocalBranch {
        LocalBranch {
            name: name.into(),
            tip_ts,
        }
    }

    #[test]
    fn las_ramas_fusionadas_salen_de_una_sola_invocacion_sobre_la_rama_por_defecto() {
        let git = with_refs(
            readable(FakeGit::default(), R),
            &["main", "fix/auth", "spike/old"],
        )
        .with(
            R,
            &merged_args("main")
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            Ok("main\nfix/auth\n".into()),
        );
        let repo = read_ok(&git, &Filter::default());
        assert_eq!(
            repo.merged,
            ["main", "fix/auth"].map(String::from).into_iter().collect()
        );
        let merged_calls = git
            .calls()
            .iter()
            .filter(|(_, a)| a.contains(&"--merged".to_string()))
            .count();
        assert_eq!(merged_calls, 1);
    }

    #[test]
    fn sin_rama_por_defecto_no_se_piden_ramas_fusionadas() {
        let git = with_refs(readable(FakeGit::default(), R), &["dev"]);
        let repo = read_ok(&git, &Filter::default());
        assert!(repo.merged.is_empty());
        assert!(!git
            .calls()
            .iter()
            .any(|(_, a)| a.contains(&"--merged".to_string())));
    }

    #[test]
    fn estado_de_rama_con_now_fijo() {
        let repo = Repo {
            merged: ["fix/auth".to_string()].into_iter().collect(),
            ..Repo::default()
        };
        let cases = [
            (branch("fix/auth", NOW - 6 * DAY), BranchStatus::Merged),
            (branch("fix/auth", NOW - 90 * DAY), BranchStatus::Merged),
            (
                branch("spike/streaming", NOW - 30 * DAY),
                BranchStatus::Active,
            ),
            (
                branch("spike/old", NOW - 30 * DAY - 60_000),
                BranchStatus::Abandoned,
            ),
            (
                branch("spike/old", NOW - 30 * DAY - 1),
                BranchStatus::Abandoned,
            ),
        ];
        for (b, status) in cases {
            assert_eq!(repo.status(&b, NOW), status, "{b:?}");
        }
    }
}
