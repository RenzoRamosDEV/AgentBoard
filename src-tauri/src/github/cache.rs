//! Caché del último perfil descargado: en disco (`github-cache.json`) o en memoria del proceso.

use super::GithubProfile;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

const FILE_NAME: &str = "github-cache.json";
pub(crate) const TMP_NAME: &str = "github-cache.json.tmp";

/// Serializa las escrituras y los borrados del archivo: un guardado que comprobó el modo antes
/// del cambio a «Solo memoria» termina antes de que el cambio borre el archivo.
static DISK: Mutex<()> = Mutex::new(());

fn disk_lock() -> std::sync::MutexGuard<'static, ()> {
    DISK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn read_disk(dir: &Path) -> Option<CachedProfile> {
    let raw = std::fs::read_to_string(dir.join(FILE_NAME)).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Escribe en un temporal y lo renombra; si falla, no deja el temporal.
fn write_disk(dir: &Path, cached: &CachedProfile) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(TMP_NAME);
    let result = serde_json::to_vec(cached)
        .map_err(std::io::Error::from)
        .and_then(|bytes| std::fs::write(&tmp, bytes))
        .and_then(|()| std::fs::rename(&tmp, dir.join(FILE_NAME)));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedProfile {
    pub login: String,
    pub fetched_at: i64,
    pub profile: GithubProfile,
    /// URL de la que salió `profile.avatar_data_url`: si no cambia, el avatar no se vuelve a
    /// descargar. Las cachés anteriores no la tienen.
    #[serde(default)]
    pub avatar_url: Option<String>,
    /// `ETag` de `/user` para pedirlo condicional; un 304 reutiliza los datos de `profile`.
    #[serde(default)]
    pub user_etag: Option<String>,
}

pub trait ProfileCache: Send + Sync {
    fn load(&self) -> Option<CachedProfile>;
    fn save(&self, cached: &CachedProfile) -> std::io::Result<()>;
}

/// Solo en disco, sea cual sea el modo: la usan las pruebas de otros módulos.
#[cfg(test)]
pub struct DiskCache {
    dir: std::path::PathBuf,
}

#[cfg(test)]
impl DiskCache {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
        }
    }
}

#[cfg(test)]
impl ProfileCache for DiskCache {
    fn load(&self) -> Option<CachedProfile> {
        read_disk(&self.dir)
    }

    fn save(&self, cached: &CachedProfile) -> std::io::Result<()> {
        let _lock = disk_lock();
        write_disk(&self.dir, cached)
    }
}

/// La caché que piden los ajustes en cada operación: en memoria con «Solo memoria» (o sin
/// carpeta de datos) y si no, en disco. El destino se decide al guardar, no al empezar la
/// descarga, para que una descarga en curso al activar «Solo memoria» no vuelva a crear el
/// archivo recién borrado.
pub struct ModeCache<'a> {
    dir: Option<&'a Path>,
    memory_only: &'a (dyn Fn() -> bool + Sync),
    memory: &'a MemoryCache,
}

impl<'a> ModeCache<'a> {
    pub fn new(
        dir: Option<&'a Path>,
        memory_only: &'a (dyn Fn() -> bool + Sync),
        memory: &'a MemoryCache,
    ) -> Self {
        Self {
            dir,
            memory_only,
            memory,
        }
    }

    fn disk(&self) -> Option<&'a Path> {
        self.dir.filter(|_| !(self.memory_only)())
    }
}

impl ProfileCache for ModeCache<'_> {
    fn load(&self) -> Option<CachedProfile> {
        match self.disk() {
            Some(dir) => read_disk(dir),
            None => self.memory.load(),
        }
    }

    fn save(&self, cached: &CachedProfile) -> std::io::Result<()> {
        let _lock = disk_lock();
        match self.disk() {
            Some(dir) => write_disk(dir, cached),
            None => self.memory.save(cached),
        }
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

/// Borra `github-cache.json` de `dir` y el temporal que un guardado interrumpido pudiera haber
/// dejado; que no existan no es un error.
pub fn remove_disk_cache(dir: &Path) -> std::io::Result<()> {
    let _lock = disk_lock();
    let mut result = Ok(());
    for name in [FILE_NAME, TMP_NAME] {
        match std::fs::remove_file(dir.join(name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => result = Err(e),
            Ok(()) => {}
        }
    }
    result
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
            avatar_url: None,
            user_etag: None,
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

        #[test]
        fn borrar_la_cache_quita_tambien_el_temporal_huerfano() {
            let dir = tempfile::tempdir().unwrap();
            let tmp = dir.path().join("github-cache.json.tmp");
            std::fs::write(&tmp, "{\"login\":").unwrap();
            remove_disk_cache(dir.path()).unwrap();
            assert!(!tmp.exists());
        }

        #[test]
        fn un_guardado_fallido_no_deja_el_temporal() {
            let dir = tempfile::tempdir().unwrap();
            // El destino es una carpeta: el renombrado falla tras escribir el temporal.
            std::fs::create_dir(dir.path().join("github-cache.json")).unwrap();
            assert!(DiskCache::new(dir.path())
                .save(&cached("octocat", 1))
                .is_err());
            assert!(!dir.path().join("github-cache.json.tmp").exists());
        }
    }

    mod por_modo {
        use super::*;
        use std::sync::atomic::{AtomicBool, Ordering};

        #[test]
        fn decide_el_destino_al_guardar_no_al_empezar() {
            let dir = tempfile::tempdir().unwrap();
            let memory = MemoryCache::default();
            let memory_only = AtomicBool::new(false);
            let check = || memory_only.load(Ordering::SeqCst);
            let cache = ModeCache::new(Some(dir.path()), &check, &memory);
            assert_eq!(cache.load(), None);
            // El modo cambia mientras se descarga el perfil.
            memory_only.store(true, Ordering::SeqCst);
            cache.save(&cached("octocat", 3)).unwrap();
            assert!(!dir.path().join("github-cache.json").exists());
            assert_eq!(memory.load(), Some(cached("octocat", 3)));
            assert_eq!(cache.load(), Some(cached("octocat", 3)));
        }

        #[test]
        fn en_disco_guarda_y_lee_del_archivo() {
            let dir = tempfile::tempdir().unwrap();
            let memory = MemoryCache::default();
            let check = || false;
            let cache = ModeCache::new(Some(dir.path()), &check, &memory);
            cache.save(&cached("octocat", 4)).unwrap();
            assert!(dir.path().join("github-cache.json").is_file());
            assert_eq!(memory.load(), None);
            assert_eq!(cache.load(), Some(cached("octocat", 4)));
        }

        #[test]
        fn sin_carpeta_de_datos_vive_en_memoria() {
            let memory = MemoryCache::default();
            let check = || false;
            let cache = ModeCache::new(None, &check, &memory);
            cache.save(&cached("octocat", 5)).unwrap();
            assert_eq!(memory.load(), Some(cached("octocat", 5)));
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
