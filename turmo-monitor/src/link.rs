//! The USB link as a small state machine (port of `UsbLink` in turmo_runtime.py) and the status
//! file the GUI reads (`%APPDATA%\TURMO\monitor_status.json`, same fields as `LinkStatus`).
//! Nothing here sleeps or exits: the Monitor stops only on Stop or a fatal error.
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Seconds before the next attempt; the last value repeats until the display is back.
pub const BACKOFF: [f64; 4] = [0.5, 1.0, 2.0, 5.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { Connected, Retrying, Busy, NotFound }
impl State {
    /// The word the GUI expects in the status file.
    pub fn name(self) -> &'static str {
        match self { State::Connected => "connected", State::Retrying => "retrying", State::Busy => "busy", State::NotFound => "not_found" }
    }
    pub fn text(self) -> &'static str {
        match self {
            State::Connected => "display connected",
            State::Retrying => "link lost, reconnecting",
            State::Busy => "port in use by another program, waiting",
            State::NotFound => "display not found, waiting",
        }
    }
}

/// What the link tells its sink after each call. `changed` is true once per change of state.
pub struct Event<'a> { pub state: State, pub port: Option<&'a str>, pub attempt: u32, pub since: f64, pub changed: bool, pub why: &'a str }

/// How long the last frame took to write to the port, in microseconds (0 = none yet). Only frames that sent something count.
static LAST_WRITE_US: AtomicU64 = AtomicU64::new(0);
pub fn note_write(d: Duration) { LAST_WRITE_US.store((d.as_micros() as u64).max(1), Ordering::Relaxed); }
pub fn last_write_ms() -> Option<f64> { match LAST_WRITE_US.load(Ordering::Relaxed) { 0 => None, us => Some((us as f64 / 100.0).round() / 10.0) } }

pub fn unix_now() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) }

/// Win32 error 5 = access denied (another program holds the port); 2 and 3 = the port is gone
/// (the registry still lists a TURMO that was unplugged). `Port::open` ends its message with the code.
pub fn classify(errors: &[String]) -> State {
    let code = |e: &String| e.rsplit("error ").next().and_then(|c| c.trim().parse::<u32>().ok());
    if errors.is_empty() || errors.iter().all(|e| matches!(code(e), Some(2 | 3))) { State::NotFound }
    else if errors.iter().any(|e| code(e) == Some(5)) { State::Busy }
    else { State::Retrying }
}

pub struct Link<D> {
    pub disp: Option<D>,
    state: Option<State>,
    port: Option<String>,
    attempt: u32,
    since: f64,
    next_try: Option<Instant>,
    why: String,
    sink: Box<dyn FnMut(&Event<'_>)>,
}

impl<D> Link<D> {
    pub fn new(sink: Box<dyn FnMut(&Event<'_>)>) -> Link<D> {
        Link { disp: None, state: None, port: None, attempt: 0, since: unix_now(), next_try: None, why: String::new(), sink }
    }
    pub fn ready(&self) -> bool { self.state == Some(State::Connected) }

    fn emit(&mut self, changed: bool) {
        let Some(state) = self.state else { return };
        (self.sink)(&Event { state, port: self.port.as_deref(), attempt: self.attempt, since: self.since, changed, why: &self.why });
    }
    fn set(&mut self, state: State) {
        let changed = self.state != Some(state);
        if changed { self.state = Some(state); self.since = unix_now(); }
        self.emit(changed);
    }
    fn failed(&mut self, state: State, now: Instant, why: String) {
        self.attempt += 1;
        self.why = why;
        let wait = BACKOFF[(self.attempt as usize - 1).min(BACKOFF.len() - 1)];
        self.next_try = Some(now + std::time::Duration::from_secs_f64(wait));
        self.set(state);
    }

    /// While connected: tell the GUI the Monitor is alive (it ignores a status file older than 10 s).
    pub fn heartbeat(&mut self) { self.emit(false); }

    /// One reconnect attempt when it is due, over every TURMO port listed; otherwise only a heartbeat.
    pub fn maintain(&mut self, now: Instant, ports: &[String], mut open: impl FnMut(&str) -> Result<D, String>) {
        if self.ready() { return; }
        if self.next_try.is_some_and(|t| now < t) { self.emit(false); return; }
        let mut errors = vec![];
        for p in ports {
            self.port = Some(p.clone());
            match open(p) {
                Ok(d) => {
                    self.disp = Some(d);
                    self.attempt = 0;
                    self.next_try = None;
                    self.why.clear();
                    self.set(State::Connected);
                    return;
                }
                Err(e) => errors.push(e),
            }
        }
        if ports.is_empty() { self.port = None; }
        let why = errors.join("; ");
        self.failed(classify(&errors), now, if why.is_empty() { why } else { format!("open failed: {why}") });
    }

    /// Runs `f` on the display. False while not connected; a failure drops the display and starts the retry schedule.
    pub fn send(&mut self, now: Instant, f: impl FnOnce(&mut D) -> Result<usize, String>) -> bool {
        let Some(d) = self.disp.as_mut() else { return false };
        match f(d) {
            Ok(_) => true,
            Err(e) => { self.disp = None; self.failed(State::Retrying, now, e); false }
        }
    }

    pub fn close(&mut self) { self.disp = None; }

    /// Drop the display and open it again at the next `maintain` (the orientation changed: the panel needs its new size).
    pub fn reopen(&mut self) { self.disp = None; self.state = None; self.next_try = None; }
}

// ---- status file for the GUI ----

pub fn status_path() -> PathBuf { crate::lock::config_dir().join("monitor_status.json") }

/// Written when the state changes and at most every 2 s otherwise. Never panics: a locked file must not cost a frame.
pub struct StatusFile { last: Option<(State, Instant)> }
impl StatusFile {
    pub fn new() -> StatusFile { StatusFile { last: None } }
    pub fn write(&mut self, e: &Event<'_>) {
        let now = Instant::now();
        if let Some((s, t)) = self.last { if s == e.state && now.duration_since(t).as_secs_f64() < 2.0 { return; } }
        let path = status_path();
        let tmp = path.with_extension("tmp");
        let body = serde_json::json!({"state": e.state.name(), "port": e.port, "attempt": e.attempt, "since": e.since, "time": unix_now(), "pid": std::process::id(), "write_ms": last_write_ms()});
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(std::path::Path::new(".")));
        if std::fs::write(&tmp, body.to_string()).and_then(|_| std::fs::rename(&tmp, &path)).is_ok() { self.last = Some((e.state, now)); }
    }
}
/// The Monitor is stopping: the GUI must not show the last state for another 10 s.
pub fn clear_status() { let _ = std::fs::remove_file(status_path()); }

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    type Log = Rc<RefCell<Vec<(State, bool, u32)>>>;
    fn link() -> (Link<u8>, Log) {
        let log: Log = Default::default();
        let l = log.clone();
        (Link::new(Box::new(move |e| l.borrow_mut().push((e.state, e.changed, e.attempt)))), log)
    }
    fn gone(c: u32) -> Result<u8, String> { Err(format!("COM4: open failed, error {c}")) }

    #[test] fn write_time_is_kept_in_ms() {
        note_write(Duration::from_micros(12_340));
        assert_eq!(last_write_ms(), Some(12.3));
        note_write(Duration::ZERO); // never 0: that means "none yet"
        assert_eq!(last_write_ms(), Some(0.0));
    }

    #[test] fn classify_errors() {
        assert_eq!(classify(&[]), State::NotFound);
        assert_eq!(classify(&["x: open failed, error 2".into()]), State::NotFound);
        assert_eq!(classify(&["x: open failed, error 5".into()]), State::Busy);
        assert_eq!(classify(&["x: open failed, error 50".into()]), State::Retrying);
    }

    #[test] fn backoff_then_reconnect() {
        let (mut l, log) = link();
        let t0 = Instant::now();
        let ports = vec!["COM4".to_string()];
        // attempts are only made when due: 0.5, 1, 2, 5, 5 s apart
        let mut now = t0;
        let mut tries = 0;
        for want in [0.5, 1.0, 2.0, 5.0, 5.0] {
            l.maintain(now, &ports, |_| { tries += 1; gone(5) });
            let before = tries;
            l.maintain(now + Duration::from_secs_f64(want - 0.1), &ports, |_| { tries += 1; gone(5) });
            assert_eq!(tries, before, "too early for {want}");
            now += Duration::from_secs_f64(want);
        }
        assert_eq!(tries, 5);
        let busy: Vec<_> = log.borrow().iter().filter(|e| e.1).cloned().collect();
        assert_eq!(busy, vec![(State::Busy, true, 1)], "one change only, not one per attempt");
        l.maintain(now, &ports, |_| Ok(7));
        assert!(l.ready());
        assert_eq!(l.disp, Some(7));
        assert_eq!(log.borrow().last().unwrap(), &(State::Connected, true, 0));
    }

    #[test] fn send_failure_starts_retry() {
        let (mut l, _) = link();
        let now = Instant::now();
        l.maintain(now, &["COM4".to_string()], |_| Ok(1));
        assert!(l.send(now, |_| Ok(0)));
        assert!(!l.send(now, |_| Err("write failed, error 31".into())));
        assert!(l.disp.is_none() && !l.ready());
        assert!(!l.send(now, |_| Ok(0)), "no display, nothing sent");
        l.maintain(now + Duration::from_secs(1), &["COM4".to_string()], |_| Ok(2));
        assert!(l.ready());
    }

    #[test] fn no_port_is_not_found() {
        let (mut l, log) = link();
        l.maintain(Instant::now(), &[], |_| Ok(1));
        assert_eq!(log.borrow()[0].0, State::NotFound);
    }
}
