//! Tabla de precios embebida (USD por millón de tokens) y normalización de nombres de modelo.
//!
//! Los precios de Claude salen de la tabla oficial de modelos (revisada el 2026-12-04);
//! escritura de caché = 1,25× entrada (5 min) y 2× entrada (1 h), salvo que la propia tabla
//! marque otro multiplicador de lectura de caché (p. ej. Opus 5.5 y Sonnet 5.5 van a 0,05×,
//! Fable y Mythos 5.1 y 5.2 a 0,025×, el resto al 0,1× estándar). Los de OpenAI salen de su
//! página de precios oficial (misma revisión); los Codex ya no comparten precio con su
//! modelo base (gpt-5.3-codex cuesta más que gpt-5.3) y las variantes `-codex` antiguas ya no
//! salen en ella, así que conservan su último precio conocido. Desde GPT-5.6 la escritura en
//! caché se cobra (1,25× la entrada a 30 min, 2,5× a 12 h); Codex no separa ambas en sus logs,
//! así que se usa la de 30 min en la columna de 5 min. Claude Haiku 5.5 sube sus precios ×5
//! pasados los 100K tokens de prompt, y los GPT desde el 5.4 (salvo mini y nano) tienen un
//! recargo pasados los 272K tokens de entrada; esta tabla no modela precios por tramos de
//! contexto. Los de Gemini
//! son aproximados. Una fase posterior los actualizará desde LiteLLM sin reimportar.

pub mod aliases;
pub mod catalog;
pub mod http;
pub mod source;

use crate::providers::CallRec;
use crate::queries::Filter;
use crate::settings::PriceOverride;
use anyhow::Result;
use catalog::Rates;
use rusqlite::{params, params_from_iter, Connection};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

/// (modelo, entrada, salida, lectura de caché, escritura 5 min, escritura 1 h)
pub const DEFAULT_PRICES: &[(&str, f64, f64, f64, f64, f64)] = &[
    ("claude-fable-5-2", 8.0, 40.0, 0.20, 10.0, 16.0),
    ("claude-fable-5-1", 10.0, 50.0, 0.25, 12.5, 20.0),
    ("claude-fable-5", 10.0, 50.0, 1.0, 12.5, 20.0),
    ("claude-mythos-5-2", 8.0, 40.0, 0.20, 10.0, 16.0),
    ("claude-mythos-5-1", 10.0, 50.0, 0.25, 12.5, 20.0),
    ("claude-mythos-5", 10.0, 50.0, 1.0, 12.5, 20.0),
    ("claude-opus-5-5", 4.0, 20.0, 0.20, 5.0, 8.0),
    ("claude-opus-5", 5.0, 25.0, 0.5, 6.25, 10.0),
    ("claude-opus-4-8", 5.0, 25.0, 0.5, 6.25, 10.0),
    ("claude-opus-4-7", 5.0, 25.0, 0.5, 6.25, 10.0),
    ("claude-opus-4-6", 5.0, 25.0, 0.5, 6.25, 10.0),
    ("claude-opus-4-5", 5.0, 25.0, 0.5, 6.25, 10.0),
    ("claude-opus-4-1", 15.0, 75.0, 1.5, 18.75, 30.0),
    ("claude-opus-4", 15.0, 75.0, 1.5, 18.75, 30.0),
    ("claude-sonnet-5-5", 2.0, 10.0, 0.1, 2.5, 4.0),
    ("claude-sonnet-5", 2.0, 10.0, 0.2, 2.5, 4.0),
    ("claude-sonnet-4-6", 3.0, 15.0, 0.3, 3.75, 6.0),
    ("claude-sonnet-4-5", 3.0, 15.0, 0.3, 3.75, 6.0),
    ("claude-sonnet-4", 3.0, 15.0, 0.3, 3.75, 6.0),
    ("claude-haiku-5-5", 0.10, 0.50, 0.01, 0.125, 0.20),
    ("claude-haiku-4-5", 1.0, 5.0, 0.1, 1.25, 2.0),
    ("claude-3-5-haiku", 0.8, 4.0, 0.08, 1.0, 1.6),
    // Familia GPT-6 y GPT-5.6 (precio estándar, contexto corto; tabla oficial de diciembre de 2026).
    // Desde GPT-5.6 la escritura en caché sí se cobra (1,25× la entrada); antes era gratis.
    ("gpt-6.2-astra", 8.0, 40.0, 0.40, 10.0, 0.0),
    ("gpt-6.2-sol", 2.0, 10.0, 0.10, 2.5, 0.0),
    ("gpt-6-astra", 10.0, 50.0, 1.0, 12.5, 0.0),
    ("gpt-6.1-sol", 2.0, 10.0, 0.10, 2.5, 0.0),
    ("gpt-6.1-terra", 1.0, 5.0, 0.05, 1.25, 0.0),
    ("gpt-6-sol", 2.0, 10.0, 0.2, 2.5, 0.0),
    ("gpt-6-luna", 0.10, 0.50, 0.01, 0.125, 0.0),
    ("gpt-5.6-sol", 5.0, 30.0, 0.50, 6.25, 0.0),
    ("gpt-5.6-terra", 2.0, 12.0, 0.20, 2.5, 0.0),
    ("gpt-5.6-luna", 0.20, 1.20, 0.02, 0.25, 0.0),
    ("gpt-5", 1.25, 10.0, 0.125, 0.0, 0.0),
    ("gpt-5-codex", 1.25, 10.0, 0.125, 0.0, 0.0),
    ("gpt-5.1", 1.25, 10.0, 0.125, 0.0, 0.0),
    ("gpt-5.1-codex", 1.25, 10.0, 0.125, 0.0, 0.0),
    ("gpt-5.1-codex-max", 1.25, 10.0, 0.125, 0.0, 0.0),
    ("gpt-5.1-codex-mini", 0.25, 2.0, 0.025, 0.0, 0.0),
    ("gpt-5.2-codex", 1.25, 10.0, 0.125, 0.0, 0.0),
    ("gpt-5.3-codex", 1.75, 14.0, 0.175, 0.0, 0.0),
    ("gpt-5.5-pro", 30.0, 180.0, 0.0, 0.0, 0.0),
    ("gpt-5.5", 5.0, 30.0, 0.5, 0.0, 0.0),
    ("gpt-5.4-pro", 30.0, 180.0, 0.0, 0.0, 0.0),
    ("gpt-5.4", 2.5, 15.0, 0.25, 0.0, 0.0),
    ("gpt-5.4-mini", 0.75, 4.5, 0.075, 0.0, 0.0),
    ("gpt-5.4-nano", 0.20, 1.25, 0.02, 0.0, 0.0),
    ("gpt-5.2-pro", 21.0, 168.0, 0.0, 0.0, 0.0),
    ("gpt-5.2", 1.75, 14.0, 0.175, 0.0, 0.0),
    ("gpt-5-pro", 15.0, 120.0, 0.0, 0.0, 0.0),
    ("gpt-5-mini", 0.25, 2.0, 0.025, 0.0, 0.0),
    ("gpt-5-nano", 0.05, 0.4, 0.005, 0.0, 0.0),
    ("o3-pro", 20.0, 80.0, 0.0, 0.0, 0.0),
    ("o3", 2.0, 8.0, 0.5, 0.0, 0.0),
    ("o3-mini", 1.1, 4.4, 0.55, 0.0, 0.0),
    ("o4-mini", 1.1, 4.4, 0.275, 0.0, 0.0),
    ("codex-mini-latest", 1.5, 6.0, 0.375, 0.0, 0.0),
    ("gemini-2.5-pro", 1.25, 10.0, 0.31, 0.0, 0.0),
    ("gemini-2.5-flash", 0.30, 2.50, 0.075, 0.0, 0.0),
    ("gemini-2.5-flash-lite", 0.10, 0.40, 0.025, 0.0, 0.0),
    ("gemini-3-pro-preview", 2.0, 12.0, 0.20, 0.0, 0.0),
    ("gemini-3-pro", 2.0, 12.0, 0.20, 0.0, 0.0),
    ("gemini-3-flash", 0.50, 3.0, 0.05, 0.0, 0.0),
    ("gemini-3.8-flash", 0.75, 3.75, 0.075, 0.0, 0.0),
];

/// Inserta los precios por defecto.
fn insert_defaults(tx: &Connection) -> Result<()> {
    let mut insert = tx.prepare(
        "INSERT INTO prices (model, valid_from, input, output, cache_read, cache_write, cache_write_1h)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (model, i, o, cr, cw, cw1h) in DEFAULT_PRICES {
        insert.execute(params![model, 0, i, o, cr, cw, cw1h])?;
    }
    Ok(())
}

/// Carga los precios por defecto si la tabla está vacía.
pub fn seed_if_empty(conn: &Connection) -> Result<()> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM prices", [], |r| r.get(0))?;
    if n > 0 {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    insert_defaults(&tx)?;
    tx.commit()?;
    Ok(())
}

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
type ModelPrice = (Rates, Option<(i64, Rates)>);

impl PriceBook {
    pub fn load(conn: &Connection) -> Result<Self> {
        let mut stmt = conn.prepare_cached(
            "SELECT model, input, output, cache_read, cache_write, cache_write_1h, tier_threshold,
                    tier_input, tier_output, tier_cache_read, tier_cache_write, tier_cache_write_1h
             FROM prices",
        )?;
        let by_model = stmt
            .query_map([], |r| {
                let base = [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?];
                let tier = match r.get::<_, Option<i64>>(6)? {
                    Some(threshold) => Some((
                        threshold,
                        [r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?],
                    )),
                    None => None,
                };
                Ok((r.get(0)?, (base, tier)))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Self { by_model })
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

/// Precio de un modelo desde una fecha: `[entrada, salida, lectura caché, escritura 5 min, 1 h]`.
type PriceTable = BTreeMap<(String, i64), [f64; 5]>;

/// Precios por defecto con los del usuario encima: cada precio del usuario sustituye a todos los
/// del modelo (para todas las fechas).
fn effective_prices(overrides: &[PriceOverride]) -> PriceTable {
    let mut table: PriceTable = DEFAULT_PRICES
        .iter()
        .map(|(m, i, o, cr, cw, cw1h)| ((m.to_string(), 0), [*i, *o, *cr, *cw, *cw1h]))
        .collect();
    for p in overrides {
        let model = normalize_model(&p.model);
        table.retain(|(m, _), _| *m != model);
        table.insert(
            (model, 0),
            [
                p.input,
                p.output,
                p.cache_read,
                p.cache_write,
                p.cache_write_1h,
            ],
        );
    }
    table
}

fn stored_prices(conn: &Connection) -> Result<PriceTable> {
    let mut stmt = conn.prepare(
        "SELECT model, valid_from, input, output, cache_read, cache_write, cache_write_1h FROM prices",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            (r.get(0)?, r.get(1)?),
            [r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?],
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Deja en `prices` los precios por defecto con los del usuario encima, tocando solo las filas
/// que cambian: los disparadores dejan pendiente el coste de las llamadas de esos modelos y
/// `derived::refresh` lo recalcula en la misma transacción.
#[tracing::instrument(level = "debug", skip_all)]
pub fn apply_overrides(conn: &Connection, overrides: &[PriceOverride]) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    let want = effective_prices(overrides);
    let have = stored_prices(&tx)?;
    for (model, from) in have.keys().filter(|k| !want.contains_key(*k)) {
        tx.prepare_cached("DELETE FROM prices WHERE model = ?1 AND valid_from = ?2")?
            .execute(params![model, from])?;
    }
    for ((model, from), p) in &want {
        let sql = match have.get(&(model.clone(), *from)) {
            Some(old) if old == p => continue,
            Some(_) => {
                "UPDATE prices SET input = ?3, output = ?4, cache_read = ?5, cache_write = ?6,
                   cache_write_1h = ?7 WHERE model = ?1 AND valid_from = ?2"
            }
            None => {
                "INSERT INTO prices (model, valid_from, input, output, cache_read, cache_write, cache_write_1h)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
            }
        };
        tx.prepare_cached(sql)?
            .execute(params![model, from, p[0], p[1], p[2], p[3], p[4]])?;
    }
    crate::derived::refresh(&tx)?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PriceRow {
    pub model: String,
    /// `[entrada, salida, lectura caché, escritura 5 min, escritura 1 h]`; `None` si no hay precio.
    pub prices: Option<[f64; 5]>,
    /// `default`, `edited`, `reported` (coste del agente) o `missing`.
    pub source: String,
    /// Llamadas y coste en el filtro (0 si el modelo no se usó).
    pub calls: i64,
    pub cost_usd: f64,
    /// El modelo se ha usado alguna vez desde OpenCode, dentro o fuera del filtro.
    pub opencode: bool,
}

/// Modelos usados en el filtro (sin precio primero, luego por llamadas) y después el resto con precio.
#[tracing::instrument(level = "debug", skip_all)]
pub fn list_prices(
    conn: &Connection,
    f: &Filter,
    overrides: &[PriceOverride],
) -> Result<Vec<PriceRow>> {
    let edited: HashSet<String> = overrides
        .iter()
        .map(|p| normalize_model(&p.model))
        .collect();
    let mut table: HashMap<String, [f64; 5]> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT model, input, output, cache_read, cache_write, cache_write_1h FROM prices p
         WHERE valid_from = (SELECT MAX(valid_from) FROM prices WHERE model = p.model)",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        table.insert(
            r.get(0)?,
            [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?],
        );
    }
    let source = |model: &str, reported: bool| -> &'static str {
        if edited.contains(model) {
            "edited"
        } else if table.contains_key(model) {
            "default"
        } else if reported {
            "reported"
        } else {
            "missing"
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
                source: source(&model, reported).to_string(),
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
    let seen: HashSet<String> = used.iter().map(|r| r.model.clone()).collect();
    let mut rest: Vec<PriceRow> = table
        .iter()
        .filter(|(m, _)| !seen.contains(*m))
        .map(|(m, p)| PriceRow {
            model: m.clone(),
            prices: Some(*p),
            source: source(m, false).to_string(),
            calls: 0,
            cost_usd: 0.0,
            opencode: opencode.contains(m),
        })
        .collect();
    rest.sort_by(|a, b| a.model.cmp(&b.model));
    used.extend(rest);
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

    fn cost(conn: &Connection, id: &str) -> f64 {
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
        insert_call(&conn, "r", "big-pickle", 1000, 10);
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
        assert!((cost(&conn, "c") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn la_base_nueva_trae_precios_de_claude() {
        let conn = db::open_in_memory().unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM prices WHERE model LIKE 'claude-%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(n >= 10);
    }

    #[test]
    fn las_entradas_manuales_y_el_catalogo_de_pruebas_conservan_la_tabla_anterior() {
        for json in [
            include_str!("../../../scripts/pricing-manual.json"),
            include_str!("../../tests/data/catalogo-pruebas.json"),
        ] {
            let catalog = catalog::parse_litellm(json, catalog::Origin::Manual).unwrap();
            assert_eq!(catalog.len(), DEFAULT_PRICES.len());
            for (model, i, o, cr, cw, _) in DEFAULT_PRICES {
                let rates = catalog.get(model).unwrap().rates;
                for (got, want) in rates.iter().zip([i, o, cr, cw]) {
                    assert!((got - want).abs() < 1e-9, "{model}: {rates:?}");
                }
            }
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

    fn price(model: &str, input: f64) -> PriceOverride {
        PriceOverride {
            model: model.into(),
            input,
            output: 0.0,
            cache_read: 0.0,
            cache_write: 0.0,
            cache_write_1h: 0.0,
        }
    }

    #[test]
    fn precio_del_usuario_completa_y_sustituye() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "a", "kimi-k2", 1_000_000, 0);
        insert_call(&conn, "b", "claude-sonnet-4-5", 1_000_000, 0);
        assert_eq!(cost(&conn, "a"), 0.0);
        apply_overrides(
            &conn,
            &[price("kimi-k2", 1.0), price("claude-sonnet-4-5", 2.0)],
        )
        .unwrap();
        assert!(
            (cost(&conn, "a") - 1.0).abs() < 1e-9,
            "modelo sin precio completado"
        );
        assert!(
            (cost(&conn, "b") - 2.0).abs() < 1e-9,
            "sustituye al de por defecto"
        );
        // Restablecer: sin precios del usuario vuelve el de por defecto (3 USD) y kimi a 0.
        apply_overrides(&conn, &[]).unwrap();
        assert!((cost(&conn, "b") - 3.0).abs() < 1e-9);
        assert_eq!(cost(&conn, "a"), 0.0);
    }

    #[test]
    fn listado_de_precios_con_origen() {
        let conn = db::open_in_memory().unwrap();
        insert_call(&conn, "a", "kimi-k2", 10, 0);
        insert_call(&conn, "b", "claude-sonnet-4-5", 10, 0);
        insert_call(&conn, "c", "claude-sonnet-4-5", 10, 0);
        insert_call(&conn, "d", "big-pickle", 10, 0);
        conn.execute(
            "UPDATE calls SET cost_reported = 0.01 WHERE message_id = 'd'",
            [],
        )
        .unwrap();
        let overrides = [price("claude-haiku-4-5", 0.5)];
        apply_overrides(&conn, &overrides).unwrap();
        let rows = list_prices(&conn, &Filter::default(), &overrides).unwrap();
        let by = |m: &str| rows.iter().find(|r| r.model == m).unwrap();
        assert_eq!(rows[0].model, "kimi-k2", "sin precio, primero");
        assert_eq!(by("kimi-k2").source, "missing");
        assert_eq!(by("big-pickle").source, "reported");
        assert_eq!(
            (
                by("claude-sonnet-4-5").source.as_str(),
                by("claude-sonnet-4-5").calls
            ),
            ("default", 2)
        );
        assert_eq!(by("claude-haiku-4-5").source, "edited");
        assert_eq!(by("claude-haiku-4-5").prices.unwrap()[0], 0.5);
        assert!(
            rows.len() > 4,
            "incluye también los modelos con precio no usados"
        );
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
        crate::derived::refresh(&conn).unwrap();
        // El filtro deja fuera la llamada a Gemini: el indicador no depende del periodo.
        let filter = Filter {
            from: Some(4000),
            ..Default::default()
        };
        let rows = list_prices(&conn, &filter, &[]).unwrap();
        let by = |m: &str| rows.iter().find(|r| r.model == m).unwrap();
        assert!(by("big-pickle").opencode);
        assert_eq!(by("gemini-2.5-pro").calls, 0);
        assert!(by("gemini-2.5-pro").opencode, "usado fuera del filtro");
        assert!(!by("claude-sonnet-4-5").opencode, "solo desde otro agente");
        assert!(!by("gpt-5").opencode, "sin usar");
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
    }

    #[test]
    fn el_coste_guardado_es_el_de_la_formula_de_la_vista_0004() {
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
        spy(&conn);
        apply_overrides(&conn, &[]).unwrap();
        assert_eq!(spied(&conn), (vec![], 0));
        let overrides = [price("claude-sonnet-4-5", 2.0), price("kimi-k2", 1.0)];
        apply_overrides(&conn, &overrides).unwrap();
        assert_eq!(
            spied(&conn).0,
            vec![("claude-sonnet-4-5".to_string(), 3)],
            "solo el modelo cambiado (kimi no tiene llamadas)"
        );
        apply_overrides(&conn, &overrides).unwrap();
        assert_eq!(spied(&conn), (vec![], 0), "los mismos precios del usuario");
        assert_cost_matches_book(&conn);
    }

    #[test]
    fn un_precio_por_defecto_distinto_recalcula_solo_ese_modelo() {
        let conn = db::open_in_memory().unwrap();
        varied_calls(&conn);
        // Caché de una versión con otro precio por defecto de Haiku y sin el de Opus 4.5.
        conn.execute_batch(
            "UPDATE prices SET input = 99 WHERE model = 'claude-haiku-4-5';
             DELETE FROM prices WHERE model = 'claude-opus-4-5';",
        )
        .unwrap();
        spy(&conn);
        apply_overrides(&conn, &[]).unwrap();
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
}
