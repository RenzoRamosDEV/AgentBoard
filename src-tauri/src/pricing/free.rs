//! Modelos gratuitos de un proveedor de pago (p. ej. OpenCode Zen u OpenRouter): por su nombre
//! o porque el agente reporta coste 0 en todas sus llamadas con tokens.

use anyhow::Result;
use rusqlite::Connection;
use std::collections::HashSet;

/// Gratuitos conocidos de OpenCode Zen que no llevan el sufijo `-free`.
const KNOWN_FREE: [&str; 1] = ["big-pickle"];

/// Sufijo `-free` (OpenCode Zen) o `:free` (OpenRouter), o un gratuito conocido.
pub fn looks_like_free_model(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.ends_with("-free") || name.ends_with(":free") || KNOWN_FREE.contains(&name.as_str())
}

/// Modelos con alguna llamada con tokens y coste reportado exactamente 0 en todas ellas.
pub fn reported_free_models(conn: &Connection) -> Result<HashSet<String>> {
    let mut stmt = conn.prepare_cached(
        "SELECT model FROM calls
         WHERE input_tokens + output_tokens + cache_read + cache_write > 0
         GROUP BY model
         HAVING MIN(COALESCE(cost_reported, 1) = 0)",
    )?;
    let models = stmt.query_map([], |r| r.get(0))?;
    Ok(models.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn nombres_gratuitos() {
        for (name, expected) in [
            ("big-pickle", true),
            ("BIG-PICKLE", true),
            ("grok-code-free", true),
            ("deepseek-r1:free", true),
            ("Kimi-K2-FREE", true),
            ("-free", true),
            ("free", false),
            ("freestyle", false),
            ("x-free-v2", false),
            ("x_free", false),
            ("big-pickle-2", false),
            ("", false),
        ] {
            assert_eq!(looks_like_free_model(name), expected, "{name}");
        }
    }

    fn call(conn: &Connection, id: &str, model: &str, tokens: [i64; 4], cost: Option<f64>) {
        conn.execute_batch(
            "INSERT OR IGNORE INTO agents VALUES ('a','A','/',0);
             INSERT OR IGNORE INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','a',0,0);",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO calls (message_id, session_id, ts, model, input_tokens, output_tokens,
                                cache_read, cache_write, cost_reported)
             VALUES (?1, 's', 1000, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![id, model, tokens[0], tokens[1], tokens[2], tokens[3], cost],
        )
        .unwrap();
    }

    #[test]
    fn coste_reportado_cero_en_todas_las_llamadas_con_tokens() {
        let conn = db::open_in_memory().unwrap();
        call(&conn, "a1", "cero", [10, 5, 0, 0], Some(0.0));
        call(&conn, "a2", "cero", [3, 0, 0, 0], Some(0.0));
        call(&conn, "b1", "con-coste", [10, 0, 0, 0], Some(0.0));
        call(&conn, "b2", "con-coste", [10, 0, 0, 0], Some(0.01));
        call(&conn, "c1", "sin-reporte", [10, 0, 0, 0], None);
        call(&conn, "c2", "mezcla", [10, 0, 0, 0], Some(0.0));
        call(&conn, "c3", "mezcla", [10, 0, 0, 0], None);
        call(&conn, "d1", "sin-tokens", [0, 0, 0, 0], Some(0.0));
        call(&conn, "e1", "aborto", [10, 0, 0, 0], Some(0.0));
        call(&conn, "e2", "aborto", [0, 0, 0, 0], None);
        call(&conn, "f1", "solo-salida", [0, 1, 0, 0], Some(0.0));
        call(&conn, "g1", "solo-lectura", [0, 0, 1, 0], Some(0.0));
        call(&conn, "h1", "solo-escritura", [0, 0, 0, 1], Some(0.0));
        let mut free: Vec<String> = reported_free_models(&conn).unwrap().into_iter().collect();
        free.sort();
        assert_eq!(
            free,
            [
                "aborto",
                "cero",
                "solo-escritura",
                "solo-lectura",
                "solo-salida"
            ]
        );
    }
}
