//! El Resumen en una sola petición: los apartados que lee la pantalla (y el periodo anterior de
//! la comparación) en una transacción de lectura, para que vean el mismo estado de los datos, con
//! `turn_stats` calculado una vez y compartido por `activity` y `activity_daily`.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use crate::ingest_thread::DataGeneration;
use crate::insights::{self, ActivityDay, ActivityReport};
use crate::queries::{self, BreakdownRow, Filter, Point, SeriesPoint, Summary};
use crate::result_cache::{key_at_minute, ResultCache};
use anyhow::Result;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Un apartado del Resumen; en JSON, el nombre de su campo en `DashboardSnapshot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Section {
    Summary,
    Agents,
    Daily,
    Hourly,
    DailyByAgent,
    DailyByModel,
    DailyByProject,
    DailyByTool,
    Month,
    Projects,
    Branches,
    Models,
    Activity,
    ActivityDaily,
    Tools,
    Commands,
    Skills,
    Mcp,
    AgentTypes,
    Prev,
}

impl Section {
    pub const ALL: [Section; 20] = [
        Section::Summary,
        Section::Agents,
        Section::Daily,
        Section::Hourly,
        Section::DailyByAgent,
        Section::DailyByModel,
        Section::DailyByProject,
        Section::DailyByTool,
        Section::Month,
        Section::Projects,
        Section::Branches,
        Section::Models,
        Section::Activity,
        Section::ActivityDaily,
        Section::Tools,
        Section::Commands,
        Section::Skills,
        Section::Mcp,
        Section::AgentTypes,
        Section::Prev,
    ];
}

/// Lo que pide una pantalla del Resumen: el filtro, la zona de la interfaz, el inicio del mes en
/// curso (lo calcula la interfaz en su hora local), si las series por proyecto van por rama (un
/// solo proyecto elegido), el periodo anterior de la comparación y los apartados que lee.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardRequest {
    pub filter: Filter,
    pub tz: String,
    pub month_from: i64,
    #[serde(default)]
    pub branch_view: bool,
    #[serde(default)]
    pub previous: Option<Filter>,
    /// Ordenados y sin repetir, así la clave de la caché no depende del orden de la petición.
    pub sections: BTreeSet<Section>,
}

/// Periodo anterior de la comparación.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviousSnapshot {
    pub summary: Summary,
    pub daily: Vec<Point>,
    pub projects: Vec<BreakdownRow>,
}

/// Los apartados pedidos del Resumen, con los mismos tipos que sus comandos sueltos; los no
/// pedidos no se calculan ni viajan.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSnapshot {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<Summary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agents: Option<Vec<BreakdownRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily: Option<Vec<Point>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hourly: Option<Vec<Point>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily_by_agent: Option<Vec<SeriesPoint>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily_by_model: Option<Vec<SeriesPoint>>,
    /// Por proyecto, o por rama con `branch_view`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily_by_project: Option<Vec<SeriesPoint>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily_by_tool: Option<Vec<SeriesPoint>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub month: Option<Vec<Point>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projects: Option<Vec<BreakdownRow>>,
    /// Solo con `branch_view`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branches: Option<Vec<BreakdownRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<BreakdownRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity: Option<ActivityReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity_daily: Option<Vec<ActivityDay>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<BreakdownRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commands: Option<Vec<BreakdownRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skills: Option<Vec<BreakdownRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp: Option<Vec<BreakdownRow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_types: Option<Vec<BreakdownRow>>,
    /// Solo con `previous`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prev: Option<PreviousSnapshot>,
}

#[tracing::instrument(level = "debug", skip_all)]
pub fn dashboard(conn: &Connection, req: &DashboardRequest, now: i64) -> Result<DashboardSnapshot> {
    dashboard_with(conn, req, now, &mut || {})
}

/// `Some` con el apartado calculado si `on`; sin consultar nada si no.
fn when<T>(on: bool, compute: impl FnOnce() -> Result<T>) -> Result<Option<T>> {
    on.then(compute).transpose()
}

/// `dashboard` llamando a `between` entre apartados (los tests confirman lotes ahí).
fn dashboard_with(
    conn: &Connection,
    req: &DashboardRequest,
    now: i64,
    between: &mut dyn FnMut(),
) -> Result<DashboardSnapshot> {
    // Una transacción de lectura: todos los apartados ven el mismo estado confirmado.
    let tx = conn.unchecked_transaction()?;
    let (f, tz) = (&req.filter, req.tz.as_str());
    let wants = |s: Section| req.sections.contains(&s);
    let project_key = if req.branch_view { "branch" } else { "project" };
    let by = |on: Section, key: &str| when(wants(on), || queries::breakdown(&tx, f, key));
    let series = |on: Section, filter: &Filter, bucket: &str| {
        when(wants(on), || queries::timeseries(&tx, filter, bucket, tz))
    };
    let series_by =
        |on: Section, key: &str| when(wants(on), || queries::timeseries_by(&tx, f, key, tz));
    let month = Filter {
        from: Some(req.month_from),
        to: None,
        ..f.clone()
    };
    let summary = when(wants(Section::Summary), || queries::summary(&tx, f, now))?;
    between();
    let agents = by(Section::Agents, "agent")?;
    between();
    let daily = series(Section::Daily, f, "day")?;
    let hourly = series(Section::Hourly, f, "hour")?;
    between();
    let daily_by_agent = series_by(Section::DailyByAgent, "agent")?;
    let daily_by_model = series_by(Section::DailyByModel, "model")?;
    let daily_by_project = series_by(Section::DailyByProject, project_key)?;
    let daily_by_tool = series_by(Section::DailyByTool, "tool")?;
    between();
    let month = series(Section::Month, &month, "day")?;
    let projects = by(Section::Projects, "project")?;
    let branches = when(wants(Section::Branches) && req.branch_view, || {
        queries::breakdown(&tx, f, "branch")
    })?;
    let models = by(Section::Models, "model")?;
    between();
    // `turn_stats` una sola vez para los dos apartados de actividad, y solo si se pide alguno.
    let turns = when(
        wants(Section::Activity) || wants(Section::ActivityDaily),
        || insights::turn_stats(&tx, f),
    )?;
    let (activity, activity_daily) = match &turns {
        Some(turns) => (
            when(wants(Section::Activity), || {
                insights::activity_from(&tx, f, turns)
            })?,
            when(wants(Section::ActivityDaily), || {
                insights::activity_daily_from(&tx, f, tz, turns)
            })?,
        ),
        None => (None, None),
    };
    drop(turns);
    between();
    let tools = by(Section::Tools, "tool")?;
    let commands = by(Section::Commands, "command")?;
    let skills = by(Section::Skills, "skill")?;
    let mcp = by(Section::Mcp, "mcp")?;
    let agent_types = by(Section::AgentTypes, "agent_type")?;
    let prev = match (&req.previous, wants(Section::Prev)) {
        (Some(p), true) => Some(PreviousSnapshot {
            summary: queries::summary(&tx, p, now)?,
            daily: queries::timeseries(&tx, p, "day", tz)?,
            projects: queries::breakdown(&tx, p, project_key)?,
        }),
        _ => None,
    };
    tx.commit()?;
    Ok(DashboardSnapshot {
        summary,
        agents,
        daily,
        hourly,
        daily_by_agent,
        daily_by_model,
        daily_by_project,
        daily_by_tool,
        month,
        projects,
        branches,
        models,
        activity,
        activity_daily,
        tools,
        commands,
        skills,
        mcp,
        agent_types,
        prev,
    })
}

/// El snapshot a través de la caché de resultados: la cabecera depende del minuto (ritmo de la
/// última hora), así que la clave también.
pub fn cached(
    cache: &ResultCache,
    generation: &DataGeneration,
    req: &DashboardRequest,
    now: i64,
    compute: impl FnOnce() -> Result<DashboardSnapshot>,
) -> Result<Arc<DashboardSnapshot>> {
    cache.get_or_compute(generation, key_at_minute("snapshot", req, now), compute)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn call(conn: &Connection, id: &str, ts: i64) {
        conn.execute(
            "INSERT INTO calls (message_id, session_id, ts, model, input_tokens, output_tokens)
             VALUES (?1, 's', ?2, 'claude-sonnet-4-5', 1000, 10)",
            rusqlite::params![id, ts],
        )
        .unwrap();
        crate::derived::refresh(conn).unwrap();
    }

    fn request() -> DashboardRequest {
        DashboardRequest {
            filter: Filter::default(),
            tz: "UTC".into(),
            month_from: 0,
            branch_view: false,
            previous: None,
            sections: Section::ALL.into_iter().collect(),
        }
    }

    fn only(sections: &[Section]) -> DashboardRequest {
        DashboardRequest {
            sections: sections.iter().copied().collect(),
            ..request()
        }
    }

    fn keys(snap: &DashboardSnapshot) -> Vec<String> {
        let mut keys: Vec<String> = serde_json::to_value(snap)
            .unwrap()
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        keys.sort();
        keys
    }

    fn on_disk() -> (tempfile::TempDir, db::Storage) {
        let dir = tempfile::tempdir().unwrap();
        let storage = db::Storage::open(db::CacheMode::Disco(dir.path().join("c.sqlite"))).unwrap();
        storage
            .writer
            .execute_batch(
                "INSERT INTO agents VALUES ('a','A','',0);
                 INSERT INTO sessions (id, agent_id, started_at, ended_at) VALUES ('s','a',1000,1000);
                 INSERT INTO turns (id, session_id, ts, intent) VALUES ('t','s',1000,NULL);",
            )
            .unwrap();
        call(&storage.writer, "m1", 1000);
        (dir, storage)
    }

    #[test]
    fn todos_los_apartados_ven_el_mismo_estado_aunque_se_confirme_un_lote_entre_medias() {
        let (_dir, storage) = on_disk();
        let reader = db::ReadPool::open(&storage.target, 1).unwrap();
        let writer = std::sync::Mutex::new(storage.writer);
        let mut n = 1;
        let mut between = || {
            n += 1;
            call(&writer.lock().unwrap(), &format!("m{n}"), 1000 + n);
        };
        let snap = reader
            .with(|c| dashboard_with(c, &request(), 5000, &mut between))
            .unwrap();
        assert!(n > 2, "el gancho corrió entre apartados");
        let agents: i64 = snap.agents.unwrap().iter().map(|r| r.calls).sum();
        assert_eq!(snap.summary.unwrap().calls, 1, "el estado del principio");
        assert_eq!(agents, 1);
        assert_eq!(snap.daily.unwrap().iter().map(|p| p.calls).sum::<i64>(), 1);
    }

    #[test]
    fn el_gasto_del_mes_va_desde_su_inicio_sin_el_final_del_periodo() {
        let (_dir, storage) = on_disk();
        call(&storage.writer, "m2", 3000);
        let req = DashboardRequest {
            filter: Filter {
                from: Some(0),
                to: Some(2000),
                ..Default::default()
            },
            month_from: 2500,
            ..request()
        };
        let snap = dashboard(&storage.writer, &req, 5000).unwrap();
        assert_eq!(
            snap.month.unwrap().iter().map(|p| p.calls).sum::<i64>(),
            1,
            "solo m2"
        );
        assert_eq!(snap.summary.unwrap().calls, 1, "solo m1");
    }

    #[test]
    fn sin_apartados_no_devuelve_ninguno() {
        let (_dir, storage) = on_disk();
        let snap = dashboard(&storage.writer, &only(&[]), 5000).unwrap();
        assert!(keys(&snap).is_empty(), "{:?}", keys(&snap));
    }

    #[test]
    fn cada_apartado_pedido_solo_es_igual_al_del_snapshot_completo() {
        let (_dir, storage) = on_disk();
        let mut req = request();
        req.branch_view = true;
        req.previous = Some(Filter::default());
        let full = serde_json::to_value(dashboard(&storage.writer, &req, 5000).unwrap()).unwrap();
        for section in Section::ALL {
            let one = DashboardRequest {
                sections: [section].into_iter().collect(),
                ..req.clone()
            };
            let got =
                serde_json::to_value(dashboard(&storage.writer, &one, 5000).unwrap()).unwrap();
            let name = serde_json::to_value(section).unwrap();
            let name = name.as_str().unwrap();
            let got = got.as_object().unwrap();
            assert_eq!(got.keys().collect::<Vec<_>>(), vec![name], "{section:?}");
            assert_eq!(got[name], full[name], "{section:?}");
        }
    }

    #[test]
    fn varios_apartados_devuelven_exactamente_esos() {
        let (_dir, storage) = on_disk();
        let req = only(&[Section::Summary, Section::Month, Section::AgentTypes]);
        let snap = dashboard(&storage.writer, &req, 5000).unwrap();
        assert_eq!(keys(&snap), ["agentTypes", "month", "summary"]);
    }

    #[test]
    fn ramas_y_periodo_anterior_solo_si_se_piden_y_aplican() {
        let (_dir, storage) = on_disk();
        let w = &storage.writer;
        let both = [Section::Branches, Section::Prev];
        assert!(keys(&dashboard(w, &only(&both), 5000).unwrap()).is_empty());
        let mut req = only(&both);
        req.branch_view = true;
        req.previous = Some(Filter::default());
        assert_eq!(
            keys(&dashboard(w, &req, 5000).unwrap()),
            ["branches", "prev"]
        );
        req.sections.clear();
        assert!(keys(&dashboard(w, &req, 5000).unwrap()).is_empty());
    }

    #[test]
    fn turn_stats_solo_si_se_pide_alguna_actividad_y_una_vez() {
        let (_dir, storage) = on_disk();
        let w = &storage.writer;
        let calls = |req: &DashboardRequest| {
            let before = crate::insights::turn_stats_calls();
            dashboard(w, req, 5000).unwrap();
            crate::insights::turn_stats_calls() - before
        };
        let without: Vec<Section> = Section::ALL
            .into_iter()
            .filter(|s| !matches!(s, Section::Activity | Section::ActivityDaily))
            .collect();
        assert_eq!(calls(&only(&without)), 0);
        assert_eq!(calls(&only(&[Section::Activity])), 1);
        assert_eq!(calls(&only(&[Section::ActivityDaily])), 1);
        assert_eq!(
            calls(&only(&[Section::Activity, Section::ActivityDaily])),
            1
        );
    }

    #[test]
    fn los_apartados_llegan_tipados_desde_la_interfaz() {
        let base = r#""filter":{},"tz":"UTC","monthFrom":0"#;
        let ok: DashboardRequest = serde_json::from_str(&format!(
            r#"{{{base},"sections":["activityDaily","summary","agentTypes","summary"]}}"#
        ))
        .unwrap();
        assert_eq!(
            ok.sections.into_iter().collect::<Vec<_>>(),
            [
                Section::Summary,
                Section::ActivityDaily,
                Section::AgentTypes
            ]
        );
        let unknown = format!(r#"{{{base},"sections":["sumary"]}}"#);
        assert!(serde_json::from_str::<DashboardRequest>(&unknown).is_err());
        let missing = format!("{{{base}}}");
        assert!(serde_json::from_str::<DashboardRequest>(&missing).is_err());
    }

    #[test]
    fn la_cache_distingue_los_apartados_pero_no_su_orden() {
        let (_dir, storage) = on_disk();
        let cache = crate::result_cache::ResultCache::default();
        let generation = crate::ingest_thread::DataGeneration::default();
        let now = 60_000 * 1000;
        let get = |req: &DashboardRequest| {
            cached(&cache, &generation, req, now, || {
                dashboard(&storage.writer, req, now)
            })
            .unwrap()
        };
        let a = get(&only(&[Section::Summary, Section::Daily]));
        let b = get(&only(&[Section::Daily, Section::Summary]));
        let c = get(&only(&[Section::Summary]));
        assert!(std::sync::Arc::ptr_eq(&a, &b));
        assert!(!std::sync::Arc::ptr_eq(&a, &c));
    }

    #[test]
    fn turn_stats_se_calcula_una_vez_por_snapshot() {
        let (_dir, storage) = on_disk();
        let before = crate::insights::turn_stats_calls();
        dashboard(&storage.writer, &request(), 5000).unwrap();
        assert_eq!(crate::insights::turn_stats_calls() - before, 1);
        let mut req = request();
        req.previous = Some(Filter::default());
        req.branch_view = true;
        let before = crate::insights::turn_stats_calls();
        dashboard(&storage.writer, &req, 5000).unwrap();
        assert_eq!(crate::insights::turn_stats_calls() - before, 1);
    }

    #[test]
    fn dos_peticiones_iguales_en_el_mismo_minuto_salen_de_la_cache() {
        let (_dir, storage) = on_disk();
        let cache = crate::result_cache::ResultCache::default();
        let generation = crate::ingest_thread::DataGeneration::default();
        let now = 60_000 * 1000;
        let before = crate::insights::turn_stats_calls();
        let a = cached(&cache, &generation, &request(), now, || {
            dashboard(&storage.writer, &request(), now)
        })
        .unwrap();
        let b = cached(&cache, &generation, &request(), now + 59_000, || {
            dashboard(&storage.writer, &request(), now + 59_000)
        })
        .unwrap();
        assert!(std::sync::Arc::ptr_eq(&a, &b));
        assert_eq!(crate::insights::turn_stats_calls() - before, 1);
        // Otro minuto u otra generación: se recalcula.
        cached(&cache, &generation, &request(), now + 60_000, || {
            dashboard(&storage.writer, &request(), now + 60_000)
        })
        .unwrap();
        generation.bump_for_tests();
        cached(&cache, &generation, &request(), now + 60_000, || {
            dashboard(&storage.writer, &request(), now + 60_000)
        })
        .unwrap();
        assert_eq!(crate::insights::turn_stats_calls() - before, 3);
    }
}
