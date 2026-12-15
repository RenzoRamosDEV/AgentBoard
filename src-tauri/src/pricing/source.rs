//! Origen del catálogo de precios: descarga, caché en disco y catálogo embebido.

use super::catalog::{embedded_generated_at, from_litellm_map, parse_litellm, Catalog, Origin};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

pub const CACHE_FILE: &str = "pricing-cache.json";
pub(crate) const CACHE_TMP: &str = "pricing-cache.json.tmp";
const CACHE_SCHEMA_VERSION: i64 = 1;
const CACHE_TTL_MS: i64 = 86_400_000;
/// Un catálogo descargado con menos modelos válidos se considera roto.
const MIN_MODELS: usize = 100;

/// Descarga el JSON de precios de LiteLLM.
pub trait Fetcher {
    fn fetch(&self) -> Result<String>;
}

pub trait Clock {
    fn now_ms(&self) -> i64;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CatalogKind {
    /// Descargado en esta sesión.
    Live,
    Cache,
    Snapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PricingStatus {
    pub catalog: CatalogKind,
    pub updated_at: i64,
}

/// Catálogo vigente, ya completado con el embebido.
#[derive(Debug, Clone)]
pub struct CatalogState {
    pub catalog: Arc<Catalog>,
    pub kind: CatalogKind,
    pub updated_at: i64,
}

impl CatalogState {
    fn completed(catalog: Catalog, kind: CatalogKind, updated_at: i64) -> Self {
        Self {
            catalog: Arc::new(catalog.merge_missing(Catalog::embedded())),
            kind,
            updated_at,
        }
    }

    pub fn status(&self) -> PricingStatus {
        PricingStatus {
            catalog: self.kind,
            updated_at: self.updated_at,
        }
    }
}

/// El catálogo embebido, sin red ni disco.
pub fn embedded_state() -> CatalogState {
    CatalogState {
        catalog: Arc::new(Catalog::embedded().clone()),
        kind: CatalogKind::Snapshot,
        updated_at: embedded_generated_at(),
    }
}

/// Catálogo con el que arrancan la app y el servidor MCP, sin red: la caché de la carpeta de
/// datos sea cual sea su edad o, sin ella (o con otra versión de esquema), el embebido. Así los
/// dos dan las mismas cifras y la app no recalcula al arrancar; si la caché está caducada, el
/// refresco de fondo de la app la descarga después.
pub fn startup_catalog(data_dir: Option<&Path>) -> CatalogState {
    match data_dir.and_then(read_cache) {
        Some(cache) => CatalogState::completed(cache.catalog, CatalogKind::Cache, cache.fetched_at),
        None => embedded_state(),
    }
}

/// Serializa la descarga y su aplicación para que los refrescos manuales y automáticos
/// publiquen en el mismo orden. La caché anterior sigue disponible hasta confirmar los costes.
fn refresh(
    fetcher: &dyn Fetcher,
    clock: &dyn Clock,
    dir: &Path,
    current_status: Option<&dyn Fn() -> PricingStatus>,
    apply: impl FnOnce(CatalogState) -> std::result::Result<(), String>,
) -> Result<CatalogState> {
    static REFRESHING: Mutex<()> = Mutex::new(());
    let _serialized = REFRESHING.lock().unwrap_or_else(|e| e.into_inner());
    let now = clock.now_ms();
    if let Some(current_status) = current_status {
        if let Some(cache) = read_cache(dir).filter(|c| c.is_fresh(now)) {
            let state =
                CatalogState::completed(cache.catalog, CatalogKind::Cache, cache.fetched_at);
            if state.status() != current_status() {
                apply(state.clone()).map_err(anyhow::Error::msg)?;
            }
            return Ok(state);
        }
    }

    let body = fetcher.fetch()?;
    let catalog = parse_litellm(&body, Origin::Litellm)?;
    if catalog.len() < MIN_MODELS {
        bail!(
            "el catálogo descargado solo trae {} modelos válidos",
            catalog.len()
        );
    }

    let staged = StagedCache::write(dir, now, &body)?;
    let state = CatalogState::completed(catalog, CatalogKind::Live, now);
    apply(state.clone()).map_err(anyhow::Error::msg)?;
    if let Err(e) = staged.publish() {
        tracing::warn!("agentboard: precios sincronizados, pero no se pudo publicar la caché: {e}");
    }
    Ok(state)
}

/// Refresco forzado por el usuario: descarga ignorando el TTL. El escritor confirma
/// los precios y costes antes de publicar el catálogo vigente.
pub fn apply_forced_refresh(
    fetcher: &dyn Fetcher,
    clock: &dyn Clock,
    dir: &Path,
    apply: impl FnOnce(CatalogState) -> std::result::Result<(), String>,
) -> std::result::Result<PricingStatus, String> {
    refresh(fetcher, clock, dir, None, apply)
        .map(|state| state.status())
        .map_err(|e| format!("{e:#}"))
}

const REFRESH_EVERY: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// Hilo de refresco: al arrancar y cada 24 h pide al escritor que aplique el catálogo
/// cuando cambia. La interfaz sigue respondiendo mientras se descarga y sincroniza.
pub fn spawn_refresh_loop(ingest: crate::ingest_thread::IngestHandle) {
    let Some(dir) = crate::db::data_dir() else {
        tracing::warn!("agentboard: sin carpeta de datos; el catálogo de precios queda embebido");
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("pricing-refresh".into())
        .spawn(move || loop {
            let fetcher = super::http::HttpFetcher::litellm();
            if let Err(e) = refresh(
                &fetcher,
                &super::http::SystemClock,
                &dir,
                Some(&|| current().status()),
                |state| ingest.apply_catalog(state),
            ) {
                tracing::warn!("agentboard: no se pudo actualizar el catálogo de precios: {e:#}");
            }
            std::thread::sleep(REFRESH_EVERY);
        });
    if let Err(e) = spawned {
        tracing::warn!("agentboard: no se pudo arrancar el refresco de precios: {e}");
    }
}

static CURRENT: RwLock<Option<Arc<CatalogState>>> = RwLock::new(None);

/// Catálogo vigente; hasta el primer `set_current`, el embebido.
pub fn current() -> Arc<CatalogState> {
    static STARTUP: OnceLock<Arc<CatalogState>> = OnceLock::new();
    let set = CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone();
    set.unwrap_or_else(|| STARTUP.get_or_init(|| Arc::new(embedded_state())).clone())
}

pub fn set_current(state: CatalogState) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(state));
}

/// Caché en disco del último catálogo descargado.
pub(crate) struct CachedCatalog {
    pub fetched_at: i64,
    pub catalog: Catalog,
}

impl CachedCatalog {
    pub fn is_fresh(&self, now_ms: i64) -> bool {
        (0..CACHE_TTL_MS).contains(&now_ms.saturating_sub(self.fetched_at))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheFile {
    schema_version: i64,
    fetched_at: i64,
    data: Map<String, Value>,
}

/// La caché si existe, se puede leer y tiene la versión de esquema actual, sea cual sea su edad.
pub(crate) fn read_cache(dir: &Path) -> Option<CachedCatalog> {
    let text = std::fs::read_to_string(dir.join(CACHE_FILE)).ok()?;
    let file: CacheFile = serde_json::from_str(&text).ok()?;
    (file.schema_version == CACHE_SCHEMA_VERSION).then(|| CachedCatalog {
        fetched_at: file.fetched_at,
        catalog: from_litellm_map(file.data, Origin::Litellm),
    })
}

/// Prepara el archivo para publicarlo mediante un renombrado después del COMMIT de SQLite.
struct StagedCache<'a> {
    dir: &'a Path,
    tmp: std::path::PathBuf,
}

impl<'a> StagedCache<'a> {
    fn write(dir: &'a Path, fetched_at: i64, litellm_json: &str) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let staged = Self {
            dir,
            tmp: dir.join(CACHE_TMP),
        };
        std::fs::write(
            &staged.tmp,
            format!(
                r#"{{"schemaVersion":{CACHE_SCHEMA_VERSION},"fetchedAt":{fetched_at},"data":{litellm_json}}}"#
            ),
        )?;
        Ok(staged)
    }

    fn publish(self) -> std::io::Result<()> {
        std::fs::rename(&self.tmp, self.dir.join(CACHE_FILE))
    }
}

impl Drop for StagedCache<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.tmp);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::pricing::catalog::{embedded_generated_at, FALLBACK_JSON, SNAPSHOT_JSON};
    use std::collections::VecDeque;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    pub(crate) struct FakeClock(pub i64);

    impl Clock for FakeClock {
        fn now_ms(&self) -> i64 {
            self.0
        }
    }

    /// Respuestas programadas (cuerpo o motivo del fallo) y número de peticiones.
    #[derive(Default)]
    pub(crate) struct FakeFetcher {
        responses: Mutex<VecDeque<std::result::Result<String, String>>>,
        calls: AtomicUsize,
    }

    impl FakeFetcher {
        pub(crate) fn answering(responses: Vec<std::result::Result<String, String>>) -> Self {
            Self {
                responses: Mutex::new(responses.into()),
                calls: AtomicUsize::new(0),
            }
        }

        pub(crate) fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl Fetcher for FakeFetcher {
        fn fetch(&self) -> Result<String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let next = self.responses.lock().unwrap().pop_front();
            next.unwrap_or_else(|| Err("sin respuesta programada".into()))
                .map_err(anyhow::Error::msg)
        }
    }

    /// JSON de LiteLLM con `n` modelos válidos (`modelo-0`…) y, opcionalmente, una fila más.
    pub(crate) fn litellm_json(n: usize, extra: Option<(&str, f64)>) -> String {
        let rows = (0..n)
            .map(|i| format!(r#""modelo-{i}": {{"input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6}}"#))
            .chain(extra.map(|(k, input)| {
                format!(r#""{k}": {{"input_cost_per_token": {input}, "output_cost_per_token": 2e-6}}"#)
            }))
            .collect::<Vec<_>>();
        format!("{{{}}}", rows.join(","))
    }

    fn first_key(json: &str) -> String {
        let map: Map<String, Value> = serde_json::from_str(json).unwrap();
        map.keys().next().unwrap().clone()
    }

    const NOW: i64 = 1_800_000_000_000;
    const ONE_MODEL: &str =
        r#"{"m": {"input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6}}"#;

    fn cache_file(dir: &Path, schema: i64, fetched_at: i64) {
        std::fs::write(
            dir.join(CACHE_FILE),
            format!(
                r#"{{"schemaVersion": {schema}, "fetchedAt": {fetched_at}, "data": {ONE_MODEL}}}"#
            ),
        )
        .unwrap();
    }

    fn fresh_at(dir: &Path, fetched_at: i64) -> Option<i64> {
        cache_file(dir, 1, fetched_at);
        read_cache(dir)
            .filter(|c| c.is_fresh(FakeClock(NOW).now_ms()))
            .map(|c| c.fetched_at)
    }

    #[test]
    fn cache_justo_en_el_limite_es_invalida() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(fresh_at(dir.path(), NOW - 86_400_000), None);
    }

    #[test]
    fn cache_un_milisegundo_antes_del_limite_es_valida() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            fresh_at(dir.path(), NOW - 86_399_999),
            Some(NOW - 86_399_999)
        );
    }

    #[test]
    fn cache_recien_escrita_es_valida() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(fresh_at(dir.path(), NOW), Some(NOW));
    }

    #[test]
    fn cache_del_futuro_es_invalida_y_no_se_borra() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(fresh_at(dir.path(), NOW + 1), None);
        assert!(dir.path().join(CACHE_FILE).exists());
    }

    #[test]
    fn cache_de_otra_version_de_esquema_se_ignora() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 2, NOW);
        assert!(read_cache(dir.path()).is_none());
    }

    #[test]
    fn cache_ilegible_se_ignora_sin_borrarla() {
        let dir = tempfile::tempdir().unwrap();
        for content in [
            "no es json",
            r#"{"schemaVersion": 1, "fetchedAt": 5}"#,
            r#"{"schemaVersion": 1, "data": {}}"#,
            r#"{"schemaVersion": 1, "fetchedAt": 5, "data": []}"#,
        ] {
            std::fs::write(dir.path().join(CACHE_FILE), content).unwrap();
            assert!(read_cache(dir.path()).is_none(), "{content}");
            assert_eq!(
                std::fs::read_to_string(dir.path().join(CACHE_FILE)).unwrap(),
                content
            );
        }
    }

    #[test]
    fn sin_cache_no_hay_cache() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read_cache(dir.path()).is_none());
    }

    #[test]
    fn escritura_atomica_con_el_formato_de_la_cache() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 2, 0);
        StagedCache::write(dir.path(), NOW, ONE_MODEL)
            .unwrap()
            .publish()
            .unwrap();
        let written: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.path().join(CACHE_FILE)).unwrap())
                .unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "schemaVersion": 1,
                "fetchedAt": NOW,
                "data": serde_json::from_str::<serde_json::Value>(ONE_MODEL).unwrap(),
            })
        );
        let files: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(files.len(), 1, "sin temporal residual");
        let cache = read_cache(dir.path()).unwrap();
        assert_eq!(cache.fetched_at, NOW);
        assert_eq!(cache.catalog.len(), 1);
    }

    fn ok(n: usize) -> std::result::Result<String, String> {
        Ok(litellm_json(n, None))
    }

    fn refreshed(dir: &Path, fetcher: &FakeFetcher, force: bool) -> Result<CatalogState> {
        let already_applied = || embedded_state().status();
        let baseline = (!force).then_some(&already_applied as &dyn Fn() -> PricingStatus);
        refresh(fetcher, &FakeClock(NOW), dir, baseline, |_| Ok(()))
    }

    fn background_cycle(
        fetcher: &dyn Fetcher,
        clock: &dyn Clock,
        dir: &Path,
        current: PricingStatus,
    ) -> Option<CatalogState> {
        let mut applied = None;
        refresh(fetcher, clock, dir, Some(&|| current), |state| {
            applied = Some(state);
            Ok(())
        })
        .ok()?;
        applied
    }

    #[test]
    fn arranque_sin_red_se_queda_con_el_embebido() {
        let dir = tempfile::tempdir().unwrap();
        let fetcher = FakeFetcher::answering(vec![Err("timeout".into())]);
        assert!(refreshed(dir.path(), &fetcher, false).is_err());
        let startup = embedded_state();
        assert_eq!(
            (startup.kind, startup.updated_at),
            (CatalogKind::Snapshot, embedded_generated_at())
        );
        assert!(!dir.path().join(CACHE_FILE).exists());
    }

    #[test]
    fn catalogo_desde_cache_valida_sin_red() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 1, NOW - 3_600_000);
        let fetcher = FakeFetcher::default();
        let state = refreshed(dir.path(), &fetcher, false).unwrap();
        assert_eq!(fetcher.calls(), 0);
        assert_eq!(
            serde_json::to_value(state.status()).unwrap(),
            serde_json::json!({"catalog": "cache", "updatedAt": NOW - 3_600_000})
        );
        assert!(state.catalog.get("m").is_some());
    }

    #[test]
    fn cache_un_milisegundo_antes_del_limite_no_pide_red() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 1, NOW - 86_399_999);
        let fetcher = FakeFetcher::default();
        assert_eq!(
            refreshed(dir.path(), &fetcher, false).unwrap().kind,
            CatalogKind::Cache
        );
        assert_eq!(fetcher.calls(), 0);
    }

    #[test]
    fn cache_caducada_y_descarga_valida_pasa_a_live_y_guarda_la_cache() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 1, NOW - 86_400_000);
        let fetcher = FakeFetcher::answering(vec![ok(100)]);
        let state = refreshed(dir.path(), &fetcher, false).unwrap();
        assert_eq!(fetcher.calls(), 1);
        assert_eq!((state.kind, state.updated_at), (CatalogKind::Live, NOW));
        let cache = read_cache(dir.path()).unwrap();
        assert_eq!((cache.fetched_at, cache.catalog.len()), (NOW, 100));
    }

    #[test]
    fn descarga_fallida_no_toca_la_cache() {
        for failure in [
            Err("HTTP 503".to_string()),
            Ok("<html>error</html>".to_string()),
            ok(99),
        ] {
            let dir = tempfile::tempdir().unwrap();
            cache_file(dir.path(), 1, NOW - 86_400_000);
            let before = std::fs::read(dir.path().join(CACHE_FILE)).unwrap();
            let fetcher = FakeFetcher::answering(vec![failure.clone()]);
            let err = refreshed(dir.path(), &fetcher, false).unwrap_err();
            assert_eq!(
                std::fs::read(dir.path().join(CACHE_FILE)).unwrap(),
                before,
                "{failure:?}"
            );
            assert!(!err.to_string().is_empty());
        }
    }

    #[test]
    fn respuesta_de_error_conserva_el_motivo() {
        let dir = tempfile::tempdir().unwrap();
        let fetcher = FakeFetcher::answering(vec![Err("HTTP 503".into())]);
        let err = refreshed(dir.path(), &fetcher, true).unwrap_err();
        assert!(err.to_string().contains("503"), "{err}");
        assert!(!dir.path().join(CACHE_FILE).exists());
    }

    #[test]
    fn catalogo_demasiado_pequeno() {
        let dir = tempfile::tempdir().unwrap();
        let fetcher = FakeFetcher::answering(vec![ok(99), ok(100)]);
        assert!(refreshed(dir.path(), &fetcher, true).is_err());
        assert_eq!(
            refreshed(dir.path(), &fetcher, true).unwrap().kind,
            CatalogKind::Live
        );
    }

    #[test]
    fn refresco_forzado_con_cache_valida_descarga_igualmente() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 1, NOW - 3_600_000);
        let fetcher = FakeFetcher::answering(vec![ok(100)]);
        let state = refreshed(dir.path(), &fetcher, true).unwrap();
        assert_eq!(fetcher.calls(), 1);
        assert_eq!((state.kind, state.updated_at), (CatalogKind::Live, NOW));
    }

    #[test]
    fn el_catalogo_descargado_gana_y_el_embebido_rellena_huecos() {
        let snapshot_key = first_key(SNAPSHOT_JSON);
        let fallback_key = first_key(FALLBACK_JSON);
        let dir = tempfile::tempdir().unwrap();
        let fetcher =
            FakeFetcher::answering(vec![Ok(litellm_json(100, Some((&snapshot_key, 1.23e-4))))]);
        let live = refreshed(dir.path(), &fetcher, false).unwrap();
        let cached = refreshed(dir.path(), &FakeFetcher::default(), false).unwrap();
        let mcp = startup_catalog(Some(dir.path()));
        for state in [&live, &cached, &mcp] {
            let won = state.catalog.get(&snapshot_key).unwrap();
            assert_eq!(won.origin, Origin::Litellm, "{:?}", state.kind);
            assert!((won.rates[0] - 123.0).abs() < 1e-9);
            assert!(
                state.catalog.get(&fallback_key).is_some(),
                "{:?}",
                state.kind
            );
        }
    }

    #[test]
    fn el_mcp_usa_la_cache_antigua_sin_red() {
        let dir = tempfile::tempdir().unwrap();
        let ten_days_ago = NOW - 10 * 86_400_000;
        cache_file(dir.path(), 1, ten_days_ago);
        let state = startup_catalog(Some(dir.path()));
        assert_eq!(
            (state.kind, state.updated_at),
            (CatalogKind::Cache, ten_days_ago)
        );
        assert!(state.catalog.get("m").is_some());
        assert!(state.catalog.get(&first_key(FALLBACK_JSON)).is_some());
    }

    #[test]
    fn el_mcp_sin_cache_usa_el_embebido() {
        let dir = tempfile::tempdir().unwrap();
        let state = startup_catalog(Some(dir.path()));
        assert_eq!(
            serde_json::to_value(state.status()).unwrap(),
            serde_json::json!({"catalog": "snapshot", "updatedAt": embedded_generated_at()})
        );
    }

    #[test]
    fn fecha_de_cache_extrema_no_desborda() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 1, i64::MIN);
        let fetcher = FakeFetcher::answering(vec![ok(100)]);
        assert_eq!(
            refreshed(dir.path(), &fetcher, false).unwrap().kind,
            CatalogKind::Live
        );
    }

    #[test]
    fn el_catalogo_vigente_es_el_embebido_hasta_fijar_otro() {
        assert_eq!(current().status(), embedded_state().status());
        let state = embedded_state();
        set_current(state.clone());
        assert!(Arc::ptr_eq(&current().catalog, &state.catalog));
    }

    #[test]
    fn refresco_forzado_valido_guarda_instala_sincroniza_y_da_el_estado() {
        let dir = tempfile::tempdir().unwrap();
        let fetcher = FakeFetcher::answering(vec![ok(100)]);
        let mut installed = None;
        let mut synced = 0;
        let status = apply_forced_refresh(&fetcher, &FakeClock(NOW), dir.path(), |state| {
            let old_cache = read_cache(dir.path());
            assert!(old_cache.is_none());
            installed = Some(state.status());
            synced += 1;
            Ok(())
        })
        .unwrap();
        let live = PricingStatus {
            catalog: CatalogKind::Live,
            updated_at: NOW,
        };
        assert_eq!((status, installed, synced), (live, Some(live), 1));
        assert_eq!(read_cache(dir.path()).unwrap().fetched_at, NOW);
    }

    #[test]
    fn refresco_forzado_fallido_no_cambia_nada_y_da_el_motivo() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 1, NOW - 3_600_000);
        let before = std::fs::read(dir.path().join(CACHE_FILE)).unwrap();
        let fetcher = FakeFetcher::answering(vec![Err("HTTP 503".into())]);
        let mut touched = false;
        let err = apply_forced_refresh(&fetcher, &FakeClock(NOW), dir.path(), |_| {
            touched = true;
            Ok(())
        })
        .unwrap_err();
        assert!(err.contains("503"), "{err}");
        assert!(!touched);
        assert_eq!(std::fs::read(dir.path().join(CACHE_FILE)).unwrap(), before);
    }

    #[test]
    fn un_fallo_al_sincronizar_llega_al_usuario() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 1, NOW - CACHE_TTL_MS);
        let before = std::fs::read(dir.path().join(CACHE_FILE)).unwrap();
        let fetcher = FakeFetcher::answering(vec![ok(100)]);
        let err = apply_forced_refresh(&fetcher, &FakeClock(NOW), dir.path(), |_| {
            Err("base bloqueada".into())
        })
        .unwrap_err();
        assert_eq!(err, "base bloqueada");
        assert_eq!(std::fs::read(dir.path().join(CACHE_FILE)).unwrap(), before);
        assert!(!dir.path().join(format!("{CACHE_FILE}.tmp")).exists());
    }

    #[test]
    fn el_ciclo_de_fondo_solo_devuelve_un_catalogo_distinto_del_vigente() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 1, NOW - 3_600_000);
        let snapshot = embedded_state().status();
        let fetcher = FakeFetcher::default();
        let changed = background_cycle(&fetcher, &FakeClock(NOW), dir.path(), snapshot).unwrap();
        assert_eq!(changed.kind, CatalogKind::Cache);
        assert!(
            background_cycle(&fetcher, &FakeClock(NOW), dir.path(), changed.status()).is_none()
        );
        let offline = tempfile::tempdir().unwrap();
        let failing = FakeFetcher::answering(vec![Err("timeout".into())]);
        assert!(background_cycle(&failing, &FakeClock(NOW), offline.path(), snapshot).is_none());
        assert_eq!(fetcher.calls(), 0);
    }

    #[test]
    fn el_arranque_sin_carpeta_de_datos_usa_el_embebido() {
        assert_eq!(startup_catalog(None).status(), embedded_state().status());
    }

    #[test]
    fn el_arranque_con_cache_caducada_y_sin_red_se_queda_con_la_cache_como_el_mcp() {
        let dir = tempfile::tempdir().unwrap();
        let ten_days_ago = NOW - 10 * 86_400_000;
        cache_file(dir.path(), 1, ten_days_ago);
        let startup = startup_catalog(Some(dir.path()));
        let cached = PricingStatus {
            catalog: CatalogKind::Cache,
            updated_at: ten_days_ago,
        };
        assert_eq!(startup.status(), cached);
        let failing = FakeFetcher::answering(vec![Err("timeout".into())]);
        assert!(
            background_cycle(&failing, &FakeClock(NOW), dir.path(), startup.status()).is_none(),
            "sin red no cambia el catálogo vigente"
        );
        assert_eq!(failing.calls(), 1, "la caché caducada se intenta descargar");
    }

    #[test]
    fn el_arranque_con_cache_vigente_no_descarga_ni_cambia_el_catalogo() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 1, NOW - 86_399_999);
        let startup = startup_catalog(Some(dir.path()));
        let fetcher = FakeFetcher::default();
        assert!(
            background_cycle(&fetcher, &FakeClock(NOW), dir.path(), startup.status()).is_none()
        );
        assert_eq!(fetcher.calls(), 0);
    }

    #[test]
    fn el_arranque_con_cache_caducada_y_red_instala_el_descargado() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 1, NOW - 86_400_000);
        let startup = startup_catalog(Some(dir.path()));
        let fetcher = FakeFetcher::answering(vec![ok(100)]);
        let changed =
            background_cycle(&fetcher, &FakeClock(NOW), dir.path(), startup.status()).unwrap();
        assert_eq!((changed.kind, changed.updated_at), (CatalogKind::Live, NOW));
    }

    #[test]
    fn el_arranque_con_cache_de_otro_esquema_usa_el_embebido() {
        let dir = tempfile::tempdir().unwrap();
        cache_file(dir.path(), 2, NOW);
        assert_eq!(
            startup_catalog(Some(dir.path())).status(),
            embedded_state().status()
        );
    }

    #[test]
    fn la_cache_crea_la_carpeta_de_datos_si_falta() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("agentboard");
        StagedCache::write(&missing, NOW, ONE_MODEL)
            .unwrap()
            .publish()
            .unwrap();
        assert_eq!(read_cache(&missing).unwrap().fetched_at, NOW);
    }
}
