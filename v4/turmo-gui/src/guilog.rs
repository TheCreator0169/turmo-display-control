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

pub fn line(msg: &str) {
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

pub fn init() {
    line(&format!("--- start {} pid {}", env!("CARGO_PKG_VERSION"), std::process::id()));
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
            if quiet >= 6 && !reported { line(&format!("UI thread silent for {quiet}s (window frozen?)")); reported = true; }
            if quiet < 6 && reported { line("UI thread alive again"); reported = false; }
        }
    });
}

/// Logs a frame that took too long to build (the UI feels frozen above ~100 ms).
pub struct Frame(std::time::Instant, usize);
impl Frame { pub fn new(page: usize) -> Self { Frame(std::time::Instant::now(), page) } }
impl Drop for Frame {
    fn drop(&mut self) { let ms = self.0.elapsed().as_millis(); if ms > 80 { line(&format!("slow frame: {ms} ms (page {})", self.1)); } }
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
