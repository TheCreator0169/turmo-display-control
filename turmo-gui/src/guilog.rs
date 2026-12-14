//! GUI log (`%LOCALAPPDATA%\TURMO\logs\gui.log`): events, panics and a frozen-window watchdog.
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, atomic::{AtomicU64, Ordering::Relaxed}};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use turmo_monitor::render::LocalTime;

static BEAT: AtomicU64 = AtomicU64::new(0);
const MAX_BYTES: u64 = 512 * 1024;

fn path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("TURMO").join("logs").join("gui.log")
}

fn now_s() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

// ---- Settings > Logs (as in v3): on/off, how long, how much ----

static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub const KEEP_DAYS: [u32; 5] = [1, 3, 7, 14, 30];
pub const MAX_MB: [u32; 4] = [10, 20, 50, 100];
/// Off: no log file is written (the switch in Settings > Logs).
pub fn set_enabled(on: bool) { ENABLED.store(on, Relaxed); }
pub fn dir() -> PathBuf { path().parent().map(PathBuf::from).unwrap_or_default() }

/// (keep days, size cap in MB) from settings.json, a value outside the choices falls back to 7 days / 20 MB.
pub fn rules() -> (u32, u32) {
    let s = crate::settings_page::raw();
    let pick = |k: &str, ok: &[u32], d: u32| s.get(k).and_then(serde_json::Value::as_u64).map(|v| v as u32).filter(|v| ok.contains(v)).unwrap_or(d);
    (pick("log_keep_days", &KEEP_DAYS, 7), pick("log_max_mb", &MAX_MB, 20))
}

/// (file count, bytes) of the logs folder.
pub fn stats() -> (usize, u64) {
    let Ok(rd) = std::fs::read_dir(dir()) else { return (0, 0) };
    rd.flatten().filter_map(|e| e.metadata().ok().filter(|m| m.is_file())).fold((0, 0), |(n, b), m| (n + 1, b + m.len()))
}

/// Which files to delete: older than `keep_days`, then the oldest while the folder is over `max_mb`.
/// `files` is (name, bytes, age in seconds). The live `gui.log` and the newest other file (the last crash) are always spared.
fn doomed(files: &[(String, u64, u64)], keep_days: u32, max_mb: u32) -> Vec<String> {
    let mut by_age: Vec<&(String, u64, u64)> = files.iter().collect();
    by_age.sort_by_key(|f| f.2); // newest first
    let newest_other = by_age.iter().find(|f| f.0 != "gui.log").map(|f| f.0.clone());
    let spared = |n: &str| n == "gui.log" || newest_other.as_deref() == Some(n);
    let mut out: Vec<&(String, u64, u64)> = by_age.iter().copied().filter(|f| !spared(&f.0) && f.2 > keep_days as u64 * 86400).collect();
    let mut left: u64 = files.iter().map(|f| f.1).sum::<u64>() - out.iter().map(|f| f.1).sum::<u64>();
    for f in by_age.iter().rev() { // oldest first
        if left <= max_mb as u64 * 1048576 { break; }
        if !spared(&f.0) && !out.iter().any(|o| o.0 == f.0) { out.push(f); left -= f.1; }
    }
    out.into_iter().map(|f| f.0.clone()).collect()
}

/// Deletes what `doomed` picks; (files removed, bytes removed). A file in use is skipped.
pub fn sweep(keep_days: u32, max_mb: u32) -> (usize, u64) {
    let now = SystemTime::now();
    let Ok(rd) = std::fs::read_dir(dir()) else { return (0, 0) };
    let files: Vec<(String, u64, u64)> = rd.flatten().filter_map(|e| {
        let m = e.metadata().ok().filter(|m| m.is_file())?;
        let age = m.modified().ok().and_then(|t| now.duration_since(t).ok()).map_or(0, |d| d.as_secs());
        Some((e.file_name().to_string_lossy().into_owned(), m.len(), age))
    }).collect();
    let (mut n, mut bytes) = (0, 0);
    for name in doomed(&files, keep_days, max_mb) {
        if std::fs::remove_file(dir().join(&name)).is_ok() { n += 1; bytes += files.iter().find(|f| f.0 == name).map_or(0, |f| f.1); }
    }
    (n, bytes)
}

pub fn line(msg: &str) {
    if !ENABLED.load(Relaxed) { return; }
    let p = path();
    let _ = std::fs::create_dir_all(p.parent().unwrap_or(&p));
    // shortcut: one rotation (gui.log -> gui.log.1), no older history.
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > MAX_BYTES) { let _ = std::fs::rename(&p, p.with_extension("log.1")); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{} {msg}", LocalTime::now().strftime("%Y-%m-%d %H:%M:%S"));
    }
}

/// Called once per frame: proves the UI thread is alive.
pub fn beat() { BEAT.store(now_s(), Relaxed); }

/// Last start-up or frame step the UI thread reached: the watchdog prints it, so a freeze says where it stopped.
static AT: Mutex<&'static str> = Mutex::new("before the window");
pub fn at(step: &'static str) { *AT.lock().unwrap_or_else(|e| e.into_inner()) = step; }

pub fn init() {
    set_enabled(crate::settings_page::raw().get("logging_enabled").and_then(serde_json::Value::as_bool).unwrap_or(true));
    // old logs go at start and once a day while the GUI runs (no extra process, no scheduled task)
    std::thread::spawn(|| loop {
        let (days, mb) = rules();
        sweep(days, mb);
        std::thread::sleep(Duration::from_secs(24 * 3600));
    });
    line(&format!("--- start {} pid {}", crate::VERSION, std::process::id()));
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        line(&format!("PANIC on {:?}: {info}\n{}", std::thread::current().name(), std::backtrace::Backtrace::force_capture()));
        prev(info);
    }));
    beat();
    std::thread::spawn(|| {
        let mut reported = false;
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let quiet = now_s().saturating_sub(BEAT.load(Relaxed));
            // the UI repaints at least every 0.8 s while the window is shown
            if quiet >= 6 && !reported { line(&format!("UI thread silent for {quiet}s (window frozen?), last step: {}", *AT.lock().unwrap_or_else(|e| e.into_inner()))); reported = true; }
            if quiet < 6 && reported { line("UI thread alive again"); reported = false; }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::doomed;
    const DAY: u64 = 86400;
    fn f(n: &str, mb: u64, days: u64) -> (String, u64, u64) { (n.into(), mb * 1048576, days * DAY) }

    #[test]
    fn old_logs_go_but_the_live_log_and_the_last_crash_stay() {
        let files = [f("gui.log", 1, 40), f("gui.log.1", 1, 30), f("crash-a.log", 1, 20), f("crash-b.log", 1, 10)];
        let mut d = doomed(&files, 7, 100);
        d.sort();
        assert_eq!(d, ["crash-a.log", "gui.log.1"], "gui.log is live and crash-b is the newest other file: both stay even though older than 7 days");
    }

    #[test]
    fn the_size_cap_removes_the_oldest_first() {
        let files = [f("gui.log", 4, 0), f("a.log", 4, 3), f("b.log", 4, 2), f("c.log", 4, 1)];
        assert_eq!(doomed(&files, 30, 10), ["a.log", "b.log"]);
    }
}

/// Logs a frame that took too long to build (the UI feels frozen above ~100 ms).
pub struct Frame(std::time::Instant, usize);
impl Frame { pub fn new(page: usize) -> Self { Frame(std::time::Instant::now(), page) } }
impl Drop for Frame {
    fn drop(&mut self) { at("between frames"); let ms = self.0.elapsed().as_millis(); if ms > 80 { line(&format!("slow frame: {ms} ms (page {})", self.1)); } }
}

#[link(name = "user32")]
unsafe extern "system" { fn GetAsyncKeyState(key: i32) -> i16; }

/// Logs mouse buttons / focus as egui receives them, and a press egui still holds while Windows says the button is up
/// (that would make every later click look like part of a drag).
pub fn input(ctx: &eframe::egui::Context) {
    use eframe::egui::Event;
    static STUCK: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    ctx.input(|i| {
        for e in &i.events {
            match e {
                Event::PointerButton { pos, button, pressed, .. } => line(&format!("input: {button:?} {} at ({:.0},{:.0})", if *pressed { "down" } else { "up" }, pos.x, pos.y)),
                Event::PointerGone => line("input: pointer gone"),
                Event::WindowFocused(f) => line(&format!("input: focus {f}")),
                _ => {}
            }
        }
        let os_down = unsafe { GetAsyncKeyState(0x01) } < 0;
        let mut s = STUCK.lock().unwrap_or_else(|e| e.into_inner());
        if i.pointer.primary_down() && !os_down {
            match *s {
                None => *s = Some(std::time::Instant::now()),
                Some(t) if t.elapsed().as_millis() > 1000 => { line("input: egui holds a press that Windows released (stuck pointer)"); *s = Some(std::time::Instant::now() + Duration::from_secs(3600)); }
                _ => {}
            }
        } else { *s = None; }
    });
}
