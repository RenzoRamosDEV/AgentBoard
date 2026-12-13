//! Caché del último perfil descargado: en disco (`github-cache.json`) o en memoria del proceso.

use super::GithubProfile;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const FILE_NAME: &str = "github-cache.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedProfile {
    pub login: String,
    pub fetched_at: i64,
    pub profile: GithubProfile,
}

pub trait ProfileCache: Send + Sync {
    fn load(&self) -> Option<CachedProfile>;
    fn save(&self, cached: &CachedProfile) -> std::io::Result<()>;
}

pub struct DiskCache {
    dir: PathBuf,
}

impl DiskCache {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
        }
    }
}

impl ProfileCache for DiskCache {
    fn load(&self) -> Option<CachedProfile> {
        let raw = std::fs::read_to_string(self.dir.join(FILE_NAME)).ok()?;
        serde_json::from_str(&raw).ok()
    }

    fn save(&self, cached: &CachedProfile) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let tmp = self.dir.join(format!("{FILE_NAME}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec(cached)?)?;
        std::fs::rename(&tmp, self.dir.join(FILE_NAME))
    }
}

#[derive(Default)]
pub struct MemoryCache {
    slot: Mutex<Option<CachedProfile>>,
}

impl MemoryCache {
    /// La de «Solo memoria»: vive lo que el proceso.
    pub fn global() -> &'static MemoryCache {
        static GLOBAL: OnceLock<MemoryCache> = OnceLock::new();
        GLOBAL.get_or_init(MemoryCache::default)
    }

    pub fn clear(&self) {
        *self.slot() = None;
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Option<CachedProfile>> {
        self.slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl ProfileCache for MemoryCache {
    fn load(&self) -> Option<CachedProfile> {
        self.slot().clone()
    }

    fn save(&self, cached: &CachedProfile) -> std::io::Result<()> {
        *self.slot() = Some(cached.clone());
        Ok(())
    }
}

/// Borra `github-cache.json` de `dir`; que no exista no es un error.
pub fn remove_disk_cache(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(dir.join(FILE_NAME)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::{ContributionDay, GithubProfile};

    fn cached(login: &str, fetched_at: i64) -> CachedProfile {
        CachedProfile {
            login: login.into(),
            fetched_at,
            profile: GithubProfile {
                login: login.into(),
                name: Some("The Octocat".into()),
                bio: None,
                public_repos: 8,
                followers: 3,
                days: vec![ContributionDay {
                    date: "2026-12-04".into(),
                    count: 2,
                }],
                total_last_year: 2,
                current_streak: 1,
                longest_streak: 1,
                approximate: true,
                fetched_at,
                stale: false,
                avatar_data_url: Some("data:image/png;base64,Zm9v".into()),
            },
        }
    }

    mod disk {
        use super::*;

        #[test]
        fn guarda_y_lee_ida_y_vuelta_con_el_formato_esperado() {
            let dir = tempfile::tempdir().unwrap();
            let cache = DiskCache::new(dir.path());
            cache.save(&cached("octocat", 42)).unwrap();
            assert_eq!(cache.load(), Some(cached("octocat", 42)));
            let raw: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(dir.path().join("github-cache.json")).unwrap(),
            )
            .unwrap();
            assert_eq!(raw["login"], "octocat");
            assert_eq!(raw["fetchedAt"], 42);
            assert_eq!(raw["profile"]["publicRepos"], 8);
        }

        #[test]
        fn sin_archivo_no_hay_cache() {
            let dir = tempfile::tempdir().unwrap();
            assert_eq!(DiskCache::new(dir.path()).load(), None);
        }

        #[test]
        fn un_archivo_corrupto_no_es_cache() {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("github-cache.json"), "{\"login\":").unwrap();
            assert_eq!(DiskCache::new(dir.path()).load(), None);
        }

        #[test]
        fn la_escritura_es_atomica_y_no_deja_temporales() {
            let dir = tempfile::tempdir().unwrap();
            let cache = DiskCache::new(dir.path());
            cache.save(&cached("octocat", 1)).unwrap();
            cache.save(&cached("hubot", 2)).unwrap();
            assert_eq!(cache.load(), Some(cached("hubot", 2)));
            let names: Vec<_> = std::fs::read_dir(dir.path())
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            assert_eq!(names, ["github-cache.json"]);
        }

        #[test]
        fn crea_la_carpeta_si_no_existe() {
            let dir = tempfile::tempdir().unwrap();
            let nested = dir.path().join("a").join("b");
            DiskCache::new(&nested).save(&cached("octocat", 1)).unwrap();
            assert!(nested.join("github-cache.json").is_file());
        }

        #[test]
        fn borrar_la_cache_en_disco() {
            let dir = tempfile::tempdir().unwrap();
            DiskCache::new(dir.path())
                .save(&cached("octocat", 1))
                .unwrap();
            remove_disk_cache(dir.path()).unwrap();
            assert!(!dir.path().join("github-cache.json").exists());
            remove_disk_cache(dir.path()).unwrap();
        }
    }

    mod memory {
        use super::*;

        #[test]
        fn guarda_y_lee_en_memoria() {
            let cache = MemoryCache::default();
            assert_eq!(cache.load(), None);
            cache.save(&cached("octocat", 5)).unwrap();
            assert_eq!(cache.load(), Some(cached("octocat", 5)));
        }

        #[test]
        fn vaciar_la_memoria_borra_el_perfil() {
            let cache = MemoryCache::default();
            cache.save(&cached("octocat", 5)).unwrap();
            cache.clear();
            assert_eq!(cache.load(), None);
        }

        #[test]
        fn la_global_es_unica_en_el_proceso() {
            assert!(std::ptr::eq(MemoryCache::global(), MemoryCache::global()));
        }
    }
}
