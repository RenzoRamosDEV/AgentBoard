use super::*;
use crate::providers::{CallRec, EventRec, SessionRec, ToolUseRec, TurnRec};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;

const SID: &str = "0f6c1c1e-0000-4000-8000-000000000001";
const CHILD: &str = "7a1d2b3c-0000-4000-8000-0000000000aa";

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

fn session_path() -> PathBuf {
    p(&format!("/r/2026/12/15/{SID}/session.jsonl"))
}

fn subagent_path() -> PathBuf {
    p(&format!(
        "/r/2026/12/15/{SID}/subagent/{CHILD}/session.jsonl"
    ))
}

/// Envoltura de la documentación oficial de Meta.
fn official(seq: i64, us: i64, payload: Value) -> String {
    json!({
        "sequence": seq,
        "recorded_at": us,
        "record_type": "event",
        "durability": "durable",
        "payload_type": "run",
        "payload": payload,
    })
    .to_string()
}

/// Envoltura que describen los lectores de terceros.
fn third_party(seq: i64, us: i64, payload: Value) -> String {
    json!({
        "schema_version": 1,
        "id": format!("r-{seq}"),
        "stream": {"kind": "session", "id": SID},
        "sequence": seq,
        "recorded_at": us,
        "record_type": "event",
        "payload_type": "run",
        "payload": payload,
    })
    .to_string()
}

fn run(event: &str, extra: Value) -> Value {
    let mut v = json!({"kind": "run", "event": event});
    for (k, val) in extra.as_object().unwrap() {
        v[k] = val.clone();
    }
    v
}

fn parse(p: &MuseCode, path: &Path, line: &str) -> Vec<Record> {
    p.parse_line(path, line).unwrap()
}

fn calls(recs: &[Record]) -> Vec<CallRec> {
    recs.iter()
        .filter_map(|r| match r {
            Record::Call(c) => Some(c.clone()),
            _ => None,
        })
        .collect()
}

fn turns(recs: &[Record]) -> Vec<TurnRec> {
    recs.iter()
        .filter_map(|r| match r {
            Record::Turn(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

fn tools(recs: &[Record]) -> Vec<ToolUseRec> {
    recs.iter()
        .filter_map(|r| match r {
            Record::ToolUse(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

fn sessions(recs: &[Record]) -> Vec<SessionRec> {
    recs.iter()
        .filter_map(|r| match r {
            Record::Session(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

const US: i64 = 1_789_790_455_896_395;
const MS: i64 = 1_789_790_455_896;

fn completed(usage: Value) -> Value {
    run("model_completed", json!({ "usage": usage }))
}

fn usage(input: i64, output: i64, cached: i64) -> Value {
    json!({"input_tokens": input, "output_tokens": output, "cached_tokens": cached})
}

// --- Identidad y raíces -------------------------------------------------------------------

#[test]
fn identidad_del_agente() {
    let m = MuseCode::default();
    assert_eq!((m.id(), m.name()), ("muse-code", "Muse Code"));
}

#[test]
fn raices_xdg_home_y_despues_las_carpetas_de_datos_de_windows() {
    assert_eq!(
        default_roots(
            Some(p("/xdg")),
            Some(p("/h")),
            Some(p("/roaming")),
            Some(p("/local"))
        ),
        vec![
            p("/xdg").join("muse").join("sessions"),
            p("/h")
                .join(".local")
                .join("share")
                .join("muse")
                .join("sessions"),
            p("/roaming").join("muse").join("sessions"),
            p("/local").join("muse").join("sessions"),
        ]
    );
}

#[test]
fn raices_solo_con_las_carpetas_de_datos() {
    assert_eq!(
        default_roots(None, None, None, Some(p("/local"))),
        vec![p("/local").join("muse").join("sessions")]
    );
    assert_eq!(
        default_roots(None, None, Some(p("/roaming")), None),
        vec![p("/roaming").join("muse").join("sessions")]
    );
}

#[test]
fn en_linux_las_carpetas_de_datos_coinciden_con_la_xdg_y_no_se_repiten() {
    let share = p("/h").join(".local").join("share");
    assert_eq!(
        default_roots(None, Some(p("/h")), Some(share.clone()), Some(share)),
        vec![p("/h")
            .join(".local")
            .join("share")
            .join("muse")
            .join("sessions")]
    );
}

#[test]
fn raices_sin_xdg_usan_la_ruta_xdg_por_defecto_del_home() {
    assert_eq!(
        default_roots(None, Some(p("/h")), None, None),
        vec![p("/h")
            .join(".local")
            .join("share")
            .join("muse")
            .join("sessions")]
    );
}

#[test]
fn raices_sin_home_ni_xdg() {
    assert_eq!(
        default_roots(Some(p("/xdg")), None, None, None),
        vec![p("/xdg").join("muse").join("sessions")]
    );
    assert!(default_roots(None, None, None, None).is_empty());
}

#[test]
fn raices_sin_duplicados() {
    assert_eq!(
        default_roots(
            Some(p("/h").join(".local").join("share")),
            Some(p("/h")),
            None,
            None
        ),
        vec![p("/h")
            .join(".local")
            .join("share")
            .join("muse")
            .join("sessions")]
    );
}

#[test]
fn raices_inyectadas_mandan() {
    let m = MuseCode::with_roots(vec![p("/falsa")]);
    assert_eq!(m.log_roots(), vec![p("/falsa")]);
}

// --- Detección ------------------------------------------------------------------------------

#[test]
fn instalado_si_existe_la_carpeta_de_sesiones_sin_mirar_el_path() {
    let dir = tempfile::tempdir().unwrap();
    let asked = RefCell::new(Vec::new());
    let fake = |bin: &str| {
        asked.borrow_mut().push(bin.to_string());
        false
    };
    assert!(installed_with(&[dir.path().to_path_buf()], fake));
}

#[test]
fn instalado_si_muse_esta_en_el_path_aunque_no_haya_carpeta() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-existe");
    let asked = RefCell::new(Vec::new());
    let fake = |bin: &str| {
        asked.borrow_mut().push(bin.to_string());
        bin == "muse"
    };
    assert!(installed_with(&[missing], fake));
    assert_eq!(asked.into_inner(), vec!["muse".to_string()]);
}

#[test]
fn no_instalado_sin_carpeta_ni_ejecutable() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("un-archivo");
    fs::write(&file, "").unwrap();
    assert!(
        !installed_with(&[file], |_| false),
        "un archivo no es una carpeta"
    );
    assert!(!installed_with(&[], |_| false));
}

#[test]
fn reconoce_las_sesiones_en_carpetas_de_fecha_y_de_subagente() {
    let m = MuseCode::with_roots(vec![p("/r")]);
    assert!(m.matches(&session_path()));
    assert!(m.matches(&subagent_path()));
    assert!(!m.matches(&p("/r/2026/12/15/x/session.jsonl.lock")));
    assert!(!m.matches(&p("/r/2026/12/15/x/notas.jsonl")));
    assert!(!m.matches(&p("/r/session-index.db")));
    assert!(!m.matches(&p("/otra/2026/12/15/x/session.jsonl")));
}

// --- Envolturas y marcas de tiempo ----------------------------------------------------------

#[test]
fn las_dos_envolturas_dan_la_misma_llamada() {
    let line_a = official(4, US, completed(usage(10, 5, 0)));
    let line_b = third_party(4, US, completed(usage(10, 5, 0)));
    let a = calls(&parse(&MuseCode::default(), &session_path(), &line_a));
    let b = calls(&parse(&MuseCode::default(), &session_path(), &line_b));
    assert_eq!(a.len(), 1);
    assert_eq!(a, b);
    assert_eq!(a[0].message_id, format!("{SID}:4"));
    assert_eq!(a[0].session_id, SID);
}

#[test]
fn recorded_at_en_microsegundos_pasa_a_milisegundos() {
    let m = MuseCode::default();
    let c = calls(&parse(
        &m,
        &session_path(),
        &official(1, US, completed(usage(1, 1, 0))),
    ));
    assert_eq!(c[0].ts, MS);
    let c = calls(&parse(
        &m,
        &session_path(),
        &official(2, 999, completed(usage(1, 1, 0))),
    ));
    assert_eq!(c[0].ts, 0, "por debajo de un milisegundo");
    let c = calls(&parse(
        &m,
        &session_path(),
        &official(3, 1_000, completed(usage(1, 1, 0))),
    ));
    assert_eq!(c[0].ts, 1, "justo un milisegundo");
}

#[test]
fn recorded_at_en_texto_rfc3339_tambien_vale() {
    let m = MuseCode::default();
    let line = json!({"sequence": 1, "recorded_at": "2026-09-25T09:57:51.467Z",
        "payload": completed(usage(1, 1, 0))})
    .to_string();
    assert_eq!(
        calls(&parse(&m, &session_path(), &line))[0].ts,
        1_790_330_271_467
    );
}

#[test]
fn sin_fecha_usa_la_ultima_vista_y_sin_ninguna_no_produce_filas() {
    let m = MuseCode::default();
    let undated = json!({"sequence": 2, "payload": completed(usage(1, 1, 0))}).to_string();
    assert!(parse(&m, &session_path(), &undated).is_empty());
    parse(
        &m,
        &session_path(),
        &official(
            3,
            US,
            run("assistant_message_committed", json!({"text": "x"})),
        ),
    );
    let c = calls(&parse(&m, &session_path(), &undated));
    assert_eq!(c[0].ts, MS);
}

// --- Tokens y modelo ------------------------------------------------------------------------

#[test]
fn tokens_de_model_completed_con_cache() {
    let m = MuseCode::default();
    let c = calls(&parse(
        &m,
        &session_path(),
        &official(1, US, completed(usage(1500, 120, 1000))),
    ));
    assert_eq!(
        (
            c[0].input_tokens,
            c[0].output_tokens,
            c[0].cache_read,
            c[0].cache_write
        ),
        (500, 120, 1000, 0)
    );
}

/// `input_tokens` incluye la caché salvo que la caché la supere: entonces vienen aparte.
#[test]
fn la_cache_se_resta_de_la_entrada_solo_si_cabe_en_ella() {
    let m = MuseCode::default();
    let tokens = |seq: i64, usage: Value| {
        let c = calls(&parse(
            &m,
            &session_path(),
            &official(seq, US, completed(usage)),
        ));
        (c[0].input_tokens, c[0].cache_read)
    };
    assert_eq!(tokens(1, usage(100, 1, 99)), (1, 99), "menor: incluida");
    assert_eq!(tokens(2, usage(100, 1, 100)), (0, 100), "igual: incluida");
    assert_eq!(tokens(3, usage(100, 1, 101)), (100, 101), "mayor: aparte");
    assert_eq!(tokens(4, usage(100, 1, 0)), (100, 0), "sin caché");
    assert_eq!(
        tokens(5, json!({"input_tokens": 100, "output_tokens": 1})),
        (100, 0),
        "sin el campo"
    );
    assert_eq!(tokens(6, usage(-5, 1, 0)), (0, 0), "negativa: a cero");
}

#[test]
fn uso_ausente_o_parcial_cuenta_como_cero() {
    let m = MuseCode::default();
    let c = calls(&parse(
        &m,
        &session_path(),
        &official(1, US, run("model_completed", json!({}))),
    ));
    assert_eq!(
        (c[0].input_tokens, c[0].output_tokens, c[0].cache_read),
        (0, 0, 0)
    );
    let c = calls(&parse(
        &m,
        &session_path(),
        &official(
            2,
            US,
            completed(json!({"output_tokens": 7, "input_tokens": "x"})),
        ),
    ));
    assert_eq!(
        (c[0].input_tokens, c[0].output_tokens, c[0].cache_read),
        (0, 7, 0)
    );
}

#[test]
fn sin_modelo_en_el_log_queda_sin_precio_como_en_cursor() {
    let m = MuseCode::default();
    let c = calls(&parse(
        &m,
        &session_path(),
        &official(1, US, completed(usage(1, 1, 0))),
    ));
    assert_eq!(c[0].model, UNKNOWN_MODEL);
    assert_eq!(UNKNOWN_MODEL, "muse-code-unknown");
}

#[test]
fn modelo_desde_los_campos_plausibles() {
    let cases = [
        json!({"model": "Muse-Spark-1.2"}),
        json!({"model_id": "muse-spark-1.2"}),
        json!({"usage": {"model": "meta/muse-spark-1.2"}}),
    ];
    for extra in cases {
        let m = MuseCode::default();
        let c = calls(&parse(
            &m,
            &session_path(),
            &official(1, US, run("model_completed", extra.clone())),
        ));
        assert_eq!(c[0].model, "muse-spark-1.2", "{extra}");
    }
}

#[test]
fn el_modelo_visto_en_un_evento_anterior_se_recuerda() {
    let m = MuseCode::default();
    parse(
        &m,
        &session_path(),
        &official(
            1,
            US,
            run(
                "started",
                json!({"prompt": "hola", "model": "muse-spark-1.2"}),
            ),
        ),
    );
    let c = calls(&parse(
        &m,
        &session_path(),
        &official(2, US, completed(usage(1, 1, 0))),
    ));
    assert_eq!(c[0].model, "muse-spark-1.2");
}

// --- Turnos ---------------------------------------------------------------------------------

#[test]
fn solo_started_cuenta_como_turno_del_usuario() {
    let m = MuseCode::default();
    let t = turns(&parse(
        &m,
        &session_path(),
        &official(1, US, run("started", json!({"prompt": "Arregla el fallo"}))),
    ));
    assert_eq!(t.len(), 1);
    assert_eq!(
        (
            t[0].id.as_str(),
            t[0].session_id.as_str(),
            t[0].ts,
            t[0].intent
        ),
        (&*format!("{SID}:1"), SID, MS, Some("debug"))
    );
    let t = turns(&parse(
        &m,
        &session_path(),
        &official(2, US, run("started", json!({"prompt": "gracias"}))),
    ));
    assert_eq!((t[0].id.clone(), t[0].intent), (format!("{SID}:2"), None));
    for event in ["assistant_message_committed", "session.resumed", "terminal"] {
        assert!(
            turns(&parse(
                &m,
                &session_path(),
                &official(3, US, run(event, json!({"prompt": "x", "text": "y"})))
            ))
            .is_empty(),
            "{event}"
        );
    }
}

#[test]
fn el_evento_puede_venir_como_objeto() {
    let m = MuseCode::default();
    let payload = json!({"kind": "run", "event": {"kind": "started", "prompt": "add a filter"}});
    let t = turns(&parse(&m, &session_path(), &official(1, US, payload)));
    assert_eq!(t[0].intent, Some("feature"));
    let payload =
        json!({"kind": "run", "event": {"type": "model_completed", "usage": usage(3, 2, 1)}});
    let c = calls(&parse(&m, &session_path(), &official(2, US, payload)));
    assert_eq!(
        (c[0].input_tokens, c[0].output_tokens, c[0].cache_read),
        (2, 2, 1)
    );
}

#[test]
fn un_started_de_subagente_no_es_un_turno() {
    let m = MuseCode::default();
    assert!(turns(&parse(
        &m,
        &subagent_path(),
        &official(1, US, run("started", json!({"prompt": "x"})))
    ))
    .is_empty());
}

// --- Herramientas ---------------------------------------------------------------------------

#[test]
fn llamadas_a_herramientas_y_sus_resultados() {
    let m = MuseCode::default();
    parse(
        &m,
        &session_path(),
        &official(1, US, completed(usage(1, 1, 0))),
    );
    let long = "x".repeat(600);
    let recs = parse(
        &m,
        &session_path(),
        &official(
            2,
            US,
            run(
                "assistant_tool_calls_committed",
                json!({"tool_calls": [
                    {"id": "a", "name": "bash", "args": {"command": "ls"}},
                    {"id": "b", "name": "read_file", "args": "{\"path\":\"a.rs\"}"},
                    {"name": "grep", "args": {"pattern": long}},
                    {"id": "d", "name": "write_file", "args": {"file_path": "b.rs"}},
                    {"id": "e", "args": {}},
                    {"id": "f", "name": "web", "args": "no es json"},
                    "no es objeto",
                ]}),
            ),
        ),
    );
    let t: Vec<_> = tools(&recs)
        .into_iter()
        .map(|t| {
            (
                t.call_id,
                t.message_id,
                t.tool,
                t.target
                    .map(|s| s.len().to_string() + ":" + &s[..s.len().min(5)]),
                t.ts,
            )
        })
        .collect();
    let msg = format!("{SID}:1");
    assert_eq!(
        t,
        vec![
            (
                "a".into(),
                msg.clone(),
                "bash".into(),
                Some("2:ls".into()),
                MS
            ),
            (
                "b".into(),
                msg.clone(),
                "read_file".into(),
                Some("4:a.rs".into()),
                MS
            ),
            (
                format!("{msg}:2"),
                msg.clone(),
                "grep".into(),
                Some("500:xxxxx".into()),
                MS
            ),
            (
                "d".into(),
                msg.clone(),
                "write_file".into(),
                Some("4:b.rs".into()),
                MS
            ),
            ("e".into(), msg.clone(), "?".into(), None, MS),
            ("f".into(), msg.clone(), "web".into(), None, MS),
        ]
    );
    let recs = parse(
        &m,
        &session_path(),
        &official(
            3,
            US + 1_000,
            run(
                "tool_result_batch_committed",
                json!({"results": [
                    {"call_id": "a", "text": "ok"},
                    {"id": "b", "text": "boom", "is_error": true},
                    {"tool_call_id": "d", "error": "denegado"},
                    {"call_id": "e", "error": null, "is_error": false},
                    {"text": "sin id"},
                ]}),
            ),
        ),
    );
    let r: Vec<_> = recs
        .iter()
        .filter_map(|r| match r {
            Record::ToolResult {
                call_id,
                ts,
                is_error,
                agent_id,
            } => Some((call_id.clone(), *ts, *is_error, agent_id.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        r,
        vec![
            ("a".into(), MS + 1, false, None),
            ("b".into(), MS + 1, true, None),
            ("d".into(), MS + 1, true, None),
            ("e".into(), MS + 1, false, None),
        ]
    );
}

#[test]
fn herramientas_antes_de_cualquier_llamada_usan_su_propio_mensaje() {
    let m = MuseCode::default();
    let recs = parse(
        &m,
        &session_path(),
        &official(
            7,
            US,
            run(
                "assistant_tool_calls_committed",
                json!({"tool_calls": [{"id": "a", "name": "bash", "args": {}}]}),
            ),
        ),
    );
    assert_eq!(tools(&recs)[0].message_id, format!("{SID}:7"));
}

#[test]
fn una_ejecucion_cancelada_es_una_interrupcion() {
    let m = MuseCode::default();
    let events = |status: &str| -> Vec<EventRec> {
        parse(
            &m,
            &session_path(),
            &official(1, US, run("terminal", json!({"status": status}))),
        )
        .into_iter()
        .filter_map(|r| match r {
            Record::Event(e) => Some(e),
            _ => None,
        })
        .collect()
    };
    assert_eq!(
        events("cancelled"),
        vec![EventRec {
            session_id: SID.into(),
            ts: MS,
            kind: "interruption".into(),
            payload_json: None
        }]
    );
    assert!(events("completed").is_empty());
    assert!(events("failed").is_empty());
}

// --- Proyecto -------------------------------------------------------------------------------

fn meta_line(seq: i64, payload_type: &str, payload: Value) -> String {
    json!({"sequence": seq, "recorded_at": US, "record_type": "event", "payload_type": payload_type, "payload": payload}).to_string()
}

fn cwd_after(lines: &[String]) -> Option<String> {
    let m = MuseCode::default();
    for l in lines {
        parse(&m, &session_path(), l);
    }
    let recs = parse(
        &m,
        &session_path(),
        &official(99, US, completed(usage(1, 1, 0))),
    );
    sessions(&recs)[0].cwd.clone()
}

#[test]
fn proyecto_desde_workspace_root() {
    for payload in [
        json!({"workspace_root": "/w"}),
        json!({"metadata": {"workspace_root": "/w"}}),
        json!({"runtime": {"session": {"metadata": {"workspace_root": "/w"}}}}),
    ] {
        assert_eq!(
            cwd_after(&[meta_line(1, "runtime.session.metadata", payload.clone())]).as_deref(),
            Some("/w"),
            "{payload}"
        );
    }
}

#[test]
fn proyecto_desde_cwd() {
    for payload in [
        json!({"route_facts": {"cwd": "/c"}}),
        json!({"runtime": {"session": {"route_facts": {"cwd": "/c"}}}}),
        json!({"cwd": "/c"}),
    ] {
        assert_eq!(
            cwd_after(&[meta_line(1, "runtime.session.route_facts", payload.clone())]).as_deref(),
            Some("/c"),
            "{payload}"
        );
    }
}

#[test]
fn workspace_root_gana_a_cwd_en_cualquier_orden_y_sin_datos_no_hay_proyecto() {
    let w = meta_line(1, "m", json!({"workspace_root": "/w"}));
    let c = meta_line(2, "m", json!({"route_facts": {"cwd": "/c"}}));
    assert_eq!(cwd_after(&[w.clone(), c.clone()]).as_deref(), Some("/w"));
    assert_eq!(cwd_after(&[c, w]).as_deref(), Some("/w"));
    assert_eq!(
        cwd_after(&[meta_line(1, "m", json!({"workspace_root": ""}))]),
        None
    );
    assert_eq!(cwd_after(&[]), None);
}

// --- retained_frame -------------------------------------------------------------------------

#[test]
fn retained_frame_se_desenvuelve() {
    let m = MuseCode::default();
    let child = official(8, US, completed(usage(30, 3, 10)));
    let started = official(7, US - 1_000, run("started", json!({"prompt": "hola"})));
    let frame = json!({"sequence": 9, "recorded_at": US + 5_000, "payload_type": "retained_frame",
        "payload": {"children": [{"record_json": started}, {"record_json": child}, {"otra": 1}]}})
    .to_string();
    let recs = parse(&m, &session_path(), &frame);
    assert_eq!(turns(&recs).len(), 1);
    let c = calls(&recs);
    assert_eq!(
        (c[0].message_id.clone(), c[0].ts, c[0].input_tokens),
        (format!("{SID}:8"), MS, 20)
    );
    assert_eq!(sessions(&recs).len(), 1);
    assert_eq!(
        sessions(&recs)[0].ts,
        MS - 1,
        "la sesión lleva la fecha de la primera fila"
    );
}

#[test]
fn retained_frame_con_hijo_ya_objeto_y_sin_fecha_hereda_la_del_marco() {
    let m = MuseCode::default();
    let frame = json!({"sequence": 9, "recorded_at": US, "payload_type": "retained_frame",
        "payload": {"children": [{"record_json": {"sequence": 8, "payload": completed(usage(1, 1, 0))}}]}})
    .to_string();
    let c = calls(&parse(&m, &session_path(), &frame));
    assert_eq!((c[0].ts, c[0].message_id.clone()), (MS, format!("{SID}:8")));
}

#[test]
fn retained_frame_con_hijo_roto_es_un_error() {
    let m = MuseCode::default();
    let frame = json!({"sequence": 9, "recorded_at": US, "payload_type": "retained_frame",
        "payload": {"children": [{"record_json": "{roto"}]}})
    .to_string();
    assert!(m.parse_line(&session_path(), &frame).is_err());
}

// --- Subagentes -----------------------------------------------------------------------------

#[test]
fn subagente_en_su_carpeta() {
    let m = MuseCode::default();
    let recs = parse(
        &m,
        &subagent_path(),
        &official(1, US, completed(usage(1, 1, 0))),
    );
    let s = sessions(&recs);
    assert_eq!((s[0].id.as_str(), s[0].is_subagent), (CHILD, true));
    let c = calls(&recs);
    assert_eq!(
        (
            c[0].session_id.as_str(),
            c[0].is_sidechain,
            c[0].agent_id.as_deref()
        ),
        (CHILD, true, Some(CHILD))
    );
    let main = calls(&parse(
        &m,
        &session_path(),
        &official(1, US, completed(usage(1, 1, 0))),
    ));
    assert_eq!(
        (main[0].is_sidechain, main[0].agent_id.clone()),
        (false, None)
    );
}

#[test]
fn una_carpeta_llamada_subagent_mas_arriba_no_convierte_en_subagente() {
    let m = MuseCode::default();
    let path = p(&format!("/subagent/r/2026/12/15/{SID}/session.jsonl"));
    let s = sessions(&parse(
        &m,
        &path,
        &official(1, US, completed(usage(1, 1, 0))),
    ));
    assert_eq!((s[0].id.as_str(), s[0].is_subagent), (SID, false));
}

// --- Tolerancia -----------------------------------------------------------------------------

#[test]
fn linea_rota_es_error_y_lo_desconocido_se_ignora() {
    let m = MuseCode::default();
    assert!(m.parse_line(&session_path(), "{roto").is_err());
    assert!(m.parse_line(&session_path(), "").is_err());
    for line in [
        "[1,2]".to_string(),
        "42".to_string(),
        json!({"sequence": 1, "recorded_at": US}).to_string(),
        json!({"sequence": 1, "recorded_at": US, "payload": "texto"}).to_string(),
        json!({"sequence": 1, "recorded_at": US, "payload_type": "telemetry", "payload": {"kind": "telemetry"}}).to_string(),
        official(1, US, run("algo_nuevo", json!({"usage": usage(1, 1, 1)}))),
        official(1, US, run("session.name.changed", json!({"name": "t"}))),
        json!({"sequence": 1, "recorded_at": US, "record_type": "session.end", "payload": {}}).to_string(),
        official(1, US, json!({"kind": "run"})),
    ] {
        assert!(parse(&m, &session_path(), &line).is_empty(), "{line}");
    }
}

#[test]
fn sin_numero_de_secuencia_el_mensaje_se_numera_por_linea() {
    let m = MuseCode::default();
    let no_seq = json!({"recorded_at": US, "payload": completed(usage(1, 1, 0))}).to_string();
    parse(
        &m,
        &session_path(),
        &official(1, US, run("terminal", json!({}))),
    );
    let c = calls(&parse(&m, &session_path(), &no_seq));
    assert_eq!(c[0].message_id, format!("{SID}:l2"));
}

#[test]
fn conoce_el_archivo_tras_leerlo_y_lo_olvida_al_reiniciar() {
    let m = MuseCode::default();
    assert!(!m.knows(&session_path()));
    parse(
        &m,
        &session_path(),
        &official(1, US, run("started", json!({"prompt": "x"}))),
    );
    assert!(m.knows(&session_path()));
    m.reset(&session_path());
    assert!(!m.knows(&session_path()));
    let t = turns(&parse(
        &m,
        &session_path(),
        &official(1, US, run("started", json!({"prompt": "x"}))),
    ));
    assert_eq!(
        t[0].id,
        format!("{SID}:1"),
        "los turnos vuelven a contar desde 1"
    );
}

// --- Sesión completa (golden) ---------------------------------------------------------------

fn render(recs: &[Record]) -> Vec<String> {
    recs.iter()
        .map(|r| match r {
            Record::Session(s) => format!(
                "session {} cwd={} ts={} sub={}",
                s.id,
                s.cwd.as_deref().unwrap_or("-"),
                s.ts,
                s.is_subagent
            ),
            Record::Turn(t) => format!(
                "turn {} ts={} intent={}",
                t.id,
                t.ts,
                t.intent.unwrap_or("-")
            ),
            Record::Call(c) => format!(
                "call {} ts={} model={} in={} out={} cache_read={} side={} agent={}",
                c.message_id,
                c.ts,
                c.model,
                c.input_tokens,
                c.output_tokens,
                c.cache_read,
                c.is_sidechain,
                c.agent_id.as_deref().unwrap_or("-")
            ),
            Record::ToolUse(t) => format!(
                "tool {} msg={} ts={} tool={} target={}",
                t.call_id,
                t.message_id,
                t.ts,
                t.tool,
                t.target.as_deref().unwrap_or("-")
            ),
            Record::ToolResult {
                call_id,
                ts,
                is_error,
                ..
            } => format!("result {call_id} ts={ts} err={is_error}"),
            Record::Event(e) => format!("event {} ts={}", e.kind, e.ts),
        })
        .collect()
}

#[test]
fn sesion_completa_coincide_con_el_golden() {
    let m = MuseCode::default();
    let mut out = Vec::new();
    for (i, line) in include_str!("golden/sesion_completa.jsonl")
        .lines()
        .enumerate()
    {
        match m.parse_line(&session_path(), line) {
            Ok(recs) => out.extend(render(&recs)),
            Err(_) => out.push(format!("error line {}", i + 1)),
        }
    }
    let golden: Vec<&str> = include_str!("golden/sesion_completa.golden")
        .lines()
        .collect();
    assert_eq!(out, golden);
}

// --- Ingesta de punta a punta con raíz falsa ------------------------------------------------

fn write_session(root: &Path, rel: &str, lines: &[String]) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, lines.join("\n") + "\n").unwrap();
}

fn count(conn: &rusqlite::Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn ingesta_recorre_carpetas_de_fecha_y_subagentes() {
    let home = tempfile::tempdir().unwrap();
    let root = default_roots(None, Some(home.path().to_path_buf()), None, None).remove(0);
    write_session(
        &root,
        &format!("2026/12/15/{SID}/session.jsonl"),
        &[
            meta_line(
                1,
                "runtime.session.metadata",
                json!({"workspace_root": "/home/dev/proyecto"}),
            ),
            official(2, US, run("started", json!({"prompt": "hola"}))),
            official(3, US + 1_000, completed(usage(10, 2, 4))),
            "{roto".into(),
        ],
    );
    write_session(
        &root,
        &format!("2026/12/15/{SID}/subagent/{CHILD}/session.jsonl"),
        &[official(1, US + 2_000, completed(usage(5, 1, 0)))],
    );
    write_session(
        &root,
        "2026/11/30/otra/session.jsonl",
        &[official(1, US, completed(usage(1, 1, 0)))],
    );
    fs::write(root.join("session-index.db"), "no es una base").unwrap();
    let provider = MuseCode::with_roots(vec![root.clone()]);
    let mut conn = crate::db::open_in_memory().unwrap();
    let main = root.join(format!("2026/12/15/{SID}/session.jsonl"));
    let read = crate::ingest::ingest_file(&mut conn, &provider, &main).unwrap();
    assert_eq!(
        (read.lines, read.bad_lines),
        (4, 1),
        "la línea rota no corta el archivo"
    );
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(provider)];
    let stats = crate::ingest::scan_all(&mut conn, &providers).unwrap();
    assert_eq!(stats.errors, 0);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 3);
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM sessions WHERE agent_id = 'muse-code'"
        ),
        3
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM turns"), 1);
    assert_eq!(count(&conn, "SELECT SUM(cache_read) FROM calls"), 4);
    assert_eq!(
        fs::read_to_string(root.join("session-index.db")).unwrap(),
        "no es una base",
        "no se toca"
    );
    let catalog = crate::pricing::tests::old_table();
    crate::pricing::sync_prices(&conn, &catalog).unwrap();
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM call_costs WHERE has_price = 0 AND model = 'muse-code-unknown'"
        ),
        3,
        "sin precio: «Falta precio»"
    );
}

#[test]
fn raiz_vacia_o_inexistente_no_da_archivos_ni_errores() {
    let dir = tempfile::tempdir().unwrap();
    let empty = dir.path().join("vacia");
    fs::create_dir_all(&empty).unwrap();
    for root in [empty, dir.path().join("no-existe")] {
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(MuseCode::with_roots(vec![root]))];
        let mut conn = crate::db::open_in_memory().unwrap();
        let stats = crate::ingest::scan_all(&mut conn, &providers).unwrap();
        assert_eq!((stats.files, stats.errors, stats.records), (0, 0, 0));
    }
}

// --- Estructura de un log real (datos inventados) -------------------------------------------

/// Envoltura tal como la escribe Muse en Windows.
fn real(seq: i64, payload_type: &str, payload: Value) -> String {
    json!({
        "schema_version": 1,
        "id": format!("rec-{seq}"),
        "stream": {"kind": "session", "id": SID},
        "sequence": seq,
        "recorded_at": US,
        "record_type": "event",
        "durability": "durable",
        "payload_type": payload_type,
        "payload_schema_version": 1,
        "payload": payload,
    })
    .to_string()
}

fn real_event(seq: i64, event: Value) -> String {
    real(
        seq,
        "runtime.session",
        json!({"kind": "run", "event": event}),
    )
}

fn real_completed(seq: i64) -> String {
    real_event(
        seq,
        json!({
            "kind": "model_completed",
            "model": "muse-spark-1.3",
            "usage": {"input_tokens": 1200, "cached_tokens": 1000, "cache_read_tokens": 1000,
                      "cache_write_tokens": 0, "output_tokens": 30, "reasoning_tokens": 2},
            "duration_ms": 900,
            "finish_reason": "tool_calls",
            "estimated_prompt_tokens": 1190,
        }),
    )
}

fn record_payload(root: &str) -> Value {
    json!({"kind": "metadata", "record": {
        "workspace_root": root,
        "model_id": "muse-spark-1.3",
        "build": {"version": "0.0.0"},
        "provider_id": "proveedor",
    }})
}

#[test]
fn proyecto_desde_record_workspace_root_del_log_real() {
    for payload_type in [
        "runtime.session.metadata",
        "session.workspace_branch.observed",
    ] {
        let m = MuseCode::default();
        parse(
            &m,
            &session_path(),
            &real(1, payload_type, record_payload("C:\\proyectos\\demo")),
        );
        let recs = parse(&m, &session_path(), &real_completed(2));
        assert_eq!(
            sessions(&recs)[0].cwd.as_deref(),
            Some("C:\\proyectos\\demo"),
            "{payload_type}"
        );
    }
}

#[test]
fn record_workspace_root_vacio_no_da_proyecto() {
    assert_eq!(
        cwd_after(&[real(1, "runtime.session.metadata", record_payload(""))]),
        None
    );
}

#[test]
fn record_workspace_root_gana_a_cwd() {
    let c = meta_line(1, "m", json!({"route_facts": {"cwd": "/c"}}));
    let w = real(2, "runtime.session.metadata", record_payload("/w"));
    assert_eq!(cwd_after(&[c, w]).as_deref(), Some("/w"));
}

#[test]
fn call_id_prefiere_call_id_luego_tool_call_id_y_por_ultimo_id() {
    let cases = [
        (json!({"id": "fc_1", "call_id": "call_1"}), Some("call_1")),
        (
            json!({"id": "fc_1", "call_id": "call_1", "tool_call_id": "t_1"}),
            Some("call_1"),
        ),
        (json!({"id": "fc_1", "tool_call_id": "t_1"}), Some("t_1")),
        (json!({"id": "fc_1", "call_id": ""}), Some("fc_1")),
        (json!({"id": "fc_1"}), Some("fc_1")),
        (json!({"call_id": "", "id": ""}), None),
        (json!({}), None),
    ];
    for (v, expected) in cases {
        assert_eq!(call_id_of(&v).as_deref(), expected, "{v}");
    }
}

#[test]
fn llamada_y_resultado_del_log_real_se_emparejan_por_call_id() {
    let m = MuseCode::default();
    parse(&m, &session_path(), &real_completed(1));
    let recs = parse(
        &m,
        &session_path(),
        &real_event(
            2,
            json!({"kind": "assistant_tool_calls_committed", "tool_calls": [
                {"id": "fc_abc", "call_id": "call_xyz", "name": "powershell",
                 "args": "{\"command\":\"Get-ChildItem\"}"},
            ]}),
        ),
    );
    let t = tools(&recs);
    assert_eq!(
        (
            t[0].call_id.as_str(),
            t[0].tool.as_str(),
            t[0].target.as_deref()
        ),
        ("call_xyz", "powershell", Some("Get-ChildItem"))
    );
    let recs = parse(
        &m,
        &session_path(),
        &real_event(
            3,
            json!({"kind": "tool_result_batch_committed", "results": [
                {"tool_call_id": "call_xyz", "tool_call_index": 0, "text": "salida",
                 "estimated_prompt_tokens": 12},
            ]}),
        ),
    );
    let r: Vec<_> = recs
        .iter()
        .filter_map(|r| match r {
            Record::ToolResult {
                call_id, is_error, ..
            } => Some((call_id.clone(), *is_error)),
            _ => None,
        })
        .collect();
    assert_eq!(r, vec![(t[0].call_id.clone(), false)]);
}

fn real_terminal_events(terminal: Value) -> Vec<EventRec> {
    let m = MuseCode::default();
    parse(
        &m,
        &session_path(),
        &real_event(
            1,
            json!({"kind": "terminal", "terminal": terminal, "reason": null,
                   "eot_gate_ms": 5, "time_to_first_token_ms": 300, "turn_duration_ms": 4000}),
        ),
    )
    .into_iter()
    .filter_map(|r| match r {
        Record::Event(e) => Some(e),
        _ => None,
    })
    .collect()
}

#[test]
fn campo_terminal_cancelled_del_log_real_es_una_interrupcion() {
    assert_eq!(
        real_terminal_events(json!("cancelled")),
        vec![EventRec {
            session_id: SID.into(),
            ts: MS,
            kind: "interruption".into(),
            payload_json: None
        }]
    );
}

#[test]
fn campo_terminal_distinto_de_cancelled_no_es_interrupcion() {
    for terminal in [json!("completed"), json!("failed"), json!(null), json!("")] {
        assert!(
            real_terminal_events(terminal.clone()).is_empty(),
            "{terminal}"
        );
    }
}

#[test]
fn el_campo_terminal_manda_sobre_status() {
    let m = MuseCode::default();
    let recs = parse(
        &m,
        &session_path(),
        &real_event(
            1,
            json!({"kind": "terminal", "terminal": "completed", "status": "cancelled"}),
        ),
    );
    assert!(!recs.iter().any(|r| matches!(r, Record::Event(_))));
}

// --- Agentes de recordatorio (goal_usage_attribution) ---------------------------------------

const OWNER: &str = "5b0e9c2d-0000-4000-8000-0000000000bb";

fn attribution(seq: i64, family: &str, owner_type: &str, usage_id: Option<&str>) -> String {
    let mut record = json!({
        "schema_version": 1,
        "usage_family": family,
        "goal_attribution": {"mode": "modo"},
        "owner": {"owner_id": OWNER, "owner_type": owner_type, "requester_kind": "reminder",
                  "run_id": "run-1", "session_id": SID},
        "quantity": {"input_tokens": 3000, "cached_tokens": 1000, "output_tokens": 100,
                     "reasoning_tokens": 80, "main_llm_steps": 0, "reported": true,
                     "unit": "tokens"},
    });
    if let Some(id) = usage_id {
        record["usage_id"] = json!(id);
    }
    real_event(
        seq,
        json!({"kind": "goal_usage_attribution", "record": record}),
    )
}

fn reminder(seq: i64) -> String {
    attribution(seq, "provider", "reminder_child", Some("usage-1"))
}

#[test]
fn recordatorio_de_proveedor_cuenta_como_llamada_del_subagente() {
    let m = MuseCode::default();
    let c = calls(&parse(&m, &session_path(), &reminder(7)));
    assert_eq!(
        c,
        vec![CallRec {
            message_id: "usage-1".into(),
            session_id: SID.into(),
            ts: MS,
            model: UNKNOWN_MODEL.into(),
            input_tokens: 2000,
            output_tokens: 100,
            cache_read: 1000,
            reasoning_tokens: 80,
            is_sidechain: true,
            agent_id: Some(OWNER.into()),
            ..CallRec::default()
        }]
    );
}

#[test]
fn recordatorio_hereda_el_modelo_de_la_sesion() {
    let m = MuseCode::default();
    parse(&m, &session_path(), &real_completed(1));
    let c = calls(&parse(&m, &session_path(), &reminder(2)));
    assert_eq!(c[0].model, "muse-spark-1.3");
}

#[test]
fn recordatorio_usa_la_misma_regla_de_cache_que_model_call() {
    let m = MuseCode::default();
    let line = |seq: i64, quantity: Value| {
        real_event(
            seq,
            json!({"kind": "goal_usage_attribution", "record": {
                "usage_family": "provider", "usage_id": format!("usage-{seq}"),
                "owner": {"owner_id": OWNER, "owner_type": "reminder_child"},
                "quantity": quantity,
            }}),
        )
    };
    let tokens = |seq: i64, quantity: Value| {
        let c = calls(&parse(&m, &session_path(), &line(seq, quantity)));
        (c[0].input_tokens, c[0].cache_read)
    };
    assert_eq!(tokens(1, usage(100, 1, 100)), (0, 100), "igual: incluida");
    assert_eq!(tokens(2, usage(100, 1, 101)), (100, 101), "mayor: aparte");
    assert_eq!(tokens(3, usage(-5, 1, 0)), (0, 0), "negativa: a cero");
}

#[test]
fn recordatorio_sin_owner_id_se_atribuye_a_reminder() {
    let m = MuseCode::default();
    let line = real_event(
        1,
        json!({"kind": "goal_usage_attribution", "record": {
            "usage_family": "provider", "usage_id": "usage-9",
            "owner": {"owner_type": "reminder_child"},
            "quantity": usage(10, 1, 0),
        }}),
    );
    let c = calls(&parse(&m, &session_path(), &line));
    assert_eq!(c[0].agent_id.as_deref(), Some("reminder"));
}

#[test]
fn atribuciones_que_no_son_de_un_recordatorio_de_proveedor_no_cuentan() {
    let cases = [
        attribution(1, "provider", "main_root", Some("usage-1")),
        attribution(2, "tool", "reminder_child", Some("usage-2")),
        attribution(3, "reminder", "reminder_child", Some("usage-3")),
        attribution(4, "provider", "reminder_child", None),
        attribution(5, "provider", "reminder_child", Some("")),
    ];
    for line in cases {
        let m = MuseCode::default();
        assert!(
            calls(&parse(&m, &session_path(), &line)).is_empty(),
            "{line}"
        );
    }
}

// --- Rama de git (session.workspace_branch.observed) ----------------------------------------

fn branch_line(seq: i64, reference: Value) -> String {
    real(
        seq,
        "session.workspace_branch.observed",
        json!({"kind": "workspace_branch", "record": {
            "command_id": "cmd-1",
            "commit": "abc123def456",
            "reference": reference,
            "vcs": "git",
            "workspace_root": "C:\\proyectos\\demo",
        }}),
    )
}

fn branch_after(lines: &[String]) -> Option<String> {
    let m = MuseCode::default();
    for line in lines {
        parse(&m, &session_path(), line);
    }
    let recs = parse(&m, &session_path(), &real_completed(99));
    sessions(&recs)[0].git_branch.clone()
}

#[test]
fn rama_de_git_de_la_sesion() {
    let b = branch_line(1, json!({"kind": "branch", "name": "feat/x"}));
    assert_eq!(branch_after(&[b]).as_deref(), Some("feat/x"));
}

#[test]
fn la_ultima_rama_vista_gana() {
    let a = branch_line(1, json!({"kind": "branch", "name": "feat/x"}));
    let b = branch_line(2, json!({"kind": "branch", "name": "main"}));
    assert_eq!(branch_after(&[a, b]).as_deref(), Some("main"));
}

#[test]
fn referencia_que_no_es_rama_o_vacia_no_cambia_la_rama() {
    let a = branch_line(1, json!({"kind": "branch", "name": "feat/x"}));
    for reference in [
        json!({"kind": "detached", "name": "abc123def456"}),
        json!({"kind": "branch", "name": ""}),
        json!({"kind": "branch"}),
        json!({"name": "otra"}),
        json!(null),
    ] {
        let b = branch_line(2, reference.clone());
        assert_eq!(
            branch_after(&[a.clone(), b]).as_deref(),
            Some("feat/x"),
            "{reference}"
        );
    }
}

#[test]
fn sesion_sin_registro_de_rama_no_tiene_rama() {
    assert_eq!(branch_after(&[]), None);
    let b = branch_line(1, json!({"kind": "detached", "name": "abc"}));
    assert_eq!(branch_after(&[b]), None);
}

// --- Caché: cache_read_tokens, cache_write_tokens y razonamiento -----------------------------

fn call_of(usage: Value) -> CallRec {
    let m = MuseCode::default();
    calls(&parse(
        &m,
        &session_path(),
        &official(1, US, completed(usage)),
    ))
    .pop()
    .unwrap()
}

#[test]
fn sin_cached_tokens_la_cache_leida_sale_de_cache_read_tokens() {
    let c = call_of(json!({"input_tokens": 1500, "output_tokens": 1, "cache_read_tokens": 1000}));
    assert_eq!((c.input_tokens, c.cache_read), (500, 1000));
}

#[test]
fn cached_tokens_gana_a_cache_read_tokens_aunque_sea_cero() {
    let c = call_of(json!({"input_tokens": 1500, "output_tokens": 1,
                           "cached_tokens": 1000, "cache_read_tokens": 400}));
    assert_eq!((c.input_tokens, c.cache_read), (500, 1000));
    let c = call_of(json!({"input_tokens": 1500, "output_tokens": 1,
                           "cached_tokens": 0, "cache_read_tokens": 400}));
    assert_eq!((c.input_tokens, c.cache_read), (1500, 0));
}

#[test]
fn cache_write_tokens_se_guarda_como_escritura_en_cache() {
    let c = call_of(json!({"input_tokens": 1500, "output_tokens": 1,
                           "cached_tokens": 1000, "cache_write_tokens": 200}));
    assert_eq!(
        (c.input_tokens, c.cache_read, c.cache_write),
        (500, 1000, 200)
    );
    let c = call_of(usage(1500, 1, 1000));
    assert_eq!(c.cache_write, 0, "ausente");
}

#[test]
fn reasoning_tokens_se_guarda_sin_cambiar_la_salida() {
    let c = call_of(json!({"input_tokens": 10, "output_tokens": 30, "reasoning_tokens": 20}));
    assert_eq!((c.output_tokens, c.reasoning_tokens), (30, 20));
    assert_eq!(call_of(usage(10, 30, 0)).reasoning_tokens, 0, "ausente");
}

#[test]
fn recordatorio_lee_la_misma_caché_que_model_completed() {
    let m = MuseCode::default();
    let line = real_event(
        1,
        json!({"kind": "goal_usage_attribution", "record": {
            "usage_family": "provider", "usage_id": "usage-1",
            "owner": {"owner_id": OWNER, "owner_type": "reminder_child"},
            "quantity": {"input_tokens": 300, "output_tokens": 10, "cache_read_tokens": 100,
                         "reasoning_tokens": 8},
        }}),
    );
    let c = calls(&parse(&m, &session_path(), &line));
    assert_eq!(
        (c[0].input_tokens, c[0].cache_read, c[0].reasoning_tokens),
        (200, 100, 8)
    );
}
