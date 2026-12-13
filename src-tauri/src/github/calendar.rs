//! Normalización del calendario de contribuciones, total del último año y rachas.

use super::ContributionDay;
use chrono::NaiveDate;
use std::collections::BTreeMap;

const CALENDAR_DAYS: i64 = 371;
const YEAR_DAYS: i64 = 365;

fn date_of(day: &ContributionDay) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&day.date, "%Y-%m-%d").ok()
}

/// Días de `days` posteriores a `última fecha − window`.
fn last_window(days: &[ContributionDay], window: i64) -> impl Iterator<Item = &ContributionDay> {
    let cutoff = days
        .last()
        .and_then(date_of)
        .map(|last| last - chrono::Duration::days(window));
    days.iter().filter(
        move |d| matches!((date_of(d), cutoff), (Some(date), Some(cutoff)) if date > cutoff),
    )
}

/// Ascendente, sin fechas repetidas (gana la última aparición) y recortado a 371 días.
pub fn normalize(days: Vec<ContributionDay>) -> Vec<ContributionDay> {
    let unique: Vec<ContributionDay> = days
        .into_iter()
        .map(|d| (d.date.clone(), d))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect();
    last_window(&unique, CALENDAR_DAYS).cloned().collect()
}

pub fn total_last_year(days: &[ContributionDay]) -> i64 {
    last_window(days, YEAR_DAYS).map(|d| d.count).sum()
}

/// `(actual, máxima)`. Un hueco de fechas corta la racha; la actual puede terminar ayer.
pub fn streaks(days: &[ContributionDay]) -> (i64, i64) {
    let mut runs = Vec::with_capacity(days.len());
    let mut previous: Option<(NaiveDate, i64)> = None;
    for day in days {
        let Some(date) = date_of(day) else { continue };
        let run = match previous {
            _ if day.count <= 0 => 0,
            Some((prev, run)) if date.pred_opt() == Some(prev) => run + 1,
            _ => 1,
        };
        runs.push((date, run));
        previous = Some((date, run));
    }
    let longest = runs.iter().map(|&(_, run)| run).max().unwrap_or(0);
    let current = match runs.as_slice() {
        [.., (_, run)] if *run > 0 => *run,
        [.., (yesterday, run), (today, _)] if today.pred_opt() == Some(*yesterday) => *run,
        _ => 0,
    };
    (current, longest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Days, NaiveDate};

    fn day(date: &str, count: i64) -> ContributionDay {
        ContributionDay {
            date: date.into(),
            count,
        }
    }

    /// Días consecutivos desde el 2026-01-01 con los recuentos dados.
    fn consecutive(counts: &[i64]) -> Vec<ContributionDay> {
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        counts
            .iter()
            .enumerate()
            .map(|(i, &count)| ContributionDay {
                date: (start + Days::new(i as u64)).format("%Y-%m-%d").to_string(),
                count,
            })
            .collect()
    }

    fn ones(n: usize) -> Vec<ContributionDay> {
        consecutive(&vec![1; n])
    }

    mod normalize {
        use super::*;

        #[test]
        fn ordena_y_quita_duplicados_quedandose_con_la_ultima_aparicion() {
            let days = vec![
                day("2026-12-04", 1),
                day("2026-12-03", 2),
                day("2026-12-04", 5),
            ];
            assert_eq!(
                normalize(days),
                vec![day("2026-12-03", 2), day("2026-12-04", 5)]
            );
        }

        #[test]
        fn recorta_a_371_dias_que_terminan_en_el_mas_reciente() {
            for (n, kept) in [(370, 370), (371, 371), (372, 371)] {
                let days = ones(n);
                let last = days.last().unwrap().date.clone();
                let normalized = normalize(days);
                assert_eq!(normalized.len(), kept, "{n}");
                assert_eq!(normalized.last().unwrap().date, last, "{n}");
            }
        }

        #[test]
        fn vacio_sigue_vacio() {
            assert_eq!(normalize(vec![]), vec![]);
        }

        #[test]
        fn un_hueco_de_fechas_cuenta_para_el_recorte() {
            let days = vec![
                day("2024-12-30", 1),
                day("2024-12-31", 3),
                day("2026-01-05", 2),
            ];
            assert_eq!(
                normalize(days),
                vec![day("2024-12-31", 3), day("2026-01-05", 2)]
            );
        }
    }

    mod total {
        use super::*;

        #[test]
        fn suma_los_ultimos_365_dias() {
            assert_eq!(total_last_year(&ones(364)), 364);
            assert_eq!(total_last_year(&ones(365)), 365);
            assert_eq!(total_last_year(&ones(366)), 365);
            assert_eq!(total_last_year(&[]), 0);
        }
    }

    mod streaks {
        use super::*;

        fn of(counts: &[i64]) -> (i64, i64) {
            streaks(&consecutive(counts))
        }

        #[test]
        fn tabla_de_rachas() {
            assert_eq!(of(&[3, 0, 2, 5, 1]), (3, 3));
            assert_eq!(of(&[2, 4, 1, 0]), (3, 3));
            assert_eq!(of(&[1, 0, 0]), (0, 1));
            assert_eq!(of(&[0, 0, 0]), (0, 0));
            assert_eq!(of(&[5]), (1, 1));
            assert_eq!(of(&[0]), (0, 0));
            assert_eq!(of(&[4, 4, 4, 0, 1]), (1, 3));
            assert_eq!(of(&[]), (0, 0));
        }

        #[test]
        fn un_hueco_de_fechas_corta_la_racha() {
            let days = [
                day("2026-03-01", 1),
                day("2026-03-02", 1),
                day("2026-03-04", 1),
            ];
            assert_eq!(streaks(&days), (1, 2));
        }

        #[test]
        fn con_hoy_a_cero_el_dia_anterior_debe_ser_ayer() {
            let days = [day("2026-03-01", 1), day("2026-03-03", 0)];
            assert_eq!(streaks(&days), (0, 1));
        }
    }
}
