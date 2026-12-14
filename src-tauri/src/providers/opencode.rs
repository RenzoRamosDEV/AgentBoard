//! OpenCode guarda todo en SQLite: `~/.local/share/opencode/opencode.db` con `session`,
//! `message` (JSON por mensaje) y `part` (JSON por parte: texto, herramienta, razonamiento…).

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use super::{
    prompt_intent, CallRec, DbInventory, Provider, Record, SessionRec, Source, ToolUseRec, TurnRec,
};
use anyhow::{Context, Result};
use rusqlite::{params, params_from_iter, Connection, OpenFlags, Transaction};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Ventana que se relee antes del cursor en cada lectura incremental (ms).
const OVERLAP_MS: i64 = 2_000;

/// Límite conservador de parámetros SQL por consulta de texto.
const TEXT_BATCH_SIZE: usize = 500;

#[derive(Default)]
pub struct OpenCode {
    roots: Option<Vec<PathBuf>>,
}

impl OpenCode {
    pub fn with_roots(roots: Vec<PathBuf>) -> Self {
        Self { roots: Some(roots) }
    }
}

/// OpenCode sigue XDG en todas las plataformas (también en Windows); `data_dir` queda como
/// compatibilidad con instalaciones que usaran la carpeta nativa del sistema.
pub(crate) fn default_roots(
    xdg_data_home: Option<PathBuf>,
    home: Option<PathBuf>,
    data_dir: Option<PathBuf>,
) -> Vec<PathBuf> {
    super::unique_roots([
        xdg_data_home.map(|d| d.join("opencode")),
        home.map(|h| h.join(".local").join("share").join("opencode")),
        data_dir.map(|d| d.join("opencode")),
    ])
}

/// Nombres de herramienta de OpenCode → los mismos que usa Claude Code, para que la
/// clasificación de actividad y el 1-shot funcionen igual.
fn canonical_tool(name: &str) -> String {
    match name {
        "bash" => "Bash",
        "edit" => "Edit",
        "write" => "Write",
        "read" => "Read",
        "glob" => "Glob",
        "grep" => "Grep",
        "list" => "LS",
        "webfetch" => "WebFetch",
        "websearch" => "WebSearch",
        "task" => "Agent",
        "skill" => "Skill",
        "question" => "AskUserQuestion",
        "todowrite" => "TodoWrite",
        "todoread" => "TodoRead",
        "patch" | "apply_patch" => "Edit",
        other => return other.to_string(),
    }
    .to_string()
}

/// OpenCode nombra sus tools MCP como `<servidor>_<tool>` (ver `toolName()` en su código:
/// concatena servidor y tool con un solo `_`), a diferencia de la convención `mcp__servidor__tool`
/// que usan Claude Code y Codex. Sin reescribirlo, el panel de MCP (que filtra por `mcp__%`)
/// nunca vería estas llamadas. Si `raw` empieza por uno de los servidores configurados en
/// `opencode.jsonc`, lo reescribimos a esa convención común; si no, es una tool nativa normal.
fn resolve_tool_name(raw: &str, mcp_servers: &[String]) -> String {
    for server in mcp_servers {
        if let Some(rest) = raw
            .strip_prefix(server.as_str())
            .and_then(|r| r.strip_prefix('_'))
            .filter(|r| !r.is_empty())
        {
            return format!("mcp__{server}__{rest}");
        }
    }
    canonical_tool(raw)
}

/// Servidores MCP configurados en `~/.config/opencode/opencode.jsonc` (o `.json`), para poder
/// reconocer sus tool calls. Se relee en cada `read_db`: es un fichero pequeño y puede cambiar
/// entre sondeos si el usuario añade o quita servidores.
fn configured_mcp_servers() -> Vec<String> {
    let Some(config_dir) = dirs::config_dir() else {
        return Vec::new();
    };
    for name in ["opencode.jsonc", "opencode.json"] {
        let path = config_dir.join("opencode").join(name);
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let cleaned = strip_trailing_commas(&strip_jsonc_comments(&raw));
        let Ok(value) = serde_json::from_str::<Value>(&cleaned) else {
            continue;
        };
        if let Some(map) = value["mcp"].as_object() {
            return map.keys().cloned().collect();
        }
    }
    Vec::new()
}

/// Quita comentarios `//` y `/* */` de fuera de strings, para poder parsear JSONC con serde_json.
fn strip_jsonc_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    let mut in_string = false;
    let mut escape = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                chars.next();
                for c2 in chars.by_ref() {
                    if c2 == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for c2 in chars.by_ref() {
                    if prev == '*' && c2 == '/' {
                        break;
                    }
                    prev = c2;
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Quita comas finales antes de `}` o `]` (habituales en JSONC), sin tocar las de dentro de strings.
fn strip_trailing_commas(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut in_string = false;
    let mut escape = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// La base de OpenCode, solo para leer.
fn open_read_only(path: &Path) -> Result<Connection> {
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .with_context(|| format!("no se pudo abrir {}", path.display()))
}

impl Provider for OpenCode {
    fn id(&self) -> &'static str {
        "opencode"
    }

    fn name(&self) -> &'static str {
        "OpenCode"
    }

    fn source(&self) -> Source {
        Source::Sqlite
    }

    fn log_roots(&self) -> Vec<PathBuf> {
        if let Some(r) = &self.roots {
            return r.clone();
        }
        default_roots(
            super::env_path("XDG_DATA_HOME"),
            dirs::home_dir(),
            dirs::data_dir(),
        )
    }

    fn installed(&self) -> bool {
        self.log_roots().iter().any(|r| r.is_dir()) || super::on_path("opencode")
    }

    fn matches(&self, path: &Path) -> bool {
        path.file_name().is_some_and(|f| f == "opencode.db")
            && self.log_roots().iter().any(|r| path.starts_with(r))
    }

    fn parse_line(&self, _path: &Path, _line: &str) -> Result<Vec<Record>> {
        Ok(vec![])
    }

    fn read_db(&self, path: &Path, since: i64) -> Result<(Vec<Record>, i64)> {
        read_db_with_servers(path, since, configured_mcp_servers())
    }

    fn db_inventory(&self, path: &Path) -> Result<Option<DbInventory>> {
        let mut conn = open_read_only(path)?;
        let tx = conn.transaction()?;
        let sessions = tx
            .prepare("SELECT id FROM session")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let newest: Option<i64> = tx.query_row(
            "SELECT MAX(t) FROM (SELECT MAX(time_updated) AS t FROM session
               UNION ALL SELECT MAX(time_updated) FROM message
               UNION ALL SELECT MAX(time_updated) FROM part)",
            [],
            |r| r.get(0),
        )?;
        tx.commit()?;
        Ok(Some(DbInventory {
            sessions,
            newest: newest.unwrap_or(0),
        }))
    }
}

fn read_db_with_servers(
    path: &Path,
    since: i64,
    mut mcp_servers: Vec<String>,
) -> Result<(Vec<Record>, i64)> {
    mcp_servers.sort_by_key(|server| std::cmp::Reverse(server.len()));
    let mut conn = open_read_only(path)?;
    let tx = conn.transaction()?;
    let records = read_records(&tx, since, &mcp_servers)?;
    tx.commit()?;
    Ok(records)
}

fn read_records(
    tx: &Transaction<'_>,
    since: i64,
    mcp_servers: &[String],
) -> Result<(Vec<Record>, i64)> {
    let mut out = Vec::new();
    let mut cursor = since;
    // Se relee un poco antes del cursor: OpenCode puede escribir otra fila con el mismo
    // `time_updated` justo después de nuestra lectura (p. ej. subagentes en paralelo) y con
    // `> cursor` se perdería. Releer es idempotente (todo va por id).
    let from = if since > 0 { since - OVERLAP_MS } else { 0 };
    // Las sesiones que han cambiado por sí mismas también cuentan para el cursor.
    let mut stmt = tx.prepare(
        "SELECT id, directory, parent_id IS NOT NULL, time_created, time_updated
             FROM session WHERE time_updated > ?1 ORDER BY rowid",
    )?;
    for row in stmt.query_map([from], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, bool>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, i64>(4)?,
        ))
    })? {
        let (id, dir, child, created, updated) = row?;
        cursor = cursor.max(updated);
        out.push(Record::Session(SessionRec {
            id,
            cwd: Some(dir),
            git_branch: None,
            ts: created,
            is_subagent: child,
        }));
    }

    // El LEFT JOIN conserva el avance del cursor para mensajes huérfanos.
    let mut stmt = tx.prepare(
        "SELECT m.id, m.session_id, m.time_created, m.time_updated, m.data,
                    s.directory, s.parent_id IS NOT NULL, s.time_created
             FROM message m LEFT JOIN session s ON s.id = m.session_id
             WHERE m.time_updated > ?1 ORDER BY m.time_created",
    )?;
    let mut rows = stmt.query([from])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let session_id: String = row.get(1)?;
        let created: i64 = row.get(2)?;
        let updated: i64 = row.get(3)?;
        let data: String = row.get(4)?;
        cursor = cursor.max(updated);
        let Ok(d) = serde_json::from_str::<Value>(&data) else {
            continue;
        };
        let Some(dir) = row.get::<_, Option<String>>(5)? else {
            continue;
        };
        let child: bool = row.get(6)?;
        let session_created: i64 = row.get(7)?;
        out.push(Record::Session(SessionRec {
            id: session_id.clone(),
            cwd: Some(dir),
            git_branch: None,
            ts: created.min(session_created),
            is_subagent: child,
        }));
        match d["role"].as_str() {
            Some("assistant") => {
                let model = format!(
                    "{}/{}",
                    d["providerID"].as_str().unwrap_or(""),
                    d["modelID"].as_str().unwrap_or("")
                );
                let t = &d["tokens"];
                let n = |v: &Value| v.as_i64().unwrap_or(0);
                out.push(Record::Call(CallRec {
                    message_id: id,
                    session_id: session_id.clone(),
                    ts: d["time"]["created"].as_i64().unwrap_or(created),
                    model: crate::pricing::normalize_model(model.trim_start_matches('/')),
                    input_tokens: n(&t["input"]),
                    output_tokens: n(&t["output"]) + n(&t["reasoning"]),
                    cache_read: n(&t["cache"]["read"]),
                    cache_write: n(&t["cache"]["write"]),
                    cache_write_1h: 0,
                    reasoning_tokens: n(&t["reasoning"]),
                    activity: None,
                    is_sidechain: child,
                    agent_id: child.then(|| session_id.clone()),
                    cost_reported: d["cost"].as_f64(),
                }));
            }
            Some("user") if !child => {
                out.push(Record::Turn(TurnRec {
                    id,
                    session_id: session_id.clone(),
                    ts: created,
                    intent: None,
                }));
            }
            _ => {}
        }
    }
    fill_prompt_intents(tx, &mut out)?;

    // Partes de herramienta nuevas o actualizadas.
    let mut stmt = tx.prepare("SELECT id, message_id, session_id, time_created, time_updated, data FROM part WHERE time_updated > ?1 ORDER BY time_created")?;
    for row in stmt.query_map(params![from], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, i64>(4)?,
            r.get::<_, String>(5)?,
        ))
    })? {
        let (id, message_id, session_id, created, updated, data) = row?;
        cursor = cursor.max(updated);
        let Ok(d) = serde_json::from_str::<Value>(&data) else {
            continue;
        };
        if d["type"] != "tool" {
            continue;
        }
        let raw = d["tool"].as_str().unwrap_or("?");
        let tool = resolve_tool_name(raw, mcp_servers);
        let input = &d["state"]["input"];
        let target = [
            "command",
            "filePath",
            "file_path",
            "path",
            "pattern",
            "query",
            "url",
            "description",
        ]
        .iter()
        .find_map(|k| input[*k].as_str())
        .map(|s| s.chars().take(500).collect::<String>());
        let detail = match tool.as_str() {
            "Agent" => Some(
                input["subagent_type"]
                    .as_str()
                    .or(input["description"].as_str())
                    .unwrap_or("general-purpose")
                    .to_string(),
            ),
            "Skill" => input["name"]
                .as_str()
                .or(input["skill"].as_str())
                .map(str::to_string),
            _ => None,
        };
        let ts = d["state"]["time"]["start"].as_i64().unwrap_or(created);
        let end = d["state"]["time"]["end"].as_i64();
        let is_error = d["state"]["status"] == "error";
        out.push(Record::ToolUse(ToolUseRec {
            call_id: d["callID"].as_str().unwrap_or(&id).to_string(),
            message_id,
            session_id,
            ts,
            tool,
            target,
            detail,
        }));
        if let Some(end) = end {
            out.push(Record::ToolResult {
                call_id: d["callID"].as_str().unwrap_or(&id).to_string(),
                ts: end,
                is_error,
                agent_id: d["state"]["metadata"]["sessionId"]
                    .as_str()
                    .map(str::to_string),
            });
        }
    }
    Ok((out, cursor))
}

fn fill_prompt_intents(tx: &Transaction<'_>, records: &mut [Record]) -> Result<()> {
    let mut turns: Vec<_> = records
        .iter_mut()
        .filter_map(|record| match record {
            Record::Turn(turn) => Some(turn),
            _ => None,
        })
        .collect();
    for batch in turns.chunks_mut(TEXT_BATCH_SIZE) {
        let placeholders = vec!["?"; batch.len()].join(",");
        // Un turno actualizado puede tener partes de texto anteriores al cursor.
        let mut stmt = tx.prepare_cached(&format!(
            "SELECT message_id, data FROM part WHERE message_id IN ({placeholders})"
        ))?;
        let mut rows = stmt.query(params_from_iter(batch.iter().map(|turn| &turn.id)))?;
        let mut texts: HashMap<String, String> = HashMap::with_capacity(batch.len());
        while let Some(row) = rows.next()? {
            let data: String = row.get(1)?;
            if let Ok(part) = serde_json::from_str::<Value>(&data) {
                if part["type"] == "text" {
                    let id: String = row.get(0)?;
                    texts
                        .entry(id)
                        .or_default()
                        .push_str(part["text"].as_str().unwrap_or(""));
                }
            }
        }
        // Solo se conserva la etiqueta, nunca el texto del prompt.
        for turn in batch {
            turn.intent = texts.get(&turn.id).and_then(|text| prompt_intent(text));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    mod lectura;

    fn inventory_of(sql: &str) -> DbInventory {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("opencode.db");
        let oc = Connection::open(&path).unwrap();
        oc.execute_batch(
            "CREATE TABLE session (id TEXT PRIMARY KEY, time_updated INTEGER NOT NULL);
             CREATE TABLE message (id TEXT PRIMARY KEY, time_updated INTEGER NOT NULL);
             CREATE TABLE part (id TEXT PRIMARY KEY, time_updated INTEGER NOT NULL);",
        )
        .unwrap();
        oc.execute_batch(sql).unwrap();
        drop(oc);
        OpenCode::default().db_inventory(&path).unwrap().unwrap()
    }

    #[test]
    fn el_inventario_toma_la_marca_mas_reciente_de_cualquier_tabla() {
        for (newest, sql) in [
            (3, "INSERT INTO session VALUES ('a', 3); INSERT INTO message VALUES ('m', 2); INSERT INTO part VALUES ('p', 1);"),
            (3, "INSERT INTO session VALUES ('a', 1); INSERT INTO message VALUES ('m', 3); INSERT INTO part VALUES ('p', 2);"),
            (3, "INSERT INTO session VALUES ('a', 1); INSERT INTO message VALUES ('m', 2); INSERT INTO part VALUES ('p', 3);"),
        ] {
            assert_eq!(inventory_of(sql).newest, newest, "{sql}");
        }
    }

    #[test]
    fn el_inventario_lista_las_sesiones_y_una_base_vacia_no_tiene_marca() {
        let inv = inventory_of("INSERT INTO session VALUES ('a', 1), ('b', 2);");
        assert_eq!(
            inv.sessions,
            ["a", "b"].map(String::from).into_iter().collect()
        );
        assert_eq!(inventory_of(""), DbInventory::default());
    }

    #[test]
    fn normaliza_herramientas() {
        assert_eq!(canonical_tool("bash"), "Bash");
        assert_eq!(canonical_tool("edit"), "Edit");
        assert_eq!(canonical_tool("task"), "Agent");
        assert_eq!(canonical_tool("mcp_figma_get_file"), "mcp_figma_get_file");
    }

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn raices_con_xdg_data_home_primero_luego_home_y_data_dir() {
        assert_eq!(
            default_roots(Some(p("/xdg")), Some(p("/h")), Some(p("/roaming"))),
            vec![
                p("/xdg/opencode"),
                p("/h/.local/share/opencode"),
                p("/roaming/opencode")
            ]
        );
    }

    #[test]
    fn raices_sin_xdg_usan_la_ruta_xdg_por_defecto_del_home() {
        assert_eq!(
            default_roots(None, Some(p("/h")), Some(p("/roaming"))),
            vec![p("/h/.local/share/opencode"), p("/roaming/opencode")]
        );
    }

    #[test]
    fn raices_sin_home() {
        assert_eq!(
            default_roots(Some(p("/xdg")), None, Some(p("/roaming"))),
            vec![p("/xdg/opencode"), p("/roaming/opencode")]
        );
        assert!(default_roots(None, None, None).is_empty());
    }

    #[test]
    fn raices_sin_duplicados() {
        assert_eq!(
            default_roots(
                Some(p("/h/.local/share")),
                Some(p("/h")),
                Some(p("/h/.local/share"))
            ),
            vec![p("/h/.local/share/opencode")]
        );
    }

    #[test]
    fn detecta_la_base_en_cualquier_raiz() {
        let p = OpenCode::with_roots(default_roots(None, Some(p("/h")), Some(p("/roaming"))));
        assert!(p.matches(Path::new("/h/.local/share/opencode/opencode.db")));
        assert!(p.matches(Path::new("/roaming/opencode/opencode.db")));
    }

    #[test]
    fn detecta_la_base() {
        let p = OpenCode::with_roots(vec![PathBuf::from("/d/opencode")]);
        assert!(p.matches(Path::new("/d/opencode/opencode.db")));
        assert!(!p.matches(Path::new("/d/opencode/opencode.db-wal")));
        assert!(!p.matches(Path::new("/otro/opencode.db")));
    }

    #[test]
    fn reescribe_tools_de_servidores_mcp_configurados() {
        let servers = vec!["codebase-memory".to_string(), "agentboard".to_string()];
        assert_eq!(
            resolve_tool_name("codebase-memory_search_graph", &servers),
            "mcp__codebase-memory__search_graph"
        );
        assert_eq!(
            resolve_tool_name("agentboard_get_mcp_servers", &servers),
            "mcp__agentboard__get_mcp_servers"
        );
        // Tool nativa: no coincide con ningún servidor, pasa por canonical_tool.
        assert_eq!(resolve_tool_name("bash", &servers), "Bash");
        // Prefijo de servidor sin resto tras el "_": no es una tool MCP válida.
        assert_eq!(resolve_tool_name("agentboard_", &servers), "agentboard_");
    }

    #[test]
    fn quita_comentarios_jsonc() {
        let src = "{\n  // comentario de línea\n  \"a\": 1, /* bloque \"con comillas\" */ \"b\": \"//no es comentario\"\n}";
        let cleaned = strip_jsonc_comments(src);
        let v: Value = serde_json::from_str(&strip_trailing_commas(&cleaned)).unwrap();
        assert_eq!(v["a"], 1);
        assert_eq!(v["b"], "//no es comentario");
    }

    #[test]
    fn quita_comas_finales() {
        let src = r#"{"a": [1, 2,], "b": 3,}"#;
        let v: Value = serde_json::from_str(&strip_trailing_commas(src)).unwrap();
        assert_eq!(v["a"][1], 2);
        assert_eq!(v["b"], 3);
    }
}
