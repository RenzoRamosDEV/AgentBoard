//! Puerto de ejecución de `git`.

use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError {
    NotInstalled,
    Timeout,
    /// Salida distinta de 0, con el stderr de git recortado.
    Failed(String),
}

/// Lanza `git <args>` sobre `repo` y devuelve su stdout.
pub trait GitCli: Send + Sync {
    fn run(&self, repo: &Path, args: &[&str]) -> Result<String, GitError>;
}

#[cfg(test)]
pub(crate) use fake::FakeGit;

#[cfg(test)]
mod fake {
    use super::{GitCli, GitError};
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::Mutex;

    type Invocation = (String, Vec<String>);

    /// Respuestas fijas por `(repo, args)` o, si no hay, por prefijo de `args` (gana el último
    /// configurado); y registro de las invocaciones. Una invocación que no es de lectura hace
    /// fallar la prueba.
    #[derive(Default)]
    pub(crate) struct FakeGit {
        answers: HashMap<Invocation, Result<String, GitError>>,
        prefixes: Vec<(Invocation, Result<String, GitError>)>,
        calls: Mutex<Vec<Invocation>>,
    }

    fn invocation(repo: &Path, args: &[&str]) -> Invocation {
        (
            repo.to_string_lossy().into_owned(),
            args.iter().map(|a| a.to_string()).collect(),
        )
    }

    impl FakeGit {
        pub(crate) fn with(
            mut self,
            repo: &str,
            args: &[&str],
            answer: Result<String, GitError>,
        ) -> Self {
            self.answers
                .insert(invocation(Path::new(repo), args), answer);
            self
        }

        pub(crate) fn with_prefix(
            mut self,
            repo: &str,
            prefix: &[&str],
            answer: Result<String, GitError>,
        ) -> Self {
            self.prefixes
                .push((invocation(Path::new(repo), prefix), answer));
            self
        }

        pub(crate) fn calls(&self) -> Vec<Invocation> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl GitCli for FakeGit {
        fn run(&self, repo: &Path, args: &[&str]) -> Result<String, GitError> {
            assert!(
                crate::git::process::is_read_only(args),
                "invocación de escritura: {args:?}"
            );
            let key = invocation(repo, args);
            self.calls.lock().unwrap().push(key.clone());
            let by_prefix = || {
                self.prefixes
                    .iter()
                    .rev()
                    .find(|((r, p), _)| *r == key.0 && key.1.starts_with(p))
                    .map(|(_, answer)| answer)
            };
            self.answers
                .get(&key)
                .or_else(by_prefix)
                .cloned()
                .unwrap_or_else(|| Err(GitError::Failed("no configurado".into())))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn el_fake_responde_lo_configurado_para_repo_y_argumentos() {
        let git = FakeGit::default()
            .with("/r", &["log", "-1"], Ok("abc".into()))
            .with("/r", &["config", "user.email"], Err(GitError::Timeout));
        assert_eq!(git.run(Path::new("/r"), &["log", "-1"]), Ok("abc".into()));
        assert_eq!(
            git.run(Path::new("/r"), &["config", "user.email"]),
            Err(GitError::Timeout)
        );
    }

    #[test]
    fn el_fake_falla_si_la_invocacion_no_esta_configurada() {
        let git = FakeGit::default().with("/r", &["log"], Ok(String::new()));
        assert_eq!(
            git.run(Path::new("/otro"), &["log"]),
            Err(GitError::Failed("no configurado".into()))
        );
        assert_eq!(
            git.run(Path::new("/r"), &["log", "-1"]),
            Err(GitError::Failed("no configurado".into()))
        );
    }

    #[test]
    fn el_fake_registra_las_invocaciones_en_orden() {
        let git = FakeGit::default();
        let _ = git.run(Path::new("/b"), &["log"]);
        let _ = git.run(Path::new("/a"), &["config", "user.email"]);
        assert_eq!(
            git.calls(),
            vec![
                ("/b".to_string(), vec!["log".to_string()]),
                (
                    "/a".to_string(),
                    vec!["config".to_string(), "user.email".to_string()]
                ),
            ]
        );
    }

    #[test]
    fn el_fake_responde_por_prefijo_si_no_hay_respuesta_exacta() {
        let git = FakeGit::default()
            .with_prefix("/r", &["name-rev"], Ok("anterior".into()))
            .with_prefix("/r", &["name-rev"], Ok("prefijo".into()))
            .with("/r", &["name-rev", "a"], Ok("exacta".into()));
        assert_eq!(
            git.run(Path::new("/r"), &["name-rev", "a"]),
            Ok("exacta".into())
        );
        assert_eq!(
            git.run(Path::new("/r"), &["name-rev", "b", "c"]),
            Ok("prefijo".into())
        );
        assert_eq!(
            git.run(Path::new("/r"), &["log"]),
            Err(GitError::Failed("no configurado".into()))
        );
        assert_eq!(
            git.run(Path::new("/otro"), &["name-rev", "b"]),
            Err(GitError::Failed("no configurado".into()))
        );
    }

    #[test]
    #[should_panic(expected = "escritura")]
    fn el_fake_rechaza_cualquier_subcomando_que_no_sea_de_lectura() {
        let _ = FakeGit::default().run(Path::new("/r"), &["fetch", "origin"]);
    }
}
