//! Bandeja del sistema y avisos de presupuesto. Tras cada relectura, actualiza el texto de la
//! bandeja con el gasto del mes y avisa una vez al llegar al 80 % y al 100 % de cada presupuesto:
//! mensual, diario y mensuales por proyecto o agente.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

use crate::{queries, settings};
use anyhow::Result;
use rusqlite::Connection;
use std::collections::HashSet;
use std::sync::{Arc, Mutex, RwLock};
use tauri::tray::TrayIcon;
use tauri_plugin_notification::NotificationExt;

/// Un presupuesto frente a su valor actual (proyección del mes o gasto del día).
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// Identifica el presupuesto y su periodo para no repetir avisos y volver a avisar al
    /// cambiar de día o de mes (`month:2026-09`, `day:2026-09-27`, `project:/repo:2026-09`…).
    pub id: String,
    /// «tu presupuesto mensual», «el presupuesto de Codex CLI»…
    pub name: String,
    /// «La proyección del mes», «El gasto de hoy».
    pub measure: &'static str,
    pub value: f64,
    pub limit: f64,
}

/// Qué umbrales avisar (preferencias de Ajustes).
#[derive(Debug, Clone, Copy)]
pub struct Thresholds {
    pub at_80: bool,
    pub at_100: bool,
}

impl Thresholds {
    pub const ALL: Self = Self {
        at_80: true,
        at_100: true,
    };
}

/// Avisos (título, texto) pendientes; marca en `notified` los umbrales avisados.
pub fn pending(
    checks: &[Check],
    notified: &mut HashSet<String>,
    th: Thresholds,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for c in checks.iter().filter(|c| c.limit > 0.0) {
        let ratio = c.value / c.limit;
        let (k80, k100) = (format!("{}:80", c.id), format!("{}:100", c.id));
        if ratio >= 1.0 && th.at_100 && !notified.contains(&k100) {
            out.push((
                "Presupuesto superado".to_string(),
                format!(
                    "{} (${:.2}) supera {} de ${:.2}.",
                    c.measure, c.value, c.name, c.limit
                ),
            ));
            notified.insert(k100);
            notified.insert(k80);
        } else if ratio >= 0.8 && th.at_80 && !notified.contains(&k80) {
            out.push((
                "Cerca del presupuesto".to_string(),
                format!(
                    "{} va por el {:.0}% de {} de ${:.2}.",
                    c.measure,
                    ratio * 100.0,
                    c.name,
                    c.limit
                ),
            ));
            notified.insert(k80);
        }
    }
    // Depura los umbrales de periodos pasados: al cambiar el día o el mes cambia la clave,
    // así que el mismo presupuesto vuelve a avisar (la app puede vivir días en la bandeja).
    notified.retain(|k| {
        checks.iter().any(|c| {
            k.strip_prefix(c.id.as_str())
                .is_some_and(|r| r.starts_with(':'))
        })
    });
    out
}

/// Inicio del día local en curso (epoch ms).
pub fn today_start() -> i64 {
    let zone = crate::tz::parse(&crate::tz::system_name());
    crate::tz::day_start(crate::ingest::now_ms(), &zone)
}

/// Gasto del día local en curso, de todos los agentes y proyectos.
pub fn today_spent(conn: &Connection) -> Result<f64> {
    Ok(spending(conn)?.today)
}

/// Gasto del mes en curso, su proyección lineal a fin de mes y gasto de hoy, de todos los
/// agentes y proyectos. Se lee una sola vez por refresco y lo comparten el tooltip, los avisos
/// y el menú de la bandeja.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spending {
    pub month: f64,
    pub projection: f64,
    pub today: f64,
}

/// Lee el gasto del mes y el de hoy en una sola pasada sobre las llamadas. Sin `JOIN` con
/// `sessions`: sin filtro de agente o proyecto no cambia el resultado (`calls.session_id` es
/// una clave ajena obligatoria) y se ahorra la búsqueda de cada sesión.
pub fn spending(conn: &Connection) -> Result<Spending> {
    let (month_start, factor) = queries::month_factor();
    let day_start = today_start();
    let (month, today): (f64, f64) = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN ts >= ?1 THEN cost_usd END), 0),
                COALESCE(SUM(CASE WHEN ts >= ?2 THEN cost_usd END), 0)
         FROM call_costs WHERE ts >= MIN(?1, ?2)",
        [month_start, day_start],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(Spending {
        month,
        projection: month * factor,
        today,
    })
}

/// Comprobaciones de todos los presupuestos de los ajustes.
pub fn checks(conn: &Connection, s: &settings::Settings) -> Result<Vec<Check>> {
    checks_with(conn, s, &spending(conn)?)
}

/// Comprobaciones de todos los presupuestos con el gasto del mes y de hoy ya leído.
fn checks_with(
    conn: &Connection,
    s: &settings::Settings,
    spending: &Spending,
) -> Result<Vec<Check>> {
    let mut out = Vec::new();
    // El periodo forma parte de la identidad del aviso (ver `Check::id`).
    let now = chrono::Local::now();
    let month_key = now.format("%Y-%m");
    if let Some(b) = s.monthly_budget {
        out.push(Check {
            id: format!("month:{month_key}"),
            name: "tu presupuesto mensual".into(),
            measure: "La proyección del mes",
            value: spending.projection,
            limit: b,
        });
    }
    if let Some(b) = s.daily_budget {
        let zone = crate::tz::parse(&crate::tz::system_name());
        let today = now.with_timezone(&zone).format("%Y-%m-%d");
        out.push(Check {
            id: format!("day:{today}"),
            name: "tu presupuesto diario".into(),
            measure: "El gasto de hoy",
            value: spending.today,
            limit: b,
        });
    }
    if !s.budgets.is_empty() {
        let (start, factor) = queries::month_factor();
        let month = queries::Filter {
            from: Some(start),
            ..Default::default()
        };
        let projects = queries::breakdown(conn, &month, "project")?;
        let agents = queries::breakdown(conn, &month, "agent")?;
        for b in &s.budgets {
            let rows = if b.kind == "project" {
                &projects
            } else {
                &agents
            };
            let spent = rows
                .iter()
                .find(|r| r.key == b.key)
                .map_or(0.0, |r| r.cost_usd);
            out.push(Check {
                id: format!("{}:{}:{month_key}", b.kind, b.key),
                name: format!("el presupuesto de {}", b.label),
                measure: "La proyección del mes",
                value: spent * factor,
                limit: b.monthly,
            });
        }
    }
    Ok(out)
}

/// Umbrales de presupuesto ya avisados en esta sesión de la app, con los ajustes en memoria
/// (los de arranque y después los que guarda `set_settings`) y el último tooltip aplicado.
#[derive(Default)]
pub struct Alerts {
    notified: Mutex<HashSet<String>>,
    settings: RwLock<settings::Settings>,
    tooltip: crate::tray::LastApplied<String>,
}

impl Alerts {
    pub fn with_settings(s: settings::Settings) -> Arc<Self> {
        Arc::new(Self {
            settings: RwLock::new(s),
            ..Self::default()
        })
    }

    /// Los ajustes en memoria.
    pub fn settings(&self) -> settings::Settings {
        self.settings
            .read()
            .map(|s| s.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    /// Tooltip de la bandeja, comprobaciones de presupuesto con los ajustes en memoria y el
    /// gasto leído para ellos (que reutiliza el menú de la bandeja). El gasto se lee una vez.
    pub(crate) fn read(&self, conn: &Connection) -> (String, Vec<Check>, Spending) {
        let s = self.settings();
        let (spent, checks) = match spending(conn) {
            Ok(sp) => (sp, checks_with(conn, &s, &sp).unwrap_or_default()),
            Err(_) => (Spending::default(), Vec::new()),
        };
        let today = if s.tray_shows_today {
            format!(" · hoy: ${:.2}", spent.today)
        } else {
            String::new()
        };
        (
            format!(
                "AgentBoard — este mes: ${:.2} (proyección ${:.2}){today}",
                spent.month, spent.projection
            ),
            checks,
            spent,
        )
    }

    /// Recalcula tras un escaneo: refresca el tooltip de la bandeja (si cambió) y lanza los
    /// avisos de presupuesto pendientes. Devuelve el gasto leído para que el menú de la bandeja
    /// no lo vuelva a consultar.
    pub fn refresh(
        &self,
        app: &tauri::AppHandle,
        readers: &crate::db::ReadPool,
        tray: &TrayIcon,
    ) -> Option<Spending> {
        let s = self.settings();
        let Ok((tooltip, checks, spent)) = readers.with(|conn| Ok(self.read(conn))) else {
            return None;
        };
        self.tooltip
            .apply_if_changed(tooltip, |t| tray.set_tooltip(Some(t)).is_ok());

        let Ok(mut notified) = self.notified.lock() else {
            return Some(spent);
        };
        let th = Thresholds {
            at_80: s.alert_at_80,
            at_100: s.alert_at_100,
        };
        for (title, body) in pending(&checks, &mut notified, th) {
            let _ = app
                .notification()
                .builder()
                .title(&title)
                .body(&body)
                .show();
        }
        Some(spent)
    }

    /// Solo el tooltip de la bandeja (si cambió), sin lanzar avisos: al guardar un ajuste que
    /// lo afecta, como «gasto de hoy en la bandeja», no hace falta esperar al siguiente escaneo.
    pub fn refresh_tooltip(&self, readers: &crate::db::ReadPool, tray: &TrayIcon) {
        let Ok((tooltip, _, _)) = readers.with(|conn| Ok(self.read(conn))) else {
            return;
        };
        self.tooltip
            .apply_if_changed(tooltip, |t| tray.set_tooltip(Some(t)).is_ok());
    }

    /// Ajustes guardados: sustituyen a los de memoria y, como pueden cambiar los
    /// presupuestos, se vuelven a permitir los avisos.
    pub fn set_settings(&self, s: settings::Settings) {
        match self.settings.write() {
            Ok(mut current) => *current = s,
            Err(e) => *e.into_inner() = s,
        }
        if let Ok(mut n) = self.notified.lock() {
            n.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_dia_en_curso_empieza_en_las_ultimas_26_horas() {
        let now = crate::ingest::now_ms();
        let start = today_start();
        assert!(
            start <= now && now - start < 26 * 3_600_000,
            "{start} {now}"
        );
    }
    use crate::db;
    use crate::queries::testdata;
    use crate::settings::{ScopedBudget, Settings};

    fn check(id: &str, value: f64, limit: f64) -> Check {
        Check {
            id: id.into(),
            name: format!("el presupuesto de {id}"),
            measure: "La proyección del mes",
            value,
            limit,
        }
    }

    #[test]
    fn usa_los_ajustes_en_memoria_y_set_settings_los_sustituye_y_rearma_los_avisos() {
        let first = Settings {
            daily_budget: Some(5.0),
            ..Default::default()
        };
        let alerts = Alerts::with_settings(first.clone());
        assert_eq!(alerts.settings(), first);
        alerts.notified.lock().unwrap().insert("day:x:80".into());
        let second = Settings {
            tray_shows_today: true,
            ..Default::default()
        };
        alerts.set_settings(second.clone());
        assert_eq!(alerts.settings(), second);
        assert!(alerts.notified.lock().unwrap().is_empty());
    }

    #[test]
    fn el_tooltip_incluye_hoy_solo_si_los_ajustes_lo_piden() {
        let conn = db::open_in_memory().unwrap();
        testdata::seed(&conn);
        let without = Alerts::with_settings(Settings::default());
        let (tip, _, _) = without.read(&conn);
        assert!(tip.starts_with("AgentBoard — este mes: $"), "{tip}");
        assert!(!tip.contains("hoy"), "{tip}");
        let with = Alerts::with_settings(Settings {
            tray_shows_today: true,
            ..Default::default()
        });
        let (tip, _, _) = with.read(&conn);
        assert!(tip.contains(" · hoy: $"), "{tip}");
    }

    #[test]
    fn las_comprobaciones_salen_de_los_ajustes_en_memoria() {
        let conn = db::open_in_memory().unwrap();
        testdata::seed(&conn);
        let alerts = Alerts::with_settings(Settings {
            monthly_budget: Some(50.0),
            ..Default::default()
        });
        let (_, checks, _) = alerts.read(&conn);
        assert_eq!(checks.len(), 1);
        assert!(checks[0].id.starts_with("month:"));
    }

    #[test]
    fn el_refresco_no_relee_el_archivo_de_ajustes() {
        let src = include_str!("alerts.rs");
        let body =
            &src[src.find("pub fn refresh(").unwrap()..src.find("pub fn set_settings(").unwrap()];
        assert!(
            !body.contains("settings::load"),
            "refresh usa los ajustes en memoria"
        );
    }

    #[test]
    fn avisa_una_vez_por_umbral() {
        let mut notified = HashSet::new();
        let a = pending(
            &[check("codex", 58.0, 60.0)],
            &mut notified,
            Thresholds::ALL,
        );
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].0, "Cerca del presupuesto");
        assert!(a[0].1.contains("97%"));
        // Misma situación: no se repite.
        assert!(pending(
            &[check("codex", 58.0, 60.0)],
            &mut notified,
            Thresholds::ALL
        )
        .is_empty());
        // Al superarlo, aviso del 100 % (una vez).
        let b = pending(
            &[check("codex", 61.0, 60.0)],
            &mut notified,
            Thresholds::ALL,
        );
        assert_eq!(b[0].0, "Presupuesto superado");
        assert!(pending(
            &[check("codex", 70.0, 60.0)],
            &mut notified,
            Thresholds::ALL
        )
        .is_empty());
    }

    #[test]
    fn directo_al_100_marca_tambien_el_80() {
        let mut notified = HashSet::new();
        assert_eq!(
            pending(&[check("day", 31.0, 30.0)], &mut notified, Thresholds::ALL).len(),
            1
        );
        assert!(pending(&[check("day", 25.0, 30.0)], &mut notified, Thresholds::ALL).is_empty());
    }

    #[test]
    fn respeta_los_umbrales_desactivados() {
        let mut notified = HashSet::new();
        let only100 = Thresholds {
            at_80: false,
            at_100: true,
        };
        assert!(pending(&[check("a", 85.0, 100.0)], &mut notified, only100).is_empty());
        assert_eq!(
            pending(&[check("a", 101.0, 100.0)], &mut notified, only100).len(),
            1
        );
        let none = Thresholds {
            at_80: false,
            at_100: false,
        };
        assert!(pending(&[check("b", 200.0, 100.0)], &mut HashSet::new(), none).is_empty());
    }

    #[test]
    fn sin_limite_o_por_debajo_no_avisa() {
        let mut notified = HashSet::new();
        assert!(pending(
            &[check("a", 10.0, 0.0), check("b", 1.0, 60.0)],
            &mut notified,
            Thresholds::ALL
        )
        .is_empty());
    }

    #[test]
    fn comprobaciones_de_los_ajustes() {
        let conn = db::open_in_memory().unwrap();
        testdata::seed(&conn);
        let s = Settings {
            monthly_budget: Some(50.0),
            daily_budget: Some(5.0),
            budgets: vec![ScopedBudget {
                kind: "agent".into(),
                key: "codex".into(),
                label: "Codex".into(),
                monthly: 10.0,
            }],
            ..Default::default()
        };
        let c = checks(&conn, &s).unwrap();
        let ids: Vec<&str> = c.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids.len(), 3);
        assert!(ids[0].starts_with("month:2"), "mes con periodo: {}", ids[0]);
        assert!(
            ids[1].starts_with("day:2") && ids[1].len() == "day:2026-09-27".len(),
            "día con fecha: {}",
            ids[1]
        );
        assert!(
            ids[2].starts_with("agent:codex:2"),
            "presupuesto por ámbito con mes: {}",
            ids[2]
        );
        assert!(c.iter().all(|x| x.value >= 0.0));
    }

    /// Las consultas de antes: `month_progress` y la suma con `JOIN` desde el inicio del día.
    fn old_spending(conn: &Connection) -> (f64, f64, f64) {
        let (month, projection) =
            queries::month_progress(conn, &queries::Filter::default()).unwrap();
        let today: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(c.cost_usd),0) FROM call_costs c JOIN sessions s ON s.id = c.session_id WHERE c.ts >= ?1",
                [today_start()],
                |r| r.get(0),
            )
            .unwrap();
        (month, projection, today)
    }

    #[test]
    fn el_gasto_de_una_pasada_coincide_con_las_consultas_anteriores() {
        let conn = db::open_in_memory().unwrap();
        testdata::seed(&conn);
        let (month_start, _) = queries::month_factor();
        let day = today_start();
        let now = crate::ingest::now_ms();
        for (id, ts, input) in [
            ("p1", month_start - 1, 300_000),
            ("p2", month_start, 200_000),
            ("p3", day - 1, 150_000),
            ("p4", day, 70_000),
            ("p5", now, 12_345),
        ] {
            conn.execute(
                "INSERT INTO calls (message_id,session_id,ts,model,input_tokens,output_tokens) VALUES (?1,'s1',?2,'claude-sonnet-4-5',?3,1000)",
                rusqlite::params![id, ts, input],
            )
            .unwrap();
        }
        crate::pricing::tests::sync_used_prices(&conn);
        let sp = spending(&conn).unwrap();
        let (month, projection, today) = old_spending(&conn);
        assert!(sp.month > 0.0 && sp.today > 0.0, "{sp:?}");
        assert_eq!(
            (sp.month, sp.projection, sp.today),
            (month, projection, today)
        );
        assert_eq!(today_spent(&conn).unwrap(), today);
    }

    #[test]
    fn la_lectura_comparte_el_gasto_entre_tooltip_avisos_y_menu() {
        let conn = db::open_in_memory().unwrap();
        testdata::seed(&conn);
        let alerts = Alerts::with_settings(Settings {
            monthly_budget: Some(50.0),
            daily_budget: Some(5.0),
            tray_shows_today: true,
            ..Default::default()
        });
        let (tip, checks, spent) = alerts.read(&conn);
        assert_eq!(spent, spending(&conn).unwrap());
        assert!(
            tip.contains(&format!(" · hoy: ${:.2}", spent.today)),
            "{tip}"
        );
        assert_eq!(checks[0].value, spent.projection);
        assert_eq!(checks[1].value, spent.today);
    }

    #[test]
    fn el_refresco_no_repite_la_consulta_del_gasto() {
        let src = include_str!("alerts.rs");
        let read = &src[src.find("fn read(").unwrap()..src.find("pub fn refresh(").unwrap()];
        assert_eq!(
            read.matches("spending(conn)").count(),
            1,
            "una lectura por refresco"
        );
        assert!(!read.contains("month_progress") && !read.contains("today_spent"));
        let tray = include_str!("tray.rs");
        let refresh =
            &tray[tray.find("pub fn refresh(").unwrap()..tray.find("fn build_menu(").unwrap()];
        assert!(
            !refresh.contains("readers"),
            "el menú usa el gasto ya leído"
        );
    }

    #[test]
    fn el_aviso_caduca_al_cambiar_de_dia() {
        let mut notified = HashSet::new();
        assert_eq!(
            pending(
                &[check("day:2026-09-27", 31.0, 30.0)],
                &mut notified,
                Thresholds::ALL
            )
            .len(),
            1
        );
        // Mismo día: no repite.
        assert!(pending(
            &[check("day:2026-09-27", 31.0, 30.0)],
            &mut notified,
            Thresholds::ALL
        )
        .is_empty());
        // Al día siguiente la clave cambia: avisa de nuevo y depura la del día anterior.
        assert_eq!(
            pending(
                &[check("day:2026-09-28", 31.0, 30.0)],
                &mut notified,
                Thresholds::ALL
            )
            .len(),
            1
        );
        assert!(
            !notified.iter().any(|k| k.contains("2026-09-27")),
            "las claves del día anterior se depuran"
        );
    }
}
