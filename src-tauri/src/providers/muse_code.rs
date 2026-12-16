//! Muse Code (Meta, modelos Muse Spark): un `session.jsonl` por sesión en
//! `${XDG_DATA_HOME:-~/.local/share}/muse/sessions/AAAA/MM/DD/<id>/session.jsonl`, con los
//! subagentes en `<id>/subagent/<uuid>/session.jsonl`.
//!
//! **Verificado con la estructura de un log real** de Muse en Windows (modelos muse-spark-1.3
//! y muse-wonder-1.0) y con el esquema MSP de Muse Code 1.5.0: la envoltura, el uso de
//! `model_completed`, el proyecto, los identificadores de herramientas y el evento `terminal`.
//! Lo demás sigue saliendo de documentación y de lectores ajenos, y el lector es tolerante a
//! propósito: un registro desconocido se ignora, un campo ausente cuenta como ausente y una
//! línea que no es JSON cuenta como error sin cortar el archivo.
//!
//! Documentación oficial de Meta (<https://dev.meta.ai/docs/cookbook/deterministic-replay>):
//! - Ruta de las sesiones en Linux y macOS. La de Windows no está documentada: se busca la
//!   misma relativa al home (también se respeta `XDG_DATA_HOME`) y, después, en las carpetas de
//!   datos del sistema, `%APPDATA%\muse\sessions` y `%LOCALAPPDATA%\muse\sessions` (como
//!   OpenCode con su `data_dir`). En Linux esas carpetas son la ruta XDG y no se repiten.
//! - Cada línea es `{sequence, recorded_at, record_type, durability, payload_type, payload}`;
//!   los eventos de ejecución llevan `payload.kind == "run"` y `payload.event`.
//! - `model_completed` trae el uso: `input_tokens`, `output_tokens`, `cached_tokens`,
//!   `cache_read_tokens`, `cache_write_tokens` y `reasoning_tokens` (los cuatro verificados en
//!   el log real). La caché leída es `cached_tokens` y, si falta, `cache_read_tokens`;
//!   `cache_write_tokens` es la escritura en caché y `reasoning_tokens` se guarda como dato
//!   informativo, sin tocar la salida ni el coste. El esquema MSP de Muse Code
//!   1.5.0 dice que `cached_tokens` va dentro o aparte de `input_tokens` según el proveedor; con
//!   el de Meta va dentro (verificado en el log real) y se resta; si `cached_tokens` supera a
//!   `input_tokens`, no puede estar incluido: vienen aparte y `input_tokens` se deja tal cual.
//!   Sin ninguno de los dos campos de caché leída cuenta como 0.
//! - `/quit` escribe `session.end`; `session_retention_days` borra sesiones y
//!   `--no-session-log` no escribe nada. El formato cambió dentro de la serie 1.4.x.
//!
//! Lectores de terceros (agent-session-kit PR #21, deja-vu issue #4679, agent-lookout
//! issue #71):
//! - Otra envoltura posible: `{schema_version, id, stream: {kind, id}, sequence, recorded_at,
//!   record_type, payload_type, payload}`. Se aceptan las dos.
//! - `recorded_at` va en microsegundos desde la época.
//! - Eventos: `started` (`prompt`; el único que cuenta como turno), `assistant_message_committed`,
//!   `assistant_tool_calls_committed`, `tool_result_batch_committed`, `session.name.changed`,
//!   `terminal`, `model_completed`, `session.end` y `session.resumed`.
//! - En el log real cada `tool_calls[]` trae `id` (`fc_…`) y `call_id` (`call_…`), siempre
//!   distintos, `name` y `args` (cadena con JSON); cada `results[]` trae `tool_call_id`, que es
//!   el `call_id` de la llamada. Por eso se prefiere `call_id`, luego `tool_call_id` y `id` solo
//!   como último recurso.
//! - En el log real `terminal` lleva el estado en el campo `terminal` (`completed`, `failed` o
//!   `cancelled`, el enum `TurnTerminal` del esquema); `status` se acepta como alternativa.
//!   `cancelled` se guarda como interrupción.
//! - Proyecto: en el log real, `payload.record.workspace_root` de `runtime.session.metadata`
//!   (también en `session.workspace_branch.observed`); si falta, otras rutas a
//!   `workspace_root` y, después, `runtime.session.route_facts.cwd`.
//! - Rama de git: en el log real, `session.workspace_branch.observed` (no es un evento `run`)
//!   trae `payload.record.reference` con `kind` y `name`. Solo `kind == "branch"` con nombre
//!   da la rama de la sesión (otro tipo, como un HEAD desacoplado, no la cambia); gana la
//!   última vista.
//! - `retained_frame` envuelve registros en `children[].record_json`, cadenas con JSON dentro.
//! - Agentes de recordatorio: no tienen `session.jsonl` propio. En el log real su uso solo
//!   aparece en la sesión principal como evento `goal_usage_attribution` con `record.owner`
//!   y `record.quantity`. Cuenta como llamada (subagente, `owner_id` como agente) solo si
//!   `usage_family == "provider"` y `owner_type == "reminder_child"`, con `usage_id` como
//!   identificador; sin él no se emite. Las de `main_root` repiten cada `model_completed` y las
//!   de otras familias (`tool`, `reminder`) vienen a cero. Usan el modelo de la sesión.
//! - Una sesión viva tiene cerrojos y sockets en su carpeta y existe `session-index.db`: aquí
//!   solo se leen los `session.jsonl`.
//!
//! El campo del modelo no está documentado en ningún sitio: se lee de `model`, `model_id` o
//! `usage.model` si aparecen y, si no, la llamada queda como `muse-code-unknown`, sin precio
//! (igual que Cursor, que tampoco apunta el modelo).

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use super::{prompt_intent, CallRec, EventRec, Provider, Record, SessionRec, ToolUseRec, TurnRec};
use anyhow::Result;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const UNKNOWN_MODEL: &str = "muse-code-unknown";

const TARGET_KEYS: [&str; 7] = [
    "command",
    "cmd",
    "file_path",
    "path",
    "pattern",
    "query",
    "url",
];
const WORKSPACE_ROOT: [&str; 4] = [
    "/workspace_root",
    "/record/workspace_root",
    "/metadata/workspace_root",
    "/runtime/session/metadata/workspace_root",
];
const CWD: [&str; 3] = [
    "/route_facts/cwd",
    "/runtime/session/route_facts/cwd",
    "/cwd",
];

#[derive(Default)]
pub struct MuseCode {
    roots: Option<Vec<PathBuf>>,
    state: Mutex<HashMap<PathBuf, FileState>>,
}

#[derive(Default)]
struct FileState {
    session_id: String,
    is_subagent: bool,
    workspace_root: Option<String>,
    cwd: Option<String>,
    git_branch: Option<String>,
    lines: u64,
    turns: u32,
    last_ts: Option<i64>,
    model: Option<String>,
    last_call: Option<String>,
}

impl MuseCode {
    pub fn with_roots(roots: Vec<PathBuf>) -> Self {
        Self {
            roots: Some(roots),
            state: Mutex::default(),
        }
    }
}

pub(crate) fn default_roots(
    xdg_data_home: Option<PathBuf>,
    home: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    data_local_dir: Option<PathBuf>,
) -> Vec<PathBuf> {
    let sessions = |d: PathBuf| d.join("muse").join("sessions");
    super::unique_roots([
        xdg_data_home.map(sessions),
        home.map(|h| sessions(h.join(".local").join("share"))),
        data_dir.map(sessions),
        data_local_dir.map(sessions),
    ])
}

pub(crate) fn installed_with(roots: &[PathBuf], on_path: impl Fn(&str) -> bool) -> bool {
    roots.iter().any(|r| r.is_dir()) || on_path("muse")
}

fn non_empty(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

fn first_str(v: &Value, pointers: &[&str]) -> Option<String> {
    pointers
        .iter()
        .find_map(|p| v.pointer(p).and_then(non_empty))
}

fn recorded_at_ms(rec: &Value) -> Option<i64> {
    match &rec["recorded_at"] {
        Value::Number(n) => n.as_i64().map(|us| us / 1_000),
        Value::String(s) => super::parse_ts(s),
        _ => None,
    }
}

fn tokens(usage: &Value, key: &str) -> i64 {
    usage[key].as_i64().unwrap_or(0)
}

fn cache_read_of(usage: &Value) -> i64 {
    usage["cached_tokens"]
        .as_i64()
        .unwrap_or_else(|| tokens(usage, "cache_read_tokens"))
}

fn is_error(result: &Value) -> bool {
    result["is_error"].as_bool().unwrap_or(false) || !result["error"].is_null()
}

fn call_id_of(v: &Value) -> Option<String> {
    ["call_id", "tool_call_id", "id"]
        .iter()
        .find_map(|k| non_empty(&v[*k]))
}

fn target_of(args: &Value) -> Option<String> {
    let parsed;
    let args = match args {
        Value::String(s) => {
            parsed = serde_json::from_str::<Value>(s).unwrap_or(Value::Null);
            &parsed
        }
        other => other,
    };
    TARGET_KEYS
        .iter()
        .find_map(|k| args[*k].as_str())
        .map(|s| s.chars().take(500).collect())
}

impl FileState {
    fn start(path: &Path) -> Self {
        let dir = path.parent();
        let session_id = dir
            .and_then(|d| d.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let is_subagent = dir
            .and_then(|d| d.parent())
            .and_then(|d| d.file_name())
            .is_some_and(|n| n == "subagent");
        Self {
            session_id,
            is_subagent,
            ..Self::default()
        }
    }

    fn message_id(&self, rec: &Value) -> String {
        match rec["sequence"].as_i64() {
            Some(seq) => format!("{}:{seq}", self.session_id),
            None => format!("{}:l{}", self.session_id, self.lines),
        }
    }

    fn record(
        &mut self,
        rec: &Value,
        inherited_ts: Option<i64>,
        out: &mut Vec<Record>,
    ) -> Result<()> {
        let ts = recorded_at_ms(rec).or(inherited_ts).or(self.last_ts);
        if ts.is_some() {
            self.last_ts = ts;
        }
        let payload = &rec["payload"];
        if let Some(children) = payload["children"].as_array() {
            for child in children {
                if let Some(child) = frame_child(child)? {
                    self.record(&child, ts, out)?;
                }
            }
            return Ok(());
        }
        self.note_workspace(payload);
        let Some((name, data)) = run_event(payload) else {
            return Ok(());
        };
        if let Some(model) = first_str(data, &["/model", "/model_id", "/usage/model"]) {
            self.model = Some(crate::pricing::normalize_model(&model));
        }
        if let Some(ts) = ts {
            self.on_event(name, data, rec, ts, out);
        }
        Ok(())
    }

    fn note_workspace(&mut self, payload: &Value) {
        if let Some(root) = first_str(payload, &WORKSPACE_ROOT) {
            self.workspace_root = Some(root);
        }
        if let Some(cwd) = first_str(payload, &CWD) {
            self.cwd = Some(cwd);
        }
        if let Some(branch) = branch_of(payload) {
            self.git_branch = Some(branch);
        }
    }

    fn on_event(&mut self, name: &str, data: &Value, rec: &Value, ts: i64, out: &mut Vec<Record>) {
        match name {
            "started" if !self.is_subagent => {
                self.turns += 1;
                out.push(Record::Turn(TurnRec {
                    id: format!("{}:{}", self.session_id, self.turns),
                    session_id: self.session_id.clone(),
                    ts,
                    intent: prompt_intent(data["prompt"].as_str().unwrap_or("")),
                }));
            }
            "model_completed" => out.push(self.model_call(&data["usage"], rec, ts)),
            "goal_usage_attribution" => out.extend(self.reminder_call(&data["record"], ts)),
            "assistant_tool_calls_committed" => {
                let message_id = self
                    .last_call
                    .clone()
                    .unwrap_or_else(|| self.message_id(rec));
                let calls = data["tool_calls"].as_array().into_iter().flatten();
                for (i, call) in calls.enumerate().filter(|(_, c)| c.is_object()) {
                    out.push(Record::ToolUse(ToolUseRec {
                        call_id: call_id_of(call).unwrap_or_else(|| format!("{message_id}:{i}")),
                        message_id: message_id.clone(),
                        session_id: self.session_id.clone(),
                        ts,
                        tool: call["name"].as_str().unwrap_or("?").to_string(),
                        target: target_of(&call["args"]),
                        detail: None,
                    }));
                }
            }
            "tool_result_batch_committed" => {
                let results = data["results"].as_array().into_iter().flatten();
                out.extend(results.filter_map(|result| {
                    Some(Record::ToolResult {
                        call_id: call_id_of(result)?,
                        ts,
                        is_error: is_error(result),
                        agent_id: None,
                    })
                }));
            }
            "terminal"
                if data["terminal"].as_str().or(data["status"].as_str()) == Some("cancelled") =>
            {
                out.push(Record::Event(EventRec {
                    session_id: self.session_id.clone(),
                    ts,
                    kind: "interruption".into(),
                    payload_json: None,
                }));
            }
            _ => {}
        }
    }

    fn model_call(&mut self, usage: &Value, rec: &Value, ts: i64) -> Record {
        let message_id = self.message_id(rec);
        self.last_call = Some(message_id.clone());
        Record::Call(CallRec {
            is_sidechain: self.is_subagent,
            agent_id: self.is_subagent.then(|| self.session_id.clone()),
            ..self.call(message_id, usage, ts)
        })
    }

    /// Los agentes de recordatorio no tienen `session.jsonl` propio: su uso solo aparece en la
    /// sesión principal. Las atribuciones `main_root` repiten cada `model_completed`.
    fn reminder_call(&self, attribution: &Value, ts: i64) -> Option<Record> {
        if attribution["usage_family"].as_str() != Some("provider")
            || attribution["owner"]["owner_type"].as_str() != Some("reminder_child")
        {
            return None;
        }
        let message_id = non_empty(&attribution["usage_id"])?;
        Some(Record::Call(CallRec {
            is_sidechain: true,
            agent_id: Some(
                non_empty(&attribution["owner"]["owner_id"]).unwrap_or_else(|| "reminder".into()),
            ),
            ..self.call(message_id, &attribution["quantity"], ts)
        }))
    }

    fn call(&self, message_id: String, usage: &Value, ts: i64) -> CallRec {
        let cached = cache_read_of(usage);
        let input = tokens(usage, "input_tokens");
        CallRec {
            message_id,
            session_id: self.session_id.clone(),
            ts,
            model: self.model.clone().unwrap_or_else(|| UNKNOWN_MODEL.into()),
            input_tokens: if cached > input {
                input
            } else {
                input - cached
            }
            .max(0),
            output_tokens: tokens(usage, "output_tokens"),
            cache_read: cached,
            cache_write: tokens(usage, "cache_write_tokens"),
            reasoning_tokens: tokens(usage, "reasoning_tokens"),
            ..CallRec::default()
        }
    }
}

/// `session.workspace_branch.observed`: solo una referencia de tipo rama tiene nombre de rama.
fn branch_of(payload: &Value) -> Option<String> {
    let reference = &payload["record"]["reference"];
    if reference["kind"].as_str() != Some("branch") {
        return None;
    }
    non_empty(&reference["name"])
}

/// `retained_frame`: `record_json` suele ser una cadena con JSON dentro; un objeto también vale.
fn frame_child(child: &Value) -> Result<Option<Value>> {
    Ok(match &child["record_json"] {
        Value::String(s) => Some(serde_json::from_str(s)?),
        v @ Value::Object(_) => Some(v.clone()),
        _ => None,
    })
}

/// Nombre y datos de un evento de ejecución: `event` puede ser el nombre (datos en el propio
/// `payload`) o un objeto con `kind` o `type`.
fn run_event(payload: &Value) -> Option<(&str, &Value)> {
    if payload["kind"].as_str() != Some("run") {
        return None;
    }
    match &payload["event"] {
        Value::String(name) => Some((name, payload)),
        event @ Value::Object(_) => event["kind"]
            .as_str()
            .or(event["type"].as_str())
            .map(|name| (name, event)),
        _ => None,
    }
}

impl Provider for MuseCode {
    fn id(&self) -> &'static str {
        "muse-code"
    }

    fn name(&self) -> &'static str {
        "Muse Code"
    }

    fn log_roots(&self) -> Vec<PathBuf> {
        if let Some(r) = &self.roots {
            return r.clone();
        }
        default_roots(
            super::env_path("XDG_DATA_HOME"),
            dirs::home_dir(),
            dirs::data_dir(),
            dirs::data_local_dir(),
        )
    }

    fn installed(&self) -> bool {
        installed_with(&self.log_roots(), super::on_path)
    }

    fn matches(&self, path: &Path) -> bool {
        path.file_name().is_some_and(|f| f == "session.jsonl")
            && self.log_roots().iter().any(|r| path.starts_with(r))
    }

    fn knows(&self, path: &Path) -> bool {
        self.state.lock().is_ok_and(|s| s.contains_key(path))
    }

    fn reset(&self, path: &Path) {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(path);
    }

    fn parse_line(&self, path: &Path, line: &str) -> Result<Vec<Record>> {
        let rec: Value = serde_json::from_str(line)?;
        let mut states = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let st = states
            .entry(path.to_path_buf())
            .or_insert_with(|| FileState::start(path));
        st.lines += 1;
        if !rec.is_object() {
            return Ok(vec![]);
        }
        let mut out = Vec::new();
        st.record(&rec, None, &mut out)?;
        let Some(ts) = out.first().map(record_ts) else {
            return Ok(out);
        };
        out.insert(
            0,
            Record::Session(SessionRec {
                id: st.session_id.clone(),
                cwd: st.workspace_root.clone().or_else(|| st.cwd.clone()),
                git_branch: st.git_branch.clone(),
                ts,
                is_subagent: st.is_subagent,
            }),
        );
        Ok(out)
    }
}

fn record_ts(r: &Record) -> i64 {
    match r {
        Record::Session(s) => s.ts,
        Record::Call(c) => c.ts,
        Record::ToolUse(t) => t.ts,
        Record::ToolResult { ts, .. } => *ts,
        Record::Event(e) => e.ts,
        Record::Turn(t) => t.ts,
    }
}

#[cfg(test)]
mod tests;
