//! Adaptador de `GitCli` sobre el binario `git` del sistema.

use super::cli::{GitCli, GitError};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const READ_ONLY: [&str; 7] = [
    "rev-parse",
    "symbolic-ref",
    "for-each-ref",
    "log",
    "merge-base",
    "name-rev",
    "config",
];
const MAX_STDERR_CHARS: usize = 200;
const POLL: Duration = Duration::from_millis(10);

/// Lanza `git` sin shell, sin consola, sin credenciales y solo con subcomandos de lectura.
pub struct ProcessGit {
    program: String,
    timeout: Duration,
}

impl Default for ProcessGit {
    fn default() -> Self {
        Self::new("git", Duration::from_secs(10))
    }
}

impl ProcessGit {
    pub fn new(program: &str, timeout: Duration) -> Self {
        Self {
            program: program.to_string(),
            timeout,
        }
    }

    fn command(&self, repo: &Path, args: &[&str]) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.arg("-C")
            .arg(repo)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            .env("GIT_OPTIONAL_LOCKS", "0");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd
    }
}

impl GitCli for ProcessGit {
    fn run(&self, repo: &Path, args: &[&str]) -> Result<String, GitError> {
        if !is_read_only(args) {
            return Err(GitError::Failed(format!(
                "subcomando no permitido: {}",
                args.first().copied().unwrap_or_default()
            )));
        }
        run_with_timeout(self.command(repo, args), self.timeout)
    }
}

pub(super) fn is_read_only(args: &[&str]) -> bool {
    args.first().is_some_and(|sub| READ_ONLY.contains(sub))
}

fn trim_stderr(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr)
        .trim()
        .chars()
        .take(MAX_STDERR_CHARS)
        .collect()
}

fn read_all(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = pipe.read_to_end(&mut buf);
        buf
    })
}

/// Las tuberías se leen en hilos aparte para que una salida grande no bloquee al proceso.
fn run_with_timeout(mut cmd: Command, timeout: Duration) -> Result<String, GitError> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => GitError::NotInstalled,
            _ => GitError::Failed(e.to_string()),
        })?;
    let stdout = child.stdout.take().map(read_all);
    let stderr = child.stderr.take().map(read_all);
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(POLL),
            outcome => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match outcome {
                    Err(e) => GitError::Failed(e.to_string()),
                    _ => GitError::Timeout,
                });
            }
        }
    };
    let collect =
        |h: Option<JoinHandle<Vec<u8>>>| h.and_then(|h| h.join().ok()).unwrap_or_default();
    let (out, err) = (collect(stdout), collect(stderr));
    if status.success() {
        Ok(String::from_utf8_lossy(&out).into_owned())
    } else {
        Err(GitError::Failed(trim_stderr(&err)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::time::{Duration, Instant};

    #[test]
    fn trim_stderr_quita_espacios_y_conserva_hasta_200_caracteres() {
        assert_eq!(trim_stderr(b"  fatal: x \n"), "fatal: x");
        for (len, kept) in [(199, 199), (200, 200), (201, 200)] {
            let text = "a".repeat(len);
            assert_eq!(trim_stderr(text.as_bytes()).chars().count(), kept, "{len}");
        }
    }

    #[test]
    fn trim_stderr_no_corta_un_caracter_multibyte() {
        let text = "ñ".repeat(201);
        assert_eq!(trim_stderr(text.as_bytes()), "ñ".repeat(200));
    }

    #[test]
    fn solo_se_permiten_subcomandos_de_lectura() {
        for sub in [
            "rev-parse",
            "symbolic-ref",
            "for-each-ref",
            "log",
            "merge-base",
            "name-rev",
            "config",
        ] {
            assert!(is_read_only(&[sub, "x"]), "{sub}");
        }
        for args in [
            &["fetch"][..],
            &["push", "origin"],
            &["checkout", "main"],
            &[],
        ] {
            assert!(!is_read_only(args), "{args:?}");
        }
    }

    #[test]
    fn un_binario_inexistente_es_git_no_instalado() {
        let git = ProcessGit::new("agentboard-no-existe-este-git", Duration::from_secs(1));
        assert_eq!(
            git.run(Path::new("."), &["log"]),
            Err(GitError::NotInstalled)
        );
    }

    #[test]
    fn un_subcomando_de_escritura_se_rechaza_sin_lanzar_el_proceso() {
        let git = ProcessGit::new("agentboard-no-existe-este-git", Duration::from_secs(1));
        assert!(matches!(
            git.run(Path::new("."), &["fetch"]),
            Err(GitError::Failed(_))
        ));
    }

    #[test]
    fn devuelve_la_salida_de_git() {
        let out = ProcessGit::default()
            .run(&std::env::temp_dir(), &["rev-parse", "--sq-quote", "hola"])
            .unwrap();
        assert_eq!(out.trim(), "'hola'");
    }

    #[test]
    fn una_salida_distinta_de_cero_devuelve_el_stderr_recortado() {
        let missing = std::env::temp_dir().join("agentboard-no-existe-este-repo");
        match ProcessGit::default().run(&missing, &["log"]) {
            Err(GitError::Failed(msg)) => assert!(msg.starts_with("fatal:"), "{msg}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn un_proceso_que_supera_el_plazo_se_termina() {
        #[cfg(windows)]
        let mut cmd = std::process::Command::new("ping");
        #[cfg(windows)]
        cmd.args(["-n", "30", "127.0.0.1"]);
        #[cfg(not(windows))]
        let mut cmd = std::process::Command::new("sleep");
        #[cfg(not(windows))]
        cmd.arg("30");
        let start = Instant::now();
        assert_eq!(
            run_with_timeout(cmd, Duration::from_millis(200)),
            Err(GitError::Timeout)
        );
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
