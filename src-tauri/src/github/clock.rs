//! Reloj del inicio de sesión: hora actual y esperas que se interrumpen al cancelar.

use std::sync::{Condvar, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waited {
    Elapsed,
    Cancelled,
}

/// Señal de cancelación compartida entre el comando que cancela y la espera del sondeo.
#[derive(Default)]
pub struct Cancel {
    cancelled: Mutex<bool>,
    wake: Condvar,
}

impl Cancel {
    pub fn cancel(&self) {
        *self.cancelled.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.wake.notify_all();
    }

    pub fn is_cancelled(&self) -> bool {
        *self.cancelled.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub trait LoginClock: Send + Sync {
    fn now_ms(&self) -> i64;
    fn wait(&self, ms: u64, cancel: &Cancel) -> Waited;
}

pub struct SystemLoginClock;

impl LoginClock for SystemLoginClock {
    fn now_ms(&self) -> i64 {
        chrono::Utc::now().timestamp_millis()
    }

    fn wait(&self, ms: u64, cancel: &Cancel) -> Waited {
        let guard = cancel.cancelled.lock().unwrap_or_else(|e| e.into_inner());
        let (guard, _) = cancel
            .wake
            .wait_timeout_while(guard, Duration::from_millis(ms), |cancelled| !*cancelled)
            .unwrap_or_else(|e| e.into_inner());
        if *guard {
            Waited::Cancelled
        } else {
            Waited::Elapsed
        }
    }
}

/// Reloj simulado: esperar avanza la hora al instante y queda registrado.
#[cfg(test)]
pub struct FakeLoginClock {
    now: Mutex<i64>,
    waits: Mutex<Vec<u64>>,
}

#[cfg(test)]
impl FakeLoginClock {
    pub fn new(now: i64) -> Self {
        Self {
            now: Mutex::new(now),
            waits: Mutex::new(Vec::new()),
        }
    }

    pub fn waits(&self) -> Vec<u64> {
        self.waits.lock().unwrap().clone()
    }
}

#[cfg(test)]
impl LoginClock for FakeLoginClock {
    fn now_ms(&self) -> i64 {
        *self.now.lock().unwrap()
    }

    fn wait(&self, ms: u64, cancel: &Cancel) -> Waited {
        self.waits.lock().unwrap().push(ms);
        if cancel.is_cancelled() {
            return Waited::Cancelled;
        }
        *self.now.lock().unwrap() += ms as i64;
        Waited::Elapsed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    #[test]
    fn el_reloj_falso_avanza_al_esperar_y_registra_las_esperas() {
        let clock = FakeLoginClock::new(1_000);
        let cancel = Cancel::default();
        assert_eq!(clock.wait(5_000, &cancel), Waited::Elapsed);
        assert_eq!(clock.now_ms(), 6_000);
        assert_eq!(clock.wait(10_000, &cancel), Waited::Elapsed);
        assert_eq!(clock.now_ms(), 16_000);
        assert_eq!(clock.waits(), vec![5_000, 10_000]);
    }

    #[test]
    fn el_reloj_falso_cancelado_no_avanza() {
        let clock = FakeLoginClock::new(1_000);
        let cancel = Cancel::default();
        cancel.cancel();
        assert_eq!(clock.wait(5_000, &cancel), Waited::Cancelled);
        assert_eq!(clock.now_ms(), 1_000);
        assert_eq!(clock.waits(), vec![5_000]);
    }

    #[test]
    fn cancel_empieza_sin_activar_y_queda_activado() {
        let cancel = Cancel::default();
        assert!(!cancel.is_cancelled());
        cancel.cancel();
        assert!(cancel.is_cancelled());
        cancel.cancel();
        assert!(cancel.is_cancelled());
    }

    #[test]
    fn el_reloj_del_sistema_espera_el_tiempo_pedido() {
        let start = Instant::now();
        let before = SystemLoginClock.now_ms();
        assert_eq!(
            SystemLoginClock.wait(30, &Cancel::default()),
            Waited::Elapsed
        );
        assert!(start.elapsed() >= Duration::from_millis(30));
        assert!(SystemLoginClock.now_ms() >= before + 30);
    }

    #[test]
    fn el_reloj_del_sistema_despierta_al_cancelar_desde_otro_hilo() {
        let cancel = Arc::new(Cancel::default());
        let remote = cancel.clone();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            remote.cancel();
        });
        let start = Instant::now();
        assert_eq!(SystemLoginClock.wait(10_000, &cancel), Waited::Cancelled);
        assert!(
            start.elapsed() < Duration::from_millis(200),
            "{:?}",
            start.elapsed()
        );
        canceller.join().unwrap();
    }

    #[test]
    fn el_reloj_del_sistema_ya_cancelado_no_espera() {
        let cancel = Cancel::default();
        cancel.cancel();
        let start = Instant::now();
        assert_eq!(SystemLoginClock.wait(10_000, &cancel), Waited::Cancelled);
        assert!(start.elapsed() < Duration::from_millis(200));
    }
}
