//! Servidor MCP de AgentBoard (transporte stdio, JSON-RPC 2.0).
//!
//! Escanea los logs de los agentes a SQLite en memoria con la primera consulta de datos
//! y expone por MCP las mismas consultas que muestra el dashboard.
//!
//! Registro (ejemplo Claude Code):
//!   claude mcp add agentboard -- /ruta/a/agentboard-mcp

mod history;

use agentboard_lib::{findings, git, ingest, pricing, queries, sessions, telemetry, tz};
use anyhow::{anyhow, bail, Result};
use history::{DataSource, History};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::time::Instant;

const PROTOCOL: &str = "2025-06-18";

fn main() {
    let mut args = std::env::args_os().skip(1);
    let source = match (args.next(), args.next()) {
        (None, None) => DataSource::Local,
        (Some(flag), None) if flag == "--isolated" => DataSource::Isolated,
        _ => {
            eprintln!("Uso: agentboard-mcp [--isolated]");
            std::process::exit(2);
        }
    };
    telemetry::init();
    serve(
        std::io::stdin().lock(),
        std::io::stdout().lock(),
        source,
        history::scanner(source),
    );
}

fn serve(
    mut input: impl BufRead,
    mut out: impl Write,
    source: DataSource,
    mut scan: impl FnMut(&mut Connection, bool) -> Result<()>,
) {
    let mut history = History::new(source);
    let mut line = String::new();
    loop {
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) => break, // EOF: el cliente cerró
            Ok(_) => {}
            Err(_) => break,
        }
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(&line) {
            Ok(req) => handle(&req, source, |name, args| {
                history.call(name, args, Instant::now(), &mut scan)
            }),
            Err(_) => Some(error(Value::Null, -32700, "Parse error")),
        };
        if let Some(resp) = resp {
            write_msg(&mut out, &resp);
        }
    }
}

/// `get_prices`: el catálogo vigente, su fecha y el mismo listado que la vista Precios.
fn prices_response(
    conn: &Connection,
    f: &queries::Filter,
    catalog: &pricing::source::CatalogState,
) -> Result<Value> {
    let status = catalog.status();
    Ok(json!({
        "catalog": status.catalog,
        "updatedAt": status.updated_at,
        "prices": pricing::list_prices(conn, f, &catalog.catalog)?,
    }))
}

/// Enruta un mensaje JSON-RPC. Devuelve `None` para notificaciones (sin `id`, sin respuesta).
fn handle(
    req: &Value,
    source: DataSource,
    run: impl FnOnce(&str, &Value) -> Result<Value>,
) -> Option<Value> {
    // Sin `id` (o con id null) es una notificación: JSON-RPC 2.0 prohíbe responderla,
    // sea cual sea el método (también un `ping` enviado como notificación).
    let id = req.get("id").filter(|v| !v.is_null()).cloned()?;
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    match method {
        "initialize" => Some(result(Some(id), initialize(req, source))),
        "ping" => Some(result(Some(id), json!({}))),
        "tools/list" => Some(result(Some(id), json!({ "tools": tools_list() }))),
        "tools/call" => Some(tools_call(Some(id), req, run)),
        // Método desconocido con id: error JSON-RPC.
        _ => Some(error(id, -32601, "Method not found")),
    }
}

/// Versiones del protocolo MCP que este servidor implementa.
const SUPPORTED: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

fn initialize(req: &Value, source: DataSource) -> Value {
    // Negociación del ciclo de vida MCP: si el cliente pide una versión soportada se
    // responde esa; si no, la nuestra más reciente (y el cliente decide si le vale).
    let pv = match req["params"]["protocolVersion"].as_str() {
        Some(v) if SUPPORTED.contains(&v) => v,
        _ => PROTOCOL,
    };
    let instructions = match source {
        DataSource::Local => "Datos de uso (coste, tokens, sesiones, actividad, herramientas, modelos, precios, proyectos) de tus agentes de código, leídos de sus logs locales. Casi todas las herramientas aceptan un filtro opcional: period (today, 7d, 30d, 60d, 90d, all), agents (ids), projects (ids) y no_project (solo sesiones sin proyecto).",
        DataSource::Isolated => "Modo aislado. El historial está vacío y los precios proceden del catálogo integrado.",
    };
    json!({
        "protocolVersion": pv,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "agentboard", "version": env!("CARGO_PKG_VERSION") },
        "instructions": instructions,
    })
}

fn tools_call(
    id: Option<Value>,
    req: &Value,
    run: impl FnOnce(&str, &Value) -> Result<Value>,
) -> Value {
    let name = req["params"]["name"].as_str().unwrap_or("");
    let args = &req["params"]["arguments"];
    match run(name, args) {
        // Éxito: el resultado va como texto JSON dentro de `content`.
        Ok(v) => result(
            id,
            json!({ "content": [{ "type": "text", "text": v.to_string() }] }),
        ),
        // Error de herramienta: resultado con isError, sin cerrar la conexión.
        Err(e) => result(
            id,
            json!({ "content": [{ "type": "text", "text": format!("Error: {e:#}") }], "isError": true }),
        ),
    }
}

/// Ejecuta una herramienta y devuelve su JSON de resultado.
fn run_tool(conn: &Connection, name: &str, args: &Value, source: DataSource) -> Result<Value> {
    let zone = tz::system_name();
    let now = ingest::now_ms();
    let f = || filter_from(args, now, &zone);
    let by = |g: &str| -> Result<Value> {
        Ok(serde_json::to_value(queries::breakdown(conn, &f()?, g)?)?)
    };
    match name {
        "get_summary" => Ok(serde_json::to_value(queries::summary(conn, &f()?, now)?)?),
        "get_cost_by_agent" => by("agent"),
        "get_cost_by_model" => by("model"),
        "get_cost_by_project" => by("project"),
        "get_cost_by_branch" => by("branch"),
        // La misma clasificación por turnos que el apartado By Activity (con 1-shot).
        "get_activity" => Ok(serde_json::to_value(agentboard_lib::insights::activity(
            conn,
            &f()?,
        )?)?),
        "get_tools" => by("tool"),
        "get_shell_commands" => by("command"),
        "get_skills" => by("skill"),
        "get_mcp_servers" => by("mcp"),
        "get_agent_types" => by("agent_type"),
        "get_daily" => Ok(serde_json::to_value(queries::timeseries(
            conn,
            &f()?,
            "day",
            &zone,
        )?)?),
        "get_hourly" => Ok(serde_json::to_value(queries::timeseries(
            conn,
            &f()?,
            "hour",
            &zone,
        )?)?),
        "list_agents" => Ok(serde_json::to_value(queries::list_agents(conn, &f()?)?)?),
        "list_projects" => Ok(serde_json::to_value(queries::list_projects(conn, &f()?)?)?),
        "get_prices" => prices_response(conn, &f()?, &pricing::source::current()),
        "get_insights" => Ok(serde_json::to_value(findings::compute(
            conn,
            &f()?,
            now,
            &zone,
        )?)?),
        "get_git_overview" => git_overview_tool(
            conn,
            &git::ProcessGit::default(),
            &f()?,
            source.settings_path().as_deref(),
            now,
            &zone,
            git::Budget::starting_now,
        ),
        "get_projects" => Ok(serde_json::to_value(sessions::list_projects(conn, &f()?)?)?),
        "get_project_detail" => {
            let key = args["key"]
                .as_str()
                .ok_or_else(|| anyhow!("falta el argumento key (de get_projects)"))?;
            Ok(serde_json::to_value(sessions::project_detail(
                conn,
                key,
                &f()?,
                &zone,
            )?)?)
        }
        "get_sessions" => {
            let limit = args["limit"].as_u64().map(|n| n as usize).unwrap_or(50);
            Ok(serde_json::to_value(sessions::list_sessions(
                conn,
                &f()?,
                Some(limit),
            )?)?)
        }
        "get_session_detail" => {
            let id = args["id"]
                .as_str()
                .ok_or_else(|| anyhow!("falta el argumento id"))?;
            if !sessions::exists(conn, id)? {
                bail!("no existe la sesión {id}");
            }
            Ok(serde_json::to_value(sessions::session_detail(conn, id)?)?)
        }
        other => bail!("herramienta desconocida: {other}"),
    }
}

/// Construye el `Filter` a partir de los argumentos de la herramienta. Los tipos se
/// validan: un filtro mal escrito devuelve error, nunca amplía la consulta en silencio.
fn filter_from(args: &Value, now: i64, zone: &str) -> Result<queries::Filter> {
    let (from, to) = match args.get("period") {
        None | Some(Value::Null) => (None, None),
        Some(p) => period_range(
            p.as_str()
                .ok_or_else(|| anyhow!("period debe ser texto: today, 7d, 30d, 60d, 90d o all"))?,
            now,
            zone,
        )?,
    };
    let agents = match args.get("agents") {
        None | Some(Value::Null) => None,
        Some(a) => Some(
            a.as_array()
                .ok_or_else(|| anyhow!("agents debe ser una lista de ids de agente (texto)"))?
                .iter()
                .map(|x| {
                    x.as_str()
                        .map(String::from)
                        .ok_or_else(|| anyhow!("cada agente debe ser un id de texto"))
                })
                .collect::<Result<Vec<_>>>()?,
        ),
    };
    let projects = match args.get("projects") {
        None | Some(Value::Null) => None,
        Some(p) => Some(
            p.as_array()
                .ok_or_else(|| anyhow!("projects debe ser una lista de ids numéricos"))?
                .iter()
                .map(|x| {
                    x.as_i64()
                        .ok_or_else(|| anyhow!("cada proyecto debe ser un id numérico"))
                })
                .collect::<Result<Vec<_>>>()?,
        ),
    };
    let no_project = match args.get("no_project") {
        None | Some(Value::Null) => false,
        Some(v) => v
            .as_bool()
            .ok_or_else(|| anyhow!("no_project debe ser booleano"))?,
    };
    Ok(queries::Filter {
        from,
        to,
        agents,
        projects,
        no_project,
    })
}

/// Traduce un periodo a rango `[from, to)` en epoch ms (últimos N días incluido hoy, hora local).
fn period_range(p: &str, now: i64, zone: &str) -> Result<(Option<i64>, Option<i64>)> {
    let days = match p {
        "today" => 1,
        "7d" => 7,
        "30d" => 30,
        "60d" => 60,
        "90d" => 90,
        "all" => return Ok((None, None)),
        other => bail!("periodo desconocido: {other} (usa today, 7d, 30d, 60d, 90d o all)"),
    };
    let start = tz::period_start(now, days - 1, &tz::parse(zone))
        .ok_or_else(|| anyhow!("no se pudo calcular el inicio del periodo"))?;
    Ok((Some(start), None))
}

/// Esquema del filtro común a casi todas las herramientas.
fn filter_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "period": { "type": "string", "enum": ["today", "7d", "30d", "60d", "90d", "all"], "description": "Periodo: hoy (desde el inicio del día local), últimos N días o todo; por defecto, todo." },
            "agents": { "type": "array", "items": { "type": "string" }, "description": "IDs de agente a incluir; por defecto, todos." },
            "projects": { "type": "array", "items": { "type": "integer" }, "description": "IDs de proyecto a incluir; por defecto, todos." },
            "no_project": { "type": "boolean", "description": "true = solo las sesiones sin proyecto detectado; por defecto, false (todas)." }
        }
    })
}

fn tools_list() -> Vec<Value> {
    let f = |name: &str, desc: &str| json!({ "name": name, "description": desc, "inputSchema": filter_schema() });
    vec![
        f("get_summary", "Resumen del periodo: coste, llamadas, sesiones, cache hit, ahorro por caché, burn rate y modelos sin precio."),
        f("get_cost_by_agent", "Coste, llamadas y sesiones por agente (Claude Code, Codex, Gemini, OpenCode…)."),
        f("get_cost_by_model", "Coste, llamadas y cache hit por modelo."),
        f("get_cost_by_project", "Coste, llamadas y overhead de contexto por proyecto."),
        f("get_cost_by_branch", "Coste y llamadas por rama de git."),
        f("get_activity", "Coste, turnos y 1-shot por tipo de actividad (coding, testing, debugging, exploración…), clasificando cada turno como el apartado By Activity."),
        f("get_tools", "Uso y número de errores por herramienta nativa (Bash, Read, Edit…)."),
        f("get_shell_commands", "Comandos de shell más ejecutados."),
        f("get_skills", "Skills y subagentes invocados."),
        f("get_mcp_servers", "Servidores MCP usados y su actividad."),
        f("get_agent_types", "Subagentes de todos los agentes (Claude Code, Codex, Gemini, OpenCode, Cursor…) por agente y tipo, con llamadas y coste."),
        f("get_daily", "Serie diaria: coste, llamadas, sesiones y tokens por día."),
        f("get_hourly", "Serie por horas (hora local): coste, llamadas, sesiones y tokens por hora; pensada para periodos cortos como today o 7d."),
        f("get_insights", "Avisos automáticos del periodo (compactaciones, modelo caro en tareas sencillas, herramientas que fallan, picos de gasto, caída del cache hit), del más grave al menos."),
        f("get_git_overview", "Coste en IA por rama y por commit de los repos git locales de los proyectos (lee git en modo solo lectura): KPIs, serie diaria, ramas con su estado y últimos commits con su coste. Si se agota el plazo, devuelve un informe parcial y lista en unread los proyectos que quedaron por leer. Solo cuenta los commits de los emails de la cuenta de GitHub conectada en AgentBoard; sin cuenta conectada responde con un error que pide conectarla."),
        f("list_agents", "Agentes detectados en esta máquina, con su coste y carpeta de logs."),
        f("list_projects", "Proyectos detectados, con su coste."),
        f("get_prices", "Catálogo de precios vigente (catalog: cache o snapshot, y updatedAt en epoch ms) y precios por modelo (entrada, salida, lectura de caché y escritura a 5 min y 1 h, USD por millón de tokens) con su origen (litellm, snapshot, manual, modelsdev, local, free (gratuito del proveedor), reported o missing) y su uso en el periodo: los modelos usados, primero los que no tienen precio."),
        json!({ "name": "get_data_info", "description": "Rango de fechas, totales del historial cargado y hora del último escaneo completado (lastScanCompletedAt, en epoch ms).", "inputSchema": { "type": "object", "properties": {} } }),
        json!({ "name": "refresh", "description": "Relee los cambios del historial de forma incremental, con un mínimo de 30 segundos entre intentos. Devuelve si se actualizó y la hora del último escaneo completado.", "inputSchema": { "type": "object", "properties": {} } }),
        {
            let mut schema = filter_schema();
            schema["properties"]["limit"] = json!({ "type": "integer", "minimum": 1, "maximum": 500, "description": "Máximo de sesiones (las más recientes); por defecto, 50." });
            json!({ "name": "get_sessions", "description": "Sesiones del periodo, más recientes primero: agente, proyecto, rama, modelo principal, coste, turnos, compactaciones y errores de herramientas.", "inputSchema": schema })
        },
        f("get_projects", "Proyectos del periodo (agrupados por repo), del más caro al más barato: agentes, ramas, modelo principal, sesiones, tiempo activo, turnos, compactaciones y coste."),
        {
            let mut schema = filter_schema();
            schema["properties"]["key"] = json!({ "type": "string", "description": "Clave del proyecto (campo key de get_projects; \"\" = sin proyecto)." });
            schema["required"] = json!(["key"]);
            json!({ "name": "get_project_detail", "description": "Detalle de un proyecto: serie diaria, actividades, modelos, ramas, sus sesiones y latencia p50/p95 por herramienta.", "inputSchema": schema })
        },
        json!({ "name": "get_session_detail", "description": "Detalle de una sesión: coste acumulado, compactaciones, turnos con su actividad y coste, modelos y latencia (p50/p95) por herramienta.", "inputSchema": { "type": "object", "properties": { "id": { "type": "string", "description": "Id de la sesión (de get_sessions)." } }, "required": ["id"] } }),
    ]
}

/// Resumen de Git con los commits de los `githubEmails` de `settings.json`; el token y el almacén
/// de credenciales quedan fuera del servidor MCP.
fn git_overview_tool(
    conn: &Connection,
    git: &dyn git::GitCli,
    filter: &queries::Filter,
    settings_path: Option<&std::path::Path>,
    now: i64,
    zone: &str,
    start_budget: impl FnOnce(std::time::Duration) -> git::Budget,
) -> Result<Value> {
    let emails = settings_path
        .map(agentboard_lib::settings::load_from)
        .unwrap_or_default()
        .github_emails;
    if emails.is_empty() {
        bail!("Conecta tu cuenta de GitHub en AgentBoard para ver el resumen de Git");
    }
    let budget = start_budget(git::REPORT_BUDGET);
    Ok(serde_json::to_value(git::overview_within(
        conn, git, filter, &emails, zone, now, &budget,
    )?)?)
}

// --- utilidades JSON-RPC ---

fn result(id: Option<Value>, value: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id.unwrap_or(Value::Null), "result": value })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn write_msg(out: &mut impl Write, msg: &Value) {
    let mut s = msg.to_string();
    s.push('\n');
    let _ = out.write_all(s.as_bytes());
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use agentboard_lib::db;
    use chrono::TimeZone;

    fn handle(conn: &Connection, req: &Value) -> Option<Value> {
        super::handle(req, DataSource::Isolated, |name, args| {
            run_tool(conn, name, args, DataSource::Isolated)
        })
    }

    fn tools_call(conn: &Connection, id: Option<Value>, req: &Value) -> Value {
        super::tools_call(id, req, |name, args| {
            run_tool(conn, name, args, DataSource::Isolated)
        })
    }

    fn filter_from(args: &Value) -> Result<queries::Filter> {
        super::filter_from(args, ingest::now_ms(), "UTC")
    }

    #[test]
    fn periodos_conformes_con_la_ui_en_cambios_de_hora() {
        let vectors: Vec<Value> = serde_json::from_str(include_str!(
            "../../../src/lib/__tests__/period-conformance.json"
        ))
        .unwrap();
        let ms = |date: &str| {
            chrono::DateTime::parse_from_rfc3339(date)
                .unwrap()
                .timestamp_millis()
        };
        for case in vectors {
            let now = ms(case["now"].as_str().unwrap());
            let period = case["period"].as_str().unwrap();
            let zone = case["zone"].as_str().unwrap();
            let from = case["from"].as_str().map(ms);
            assert_eq!(
                period_range(period, now, zone).unwrap(),
                (from, None),
                "{case}"
            );
        }
        assert!(period_range("xx", 0, "UTC").is_err());
    }

    #[test]
    fn lista_todas_las_herramientas() {
        let tools = tools_list();
        assert!(tools.len() >= 22);
        assert!(tools.iter().any(|t| t["name"] == "get_project_detail"));
        assert!(tools.iter().any(|t| t["name"] == "get_session_detail"));
        assert!(tools.iter().any(|t| t["name"] == "get_summary"));
        assert!(tools.iter().any(|t| t["name"] == "get_hourly"));
        assert!(tools.iter().any(|t| t["name"] == "get_prices"));
        let git = tools
            .iter()
            .find(|t| t["name"] == "get_git_overview")
            .unwrap();
        assert!(git["description"].as_str().unwrap().contains("unread"));
        let refresh = tools.iter().find(|t| t["name"] == "refresh").unwrap();
        assert_eq!(refresh["inputSchema"]["properties"], json!({}));
        assert!(tools.iter().all(|t| t["inputSchema"].is_object()));
        // El filtro común anuncia el campo no_project.
        let resumen = tools.iter().find(|t| t["name"] == "get_summary").unwrap();
        assert!(resumen["inputSchema"]["properties"]["no_project"].is_object());
    }

    /// Base en memoria con dos sesiones (una sin proyecto) y una llamada por sesión,
    /// separadas tres horas dentro del mismo día local.
    fn base_sembrada() -> Connection {
        let conn = db::open_in_memory().unwrap();
        let ts1 = chrono::Utc
            .with_ymd_and_hms(2026, 1, 15, 10, 0, 0)
            .unwrap()
            .timestamp_millis();
        let ts2 = ts1 + 3 * 3_600_000;
        conn.execute_batch(&format!(
            "INSERT INTO agents VALUES ('claude-code', 'Claude Code', '/', 0);
             INSERT INTO projects (id, name, cwd, repo_root) VALUES (1, 'demo', '/demo', '/demo');
             INSERT INTO sessions (id, agent_id, project_id, started_at, ended_at) VALUES
               ('s1', 'claude-code', 1, {ts1}, {ts1}),
               ('s2', 'claude-code', NULL, {ts2}, {ts2});
             INSERT INTO calls (message_id, session_id, ts, model, input_tokens) VALUES
               ('m1', 's1', {ts1}, 'claude-sonnet-4-5', 1000000),
               ('m2', 's2', {ts2}, 'modelo-fantasma', 1000000);"
        ))
        .unwrap();
        pricing::sync_prices(&conn, &pricing::source::current().catalog).unwrap();
        conn
    }

    /// Llama a una herramienta y devuelve su JSON (falla el test si dio error).
    fn llama(conn: &Connection, nombre: &str, args: Value) -> Value {
        let r = tools_call(
            conn,
            Some(json!(1)),
            &json!({ "params": { "name": nombre, "arguments": args } }),
        );
        assert_ne!(r["result"]["isError"], true, "{nombre} falló: {r}");
        serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    #[test]
    fn filtro_no_project_limita_a_sesiones_sin_proyecto() {
        // Tipado estricto: si no es booleano, error; nunca filtro ampliado.
        assert!(filter_from(&json!({ "no_project": "sí" })).is_err());
        assert!(filter_from(&json!({ "no_project": 1 })).is_err());
        assert!(!filter_from(&json!({})).unwrap().no_project);
        assert!(
            filter_from(&json!({ "no_project": true }))
                .unwrap()
                .no_project
        );

        let conn = base_sembrada();
        assert_eq!(llama(&conn, "get_summary", json!({}))["calls"], 2);
        let sin = llama(&conn, "get_summary", json!({ "no_project": true }));
        assert_eq!(sin["calls"], 1);
        assert_eq!(sin["sessions"], 1);
        // Con false, igual que sin el campo.
        let con = llama(&conn, "get_summary", json!({ "no_project": false }));
        assert_eq!(con["calls"], 2);
        // Y el tipo incorrecto llega al cliente como isError, con la conexión viva.
        let r = tools_call(
            &conn,
            Some(json!(2)),
            &json!({ "params": { "name": "get_summary", "arguments": { "no_project": "x" } } }),
        );
        assert_eq!(r["result"]["isError"], true);
    }

    #[test]
    fn get_hourly_agrupa_por_horas_y_get_daily_por_dias() {
        let conn = base_sembrada();
        // Dos llamadas separadas tres horas: dos cubos horarios, con una llamada cada uno.
        let horas = llama(&conn, "get_hourly", json!({}));
        let horas = horas.as_array().unwrap();
        assert_eq!(horas.len(), 2);
        assert!(horas.iter().all(|p| p["calls"] == 1));
        assert!(horas[0]["ts"].as_i64().unwrap() < horas[1]["ts"].as_i64().unwrap());
        // A mediodía UTC caen en el mismo día local: get_daily sigue dando un solo cubo.
        let dias = llama(&conn, "get_daily", json!({}));
        assert_eq!(dias.as_array().unwrap().len(), 1);
        assert_eq!(dias[0]["calls"], 2);
        // El filtro común también aplica a la serie horaria.
        let sin = llama(&conn, "get_hourly", json!({ "no_project": true }));
        assert_eq!(sin.as_array().unwrap().len(), 1);
    }

    #[test]
    fn get_prices_da_precio_origen_y_uso() {
        let conn = base_sembrada();
        let respuesta = llama(&conn, "get_prices", json!({}));
        let filas = respuesta["prices"].as_array().unwrap();
        // Primero los modelos usados sin precio, con su uso del periodo.
        assert_eq!(filas[0]["model"], "modelo-fantasma");
        assert_eq!(filas[0]["source"], "missing");
        assert_eq!(filas[0]["calls"], 1);
        assert!(filas[0]["prices"].is_null());
        // Un modelo usado con precio del catálogo: sus cinco precios, su origen y su coste.
        let sonnet = filas
            .iter()
            .find(|r| r["model"] == "claude-sonnet-4-5")
            .unwrap();
        let origen = pricing::source::current()
            .catalog
            .resolve("claude-sonnet-4-5")
            .unwrap()
            .origin
            .as_str();
        assert_eq!(sonnet["source"], origen);
        assert_eq!(sonnet["calls"], 1);
        assert_eq!(sonnet["prices"].as_array().unwrap().len(), 5);
        assert!(sonnet["costUsd"].as_f64().unwrap() > 0.0);
        // Respeta el filtro común: sin proyecto, el modelo con precio no se usó y no sale.
        let sin = llama(&conn, "get_prices", json!({ "no_project": true }));
        let modelos: Vec<&str> = sin["prices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["model"].as_str().unwrap())
            .collect();
        assert_eq!(modelos, vec!["modelo-fantasma"]);
    }

    #[test]
    fn get_prices_indica_el_catalogo_y_su_fecha() {
        let conn = base_sembrada();
        let sin_cache = tempfile::tempdir().unwrap();
        let snapshot = pricing::source::startup_catalog(Some(sin_cache.path()));
        let r = prices_response(&conn, &queries::Filter::default(), &snapshot).unwrap();
        assert_eq!(r["catalog"], "snapshot");
        assert_eq!(r["updatedAt"], pricing::catalog::embedded_generated_at());
        assert!(r["prices"].is_array());

        let con_cache = tempfile::tempdir().unwrap();
        let fecha_de_la_cache = 1_800_000_000_000_i64;
        std::fs::write(
            con_cache.path().join(pricing::source::CACHE_FILE),
            format!(r#"{{"schemaVersion": 1, "fetchedAt": {fecha_de_la_cache}, "data": {{}}}}"#),
        )
        .unwrap();
        let cache = pricing::source::startup_catalog(Some(con_cache.path()));
        let r = prices_response(&conn, &queries::Filter::default(), &cache).unwrap();
        assert_eq!(
            (r["catalog"].as_str(), r["updatedAt"].as_i64()),
            (Some("cache"), Some(fecha_de_la_cache))
        );
    }

    #[test]
    fn enruta_metodos() {
        let conn = db::open_in_memory().unwrap();
        // tools/list responde con la lista
        let resp = handle(
            &conn,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
        )
        .unwrap();
        assert!(resp["result"]["tools"].is_array());
        // método desconocido con id → error JSON-RPC
        let resp = handle(
            &conn,
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "no_existe" }),
        )
        .unwrap();
        assert_eq!(resp["error"]["code"], -32601);
        // notificación → sin respuesta
        assert!(handle(
            &conn,
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
        )
        .is_none());
    }

    #[test]
    fn negocia_version_y_no_responde_notificaciones() {
        let conn = db::open_in_memory().unwrap();
        let init = |v: Value| {
            handle(
                &conn,
                &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
                         "params": { "protocolVersion": v } }),
            )
            .unwrap()
        };
        // Versión desconocida o mal tipada: se ofrece la nuestra, no se repite la suya.
        assert_eq!(
            init(json!("2099-01-01"))["result"]["protocolVersion"],
            PROTOCOL
        );
        assert_eq!(init(json!(42))["result"]["protocolVersion"], PROTOCOL);
        // Versión soportada: se confirma esa misma.
        assert_eq!(
            init(json!("2025-03-26"))["result"]["protocolVersion"],
            "2025-03-26"
        );
        // `ping` como petición responde; como notificación (sin id o id null), no.
        assert!(handle(
            &conn,
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" })
        )
        .is_some());
        assert!(handle(&conn, &json!({ "jsonrpc": "2.0", "method": "ping" })).is_none());
        assert!(handle(
            &conn,
            &json!({ "jsonrpc": "2.0", "id": Value::Null, "method": "ping" })
        )
        .is_none());
        // Método desconocido sin id: notificación desconocida, tampoco se responde.
        assert!(handle(&conn, &json!({ "jsonrpc": "2.0", "method": "no_existe" })).is_none());
    }

    #[test]
    fn filtro_mal_tipado_es_error_no_consulta_ampliada() {
        // Tipos incorrectos: error de herramienta, nunca «sin filtro».
        assert!(filter_from(&json!({ "agents": "codex" })).is_err());
        assert!(filter_from(&json!({ "agents": ["codex", 3] })).is_err());
        assert!(filter_from(&json!({ "period": 123 })).is_err());
        assert!(filter_from(&json!({ "projects": ["uno"] })).is_err());
        // Bien tipado o ausente: funciona igual que antes.
        let f = filter_from(&json!({ "agents": ["codex"], "projects": [1, 2] })).unwrap();
        assert_eq!(f.agents.as_deref(), Some(&["codex".to_string()][..]));
        assert_eq!(f.projects.as_deref(), Some(&[1, 2][..]));
        assert!(filter_from(&Value::Null).unwrap().agents.is_none());
        // Y el error llega al cliente como isError, con la conexión viva.
        let conn = db::open_in_memory().unwrap();
        let r = tools_call(
            &conn,
            Some(json!(9)),
            &json!({ "params": { "name": "get_summary", "arguments": { "agents": "codex" } } }),
        );
        assert_eq!(r["result"]["isError"], true);
    }

    #[test]
    fn herramienta_con_periodo_invalido_da_error_controlado() {
        let conn = db::open_in_memory().unwrap();
        let resp = tools_call(
            &conn,
            Some(json!(3)),
            &json!({ "params": { "name": "get_summary", "arguments": { "period": "año" } } }),
        );
        assert_eq!(resp["result"]["isError"], true);
    }

    #[test]
    fn detalle_de_sesion_inexistente_da_error_controlado() {
        let conn = db::open_in_memory().unwrap();
        let r = tools_call(
            &conn,
            Some(json!(1)),
            &json!({ "params": { "name": "get_session_detail", "arguments": { "id": "nada" } } }),
        );
        assert_eq!(r["result"]["isError"], true);
    }

    #[test]
    fn herramienta_desconocida_da_error_controlado() {
        let conn = db::open_in_memory().unwrap();
        let resp = tools_call(
            &conn,
            Some(json!(4)),
            &json!({ "params": { "name": "no_existe", "arguments": {} } }),
        );
        assert_eq!(resp["result"]["isError"], true);
    }

    /// `GitCli` que anota cada invocación y agota el tiempo del proceso.
    #[derive(Default)]
    struct SpyGit(std::sync::Mutex<Vec<Vec<String>>>);

    impl git::GitCli for SpyGit {
        fn run(&self, _: &std::path::Path, args: &[&str]) -> Result<String, git::GitError> {
            self.0
                .lock()
                .unwrap()
                .push(args.iter().map(|a| a.to_string()).collect());
            Err(git::GitError::Timeout)
        }
    }

    fn settings_file(content: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, content).unwrap();
        (dir, path)
    }

    #[test]
    fn el_resumen_de_git_devuelve_unread_al_agotar_el_plazo() {
        use std::{sync::Arc, time::Duration};

        let conn = db::open_in_memory().unwrap();
        conn.execute("INSERT INTO agents VALUES ('a','A','/',0)", [])
            .unwrap();
        let repos = tempfile::tempdir().unwrap();
        for (id, name) in [(1, "primero"), (2, "segundo")] {
            let root = repos.path().join(id.to_string());
            std::fs::create_dir(&root).unwrap();
            conn.execute(
                "INSERT INTO projects (id,name,cwd,repo_root) VALUES (?1,?2,?3,?3)",
                rusqlite::params![id, name, root.to_str().unwrap()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO sessions (id,agent_id,project_id,started_at,ended_at)
                 VALUES (?1,'a',?2,0,0)",
                rusqlite::params![name, id],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO calls (message_id,session_id,ts,model) VALUES (?1,?1,0,'x')",
                [name],
            )
            .unwrap();
        }

        let (_dir, path) = settings_file(r#"{"githubEmails":["yo@x.com"]}"#);
        let spy = Arc::new(SpyGit::default());
        let observed_git = Arc::clone(&spy);
        let deadline = git::REPORT_BUDGET;
        let report = git_overview_tool(
            &conn,
            spy.as_ref(),
            &queries::Filter::default(),
            Some(&path),
            0,
            "UTC",
            |limit| {
                git::Budget::new(
                    Box::new(move || {
                        if observed_git.0.lock().unwrap().is_empty() {
                            deadline - Duration::from_millis(1)
                        } else {
                            deadline
                        }
                    }),
                    limit,
                )
            },
        )
        .unwrap();

        assert_eq!(report["unread"], json!(["segundo"]));
        assert_eq!(
            report["skipped"],
            json!([{"project": "primero", "reason": "timeout"}])
        );
        assert_eq!(spy.0.lock().unwrap().len(), 1);
    }

    #[test]
    fn sin_emails_de_la_cuenta_el_resumen_de_git_pide_conectar_sin_lanzar_git() {
        let conn = base_sembrada();
        for content in ["{}", r#"{"githubUser":"octocat","githubEmails":[]}"#] {
            let (_dir, path) = settings_file(content);
            let spy = SpyGit::default();
            let err = git_overview_tool(
                &conn,
                &spy,
                &queries::Filter::default(),
                Some(&path),
                0,
                "UTC",
                git::Budget::starting_now,
            )
            .unwrap_err();
            assert_eq!(
                err.to_string(),
                "Conecta tu cuenta de GitHub en AgentBoard para ver el resumen de Git"
            );
            assert!(spy.0.lock().unwrap().is_empty());
        }
    }

    /// Repo git real con un commit propio y uno ajeno; cuenta solo el de los `githubEmails`.
    #[test]
    fn el_resumen_de_git_cuenta_solo_los_commits_de_los_emails_de_los_ajustes() {
        let repo = tempfile::tempdir().unwrap();
        let root = repo.path().to_string_lossy().into_owned();
        let git_cmd = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(args)
                .output()
                .expect("git instalado");
            assert!(out.status.success(), "{args:?}: {out:?}");
        };
        git_cmd(&["init", "-q", "-b", "main"]);
        for (email, file) in [("yo@x.com", "a"), ("otro@x.com", "b")] {
            std::fs::write(repo.path().join(file), file).unwrap();
            git_cmd(&["add", file]);
            git_cmd(&[
                "-c",
                &format!("user.email={email}"),
                "-c",
                "user.name=x",
                "commit",
                "-q",
                "-m",
                file,
            ]);
        }
        let conn = db::open_in_memory().unwrap();
        conn.execute("INSERT INTO agents VALUES ('a','A','/',0)", [])
            .unwrap();
        conn.execute(
            "INSERT INTO projects (id,name,cwd,repo_root) VALUES (1,'p',?1,?1)",
            [&root],
        )
        .unwrap();
        let now = ingest::now_ms();
        conn.execute(
            "INSERT INTO sessions (id,agent_id,project_id,started_at,ended_at) VALUES ('s','a',1,0,0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO calls (message_id,session_id,ts,model,cost_usd) VALUES ('m','s',?1,'x',1)",
            [now - 1000],
        )
        .unwrap();
        let (_dir, path) = settings_file(r#"{"githubEmails":["yo@x.com"]}"#);
        let overview = git_overview_tool(
            &conn,
            &git::ProcessGit::default(),
            &queries::Filter::default(),
            Some(&path),
            now,
            "UTC",
            git::Budget::starting_now,
        )
        .unwrap();
        assert_eq!(overview["repos"], 1);
        assert_eq!(overview["commits"], 1);
        assert_eq!(overview["commitsLatest"][0]["subject"], "a");
    }

    #[test]
    fn el_servidor_mcp_no_accede_al_almacen_de_credenciales() {
        let source = include_str!("main.rs");
        for forbidden in ["secrets::", "KeyringStore", "SecretStore", "keyring"] {
            let needle = format!("use agentboard_lib::github::{forbidden}");
            assert!(!source.contains(&needle), "{needle}");
        }
        let code = source.split("#[cfg(test)]").next().unwrap();
        for forbidden in [
            "secrets",
            "Keyring",
            "keyring",
            "githubToken",
            "github_token",
        ] {
            assert!(!code.contains(forbidden), "{forbidden}");
        }
    }

    #[test]
    fn el_resumen_de_git_responde_con_el_contrato() {
        let conn = base_sembrada();
        let (_dir, path) = settings_file(r#"{"githubEmails":["yo@x.com"]}"#);
        let v = git_overview_tool(
            &conn,
            &git::ProcessGit::default(),
            &queries::Filter::default(),
            Some(&path),
            ingest::now_ms(),
            "UTC",
            git::Budget::starting_now,
        )
        .unwrap();
        assert_eq!(v["gitAvailable"], true);
        assert_eq!(v["repos"], 0);
        assert!(v["commitsLatest"].is_array());
        assert_eq!(v["unread"], json!([]));
    }
}
