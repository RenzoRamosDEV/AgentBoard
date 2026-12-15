use super::*;
use crate::{serve, PROTOCOL};
use std::io::Write;
use std::time::Duration;

#[test]
fn el_modo_aislado_no_resuelve_fuentes_del_perfil() {
    let source = DataSource::Isolated;
    assert!(source.providers().is_empty());
    assert!(source.price_cache_dir().is_none());
    assert!(source.settings_path().is_none());
}

#[test]
fn negocia_y_anuncia_herramientas_sin_escanear() {
    let input = br#"{"id":1,"method":"initialize"}
{"id":2,"method":"tools/list"}
"#;
    let mut output = Vec::new();
    serve(&input[..], &mut output, DataSource::Isolated, |_, _| {
        panic!("escaneo prematuro")
    });
    let replies = replies(&output);
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[0]["result"]["protocolVersion"], PROTOCOL);
    assert!(replies[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "refresh"));
}

#[test]
fn la_primera_consulta_espera_el_escaneo_y_expone_su_fecha() {
    let input = br#"{"id":1,"method":"tools/call","params":{"name":"get_data_info"}}
{"id":2,"method":"tools/call","params":{"name":"get_data_info"}}
{"id":3,"method":"tools/call","params":{"name":"refresh"}}
"#;
    let mut output = Vec::new();
    let mut scans = 0;
    let started_at = ingest::now_ms();
    serve(
        &input[..],
        &mut output,
        DataSource::Isolated,
        |conn, incremental| {
            scans += 1;
            assert!(!incremental);
            conn.execute_batch(
                "INSERT INTO agents VALUES ('synthetic','Synthetic','/',0);
             INSERT INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','synthetic',1,1);
             INSERT INTO calls (message_id, session_id, ts, model) VALUES ('m','s',1,'x');",
            )?;
            Ok(())
        },
    );
    let replies = replies(&output);
    assert_eq!(replies.len(), 3);
    let data = content(&replies[0]);
    let completed = data["lastScanCompletedAt"].as_i64().unwrap();
    assert_eq!(data["calls"], 1);
    assert!(completed >= started_at);
    assert_eq!(content(&replies[1]), data);
    assert_eq!(
        content(&replies[2]),
        json!({"refreshed": false, "lastScanCompletedAt": completed})
    );
    assert_eq!(scans, 1);
}

#[test]
fn refresh_conserva_datos_y_fecha_si_falla_y_respeta_el_limite() {
    let mut history = History::default();
    let start = Instant::now();
    assert_eq!(
        history
            .call("refresh", &Value::Null, start, |conn, incremental| {
                assert!(!incremental);
                conn.execute_batch(
                    "CREATE TABLE sample (n INTEGER); INSERT INTO sample VALUES (1);",
                )?;
                Ok(())
            })
            .unwrap()["refreshed"],
        true
    );
    history.snapshot.as_mut().unwrap().completed_at = 17;

    let failed = history.call(
        "refresh",
        &Value::Null,
        start + Duration::from_secs(30),
        |conn, incremental| {
            assert!(incremental);
            conn.execute("UPDATE sample SET n = 2", [])?;
            bail!("fallo simulado después de escribir")
        },
    );
    assert!(format!("{:#}", failed.unwrap_err()).contains("fallo simulado"));
    assert_eq!(sample(&history), 1);
    let info = history
        .call(
            "get_data_info",
            &Value::Null,
            start + Duration::from_secs(30),
            |_, _| panic!("consulta reescaneada"),
        )
        .unwrap();
    assert_eq!(info["lastScanCompletedAt"], 17);
    let limited = history
        .call(
            "refresh",
            &Value::Null,
            start + Duration::from_millis(59_999),
            |_, _| panic!("refresco adelantado"),
        )
        .unwrap();
    assert_eq!(
        limited,
        json!({"refreshed": false, "lastScanCompletedAt": 17})
    );

    let refreshed = history
        .call(
            "refresh",
            &Value::Null,
            start + Duration::from_secs(60),
            |conn, incremental| {
                assert!(incremental);
                assert_eq!(
                    conn.query_row("SELECT n FROM sample", [], |row| row.get::<_, i64>(0))?,
                    1
                );
                conn.execute("UPDATE sample SET n = 3", [])?;
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(refreshed["refreshed"], true);
    assert!(refreshed["lastScanCompletedAt"].as_i64().unwrap() > 17);
    assert_eq!(sample(&history), 3);
}

#[test]
fn un_primer_escaneo_fallido_no_publica_una_base_parcial() {
    let mut history = History::default();
    let start = Instant::now();
    assert!(history
        .call("get_data_info", &Value::Null, start, |conn, _| {
            conn.execute("CREATE TABLE partial (n INTEGER)", [])?;
            bail!("fallo inicial")
        })
        .is_err());
    assert!(history.snapshot.is_none());
    assert!(history
        .call(
            "get_data_info",
            &Value::Null,
            start + Duration::from_secs(1),
            |_, _| panic!("reintento adelantado")
        )
        .is_err());
    let retried = history
        .call(
            "get_data_info",
            &Value::Null,
            start + Duration::from_secs(30),
            |conn, incremental| {
                assert!(!incremental);
                conn.execute("CREATE TABLE partial (n INTEGER)", [])?;
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(retried["calls"], 0);
}

#[test]
fn el_refresco_con_lectores_nuevos_recupera_el_proyecto_original() {
    let temp = tempfile::tempdir().unwrap();
    let log = temp.path().join("synthetic.jsonl");
    let project = temp.path().join("original");
    let other = temp.path().join("subdirectorio");
    std::fs::create_dir(&project).unwrap();
    std::fs::create_dir(&other).unwrap();
    let line = |cwd: &std::path::Path, minute: &str| {
        format!(
            "{}\n",
            json!({
                "sessionId": "synthetic",
                "timestamp": format!("2026-03-29T01:{minute}:00Z"),
                "type": "system",
                "cwd": cwd,
            })
        )
    };
    std::fs::write(&log, line(&project, "00")).unwrap();
    let readers = || -> Vec<Box<dyn providers::Provider>> {
        vec![Box::new(providers::claude_code::ClaudeCode::with_roots(
            vec![temp.path().into()],
        ))]
    };
    let mut history = History::default();
    let start = Instant::now();
    history
        .call("get_data_info", &Value::Null, start, |conn, incremental| {
            scan_logs(conn, &readers(), incremental)
        })
        .unwrap();
    std::fs::OpenOptions::new()
        .append(true)
        .open(&log)
        .unwrap()
        .write_all(line(&other, "01").as_bytes())
        .unwrap();

    // Los lectores se descartan tras un fallo. El cursor SQLite se conserva.
    history
        .call(
            "refresh",
            &Value::Null,
            start + Duration::from_secs(30),
            |conn, incremental| scan_logs(conn, &readers(), incremental),
        )
        .unwrap();
    let conn = &history.snapshot.as_ref().unwrap().conn;
    let projects: i64 = conn
        .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
        .unwrap();
    assert_eq!(projects, 1);
    let ended_at: i64 = conn
        .query_row("SELECT ended_at FROM sessions", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        ended_at,
        chrono::DateTime::parse_from_rfc3339("2026-03-29T01:01:00Z")
            .unwrap()
            .timestamp_millis()
    );
}

fn replies(output: &[u8]) -> Vec<Value> {
    std::str::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn content(reply: &Value) -> Value {
    assert_ne!(reply["result"]["isError"], true, "{reply}");
    serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

fn sample(history: &History) -> i64 {
    history
        .snapshot
        .as_ref()
        .unwrap()
        .conn
        .query_row("SELECT n FROM sample", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn el_refresco_incremental_escanea_la_base_publicada_sin_copiarla() {
    let mut history = History::default();
    let start = Instant::now();
    history
        .call("refresh", &Value::Null, start, |conn, _| {
            conn.execute_batch("CREATE TABLE sample (n INTEGER); INSERT INTO sample VALUES (1);")?;
            Ok(())
        })
        .unwrap();
    // Una tabla TEMP no viaja en una copia: solo la ve la misma conexión.
    history
        .snapshot
        .as_ref()
        .unwrap()
        .conn
        .execute_batch("CREATE TEMP TABLE marca (n INTEGER)")
        .unwrap();
    history
        .call(
            "refresh",
            &Value::Null,
            start + Duration::from_secs(30),
            |conn, incremental| {
                assert!(incremental);
                conn.query_row("SELECT COUNT(*) FROM temp.marca", [], |r| {
                    r.get::<_, i64>(0)
                })?;
                conn.execute("UPDATE sample SET n = 2", [])?;
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(sample(&history), 2);
}

/// Medición (no es una prueba de regresión): `cargo test -p agentboard-mcp --bins -- --ignored
/// --test-threads=1 --nocapture medir_pico`. Pico de memoria de SQLite durante un refresco
/// incremental sobre una base sintética.
#[test]
#[ignore]
fn medir_pico_de_memoria_del_refresco() {
    let mut history = History::default();
    let start = Instant::now();
    history
        .call("refresh", &Value::Null, start, |conn, _| {
            conn.execute_batch(
                "CREATE TABLE sample (n INTEGER);
                 CREATE TABLE carga (id INTEGER PRIMARY KEY, texto TEXT);
                 WITH RECURSIVE s(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM s WHERE i < 200000)
                 INSERT INTO carga SELECT i, printf('%0100d', i) FROM s;
                 INSERT INTO sample VALUES (1);",
            )?;
            Ok(())
        })
        .unwrap();
    let conn = &history.snapshot.as_ref().unwrap().conn;
    let bytes: i64 = conn
        .query_row(
            "SELECT page_count * page_size FROM pragma_page_count, pragma_page_size",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let before = unsafe { rusqlite::ffi::sqlite3_memory_used() };
    unsafe { rusqlite::ffi::sqlite3_memory_highwater(1) };
    history
        .call(
            "refresh",
            &Value::Null,
            start + Duration::from_secs(30),
            |conn, _| {
                conn.execute("UPDATE sample SET n = 2", [])?;
                Ok(())
            },
        )
        .unwrap();
    let peak = unsafe { rusqlite::ffi::sqlite3_memory_highwater(0) };
    let after = unsafe { rusqlite::ffi::sqlite3_memory_used() };
    println!(
        "base {:.1} MiB; SQLite en uso antes {:.1} MiB, pico del refresco {:.1} MiB, después {:.1} MiB",
        bytes as f64 / 1048576.0,
        before as f64 / 1048576.0,
        peak as f64 / 1048576.0,
        after as f64 / 1048576.0
    );
}

/// Retira y sustituye logs entre dos refrescos, y compara la base del MCP con otra escaneada igual
/// pero fuera de su transacción. Cubre los SAVEPOINT de la retirada (seguir los logs) y de
/// «conservar el historial», que no pueden abrir una transacción propia dentro del refresco.
fn retirada_dentro_del_refresco(retention: ingest::Retention) -> (Vec<String>, Vec<String>) {
    struct SinAvisos;
    impl ingest::BatchHooks for SinAvisos {
        fn committed(
            &mut self,
            _: &mut Connection,
            _: &agentboard_lib::derived::Touched,
        ) -> Result<()> {
            Ok(())
        }
        fn waiting(&mut self, _: &mut Connection) -> Result<()> {
            Ok(())
        }
    }
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let line = |session: &str, minute: &str| {
        format!(
            "{}\n",
            json!({
                "sessionId": session,
                "timestamp": format!("2026-03-29T01:{minute}:00Z"),
                "type": "system",
                "cwd": "/sintetico",
            })
        )
    };
    let retirado = root.join("retirado.jsonl");
    let sustituido = root.join("sustituido.jsonl");
    std::fs::write(&retirado, line("a", "00")).unwrap();
    std::fs::write(&sustituido, line("b", "00") + &line("b", "05")).unwrap();
    let scan = move |conn: &mut Connection| -> Result<()> {
        let readers: Vec<Box<dyn providers::Provider>> = vec![Box::new(
            providers::claude_code::ClaudeCode::with_roots(vec![root.clone()]),
        )];
        ingest::scan_with_hooks(conn, &readers, &mut SinAvisos, retention)?;
        Ok(())
    };
    let dump = |conn: &Connection| -> Vec<String> {
        let mut out: Vec<String> = conn
            .prepare("SELECT id || ' ' || started_at || '-' || ended_at FROM sessions ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        out.extend(
            conn.prepare("SELECT path, offset FROM file_state ORDER BY path")
                .unwrap()
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                .unwrap()
                .map(Result::unwrap)
                .map(|(path, offset)| {
                    let name = std::path::Path::new(&path).file_name().unwrap();
                    format!("{} {offset}", name.to_string_lossy())
                }),
        );
        out
    };

    let mut fuera = agentboard_lib::db::open_in_memory().unwrap();
    let mut history = History::default();
    let start = Instant::now();
    scan(&mut fuera).unwrap();
    history
        .call("refresh", &Value::Null, start, |conn, _| scan(conn))
        .unwrap();
    let publicada = dump(&history.snapshot.as_ref().unwrap().conn);
    assert_eq!(publicada, dump(&fuera));

    std::fs::remove_file(&retirado).unwrap();
    std::fs::write(&sustituido, line("c", "09")).unwrap();

    // Falla después de retirar y releer: el ROLLBACK deja la base publicada intacta.
    let failed = history.call(
        "refresh",
        &Value::Null,
        start + Duration::from_secs(30),
        |conn, incremental| {
            assert!(incremental);
            scan(conn)?;
            assert_ne!(dump(conn), publicada, "el escaneo debía cambiar algo");
            bail!("fallo simulado tras la retirada")
        },
    );
    assert!(
        format!("{:#}", failed.unwrap_err()).contains("fallo simulado"),
        "solo debe fallar el fallo simulado"
    );
    assert_eq!(dump(&history.snapshot.as_ref().unwrap().conn), publicada);

    history
        .call(
            "refresh",
            &Value::Null,
            start + Duration::from_secs(60),
            |conn, _| scan(conn),
        )
        .unwrap();
    scan(&mut fuera).unwrap();
    let refrescada = dump(&history.snapshot.as_ref().unwrap().conn);
    assert_eq!(refrescada, dump(&fuera), "igual que fuera del MCP");
    (publicada, refrescada)
}

#[test]
fn el_refresco_retira_logs_borrados_y_relee_los_sustituidos() {
    let (antes, despues) = retirada_dentro_del_refresco(ingest::Retention::FollowLogs);
    let sesion = |dump: &[String], id: &str| dump.iter().any(|l| l.starts_with(&format!("{id} ")));
    assert!(sesion(&antes, "a") && sesion(&antes, "b") && !sesion(&antes, "c"));
    assert!(
        !sesion(&despues, "a"),
        "el log borrado se retira: {despues:?}"
    );
    assert!(!sesion(&despues, "b"), "lo leído del sustituido se retira");
    assert!(sesion(&despues, "c"), "el sustituido se relee: {despues:?}");
    assert!(!despues.iter().any(|l| l.starts_with("retirado.jsonl")));
}

#[test]
fn el_refresco_conserva_el_historial_de_logs_borrados_y_sustituidos() {
    let (_, despues) = retirada_dentro_del_refresco(ingest::Retention::KeepHistory);
    let sesion = |id: &str| despues.iter().any(|l| l.starts_with(&format!("{id} ")));
    assert!(
        sesion("a") && sesion("b"),
        "lo ya leído se conserva: {despues:?}"
    );
    assert!(sesion("c"), "el sustituido se relee: {despues:?}");
    assert!(!despues.iter().any(|l| l.starts_with("retirado.jsonl")));
}
