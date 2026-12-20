use super::*;
use crate::db;
use crate::queries::{self, testdata, Filter};
use crate::sessions;

fn p(root: &str, name: &str) -> Project {
    Project {
        root: root.into(),
        name: name.into(),
    }
}

fn m(from: &str, into: &str) -> ProjectMerge {
    let name = |root: &str| root.rsplit(['/', '\\']).next().unwrap_or(root).to_string();
    ProjectMerge {
        from: from.into(),
        from_name: name(from),
        into: into.into(),
        into_name: name(into),
    }
}

fn known() -> Vec<Project> {
    vec![p("/a", "a"), p("/b", "b"), p("/c", "c"), p("/d", "d")]
}

fn roots(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

mod fusionar {
    use super::*;

    #[test]
    fn fusiona_varios_en_el_principal_con_sus_nombres() {
        let known = vec![p("/a", "principal"), p("/b", "wt-b"), p("/c", "wt-c")];
        let got = merge(&[], &known, "/a", &roots(&["/b", "/c"])).unwrap();
        assert_eq!(
            got,
            vec![
                ProjectMerge {
                    from: "/b".into(),
                    from_name: "wt-b".into(),
                    into: "/a".into(),
                    into_name: "principal".into(),
                },
                ProjectMerge {
                    from: "/c".into(),
                    from_name: "wt-c".into(),
                    into: "/a".into(),
                    into_name: "principal".into(),
                },
            ]
        );
    }

    #[test]
    fn conserva_las_fusiones_anteriores() {
        let got = merge(&[m("/d", "/c")], &known(), "/a", &roots(&["/b"])).unwrap();
        assert_eq!(got, vec![m("/d", "/c"), m("/b", "/a")]);
    }

    #[test]
    fn sin_proyectos_que_fusionar_es_error() {
        assert_eq!(merge(&[], &known(), "/a", &[]), Err(MergeError::Empty));
    }

    #[test]
    fn los_repetidos_cuentan_una_vez() {
        let got = merge(&[], &known(), "/a", &roots(&["/b", "/b"])).unwrap();
        assert_eq!(got, vec![m("/b", "/a")]);
    }

    #[test]
    fn un_proyecto_no_se_fusiona_consigo_mismo() {
        assert_eq!(
            merge(&[], &known(), "/a", &roots(&["/b", "/a"])),
            Err(MergeError::SelfMerge)
        );
    }

    #[test]
    fn consigo_mismo_aunque_cambie_la_grafia_de_windows() {
        let known = vec![p(r"C:\Repo", "Repo"), p(r"C:\Repo-wt", "Repo-wt")];
        assert_eq!(
            merge(&[], &known, r"C:\Repo", &roots(&["c:/repo/"])),
            Err(MergeError::SelfMerge)
        );
    }

    #[test]
    fn usa_la_grafia_conocida_de_las_rutas_de_windows() {
        let known = vec![p(r"C:\Repo", "Repo"), p(r"C:\Repo-wt", "Repo-wt")];
        let got = merge(&[], &known, "c:/repo", &roots(&["c:/REPO-WT/"])).unwrap();
        assert_eq!(got[0].from, r"C:\Repo-wt");
        assert_eq!(got[0].into, r"C:\Repo");
    }

    #[test]
    fn rechaza_proyectos_desconocidos() {
        assert_eq!(
            merge(&[], &known(), "/x", &roots(&["/b"])),
            Err(MergeError::Unknown("/x".into()))
        );
        assert_eq!(
            merge(&[], &known(), "/a", &roots(&["/b", "/y"])),
            Err(MergeError::Unknown("/y".into()))
        );
    }

    #[test]
    fn las_sesiones_sin_proyecto_no_se_fusionan() {
        assert_eq!(
            merge(&[], &known(), "/a", &roots(&[""])),
            Err(MergeError::Unknown("".into()))
        );
        assert_eq!(
            merge(&[], &known(), "", &roots(&["/a"])),
            Err(MergeError::Unknown("".into()))
        );
    }

    #[test]
    fn el_principal_no_puede_estar_fusionado_en_otro() {
        assert_eq!(
            merge(&[m("/a", "/c")], &known(), "/a", &roots(&["/b"])),
            Err(MergeError::Chain("/a".into()))
        );
    }

    #[test]
    fn un_proyecto_ya_fusionado_no_se_vuelve_a_fusionar() {
        assert_eq!(
            merge(&[m("/b", "/c")], &known(), "/a", &roots(&["/b"])),
            Err(MergeError::AlreadyMerged("/b".into()))
        );
    }

    #[test]
    fn fusionar_un_principal_lleva_tambien_lo_suyo_sin_cadenas() {
        let got = merge(&[m("/a", "/b")], &known(), "/c", &roots(&["/b"])).unwrap();
        assert_eq!(got, vec![m("/a", "/c"), m("/b", "/c")]);
        assert_eq!(validate(&got), Ok(()));
    }

    #[test]
    fn el_mensaje_de_error_nombra_el_proyecto() {
        assert_eq!(
            MergeError::AlreadyMerged("/b".into()).to_string(),
            "/b ya está fusionado en otro proyecto"
        );
    }
}

mod separar {
    use super::*;

    #[test]
    fn quita_solo_esa_fusion() {
        let got = separate(&[m("/b", "/a"), m("/c", "/a")], "/b").unwrap();
        assert_eq!(got, vec![m("/c", "/a")]);
    }

    #[test]
    fn reconoce_la_ruta_con_otra_grafia_de_windows() {
        let current = vec![m(r"C:\Wt", r"C:\Repo")];
        assert_eq!(separate(&current, "c:/wt/").unwrap(), vec![]);
    }

    #[test]
    fn lo_no_fusionado_es_error() {
        assert_eq!(
            separate(&[m("/b", "/a")], "/a"),
            Err(MergeError::NotMerged("/a".into()))
        );
        assert_eq!(separate(&[], "/b"), Err(MergeError::NotMerged("/b".into())));
    }
}

mod validar {
    use super::*;

    #[test]
    fn sin_fusiones_o_de_un_nivel_es_valido() {
        assert_eq!(validate(&[]), Ok(()));
        assert_eq!(validate(&[m("/b", "/a"), m("/c", "/a")]), Ok(()));
    }

    #[test]
    fn rechaza_consigo_mismo_cadenas_y_repetidos() {
        assert_eq!(validate(&[m("/a", "/a")]), Err(MergeError::SelfMerge));
        assert_eq!(
            validate(&[m("/a", "/b"), m("/b", "/c")]),
            Err(MergeError::Chain("/b".into()))
        );
        assert_eq!(
            validate(&[m("/b", "/a"), m("/b", "/c")]),
            Err(MergeError::AlreadyMerged("/b".into()))
        );
    }
}

mod resolver {
    use super::*;

    #[test]
    fn lo_no_fusionado_es_su_propia_raiz() {
        assert_eq!(resolve(&[m("/b", "/a")], "/c"), "/c");
        assert_eq!(resolve(&[], "/c"), "/c");
    }

    #[test]
    fn lo_fusionado_va_al_principal() {
        assert_eq!(resolve(&[m("/c", "/x"), m("/b", "/a")], "/b"), "/a");
    }

    #[test]
    fn ignora_grafia_y_mayusculas_en_windows_pero_no_en_posix() {
        assert_eq!(resolve(&[m(r"C:\Wt", r"C:\Repo")], "c:/WT"), r"C:\Repo");
        assert_eq!(
            resolve(&[m("/home/Wt", "/home/repo")], "/home/wt"),
            "/home/wt"
        );
    }

    #[test]
    fn una_cadena_editada_a_mano_se_sigue_hasta_el_final() {
        assert_eq!(resolve(&[m("/a", "/b"), m("/b", "/c")], "/a"), "/c");
    }

    #[test]
    fn un_ciclo_editado_a_mano_deja_el_proyecto_como_esta() {
        let cycle = [m("/a", "/b"), m("/b", "/a")];
        assert_eq!(resolve(&cycle, "/a"), "/a");
        assert_eq!(resolve(&[m("/a", "/a")], "/a"), "/a");
    }
}

mod en_la_cache {
    use super::*;

    /// `web` (/w, id 1: s1 y s3) y `api` (/a, id 2: s2), más un worktree de web (/w/child, id 3).
    fn seeded() -> Connection {
        let conn = db::open_in_memory().unwrap();
        db::set_cache_tz(&conn, "UTC").unwrap();
        testdata::seed(&conn);
        conn
    }

    fn api_into_web() -> Vec<ProjectMerge> {
        vec![ProjectMerge {
            from: "/a".into(),
            from_name: "api".into(),
            into: "/w".into(),
            into_name: "web".into(),
        }]
    }

    type Golden = (
        Vec<queries::ProjectRow>,
        Vec<queries::BreakdownRow>,
        Vec<sessions::ProjectSummary>,
    );

    fn golden(conn: &Connection) -> Golden {
        let all = Filter::default();
        (
            queries::list_projects(conn, &all).unwrap(),
            queries::breakdown(conn, &all, "project").unwrap(),
            sessions::list_projects(conn, &all).unwrap(),
        )
    }

    fn cost(conn: &Connection, projects: Option<Vec<i64>>) -> f64 {
        let f = Filter {
            projects,
            ..Default::default()
        };
        queries::summary(conn, &f, 0).unwrap().cost_usd
    }

    #[test]
    fn la_fusion_suma_el_proyecto_al_principal_en_todas_las_vistas() {
        let conn = seeded();
        let (projects, breakdown, summaries) = golden(&conn);
        assert!(apply(&conn, &api_into_web()).unwrap());
        let (merged, merged_breakdown, merged_summaries) = golden(&conn);

        assert_eq!(merged.len(), 1);
        assert_eq!((merged[0].id, merged[0].name.as_str()), (1, "web"));
        assert_eq!(merged[0].cwd, "/w");
        let total: f64 = projects.iter().map(|r| r.cost_usd).sum();
        assert!((merged[0].cost_usd - total).abs() < 1e-9);
        assert_eq!(
            merged[0].calls,
            projects.iter().map(|r| r.calls).sum::<i64>()
        );

        assert_eq!(merged_breakdown.len(), 1);
        assert_eq!(merged_breakdown[0].key, "/w");
        assert_eq!(
            merged_breakdown[0].sessions,
            breakdown.iter().map(|r| r.sessions).sum::<i64>()
        );

        assert_eq!(merged_summaries.len(), 1);
        assert_eq!(merged_summaries[0].name, "web");
        assert_eq!(
            merged_summaries[0].sessions,
            summaries.iter().map(|r| r.sessions).sum::<i64>()
        );
    }

    #[test]
    fn separar_devuelve_exactamente_lo_de_antes() {
        let conn = seeded();
        let before = golden(&conn);
        apply(&conn, &api_into_web()).unwrap();
        assert!(apply(&conn, &[]).unwrap());
        assert_eq!(golden(&conn), before);
        type Stored = (i64, String, String, Option<String>, Option<String>);
        let rows: Vec<Stored> = conn
            .prepare("SELECT id, name, repo_root, own_root, own_name FROM projects ORDER BY id")
            .unwrap()
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            rows,
            vec![
                (1, "web".into(), "/w".into(), None, None),
                (2, "api".into(), "/a".into(), None, None),
            ]
        );
    }

    #[test]
    fn aplicar_lo_mismo_otra_vez_no_cambia_nada() {
        let conn = seeded();
        assert!(!apply(&conn, &[]).unwrap());
        assert!(apply(&conn, &api_into_web()).unwrap());
        assert!(!apply(&conn, &api_into_web()).unwrap());
    }

    #[test]
    fn filtrar_por_el_id_fusionado_o_el_principal_da_el_grupo_entero() {
        let conn = seeded();
        let (web, api, all) = (
            cost(&conn, Some(vec![1])),
            cost(&conn, Some(vec![2])),
            cost(&conn, None),
        );
        assert!(web > 0.0 && api > 0.0);
        apply(&conn, &api_into_web()).unwrap();
        assert!((cost(&conn, Some(vec![2])) - all).abs() < 1e-9);
        assert!((cost(&conn, Some(vec![1])) - all).abs() < 1e-9);
        apply(&conn, &[]).unwrap();
        assert!((cost(&conn, Some(vec![2])) - api).abs() < 1e-9);
    }

    #[test]
    fn el_id_del_grupo_es_el_del_principal_aunque_el_fusionado_sea_menor() {
        let conn = seeded();
        let web_into_api = vec![ProjectMerge {
            from: "/w".into(),
            from_name: "web".into(),
            into: "/a".into(),
            into_name: "api".into(),
        }];
        apply(&conn, &web_into_api).unwrap();
        let rows = queries::list_projects(&conn, &Filter::default()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].id, rows[0].name.as_str(), rows[0].cwd.as_str()),
            (2, "api", "/a")
        );
    }

    #[test]
    fn sin_filas_del_principal_el_grupo_toma_el_nombre_guardado() {
        let conn = seeded();
        let into_gone = vec![ProjectMerge {
            from: "/a".into(),
            from_name: "api".into(),
            into: "/borrado".into(),
            into_name: "borrado".into(),
        }];
        apply(&conn, &into_gone).unwrap();
        let rows = queries::list_projects(&conn, &Filter::default()).unwrap();
        let gone = rows.iter().find(|r| r.cwd == "/borrado").unwrap();
        assert_eq!((gone.id, gone.name.as_str()), (2, "borrado"));
    }

    #[test]
    fn el_principal_conserva_la_grafia_de_la_cache() {
        let conn = db::open_in_memory().unwrap();
        conn.execute_batch(
            r"INSERT INTO projects (id,name,cwd,repo_root) VALUES
                (1,'Repo','c:\repo','C:\Repo'),(2,'Wt','c:\wt','C:\Wt');",
        )
        .unwrap();
        apply(&conn, &[m("c:/wt", "c:/REPO")]).unwrap();
        let root: String = conn
            .query_row("SELECT repo_root FROM projects WHERE id = 2", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(root, r"C:\Repo");
    }

    #[test]
    fn los_proyectos_conocidos_son_los_de_la_ingesta_aunque_haya_fusiones() {
        let conn = seeded();
        let before = known_projects(&conn).unwrap();
        assert_eq!(before, vec![p("/a", "api"), p("/w", "web")]);
        apply(&conn, &api_into_web()).unwrap();
        assert_eq!(known_projects(&conn).unwrap(), before);
    }
}

mod en_los_ajustes {
    use super::*;
    use crate::settings::{self, Settings};

    fn path() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cfg").join("settings.json");
        (dir, path)
    }

    #[test]
    fn un_archivo_sin_fusiones_se_lee_sin_ninguna() {
        let (_d, path) = path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"language":"fr"}"#).unwrap();
        assert_eq!(settings::load_from(&path).project_merges, vec![]);
    }

    #[test]
    fn fusionar_y_separar_persisten_al_reabrir_y_conservan_lo_demas() {
        let (_d, path) = path();
        settings::save_to(
            &path,
            &Settings {
                language: "pt".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let saved = save_merge(&path, &known(), "/a", &roots(&["/b", "/c"])).unwrap();
        assert_eq!(saved, vec![m("/b", "/a"), m("/c", "/a")]);
        let reopened = settings::load_from(&path);
        assert_eq!(reopened.project_merges, saved);
        assert_eq!(reopened.language, "pt");

        let left = save_separation(&path, "/b").unwrap();
        assert_eq!(left, vec![m("/c", "/a")]);
        assert_eq!(settings::load_from(&path).project_merges, left);
    }

    #[test]
    fn una_fusion_rechazada_no_toca_el_archivo() {
        let (_d, path) = path();
        save_merge(&path, &known(), "/a", &roots(&["/b"])).unwrap();
        let before = std::fs::read(&path).unwrap();
        let error = save_merge(&path, &known(), "/a", &roots(&["/a"])).unwrap_err();
        assert_eq!(error.to_string(), MergeError::SelfMerge.to_string());
        assert!(save_separation(&path, "/c").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn guardar_unos_ajustes_con_fusiones_invalidas_se_rechaza() {
        let (_d, path) = path();
        let invalid = Settings {
            project_merges: vec![m("/a", "/b"), m("/b", "/c")],
            ..Default::default()
        };
        assert!(settings::save_to(&path, &invalid).is_err());
        assert!(!path.exists());
    }
}
