//! Consultas del Resumen y comparación entre consultas individuales y agrupadas por agente
//! sobre el fixture `50m`, con periodos fijos de un día o 30 días.
//! Uso: `cargo bench --bench summary_queries`

mod common;

use agentboard_lib::{ingest, queries};
use criterion::{criterion_group, criterion_main, Criterion};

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
