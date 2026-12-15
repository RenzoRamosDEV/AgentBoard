//! Pruebas de «conservar el historial» (`Retention::KeepHistory`).

use super::*;
use crate::ingest::test_support::*;

fn claude_in(dir: &Path) -> Vec<Box<dyn Provider>> {
    vec![Box::new(ClaudeCode::with_roots(vec![dir.to_path_buf()]))]
}

/// Escaneo completo con «Conservar el historial» activado.
fn keep(conn: &mut Connection, providers: &[Box<dyn Provider>]) -> ScanStats {
    keep_listing(conn, providers, &list_dir)
}

fn keep_listing(
    conn: &mut Connection,
    providers: &[Box<dyn Provider>],
    list: &dyn Fn(&Path) -> Entries,
) -> ScanStats {
    scan(
        &mut Sink { conn, hooks: None },
        providers,
        1,
        list,
        Retention::KeepHistory,
    )
    .unwrap()
}

/// Relectura dirigida de `path` con «Conservar el historial» activado.
fn keep_path(conn: &mut Connection, dir: &Path, path: &Path) -> ScanStats {
    scan_given(
        &mut Sink { conn, hooks: None },
        &claude_in(dir),
        &paths(&[path]),
        &is_file,
        Retention::KeepHistory,
    )
    .unwrap()
}

/// Enlaces de sesión a archivos que ya no se rastrean (no debe quedar ninguno).
fn dangling_links(conn: &Connection) -> i64 {
    count(
        conn,
        "SELECT COUNT(*) FROM session_files WHERE file NOT IN (SELECT id FROM file_state)",
    )
}

/// Escaneo completo con «Conservar el historial» dos veces: la segunda pasada ya descarta los
/// proyectos sin sesiones (lo hace cualquier escaneo completo), y el volcado queda estable.
fn keep_settled(conn: &mut Connection, providers: &[Box<dyn Provider>]) -> String {
    keep(conn, providers);
    keep(conn, providers);
    dump(conn)
}

/// Lo que daría leer a la vez los logs de `files` (nombre, contenido) en `p/`, ya estable.
fn union_of(files: &[(&str, String)]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("p");
    fs::create_dir_all(&p).unwrap();
    for (name, body) in files {
        fs::write(p.join(name), body).unwrap();
    }
    keep_settled(&mut db::open_in_memory().unwrap(), &claude_in(dir.path()))
}

#[test]
fn con_conservar_un_log_borrado_deja_de_rastrearse_y_sus_datos_se_quedan() {
    for shared in [false, true] {
        let (dir, _a, b) = two_files(shared);
        let providers = claude_in(dir.path());
        let mut conn = db::open_in_memory().unwrap();
        let before = keep_settled(&mut conn, &providers);
        fs::remove_file(&b).unwrap();
        let stats = keep(&mut conn, &providers);
        assert_eq!(dump(&conn), before, "compartida: {shared}");
        assert_ne!(before, from_scratch(dir.path()), "{shared}");
        assert_eq!(stats.records, 0, "{shared}");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 1);
        assert_eq!(dangling_links(&conn), 0, "{shared}");
        // Ya no se rastrea: las pasadas siguientes no lo miran ni retiran nada.
        keep(&mut conn, &providers);
        assert_eq!(dump(&conn), before, "{shared}");
        // Desactivar la opción no borra lo conservado (solo «Reconstruir caché»).
        scan_all(&mut conn, &providers).unwrap();
        assert_eq!(dump(&conn), before, "desactivado, {shared}");
    }
}

#[test]
fn con_conservar_un_log_borrado_que_vuelve_se_relee_sin_duplicar() {
    let (dir, _a, b) = two_files(true);
    let providers = claude_in(dir.path());
    let mut conn = db::open_in_memory().unwrap();
    let before = keep_settled(&mut conn, &providers);
    let body = fs::read_to_string(&b).unwrap();
    fs::remove_file(&b).unwrap();
    keep(&mut conn, &providers);
    fs::write(&b, body).unwrap();
    let stats = keep(&mut conn, &providers);
    assert!(stats.records > 0, "{stats:?}");
    assert_eq!(keep_settled(&mut conn, &providers), before);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 2);
}

#[test]
fn con_conservar_la_relectura_dirigida_de_un_log_borrado_no_retira_nada() {
    for shared in [false, true] {
        let (dir, _a, b) = two_files(shared);
        let mut conn = db::open_in_memory().unwrap();
        let before = keep_settled(&mut conn, &claude_in(dir.path()));
        fs::remove_file(&b).unwrap();
        keep_path(&mut conn, dir.path(), &b);
        assert_eq!(dump(&conn), before, "compartida: {shared}");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 1);
        assert_eq!(dangling_links(&conn), 0);
    }
}

#[test]
fn con_conservar_una_carpeta_ilegible_sigue_rastreando_sus_archivos() {
    let (dir, _a, _b) = two_dirs();
    let root = dir.path();
    let providers = claude_in(root);
    let mut conn = db::open_in_memory().unwrap();
    let before = keep_settled(&mut conn, &providers);
    let stats = keep_listing(&mut conn, &providers, &failing(vec![root.join("p")]));
    assert_eq!((stats.unreadable, stats.errors), (1, 0));
    assert_eq!(dump(&conn), before);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 2);
    // Legible otra vez: sigue desde su cursor, sin releer nada.
    assert_eq!(keep(&mut conn, &providers).records, 0);
    assert_eq!(dump(&conn), before);
}

#[test]
fn con_conservar_un_log_rotado_guarda_lo_anterior_y_anade_lo_nuevo_sin_duplicar() {
    for shared in [false, true] {
        let (dir, a, b) = two_files(shared);
        let providers = claude_in(dir.path());
        let mut conn = db::open_in_memory().unwrap();
        keep(&mut conn, &providers);
        let old = fs::read_to_string(&b).unwrap();
        let new = session_line("s3", "c1", "2026-09-27T09:00:00Z", "/h/tres");
        let tmp = b.with_extension("tmp");
        fs::write(&tmp, &new).unwrap();
        fs::rename(&tmp, &b).unwrap();
        keep(&mut conn, &providers);
        let union = union_of(&[
            ("a.jsonl", fs::read_to_string(&a).unwrap()),
            ("b-anterior.jsonl", old),
            ("b.jsonl", new),
        ]);
        assert_eq!(dump(&conn), union, "compartida: {shared}");
        assert_eq!(dangling_links(&conn), 0);
        // El log sustituido solo queda enlazado a lo que trae ahora.
        let linked: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM session_files WHERE session_id <> 's3'
                       AND file = (SELECT id FROM file_state WHERE path = ?1)",
                [b.to_string_lossy()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(linked, 0, "{shared}");
        // Lo nuevo queda leído hasta el final: la pasada siguiente no relee nada.
        assert_eq!(keep(&mut conn, &providers).records, 0, "{shared}");
        assert_eq!(dump(&conn), union, "{shared}");
    }
}

#[test]
fn con_conservar_un_log_truncado_no_pierde_ni_duplica_filas() {
    for shared in [false, true] {
        let (dir, _a, b) = two_files(shared);
        let providers = claude_in(dir.path());
        let mut conn = db::open_in_memory().unwrap();
        let before = keep_settled(&mut conn, &providers);
        let first = fs::read_to_string(&b)
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .to_string()
            + "\n";
        fs::write(&b, first).unwrap();
        let stats = keep(&mut conn, &providers);
        assert!(stats.records > 0, "se relee: {stats:?}");
        assert_eq!(
            keep_settled(&mut conn, &providers),
            before,
            "compartida: {shared}"
        );
    }
}

#[test]
fn con_conservar_la_relectura_dirigida_de_un_log_rotado_tambien_conserva() {
    let (dir, a, b) = two_files(true);
    let mut conn = db::open_in_memory().unwrap();
    keep(&mut conn, &claude_in(dir.path()));
    let old = fs::read_to_string(&b).unwrap();
    let new = session_line("s3", "c1", "2026-09-27T09:00:00Z", "/h/tres");
    let tmp = b.with_extension("tmp");
    fs::write(&tmp, &new).unwrap();
    fs::rename(&tmp, &b).unwrap();
    keep_path(&mut conn, dir.path(), &b);
    let union = union_of(&[
        ("a.jsonl", fs::read_to_string(&a).unwrap()),
        ("b-anterior.jsonl", old),
        ("b.jsonl", new),
    ]);
    assert_eq!(dump(&conn), union);
}

#[test]
fn con_conservar_una_sesion_borrada_en_opencode_se_queda() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let providers = opencode_at(&root);
    opencode_db(
        &root,
        &[
            ("s1", "m1", 5, 1790000009000),
            ("s2", "m2", 5, 1790000005000),
        ],
    );
    let mut conn = db::open_in_memory().unwrap();
    let first = keep(&mut conn, &providers);
    let before = dump(&conn);
    let oc = Connection::open(root.join("opencode.db")).unwrap();
    oc.execute_batch(
        "DELETE FROM message WHERE session_id = 's2'; DELETE FROM session WHERE id = 's2';",
    )
    .unwrap();
    drop(oc);
    keep(&mut conn, &providers);
    assert_eq!(call_ids(&conn), ["m1", "m2"]);
    assert_eq!(dump(&conn), before);
    // La sesión borrada deja de rastrearse: no vuelve a forzar una relectura entera.
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM session_files WHERE session_id = 's2'"
        ),
        0
    );
    let again = keep(&mut conn, &providers);
    assert!(again.records < first.records, "{again:?}");
    assert_eq!(dump(&conn), before);
}

#[test]
fn con_conservar_una_base_de_opencode_restaurada_se_relee_sin_perder_sesiones() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let providers = opencode_at(&root);
    opencode_db(
        &root,
        &[
            ("s1", "m1", 80, 1790000009000),
            ("s2", "m2", 5, 1790000008000),
        ],
    );
    let mut conn = db::open_in_memory().unwrap();
    keep(&mut conn, &providers);
    // Copia anterior sin s2 y con m1 en un estado previo: lo leído de m1 se actualiza.
    opencode_db(&root, &[("s1", "m1", 40, 1790000003000)]);
    keep(&mut conn, &providers);
    assert_eq!(call_ids(&conn), ["m1", "m2"]);
    let out: i64 = conn
        .query_row(
            "SELECT output_tokens FROM calls WHERE message_id = 'm1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(out, 40);
}
