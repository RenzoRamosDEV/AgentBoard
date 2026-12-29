//! Escritura de lo parseado en la base.

use super::read::{read_file, ParsedFile};
use super::state::{FileState, SELECT_FILE_STATE};
use super::{ensure_agent, now_ms, FileResult};
use crate::pricing::catalog::Catalog;
use crate::pricing::{CallCost, PriceBook};
use crate::project_path;
use crate::providers::{CallRec, Provider, Record};
use anyhow::{anyhow, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use tracing::field::Empty;

/// Lo que el escritor necesita de la base para calcular columnas derivadas sin consultarla en cada
/// registro: los precios, el catálogo vigente y la zona de la caché. Se carga una vez por lote.
pub struct WriteContext {
    prices: RefCell<PriceBook>,
    catalog: Arc<Catalog>,
    /// Modelos que no resuelven en el catálogo: no se repite la cascada en el lote.
    unpriced: RefCell<HashSet<String>>,
    zone: chrono_tz::Tz,
}

impl WriteContext {
    pub fn load(conn: &Connection) -> Result<Self> {
        Self::with_catalog(conn, crate::pricing::source::current().catalog.clone())
    }

    pub fn with_catalog(conn: &Connection, catalog: Arc<Catalog>) -> Result<Self> {
        Ok(Self {
            prices: RefCell::new(PriceBook::load(conn)?),
            catalog,
            unpriced: RefCell::default(),
            zone: crate::db::cache_zone(conn)?,
        })
    }

    /// Coste de una llamada; si su modelo aún no tiene precio materializado, lo resuelve con el
    /// catálogo y lo guarda en `prices` dentro de la transacción del lote.
    fn cost(&self, conn: &Connection, c: &CallRec) -> Result<CallCost> {
        let known = self.prices.borrow().contains(&c.model);
        if !known && !self.unpriced.borrow().contains(&c.model) {
            match crate::pricing::materialize_price(conn, &c.model, &self.catalog)? {
                Some(price) => self.prices.borrow_mut().insert(c.model.clone(), price),
                None => {
                    self.unpriced.borrow_mut().insert(c.model.clone());
                }
            }
        }
        Ok(self.prices.borrow().cost(c))
    }

    #[cfg(test)]
    fn is_unpriced(&self, model: &str) -> bool {
        self.unpriced.borrow().contains(model)
    }
}

/// Escribe un archivo parseado y su nuevo estado (dentro de la transacción del llamador).
#[tracing::instrument(name = "ingest.tx", level = "debug", skip_all, fields(records = Empty))]
pub fn write_file(
    conn: &Connection,
    provider: &dyn Provider,
    parsed: &ParsedFile,
    ctx: &WriteContext,
) -> Result<FileResult> {
    ensure_agent(conn, provider)?;
    let mut result = FileResult {
        lines: parsed.lines,
        bad_lines: parsed.bad_lines,
        ..Default::default()
    };
    // El estado del archivo va primero (en la misma transacción): su id enlaza sesiones y archivo.
    let now = now_ms();
    let file: i64 = match &parsed.file_id {
        Some(file_id) => conn.prepare_cached(UPSERT_FILE_STATE)?.query_row(
            params![
                parsed.key,
                provider.id(),
                file_id,
                parsed.size,
                parsed.offset,
                parsed.mtime,
                now,
                parsed.fingerprint
            ],
            |r| r.get(0),
        )?,
        None => conn.prepare_cached(UPSERT_DB_STATE)?.query_row(
            params![
                parsed.key,
                provider.id(),
                parsed.size,
                parsed.offset,
                parsed.mtime,
                now
            ],
            |r| r.get(0),
        )?,
    };
    let mut w = Writer::new(conn, provider.id(), ctx, file);
    for rec in &parsed.records {
        if let Some(id) = w.apply(rec)? {
            result.new_tool_calls.push(id);
        }
        result.records += 1;
    }
    w.finish()?;
    w.backfill_turns()?;
    tracing::Span::current().record("records", result.records);
    Ok(result)
}

/// Lee lo nuevo de un archivo y lo guarda en una transacción.
pub fn ingest_file(
    conn: &mut Connection,
    provider: &dyn Provider,
    path: &Path,
) -> Result<FileResult> {
    let prev = conn
        .prepare_cached(SELECT_FILE_STATE)?
        .query_row([path.to_string_lossy()], |r| {
            Ok(FileState {
                file_id: r.get(0)?,
                offset: r.get(1)?,
            })
        })
        .optional()?;
    let Some(parsed) = read_file(provider, path, prev.as_ref())? else {
        return Ok(FileResult::default());
    };
    let tx = conn.savepoint()?;
    let result = write_file(&tx, provider, &parsed, &WriteContext::load(&tx)?)?;
    crate::derived::refresh(&tx)?;
    tx.commit()?;
    Ok(result)
}

const UPSERT_FILE_STATE: &str =
    "INSERT INTO file_state (path, agent_id, file_id, size, offset, mtime, last_scan, fingerprint)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
     ON CONFLICT(path) DO UPDATE SET file_id = excluded.file_id, size = excluded.size,
       offset = excluded.offset, mtime = excluded.mtime, last_scan = excluded.last_scan,
       fingerprint = excluded.fingerprint
     RETURNING id";

const UPSERT_DB_STATE: &str =
    "INSERT INTO file_state (path, agent_id, file_id, size, offset, mtime, last_scan)
     VALUES (?1, ?2, 'sqlite', ?3, ?4, ?5, ?6)
     ON CONFLICT(path) DO UPDATE SET size = excluded.size, offset = excluded.offset,
       mtime = excluded.mtime, last_scan = excluded.last_scan
     RETURNING id";

const INSERT_PROJECT: &str =
    "INSERT INTO projects (name, cwd, repo_root) VALUES (?1, ?2, ?3) ON CONFLICT(cwd) DO NOTHING";

const SELECT_PROJECT: &str = "SELECT id FROM projects WHERE cwd = ?1";

const BACKFILL_CALLS: &str =
    "UPDATE calls SET turn_id = (SELECT id FROM turns t WHERE t.session_id = calls.session_id
       AND t.ts <= calls.ts ORDER BY t.ts DESC LIMIT 1)
     WHERE session_id = ?1 AND turn_id IS NULL AND ts >= ?2";

const BACKFILL_TOOL_CALLS: &str = "UPDATE tool_calls SET turn_id = (SELECT id FROM turns t WHERE t.session_id = tool_calls.session_id
       AND t.ts <= tool_calls.ts ORDER BY t.ts DESC LIMIT 1)
     WHERE session_id = ?1 AND turn_id IS NULL AND ts >= ?2";

const UPSERT_SESSION: &str =
    "INSERT INTO sessions (id, agent_id, project_id, git_branch, started_at, ended_at, is_subagent)
     VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)
     ON CONFLICT(id) DO UPDATE SET
       started_at = MIN(started_at, excluded.started_at),
       ended_at   = MAX(ended_at, excluded.ended_at),
       git_branch = COALESCE(excluded.git_branch, git_branch),
       project_id = COALESCE(project_id, excluded.project_id),
       is_subagent = MAX(is_subagent, excluded.is_subagent)";

/// Lo acumulado de los registros siguientes de una sesión en el mismo archivo (Claude Code
/// emite un registro de sesión por línea): se escribe con un único `UPSERT` al terminar.
const MERGE_SESSION: &str =
    "INSERT INTO sessions (id, agent_id, project_id, git_branch, started_at, ended_at, is_subagent)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
     ON CONFLICT(id) DO UPDATE SET
       started_at = MIN(started_at, excluded.started_at),
       ended_at   = MAX(ended_at, excluded.ended_at),
       git_branch = COALESCE(excluded.git_branch, git_branch),
       project_id = COALESCE(project_id, excluded.project_id),
       is_subagent = MAX(is_subagent, excluded.is_subagent)";

/// Inserta una llamada nueva con su coste ya calculado por `PriceBook` (sin disparadores de
/// inserción en `calls`: cada inserción es una sola escritura, sin subdiario de sentencia).
const INSERT_CALL: &str = "INSERT OR IGNORE INTO calls (message_id, session_id, ts, model, input_tokens, output_tokens,
        cache_read, cache_write, cache_write_1h, reasoning_tokens, activity, is_sidechain, agent_id, cost_reported, turn_id,
        has_price, cost_usd, cache_savings_usd, day)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, (SELECT id FROM turns
       WHERE session_id = ?2 AND ts <= ?3 ORDER BY ts DESC LIMIT 1), ?15, ?16, ?17, ?18)";

/// Una llamada ya guardada que vuelve a llegar (Claude Code repite el mensaje en cada bloque):
/// se combina como lo haría un `UPSERT`, pero solo se escribe si algo cambia.
const UPDATE_CALL: &str = "UPDATE calls SET
       ts = MIN(ts, ?3), model = ?4,
       input_tokens = ?5, output_tokens = ?6, cache_read = ?7, cache_write = ?8,
       cache_write_1h = ?9, reasoning_tokens = ?10,
       activity = COALESCE(?11, activity),
       is_sidechain = ?12, agent_id = COALESCE(?13, agent_id),
       cost_reported = COALESCE(?14, cost_reported),
       turn_id = COALESCE(turn_id, (SELECT id FROM turns WHERE session_id = ?2 AND ts <= ?3 ORDER BY ts DESC LIMIT 1))
     WHERE message_id = ?1 AND (ts > ?3 OR model IS NOT ?4
       OR input_tokens IS NOT ?5 OR output_tokens IS NOT ?6 OR cache_read IS NOT ?7
       OR cache_write IS NOT ?8 OR cache_write_1h IS NOT ?9 OR reasoning_tokens IS NOT ?10
       OR (?11 IS NOT NULL AND activity IS NOT ?11) OR is_sidechain IS NOT ?12
       OR (?13 IS NOT NULL AND agent_id IS NOT ?13) OR (?14 IS NOT NULL AND cost_reported IS NOT ?14)
       OR (turn_id IS NULL AND EXISTS (SELECT 1 FROM turns WHERE session_id = ?2 AND ts <= ?3)))";

const UPDATE_SESSION_MODEL: &str = "UPDATE sessions SET model = ?1 WHERE id = ?2";

const INSERT_TOOL_USE: &str =
    "INSERT INTO tool_calls (call_id, message_id, session_id, ts, tool, target, detail, turn_id, day)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, (SELECT id FROM turns
       WHERE session_id = ?3 AND ts <= ?4 ORDER BY ts DESC LIMIT 1), ?8)
     ON CONFLICT(call_id) DO NOTHING";

const REFRESH_TOOL_USE: &str = "UPDATE tool_calls SET detail = COALESCE(detail, ?1),
       turn_id = COALESCE(turn_id, (SELECT id FROM turns WHERE session_id = ?2 AND ts <= ?3 ORDER BY ts DESC LIMIT 1))
     WHERE call_id = ?4";

const SELECT_SESSION_EXISTS: &str = "SELECT 1 FROM sessions WHERE id = ?1";

const LINK_SESSION_FILE: &str =
    "INSERT OR IGNORE INTO session_files (session_id, file) VALUES (?1, ?2)";

/// Sesión y día de una herramienta: su resultado puede cambiar los errores de sus agregados.
const SELECT_TOOL_KEY: &str =
    "SELECT session_id, day, tool, ts, is_error FROM tool_calls WHERE call_id = ?1";

/// Lo que hace falta de una herramienta para sumar a sus agregados el cambio de su resultado.
struct ToolKey {
    session: String,
    day: Option<i64>,
    tool: String,
    ts: i64,
    is_error: bool,
}

const UPDATE_TOOL_RESULT: &str = "UPDATE tool_calls SET is_error = ?1, duration_ms = MAX(0, ?2 - ts), agent_id = COALESCE(?3, agent_id)
     WHERE call_id = ?4";

const UPSERT_TURN: &str = "INSERT INTO turns (id, session_id, ts, intent) VALUES (?1, ?2, ?3, ?4)
     ON CONFLICT(id) DO UPDATE SET ts = MIN(ts, excluded.ts), intent = COALESCE(intent, excluded.intent)
     RETURNING ts";

const INSERT_EVENT: &str =
    "INSERT OR IGNORE INTO events (session_id, ts, kind, payload_json) VALUES (?1, ?2, ?3, ?4)";

/// Aplica registros a la base dentro de una transacción.
struct Writer<'a> {
    tx: &'a Connection,
    ctx: &'a WriteContext,
    agent_id: &'static str,
    projects: HashMap<String, i64>,
    /// Sesiones ya escritas en este archivo, con lo acumulado de sus registros siguientes.
    sessions: HashMap<String, SessionAcc>,
    /// Último modelo (no de subagente) de cada sesión, para un único `UPDATE` al terminar.
    models: HashMap<String, String>,
    /// Por sesión, el `ts` mínimo de los turnos aplicados: solo las filas sin turno desde ahí
    /// pueden ganar uno.
    new_turns: HashMap<String, i64>,
    /// Llamadas ya escritas en este archivo con sus últimos valores: Claude Code repite el mismo
    /// mensaje en una línea por bloque de contenido y las repeticiones iguales no se reescriben
    /// (un turno que llegue entre medias lo asigna `backfill_turns` al terminar el archivo).
    calls_seen: HashMap<String, CallRec>,
    /// Lo insertado en este archivo, sumado por clave de agregado (no hay disparadores de
    /// inserción; ver `derived::Deltas`).
    deltas: crate::derived::Deltas,
    /// Clave de agregado y `is_error` de las herramientas vistas en este archivo, para aplicar el
    /// cambio de errores de su resultado sin buscarlas en la base.
    tool_keys: HashMap<String, ToolKey>,
    /// Sesiones que existen: escritas en este archivo o comprobadas una vez en la base. El
    /// escritor rechaza él los registros de una sesión inexistente, con o sin claves foráneas.
    known_sessions: HashSet<String>,
    /// Id de este archivo en `file_state` y sesiones ya enlazadas a él en `session_files`.
    file: i64,
    linked: HashSet<String>,
}

impl<'a> Writer<'a> {
    fn new(tx: &'a Connection, agent_id: &'static str, ctx: &'a WriteContext, file: i64) -> Self {
        Self {
            tx,
            ctx,
            agent_id,
            projects: HashMap::new(),
            sessions: HashMap::new(),
            models: HashMap::new(),
            new_turns: HashMap::new(),
            calls_seen: HashMap::new(),
            deltas: crate::derived::Deltas::default(),
            tool_keys: HashMap::new(),
            known_sessions: HashSet::new(),
            file,
            linked: HashSet::new(),
        }
    }

    fn run(&self, sql: &str, params: impl rusqlite::Params) -> Result<usize> {
        Ok(self.tx.prepare_cached(sql)?.execute(params)?)
    }

    fn project_id(&mut self, cwd: &str) -> Result<i64> {
        if let Some(id) = self.projects.get(cwd) {
            return Ok(*id);
        }
        let key = project_path::key(cwd);
        let known = self
            .tx
            .prepare_cached(SELECT_PROJECT)?
            .query_row([&key], |r| r.get(0))
            .optional()?;
        let id = match known {
            Some(id) => id,
            None => {
                let (_, root) = project_of(&project_path::normalize(cwd));
                let root = self.known_root(&root)?.unwrap_or(root);
                let (name, repo_root) = project_of(&root);
                self.run(INSERT_PROJECT, params![name, key, repo_root])?;
                let merges = crate::project_merge::current();
                if crate::project_merge::resolve(&merges, &repo_root) != repo_root {
                    crate::project_merge::apply(self.tx, &merges)?;
                }
                self.tx
                    .prepare_cached(SELECT_PROJECT)?
                    .query_row([&key], |r| r.get(0))?
            }
        };
        self.projects.insert(cwd.to_string(), id);
        Ok(id)
    }

    /// Grafía ya guardada de la misma raíz: la primera vista da nombre y ruta al proyecto.
    fn known_root(&self, root: &str) -> Result<Option<String>> {
        let mut stmt = self
            .tx
            .prepare_cached("SELECT COALESCE(own_root, repo_root) FROM projects ORDER BY id")?;
        let roots = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for known in roots {
            let known = known?;
            // Sin calcular la clave de cada fila: solo las rutas de Windows la necesitan.
            if project_path::same_key(&known, root) {
                return Ok(Some(known));
            }
        }
        Ok(None)
    }

    /// Escribe lo acumulado de las sesiones y su último modelo.
    fn finish(&mut self) -> Result<()> {
        for (id, acc) in self.sessions.drain().filter(|(_, acc)| acc.merged) {
            self.tx.prepare_cached(MERGE_SESSION)?.execute(params![
                id,
                self.agent_id,
                acc.project,
                acc.branch,
                acc.started,
                acc.ended,
                acc.is_subagent
            ])?;
        }
        for (id, model) in self.models.drain() {
            self.tx
                .prepare_cached(UPDATE_SESSION_MODEL)?
                .execute(params![model, id])?;
        }
        self.deltas.apply(self.tx)?;
        Ok(())
    }

    /// Asigna turno a llamadas y herramientas que llegaron antes que él (p. ej. el archivo
    /// de un subagente leído antes que el de su sesión).
    fn backfill_turns(&self) -> Result<()> {
        for (sid, since) in &self.new_turns {
            for sql in [BACKFILL_CALLS, BACKFILL_TOOL_CALLS] {
                self.run(sql, params![sid, since])?;
            }
        }
        Ok(())
    }

    /// Error si la sesión no existe: el `SAVEPOINT` del archivo se deshace, como hacían las
    /// claves foráneas.
    fn require_session(&mut self, id: &str) -> Result<()> {
        if self.known_sessions.contains(id) {
            return Ok(());
        }
        let exists = self
            .tx
            .prepare_cached(SELECT_SESSION_EXISTS)?
            .exists([id])?;
        if !exists {
            return Err(anyhow!("registro de una sesión inexistente: {id}"));
        }
        self.known_sessions.insert(id.to_string());
        Ok(())
    }

    /// Anota que este archivo aporta datos a la sesión (una vez por par).
    fn link_session(&mut self, session: &str) -> Result<()> {
        if !self.linked.contains(session) {
            self.run(LINK_SESSION_FILE, params![session, self.file])?;
            self.linked.insert(session.to_string());
        }
        Ok(())
    }

    /// Devuelve el `call_id` si se insertó una tool call nueva.
    fn apply(&mut self, rec: &Record) -> Result<Option<String>> {
        let session = match rec {
            Record::Call(c) => Some(&c.session_id),
            Record::ToolUse(t) => Some(&t.session_id),
            Record::Turn(t) => Some(&t.session_id),
            Record::Event(e) => Some(&e.session_id),
            Record::Session(_) | Record::ToolResult { .. } => None,
        };
        if let Some(session) = session {
            self.require_session(session)?;
            self.link_session(session)?;
        }
        if let Record::Session(s) = rec {
            self.link_session(&s.id)?;
        }
        match rec {
            Record::Session(s) => {
                let project = match &s.cwd {
                    Some(cwd) => Some(self.project_id(cwd)?),
                    None => None,
                };
                match self.sessions.get_mut(&s.id) {
                    Some(acc) => acc.add(s, project),
                    None => {
                        self.run(
                            UPSERT_SESSION,
                            params![
                                s.id,
                                self.agent_id,
                                project,
                                s.git_branch,
                                s.ts,
                                s.is_subagent
                            ],
                        )?;
                        self.sessions.insert(s.id.clone(), SessionAcc::new(s.ts));
                        self.known_sessions.insert(s.id.clone());
                    }
                }
            }
            Record::Call(c) => {
                let seen = self.calls_seen.get(&c.message_id);
                if seen != Some(c) {
                    let written = seen.is_some();
                    let cost = self.ctx.cost(self.tx, c)?;
                    let day = crate::tz::day_number(c.ts, &self.ctx.zone);
                    let values = params![
                        c.message_id,
                        c.session_id,
                        c.ts,
                        c.model,
                        c.input_tokens,
                        c.output_tokens,
                        c.cache_read,
                        c.cache_write,
                        c.cache_write_1h,
                        c.reasoning_tokens,
                        c.activity,
                        c.is_sidechain,
                        c.agent_id,
                        c.cost_reported,
                        cost.has_price,
                        cost.cost_usd,
                        cost.cache_savings_usd,
                        day
                    ];
                    if written || self.run(INSERT_CALL, values)? == 0 {
                        self.run(UPDATE_CALL, &values[..14])?;
                    } else {
                        self.deltas.call(&crate::derived::NewCall {
                            day,
                            session: &c.session_id,
                            model: &c.model,
                            ts: c.ts,
                            input: c.input_tokens,
                            output: c.output_tokens,
                            cache_read: c.cache_read,
                            cache_write: c.cache_write,
                            has_price: cost.has_price,
                            cost: cost.cost_usd,
                            savings: cost.cache_savings_usd,
                        });
                    }
                    self.calls_seen.insert(c.message_id.clone(), c.clone());
                }
                if !c.is_sidechain {
                    self.models.insert(c.session_id.clone(), c.model.clone());
                }
            }
            Record::ToolUse(t) => {
                let day = crate::tz::day_number(t.ts, &self.ctx.zone);
                let n = self.run(
                    INSERT_TOOL_USE,
                    params![
                        t.call_id,
                        t.message_id,
                        t.session_id,
                        t.ts,
                        t.tool,
                        t.target,
                        t.detail,
                        day
                    ],
                )?;
                if n > 0 {
                    self.deltas.tool(day, &t.session_id, &t.tool, t.ts, 1, 0);
                    self.tool_keys.insert(
                        t.call_id.clone(),
                        ToolKey {
                            session: t.session_id.clone(),
                            day: Some(day),
                            tool: t.tool.clone(),
                            ts: t.ts,
                            is_error: false,
                        },
                    );
                    return Ok(Some(t.call_id.clone()));
                }
                // Ya existía (relectura): completa las columnas añadidas después.
                self.run(
                    REFRESH_TOOL_USE,
                    params![t.detail, t.session_id, t.ts, t.call_id],
                )?;
            }
            Record::ToolResult {
                call_id,
                ts,
                is_error,
                agent_id,
            } => {
                let known = match self.tool_keys.remove(call_id) {
                    Some(key) => Some(key),
                    None => self
                        .tx
                        .prepare_cached(SELECT_TOOL_KEY)?
                        .query_row([call_id], |r| {
                            Ok(ToolKey {
                                session: r.get(0)?,
                                day: r.get(1)?,
                                tool: r.get(2)?,
                                ts: r.get(3)?,
                                is_error: r.get(4)?,
                            })
                        })
                        .optional()?,
                };
                self.run(UPDATE_TOOL_RESULT, params![is_error, ts, agent_id, call_id])?;
                if let Some(mut key) = known {
                    // Una fila aún sin día la rehace entera `derived::refresh` al dárselo.
                    if let (Some(day), true) = (key.day, key.is_error != *is_error) {
                        let errors = i64::from(*is_error) - i64::from(key.is_error);
                        self.deltas
                            .tool(day, &key.session, &key.tool, key.ts, 0, errors);
                    }
                    key.is_error = *is_error;
                    self.tool_keys.insert(call_id.clone(), key);
                }
            }
            Record::Turn(t) => {
                let ts: i64 = self
                    .tx
                    .prepare_cached(UPSERT_TURN)?
                    .query_row(params![t.id, t.session_id, t.ts, t.intent], |r| r.get(0))?;
                self.new_turns
                    .entry(t.session_id.clone())
                    .and_modify(|min| *min = (*min).min(ts))
                    .or_insert(ts);
            }
            Record::Event(e) => {
                self.run(
                    INSERT_EVENT,
                    params![e.session_id, e.ts, e.kind, e.payload_json],
                )?;
            }
        }
        Ok(None)
    }
}

/// Registros de sesión siguientes al primero de un archivo, combinados como lo haría aplicar
/// cada uno con `UPSERT_SESSION`: fechas extremas, última rama, primer proyecto.
struct SessionAcc {
    started: i64,
    ended: i64,
    branch: Option<String>,
    project: Option<i64>,
    is_subagent: bool,
    merged: bool,
}

impl SessionAcc {
    fn new(ts: i64) -> Self {
        Self {
            started: ts,
            ended: ts,
            branch: None,
            project: None,
            is_subagent: false,
            merged: false,
        }
    }

    fn add(&mut self, s: &crate::providers::SessionRec, project: Option<i64>) {
        self.started = self.started.min(s.ts);
        self.ended = self.ended.max(s.ts);
        if s.git_branch.is_some() {
            self.branch.clone_from(&s.git_branch);
        }
        self.project = self.project.or(project);
        self.is_subagent |= s.is_subagent;
        self.merged = true;
    }
}

/// Nombre de proyecto y raíz del repo; los worktrees de `.claude/worktrees/` se agrupan bajo su repo.
pub fn project_of(cwd: &str) -> (String, String) {
    let norm = cwd.replace('\\', "/");
    let root = match norm.find("/.claude/worktrees/") {
        Some(i) => &cwd[..i],
        None => cwd,
    };
    let name = root
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(root)
        .to_string();
    (name, root.to_string())
}

#[cfg(test)]
#[path = "write_tests.rs"]
mod tests;
