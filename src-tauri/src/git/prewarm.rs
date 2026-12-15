//! Precalentado de la caché de repos en segundo plano: tras el escaneo inicial y, cuando
//! aparecen proyectos nuevos, como mucho una vez por `gap`.

use std::collections::BTreeSet;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// Hueco mínimo entre dos precalentados.
pub const GAP: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Terminó el escaneo inicial: los proyectos ya están en la base.
    InitialScan,
    /// Cambiaron los datos; puede haber proyectos nuevos.
    Changed,
}

/// Cuándo precalentar, con el reloj como parámetro: `roots` da las carpetas de los proyectos y
/// `warm` lee sus repos.
pub struct Prewarmer<R, W> {
    gap: Duration,
    roots: R,
    warm: W,
    ready: bool,
    pending: bool,
    last_run: Option<Instant>,
    known: BTreeSet<String>,
}

impl<R: FnMut() -> BTreeSet<String>, W: FnMut()> Prewarmer<R, W> {
    pub fn new(gap: Duration, roots: R, warm: W) -> Self {
        Self {
            gap,
            roots,
            warm,
            ready: false,
            pending: false,
            last_run: None,
            known: BTreeSet::new(),
        }
    }

    pub fn handle(&mut self, event: Event, now: Instant) {
        match event {
            Event::InitialScan => self.ready = true,
            Event::Changed if self.ready => {
                if (self.roots)().is_subset(&self.known) {
                    return;
                }
            }
            Event::Changed => return,
        }
        self.pending = true;
        self.on_deadline(now);
    }

    /// Precalienta si hay uno pendiente y ya pasó el hueco desde el anterior.
    pub fn on_deadline(&mut self, now: Instant) {
        let due = self.ready && self.pending && self.deadline().is_none_or(|due| now >= due);
        if due {
            self.pending = false;
            self.last_run = Some(now);
            self.known = (self.roots)();
            (self.warm)();
        }
    }

    /// Cuándo toca el precalentado pendiente que espera al hueco.
    pub fn deadline(&self) -> Option<Instant> {
        let waiting = self.ready && self.pending;
        self.last_run
            .filter(|_| waiting)
            .map(|last| last + self.gap)
    }
}

/// Hilo propio que atiende los avisos; devuelve por dónde mandarlos.
pub fn spawn(
    gap: Duration,
    roots: impl FnMut() -> BTreeSet<String> + Send + 'static,
    warm: impl FnMut() + Send + 'static,
) -> Sender<Event> {
    let (tx, rx) = mpsc::channel();
    let mut prewarmer = Prewarmer::new(gap, roots, warm);
    let run = move || loop {
        let event = match prewarmer.deadline() {
            Some(due) => rx.recv_timeout(due.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match event {
            Ok(event) => prewarmer.handle(event, Instant::now()),
            Err(RecvTimeoutError::Timeout) => prewarmer.on_deadline(Instant::now()),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    };
    if let Err(e) = std::thread::Builder::new()
        .name("git-prewarm".into())
        .spawn(run)
    {
        tracing::debug!("sin hilo de precalentado de git: {e}");
    }
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    const GAP: Duration = Duration::from_secs(60);

    fn roots(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    /// Precalentador con proyectos y ejecuciones observables.
    struct Probe {
        projects: Rc<RefCell<BTreeSet<String>>>,
        runs: Rc<RefCell<usize>>,
    }

    fn prewarmer() -> (
        Prewarmer<impl FnMut() -> BTreeSet<String>, impl FnMut()>,
        Probe,
    ) {
        let projects = Rc::new(RefCell::new(roots(&["/a"])));
        let runs = Rc::new(RefCell::new(0));
        let (p, r) = (projects.clone(), runs.clone());
        let prewarmer = Prewarmer::new(
            GAP,
            move || p.borrow().clone(),
            move || *r.borrow_mut() += 1,
        );
        (prewarmer, Probe { projects, runs })
    }

    #[test]
    fn antes_del_escaneo_inicial_no_se_precalienta_aunque_cambien_los_datos() {
        let (mut p, probe) = prewarmer();
        let t0 = Instant::now();
        probe.projects.borrow_mut().insert("/b".into());
        p.handle(Event::Changed, t0);
        assert_eq!(*probe.runs.borrow(), 0);
        assert_eq!(p.deadline(), None);
    }

    #[test]
    fn el_escaneo_inicial_precalienta_enseguida() {
        let (mut p, probe) = prewarmer();
        p.handle(Event::InitialScan, Instant::now());
        assert_eq!(*probe.runs.borrow(), 1);
        assert_eq!(p.deadline(), None);
    }

    #[test]
    fn un_cambio_sin_proyectos_nuevos_no_precalienta() {
        let (mut p, probe) = prewarmer();
        let t0 = Instant::now();
        p.handle(Event::InitialScan, t0);
        p.handle(Event::Changed, t0 + 2 * GAP);
        assert_eq!(*probe.runs.borrow(), 1);
        assert_eq!(p.deadline(), None);
    }

    #[test]
    fn proyectos_nuevos_precalientan_como_mucho_una_vez_por_minuto() {
        let (mut p, probe) = prewarmer();
        let t0 = Instant::now();
        p.handle(Event::InitialScan, t0);
        probe.projects.borrow_mut().insert("/b".into());
        p.handle(Event::Changed, t0 + GAP - Duration::from_millis(1));
        assert_eq!(*probe.runs.borrow(), 1, "antes del minuto");
        assert_eq!(p.deadline(), Some(t0 + GAP));
        p.on_deadline(t0 + GAP - Duration::from_millis(1));
        assert_eq!(*probe.runs.borrow(), 1, "plazo aún no cumplido");
        p.on_deadline(t0 + GAP);
        assert_eq!(*probe.runs.borrow(), 2, "al cumplirse el minuto");
        assert_eq!(p.deadline(), None);
        p.handle(Event::Changed, t0 + 3 * GAP);
        assert_eq!(*probe.runs.borrow(), 2, "ya conocidos");
    }

    #[test]
    fn proyectos_nuevos_pasado_el_minuto_precalientan_enseguida() {
        let (mut p, probe) = prewarmer();
        let t0 = Instant::now();
        p.handle(Event::InitialScan, t0);
        probe.projects.borrow_mut().insert("/b".into());
        p.handle(Event::Changed, t0 + GAP);
        assert_eq!(*probe.runs.borrow(), 2);
    }

    #[test]
    fn quitar_proyectos_no_precalienta() {
        let (mut p, probe) = prewarmer();
        let t0 = Instant::now();
        p.handle(Event::InitialScan, t0);
        probe.projects.borrow_mut().clear();
        p.handle(Event::Changed, t0 + 2 * GAP);
        assert_eq!(*probe.runs.borrow(), 1);
    }

    #[test]
    fn sin_vencimiento_pendiente_el_plazo_no_hace_nada() {
        let (mut p, probe) = prewarmer();
        p.on_deadline(Instant::now());
        assert_eq!(*probe.runs.borrow(), 0);
    }

    #[test]
    fn el_hilo_precalienta_tras_el_escaneo_y_al_cumplirse_el_plazo() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::{mpsc, Arc, Mutex};
        let projects = Arc::new(Mutex::new(roots(&["/a"])));
        let (done_tx, done_rx) = mpsc::channel();
        let count = Arc::new(AtomicUsize::new(0));
        let (p, c) = (projects.clone(), count.clone());
        let tx = spawn(
            Duration::from_millis(50),
            move || p.lock().unwrap().clone(),
            move || {
                c.fetch_add(1, Ordering::SeqCst);
                done_tx.send(()).unwrap();
            },
        );
        let wait = || done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        tx.send(Event::InitialScan).unwrap();
        wait();
        projects.lock().unwrap().insert("/b".into());
        tx.send(Event::Changed).unwrap();
        wait();
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }
}
