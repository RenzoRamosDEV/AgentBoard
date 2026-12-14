//! Consultas del Resumen y comparación entre consultas individuales y agrupadas por agente
//! sobre el fixture `50m`, con periodos fijos de un día o 30 días; y el snapshot con los
//! apartados de cada pantalla de coste frente al completo.
//! Uso: `cargo bench --bench summary_queries`

mod common;

use agentboard_lib::snapshot::{self, DashboardRequest, Section};
use agentboard_lib::{ingest, queries};
use criterion::{criterion_group, criterion_main, Criterion};

/// Los apartados que pide cada pantalla de coste (los `SECTIONS` de `src/screens/`).
fn screens() -> Vec<(&'static str, Vec<Section>)> {
    use Section::*;
    vec![
        ("todo", Section::ALL.to_vec()),
        (
            "resumen",
            vec![Summary, Agents, Hourly, DailyByAgent, Month, Projects, Prev],
        ),
        (
            "gasto_diario",
            vec![Summary, Daily, DailyByAgent, DailyByModel],
        ),
        ("por_agente", vec![Agents, DailyByAgent]),
        ("por_modelo", vec![Summary, Models, Activity]),
        ("actividad", vec![Activity, ActivityDaily]),
        ("herramientas", vec![Tools, Summary]),
        ("mcp", vec![Mcp, Agents, Tools]),
        ("comandos", vec![Commands]),
        ("skills", vec![Skills, Summary]),
        ("subagentes", vec![AgentTypes, Agents]),
        ("precios", vec![Month]),
    ]
}

fn bench(c: &mut Criterion) {
    let Some(root) = common::ensure_fixture("50m") else {
        return;
    };
    let mut conn = common::open_measure_db().expect("base");
    let stats = ingest::scan_all(&mut conn, &common::providers(&root)).expect("escaneo");
    assert_eq!(stats.errors, 0, "{stats:?}");
    let filter = common::last_30_days();
    let mut group = c.benchmark_group("summary_queries");
    group.sample_size(20);
    for (name, query) in common::top_queries() {
        group.bench_function(name, |b| b.iter(|| query(&conn, &filter).expect(name)));
    }
    group.bench_function("resumen_completo", |b| {
        b.iter(|| common::full_summary(&conn, &filter).expect("resumen"))
    });
    // El snapshot de cada pantalla, serializado como lo recibe la interfaz.
    for (name, sections) in screens() {
        let req = DashboardRequest {
            filter: filter.clone(),
            tz: common::TZ.into(),
            month_from: common::MONTH_START_MS,
            branch_view: false,
            previous: None,
            sections: sections.into_iter().collect(),
        };
        group.bench_function(format!("snapshot_{name}"), |b| {
            b.iter(|| {
                let s = snapshot::dashboard(&conn, &req, common::WINDOW_END_MS).expect(name);
                serde_json::to_vec(&s).expect("json").len()
            })
        });
    }
    let agents = queries::list_agents(&conn, &filter).expect("agentes");
    let filter = queries::Filter {
        agents: Some(agents.iter().map(|agent| agent.id.clone()).collect()),
        ..filter
    };
    let today = queries::Filter {
        from: filter.to.map(|to| to - common::DAY_MS),
        ..filter.clone()
    };
    for (name, scope) in [("hora", &today), ("tool", &filter), ("model", &filter)] {
        group.bench_function(format!("agentes_{name}_individual"), |b| {
            b.iter(|| {
                for agent in &agents {
                    let scoped = queries::Filter {
                        agents: Some(vec![agent.id.clone()]),
                        ..scope.clone()
                    };
                    if name == "hora" {
                        std::hint::black_box(
                            queries::timeseries(&conn, &scoped, "hour", common::TZ).unwrap(),
                        );
                    } else {
                        std::hint::black_box(queries::breakdown(&conn, &scoped, name).unwrap());
                    }
                }
            })
        });
        group.bench_function(format!("agentes_{name}_agrupado"), |b| {
            b.iter(|| {
                if name == "hora" {
                    std::hint::black_box(
                        queries::hourly_by_agent(&conn, scope, common::TZ).unwrap(),
                    );
                } else {
                    std::hint::black_box(queries::categories_by_agent(&conn, scope, name).unwrap());
                }
            })
        });
    }
    group.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
