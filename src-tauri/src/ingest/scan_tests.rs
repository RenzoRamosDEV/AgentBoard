//! Pruebas de los escaneos: relectura dirigida, rutas sin comprobar, hilos y spans.

use super::*;
use crate::ingest::test_support::*;

/// Proveedor que cuenta qué rutas consulta (`matches`) y qué líneas parsea.
struct Counting {
    inner: ClaudeCode,
    matched: std::sync::Arc<Mutex<Vec<PathBuf>>>,
    parsed: std::sync::Arc<Mutex<Vec<PathBuf>>>,
}

impl Provider for Counting {
    fn id(&self) -> &'static str {
        self.inner.id()
    }
    fn name(&self) -> &'static str {
        self.inner.name()
    }
    fn reset(&self, path: &Path) {
        self.inner.reset(path)
    }
    fn knows(&self, path: &Path) -> bool {
        self.inner.knows(path)
    }
    fn whole_file(&self, path: &Path) -> bool {
        self.inner.whole_file(path)
    }
    fn log_roots(&self) -> Vec<PathBuf> {
        self.inner.log_roots()
    }
    fn matches(&self, path: &Path) -> bool {
        self.matched.lock().unwrap().push(path.to_path_buf());
        self.inner.matches(path)
    }
    fn parse_line(&self, path: &Path, line: &str) -> Result<Vec<Record>> {
        self.parsed.lock().unwrap().push(path.to_path_buf());
        self.inner.parse_line(path, line)
    }
}

#[test]
fn la_relectura_dirigida_solo_mira_el_archivo_crecido() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("p");
    fs::create_dir_all(&p).unwrap();
    let files: Vec<PathBuf> = (0..5).map(|i| p.join(format!("f{i}.jsonl"))).collect();
    for (i, f) in files.iter().enumerate() {
        fs::write(
            f,
            session_line(
                &format!("s{i}"),
                &format!("m{i}"),
                "2026-09-25T10:00:00Z",
                "/h/a",
            ),
        )
        .unwrap();
    }
    let (matched, parsed) = (Default::default(), Default::default());
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(Counting {
        inner: ClaudeCode::with_roots(vec![dir.path().to_path_buf()]),
        matched: std::sync::Arc::clone(&matched),
        parsed: std::sync::Arc::clone(&parsed),
    })];
    let mut conn = db::open_in_memory().unwrap();
    scan_all(&mut conn, &providers).unwrap();
    matched.lock().unwrap().clear();
    parsed.lock().unwrap().clear();
    fs::OpenOptions::new()
        .append(true)
        .open(&files[2])
        .unwrap()
        .write_all(session_line("s2", "m2b", "2026-09-25T10:01:00Z", "/h/a").as_bytes())
        .unwrap();
    let stats = scan_paths(&mut conn, &providers, &paths(&[&files[2]])).unwrap();
    assert_eq!(
        (stats.files, stats.records > 0, stats.full),
        (1, true, false)
    );
    let matched: Vec<PathBuf> = matched.lock().unwrap().clone();
    assert!(matched.iter().all(|m| m == &files[2]), "{matched:?}");
    let parsed: Vec<PathBuf> = parsed.lock().unwrap().clone();
    assert!(
        !parsed.is_empty() && parsed.iter().all(|m| m == &files[2]),
        "{parsed:?}"
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 6);
    assert_eq!(dump(&conn), from_scratch(dir.path()));
}

#[test]
fn la_relectura_dirigida_ignora_rutas_no_reconocidas() {
    let (dir, a, _b) = two_files(false);
    let mut conn = db::open_in_memory().unwrap();
    scan_dir(&mut conn, dir.path());
    let before = dump(&conn);
    let other = dir.path().join("p/notas.txt");
    fs::write(&other, "hola\n").unwrap();
    let outside = std::env::temp_dir().join("agentboard-fuera.jsonl");
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(ClaudeCode::with_roots(vec![dir
        .path()
        .to_path_buf()]))];
    let stats = scan_paths(&mut conn, &providers, &paths(&[&other, &outside])).unwrap();
    assert_eq!((stats.files, stats.records, stats.errors), (0, 0, 0));
    assert_eq!(dump(&conn), before);
    let stats = scan_paths(&mut conn, &providers, &paths(&[&a])).unwrap();
    assert_eq!((stats.files, stats.records), (1, 0), "sin cambios");
    assert!(scan_dir(&mut conn, dir.path()).full);
}

#[test]
fn la_relectura_dirigida_de_un_log_borrado_rotado_o_truncado_deja_lo_mismo_que_desde_cero() {
    let rescan = |conn: &mut Connection, dir: &Path, path: &Path| {
        let providers: Vec<Box<dyn Provider>> =
            vec![Box::new(ClaudeCode::with_roots(vec![dir.to_path_buf()]))];
        scan_paths(conn, &providers, &paths(&[path])).unwrap()
    };
    for shared in [false, true] {
        let (dir, _a, b) = two_files(shared);
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, dir.path());
        fs::remove_file(&b).unwrap();
        rescan(&mut conn, dir.path(), &b);
        assert_eq!(dump(&conn), from_scratch(dir.path()), "borrado {shared}");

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
        rescan(&mut conn, dir.path(), &b);
        assert_eq!(dump(&conn), from_scratch(dir.path()), "rotado {shared}");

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
        fs::write(&b, first).unwrap();
        rescan(&mut conn, dir.path(), &b);
        assert_eq!(dump(&conn), from_scratch(dir.path()), "truncado {shared}");
    }
}

#[test]
fn un_archivo_relacionado_que_tampoco_existe_no_se_intenta_leer() {
    let (dir, a, b) = two_files(true);
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(ClaudeCode::with_roots(vec![dir
        .path()
        .to_path_buf()]))];
    let mut conn = db::open_in_memory().unwrap();
    scan_all(&mut conn, &providers).unwrap();
    fs::remove_file(&a).unwrap();
    fs::remove_file(&b).unwrap();
    let stats = scan_paths(&mut conn, &providers, &paths(&[&a])).unwrap();
    assert_eq!((stats.errors, stats.files), (0, 0));
    scan_paths(&mut conn, &providers, &paths(&[&b])).unwrap();
    assert_eq!(dump(&conn), from_scratch(dir.path()));
}

#[test]
fn el_estado_de_los_archivos_se_carga_una_vez_por_escaneo() {
    let (_d, file, p, mut conn) = setup();
    let dir = file.parent().unwrap();
    for (i, name) in ["a", "b", "c"].iter().enumerate() {
        let id = format!("m{i}");
        fs::write(
            dir.join(format!("{name}.jsonl")),
            line(&id, 1, "2026-09-25T10:00:00Z") + "\n",
        )
        .unwrap();
    }
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(p)];
    let log = db::trace::start(&conn);
    assert_eq!(scan_all(&mut conn, &providers).unwrap().files, 3);
    let selects = db::trace::take(log)
        .into_iter()
        .filter(|e| e.sql.trim_start().starts_with("SELECT") && e.sql.contains("FROM file_state"))
        .count();
    assert_eq!(selects, 1);
}

#[test]
fn hilos_por_defecto_los_del_procesador() {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    assert_eq!(default_threads(), cores);
}

#[test]
fn la_ingesta_emite_spans_de_escaneo_recorrido_archivo_e_insercion() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/claude_code");
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(ClaudeCode::with_roots(vec![root]))];
    let mut conn = db::open_in_memory().unwrap();
    let spans = crate::telemetry::tests::closed_spans(|| {
        scan_all(&mut conn, &providers).unwrap();
    });
    let named = |n: &str| spans.iter().filter(|s| s.name == n).collect::<Vec<_>>();
    let scan = named("scan_all");
    assert_eq!(scan.len(), 1, "{spans:?}");
    assert_eq!(scan[0].num("files"), 2);
    assert!(scan[0].num("records") > 0);
    assert_eq!(scan[0].num("errors"), 0);
    assert_eq!(named("walk").len(), 1, "{spans:?}");
    assert_eq!(named("walk")[0].num("files"), 2);
    let files = named("ingest_file");
    assert_eq!(files.len(), 2, "{spans:?}");
    for f in &files {
        assert!(f.fields.contains_key("ruta"), "{f:?}");
        assert!(
            f.num("bytes") > 0 && f.num("lines") > 0 && f.num("records") > 0,
            "{f:?}"
        );
    }
    assert_eq!(named("ingest.tx").len(), 2, "{spans:?}");
}

/// Comprueba de verdad salvo las rutas de `fail`, que fallan con `kind`.
fn probing(
    fail: Vec<PathBuf>,
    kind: std::io::ErrorKind,
) -> impl Fn(&Path) -> std::io::Result<bool> {
    move |path| {
        if fail.iter().any(|f| f == path) {
            Err(std::io::Error::from(kind))
        } else {
            is_file(path)
        }
    }
}

fn rescan_probing(
    conn: &mut Connection,
    root: &Path,
    given: &[&Path],
    probe: &dyn Fn(&Path) -> std::io::Result<bool>,
) -> ScanStats {
    let providers: Vec<Box<dyn Provider>> =
        vec![Box::new(ClaudeCode::with_roots(vec![root.to_path_buf()]))];
    scan_given(
        &mut Sink { conn, hooks: None },
        &providers,
        &paths(given),
        probe,
        Retention::FollowLogs,
    )
    .unwrap()
}

#[test]
fn la_relectura_dirigida_no_retira_un_log_que_no_pudo_comprobar() {
    for kind in [
        std::io::ErrorKind::PermissionDenied,
        std::io::ErrorKind::Other,
    ] {
        let (dir, a, _b) = two_dirs();
        let root = dir.path();
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, root);
        let before = dump(&conn);
        // Aunque ya no esté, si no se pudo comprobar no se sabe: se conserva.
        fs::remove_file(&a).unwrap();
        let stats = rescan_probing(&mut conn, root, &[&a], &probing(vec![a.clone()], kind));
        assert_eq!(dump(&conn), before, "{kind:?}");
        assert_eq!(
            (stats.unreadable, stats.errors, stats.files),
            (1, 0, 0),
            "{kind:?}"
        );

        // Comprobable otra vez: se retira como cualquier log borrado.
        let stats = rescan_probing(&mut conn, root, &[&a], &is_file);
        assert_eq!(stats.unreadable, 0);
        assert_eq!(dump(&conn), from_scratch(root), "{kind:?}");
    }
}

#[test]
fn la_relectura_dirigida_retira_un_log_que_no_existe() {
    for kind in [
        std::io::ErrorKind::NotFound,
        std::io::ErrorKind::NotADirectory,
    ] {
        let (dir, a, _b) = two_dirs();
        let root = dir.path();
        let mut conn = db::open_in_memory().unwrap();
        scan_dir(&mut conn, root);
        fs::remove_file(&a).unwrap();
        let stats = rescan_probing(&mut conn, root, &[&a], &probing(vec![a.clone()], kind));
        assert_eq!((stats.unreadable, stats.errors), (0, 0), "{kind:?}");
        assert_eq!(dump(&conn), from_scratch(root), "{kind:?}");
    }
}

#[test]
fn la_relectura_dirigida_retira_un_log_que_ya_no_es_un_archivo() {
    let (dir, a, _b) = two_dirs();
    let root = dir.path();
    let mut conn = db::open_in_memory().unwrap();
    scan_dir(&mut conn, root);
    fs::remove_file(&a).unwrap();
    fs::create_dir(&a).unwrap();
    let stats = rescan_probing(&mut conn, root, &[&a], &is_file);
    assert_eq!((stats.unreadable, stats.errors, stats.files), (0, 0, 0));
    assert_eq!(dump(&conn), from_scratch(root));
}

#[test]
fn la_relectura_dirigida_no_cuenta_lo_que_ningun_proveedor_reconoce() {
    let (dir, a, _b) = two_dirs();
    let root = dir.path();
    let mut conn = db::open_in_memory().unwrap();
    scan_dir(&mut conn, root);
    let before = dump(&conn);
    let other = root.join("p/notas.txt");
    let probe = probing(vec![other.clone()], std::io::ErrorKind::PermissionDenied);
    let stats = rescan_probing(&mut conn, root, &[&other, &a], &probe);
    assert_eq!((stats.unreadable, stats.files), (0, 1));
    assert_eq!(dump(&conn), before);
}

#[test]
fn un_archivo_relacionado_que_no_se_pudo_comprobar_se_relee_despues() {
    let (dir, a, b) = two_files(true);
    let root = dir.path();
    let mut conn = db::open_in_memory().unwrap();
    scan_dir(&mut conn, root);
    // `a` encoge: su sesión se rehace y `b`, que la comparte, tendría que releerse.
    fs::write(
        &a,
        session_line("s1", "a1", "2026-09-25T10:00:00Z", "/h/uno"),
    )
    .unwrap();
    let probe = probing(vec![b.clone()], std::io::ErrorKind::PermissionDenied);
    let stats = rescan_probing(&mut conn, root, &[&a], &probe);
    assert_eq!((stats.unreadable, stats.errors), (1, 0));
    rescan_probing(&mut conn, root, &[&b], &is_file);
    assert_eq!(dump(&conn), from_scratch(root));
}

#[test]
fn la_relectura_dirigida_avisa_de_lo_que_no_pudo_comprobar_sin_la_ruta() {
    let (dir, a, b) = two_dirs();
    let root = dir.path();
    let mut conn = db::open_in_memory().unwrap();
    scan_dir(&mut conn, root);
    let probe = probing(
        vec![a.clone(), b.clone()],
        std::io::ErrorKind::PermissionDenied,
    );
    let out = crate::telemetry::tests::captured(None, || {
        rescan_probing(&mut conn, root, &[&a, &b], &probe);
    });
    assert!(out.contains("WARN"), "{out}");
    assert!(out.contains("archivos=2"), "{out}");
    assert!(!out.contains(&root.display().to_string()), "{out}");
    let out = crate::telemetry::tests::captured(None, || {
        rescan_probing(&mut conn, root, &[&a, &b], &is_file);
    });
    assert!(!out.contains("WARN"), "{out}");
}
