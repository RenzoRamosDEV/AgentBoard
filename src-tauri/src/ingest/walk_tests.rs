//! Pruebas del recorrido de carpetas ilegibles.

use super::*;
use crate::ingest::test_support::*;

/// `raiz/a/x.jsonl`, `raiz/b/y.jsonl` y `raiz/z.jsonl`.
fn tree() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("raiz");
    for sub in ["a", "b"] {
        fs::create_dir_all(root.join(sub)).unwrap();
    }
    for f in ["a/x.jsonl", "b/y.jsonl", "z.jsonl"] {
        fs::write(root.join(f), "").unwrap();
    }
    (dir, root)
}

#[test]
fn el_recorrido_sin_errores_no_anota_carpetas() {
    let (_d, root) = tree();
    let w = walk_with(&root, &list_dir);
    assert_eq!(
        w.files,
        vec![
            root.join("a").join("x.jsonl"),
            root.join("b").join("y.jsonl"),
            root.join("z.jsonl")
        ]
    );
    assert!(w.unreadable.is_empty());
}

#[test]
fn el_recorrido_anota_la_subcarpeta_que_no_pudo_leer_y_sigue_con_el_resto() {
    let (_d, root) = tree();
    let w = walk_with(&root, &failing(vec![root.join("a")]));
    assert_eq!(
        w.files,
        vec![root.join("b").join("y.jsonl"), root.join("z.jsonl")]
    );
    assert_eq!(w.unreadable, vec![root.join("a")]);
}

#[test]
fn el_recorrido_anota_la_raiz_que_no_pudo_leer() {
    let (_d, root) = tree();
    let w = walk_with(&root, &failing(vec![root.clone()]));
    assert_eq!(
        w,
        Walk {
            files: vec![],
            unreadable: vec![root]
        }
    );
}

#[test]
fn una_entrada_ilegible_deja_incompleta_su_carpeta() {
    let root = PathBuf::from("raiz");
    let file = root.join("x.jsonl");
    let list = |dir: &Path| -> Entries {
        assert_eq!(dir, Path::new("raiz"));
        Ok(vec![
            Ok((PathBuf::from("raiz").join("x.jsonl"), Kind::File)),
            Err(denied()),
        ])
    };
    let w = walk_with(&root, &list);
    assert_eq!(
        w,
        Walk {
            files: vec![file],
            unreadable: vec![root]
        }
    );
}

#[test]
fn una_raiz_o_subcarpeta_que_no_existe_no_es_ilegible() {
    let (d, root) = tree();
    let missing = walk_with(&d.path().join("no-existe"), &list_dir);
    assert_eq!(missing, Walk::default());
    // Un archivo donde se esperaba una carpeta tampoco: no hay nada que leer.
    let not_dir = walk_with(&root.join("z.jsonl"), &list_dir);
    assert_eq!(not_dir, Walk::default());
    // Una subcarpeta borrada entre listar su padre y leerla.
    let gone = |dir: &Path| -> Entries {
        if dir == Path::new("raiz") {
            Ok(vec![Ok((PathBuf::from("raiz").join("ida"), Kind::Dir))])
        } else {
            Err(std::io::Error::from(std::io::ErrorKind::NotFound))
        }
    };
    assert_eq!(walk_with(Path::new("raiz"), &gone), Walk::default());
}
