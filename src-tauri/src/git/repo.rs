//! Lectura de un repo con `GitCli`.

use super::cli::{GitCli, GitError};
use std::path::Path;

#[derive(Debug, Default, PartialEq)]
pub(super) struct Repo {}

/// Datos de git del repo; `None` si `root` no es un árbol de trabajo de git.
pub(super) fn read(git: &dyn GitCli, root: &Path) -> Result<Option<Repo>, GitError> {
    match git.run(root, &["rev-parse", "--is-inside-work-tree"]) {
        Ok(out) if out.trim() == "true" => Ok(Some(Repo {})),
        Ok(_) | Err(GitError::Failed(_)) => Ok(None),
        Err(e) => Err(e),
    }
}
