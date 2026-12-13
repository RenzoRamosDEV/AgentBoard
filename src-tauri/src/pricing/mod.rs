//! Precios de modelos (USD por millón de tokens) y normalización de nombres de modelo.
//!
//! Los precios salen del catálogo de LiteLLM (`catalog`), descargado en segundo plano con caché
//! de 24 h o, sin red, del snapshot embebido (`source`). `prices` materializa solo los modelos
//! usados (`sync_prices`), con su tramo de contexto largo; el
//! coste de cada llamada se calcula con el precio actual, sin depender de su fecha.

pub mod aliases;
pub mod catalog;
pub mod free;
pub mod http;
pub mod local;
pub mod source;

use crate::providers::CallRec;
use crate::queries::Filter;
use anyhow::Result;
use catalog::Rates;
use rusqlite::{params, params_from_iter, Connection};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Coste de una llamada tal como lo guarda `calls` (migración 0005).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CallCost {
    pub has_price: bool,
    pub cost_usd: f64,
    pub cache_savings_usd: f64,
}

/// La tabla `prices` en memoria, para que el escritor calcule el coste de cada llamada sin
/// consultar la base. Misma selección de tarifas, fórmula y orden de operaciones que
/// `derived::REFRESH_COSTS`, así que el resultado en coma flotante es idéntico.
#[derive(Debug, Default)]
pub struct PriceBook {
    by_model: HashMap<String, ModelPrice>,
}

/// Tarifas base y, si hay tramo, `(umbral de tokens de prompt, tarifas del tramo)`.
pub type ModelPrice = (Rates, Option<(i64, Rates)>);

impl PriceBook {
    pub fn load(conn: &Connection) -> Result<Self> {
        Ok(Self {
            by_model: current_prices(conn)?,
        })
    }

    pub fn contains(&self, model: &str) -> bool {
        self.by_model.contains_key(model)
    }

    pub fn insert(&mut self, model: String, price: ModelPrice) {
        self.by_model.insert(model, price);
    }

    /// Las tarifas del tramo si los tokens de prompt superan su umbral; si no, las base.
    fn rates(&self, c: &CallRec) -> Option<&Rates> {
        let (base, tier) = self.by_model.get(&c.model)?;
        let prompt = c.input_tokens + c.cache_read + c.cache_write;
        Some(match tier {
            Some((threshold, rates)) if prompt > *threshold => rates,
            _ => base,
        })
    }

    pub fn cost(&self, c: &CallRec) -> CallCost {
        match self.rates(c) {
            Some(p) => CallCost {
                has_price: true,
                cost_usd: (c.input_tokens as f64 * p[0]
                    + c.output_tokens as f64 * p[1]
                    + c.cache_read as f64 * p[2]
                    + (c.cache_write - c.cache_write_1h) as f64 * p[3]
                    + c.cache_write_1h as f64 * p[4])
                    / 1e6,
                cache_savings_usd: c.cache_read as f64 * (p[0] - p[2]) / 1e6,
            },
            None => CallCost {
                has_price: c.cost_reported.is_some(),
                cost_usd: c.cost_reported.unwrap_or(0.0),
                cache_savings_usd: 0.0,
            },
        }
    }
}

/// El precio vigente (`valid_from = 0`) de cada modelo materializado.
fn current_prices(conn: &Connection) -> Result<HashMap<String, ModelPrice>> {
    Ok(stored_prices(conn)?
        .into_iter()
        .filter(|((_, from), _)| *from == 0)
        .map(|((model, _), price)| (model, price))
        .collect())
}

/// Filas de `prices` por `(modelo, valid_from)`.
fn stored_prices(conn: &Connection) -> Result<HashMap<(String, i64), ModelPrice>> {
    let mut stmt = conn.prepare_cached(
        "SELECT model, valid_from, input, output, cache_read, cache_write, cache_write_1h,
                tier_threshold, tier_input, tier_output, tier_cache_read, tier_cache_write,
                tier_cache_write_1h
         FROM prices",
    )?;
    let rows = stmt.query_map([], |r| {
        let base = [r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?];
        let tier = match r.get::<_, Option<i64>>(7)? {
            Some(threshold) => Some((
                threshold,
                [r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?, r.get(12)?],
            )),
            None => None,
        };
        Ok(((r.get(0)?, r.get(1)?), (base, tier)))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Precio materializado de un modelo del catálogo (el umbral cabe siempre en SQLite).
fn entry_price(entry: &catalog::Entry) -> ModelPrice {
    let tier = entry
        .tier
        .map(|(threshold, rates)| (i64::try_from(threshold).unwrap_or(i64::MAX), rates));
    (entry.rates, tier)
}

const LOCAL_SOURCE: &str = "local";
const FREE_SOURCE: &str = "free";
const ZERO_PRICE: ModelPrice = ([0.0; 5], None);

/// Precio de un modelo y su origen: el del catálogo si es facturable; si no, gratuito por su
/// nombre, local, gratuito por el coste reportado (`reported_free`) o, en último caso, el del
/// catálogo a cero. El nombre va antes que local para que `x:free` no pase por un modelo local,
/// y el coste reportado después para que un local que reporta 0 siga siendo local.
fn resolve_price(
    model: &str,
    catalog: &catalog::Catalog,
    reported_free: bool,
) -> Option<(ModelPrice, &'static str)> {
    let entry = catalog.resolve(model);
    match entry {
        Some(entry) if entry.priced() => Some((entry_price(entry), entry.origin.as_str())),
        _ if free::looks_like_free_model(model) => Some((ZERO_PRICE, FREE_SOURCE)),
        _ if local::looks_like_local_model(model) => Some((ZERO_PRICE, LOCAL_SOURCE)),
        _ if reported_free => Some((ZERO_PRICE, FREE_SOURCE)),
        _ => entry.map(|entry| (entry_price(entry), entry.origin.as_str())),
    }
}

/// Un precio por modelo usado con precio en el catálogo o local.
fn wanted_prices(
    conn: &Connection,
    catalog: &catalog::Catalog,
) -> Result<BTreeMap<String, ModelPrice>> {
    let mut want = BTreeMap::new();
    let reported_free = free::reported_free_models(conn)?;
    let mut stmt = conn.prepare("SELECT DISTINCT model FROM calls")?;
    for model in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let model = model?;
        if let Some((price, _)) = resolve_price(&model, catalog, reported_free.contains(&model)) {
            want.insert(model, price);
        }
    }
    Ok(want)
}

const INSERT_PRICE: &str = "INSERT INTO prices (model, valid_from, input, output, cache_read,
       cache_write, cache_write_1h, tier_threshold, tier_input, tier_output, tier_cache_read,
       tier_cache_write, tier_cache_write_1h)
     VALUES (?1, 0, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)";

const UPDATE_PRICE: &str = "UPDATE prices SET input = ?2, output = ?3, cache_read = ?4,
       cache_write = ?5, cache_write_1h = ?6, tier_threshold = ?7, tier_input = ?8,
       tier_output = ?9, tier_cache_read = ?10, tier_cache_write = ?11, tier_cache_write_1h = ?12
     WHERE model = ?1 AND valid_from = 0";

fn write_price(conn: &Connection, sql: &str, model: &str, (base, tier): &ModelPrice) -> Result<()> {
    let tier_rates = tier.map(|(_, rates)| rates.map(Some)).unwrap_or([None; 5]);
    conn.prepare_cached(sql)?.execute(params![
        model,
        base[0],
        base[1],
        base[2],
        base[3],
        base[4],
        tier.map(|(threshold, _)| threshold),
        tier_rates[0],
        tier_rates[1],
        tier_rates[2],
        tier_rates[3],
        tier_rates[4],
    ])?;
    Ok(())
}

/// Guarda en `prices` el precio (del catálogo o local) de un modelo que aún no lo tiene y lo
/// devuelve.
pub fn materialize_price(
    conn: &Connection,
    model: &str,
    catalog: &catalog::Catalog,
) -> Result<Option<ModelPrice>> {
    let Some((price, _)) = resolve_price(model, catalog, false) else {
        return Ok(None);
    };
    write_price(conn, INSERT_PRICE, model, &price)?;
    Ok(Some(price))
}

/// Deja en `prices` un precio (con `valid_from = 0`) por modelo usado con precio, tocando solo
/// las filas que cambian: los disparadores dejan pendiente el coste de las llamadas de esos
/// modelos y `derived::refresh` lo recalcula en la misma transacción. Devuelve si escribió algo.
#[tracing::instrument(level = "debug", skip_all)]
pub fn sync_prices(conn: &Connection, catalog: &catalog::Catalog) -> Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let want = wanted_prices(&tx, catalog)?;
    let have = stored_prices(&tx)?;
    let mut wrote = false;
    for (model, from) in have.keys() {
        if *from != 0 || !want.contains_key(model) {
            tx.prepare_cached("DELETE FROM prices WHERE model = ?1 AND valid_from = ?2")?
                .execute(params![model, from])?;
            wrote = true;
        }
    }
    for (model, price) in &want {
        let sql = match have.get(&(model.clone(), 0)) {
            Some(old) if old == price => continue,
            Some(_) => UPDATE_PRICE,
            None => INSERT_PRICE,
        };
        write_price(&tx, sql, model, price)?;
        wrote = true;
    }
    crate::derived::refresh(&tx)?;
    tx.commit()?;
    Ok(wrote)
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PriceRow {
    pub model: String,
    /// `[entrada, salida, lectura caché, escritura 5 min, escritura 1 h]`; `None` si no hay precio.
    pub prices: Option<[f64; 5]>,
    /// `litellm`, `snapshot`, `manual`, `modelsdev` (origen en el catálogo), `local` (modelo
    /// local, gratis), `free` (gratuito del proveedor), `reported` (coste del agente) o `missing`.
    pub source: String,
    /// Llamadas y coste en el filtro (0 si el modelo no se usó).
    pub calls: i64,
    pub cost_usd: f64,
    /// El modelo se ha usado alguna vez desde OpenCode, dentro o fuera del filtro.
    pub opencode: bool,
}

/// Origen de un precio materializado: el de su entrada en el catálogo (o `local`/`free`) o, si ya no
/// resuelve (catálogo cambiado y aún sin sincronizar), el del embebido.
fn catalog_source(model: &str, catalog: &catalog::Catalog, reported_free: bool) -> &'static str {
    resolve_price(model, catalog, reported_free)
        .or_else(|| resolve_price(model, catalog::Catalog::embedded(), reported_free))
        .map_or("missing", |(_, source)| source)
}

/// Modelos usados en el filtro: sin precio primero, luego por llamadas y nombre.
#[tracing::instrument(level = "debug", skip_all)]
pub fn list_prices(
    conn: &Connection,
    f: &Filter,
    catalog: &catalog::Catalog,
) -> Result<Vec<PriceRow>> {
    let table: HashMap<String, Rates> = current_prices(conn)?
        .into_iter()
        .map(|(model, (base, _))| (model, base))
        .collect();
    let reported_free = free::reported_free_models(conn)?;
    let source = |model: &str, reported: bool| -> String {
        let free = reported_free.contains(model);
        if table.contains_key(model) {
            catalog_source(model, catalog, free).into()
        } else if free {
            FREE_SOURCE.into()
        } else if reported {
            "reported".into()
        } else {
            "missing".into()
        }
    };

    // Sobre el agregado diario: su coste no crece con cada llamada.
    let opencode: HashSet<String> = conn
        .prepare(
            "SELECT DISTINCT d.model FROM daily_stats d JOIN sessions s ON s.id = d.session_id
             WHERE s.agent_id = 'opencode'",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;

    let (w, args) = f.sql("c.ts");
    let mut stmt = conn.prepare(&format!(
        "SELECT c.model, COUNT(*), SUM(c.cost_usd), MAX(c.cost_reported IS NOT NULL)
         FROM call_costs c JOIN sessions s ON s.id = c.session_id WHERE {w} GROUP BY 1"
    ))?;
    let mut used: Vec<PriceRow> = stmt
        .query_map(params_from_iter(args.iter()), |r| {
            let model: String = r.get(0)?;
            let reported: bool = r.get(3)?;
            Ok(PriceRow {
                prices: table.get(&model).copied(),
                source: source(&model, reported),
                calls: r.get(1)?,
                cost_usd: r.get(2)?,
                opencode: opencode.contains(&model),
                model,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    used.sort_by(|a, b| {
        (b.source == "missing")
            .cmp(&(a.source == "missing"))
            .then(b.calls.cmp(&a.calls))
            .then(a.model.cmp(&b.model))
    });
    Ok(used)
}

/// Nombre canónico para buscar precio: sin prefijo de proveedor, sin sufijo de fecha
/// (`-20251101`) ni marcas de contexto (`[1m]`, `-1m`), y versiones de Claude con guion
/// (`claude-opus-4.7` → `claude-opus-4-7`, como las escribe Copilot).
pub fn normalize_model(raw: &str) -> String {
    let mut m = raw.trim().to_ascii_lowercase();
    if let Some(pos) = m.rfind('/') {
        m = m[pos + 1..].to_string();
    }
    if let Some(pos) = m.find('[') {
        m.truncate(pos);
    }
    for suffix in ["-1m-internal", "-1m"] {
        if let Some(head) = m.strip_suffix(suffix) {
            m = head.to_string();
        }
    }
    if m.starts_with("claude-") {
        m = m.replace('.', "-");
    }
    if let Some((head, tail)) = m.rsplit_once('-') {
        if tail.len() == 8 && tail.chars().all(|c| c.is_ascii_digit()) {
            m = head.to_string();
        }
    }
    m
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::db;

    fn insert_call(conn: &Connection, id: &str, model: &str, input: i64, output: i64) {
        conn.execute_batch(
            "INSERT OR IGNORE INTO agents VALUES ('a','A','/',0);
             INSERT OR IGNORE INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','a',0,0);",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO calls (message_id, session_id, ts, model, input_tokens, output_tokens)
             VALUES (?1, 's', 1000, ?2, ?3, ?4)",
            params![id, model, input, output],
        )
        .unwrap();
    }

    /// Coste de una llamada tras sincronizar, como la app, los precios de los modelos usados.
    fn cost(conn: &Connection, id: &str) -> f64 {
        sync_used_prices(conn);
        stored_cost(conn, id)
    }

    /// Coste de una llamada con los precios tal como están guardados en `prices`.
    fn stored_cost(conn: &Connection, id: &str) -> f64 {
        crate::derived::refresh(conn).unwrap();
        conn.query_row(
            "SELECT cost_usd FROM call_costs WHERE message_id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn coste_con_precio_conocido() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "a", "claude-sonnet-4-5", 1_000_000, 100_000);
        assert!((cost(&conn, "a") - 4.5).abs() < 1e-9);
    }

    #[test]
    fn modelo_sin_precio_cuesta_cero() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "b", "modelo-inventado", 1000, 1000);
        assert_eq!(cost(&conn, "b"), 0.0);
        let has: bool = conn
            .query_row(
                "SELECT has_price FROM call_costs WHERE message_id='b'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!has);
    }

    #[test]
    fn coste_reportado_cuando_no_hay_precio() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "r", "modelo-con-coste", 1000, 10);
        conn.execute(
            "UPDATE calls SET cost_reported = 0.0123 WHERE message_id = 'r'",
            [],
        )
        .unwrap();
        assert!((cost(&conn, "r") - 0.0123).abs() < 1e-12);
        let has: bool = conn
            .query_row(
                "SELECT has_price FROM call_costs WHERE message_id='r'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(has, "con coste reportado no cuenta como sin precio");
        // Con precio en la tabla, manda la tabla.
        insert_call(&conn, "t", "claude-sonnet-4-5", 1_000_000, 0);
        conn.execute(
            "UPDATE calls SET cost_reported = 99 WHERE message_id = 't'",
            [],
        )
        .unwrap();
        assert!((cost(&conn, "t") - 3.0).abs() < 1e-9);
    }

    #[test]
    fn nuevo_precio_recalcula_sin_reimportar() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "c", "claude-sonnet-4-5", 1_000_000, 0);
        assert!((cost(&conn, "c") - 3.0).abs() < 1e-9);
        conn.execute(
            "UPDATE prices SET input = 1.0, output = 1.0 WHERE model = 'claude-sonnet-4-5'",
            [],
        )
        .unwrap();
        assert!((stored_cost(&conn, "c") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn las_entradas_manuales_y_el_catalogo_de_pruebas_conservan_la_tabla_anterior() {
        let manual = include_str!("../../../scripts/pricing-manual.json");
        let fixture = include_str!("../../tests/data/catalogo-pruebas.json");
        let parsed = |json: &str| serde_json::from_str::<serde_json::Value>(json).unwrap();
        assert_eq!(parsed(manual), parsed(fixture));
        let table = old_table();
        assert_eq!(table.len(), 63, "las filas de la antigua DEFAULT_PRICES");
        let rates = table.get("claude-sonnet-4-5").unwrap().rates;
        for (got, want) in rates.iter().zip([3.0, 15.0, 0.3, 3.75, 6.0]) {
            assert!((got - want).abs() < 1e-9, "{rates:?}");
        }
    }

    #[test]
    fn normaliza_nombres() {
        assert_eq!(
            normalize_model("claude-opus-4-5-20251101"),
            "claude-opus-4-5"
        );
        assert_eq!(
            normalize_model("anthropic/claude-sonnet-4-5"),
            "claude-sonnet-4-5"
        );
        assert_eq!(normalize_model("claude-opus-5-5[1m]"), "claude-opus-5-5");
        assert_eq!(normalize_model("gpt-5"), "gpt-5");
        assert_eq!(normalize_model("claude-opus-4.7"), "claude-opus-4-7");
        assert_eq!(normalize_model("claude-sonnet-4.5-1m"), "claude-sonnet-4-5");
        assert_eq!(normalize_model("gpt-5.3-codex"), "gpt-5.3-codex");
    }

    /// Catálogo con la antigua tabla de precios embebida (`tests/data/catalogo-pruebas.json`).
    pub(crate) fn old_table() -> catalog::Catalog {
        catalog::parse_litellm(
            include_str!("../../tests/data/catalogo-pruebas.json"),
            catalog::Origin::Litellm,
        )
        .unwrap()
    }

    /// Materializa, como la app, los precios del catálogo de pruebas de los modelos usados y
    /// recalcula los derivados.
    pub(crate) fn sync_used_prices(conn: &Connection) {
        sync_prices(conn, &old_table()).unwrap();
    }

    /// Catálogo con una entrada de cada origen: descargada, del snapshot, manual y de models.dev.
    fn catalog_of_every_origin() -> catalog::Catalog {
        let row = r#"{"input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6}"#;
        let live =
            catalog::parse_litellm(&format!(r#"{{"m-live": {row}}}"#), catalog::Origin::Litellm);
        let snapshot = catalog::parse_litellm(
            &format!(r#"{{"m-snap": {row}}}"#),
            catalog::Origin::Snapshot,
        );
        let fallback = catalog::parse_litellm(
            r#"{"m-manual": {"input_cost_per_token": 1e-6, "agentboard_source": "manual"},
                "m-modelsdev": {"input_cost_per_token": 1e-6, "agentboard_source": "modelsdev"}}"#,
            catalog::Origin::Manual,
        );
        live.unwrap()
            .merge_missing(&snapshot.unwrap())
            .merge_missing(&fallback.unwrap())
    }

    #[test]
    fn listado_con_el_origen_de_cada_precio() {
        let conn = db::open_in_memory().unwrap();
        for (i, model) in [
            "m-live",
            "m-snap",
            "m-manual",
            "m-modelsdev",
            "kimi-k2",
            "con-coste",
        ]
        .iter()
        .enumerate()
        {
            insert_call(&conn, &format!("c{i}"), model, 10, 0);
        }
        conn.execute(
            "UPDATE calls SET cost_reported = 0.01 WHERE model = 'con-coste'",
            [],
        )
        .unwrap();
        let catalog = catalog_of_every_origin();
        sync_prices(&conn, &catalog).unwrap();
        let rows = list_prices(&conn, &Filter::default(), &catalog).unwrap();
        let source = |m: &str| rows.iter().find(|r| r.model == m).unwrap().source.clone();
        for (model, expected) in [
            ("m-live", "litellm"),
            ("m-snap", "snapshot"),
            ("m-manual", "manual"),
            ("m-modelsdev", "modelsdev"),
            ("con-coste", "reported"),
            ("kimi-k2", "missing"),
        ] {
            assert_eq!(source(model), expected, "{model}");
        }
        assert_eq!(rows.len(), 6);
    }

    #[test]
    fn listado_solo_con_los_modelos_usados() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "a", "m-live", 10, 0);
        let catalog = catalog_of_every_origin();
        sync_prices(&conn, &catalog).unwrap();
        let rows = list_prices(&conn, &Filter::default(), &catalog).unwrap();
        let models: Vec<(&str, i64, &str)> = rows
            .iter()
            .map(|r| (r.model.as_str(), r.calls, r.source.as_str()))
            .collect();
        assert_eq!(models, vec![("m-live", 1, "litellm")]);
    }

    #[test]
    fn listado_ordenado_sin_precio_primero_luego_llamadas_y_nombre() {
        let conn = db::open_in_memory().unwrap();
        for (id, model) in [
            ("a", "m-snap"),
            ("b", "m-live"),
            ("c", "m-live"),
            ("d", "zeta"),
            ("e", "m-manual"),
            ("f", "alfa"),
        ] {
            insert_call(&conn, id, model, 10, 0);
        }
        let catalog = catalog_of_every_origin();
        sync_prices(&conn, &catalog).unwrap();
        let rows = list_prices(&conn, &Filter::default(), &catalog).unwrap();
        let order: Vec<&str> = rows.iter().map(|r| r.model.as_str()).collect();
        assert_eq!(order, vec!["alfa", "zeta", "m-live", "m-manual", "m-snap"]);
    }

    #[test]
    fn un_precio_guardado_que_ya_no_resuelve_toma_el_origen_del_embebido() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "a", "claude-opus-4-1", 10, 0);
        insert_call(&conn, "b", "zzz-fantasma", 10, 0);
        conn.execute_batch(
            "INSERT INTO prices (model, valid_from, input, output) VALUES ('claude-opus-4-1', 0, 15, 75), ('zzz-fantasma', 0, 1, 1);",
        )
        .unwrap();
        let empty = catalog::parse_litellm("{}", catalog::Origin::Litellm).unwrap();
        let rows = list_prices(&conn, &Filter::default(), &empty).unwrap();
        let source = |m: &str| rows.iter().find(|r| r.model == m).unwrap().source.clone();
        let embedded = catalog::Catalog::embedded()
            .resolve("claude-opus-4-1")
            .unwrap()
            .origin;
        assert_eq!(source("claude-opus-4-1"), embedded.as_str());
        assert_eq!(source("zzz-fantasma"), "missing");
    }

    #[test]
    fn listado_de_precios_marca_lo_usado_desde_opencode() {
        let conn = db::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO agents VALUES ('opencode','OpenCode','/',0), ('a','A','/',0);
             INSERT INTO sessions (id, agent_id, started_at, ended_at)
               VALUES ('oc','opencode',0,0), ('otra','a',0,0);
             INSERT INTO calls (message_id, session_id, ts, model, input_tokens, cost_reported)
               VALUES ('p', 'oc', 5000, 'big-pickle', 10, 0.01),
                      ('g', 'oc', 1000, 'gemini-2.5-pro', 10, NULL),
                      ('c', 'otra', 5000, 'claude-sonnet-4-5', 10, NULL);",
        )
        .unwrap();
        sync_prices(&conn, &old_table()).unwrap();
        let filter = Filter {
            from: Some(4000),
            ..Default::default()
        };
        let rows = list_prices(&conn, &filter, &old_table()).unwrap();
        let by = |m: &str| rows.iter().find(|r| r.model == m);
        assert!(by("big-pickle").unwrap().opencode);
        assert!(by("gemini-2.5-pro").is_none(), "fuera del filtro no sale");
        assert!(
            !by("claude-sonnet-4-5").unwrap().opencode,
            "solo desde otro agente"
        );
        let all = list_prices(&conn, &Filter::default(), &old_table()).unwrap();
        assert!(
            all.iter()
                .any(|r| r.model == "gemini-2.5-pro" && r.opencode),
            "usado desde OpenCode"
        );
    }

    #[test]
    fn precios_de_gpt_6() {
        let conn = db::open_in_memory().unwrap();
        // 1M de entrada + 100K de salida en Astra: 10 + 5 = 15 USD.
        insert_call(&conn, "a", "gpt-6-astra", 1_000_000, 100_000);
        insert_call(&conn, "l", "gpt-6-luna", 1_000_000, 100_000);
        assert!((cost(&conn, "a") - 15.0).abs() < 1e-9);
        assert!((cost(&conn, "l") - 0.15).abs() < 1e-9);
    }

    #[test]
    fn gpt_6_cobra_la_escritura_en_cache() {
        let conn = db::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT OR IGNORE INTO agents VALUES ('a','A','/',0);
             INSERT OR IGNORE INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','a',0,0);",
        )
        .unwrap();
        // 1M de tokens escritos en caché en Astra a 1,25× la entrada (10): 12.5 USD.
        conn.execute(
            "INSERT INTO calls (message_id, session_id, ts, model, cache_write)
             VALUES ('w', 's', 1000, 'gpt-6-astra', 1000000)",
            [],
        )
        .unwrap();
        assert!((cost(&conn, "w") - 12.5).abs() < 1e-9);
    }

    #[test]
    fn precios_de_la_familia_5_5() {
        let conn = db::open_in_memory().unwrap();
        // 1M de entrada + 100K de salida en Sonnet 5.5: 2 + 1 = 3 USD.
        insert_call(&conn, "s", "claude-sonnet-5-5", 1_000_000, 100_000);
        // 1M de entrada + 100K de salida en Haiku 5.5: 0.10 + 0.05 = 0.15 USD.
        insert_call(&conn, "h", "claude-haiku-5-5", 1_000_000, 100_000);
        // 1M de entrada + 100K de salida en GPT-5.5: 5 + 3 = 8 USD.
        insert_call(&conn, "g", "gpt-5.5", 1_000_000, 100_000);
        assert!((cost(&conn, "s") - 3.0).abs() < 1e-9);
        assert!((cost(&conn, "h") - 0.15).abs() < 1e-9);
        assert!((cost(&conn, "g") - 8.0).abs() < 1e-9);
    }

    #[test]
    fn multiplicador_de_cache_de_sonnet_5_5_y_mythos() {
        let conn = db::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT OR IGNORE INTO agents VALUES ('a','A','/',0);
             INSERT OR IGNORE INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','a',0,0);",
        )
        .unwrap();
        let insert_cached = |id: &str, model: &str| {
            conn.execute(
                "INSERT INTO calls (message_id, session_id, ts, model, cache_read)
                 VALUES (?1, 's', 1000, ?2, 1000000)",
                params![id, model],
            )
            .unwrap();
        };
        // Sonnet 5.5 lee caché al 0,05× (0,10 USD/M), no al 0,1× de Sonnet 5 (0,20 USD/M).
        insert_cached("sonnet55", "claude-sonnet-5-5");
        assert!((cost(&conn, "sonnet55") - 0.10).abs() < 1e-9);
        // Mythos 5.1 lee caché al 0,025× (0,25 USD/M), igual que Fable 5.1.
        insert_cached("mythos51", "claude-mythos-5-1");
        assert!((cost(&conn, "mythos51") - 0.25).abs() < 1e-9);
        // Mythos 5 (sin "-1") lee caché al 0,1× estándar (1 USD/M), igual que Fable 5.
        insert_cached("mythos5", "claude-mythos-5");
        assert!((cost(&conn, "mythos5") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn gpt_5_3_codex_no_comparte_precio_con_su_base() {
        let conn = db::open_in_memory().unwrap();
        // 1M de entrada + 100K de salida: 1.75 + 1.40 = 3.15 USD (más caro que gpt-5, que daría 2.25).
        insert_call(&conn, "c", "gpt-5.3-codex", 1_000_000, 100_000);
        assert!((cost(&conn, "c") - 3.15).abs() < 1e-9);
    }

    #[test]
    fn precios_de_fable_y_mythos_5_2() {
        let conn = db::open_in_memory().unwrap();
        // 1M de entrada + 100K de salida: 8 + 4 = 12 USD.
        insert_call(&conn, "f", "claude-fable-5-2", 1_000_000, 100_000);
        insert_call(&conn, "m", "claude-mythos-5-2", 1_000_000, 100_000);
        assert!((cost(&conn, "f") - 12.0).abs() < 1e-9);
        assert!((cost(&conn, "m") - 12.0).abs() < 1e-9);
        // Lee caché al 0,025× (0,20 USD/M), como la familia 5.1.
        conn.execute(
            "INSERT INTO calls (message_id, session_id, ts, model, cache_read)
             VALUES ('c', 's', 1000, 'claude-fable-5-2', 1000000)",
            [],
        )
        .unwrap();
        assert!((cost(&conn, "c") - 0.20).abs() < 1e-9);
    }

    #[test]
    fn precios_de_openai_de_diciembre_de_2026() {
        let conn = db::open_in_memory().unwrap();
        // 1M de entrada + 100K de salida en cada modelo.
        for (id, model, usd) in [
            ("a", "gpt-6.2-astra", 12.0),
            ("s", "gpt-6.2-sol", 3.0),
            ("t", "gpt-6.1-terra", 1.5),
            ("v", "gpt-5.6-sol", 8.0),
            ("4", "gpt-5.4", 4.0),
            ("2", "gpt-5.2", 3.15),
        ] {
            insert_call(&conn, id, model, 1_000_000, 100_000);
            assert!((cost(&conn, id) - usd).abs() < 1e-9, "{model}");
        }
    }

    type CostRow = (String, bool, f64, f64);

    fn rows(conn: &Connection, sql: &str) -> Vec<CostRow> {
        let mut stmt = conn.prepare(sql).unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    /// El coste guardado es, bit a bit, el que calcula `PriceBook` con los precios actuales.
    pub(crate) fn assert_cost_matches_book(conn: &Connection) {
        assert_same_bits(conn);
    }

    /// Espía: cuenta los recálculos de coste por modelo y las escrituras en `prices`.
    pub(crate) fn spy(conn: &Connection) {
        crate::derived::refresh(conn).unwrap();
        conn.execute_batch(
            "CREATE TEMP TABLE recalc (model TEXT);
             CREATE TEMP TABLE price_writes (n INTEGER);
             CREATE TEMP TRIGGER spy_calls AFTER UPDATE OF cost_usd ON main.calls
               BEGIN INSERT INTO recalc VALUES (NEW.model); END;
             CREATE TEMP TRIGGER spy_prices_i AFTER INSERT ON main.prices
               BEGIN INSERT INTO price_writes VALUES (1); END;
             CREATE TEMP TRIGGER spy_prices_u AFTER UPDATE ON main.prices
               BEGIN INSERT INTO price_writes VALUES (1); END;
             CREATE TEMP TRIGGER spy_prices_d AFTER DELETE ON main.prices
               BEGIN INSERT INTO price_writes VALUES (1); END;",
        )
        .unwrap();
    }

    /// (recálculos por modelo, escrituras en precios) desde la última llamada; vacía el espía.
    pub(crate) fn spied(conn: &Connection) -> (Vec<(String, i64)>, i64) {
        crate::derived::refresh(conn).unwrap();
        let mut stmt = conn
            .prepare("SELECT model, COUNT(*) FROM recalc GROUP BY 1 ORDER BY 1")
            .unwrap();
        let recalc = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let writes = conn
            .query_row("SELECT COUNT(*) FROM price_writes", [], |r| r.get(0))
            .unwrap();
        conn.execute_batch("DELETE FROM recalc; DELETE FROM price_writes;")
            .unwrap();
        (recalc, writes)
    }

    fn varied_calls(conn: &Connection) {
        insert_call(conn, "a", "claude-sonnet-4-5", 1_000_000, 100_000);
        insert_call(conn, "b", "claude-sonnet-4-5", 7, 3);
        insert_call(conn, "c", "claude-haiku-4-5", 1_000_000, 0);
        insert_call(conn, "d", "modelo-inventado", 1000, 1000);
        conn.execute_batch(
            "INSERT INTO calls (message_id, session_id, ts, model, cost_reported)
               VALUES ('e', 's', 2000, 'big-pickle', 0.0123), ('f', 's', 2000, 'claude-sonnet-4-5', 99);
             INSERT INTO calls (message_id, session_id, ts, model, input_tokens, cache_read, cache_write, cache_write_1h)
               VALUES ('g', 's', 3000, 'claude-opus-4-5', 10, 800000, 300000, 100000),
                      ('h', 's', 1798848000000, 'gemini-3.8-flash', 1000000, 50000, 0, 0),
                      ('i', 's', 1000, 'gemini-3.8-flash', 1000000, 50000, 0, 0);",
        )
        .unwrap();
        sync_used_prices(conn);
    }

    #[test]
    fn el_coste_guardado_sigue_a_los_cambios_de_las_llamadas() {
        let conn = db::open_in_memory().unwrap();
        varied_calls(&conn);
        assert_cost_matches_book(&conn);
        for change in [
            "UPDATE calls SET input_tokens = 5, cache_read = 99 WHERE message_id = 'a'",
            "UPDATE calls SET ts = 1798848000001 WHERE message_id = 'i'",
            "UPDATE calls SET model = 'claude-haiku-4-5' WHERE message_id = 'b'",
            "UPDATE calls SET cost_reported = 0.5 WHERE message_id = 'd'",
            "UPDATE calls SET cache_write_1h = 0 WHERE message_id = 'g'",
            "INSERT INTO calls (message_id, session_id, ts, model, output_tokens) VALUES ('a', 's', 1, 'gpt-5', 10)
               ON CONFLICT(message_id) DO UPDATE SET output_tokens = excluded.output_tokens, ts = MIN(ts, excluded.ts)",
        ] {
            conn.execute(change, []).unwrap();
            assert_cost_matches_book(&conn);
        }
    }

    #[test]
    fn cambiar_un_precio_recalcula_solo_las_llamadas_de_ese_modelo() {
        let conn = db::open_in_memory().unwrap();
        varied_calls(&conn);
        spy(&conn);
        conn.execute(
            "UPDATE prices SET input = 1.0 WHERE model = 'claude-sonnet-4-5'",
            [],
        )
        .unwrap();
        assert_eq!(spied(&conn).0, vec![("claude-sonnet-4-5".to_string(), 3)]);
        assert_cost_matches_book(&conn);
        conn.execute(
            "UPDATE prices SET input = 0.5 WHERE model = 'claude-haiku-4-5'",
            [],
        )
        .unwrap();
        assert_eq!(spied(&conn).0, vec![("claude-haiku-4-5".to_string(), 1)]);
        assert_cost_matches_book(&conn);
        conn.execute("DELETE FROM prices WHERE model = 'claude-sonnet-4-5'", [])
            .unwrap();
        assert_eq!(spied(&conn).0, vec![("claude-sonnet-4-5".to_string(), 3)]);
        assert_cost_matches_book(&conn);
        conn.execute(
            "INSERT INTO prices (model, valid_from, input, output) VALUES ('sin-llamadas', 0, 1.0, 1.0)",
            [],
        )
        .unwrap();
        assert_eq!(spied(&conn).0, vec![]);
    }

    #[test]
    fn aplicar_los_mismos_precios_no_escribe_nada() {
        let conn = db::open_in_memory().unwrap();
        varied_calls(&conn);
        sync_prices(&conn, &old_table()).unwrap();
        spy(&conn);
        sync_prices(&conn, &old_table()).unwrap();
        assert_eq!(spied(&conn), (vec![], 0));
        assert_cost_matches_book(&conn);
    }

    #[test]
    fn un_precio_del_catalogo_distinto_recalcula_solo_ese_modelo() {
        let conn = db::open_in_memory().unwrap();
        varied_calls(&conn);
        sync_prices(&conn, &old_table()).unwrap();
        // Caché de una versión con otro precio de catálogo para Haiku y sin el de Opus 4.5.
        conn.execute_batch(
            "UPDATE prices SET input = 99 WHERE model = 'claude-haiku-4-5';
             DELETE FROM prices WHERE model = 'claude-opus-4-5';",
        )
        .unwrap();
        spy(&conn);
        sync_prices(&conn, &old_table()).unwrap();
        let (recalc, writes) = spied(&conn);
        assert_eq!(
            recalc,
            vec![
                ("claude-haiku-4-5".to_string(), 1),
                ("claude-opus-4-5".to_string(), 1)
            ]
        );
        assert_eq!(writes, 2);
        assert_cost_matches_book(&conn);
    }

    #[test]
    fn el_libro_de_precios_calcula_lo_mismo_que_la_formula_sql() {
        let conn = db::open_in_memory().unwrap();
        varied_calls(&conn);
        conn.execute_batch(
            "UPDATE prices SET input = 0.1, output = 0.7, cache_read = 0.03, cache_write = 1.1,
                               cache_write_1h = 2.3 WHERE model = 'claude-opus-4-5';
             INSERT INTO calls (message_id, session_id, ts, model, input_tokens, output_tokens, cache_read, cache_write, cache_write_1h, cost_reported)
               VALUES ('j', 's', 2500, 'claude-opus-4-5', 3, 5, 7, 11, 2, 0.25),
                      ('k', 's', 2499, 'claude-opus-4-5', 123456789, 98765, 4321, 999, 333, NULL);",
        )
        .unwrap();
        assert_eq!(assert_same_bits(&conn).len(), 11);
    }

    /// `(id, con precio, coste, ahorro)` de cada llamada según `PriceBook` y según la base.
    fn book_and_sql_costs(conn: &Connection) -> (Vec<CostRow>, Vec<CostRow>) {
        crate::derived::refresh(conn).unwrap();
        let book = PriceBook::load(conn).unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT message_id, ts, model, input_tokens, output_tokens, cache_read, cache_write,
                        cache_write_1h, cost_reported FROM calls ORDER BY message_id",
            )
            .unwrap();
        let computed: Vec<CostRow> = stmt
            .query_map([], |r| {
                let c = crate::providers::CallRec {
                    message_id: r.get(0)?,
                    ts: r.get(1)?,
                    model: r.get(2)?,
                    input_tokens: r.get(3)?,
                    output_tokens: r.get(4)?,
                    cache_read: r.get(5)?,
                    cache_write: r.get(6)?,
                    cache_write_1h: r.get(7)?,
                    cost_reported: r.get(8)?,
                    ..Default::default()
                };
                let cost = book.cost(&c);
                Ok((
                    c.message_id,
                    cost.has_price,
                    cost.cost_usd,
                    cost.cache_savings_usd,
                ))
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let stored = rows(
            conn,
            "SELECT message_id, has_price, cost_usd, cache_savings_usd FROM calls ORDER BY message_id",
        );
        (computed, stored)
    }

    fn assert_same_bits(conn: &Connection) -> Vec<CostRow> {
        let (computed, stored) = book_and_sql_costs(conn);
        assert_eq!(computed.len(), stored.len());
        for (c, e) in computed.iter().zip(&stored) {
            assert_eq!((&c.0, c.1), (&e.0, e.1));
            assert_eq!(c.2.to_bits(), e.2.to_bits(), "coste de {}", c.0);
            assert_eq!(c.3.to_bits(), e.3.to_bits(), "ahorro de {}", c.0);
        }
        stored
    }

    #[test]
    fn el_tramo_se_aplica_igual_en_rust_y_en_sql() {
        let conn = db::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO agents VALUES ('a','A','/',0);
             INSERT INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','a',0,0);
             INSERT INTO prices (model, valid_from, input, output, cache_read, cache_write, cache_write_1h,
                                 tier_threshold, tier_input, tier_output, tier_cache_read, tier_cache_write,
                                 tier_cache_write_1h)
               VALUES ('m-tramo', 0, 3.0, 15.0, 0.3, 3.75, 6.0, 200000, 6.0, 22.5, 0.6, 7.5, 12.0),
                      ('m-base', 0, 0.1, 0.7, 0.03, 1.1, 2.3, NULL, NULL, NULL, NULL, NULL, NULL);
             INSERT INTO calls (message_id, session_id, ts, model, input_tokens, output_tokens,
                                cache_read, cache_write, cache_write_1h, cost_reported)
               VALUES ('a-igual', 's', 1, 'm-tramo', 150000, 1000, 50000, 0, 0, NULL),
                      ('b-mas-uno', 's', 1, 'm-tramo', 150001, 1000, 50000, 0, 0, NULL),
                      ('c-escritura', 's', 1, 'm-tramo', 100000, 7, 60000, 40001, 0, NULL),
                      ('d-una-hora', 's', 1, 'm-tramo', 3, 5, 7, 11, 2, NULL),
                      ('e-una-hora-tramo', 's', 1, 'm-tramo', 123456789, 98765, 4321, 999, 333, NULL),
                      ('f-sin-tramo', 's', 1, 'm-base', 123456789, 98765, 4321, 999, 333, NULL),
                      ('g-reportado', 's', 1, 'sin-precio', 10, 10, 0, 0, 0, 0.42),
                      ('h-sin-nada', 's', 1, 'sin-precio', 10, 10, 0, 0, 0, NULL);",
        )
        .unwrap();
        let stored = assert_same_bits(&conn);
        let row = |id: &str| stored.iter().find(|r| r.0 == id).unwrap().clone();
        let base = (150_000.0 * 3.0 + 1000.0 * 15.0 + 50_000.0 * 0.3) / 1e6;
        assert!(
            (row("a-igual").2 - base).abs() < 1e-12,
            "umbral alcanzado: base"
        );
        let tier = (150_001.0 * 6.0 + 1000.0 * 22.5 + 50_000.0 * 0.6) / 1e6;
        assert!(
            (row("b-mas-uno").2 - tier).abs() < 1e-12,
            "un token más: tramo"
        );
        let written = (100_000.0 * 6.0 + 7.0 * 22.5 + 60_000.0 * 0.6 + 40_001.0 * 7.5) / 1e6;
        assert!(
            (row("c-escritura").2 - written).abs() < 1e-12,
            "la escritura cuenta en el prompt"
        );
        assert_eq!((row("g-reportado").1, row("g-reportado").2), (true, 0.42));
        assert_eq!((row("h-sin-nada").1, row("h-sin-nada").2), (false, 0.0));
    }

    #[test]
    fn solo_cuenta_el_precio_con_valid_from_cero() {
        let conn = db::open_in_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO prices (model, valid_from, input, output) VALUES
               ('solo-antiguo', 5, 9.0, 0.0),
               ('con-los-dos', 5, 9.0, 0.0),
               ('con-los-dos', 0, 2.0, 0.0);",
        )
        .unwrap();
        insert_call(&conn, "a", "solo-antiguo", 1_000_000, 0);
        insert_call(&conn, "b", "con-los-dos", 1_000_000, 0);
        let stored = assert_same_bits(&conn);
        let row = |id: &str| stored.iter().find(|r| r.0 == id).unwrap().clone();
        assert_eq!(
            (row("a").1, row("a").2),
            (false, 0.0),
            "una fila antigua no es precio"
        );
        assert_eq!(
            (row("b").1, row("b").2),
            (true, 2.0),
            "manda la de valid_from = 0"
        );
    }

    #[test]
    fn el_listado_ignora_los_precios_con_valid_from_distinto_de_cero() {
        let conn = db::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO prices (model, valid_from, input, output) VALUES ('solo-antiguo', 5, 9.0, 0.0)",
            [],
        )
        .unwrap();
        insert_call(&conn, "a", "solo-antiguo", 10, 0);
        crate::derived::refresh(&conn).unwrap();
        let rows = list_prices(&conn, &Filter::default(), &old_table()).unwrap();
        assert_eq!(
            (
                rows[0].model.as_str(),
                rows[0].prices,
                rows[0].source.as_str()
            ),
            ("solo-antiguo", None, "missing")
        );
    }

    #[test]
    fn la_vista_de_costes_no_tiene_asterisco_ni_subconsultas() {
        let conn = db::open_in_memory().unwrap();
        let sql: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'view' AND name = 'call_costs'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!sql.contains('*'), "{sql}");
        assert_eq!(sql.to_uppercase().matches("SELECT").count(), 1, "{sql}");
    }

    #[test]
    fn una_llamada_antigua_se_valora_con_el_precio_actual() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "a", "gemini-3.8-flash", 1_000_000, 0);
        assert!((cost(&conn, "a") - 0.75).abs() < 1e-9);
        conn.execute(
            "UPDATE calls SET ts = 1798848000000 WHERE message_id = 'a'",
            [],
        )
        .unwrap();
        assert!(
            (cost(&conn, "a") - 0.75).abs() < 1e-9,
            "la fecha no cambia el precio"
        );
    }

    /// Catálogo de pruebas: `claude-sonnet-4-5` con tramo a partir de 200 000 tokens y `gpt-x`.
    fn test_catalog(gpt_input_per_token: f64) -> catalog::Catalog {
        catalog::parse_litellm(
            &format!(
                r#"{{"anthropic/claude-sonnet-4-5": {{"input_cost_per_token": 3e-6, "output_cost_per_token": 1.5e-5,
                      "cache_read_input_token_cost": 3e-7,
                      "input_cost_per_token_above_200k_tokens": 6e-6,
                      "output_cost_per_token_above_200k_tokens": 2.25e-5}},
                    "gpt-x": {{"input_cost_per_token": {gpt_input_per_token}, "output_cost_per_token": 8e-6}},
                    "sin-usar": {{"input_cost_per_token": 1e-6, "output_cost_per_token": 1e-6}}}}"#
            ),
            catalog::Origin::Litellm,
        )
        .unwrap()
    }

    type StoredPrice = (String, i64, f64, Option<i64>, Option<f64>);

    /// `(modelo, valid_from, entrada, umbral, entrada del tramo)` de cada fila de `prices`.
    fn stored(conn: &Connection) -> Vec<StoredPrice> {
        let mut stmt = conn
            .prepare("SELECT model, valid_from, input, tier_threshold, tier_input FROM prices ORDER BY model")
            .unwrap();
        stmt.query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
    }

    fn used_models(conn: &Connection) {
        insert_call(conn, "a", "claude-sonnet-4-5", 150_001, 0);
        conn.execute(
            "UPDATE calls SET cache_read = 50000 WHERE message_id = 'a'",
            [],
        )
        .unwrap();
        insert_call(conn, "b", "gpt-x-preview", 1_000_000, 0);
        insert_call(conn, "c", "kimi-k2", 1_000_000, 0);
    }

    #[test]
    fn sincronizar_materializa_solo_lo_usado() {
        let conn = db::open_in_memory().unwrap();
        used_models(&conn);
        conn.execute(
            "INSERT OR REPLACE INTO prices (model, valid_from, input, output) VALUES ('claude-sonnet-4-5', 5, 9.0, 9.0)",
            [],
        )
        .unwrap();
        let wrote = sync_prices(&conn, &test_catalog(2e-6)).unwrap();
        assert!(wrote);
        assert_eq!(
            stored(&conn),
            vec![
                ("claude-sonnet-4-5".into(), 0, 3.0, Some(200_000), Some(6.0)),
                ("gpt-x-preview".into(), 0, 2.0, None, None),
            ]
        );
        assert!((stored_cost(&conn, "b") - 2.0).abs() < 1e-9);
        let tier = (150_001.0 * 6.0 + 50_000.0 * 0.6) / 1e6;
        assert!(
            (stored_cost(&conn, "a") - tier).abs() < 1e-9,
            "tramo aplicado"
        );
        assert_eq!(stored_cost(&conn, "c"), 0.0, "kimi-k2 sigue sin precio");
        assert_cost_matches_book(&conn);
    }

    #[test]
    fn sincronizar_actualiza_las_filas_distintas() {
        let conn = db::open_in_memory().unwrap();
        used_models(&conn);
        sync_prices(&conn, &test_catalog(2e-6)).unwrap();
        conn.execute(
            "UPDATE prices SET output = 99 WHERE model = 'gpt-x-preview'",
            [],
        )
        .unwrap();
        assert!(sync_prices(&conn, &test_catalog(2e-6)).unwrap());
        let output: f64 = conn
            .query_row(
                "SELECT output FROM prices WHERE model = 'gpt-x-preview'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!((output - 8.0).abs() < 1e-9);
    }

    #[test]
    fn refresco_sin_cambios_no_escribe_ni_recalcula() {
        let conn = db::open_in_memory().unwrap();
        used_models(&conn);
        sync_prices(&conn, &test_catalog(2e-6)).unwrap();
        spy(&conn);
        let changes = conn.total_changes();
        assert!(!sync_prices(&conn, &test_catalog(2e-6)).unwrap());
        assert_eq!(conn.total_changes(), changes);
        let pending: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM calls WHERE has_price IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(pending, 0);
        assert_eq!(spied(&conn), (vec![], 0));
    }

    #[test]
    fn un_precio_nuevo_del_catalogo_recalcula_solo_ese_modelo() {
        let conn = db::open_in_memory().unwrap();
        used_models(&conn);
        sync_prices(&conn, &test_catalog(2e-6)).unwrap();
        spy(&conn);
        assert!(sync_prices(&conn, &test_catalog(4e-6)).unwrap());
        assert_eq!(spied(&conn), (vec![("gpt-x-preview".to_string(), 1)], 1));
        assert!((stored_cost(&conn, "b") - 4.0).abs() < 1e-9);
    }

    /// `q` con precio facturable y, a precio cero, `ollama/llama3.1:8b` (como las filas de
    /// LiteLLM para Ollama) y `gratis-x`.
    fn catalog_with_local_candidates() -> catalog::Catalog {
        catalog::parse_litellm(
            r#"{"q": {"input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6},
                "ollama/llama3.1:8b": {"input_cost_per_token": 0, "output_cost_per_token": 0},
                "gratis-x": {"input_cost_per_token": 0, "output_cost_per_token": 0}}"#,
            catalog::Origin::Litellm,
        )
        .unwrap()
    }

    /// Llamadas de un local con etiqueta que resuelve a precio cero, de uno con huella GGUF sin
    /// entrada en el catálogo, de una variante `:thinking` con precio y de un modelo desconocido.
    fn local_and_paid_calls(conn: &Connection) {
        insert_call(conn, "l1", "llama3.1:8b", 1_000_000, 1_000);
        insert_call(conn, "l2", "phi-3-gguf", 1_000, 1_000);
        insert_call(conn, "p", "q:thinking", 1_000_000, 0);
        insert_call(conn, "u", "modelo-inventado", 10, 10);
        conn.execute_batch(
            "UPDATE calls SET cost_reported = 0.42, cache_read = 5000, cache_write = 300,
                              cache_write_1h = 100 WHERE message_id = 'l1';",
        )
        .unwrap();
        sync_prices(conn, &catalog_with_local_candidates()).unwrap();
    }

    type StoredCost = (bool, f64, f64);

    fn call_cost(conn: &Connection, id: &str) -> StoredCost {
        conn.query_row(
            "SELECT has_price, cost_usd, cache_savings_usd FROM call_costs WHERE message_id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
    }

    #[test]
    fn normalizar_conserva_la_etiqueta_y_la_cuantizacion() {
        for (raw, expected) in [
            ("ollama/Llama3.1:8B", "llama3.1:8b"),
            ("qwen3.6:35b-a3b-bf16", "qwen3.6:35b-a3b-bf16"),
            (
                "lmstudio/Mistral-7B-Instruct-Q4_K_M",
                "mistral-7b-instruct-q4_k_m",
            ),
            ("phi-3-gguf", "phi-3-gguf"),
        ] {
            assert_eq!(normalize_model(raw), expected, "{raw}");
        }
    }

    #[test]
    fn un_modelo_local_cuesta_cero_aunque_reporte_coste() {
        let conn = db::open_in_memory().unwrap();
        local_and_paid_calls(&conn);
        assert_eq!(call_cost(&conn, "l1"), (true, 0.0, 0.0));
        assert_eq!(call_cost(&conn, "l2"), (true, 0.0, 0.0));
    }

    #[test]
    fn un_modelo_local_se_materializa_con_tarifas_a_cero_y_sin_tramo() {
        let conn = db::open_in_memory().unwrap();
        local_and_paid_calls(&conn);
        let prices = stored_prices(&conn).unwrap();
        for model in ["llama3.1:8b", "phi-3-gguf"] {
            assert_eq!(
                prices.get(&(model.to_string(), 0)),
                Some(&([0.0; 5], None)),
                "{model}"
            );
        }
        assert!(!prices.contains_key(&("modelo-inventado".to_string(), 0)));
    }

    #[test]
    fn con_precio_facturable_en_el_catalogo_no_es_local() {
        let conn = db::open_in_memory().unwrap();
        local_and_paid_calls(&conn);
        let (has_price, cost, _) = call_cost(&conn, "p");
        assert!(has_price);
        assert!((cost - 1.0).abs() < 1e-9);
    }

    #[test]
    fn materializar_un_local_en_la_ingesta_da_tarifas_a_cero() {
        let conn = db::open_in_memory().unwrap();
        let catalog = catalog_with_local_candidates();
        assert_eq!(
            materialize_price(&conn, "phi-3-gguf", &catalog).unwrap(),
            Some(([0.0; 5], None))
        );
        assert_eq!(
            materialize_price(&conn, "llama3.1:8b", &catalog).unwrap(),
            Some(([0.0; 5], None))
        );
        assert_eq!(
            materialize_price(&conn, "modelo-inventado", &catalog).unwrap(),
            None
        );
    }

    fn report(conn: &Connection, id: &str, cost: f64) {
        conn.execute(
            "UPDATE calls SET cost_reported = ?2 WHERE message_id = ?1",
            params![id, cost],
        )
        .unwrap();
    }

    fn source_of(conn: &Connection, catalog: &catalog::Catalog, model: &str) -> String {
        list_prices(conn, &Filter::default(), catalog)
            .unwrap()
            .into_iter()
            .find(|r| r.model == model)
            .unwrap()
            .source
    }

    /// Gratuitos por nombre (`big-pickle` aunque reporte coste, `:free`) o por coste reportado
    /// 0 (`zen-x`), un local que también reporta 0, un modelo con precio en el catálogo que el
    /// agente reporta a 0 y uno desconocido con coste.
    fn free_and_paid_calls(conn: &Connection) {
        insert_call(conn, "bp", "big-pickle", 1_000_000, 1_000);
        insert_call(conn, "bp2", "big-pickle", 10, 0);
        insert_call(conn, "or", "deepseek-r1:free", 1_000_000, 0);
        insert_call(conn, "z", "zen-x", 1_000_000, 1_000);
        insert_call(conn, "l", "llama3.1:8b", 1_000_000, 0);
        insert_call(conn, "q", "q", 1_000_000, 0);
        insert_call(conn, "u", "modelo-inventado", 10, 10);
        for (id, cost) in [
            ("bp", 0.0),
            ("bp2", 0.3),
            ("z", 0.0),
            ("l", 0.0),
            ("q", 0.0),
            ("u", 0.5),
        ] {
            report(conn, id, cost);
        }
        sync_prices(conn, &catalog_with_local_candidates()).unwrap();
    }

    #[test]
    fn un_modelo_gratuito_cuesta_cero_con_precio() {
        let conn = db::open_in_memory().unwrap();
        free_and_paid_calls(&conn);
        for id in ["bp", "bp2", "or", "z"] {
            assert_eq!(call_cost(&conn, id), (true, 0.0, 0.0), "{id}");
        }
        assert_eq!(call_cost(&conn, "u"), (true, 0.5, 0.0));
    }

    #[test]
    fn el_precio_facturable_del_catalogo_gana_al_coste_reportado_cero() {
        let conn = db::open_in_memory().unwrap();
        free_and_paid_calls(&conn);
        assert_eq!(call_cost(&conn, "q"), (true, 1.0, 0.0));
        assert_eq!(
            source_of(&conn, &catalog_with_local_candidates(), "q"),
            "litellm"
        );
    }

    #[test]
    fn listado_con_el_origen_gratuito() {
        let conn = db::open_in_memory().unwrap();
        free_and_paid_calls(&conn);
        let catalog = catalog_with_local_candidates();
        for (model, expected) in [
            ("big-pickle", "free"),
            ("deepseek-r1:free", "free"),
            ("zen-x", "free"),
            ("llama3.1:8b", "local"),
            ("modelo-inventado", "reported"),
        ] {
            assert_eq!(source_of(&conn, &catalog, model), expected, "{model}");
        }
        let prices: HashMap<String, ModelPrice> = current_prices(&conn).unwrap();
        assert_eq!(prices.get("zen-x"), Some(&([0.0; 5], None)));
        assert_eq!(prices.get("big-pickle"), Some(&([0.0; 5], None)));
    }

    #[test]
    fn deja_de_ser_gratuito_si_una_llamada_reporta_coste() {
        let conn = db::open_in_memory().unwrap();
        free_and_paid_calls(&conn);
        insert_call(&conn, "z2", "zen-x", 10, 0);
        report(&conn, "z2", 0.25);
        let catalog = catalog_with_local_candidates();
        sync_prices(&conn, &catalog).unwrap();
        assert_eq!(source_of(&conn, &catalog, "zen-x"), "reported");
        assert!(!current_prices(&conn).unwrap().contains_key("zen-x"));
        assert_eq!(call_cost(&conn, "z2"), (true, 0.25, 0.0));
    }

    #[test]
    fn gratuito_por_coste_reportado_antes_de_sincronizar() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "z", "zen-x", 10, 10);
        report(&conn, "z", 0.0);
        assert_eq!(
            source_of(&conn, &catalog_with_local_candidates(), "zen-x"),
            "free"
        );
    }

    #[test]
    fn materializar_en_la_ingesta_un_gratuito_por_nombre() {
        let conn = db::open_in_memory().unwrap();
        let catalog = catalog_with_local_candidates();
        assert_eq!(
            materialize_price(&conn, "big-pickle", &catalog).unwrap(),
            Some(([0.0; 5], None))
        );
        assert_eq!(materialize_price(&conn, "zen-x", &catalog).unwrap(), None);
    }

    #[test]
    fn listado_con_el_origen_local() {
        let conn = db::open_in_memory().unwrap();
        local_and_paid_calls(&conn);
        let rows =
            list_prices(&conn, &Filter::default(), &catalog_with_local_candidates()).unwrap();
        let sources: Vec<(&str, &str)> = rows
            .iter()
            .map(|r| (r.model.as_str(), r.source.as_str()))
            .collect();
        assert_eq!(
            sources,
            vec![
                ("modelo-inventado", "missing"),
                ("llama3.1:8b", "local"),
                ("phi-3-gguf", "local"),
                ("q:thinking", "litellm"),
            ]
        );
        assert_eq!((rows[1].prices, rows[1].cost_usd), (Some([0.0; 5]), 0.0));
    }

    #[test]
    fn un_precio_cero_del_catalogo_sin_huellas_locales_conserva_su_origen() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "g", "gratis-x", 10, 10);
        let catalog = catalog_with_local_candidates();
        sync_prices(&conn, &catalog).unwrap();
        let rows = list_prices(&conn, &Filter::default(), &catalog).unwrap();
        assert_eq!(rows[0].source, "litellm");
        assert_eq!(call_cost(&conn, "g"), (true, 0.0, 0.0));
    }

    #[test]
    fn el_libro_de_precios_calcula_lo_mismo_que_la_formula_sql_para_un_local() {
        let conn = db::open_in_memory().unwrap();
        local_and_paid_calls(&conn);
        let stored = assert_same_bits(&conn);
        let local = stored.iter().find(|r| r.0 == "l1").unwrap();
        assert_eq!((local.1, local.2, local.3), (true, 0.0, 0.0));
    }
}
