//! Pruebas de la caché fiel a los logs (D10): bajas, sustituciones y carpetas ilegibles.

use super::*;
use crate::ingest::test_support::*;

#[test]
fn borrar_un_log_deja_lo_mismo_que_leer_los_que_quedan() {
    for shared in [false, true] {
        let (dir, _a, b) = two_files(shared);
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, dir.path());
        fs::remove_file(&b).unwrap();
        scan_dir(&mut conn, dir.path());
        assert_eq!(
            dump(&conn),
            from_scratch(dir.path()),
            "sesión compartida: {shared}"
        );
        let (started, ended): (i64, i64) = conn
            .query_row(
                "SELECT started_at, ended_at FROM sessions WHERE id = 's1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            (started, ended),
            (1_790_330_400_000, 1_790_416_800_000),
            "{shared}"
        );
    }
}

#[test]
fn un_log_rotado_o_truncado_deja_lo_mismo_que_leer_desde_cero() {
    for shared in [false, true] {
        // Rotado: otro archivo con la misma ruta y otro contenido.
        let (dir, _a, b) = two_files(shared);
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, dir.path());
        let tmp = b.with_extension("tmp");
        fs::write(
            &tmp,
            session_line("s3", "c1", "2026-09-27T09:00:00Z", "/h/tres"),
        )
        .unwrap();
        fs::rename(&tmp, &b).unwrap();
        scan_dir(&mut conn, dir.path());
        assert_eq!(
            dump(&conn),
            from_scratch(dir.path()),
            "rotado, compartida: {shared}"
        );

        // Truncado en el sitio: queda solo su primera línea.
        let (dir, _a, b) = two_files(shared);
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, dir.path());
        let first = fs::read_to_string(&b)
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .to_string()
            + "\n";
        fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&b)
            .unwrap();
        fs::OpenOptions::new()
            .append(true)
            .open(&b)
            .unwrap()
            .write_all(first.as_bytes())
            .unwrap();
        scan_dir(&mut conn, dir.path());
        assert_eq!(
            dump(&conn),
            from_scratch(dir.path()),
            "truncado, compartida: {shared}"
        );
    }
}

#[test]
fn una_base_de_opencode_sin_cambios_no_se_limpia_ni_se_relee() {
    use crate::providers::opencode::OpenCode;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("opencode");
    fs::create_dir_all(&root).unwrap();
    let sql = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/opencode/opencode.sql"),
    )
    .unwrap();
    Connection::open(root.join("opencode.db"))
        .unwrap()
        .execute_batch(&sql)
        .unwrap();
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(OpenCode::with_roots(vec![root]))];
    let mut conn = db::open_in_memory().unwrap();
    let first = scan_all(&mut conn, &providers).unwrap();
    assert!(first.records > 0);
    let calls = count(&conn, "SELECT COUNT(*) FROM calls");
    // Su «offset» es un cursor de fechas, no un tamaño: no cuenta como encogido ni rotado.
    let again = scan_all(&mut conn, &providers).unwrap();
    assert!(
        again.records < first.records,
        "sin limpiar ni releer entero: {again:?}"
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), calls);
    assert_eq!(
        count(&conn, "SELECT COUNT(*) FROM session_files"),
        count(
            &conn,
            "SELECT COUNT(DISTINCT session_id) FROM session_files"
        )
    );
}

#[test]
fn la_limpieza_no_relee_los_archivos_que_no_le_afectan() {
    let (dir, _a, b) = two_files(false);
    let mut conn = db::open_in_memory().unwrap();
    scan_dir(&mut conn, dir.path());
    fs::remove_file(&b).unwrap();
    let stats = scan_dir(&mut conn, dir.path());
    assert_eq!((stats.files, stats.lines), (1, 0), "a.jsonl no se relee");
    // Con la sesión repartida, a.jsonl sí se relee entero para rehacer la sesión.
    let (dir, _a, b) = two_files(true);
    let mut conn = db::open_in_memory().unwrap();
    scan_dir(&mut conn, dir.path());
    fs::remove_file(&b).unwrap();
    let stats = scan_dir(&mut conn, dir.path());
    assert_eq!((stats.files, stats.lines), (1, 2));
}

#[test]
fn la_limpieza_rehace_los_agregados_de_las_sesiones_afectadas() {
    let (dir, _a, b) = two_files(true);
    let mut conn = db::open_in_memory().unwrap();
    scan_dir(&mut conn, dir.path());
    assert_eq!(count(&conn, "SELECT SUM(calls) FROM daily_stats"), 4);
    fs::remove_file(&b).unwrap();
    scan_dir(&mut conn, dir.path());
    assert_eq!(count(&conn, "SELECT SUM(calls) FROM daily_stats"), 2);
    assert_eq!(count(&conn, "SELECT SUM(uses) FROM tool_stats"), 2);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM session_files"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 1);
}

#[test]
fn borrar_el_original_retira_sus_filas() {
    let (_d, file, p, mut conn) = setup();
    fs::write(&file, line("m1", 1, "2026-09-25T10:00:00Z") + "\n").unwrap();
    scan_all(
        &mut conn,
        &[Box::new(ClaudeCode::with_roots(p.log_roots()))],
    )
    .unwrap();
    fs::remove_file(&file).unwrap();
    scan_all(
        &mut conn,
        &[Box::new(ClaudeCode::with_roots(p.log_roots()))],
    )
    .unwrap();
    // La caché refleja solo los logs presentes (antes, «nada se borra solo»).
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 0);
}

fn scan_listing(conn: &mut Connection, root: &Path, list: &dyn Fn(&Path) -> Entries) -> ScanStats {
    let providers: Vec<Box<dyn Provider>> =
        vec![Box::new(ClaudeCode::with_roots(vec![root.to_path_buf()]))];
    scan(
        &mut Sink { conn, hooks: None },
        &providers,
        1,
        list,
        Retention::FollowLogs,
    )
    .unwrap()
}

#[test]
fn una_carpeta_ilegible_no_retira_los_datos_de_sus_archivos() {
    let (dir, a, _b) = two_dirs();
    let root = dir.path();
    let mut conn = db::open_in_memory().unwrap();
    scan_listing(&mut conn, root, &list_dir);
    let before = dump(&conn);
    assert!(before.contains("a1") && before.contains("b1"), "{before}");

    let stats = scan_listing(&mut conn, root, &failing(vec![root.join("p")]));
    assert_eq!(dump(&conn), before, "subcarpeta ilegible");
    assert_eq!((stats.unreadable, stats.errors), (1, 0));
    let cc = &stats.by_provider["claude-code"];
    assert_eq!((cc.unreadable, cc.files, cc.errors), (1, 1, 0));

    let stats = scan_listing(&mut conn, root, &failing(vec![root.to_path_buf()]));
    assert_eq!(dump(&conn), before, "raíz ilegible");
    assert_eq!(stats.unreadable, 1);

    // Legible otra vez y el log de verdad ya no está: se retira (caché fiel a los logs).
    fs::remove_file(&a).unwrap();
    let stats = scan_listing(&mut conn, root, &list_dir);
    assert_eq!(stats.unreadable, 0);
    assert_eq!(dump(&conn), from_scratch(root));
}

#[test]
fn una_carpeta_ilegible_avisa_con_el_recuento_por_proveedor_sin_la_ruta() {
    let (dir, _a, _b) = two_dirs();
    let root = dir.path();
    let mut conn = db::open_in_memory().unwrap();
    scan_listing(&mut conn, root, &list_dir);
    let one = failing(vec![root.join("p")]);
    let out = crate::telemetry::tests::captured(None, || {
        scan_listing(&mut conn, root, &one);
    });
    assert!(out.contains("carpetas=1"), "{out}");
    let fail = failing(vec![root.join("p"), root.join("q")]);
    let out = crate::telemetry::tests::captured(None, || {
        scan_listing(&mut conn, root, &fail);
    });
    assert!(out.contains("WARN"), "{out}");
    assert!(out.contains("claude-code"), "{out}");
    assert!(out.contains("carpetas=2"), "{out}");
    assert!(!out.contains(&root.display().to_string()), "{out}");
}

/// Fecha de modificación fija: `s` segundos después de una base cualquiera.
fn set_mtime(path: &Path, s: u64) {
    let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_790_294_400 + s);
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(t)
        .unwrap();
}

/// Reescribe `path` en el sitio (misma entrada: en Windows y en Unix conserva la identidad).
fn overwrite(path: &Path, body: &str, mtime: u64) {
    fs::write(path, body).unwrap();
    set_mtime(path, mtime);
}

fn claude_at(p: &ClaudeCode) -> Vec<Box<dyn Provider>> {
    vec![Box::new(ClaudeCode::with_roots(p.log_roots()))]
}

#[test]
fn un_log_sustituido_por_otro_del_mismo_tamano_se_relee() {
    let (_d, file, p, mut conn) = setup();
    let providers = claude_at(&p);
    let (old, new) = (lines(&["m1", "m2"]), lines(&["m3", "m4"]));
    assert_eq!(old.len(), new.len());
    overwrite(&file, &old, 0);
    scan_all(&mut conn, &providers).unwrap();
    overwrite(&file, &new, 60);
    assert_eq!(scan_all(&mut conn, &providers).unwrap().lines, 2);
    assert_eq!(call_ids(&conn), ["m3", "m4"]);
    assert_eq!(dump(&conn), from_scratch(&p.log_roots()[0]));
}

#[test]
fn un_log_sustituido_por_otro_mayor_se_relee_desde_el_principio() {
    let (_d, file, p, mut conn) = setup();
    let providers = claude_at(&p);
    overwrite(&file, &lines(&["m1"]), 0);
    scan_all(&mut conn, &providers).unwrap();
    // Misma fecha: lo delata el tamaño, no el reloj.
    overwrite(&file, &lines(&["m3", "m4", "m5"]), 0);
    assert_eq!(scan_all(&mut conn, &providers).unwrap().lines, 3);
    assert_eq!(call_ids(&conn), ["m3", "m4", "m5"]);
    assert_eq!(dump(&conn), from_scratch(&p.log_roots()[0]));
}

/// Impide abrir `path` mientras viva lo devuelto; `None` si el sistema no deja provocarlo.
#[cfg(windows)]
fn unopenable(path: &Path) -> Option<Box<dyn std::any::Any>> {
    use std::os::windows::fs::OpenOptionsExt;
    let held = File::options().read(true).share_mode(0).open(path).unwrap();
    Some(Box::new(held))
}

#[cfg(unix)]
fn unopenable(path: &Path) -> Option<Box<dyn std::any::Any>> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    // root ignora los permisos: no hay forma de provocar el error.
    File::open(path)
        .is_err()
        .then(|| Box::new(()) as Box<dyn std::any::Any>)
}

#[test]
fn un_log_que_no_se_puede_abrir_no_se_da_por_sustituido() {
    let (_d, file, p, mut conn) = setup();
    let providers = claude_at(&p);
    overwrite(&file, &lines(&["m1"]), 0);
    scan_all(&mut conn, &providers).unwrap();
    overwrite(&file, &lines(&["m1", "m2"]), 60);
    let Some(_held) = unopenable(&file) else {
        return;
    };
    assert_eq!(scan_all(&mut conn, &providers).unwrap().errors, 1);
    assert_eq!(call_ids(&conn), ["m1"]);
}

#[test]
fn la_escritura_incremental_sigue_desde_el_cursor() {
    let (_d, file, p, mut conn) = setup();
    let providers = claude_at(&p);
    overwrite(&file, &lines(&["m1"]), 0);
    scan_all(&mut conn, &providers).unwrap();
    overwrite(&file, &lines(&["m1", "m2"]), 60);
    assert_eq!(
        scan_all(&mut conn, &providers).unwrap().lines,
        1,
        "solo lo añadido"
    );
    assert_eq!(call_ids(&conn), ["m1", "m2"]);
    // Solo cambia la fecha: ni se relee ni se retira nada.
    set_mtime(&file, 120);
    assert_eq!(scan_all(&mut conn, &providers).unwrap().lines, 0);
    assert_eq!(call_ids(&conn), ["m1", "m2"]);
}

fn opencode_from_scratch(root: &Path) -> String {
    let mut conn = db::open_in_memory().unwrap();
    scan_all(&mut conn, &opencode_at(root)).unwrap();
    dump(&conn)
}

#[test]
fn una_sesion_borrada_en_opencode_se_retira() {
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
    scan_all(&mut conn, &providers).unwrap();
    assert_eq!(call_ids(&conn), ["m1", "m2"]);
    let oc = Connection::open(root.join("opencode.db")).unwrap();
    oc.execute_batch(
        "DELETE FROM message WHERE session_id = 's2'; DELETE FROM session WHERE id = 's2';",
    )
    .unwrap();
    drop(oc);
    scan_all(&mut conn, &providers).unwrap();
    assert_eq!(call_ids(&conn), ["m1"]);
    assert_eq!(dump(&conn), opencode_from_scratch(&root));
}

#[test]
fn una_base_de_opencode_restaurada_con_marcas_anteriores_se_relee_de_cero() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let providers = opencode_at(&root);
    opencode_db(&root, &[("s1", "m1", 80, 1790000009000)]);
    let mut conn = db::open_in_memory().unwrap();
    scan_all(&mut conn, &providers).unwrap();
    // Copia anterior: la misma sesión y el mismo mensaje, con otros tokens y marcas antiguas.
    opencode_db(&root, &[("s1", "m1", 40, 1790000003000)]);
    scan_all(&mut conn, &providers).unwrap();
    let out: i64 = conn
        .query_row("SELECT output_tokens FROM calls", [], |r| r.get(0))
        .unwrap();
    assert_eq!(out, 40);
    assert_eq!(dump(&conn), opencode_from_scratch(&root));
}

#[test]
fn una_base_de_opencode_ilegible_no_retira_nada() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let providers = opencode_at(&root);
    opencode_db(&root, &[("s1", "m1", 5, 1790000009000)]);
    let mut conn = db::open_in_memory().unwrap();
    scan_all(&mut conn, &providers).unwrap();
    let before = dump(&conn);
    fs::write(root.join("opencode.db"), "no es una base SQLite").unwrap();
    let stats = scan_all(&mut conn, &providers).unwrap();
    assert_eq!(stats.errors, 1);
    assert_eq!(dump(&conn), before);
}

#[test]
fn opencode_sin_bajas_sigue_desde_el_cursor() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let providers = opencode_at(&root);
    opencode_db(
        &root,
        &[
            ("s1", "m1", 5, 1790000001000),
            ("s2", "m2", 5, 1790000009000),
        ],
    );
    let mut conn = db::open_in_memory().unwrap();
    scan_all(&mut conn, &providers).unwrap();
    let again = scan_all(&mut conn, &providers).unwrap();
    // Solo la ventana de solape (la sesión y el mensaje más recientes), no la base entera.
    assert_eq!(again.records, 3, "{again:?}");
    assert_eq!(call_ids(&conn), ["m1", "m2"]);
}
