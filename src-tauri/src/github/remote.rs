//! Repo de GitHub (`owner/name`) a partir de la URL del remoto `origin`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RepoId {
    pub owner: String,
    pub name: String,
}

impl RepoId {
    pub fn new(owner: &str, name: &str) -> Option<Self> {
        let owner_ok = (1..=39).contains(&owner.len())
            && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let name_ok = (1..=100).contains(&name.len())
            && name != "."
            && name != ".."
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        (owner_ok && name_ok).then(|| Self {
            owner: owner.to_string(),
            name: name.to_string(),
        })
    }

    pub fn full_name(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }

    pub fn key(&self) -> String {
        self.full_name().to_ascii_lowercase()
    }
}

/// Ruta `owner/repo` tras el host en las formas `https://`, `http://`, `ssh://`, `git://` y
/// `usuario@github.com:`; con o sin `.git` y barra final.
pub fn parse_remote(url: &str) -> Option<RepoId> {
    let url = url.trim();
    let path = match url.split_once("://") {
        Some((scheme, rest)) => {
            if !matches!(scheme, "https" | "http" | "ssh" | "git") {
                return None;
            }
            let (authority, path) = rest.split_once('/')?;
            let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
            let host = host.split_once(':').map_or(host, |(h, _)| h);
            if !host.eq_ignore_ascii_case("github.com") {
                return None;
            }
            path
        }
        None => {
            let (user_host, path) = url.split_once(':')?;
            let (_, host) = user_host.split_once('@')?;
            if !host.eq_ignore_ascii_case("github.com") {
                return None;
            }
            path
        }
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    RepoId::new(owner, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(owner: &str, name: &str) -> Option<RepoId> {
        Some(RepoId {
            owner: owner.into(),
            name: name.into(),
        })
    }

    #[test]
    fn formas_https_de_github() {
        for url in [
            "https://github.com/octo/hello",
            "https://github.com/octo/hello.git",
            "https://github.com/octo/hello/",
            "https://github.com/octo/hello.git/",
            "http://github.com/octo/hello",
            "https://GitHub.com/octo/hello",
            "https://user:secret@github.com/octo/hello.git",
            "  https://github.com/octo/hello.git\n",
        ] {
            assert_eq!(parse_remote(url), repo("octo", "hello"), "{url}");
        }
    }

    #[test]
    fn formas_ssh_y_git_de_github() {
        for url in [
            "git@github.com:octo/hello.git",
            "git@github.com:octo/hello",
            "org-42@github.com:octo/hello.git",
            "ssh://git@github.com/octo/hello.git",
            "ssh://git@github.com:22/octo/hello.git",
            "git://github.com/octo/hello.git",
        ] {
            assert_eq!(parse_remote(url), repo("octo", "hello"), "{url}");
        }
    }

    #[test]
    fn conserva_puntos_guiones_y_mayusculas_del_nombre() {
        assert_eq!(
            parse_remote("https://github.com/Octo-Org/my.repo_v2.git"),
            repo("Octo-Org", "my.repo_v2")
        );
        assert_eq!(
            parse_remote("git@github.com:octo/hello.github.io"),
            repo("octo", "hello.github.io")
        );
    }

    #[test]
    fn otros_hosts_y_senuelos_no_son_de_github() {
        for url in [
            "git@gitlab.com:octo/hello.git",
            "https://bitbucket.org/octo/hello.git",
            "https://github.com.evil.test/octo/hello",
            "https://evil.test/github.com/octo/hello",
            "git@github.com.evil.test:octo/hello.git",
            "https://gist.github.com/octo/hello",
        ] {
            assert_eq!(parse_remote(url), None, "{url}");
        }
    }

    #[test]
    fn urls_mal_formadas_se_descartan() {
        for url in [
            "",
            "   ",
            "github.com",
            "https://github.com/",
            "https://github.com/octo",
            "https://github.com/octo/",
            "https://github.com//hello",
            "https://github.com/octo/hello/tree/main",
            "git@github.com:octo",
            "git@github.com:/hello.git",
            "C:\\repos\\hello",
            "/home/u/hello",
            "../hello",
            "https://github.com/octo/.git",
            "https://github.com/octo/..",
            "https://github.com/oc to/hello",
            "https://github.com/octo/hel?lo",
            "https://github.com/octo/hello#x",
            "https://github.com/octo%2F/hello",
        ] {
            assert_eq!(parse_remote(url), None, "{url:?}");
        }
    }

    #[test]
    fn valida_owner_y_nombre() {
        assert_eq!(RepoId::new("octo", "hello"), repo("octo", "hello"));
        assert_eq!(
            RepoId::new(&"a".repeat(39), "r"),
            repo(&"a".repeat(39), "r")
        );
        assert_eq!(RepoId::new(&"a".repeat(40), "r"), None);
        assert_eq!(
            RepoId::new("o", &"r".repeat(100)),
            repo("o", &"r".repeat(100))
        );
        assert_eq!(RepoId::new("o", &"r".repeat(101)), None);
        for (owner, name) in [
            ("", "r"),
            ("o", ""),
            ("o.x", "r"),
            ("o_x", "r"),
            ("o", "."),
            ("o", ".."),
            ("o", "a/b"),
            ("o", "a b"),
            ("o", "ñ"),
        ] {
            assert_eq!(RepoId::new(owner, name), None, "{owner}/{name}");
        }
    }

    #[test]
    fn nombre_completo_y_clave_sin_mayusculas() {
        let id = RepoId::new("Octo", "Hello").unwrap();
        assert_eq!(id.full_name(), "Octo/Hello");
        assert_eq!(id.key(), "octo/hello");
    }
}
