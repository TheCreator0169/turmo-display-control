//! One Monitor at a time (`%APPDATA%\TURMO\monitor.lock`, same file and rules as turmo_runtime.py),
//! the GUI's stop-request file, and Ctrl+C. A lock holder counts only if it is a TURMO-Monitor
//! process, so a reused PID is a stale lock.
//! shortcut: a Monitor run from source as python.exe is not recognised (only exe names are read).
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn QueryFullProcessImageNameW(h: isize, flags: u32, buf: *mut u16, size: *mut u32) -> i32;
    fn CloseHandle(h: isize) -> i32;
    fn CreateMutexW(attr: *const c_void, owner: i32, name: *const u16) -> isize;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    fn ReleaseMutex(h: isize) -> i32;
    fn SetConsoleCtrlHandler(f: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
}

/// Portable mode: a file named `portable` beside the exe keeps everything in a `data` folder there.
pub fn portable_in(exe_dir: &std::path::Path) -> Option<PathBuf> { exe_dir.join("portable").is_file().then(|| exe_dir.join("data")) }

fn portable() -> Option<&'static PathBuf> {
    static P: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    P.get_or_init(|| portable_in(std::env::current_exe().ok()?.parent()?)).as_ref()
}

/// `%APPDATA%\TURMO` (created on demand), where the GUI and the Monitor meet; `data` beside the exe in portable mode.
pub fn config_dir() -> PathBuf {
    let d = portable().cloned().unwrap_or_else(|| {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from)).unwrap_or_default();
        base.join("TURMO")
    });
    let _ = std::fs::create_dir_all(&d);
    d
}

/// `%LOCALAPPDATA%\TURMO` (logs, Monitor error file); `data\local` beside the exe in portable mode.
pub fn local_dir() -> PathBuf {
    let d = portable().map(|p| p.join("local")).unwrap_or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("TURMO"));
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn lock_path() -> PathBuf { config_dir().join("monitor.lock") }
pub fn stop_request_path() -> PathBuf { config_dir().join("stop_monitor.request") }

/// Does `pid` belong to a TURMO-Monitor process? A process we may not open counts as dead (as psutil's AccessDenied did).
fn holder_alive(pid: u32) -> bool {
    unsafe {
        let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if h == 0 { return false; }
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0;
        CloseHandle(h);
        // the program's name only: a folder called turmo-monitor must not make any process a Monitor
        ok && String::from_utf16_lossy(&buf[..n as usize]).rsplit('\\').next().is_some_and(|f| f.to_lowercase().contains("turmo-monitor"))
    }
}

/// Only one process at a time may replace a stale lock. The same named mutex as the Python Monitor,
/// so the two interlock; the system frees it if its owner dies.
struct TakeoverGuard(isize);
impl TakeoverGuard {
    fn new() -> TakeoverGuard {
        let name: Vec<u16> = r"Local\TURMO-monitor-lock-takeover".encode_utf16().chain(Some(0)).collect();
        let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if h != 0 { unsafe { WaitForSingleObject(h, 5000) }; }
        TakeoverGuard(h)
    }
}
impl Drop for TakeoverGuard {
    fn drop(&mut self) { if self.0 != 0 { unsafe { ReleaseMutex(self.0); CloseHandle(self.0); } } }
}

fn write_pid(p: &std::path::Path) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::OpenOptions::new().write(true).create_new(true).open(p)?.write_all(std::process::id().to_string().as_bytes())
}

/// The PID of the Monitor that holds the lock now (what the GUI shows and stops), if it really is one.
pub fn holder_pid() -> Option<u32> {
    let pid = std::fs::read_to_string(lock_path()).ok()?.trim().parse::<u32>().ok()?;
    holder_alive(pid).then_some(pid)
}

/// True when we hold the lock, false when another Monitor runs.
pub fn acquire() -> bool { acquire_at(&lock_path(), holder_alive) }

fn acquire_at(p: &std::path::Path, alive: impl Fn(u32) -> bool) -> bool {
    match write_pid(p) {
        Ok(()) => return true,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return true, // locking fails (read-only folder): run anyway rather than block monitoring
    }
    let _guard = TakeoverGuard::new();
    let read = || std::fs::read_to_string(p).ok().and_then(|s| s.trim().parse::<u32>().ok());
    // A new holder creates the file, then writes its PID: an empty file may be that instant, not a stale lock.
    let pid = read().or_else(|| { std::thread::sleep(std::time::Duration::from_millis(200)); read() }).unwrap_or(0); // gone or damaged: stale
    if pid == std::process::id() { return true; }
    if pid != 0 && alive(pid) { return false; }
    let _ = std::fs::remove_file(p);
    write_pid(p).is_ok()
}

/// Every tick: keep the lock file true. Missing or stale: write our PID back (the GUI then sees us and
/// will not start a second Monitor). Another live Monitor holds it: Err(its PID), we are the duplicate and must leave.
pub fn keep_or_yield() -> Result<(), u32> { keep_at(&lock_path(), holder_alive) }

fn keep_at(p: &std::path::Path, alive: impl Fn(u32) -> bool) -> Result<(), u32> {
    let text = std::fs::read_to_string(p);
    match text.as_ref().ok().and_then(|s| s.trim().parse::<u32>().ok()) {
        Some(pid) if pid == std::process::id() => Ok(()),
        Some(pid) if alive(pid) => Err(pid),
        Some(_) => { let _ = std::fs::remove_file(p); let _ = write_pid(p); Ok(()) }
        None if text.is_err() => { let _ = write_pid(p); Ok(()) } // gone
        None => Ok(()), // being written by a new holder: look again next tick
    }
}

/// Removes the lock when dropped, but only if it is ours.
pub struct LockGuard;
impl Drop for LockGuard {
    fn drop(&mut self) {
        let p = lock_path();
        if std::fs::read_to_string(&p).is_ok_and(|s| s.trim() == std::process::id().to_string()) { let _ = std::fs::remove_file(p); }
    }
}

static STOP: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn on_ctrl(_kind: u32) -> i32 { STOP.store(true, Ordering::SeqCst); 1 }
/// Ctrl+C, Ctrl+Break and closing the console ask for a graceful stop instead of killing the process.
pub fn handle_ctrl_c() { unsafe { SetConsoleCtrlHandler(Some(on_ctrl), 1) }; }
pub fn stopping() -> bool { STOP.load(Ordering::SeqCst) }

/// The GUI's graceful-stop channel: it writes the file, the loop deletes it and stops.
pub fn stop_requested() -> bool {
    let p = stop_request_path();
    p.exists() && { let _ = std::fs::remove_file(p); true }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("turmo-lock-{name}-{}", std::process::id())); let _ = std::fs::create_dir_all(&d); d }

    #[test] fn a_portable_marker_moves_the_data_beside_the_exe() {
        let d = dir("portable");
        let _ = std::fs::remove_file(d.join("portable"));
        assert_eq!(portable_in(&d), None);
        std::fs::write(d.join("portable"), "").unwrap();
        assert_eq!(portable_in(&d), Some(d.join("data")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test] fn free_lock_is_taken() {
        let p = dir("free").join("monitor.lock");
        let _ = std::fs::remove_file(&p);
        assert!(acquire_at(&p, |_| false));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), std::process::id().to_string());
    }
    #[test] fn live_holder_blocks_and_stale_is_replaced() {
        let p = dir("held").join("monitor.lock");
        std::fs::write(&p, "4242").unwrap();
        assert!(!acquire_at(&p, |pid| pid == 4242), "a running Monitor holds it");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "4242", "its lock is left alone");
        assert!(acquire_at(&p, |_| false), "a dead holder is stale");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), std::process::id().to_string());
    }
    #[test] fn lock_is_written_back_when_it_vanishes() {
        // The 2026-12-14 case: a Monitor kept running with no lock, the GUI saw "not running" and started a second one.
        let p = dir("vanish").join("monitor.lock");
        let _ = std::fs::remove_file(&p);
        assert_eq!(keep_at(&p, |_| false), Ok(()));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), std::process::id().to_string());
        assert_eq!(keep_at(&p, |_| false), Ok(()), "ours: nothing to do");
    }
    #[test] fn a_duplicate_yields_to_the_live_holder() {
        let p = dir("dup").join("monitor.lock");
        std::fs::write(&p, "4242").unwrap();
        assert_eq!(keep_at(&p, |pid| pid == 4242), Err(4242));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "4242", "the holder's lock is left alone");
        assert_eq!(keep_at(&p, |_| false), Ok(()), "a dead holder is replaced");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), std::process::id().to_string());
    }
    #[test] fn damaged_lock_is_stale() {
        let p = dir("bad").join("monitor.lock");
        std::fs::write(&p, "not a pid").unwrap();
        assert!(acquire_at(&p, |_| true));
    }
    #[test] fn own_pid_is_ours_and_we_are_not_a_monitor() {
        assert!(!holder_alive(std::process::id()), "the test exe is not named turmo-monitor");
        assert!(!holder_alive(0xFFFF_FFF0));
    }
}
