//! Pruebas de la tubería: lotes, ventana de lectores y recuento de errores por proveedor.

use super::*;
use crate::ingest::test_support::*;

#[test]
fn un_lote_se_confirma_a_las_5000_filas_o_a_los_200_ms() {
    use std::time::Duration;
    let ms = Duration::from_millis;
    assert!(!batch_full(4_999, ms(199)));
    assert!(batch_full(5_000, ms(0)));
    assert!(batch_full(5_001, ms(0)));
    assert!(batch_full(1, ms(200)));
    assert!(batch_full(0, ms(201)));
}

#[cfg(unix)]
#[test]
fn archivo_ilegible_entre_validos_cuenta_un_error_y_el_resto_se_importa() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, file, p, mut conn) = setup();
    let dir = file.parent().unwrap();
    for (i, name) in ["a", "b", "c"].iter().enumerate() {
        fs::write(
            dir.join(format!("{name}.jsonl")),
            line(&format!("m{i}"), 1, "2026-09-25T10:00:00Z") + "\n",
        )
        .unwrap();
    }
    let bad = dir.join("b.jsonl");
    fs::set_permissions(&bad, fs::Permissions::from_mode(0o000)).unwrap();
    if File::open(&bad).is_ok() {
        return; // root ignora los permisos
    }
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(p)];
    let mut stats = ScanStats::default();
    let out = crate::telemetry::tests::captured(None, || {
        stats = scan_all_with_threads(&mut conn, &providers, 4).unwrap();
    });
    assert_eq!((stats.files, stats.errors), (2, 1));
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM calls"), 2);
    assert!(out.contains(&bad.display().to_string()), "{out}");
}

#[test]
fn un_fallo_al_escribir_deshace_solo_ese_archivo() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.log"), "ok a1\n").unwrap();
    fs::write(dir.path().join("b.log"), "ok b1\nhuerfana b2\n").unwrap();
    fs::write(dir.path().join("c.log"), "ok c1\n").unwrap();
    let mut conn = db::open_in_memory().unwrap();
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake(dir.path().to_path_buf()))];
    let stats = scan_all_with_threads(&mut conn, &providers, 2).unwrap();
    assert_eq!((stats.files, stats.errors), (2, 1));
    let ids: Vec<String> = conn
        .prepare("SELECT message_id FROM calls ORDER BY 1")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(ids, ["a1", "c1"]);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM file_state"), 2);
}

#[test]
fn cada_proveedor_lleva_sus_archivos_sus_errores_y_el_tipo_del_ultimo() {
    use crate::sources::{ErrorKind, ProviderScan};
    let dir = tempfile::tempdir().unwrap();
    let (cc, fk) = (dir.path().join("cc"), dir.path().join("fk"));
    fs::create_dir_all(&cc).unwrap();
    fs::create_dir_all(&fk).unwrap();
    fs::write(
        cc.join("a.jsonl"),
        session_line("s1", "a1", "2026-09-25T10:00:00Z", "/h/uno"),
    )
    .unwrap();
    fs::write(
        cc.join("b.jsonl"),
        session_line("s2", "b1", "2026-09-25T11:00:00Z", "/h/dos"),
    )
    .unwrap();
    fs::write(fk.join("a.log"), "ok a1\n").unwrap();
    fs::write(fk.join("b.log"), "ok b1\nhuerfana b2\n").unwrap();
    let mut conn = db::open_in_memory().unwrap();
    let providers: Vec<Box<dyn Provider>> = vec![
        Box::new(ClaudeCode::with_roots(vec![cc])),
        Box::new(Fake(fk)),
    ];
    let expected = |stats: &ScanStats| {
        assert_eq!(
            stats.by_provider.get("claude-code"),
            Some(&ProviderScan {
                files: 2,
                ..Default::default()
            })
        );
        assert_eq!(
            stats.by_provider.get("fake"),
            Some(&ProviderScan {
                files: 1,
                errors: 1,
                unreadable: 0,
                last_error: Some(ErrorKind::Other),
            })
        );
    };
    let stats = scan_all_with_threads(&mut conn, &providers, 2).unwrap();
    assert_eq!((stats.files, stats.errors), (3, 1));
    expected(&stats);
    // Sin cambios: los archivos que no se abren cuentan igual.
    expected(&scan_all_with_threads(&mut conn, &providers, 2).unwrap());
}

#[test]
fn un_proveedor_sin_archivos_no_aparece_en_el_recuento() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open_in_memory().unwrap();
    let stats = scan_dir(&mut conn, dir.path());
    assert!(stats.by_provider.is_empty(), "{:?}", stats.by_provider);
}

#[test]
fn una_relectura_dirigida_tambien_cuenta_por_proveedor() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("b.log");
    fs::write(&bad, "huerfana b2\n").unwrap();
    let mut conn = db::open_in_memory().unwrap();
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(Fake(dir.path().to_path_buf()))];
    let stats = scan_paths(&mut conn, &providers, &BTreeSet::from([bad])).unwrap();
    assert!(!stats.full);
    assert_eq!(stats.by_provider.get("fake").map(|p| p.errors), Some(1));
}

#[test]
fn la_ventana_retiene_a_los_lectores_adelantados() {
    use std::sync::mpsc::channel;
    use std::time::Duration;
    let window = std::sync::Arc::new(Window::new(2));
    assert!(
        window.wait_for(0) && window.wait_for(1),
        "dentro de la ventana"
    );
    let (tx, rx) = channel();
    let w = window.clone();
    let reader = std::thread::spawn(move || tx.send(w.wait_for(2)).unwrap());
    assert!(
        rx.recv_timeout(Duration::from_millis(200)).is_err(),
        "el archivo 2 espera a que se recoja el 0"
    );
    window.advance(1);
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(true));
    reader.join().unwrap();

    let (tx, rx) = channel();
    let w = window.clone();
    let reader = std::thread::spawn(move || tx.send(w.wait_for(10)).unwrap());
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    window.close();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5)),
        Ok(false),
        "cerrada: no se lee más"
    );
    reader.join().unwrap();
    assert!(!window.wait_for(0), "tras cerrar, nada");
}

#[cfg(unix)]
#[test]
fn archivo_ilegible_avisa_con_la_ruta_sin_configurar_nada() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, file, p, mut conn) = setup();
    fs::write(&file, line("m1", 1, "2026-09-25T10:00:00Z") + "\n").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    if File::open(&file).is_ok() {
        return; // root ignora los permisos: no hay forma de provocar el error
    }
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(p)];
    let mut stats = ScanStats::default();
    let out = crate::telemetry::tests::captured(None, || {
        stats = scan_all(&mut conn, &providers).unwrap();
    });
    assert_eq!(stats.errors, 1);
    assert!(out.contains("WARN"), "{out}");
    assert!(out.contains(&file.display().to_string()), "{out}");
    assert!(out.contains("error leyendo"), "{out}");
}
