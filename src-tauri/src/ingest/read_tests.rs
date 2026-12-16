//! Pruebas de la lectura incremental: cursores, líneas incompletas, documentos y bases.

use super::*;
use crate::ingest::test_support::*;

#[test]
fn opencode_en_la_ruta_xdg_con_un_modelo_gratuito_de_zen() {
    use crate::providers::opencode::OpenCode;
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join(".local").join("share").join("opencode");
    fs::create_dir_all(&root).unwrap();
    let oc = Connection::open(root.join("opencode.db")).unwrap();
    oc.execute_batch(
        r#"CREATE TABLE session (id TEXT PRIMARY KEY, parent_id TEXT, directory TEXT NOT NULL,
                 time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL);
               CREATE TABLE message (id TEXT PRIMARY KEY, session_id TEXT NOT NULL,
                 time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL, data TEXT NOT NULL);
               CREATE TABLE part (id TEXT PRIMARY KEY, message_id TEXT NOT NULL,
                 session_id TEXT NOT NULL, time_created INTEGER NOT NULL,
                 time_updated INTEGER NOT NULL, data TEXT NOT NULL);
               INSERT INTO session VALUES ('s', NULL, '/p', 1790000000000, 1790000001000);
               INSERT INTO message VALUES ('m', 's', 1790000000500, 1790000000900,
                 '{"role":"assistant","providerID":"opencode","modelID":"big-pickle","cost":0,
                   "tokens":{"input":1200,"output":80,"reasoning":0,"cache":{"read":0,"write":0}},
                   "time":{"created":1790000000500}}');"#,
    )
    .unwrap();
    drop(oc);
    let roots =
        crate::providers::opencode::default_roots(None, Some(home.path().to_path_buf()), None);
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(OpenCode::with_roots(roots))];
    let mut conn = db::open_in_memory().unwrap();
    scan_all(&mut conn, &providers).unwrap();
    let catalog = crate::pricing::tests::old_table();
    crate::pricing::sync_prices(&conn, &catalog).unwrap();
    let (model, reported, has_price, cost): (String, f64, bool, f64) = conn
        .query_row(
            "SELECT model, cost_reported, has_price, cost_usd FROM call_costs",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        (model.as_str(), reported, has_price, cost),
        ("big-pickle", 0.0, true, 0.0)
    );
    let rows = crate::pricing::list_prices(&conn, &Default::default(), &catalog).unwrap();
    assert_eq!(rows[0].source, "free");
    let log_root: String = conn
        .query_row(
            "SELECT log_root FROM agents WHERE id = 'opencode'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(PathBuf::from(log_root), root);
}

// La identidad del archivo (dev:inodo) solo existe en Unix; en Windows la rotación se
// detecta solo cuando el archivo encoge.
#[cfg(unix)]
#[test]
fn archivo_rotado_se_relee_desde_cero_sin_duplicar() {
    let (_d, file, p, mut conn) = setup();
    let lines = |ids: &[&str]| -> String {
        ids.iter()
            .map(|id| line(id, 1, "2026-09-25T10:00:00Z") + "\n")
            .collect()
    };
    fs::write(&file, lines(&["m1", "m2"])).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    let rotated = file.with_extension("tmp");
    fs::write(&rotated, lines(&["m1", "m2", "m3"])).unwrap();
    fs::rename(&rotated, &file).unwrap();
    let r = ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(r.lines, 3, "otra identidad: se relee desde el byte 0");
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 3);
}

#[cfg(unix)]
#[test]
fn archivo_sin_cambios_no_se_abre() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, file, p, mut conn) = setup();
    fs::write(&file, line("m1", 1, "2026-09-25T10:00:00Z") + "\n").unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    if File::open(&file).is_ok() {
        return; // root ignora los permisos
    }
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(p)];
    let stats = scan_all(&mut conn, &providers).unwrap();
    assert_eq!((stats.files, stats.errors, stats.lines), (1, 0, 0));
}

// La identidad del archivo (dev:inodo) solo existe en Unix; en Windows la rotación se
// detecta solo cuando el archivo encoge.
#[cfg(unix)]
#[test]
fn el_escaneo_lee_lo_anadido_y_los_archivos_rotados() {
    let (_d, file, p, mut conn) = setup();
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(ClaudeCode::with_roots(p.log_roots()))];
    let one = line("m1", 1, "2026-09-25T10:00:00Z") + "\n";
    fs::write(&file, &one).unwrap();
    assert_eq!(scan_all(&mut conn, &providers).unwrap().lines, 1);
    assert_eq!(
        scan_all(&mut conn, &providers).unwrap().lines,
        0,
        "sin cambios"
    );

    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{}", line("m2", 1, "2026-09-25T10:01:00Z")).unwrap();
    drop(f);
    assert_eq!(
        scan_all(&mut conn, &providers).unwrap().lines,
        1,
        "solo lo añadido"
    );

    // Otro archivo con la misma ruta y el mismo tamaño: se relee entero.
    let rotated = file.with_extension("tmp");
    let same_size = [
        line("m3", 1, "2026-09-25T10:00:00Z"),
        line("m4", 1, "2026-09-25T10:01:00Z"),
    ]
    .join("\n")
        + "\n";
    assert_eq!(same_size.len() as u64, fs::metadata(&file).unwrap().len());
    fs::write(&rotated, same_size).unwrap();
    fs::rename(&rotated, &file).unwrap();
    assert_eq!(scan_all(&mut conn, &providers).unwrap().lines, 2);
    // Lo del archivo sustituido se retira: quedan las del archivo nuevo, sin duplicar.
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 2);
}

#[test]
fn el_estado_guarda_tamano_y_fecha_y_el_resultado_las_lineas_malas() {
    let (_d, file, p, mut conn) = setup();
    let body = line("m1", 1, "2026-09-25T10:00:00Z") + "\n{roto\n";
    fs::write(&file, &body).unwrap();
    let r = ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!((r.lines, r.bad_lines, r.records), (2, 1, 2));
    let (size, offset, mtime): (i64, i64, i64) = conn
        .query_row("SELECT size, offset, mtime FROM file_state", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .unwrap();
    assert_eq!((size, offset), (body.len() as i64, body.len() as i64));
    assert_eq!(mtime, mtime_ms(&fs::metadata(&file).unwrap()));
    assert!(mtime > 0);
}

#[test]
fn reimportar_no_duplica_y_solo_lee_lo_nuevo() {
    let (_d, file, p, mut conn) = setup();
    fs::write(&file, line("m1", 1, "2026-09-25T10:00:00Z") + "\n").unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    let again = ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(again.lines, 0, "no hay nada nuevo que leer");

    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{}", line("m2", 1, "2026-09-25T10:01:00Z")).unwrap();
    let r = ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(r.lines, 1, "solo la línea añadida");
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 2);
}

#[test]
fn linea_incompleta_espera_a_la_siguiente_pasada() {
    let (_d, file, p, mut conn) = setup();
    let full = line("m1", 1, "2026-09-25T10:00:00Z");
    let (a, b) = full.split_at(40);
    fs::write(&file, a).unwrap();
    assert_eq!(ingest_file(&mut conn, &p, &file).unwrap().lines, 0);
    let mut f = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(f, "{b}").unwrap();
    assert_eq!(ingest_file(&mut conn, &p, &file).unwrap().lines, 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 1);
}

#[test]
fn archivo_truncado_se_relee_sin_duplicar() {
    let (_d, file, p, mut conn) = setup();
    let two = [
        line("m1", 1, "2026-09-25T10:00:00Z"),
        line("m2", 1, "2026-09-25T10:01:00Z"),
    ]
    .join("\n")
        + "\n";
    fs::write(&file, two).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    fs::write(&file, line("m1", 1, "2026-09-25T10:00:00Z") + "\n").unwrap();
    let r = ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(r.lines, 1, "se releyó desde el byte 0");
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 2);
}

#[test]
fn documento_json_completo_se_lee_y_relee() {
    use crate::providers::gemini::Gemini;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("tmp");
    fs::create_dir_all(root.join("h").join("chats")).unwrap();
    let file = root.join("h").join("chats").join("antigua.json");
    let p = Gemini::with_roots(vec![root]);
    let mut conn = db::open_in_memory().unwrap();
    let msg = |id: &str, out: i64| {
        format!(
            r#"{{"id":"{id}","timestamp":"2026-09-24T11:00:05.000Z","type":"gemini","content":"ok","model":"gemini-2.5-pro","tokens":{{"input":100,"output":{out},"cached":0,"total":100}}}}"#
        )
    };
    // Compacto y sin salto de línea final: antes la ingesta no entregaba nada.
    let doc = format!(r#"{{"sessionId":"g-old","messages":[{}]}}"#, msg("m1", 10));
    fs::write(&file, &doc).unwrap();
    let r = ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!((r.lines, r.bad_lines), (1, 0));
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 1);
    let again = ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(again.lines, 0, "sin cambios no se relee");
    // Reescrito con un mensaje más (sigue sin salto final): se relee entero sin duplicar.
    let doc2 = format!(
        r#"{{"sessionId":"g-old","messages":[{},{}]}}"#,
        msg("m1", 10),
        msg("m2", 20)
    );
    fs::write(&file, &doc2).unwrap();
    ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 2);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM sessions"), 1);
}

#[test]
fn documento_json_formateado_en_varias_lineas() {
    use crate::providers::gemini::Gemini;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("tmp");
    fs::create_dir_all(root.join("h").join("chats")).unwrap();
    let file = root.join("h").join("chats").join("antigua.json");
    let p = Gemini::with_roots(vec![root]);
    let mut conn = db::open_in_memory().unwrap();
    let doc = "{\n  \"sessionId\": \"g-old\",\n  \"messages\": [\n    {\"id\": \"m1\", \"timestamp\": \"2026-09-24T11:00:05.000Z\", \"type\": \"gemini\", \"content\": \"ok\", \"model\": \"gemini-2.5-pro\", \"tokens\": {\"input\": 100, \"output\": 10, \"cached\": 0, \"total\": 110}}\n  ]\n}\n";
    fs::write(&file, doc).unwrap();
    let r = ingest_file(&mut conn, &p, &file).unwrap();
    assert_eq!(
        (r.lines, r.bad_lines),
        (1, 0),
        "el documento se parsea entero"
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 1);
}

mod codex_con_otro_lector {
    use super::*;
    use crate::providers::codex::{v174, Codex};

    fn rollout() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("sessions");
        let day = root.join("2026").join("12").join("15");
        fs::create_dir_all(&day).unwrap();
        let file = day.join("rollout-2026-12-15T10-00-00-t1.jsonl");
        (dir, root, file)
    }

    fn append(file: &Path, lines: &[String]) {
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
            .unwrap();
        for l in lines {
            writeln!(f, "{l}").unwrap();
        }
    }

    fn models(conn: &Connection) -> Vec<String> {
        let mut stmt = conn.prepare("SELECT model FROM calls ORDER BY ts").unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    /// Un lector que vio solo el principio del archivo no sigue desde el cursor que dejó otro
    /// (otra instancia de la app sobre la misma caché) con su estado sin modelo.
    #[test]
    fn formato_0_174_no_guarda_llamadas_sin_modelo() {
        let (_d, root, file) = rollout();
        let (early, other) = (
            Codex::with_roots(vec![root.clone()]),
            Codex::with_roots(vec![root]),
        );
        let mut conn = db::open_in_memory().unwrap();
        let head = v174::head("t1");
        append(&file, &head[..2]);
        ingest_file(&mut conn, &early, &file).unwrap();
        append(&file, &head[2..]);
        append(&file, &v174::call("t1", 1));
        ingest_file(&mut conn, &other, &file).unwrap();
        append(&file, &v174::call("t1", 2));
        ingest_file(&mut conn, &early, &file).unwrap();
        assert_eq!(models(&conn), vec![v174::MODEL; 2]);
    }

    #[test]
    fn formato_con_token_count_no_guarda_llamadas_sin_modelo() {
        let (_d, root, file) = rollout();
        let (early, other) = (
            Codex::with_roots(vec![root.clone()]),
            Codex::with_roots(vec![root]),
        );
        let mut conn = db::open_in_memory().unwrap();
        let count = |s: usize| {
            format!(
                r#"{{"timestamp":"2026-12-15T10:00:{s:02}.000Z","type":"event_msg","payload":{{"type":"token_count","info":{{"last_token_usage":{{"input_tokens":100,"output_tokens":{s}}}}}}}}}"#
            )
        };
        append(
            &file,
            &[r#"{"timestamp":"2026-12-15T10:00:00.000Z","type":"session_meta","payload":{"id":"t1","cwd":"/w"}}"#.to_string()],
        );
        ingest_file(&mut conn, &early, &file).unwrap();
        append(
            &file,
            &[
                r#"{"timestamp":"2026-12-15T10:00:01.000Z","type":"turn_context","payload":{"turn_id":"tu1","model":"gpt-6-astra","cwd":"/w"}}"#.to_string(),
                count(2),
            ],
        );
        ingest_file(&mut conn, &other, &file).unwrap();
        append(&file, &[count(3)]);
        ingest_file(&mut conn, &early, &file).unwrap();
        assert_eq!(models(&conn), vec!["gpt-6-astra"; 2]);
    }

    /// Las llamadas que una versión anterior guardó sin modelo se arreglan en el siguiente
    /// escaneo completo releyendo solo sus archivos, sin borrar nada.
    #[test]
    fn el_escaneo_completo_relee_los_rollouts_con_llamadas_sin_modelo() {
        let (_d, root, file) = rollout();
        let sano = file.with_file_name("rollout-2026-12-15T11-00-00-t2.jsonl");
        let mut lines = v174::head("t1");
        lines.extend(v174::call("t1", 1));
        lines.extend(v174::call("t1", 2));
        append(&file, &lines);
        let mut otro = v174::head("t2");
        otro.extend(v174::call("t2", 3));
        append(&sano, &otro);
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(Codex::with_roots(vec![root]))];
        let mut conn = db::open_in_memory().unwrap();
        scan_all(&mut conn, &providers).unwrap();
        conn.execute(
            "UPDATE calls SET model = '' WHERE message_id = 'resp_2'",
            [],
        )
        .unwrap();
        let stats = scan_all(&mut conn, &providers).unwrap();
        assert_eq!(models(&conn), vec![v174::MODEL; 3]);
        assert_eq!(
            stats.lines,
            lines.len(),
            "solo se relee el rollout afectado, entero"
        );
        let again = scan_all(&mut conn, &providers).unwrap();
        assert_eq!(again.lines, 0, "ya arreglado, no se vuelve a leer");
    }
}
