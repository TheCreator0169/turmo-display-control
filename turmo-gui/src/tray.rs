//! System tray, straight Win32 (no crate): icon, left click = show, right click = menu, tooltip and Windows notifications follow the display link.
//! Everything runs on its own thread and talks to the window through ShowWindow, so it works while the window is hidden.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};

const TITLE: &str = "TURMO Display Control";
pub const ICON_PNG: &[u8] = include_bytes!("../assets/turmo_icon.png");

const WM_TRAY: u32 = 0x8001; // WM_APP + 1
const WM_TIMER: u32 = 0x113;
const WM_LBUTTONUP: usize = 0x202;
const WM_RBUTTONUP: usize = 0x205;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE_ICON_TIP: u32 = 0x7;
const NIF_INFO: u32 = 0x10;
const NIIF_INFO: u32 = 1;
const NIIF_USER: u32 = 4; // the icon in `balloon_icon`
const NIIF_LARGE_ICON: u32 = 0x20;
const SW_HIDE: i32 = 0;
const SW_RESTORE: i32 = 9;
const ID_OPEN: usize = 1;
const ID_START: usize = 2;
const ID_STOP: usize = 3;
const ID_QUIT: usize = 4;
const CLASS: &str = "TurmoTrayWindow";

#[repr(C)]
pub(crate) struct WndClass { pub style: u32, pub proc_: unsafe extern "system" fn(isize, u32, usize, isize) -> isize, pub cls_extra: i32, pub wnd_extra: i32, pub instance: isize,
    pub icon: isize, pub cursor: isize, pub background: isize, pub menu: *const u16, pub class: *const u16 }
#[repr(C)]
struct NotifyIcon { size: u32, hwnd: isize, id: u32, flags: u32, callback: u32, icon: isize, tip: [u16; 128], state: u32, state_mask: u32,
    info: [u16; 256], version: u32, info_title: [u16; 64], info_flags: u32, guid: [u8; 16], balloon_icon: isize }
#[repr(C)]
#[derive(Default)]
pub(crate) struct Pt { pub x: i32, pub y: i32 }
#[repr(C)]
pub(crate) struct Msg { pub hwnd: isize, pub message: u32, pub wparam: usize, pub lparam: isize, pub time: u32, pub pt: Pt }

unsafe extern "system" {
    fn RegisterClassW(c: *const WndClass) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, param: isize) -> isize;
    fn DefWindowProcW(h: isize, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut Msg, h: isize, min: u32, max: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn RegisterWindowMessageW(s: *const u16) -> u32;
    fn CreatePopupMenu() -> isize;
    fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(menu: isize, flags: u32, x: i32, y: i32, reserved: i32, hwnd: isize, rect: *const u8) -> i32;
    fn DestroyMenu(menu: isize) -> i32;
    fn GetCursorPos(p: *mut Pt) -> i32;
    fn SetForegroundWindow(h: isize) -> i32;
    fn PostMessageW(h: isize, m: u32, w: usize, l: isize) -> i32;
    fn CreateIcon(inst: isize, w: i32, h: i32, planes: u8, bits: u8, and_bits: *const u8, xor_bits: *const u8) -> isize;
    fn EnumWindows(f: unsafe extern "system" fn(isize, isize) -> i32, l: isize) -> i32;
    fn GetWindowThreadProcessId(h: isize, pid: *mut u32) -> u32;
    fn GetWindowTextW(h: isize, buf: *mut u16, n: i32) -> i32;
    fn ShowWindow(h: isize, cmd: i32) -> i32;
    fn FindWindowW(class: *const u16, name: *const u16) -> isize;
    fn SetTimer(h: isize, id: usize, ms: u32, f: usize) -> usize;
}
#[link(name = "shell32")]
unsafe extern "system" { fn Shell_NotifyIconW(msg: u32, d: *mut NotifyIcon) -> i32; }
unsafe extern "system" { fn CreateMutexW(a: *const u8, owner: i32, name: *const u16) -> isize; fn GetLastError() -> u32; fn GetModuleHandleW(n: *const u16) -> isize; fn GetCurrentProcessId() -> u32; }

/// Frames still to draw before --startup hides the window: eframe shows it after its first frames, so hiding must come later (0 = nothing to do).
pub static START_HIDDEN: AtomicU32 = AtomicU32::new(0);
static READY: AtomicBool = AtomicBool::new(false);
static ICON: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static TIP: Mutex<String> = Mutex::new(String::new());
static FOUND: AtomicIsize = AtomicIsize::new(0);
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
/// Set by a left click on the icon; the window loop opens or closes the quick panel (see quick_panel.rs).
pub static PANEL_CLICK: AtomicBool = AtomicBool::new(false);
/// Lets the tray thread wake the window loop.
pub static CTX: std::sync::OnceLock<eframe::egui::Context> = std::sync::OnceLock::new();

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// True once the icon is in the tray: only then does the close button hide the window instead of ending the app.
pub fn ready() -> bool { READY.load(Relaxed) }

/// Tooltip text for a Monitor link state (None or "connected": just the name).
pub fn tip_for(state: Option<&str>) -> String {
    let more = match state { Some("retrying") => "Reconnecting…", Some("busy") => "Port busy", Some("not_found") => "Display not found", _ => "" };
    if more.is_empty() { "TURMO Display".into() } else { format!("TURMO Display - {}", crate::tr(more)) }
}

/// The GUI window of this process (visible or hidden), 0 if none.
fn window() -> isize {
    unsafe extern "system" fn each(h: isize, _: isize) -> i32 {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, &mut pid) };
        if pid == unsafe { GetCurrentProcessId() } {
            let mut b = [0u16; 64];
            let n = unsafe { GetWindowTextW(h, b.as_mut_ptr(), 64) } as usize;
            if String::from_utf16_lossy(&b[..n]) == TITLE { FOUND.store(h, Relaxed); return 0; }
        }
        1
    }
    FOUND.store(0, Relaxed);
    unsafe { EnumWindows(each, 0) };
    FOUND.load(Relaxed)
}

/// False when another GUI already runs: that one is brought to the front and this process should exit.
pub fn first_instance() -> bool {
    let m = unsafe { CreateMutexW(std::ptr::null(), 0, wide("Local\\TURMO-GUI").as_ptr()) };
    if m != 0 && unsafe { GetLastError() } == 183 { // ERROR_ALREADY_EXISTS
        let h = unsafe { FindWindowW(std::ptr::null(), wide(TITLE).as_ptr()) };
        if h != 0 { unsafe { ShowWindow(h, SW_RESTORE); SetForegroundWindow(h); } }
        return false;
    }
    true // the mutex handle stays open for the life of the process
}

pub fn show() { let h = window(); if h != 0 { unsafe { ShowWindow(h, SW_RESTORE); SetForegroundWindow(h); } } }
pub fn hide() { let h = window(); if h != 0 { unsafe { ShowWindow(h, SW_HIDE); } } }

/// 1024² RGBA to a square box-filtered RGBA of `size`.
fn shrink(rgba: &[u8], from: usize, size: usize) -> Vec<u8> {
    let k = from / size;
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size { for x in 0..size {
        let mut s = [0u32; 4];
        for dy in 0..k { for dx in 0..k { let i = ((y * k + dy) * from + x * k + dx) * 4; for c in 0..4 { s[c] += rgba[i + c] as u32; } } }
        out.extend(s.iter().map(|v| (v / (k * k) as u32) as u8));
    } }
    out
}

/// The icon file decoded: (RGBA, side).
fn decode() -> Option<(Vec<u8>, usize)> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(ICON_PNG));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    (info.color_type == png::ColorType::Rgba && info.width == info.height).then_some((buf, info.width as usize))
}

/// RGBA pixels of the window icon (64 px).
pub fn window_icon() -> Option<eframe::egui::IconData> {
    let (rgba, w) = decode()?;
    (w % 64 == 0).then(|| eframe::egui::IconData { rgba: shrink(&rgba, w, 64), width: 64, height: 64 })
}

fn make_icon() -> isize {
    const S: usize = 32;
    let Some((rgba, w)) = decode() else { return 0 };
    if w % S != 0 { return 0; }
    let mut bgra = shrink(&rgba, w, S);
    for p in bgra.chunks_mut(4) { p.swap(0, 2); }
    let mask = [0u8; S / 8 * S];
    unsafe { CreateIcon(0, S as i32, S as i32, 1, 32, mask.as_ptr(), bgra.as_ptr()) }
}

fn notify(hwnd: isize, op: u32) {
    let mut d: NotifyIcon = unsafe { std::mem::zeroed() };
    d.size = size_of::<NotifyIcon>() as u32;
    d.hwnd = hwnd;
    d.id = 1;
    d.flags = NIF_MESSAGE_ICON_TIP;
    d.callback = WM_TRAY;
    d.icon = ICON.load(Relaxed);
    for (i, c) in TIP.lock().map(|t| t.clone()).unwrap_or_default().encode_utf16().take(127).enumerate() { d.tip[i] = c; }
    if unsafe { Shell_NotifyIconW(op, &mut d) } != 0 && op == NIM_ADD { READY.store(true, Relaxed); }
}

/// Windows notification (a balloon on the tray icon) with `text`; the title is the app name.
fn balloon(hwnd: isize, text: &str) {
    let mut d: NotifyIcon = unsafe { std::mem::zeroed() };
    d.size = size_of::<NotifyIcon>() as u32;
    d.hwnd = hwnd;
    d.id = 1;
    d.flags = NIF_INFO;
    let logo = ICON.load(Relaxed);
    (d.info_flags, d.balloon_icon) = if logo != 0 { (NIIF_USER | NIIF_LARGE_ICON, logo) } else { (NIIF_INFO, 0) }; // the TURMO logo, not the blue "i"
    for (i, c) in text.encode_utf16().take(255).enumerate() { d.info[i] = c; }
    for (i, c) in "TURMO Display".encode_utf16().enumerate() { d.info_title[i] = c; }
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &mut d) };
}

/// What the display link did, for the notifications: "lost" only after two polls (4 s) off the link, so a blink is silent;
/// nothing is said before the link was seen up once, or while the Monitor is stopped.
#[derive(Default)]
struct LinkWatch { up: bool, bad: u8, lost: bool }

#[derive(Debug, PartialEq)]
enum LinkEvent { Lost, Back }

impl LinkWatch {
    const fn new() -> Self { LinkWatch { up: false, bad: 0, lost: false } }

    /// `state` is the Monitor's link state, `None` when no Monitor runs.
    fn step(&mut self, state: Option<&str>) -> Option<LinkEvent> {
        match state {
            Some("connected") => {
                self.up = true;
                self.bad = 0;
                if std::mem::take(&mut self.lost) { return Some(LinkEvent::Back); }
            }
            Some(_) if self.up && !self.lost => {
                self.bad = self.bad.saturating_add(1);
                if self.bad >= 2 { self.lost = true; return Some(LinkEvent::Lost); }
            }
            Some(_) => {}
            None => *self = LinkWatch::new(),
        }
        None
    }
}

static WATCH: Mutex<LinkWatch> = Mutex::new(LinkWatch::new());

fn menu(hwnd: isize) {
    unsafe {
        let m = CreatePopupMenu();
        for (id, text) in [(ID_OPEN, "Open TURMO"), (0, ""), (ID_START, "Start Monitor"), (ID_STOP, "Stop Monitor"), (0, ""), (ID_QUIT, "Quit")] {
            if id == 0 { AppendMenuW(m, 0x800, 0, std::ptr::null()); } else { AppendMenuW(m, 0, id, wide(crate::tr(text)).as_ptr()); }
        }
        let mut p = Pt::default();
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd); // without it the menu stays open after a click elsewhere
        let id = TrackPopupMenu(m, 0x100 | 0x20 | 0x2, p.x, p.y, 0, hwnd, std::ptr::null()) as usize; // RETURNCMD | BOTTOMALIGN | RIGHTBUTTON
        PostMessageW(hwnd, 0, 0, 0);
        DestroyMenu(m);
        command(hwnd, id);
    }
}

fn command(hwnd: isize, id: usize) {
    match id {
        ID_OPEN => show(),
        ID_START => { std::thread::spawn(crate::start_monitor); }
        ID_STOP => { std::thread::spawn(crate::stop_monitor); }
        ID_QUIT => quit_with(hwnd),
        _ => {}
    }
}

fn quit_with(hwnd: isize) { std::thread::spawn(move || { crate::stop_own_monitor(); notify(hwnd, NIM_DELETE); std::process::exit(0); }); }

// The quick panel is a borderless window: Windows 11 rounds it by 8 px, like the main window, but the surface is not
// transparent, so a 16 px corner drawn by egui leaves black wedges. Let Windows do the rounding (anti-aliased) and
// colour its 1 px border like the panel's outline; egui draws a square frame.
#[link(name = "dwmapi")]
unsafe extern "system" { fn DwmSetWindowAttribute(h: isize, attr: u32, v: *const u32, size: u32) -> i32; }
pub fn round_panel(border: [u8; 3]) {
    let h = unsafe { FindWindowW(std::ptr::null(), wide("TURMO quick panel").as_ptr()) };
    if h == 0 { return; }
    let (round, colour) = (2u32, border[0] as u32 | (border[1] as u32) << 8 | (border[2] as u32) << 16); // DWMWCP_ROUND, COLORREF
    unsafe { DwmSetWindowAttribute(h, 33, &round, 4); DwmSetWindowAttribute(h, 34, &colour, 4); }
}

/// Quit like the tray menu's Quit (the close button does this when "Hide to tray on close" is off).
pub fn quit() { quit_with(TRAY_HWND.load(Relaxed)); }

/// Re-reads the link state every 2 s and only touches the tray when the tooltip changes.
fn refresh_tip(hwnd: isize) {
    let state = if turmo_monitor::lock::holder_pid().is_some() { crate::link_status().map(|l| l.0) } else { None };
    // A Monitor that runs but has no current status (stale file) counts as a link that is down, not as "no Monitor".
    let watched = if turmo_monitor::lock::holder_pid().is_some() { Some(state.as_deref().unwrap_or("retrying")) } else { None };
    let event = WATCH.lock().ok().and_then(|mut w| w.step(watched));
    let notify_on = crate::settings_page::raw().get(crate::settings_page::LINK_NOTICE_KEY).and_then(serde_json::Value::as_bool).unwrap_or(true);
    match event {
        _ if !notify_on => {}
        Some(LinkEvent::Lost) => balloon(hwnd, crate::tr("Display disconnected")),
        Some(LinkEvent::Back) => balloon(hwnd, crate::tr("Display connected again")),
        None => {}
    }
    let tip = tip_for(state.as_deref());
    if let Ok(mut t) = TIP.lock() && *t != tip { *t = tip; drop(t); notify(hwnd, NIM_MODIFY); }
}

unsafe extern "system" fn proc_(h: isize, m: u32, w: usize, l: isize) -> isize {
    if m == WM_TRAY {
        match l as usize & 0xFFFF {
            WM_LBUTTONUP => match CTX.get() { Some(c) => { PANEL_CLICK.store(true, Relaxed); c.request_repaint(); } None => show() },
            WM_RBUTTONUP => menu(h),
            _ => {}
        }
        return 0;
    }
    if m == WM_TIMER { refresh_tip(h); return 0; }
    if m != 0 && m == TASKBAR_CREATED.load(Relaxed) { notify(h, NIM_ADD); return 0; } // Explorer restarted
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Starts the tray thread (a no-op failure leaves `ready()` false, and the window then closes normally).
pub fn start() {
    std::thread::spawn(|| unsafe {
        let icon = make_icon();
        if icon == 0 { return; }
        ICON.store(icon, Relaxed);
        if let Ok(mut t) = TIP.lock() { *t = tip_for(None); }
        TASKBAR_CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Relaxed);
        let (class, inst) = (wide(CLASS), GetModuleHandleW(std::ptr::null()));
        let wc = WndClass { style: 0, proc_, cls_extra: 0, wnd_extra: 0, instance: inst, icon: 0, cursor: 0, background: 0, menu: std::ptr::null(), class: class.as_ptr() };
        if RegisterClassW(&wc) == 0 { return; }
        let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, -3 /* HWND_MESSAGE */, 0, inst, 0);
        if hwnd == 0 { return; }
        TRAY_HWND.store(hwnd, Relaxed);
        notify(hwnd, NIM_ADD);
        SetTimer(hwnd, 1, 2000, 0);
        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_link_is_told_once_after_two_polls_and_its_return_once() {
        let mut w = LinkWatch::new();
        assert_eq!(w.step(Some("not_found")), None); // never seen up: silent (display unplugged at start)
        assert_eq!(w.step(Some("not_found")), None);
        assert_eq!(w.step(Some("connected")), None);
        assert_eq!(w.step(Some("retrying")), None); // one bad poll: a blink
        assert_eq!(w.step(Some("connected")), None);
        assert_eq!(w.step(Some("retrying")), None);
        assert_eq!(w.step(Some("retrying")), Some(LinkEvent::Lost));
        assert_eq!(w.step(Some("retrying")), None); // told once
        assert_eq!(w.step(Some("connected")), Some(LinkEvent::Back));
        assert_eq!(w.step(Some("connected")), None);
        assert_eq!(w.step(Some("retrying")), None);
        assert_eq!(w.step(None), None); // Monitor stopped by the user: reset, no message
        assert_eq!(w.step(Some("not_found")), None);
        assert_eq!(w.step(Some("not_found")), None);
    }

    #[test]
    fn tooltip_follows_the_link() {
        assert_eq!(tip_for(None), "TURMO Display");
        assert_eq!(tip_for(Some("connected")), "TURMO Display");
        assert!(tip_for(Some("retrying")).ends_with("Reconnecting…"));
        assert!(tip_for(Some("busy")).contains("busy"));
    }

    #[test]
    fn icon_shrinks_to_a_32_square() {
        assert_ne!(make_icon(), 0);
        let px = vec![200u8; 64 * 64 * 4];
        assert_eq!(shrink(&px, 64, 32).len(), 32 * 32 * 4);
        assert!(shrink(&px, 64, 32).iter().all(|&v| v == 200));
    }

    #[test]
    fn notify_struct_has_the_size_windows_expects() {
        // NOTIFYICONDATAW (Vista and later) is 976 bytes on x64: a wrong size makes Shell_NotifyIcon refuse the balloon without any error
        assert_eq!(size_of::<NotifyIcon>(), 976);
    }
}
