//! Ayudas compartidas por las pruebas de la ingesta.

pub(super) use super::pipeline::Sink;
pub(super) use super::scan::{scan, scan_given};
pub(super) use super::walk::{is_file, list_dir, Entries};
pub(super) use super::*;
pub(super) use crate::db;
pub(super) use crate::providers::claude_code::ClaudeCode;
pub(super) use crate::providers::{Provider, Record};
pub(super) use rusqlite::{params, Connection};
pub(super) use std::collections::BTreeSet;
pub(super) use std::fs::{self, File};
pub(super) use std::io::Write;
pub(super) use std::path::{Path, PathBuf};
pub(super) use std::sync::Mutex;

pub(super) fn line(msg_id: &str, out: i64, ts: &str) -> String {
    format!(
        r#"{{"type":"assistant","sessionId":"s1","timestamp":"{ts}","cwd":"/h/Proyectos/AgentBoard","message":{{"model":"claude-sonnet-4-5","id":"{msg_id}","content":[],"usage":{{"input_tokens":10,"output_tokens":{out}}}}}}}"#
    )
}

pub(super) fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

pub(super) fn setup() -> (tempfile::TempDir, PathBuf, ClaudeCode, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("projects");
    fs::create_dir_all(root.join("p")).unwrap();
    let file = root.join("p").join("s1.jsonl");
    let provider = ClaudeCode::with_roots(vec![root]);
    (dir, file, provider, db::open_in_memory().unwrap())
}

pub(super) fn tool_line(i: usize) -> String {
    format!(
        r#"{{"type":"assistant","sessionId":"s1","timestamp":"2026-09-25T10:{:02}:{:02}Z","cwd":"/h/Proyectos/AgentBoard","message":{{"model":"claude-sonnet-4-5","id":"m{i}","content":[{{"type":"tool_use","id":"tu{i}","name":"Bash","input":{{"command":"ls"}}}}],"usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#,
        (i / 60) % 60,
        i % 60
    )
}

/// Todo lo importado, sin ids autoincrementales ni marcas de reloj: igual volcado, igual base.
pub(super) fn dump(conn: &Connection) -> String {
    let mut out = String::new();
    for sql in [
        "SELECT message_id, session_id, ts, model, input_tokens, output_tokens, turn_id, cost_usd, day FROM calls ORDER BY 1",
        "SELECT call_id, session_id, ts, tool, is_error, turn_id, day FROM tool_calls ORDER BY 1",
        "SELECT id, session_id, ts FROM turns ORDER BY 1",
        "SELECT id, agent_id, git_branch, started_at, ended_at, model, first_call_id FROM sessions ORDER BY 1",
        "SELECT day, session_id, model, calls, cost_usd, first_calls FROM daily_stats ORDER BY 1, 2, 3",
        "SELECT day, session_id, tool, uses, errors FROM tool_stats ORDER BY 1, 2, 3",
        "SELECT name, cwd FROM projects ORDER BY 2",
    ] {
        let mut stmt = conn.prepare(sql).unwrap();
        let n = stmt.column_count();
        let rows = stmt
            .query_map([], |r| {
                (0..n)
                    .map(|i| r.get::<_, rusqlite::types::Value>(i).map(|v| format!("{v:?}")))
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .unwrap();
        for row in rows {
            out.push_str(&row.unwrap().join("|"));
            out.push('\n');
        }
        out.push_str("--\n");
    }
    out
}

pub(super) fn session_line(session: &str, msg_id: &str, ts: &str, cwd: &str) -> String {
    format!(
        r#"{{"type":"assistant","sessionId":"{session}","timestamp":"{ts}","cwd":"{cwd}","message":{{"model":"claude-sonnet-4-5","id":"{msg_id}","content":[{{"type":"tool_use","id":"t-{msg_id}","name":"Bash","input":{{"command":"ls"}}}}],"usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#
    ) + "\n"
}

/// Escanea `dir` (Claude Code) en `conn`.
pub(super) fn scan_dir(conn: &mut Connection, dir: &Path) -> ScanStats {
    let providers: Vec<Box<dyn Provider>> =
        vec![Box::new(ClaudeCode::with_roots(vec![dir.to_path_buf()]))];
    scan_all(conn, &providers).unwrap()
}

/// Lo que daría leer `dir` desde cero en una base nueva.
pub(super) fn from_scratch(dir: &Path) -> String {
    let mut conn = db::open_in_memory().unwrap();
    scan_dir(&mut conn, dir);
    dump(&conn)
}

pub(super) fn two_files(shared_session: bool) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("p");
    fs::create_dir_all(&p).unwrap();
    let (a, b) = (p.join("a.jsonl"), p.join("b.jsonl"));
    fs::write(
        &a,
        session_line("s1", "a1", "2026-09-25T10:00:00Z", "/h/uno")
            + &session_line("s1", "a2", "2026-09-26T10:00:00Z", "/h/uno"),
    )
    .unwrap();
    let other = if shared_session { "s1" } else { "s2" };
    fs::write(
        &b,
        session_line(other, "b1", "2026-09-20T09:00:00Z", "/h/dos")
            + &session_line(other, "b2", "2026-09-29T09:00:00Z", "/h/dos"),
    )
    .unwrap();
    (dir, a, b)
}

pub(super) fn paths(list: &[&Path]) -> std::collections::BTreeSet<PathBuf> {
    list.iter().map(|p| p.to_path_buf()).collect()
}

/// Proveedor de prueba: `ok <id>` crea sesión y llamada; `huerfana <id>` crea una llamada
/// de una sesión inexistente (viola la clave foránea al escribir).
pub(super) struct Fake(pub(super) PathBuf);

impl Provider for Fake {
    fn id(&self) -> &'static str {
        "fake"
    }
    fn name(&self) -> &'static str {
        "Fake"
    }
    fn log_roots(&self) -> Vec<PathBuf> {
        vec![self.0.clone()]
    }
    fn matches(&self, path: &Path) -> bool {
        path.extension().is_some_and(|e| e == "log")
    }
    fn parse_line(&self, _path: &Path, line: &str) -> Result<Vec<Record>> {
        use crate::providers::{CallRec, SessionRec};
        let (kind, id) = line.split_once(' ').unwrap_or((line, ""));
        let call = |session: &str| {
            Record::Call(CallRec {
                message_id: id.to_string(),
                session_id: session.to_string(),
                ts: 1,
                model: "m".into(),
                ..Default::default()
            })
        };
        Ok(match kind {
            "ok" => vec![
                Record::Session(SessionRec {
                    id: format!("s-{id}"),
                    cwd: None,
                    git_branch: None,
                    ts: 1,
                    is_subagent: false,
                }),
                call(&format!("s-{id}")),
            ],
            "herramienta" => vec![Record::ToolUse(crate::providers::ToolUseRec {
                call_id: id.to_string(),
                message_id: id.to_string(),
                session_id: "fantasma".into(),
                ts: 1,
                tool: "Bash".into(),
                target: None,
                detail: None,
            })],
            "turno" => vec![Record::Turn(crate::providers::TurnRec {
                id: id.to_string(),
                session_id: "fantasma".into(),
                ts: 1,
                intent: None,
            })],
            "evento" => vec![Record::Event(crate::providers::EventRec {
                session_id: "fantasma".into(),
                ts: 1,
                kind: id.to_string(),
                payload_json: None,
            })],
            // Llamada de una sesión escrita por otro archivo.
            "de" => vec![call(&format!("s-{}", id.split('-').next().unwrap_or(id)))],
            _ => vec![call("fantasma")],
        })
    }
}

pub(super) fn denied() -> std::io::Error {
    std::io::Error::from(std::io::ErrorKind::PermissionDenied)
}

/// Lista de verdad salvo las carpetas de `fail`, que fallan como sin permiso.
pub(super) fn failing(fail: Vec<PathBuf>) -> impl Fn(&Path) -> Entries {
    move |dir| {
        if fail.iter().any(|f| f == dir) {
            Err(denied())
        } else {
            list_dir(dir)
        }
    }
}

/// `p/a.jsonl` (sesión s1) y `q/b.jsonl` (s2), en carpetas distintas.
pub(super) fn two_dirs() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let (p, q) = (dir.path().join("p"), dir.path().join("q"));
    fs::create_dir_all(&p).unwrap();
    fs::create_dir_all(&q).unwrap();
    let (a, b) = (p.join("a.jsonl"), q.join("b.jsonl"));
    fs::write(
        &a,
        session_line("s1", "a1", "2026-09-25T10:00:00Z", "/h/uno"),
    )
    .unwrap();
    fs::write(
        &b,
        session_line("s2", "b1", "2026-09-26T10:00:00Z", "/h/dos"),
    )
    .unwrap();
    (dir, a, b)
}

pub(super) fn call_ids(conn: &Connection) -> Vec<String> {
    let mut stmt = conn
        .prepare("SELECT message_id FROM calls ORDER BY 1")
        .unwrap();
    let rows = stmt.query_map([], |r| r.get(0)).unwrap();
    rows.collect::<rusqlite::Result<_>>().unwrap()
}

pub(super) fn lines(ids: &[&str]) -> String {
    ids.iter()
        .enumerate()
        .map(|(i, id)| line(id, 1, &format!("2026-09-25T10:0{i}:00Z")) + "\n")
        .collect()
}

const OC_SCHEMA: &str = "CREATE TABLE session (id TEXT PRIMARY KEY, parent_id TEXT,
          directory TEXT NOT NULL, time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL);
        CREATE TABLE message (id TEXT PRIMARY KEY, session_id TEXT NOT NULL,
          time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, data TEXT NOT NULL);
        CREATE TABLE part (id TEXT PRIMARY KEY, message_id TEXT NOT NULL,
          session_id TEXT NOT NULL, time_created INTEGER NOT NULL,
          time_updated INTEGER NOT NULL, data TEXT NOT NULL);";

/// Base sintética de OpenCode en `root` con una llamada por sesión: `(sesión, mensaje,
/// tokens de salida, time_updated)`.
pub(super) fn opencode_db(root: &Path, rows: &[(&str, &str, i64, i64)]) {
    let path = root.join("opencode.db");
    let _ = fs::remove_file(&path);
    let oc = Connection::open(&path).unwrap();
    oc.execute_batch(OC_SCHEMA).unwrap();
    for (session, msg, out, updated) in rows {
        oc.execute(
            "INSERT OR REPLACE INTO session VALUES (?1, NULL, '/p', 1790000000000, ?2)",
            params![session, updated],
        )
        .unwrap();
        let data = format!(
            r#"{{"role":"assistant","providerID":"anthropic","modelID":"claude-sonnet-4-5",
                    "tokens":{{"input":10,"output":{out},"reasoning":0,"cache":{{"read":0,"write":0}}}},
                    "time":{{"created":1790000000500}}}}"#
        );
        oc.execute(
            "INSERT INTO message VALUES (?1, ?2, 1790000000500, ?3, ?4)",
            params![msg, session, updated, data],
        )
        .unwrap();
    }
}

pub(super) fn opencode_at(root: &Path) -> Vec<Box<dyn Provider>> {
    vec![Box::new(crate::providers::opencode::OpenCode::with_roots(
        vec![root.to_path_buf()],
    ))]
}
