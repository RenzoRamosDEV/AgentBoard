//! Pruebas del escritor: costes, días, turnos, sesiones acumuladas y proyectos.

use super::*;
use crate::ingest::test_support::*;

fn compiled(log: &[db::trace::Executed]) -> (usize, usize) {
    let distinct: std::collections::HashSet<&str> = log.iter().map(|e| e.sql.as_str()).collect();
    (log.iter().filter(|e| e.compiled).count(), distinct.len())
}

#[test]
fn el_escritor_guarda_el_coste_de_la_formula_de_0004() {
    let (_d, file, p, mut conn) = setup();
    let haiku =
        line("h", 7, "2026-09-25T10:01:00Z").replace("claude-sonnet-4-5", "claude-haiku-4-5");
    let unknown = line("x", 7, "2026-09-25T10:02:00Z").replace("claude-sonnet-4-5", "modelo-x");
    let body = [line("a", 100, "2026-09-25T10:00:00Z"), haiku, unknown].join("\n") + "\n";
    fs::write(&file, body).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    crate::pricing::tests::assert_cost_matches_book(&conn);
    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{}", line("a", 300, "2026-09-25T09:00:00Z")).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    crate::pricing::tests::assert_cost_matches_book(&conn);
}

#[test]
fn un_modelo_nuevo_toma_su_precio_del_catalogo_en_la_misma_transaccion() {
    let (_d, file, p, mut conn) = setup();
    let luna = |id: &str, out: i64| {
        line(id, out, "2026-09-25T10:00:00Z").replace("claude-sonnet-4-5", "gpt-5.6-luna")
    };
    let unknown =
        |id: &str| line(id, 7, "2026-09-25T10:01:00Z").replace("claude-sonnet-4-5", "modelo-x");
    let body = [luna("a", 100), luna("b", 200), unknown("x"), unknown("y")].join("\n") + "\n";
    fs::write(&file, body).unwrap();
    let catalog = crate::pricing::catalog::parse_litellm(
        r#"{"openai/gpt-5.6-luna": {"input_cost_per_token": 2e-7, "output_cost_per_token": 1.2e-6}}"#,
        crate::pricing::catalog::Origin::Litellm,
    )
    .unwrap();
    let parsed = read_file(&p, &file, None).unwrap().unwrap();
    let tx = conn.transaction().unwrap();
    let ctx = WriteContext::with_catalog(&tx, std::sync::Arc::new(catalog)).unwrap();
    let log = db::trace::start(&tx);
    write_file(&tx, &p, &parsed, &ctx).unwrap();
    let inserts = db::trace::take(log)
        .iter()
        .filter(|e| e.sql.trim_start().starts_with("INSERT INTO prices"))
        .count();
    assert_eq!(inserts, 1, "una fila de precio para las dos llamadas");
    assert_eq!(
        count(
            &tx,
            "SELECT COUNT(*) FROM prices WHERE model = 'gpt-5.6-luna'"
        ),
        1
    );
    assert_eq!(
        count(&tx, "SELECT COUNT(*) FROM prices WHERE model = 'modelo-x'"),
        0
    );
    assert_eq!(
        count(
            &tx,
            "SELECT COUNT(*) FROM calls WHERE model = 'gpt-5.6-luna' AND has_price = 1"
        ),
        2
    );
    let cost: f64 = tx
        .query_row(
            "SELECT cost_usd FROM calls WHERE message_id = 'a'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!((cost - (10.0 * 0.2 + 100.0 * 1.2) / 1e6).abs() < 1e-15);
    assert!(ctx.is_unpriced("modelo-x"));
    crate::derived::refresh(&tx).unwrap();
    crate::pricing::tests::assert_cost_matches_book(&tx);
}

#[test]
fn releer_una_llamada_igual_no_recalcula_su_coste() {
    let (_d, file, p, mut conn) = setup();
    fs::write(&file, line("a", 100, "2026-09-25T10:00:00Z") + "\n").unwrap();
    crate::pricing::tests::spy(&conn);
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(
        crate::pricing::tests::spied(&conn).0,
        vec![],
        "la inserción ya trae el coste"
    );
    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{}", line("a", 100, "2026-09-25T10:00:00Z")).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(
        crate::pricing::tests::spied(&conn).0,
        vec![],
        "misma llamada otra vez"
    );
    writeln!(f, "{}", line("a", 101, "2026-09-25T10:00:00Z")).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(
        crate::pricing::tests::spied(&conn).0,
        vec![("claude-sonnet-4-5".to_string(), 1)],
        "cambian los tokens"
    );
    crate::pricing::tests::assert_cost_matches_book(&conn);
}

#[test]
fn un_mensaje_repetido_en_el_mismo_archivo_se_escribe_una_vez() {
    let (_d, file, p, mut conn) = setup();
    let body = [
        line("a", 100, "2026-09-25T10:00:00Z"),
        line("a", 100, "2026-09-25T10:00:00Z"),
        line("a", 100, "2026-09-25T10:00:00Z"),
        line("a", 120, "2026-09-25T10:00:00Z"),
    ]
    .join("\n")
        + "\n";
    fs::write(&file, body).unwrap();
    let log = db::trace::start(&conn);
    ingest_file(&mut conn, &p, &file).unwrap();
    let log = db::trace::take(log);
    let runs = |prefix: &str| {
        log.iter()
            .filter(|e| e.sql.trim_start().starts_with(prefix))
            .count()
    };
    assert_eq!(runs("INSERT OR IGNORE INTO calls"), 1);
    assert_eq!(
        runs("UPDATE calls SET\n"),
        1,
        "solo cuando cambian los tokens"
    );
    assert_eq!(count(&conn, "SELECT output_tokens FROM calls"), 120);
    crate::pricing::tests::assert_cost_matches_book(&conn);
}

#[test]
fn una_llamada_anterior_de_otro_archivo_pasa_a_ser_la_primera() {
    let (_d, file, p, mut conn) = setup();
    let dir = file.parent().unwrap().to_path_buf();
    let first = |conn: &Connection| -> Option<String> {
        conn.query_row(
            "SELECT first_call_id FROM sessions WHERE id = 's1'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    fs::write(
        dir.join("a.jsonl"),
        line("tarde", 1, "2026-09-25T10:00:00Z") + "\n",
    )
    .unwrap();
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(ClaudeCode::with_roots(p.log_roots()))];
    scan_all(&mut conn, &providers).unwrap();
    assert_eq!(first(&conn).as_deref(), Some("tarde"));
    fs::write(
        dir.join("b.jsonl"),
        line("pronto", 1, "2026-09-25T09:00:00Z") + "\n",
    )
    .unwrap();
    scan_all(&mut conn, &providers).unwrap();
    assert_eq!(first(&conn).as_deref(), Some("pronto"));
}

fn days(conn: &Connection, sql: &str) -> Vec<(String, Option<i64>)> {
    let mut stmt = conn.prepare(sql).unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn el_escritor_guarda_el_dia_local_de_la_zona_de_la_cache() {
    let (_d, file, p, mut conn) = setup();
    crate::db::set_cache_tz(&conn, "Europe/Madrid").unwrap();
    let body = [
        line("a", 1, "2026-07-15T21:59:59.999Z"),
        line("b", 1, "2026-07-15T22:00:00Z"),
        tool_line(0).replace("2026-09-25T10:00:00Z", "2026-03-28T23:00:00Z"),
    ]
    .join("\n")
        + "\n";
    fs::write(&file, body).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(
        days(&conn, "SELECT message_id, day FROM calls ORDER BY 1"),
        vec![
            ("a".to_string(), Some(20260715)),
            ("b".to_string(), Some(20260716)),
            ("m0".to_string(), Some(20260329))
        ]
    );
    assert_eq!(
        days(&conn, "SELECT call_id, day FROM tool_calls"),
        vec![("tu0".to_string(), Some(20260329))]
    );
    // La misma llamada llega antes (de otro día): gana la `ts` menor y su día.
    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{}", line("b", 1, "2026-07-14T10:00:00Z")).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(
        days(
            &conn,
            "SELECT message_id, day FROM calls WHERE message_id = 'b'"
        ),
        vec![("b".to_string(), Some(20260714))]
    );
}

#[test]
fn las_filas_sin_dia_lo_reciben_al_refrescar_y_cambiar_de_zona_los_rehace() {
    let (_d, _file, _p, conn) = setup();
    crate::db::set_cache_tz(&conn, "Europe/Madrid").unwrap();
    conn.execute_batch(
        "INSERT INTO agents VALUES ('a','A','/',0);
             INSERT INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','a',0,0);
             INSERT INTO calls (message_id, session_id, ts, model) VALUES ('c', 's', 1784152800000, 'x');
             INSERT INTO tool_calls (call_id, session_id, ts, tool) VALUES ('t', 's', 1784152800000, 'Bash');",
    )
    .unwrap();
    crate::derived::refresh(&conn).unwrap();
    // 2026-07-15T22:00:00Z: el 16 en Madrid, el 15 en Nueva York.
    assert_eq!(
        days(&conn, "SELECT message_id, day FROM calls"),
        vec![("c".to_string(), Some(20260716))]
    );
    assert_eq!(
        days(&conn, "SELECT call_id, day FROM tool_calls"),
        vec![("t".to_string(), Some(20260716))]
    );
    crate::db::set_cache_tz(&conn, "America/New_York").unwrap();
    assert_eq!(
        days(&conn, "SELECT message_id, day FROM calls"),
        vec![("c".to_string(), Some(20260715))]
    );
    assert_eq!(
        days(&conn, "SELECT call_id, day FROM tool_calls"),
        vec![("t".to_string(), Some(20260715))]
    );
    assert_eq!(crate::db::cache_tz(&conn).unwrap(), "America/New_York");
    conn.execute(
        "UPDATE tool_calls SET ts = 1784073600000 WHERE call_id = 't'",
        [],
    )
    .unwrap();
    crate::derived::refresh(&conn).unwrap();
    assert_eq!(
        days(&conn, "SELECT call_id, day FROM tool_calls"),
        vec![("t".to_string(), Some(20260714))]
    );
}

#[test]
fn el_relleno_de_turnos_no_recorre_las_tablas_grandes() {
    let (_d, _file, _p, conn) = setup();
    for sql in [
        BACKFILL_CALLS,
        BACKFILL_TOOL_CALLS,
        INSERT_CALL,
        UPDATE_CALL,
        INSERT_TOOL_USE,
    ] {
        assert_eq!(
            db::trace::full_scans(&conn, sql),
            Vec::<String>::new(),
            "{sql}"
        );
    }
}

fn result_line(tool_id: &str, is_error: bool, ts: &str) -> String {
    format!(
        r#"{{"type":"user","sessionId":"s1","timestamp":"{ts}","cwd":"/h/Proyectos/AgentBoard","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{tool_id}","is_error":{is_error},"content":"x"}}]}}}}"#
    ) + "\n"
}

#[test]
fn los_errores_de_las_herramientas_llegan_a_sus_agregados() {
    let (_d, file, p, mut conn) = setup();
    let errors = |conn: &Connection| count(conn, "SELECT SUM(errors) FROM tool_stats");
    // Uso y resultado con error en el mismo archivo y pasada.
    fs::write(
        &file,
        tool_line(0) + "\n" + &result_line("tu0", true, "2026-09-25T10:00:05Z"),
    )
    .unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(errors(&conn), 1);
    // Otro uso en una pasada y su resultado en la siguiente; luego el primero se corrige.
    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{}", tool_line(1)).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(errors(&conn), 1);
    write!(f, "{}", result_line("tu1", true, "2026-09-25T10:00:09Z")).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(errors(&conn), 2);
    write!(f, "{}", result_line("tu0", false, "2026-09-25T10:00:10Z")).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(errors(&conn), 1);
    assert_eq!(
        count(&conn, "SELECT SUM(is_error) FROM tool_calls"),
        errors(&conn),
        "igual que contarlos desde las herramientas"
    );
}

#[test]
fn cada_sentencia_se_compila_como_mucho_una_vez_por_archivo() {
    let (_d, file, p, mut conn) = setup();
    let body: String = (0..200).map(|i| tool_line(i) + "\n").collect();
    fs::write(&file, body).unwrap();
    let log = db::trace::start(&conn);
    let r = ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(r.new_tool_calls.len(), 200);
    let (compiles, distinct) = compiled(&db::trace::take(log));
    assert!(
        compiles <= distinct,
        "{compiles} compilaciones para {distinct} sentencias distintas"
    );
}

fn prompt_line(prompt_id: &str, ts: &str) -> String {
    format!(
        r#"{{"type":"user","sessionId":"s1","promptId":"{prompt_id}","timestamp":"{ts}","cwd":"/h/Proyectos/AgentBoard","message":{{"role":"user","content":"hola"}}}}"#
    )
}

fn turn_of(conn: &Connection, msg_id: &str) -> Option<String> {
    conn.query_row(
        "SELECT turn_id FROM calls WHERE message_id = ?1",
        [msg_id],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn releer_sin_turnos_nuevos_no_rellena_turnos() {
    let (_d, file, p, mut conn) = setup();
    let body: String = (0..5).map(|i| tool_line(i) + "\n").collect();
    fs::write(&file, body).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    for i in 5..10 {
        writeln!(f, "{}", tool_line(i)).unwrap();
    }
    let log = db::trace::start(&conn);
    assert_eq!(ingest_file(&mut conn, &p, &file).unwrap().lines, 5);
    let backfills: Vec<_> = db::trace::take(log)
        .into_iter()
        .filter(|e| e.sql.contains("SET turn_id"))
        .collect();
    assert!(backfills.is_empty(), "{backfills:?}");
}

#[test]
fn subagente_leido_antes_que_su_turno_queda_asignado() {
    let (_d, file, p, mut conn) = setup();
    let dir = file.parent().unwrap();
    let side = line("ms", 1, "2026-09-25T10:05:00Z").replace(
        r#""type":"assistant","#,
        r#""type":"assistant","isSidechain":true,"agentId":"a1","#,
    );
    fs::write(dir.join("a-subagente.jsonl"), side + "\n").unwrap();
    fs::write(
        dir.join("b-sesion.jsonl"),
        prompt_line("p1", "2026-09-25T10:00:00Z") + "\n",
    )
    .unwrap();
    scan_all(
        &mut conn,
        &[Box::new(ClaudeCode::with_roots(p.log_roots()))],
    )
    .unwrap();
    assert_eq!(turn_of(&conn, "ms").as_deref(), Some("p1"));
}

#[test]
fn un_turno_nuevo_solo_rellena_las_filas_posteriores() {
    let (_d, file, p, mut conn) = setup();
    let body = [
        line("antes", 1, "2026-09-25T09:00:00Z"),
        line("despues", 1, "2026-09-25T10:05:00Z"),
    ]
    .join("\n")
        + "\n";
    fs::write(&file, body).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{}", prompt_line("p1", "2026-09-25T10:00:00Z")).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(turn_of(&conn, "despues").as_deref(), Some("p1"));
    assert_eq!(turn_of(&conn, "antes"), None);
}

#[test]
fn sin_claves_foraneas_un_registro_de_sesion_inexistente_deshace_su_archivo() {
    for orphan in ["huerfana b2", "herramienta b2", "turno b2", "evento b2"] {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.log"), "ok a1\n").unwrap();
        fs::write(dir.path().join("b.log"), format!("ok b1\n{orphan}\n")).unwrap();
        let mut conn = db::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake(dir.path().to_path_buf()))];
        let stats = scan_all_with_threads(&mut conn, &providers, 1).unwrap();
        assert_eq!((stats.files, stats.errors), (1, 1), "{orphan}");
        for sql in [
            "SELECT COUNT(*) FROM calls WHERE session_id <> 's-a1'",
            "SELECT COUNT(*) FROM tool_calls",
            "SELECT COUNT(*) FROM turns",
            "SELECT COUNT(*) FROM events",
            "SELECT COUNT(*) FROM sessions WHERE id <> 's-a1'",
        ] {
            assert_eq!(count(&conn, sql), 0, "{orphan}: {sql}");
        }
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 1, "{orphan}");
    }
}

#[test]
fn la_sesion_de_cada_registro_se_busca_como_mucho_una_vez_por_archivo() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.log"), "ok a1\n").unwrap();
    let body: String = (0..50).map(|i| format!("de a1-{i}\n")).collect();
    fs::write(dir.path().join("b.log"), format!("ok b1\n{body}")).unwrap();
    let mut conn = db::open_in_memory().unwrap();
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake(dir.path().to_path_buf()))];
    let log = db::trace::start(&conn);
    let stats = scan_all_with_threads(&mut conn, &providers, 1).unwrap();
    assert_eq!((stats.files, stats.errors), (2, 0));
    let lookups: Vec<String> = db::trace::take(log)
        .into_iter()
        .map(|e| e.sql)
        .filter(|s| s.starts_with("SELECT 1 FROM sessions"))
        .collect();
    assert_eq!(
        lookups.len(),
        1,
        "a.log no busca (su sesión llega en el archivo), b.log busca s-a una vez"
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 52);
}

#[test]
fn una_sesion_larga_se_escribe_con_un_insert_y_un_upsert_final() {
    let (_d, file, p, mut conn) = setup();
    let mut body = String::new();
    for i in 0..1000usize {
        let secs = (i * 7919) % 1000;
        let branch = match i % 3 {
            0 => String::new(),
            1 => r#""gitBranch":"","#.to_string(),
            _ => format!(r#""gitBranch":"b{i}","#),
        };
        let (model, side) = match i {
            998 => ("claude-opus-4-1", false),
            999 => ("claude-haiku-4-5", true),
            _ => ("claude-sonnet-4-5", false),
        };
        body.push_str(&format!(
            r#"{{"type":"assistant",{branch}"isSidechain":{side},"sessionId":"s1","timestamp":"2026-09-25T10:{:02}:{:02}Z","cwd":"/h/Proyectos/AgentBoard","message":{{"model":"{model}","id":"m{i}","content":[],"usage":{{"input_tokens":1,"output_tokens":1}}}}}}"#,
            secs / 60,
            secs % 60
        ));
        body.push('\n');
    }
    fs::write(&file, body).unwrap();
    let log = db::trace::start(&conn);
    ingest_file(&mut conn, &p, &file).unwrap();
    let log = db::trace::take(log);
    let runs = |prefix: &str| {
        log.iter()
            .filter(|e| e.sql.trim_start().starts_with(prefix))
            .count()
    };
    assert!(
        runs("INSERT INTO sessions") <= 2,
        "{}",
        runs("INSERT INTO sessions")
    );
    assert!(runs("UPDATE sessions SET model") <= 1);
    let row: (i64, i64, Option<String>, String, i64, String) = conn
        .query_row(
            "SELECT s.started_at, s.ended_at, s.git_branch, p.cwd, s.is_subagent, s.model
                 FROM sessions s JOIN projects p ON p.id = s.project_id",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .unwrap();
    let base = crate::providers::parse_ts("2026-09-25T10:00:00Z").unwrap();
    assert_eq!(
        row,
        (
            base,
            base + 999_000,
            Some("b998".to_string()),
            "/h/Proyectos/AgentBoard".to_string(),
            0,
            crate::pricing::normalize_model("claude-opus-4-1"),
        )
    );
}

#[test]
fn la_sesion_acumulada_respeta_lo_que_ya_habia_en_la_base() {
    let (_d, file, p, mut conn) = setup();
    let with_branch = |id: &str, ts: &str, branch: &str| {
        line(id, 1, ts).replace(r#""cwd""#, &format!(r#""gitBranch":"{branch}","cwd""#))
    };
    fs::write(
        &file,
        with_branch("m1", "2026-09-25T10:00:00Z", "main") + "\n",
    )
    .unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{}", line("m2", 1, "2026-09-25T09:00:00Z")).unwrap();
    writeln!(f, "{}", line("m3", 1, "2026-09-25T11:00:00Z")).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    let row: (i64, i64, Option<String>) = conn
        .query_row(
            "SELECT started_at, ended_at, git_branch FROM sessions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    let ts = |s: &str| crate::providers::parse_ts(s).unwrap();
    assert_eq!(
        row,
        (
            ts("2026-09-25T09:00:00Z"),
            ts("2026-09-25T11:00:00Z"),
            Some("main".to_string())
        ),
        "una pasada sin rama no borra la que había"
    );
}

#[test]
fn la_sesion_acumulada_combina_como_los_upserts() {
    use crate::providers::SessionRec;
    let rec = |ts: i64, branch: Option<&str>, is_subagent: bool| SessionRec {
        id: "s".into(),
        cwd: None,
        git_branch: branch.map(str::to_string),
        ts,
        is_subagent,
    };
    let mut acc = SessionAcc::new(5);
    assert!(!acc.merged);
    acc.add(&rec(3, Some("a"), true), None);
    acc.add(&rec(9, None, false), Some(7));
    acc.add(&rec(4, Some("b"), false), Some(8));
    assert_eq!(
        (acc.started, acc.ended, acc.branch.as_deref(), acc.project),
        (3, 9, Some("b"), Some(7))
    );
    assert!(acc.is_subagent && acc.merged);
}

#[test]
fn streaming_deja_una_llamada_con_los_ultimos_tokens() {
    let (_d, file, p, mut conn) = setup();
    let body = [
        line("m1", 10, "2026-09-25T10:00:00Z"),
        line("m1", 50, "2026-09-25T10:00:01Z"),
        line("m1", 138, "2026-09-25T10:00:02Z"),
    ]
    .join("\n")
        + "\n";
    fs::write(&file, body).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 1);
    assert_eq!(count(&conn, "SELECT output_tokens FROM calls"), 138);
}

#[test]
fn grafias_de_una_ruta_de_windows_son_un_solo_proyecto() {
    let (_d, file, p, mut conn) = setup();
    // Claude Code toma el primer `cwd` de cada archivo: una sesión por archivo.
    let json_cwds = [
        r"C:\\Users\\x\\Repo",
        "c:/Users/x/Repo/",
        r"c:\\users\\X\\repo",
        r"C:\\Users\\x\\Repo\\.claude\\worktrees\\feat",
        "/home/x/Repo",
        "/home/x/repo",
    ];
    for (i, json_cwd) in json_cwds.iter().enumerate() {
        let session = format!("s{i}");
        let path = file.with_file_name(format!("{session}.jsonl"));
        let text = line(&format!("m{i}"), 1, "2026-09-25T10:00:00Z")
            .replace("\"s1\"", &format!("\"{session}\""))
            .replace("/h/Proyectos/AgentBoard", json_cwd);
        fs::write(&path, text + "\n").unwrap();
        ingest_file(&mut conn, &p, &path).unwrap();
    }

    let rows = crate::queries::list_projects(&conn, &Default::default()).unwrap();
    let mut seen: Vec<(String, String, i64)> =
        rows.into_iter().map(|r| (r.name, r.cwd, r.calls)).collect();
    seen.sort();
    assert_eq!(
        seen,
        vec![
            ("Repo".into(), "/home/x/Repo".into(), 1),
            ("Repo".into(), r"C:\Users\x\Repo".into(), 4),
            ("repo".into(), "/home/x/repo".into(), 1),
        ]
    );
}

#[test]
fn sesiones_de_la_misma_carpeta_comparten_proyecto() {
    let (_d, file, p, mut conn) = setup();
    let other = line("m2", 1, "2026-09-25T10:00:00Z").replace("\"s1\"", "\"s2\"");
    fs::write(
        &file,
        line("m1", 1, "2026-09-25T10:00:00Z") + "\n" + &other + "\n",
    )
    .unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM sessions"), 2);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM projects"), 1);
    let name: String = conn
        .query_row("SELECT name FROM projects", [], |r| r.get(0))
        .unwrap();
    assert_eq!(name, "AgentBoard");
}

#[test]
fn nombre_de_proyecto_y_worktrees() {
    assert_eq!(project_of("/h/Proyectos/AgentBoard").0, "AgentBoard");
    assert_eq!(
        project_of("/h/repo/.claude/worktrees/feat-x"),
        ("repo".into(), "/h/repo".into())
    );
    assert_eq!(project_of("C:\\Users\\r\\code\\app").0, "app");
}

#[test]
fn no_guarda_texto_de_mensajes() {
    let (_d, file, p, mut conn) = setup();
    let l = line("m1", 1, "2026-09-25T10:00:00Z").replace(
        "\"content\":[]",
        "\"content\":[{\"type\":\"text\",\"text\":\"SECRETO\"}]",
    );
    fs::write(&file, l + "\n").unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    let dump: String = conn
        .query_row(
            "SELECT group_concat(quote(message_id)||quote(activity)) FROM calls",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!dump.contains("SECRETO"));
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM events"), 0);
}

#[test]
fn una_carpeta_nueva_de_un_proyecto_fusionado_va_al_principal() {
    let _current = crate::project_merge::lock_current_for_tests();
    let (_d, file, p, mut conn) = setup();
    crate::project_merge::set_current(vec![crate::project_merge::ProjectMerge {
        from: "/fusion-solo-test/repo-wt".into(),
        from_name: "repo-wt".into(),
        into: "/fusion-solo-test/repo".into(),
        into_name: "repo".into(),
    }]);
    for (session, cwd) in [
        ("s1", "/fusion-solo-test/repo"),
        ("s2", "/fusion-solo-test/repo-wt"),
        ("s3", "/fusion-solo-test/repo-wt/.claude/worktrees/x"),
    ] {
        let path = file.with_file_name(format!("{session}.jsonl"));
        let text = line(session, 1, "2026-09-25T10:00:00Z")
            .replace("\"s1\"", &format!("\"{session}\""))
            .replace("/h/Proyectos/AgentBoard", cwd);
        fs::write(&path, text + "\n").unwrap();
        ingest_file(&mut conn, &p, &path).unwrap();
    }
    crate::project_merge::set_current(Vec::new());

    let rows = crate::queries::list_projects(&conn, &Default::default()).unwrap();
    let seen: Vec<(String, String, i64)> =
        rows.into_iter().map(|r| (r.name, r.cwd, r.calls)).collect();
    assert_eq!(
        seen,
        vec![("repo".into(), "/fusion-solo-test/repo".into(), 3)]
    );
    assert_eq!(
        crate::project_merge::known_projects(&conn).unwrap(),
        vec![
            crate::project_merge::Project {
                root: "/fusion-solo-test/repo".into(),
                name: "repo".into()
            },
            crate::project_merge::Project {
                root: "/fusion-solo-test/repo-wt".into(),
                name: "repo-wt".into()
            },
        ]
    );
}
