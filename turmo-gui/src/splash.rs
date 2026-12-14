//! Start-up logo (as in v3): a transparent borderless window shows the T sliding out into TURMO; a white-and-black copy of the
//! logo is wiped over the grey ghost as the real start-up milestones are reached. No background, no bar, no number.
//! Runs on its own thread, so the animation does not wait for the window being built. Off: Settings > Startup.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

const W: usize = 400;
const H: usize = 240;
const FRAMES: usize = 49;
const INK: (i32, i32) = (60, 339); // first and last inked column (assets/loading_meta.json)
const LEAD_IN: f64 = 0.45; // seconds of T alone
const REVEAL: f64 = 1.2; // seconds for URMO to slide out
const HOLD: f64 = 0.3; // the finished logo stays this long
const GIVE_UP: f64 = 8.0; // closes anyway if a milestone never comes
const FILL_SPEED: f64 = 1.5; // the loaded part moves at most this share of the logo's width per second
const SOFT: f64 = 28.0; // soft edge between loaded and not loaded, px
/// Start-up milestones in order with their weights; unknown names are ignored.
const STEPS: [(&str, u32); 5] = [("settings", 10), ("monitor", 10), ("window", 30), ("app", 25), ("frame", 25)];

static REACHED: AtomicU32 = AtomicU32::new(0);
static DONE: AtomicBool = AtomicBool::new(true);

/// A milestone of the start-up is behind us.
pub fn step(name: &str) { if let Some(i) = STEPS.iter().position(|s| s.0 == name) { REACHED.fetch_or(1 << i, Relaxed); } }
/// True once the logo has gone (or never ran): the main window may show.
pub fn done() -> bool { DONE.load(Relaxed) }

/// Which frame to show `elapsed` seconds after the logo appeared (0 = T alone, FRAMES - 1 = wordmark).
fn frame_index(elapsed: f64) -> usize {
    if elapsed <= LEAD_IN { return 0; }
    let x = ((elapsed - LEAD_IN) / REVEAL).min(1.0);
    ((x * (FRAMES - 1) as f64).round() as usize).min(FRAMES - 1)
}

/// Loaded share (0..1): weight of the last milestone reached and everything before it, over the total.
fn step_target(mask: u32) -> f64 {
    let total: u32 = STEPS.iter().map(|s| s.1).sum();
    let reached = (0..STEPS.len()).rev().find(|i| mask & (1 << i) != 0).map_or(0, |i| i + 1);
    STEPS[..reached].iter().map(|s| s.1).sum::<u32>() as f64 / total as f64
}

/// Share of a pixel column that shows the logo (1) rather than the ghost (0) for a loaded share `value`.
fn cover(x: usize, value: f64) -> f64 {
    let edge = INK.0 as f64 + value * ((INK.1 - INK.0) as f64 + SOFT);
    ((edge - x as f64) / SOFT).clamp(0.0, 1.0)
}

/// Logo over ghost, left of the edge; both straight RGBA in, premultiplied BGRA out (what UpdateLayeredWindow wants).
fn wipe(logo: &[u8], ghost: &[u8], value: f64, out: &mut [u8]) {
    let m: Vec<f64> = (0..W).map(|x| cover(x, value)).collect();
    for (i, o) in out.chunks_exact_mut(4).enumerate() {
        let (l, g, k) = (&logo[i * 4..i * 4 + 4], &ghost[i * 4..i * 4 + 4], m[i % W]);
        let a = |p: &[u8], c: usize| p[c] as f64 * p[3] as f64 / 255.0; // premultiplied channel
        for (dst, src) in [(0, 2), (1, 1), (2, 0), (3, 3)] {
            let (lv, gv) = if src == 3 { (l[3] as f64, g[3] as f64) } else { (a(l, src), a(g, src)) };
            o[dst] = (gv + (lv - gv) * k).round() as u8;
        }
    }
}

fn decode(png_bytes: &[u8]) -> Option<Vec<u8>> {
    let mut r = png::Decoder::new(std::io::Cursor::new(png_bytes)).read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    (info.width as usize == W && info.height as usize == H && info.color_type == png::ColorType::Rgba).then_some(buf)
}

// ---- Win32: a per-pixel-alpha window, no crate ----

use crate::tray::{Msg, Pt, WndClass};
#[repr(C)] struct Sz { cx: i32, cy: i32 }
#[repr(C)] struct Blend { op: u8, flags: u8, alpha: u8, format: u8 }
#[repr(C)] struct BmpHeader { size: u32, width: i32, height: i32, planes: u16, bits: u16, compression: u32, image: u32, xppm: i32, yppm: i32, used: u32, important: u32 }

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(c: *const WndClass) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, param: isize) -> isize;
    fn DefWindowProcW(h: isize, m: u32, w: usize, l: isize) -> isize;
    fn UpdateLayeredWindow(h: isize, dst: isize, pos: *const Pt, size: *const Sz, src: isize, src_pos: *const Pt, key: u32, blend: *const Blend, flags: u32) -> i32;
    fn ShowWindow(h: isize, cmd: i32) -> i32;
    fn DestroyWindow(h: isize) -> i32;
    fn PeekMessageW(m: *mut Msg, h: isize, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn GetDC(h: isize) -> isize;
    fn ReleaseDC(h: isize, dc: isize) -> i32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn SetProcessDpiAwarenessContext(c: isize) -> i32;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: isize) -> isize;
    fn CreateDIBSection(dc: isize, bmi: *const BmpHeader, usage: u32, bits: *mut *mut u8, section: isize, offset: u32) -> isize;
    fn SelectObject(dc: isize, o: isize) -> isize;
    fn DeleteObject(o: isize) -> i32;
    fn DeleteDC(dc: isize) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" { fn GetModuleHandleW(n: *const u16) -> isize; }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// Shows the logo on its own thread. Returns at once; `done()` turns true when the logo is gone.
pub fn start() {
    DONE.store(false, Relaxed);
    std::thread::spawn(|| {
        run();
        DONE.store(true, Relaxed);
        if let Some(c) = crate::tray::CTX.get() { c.request_repaint(); } // wake the hidden window so it shows now
    });
}

fn run() {
    unsafe {
        // The same DPI mode winit picks later, so the main window keeps it (winit ignores a refusal).
        SetProcessDpiAwarenessContext(-4);
        let inst = GetModuleHandleW(std::ptr::null());
        let class = wide("TURMO-splash");
        RegisterClassW(&WndClass { style: 0, proc_: DefWindowProcW, cls_extra: 0, wnd_extra: 0, instance: inst, icon: 0, cursor: 0, background: 0, menu: std::ptr::null(), class: class.as_ptr() });
        // popup, layered, topmost, tool window (no taskbar button), never activated, clicks go through
        let (sw, sh) = (GetSystemMetrics(0), GetSystemMetrics(1));
        let (x, y) = ((sw - W as i32) / 2, (sh - H as i32) / 2);
        let hwnd = CreateWindowExW(0x0008_0000 | 0x8 | 0x80 | 0x0800_0000 | 0x20, class.as_ptr(), wide("").as_ptr(), 0x8000_0000, x, y, W as i32, H as i32, 0, 0, inst, 0);
        if hwnd == 0 { return; }
        let screen = GetDC(0);
        let mem = CreateCompatibleDC(screen);
        let head = BmpHeader { size: 40, width: W as i32, height: -(H as i32), planes: 1, bits: 32, compression: 0, image: 0, xppm: 0, yppm: 0, used: 0, important: 0 };
        let mut bits: *mut u8 = std::ptr::null_mut();
        let dib = CreateDIBSection(screen, &head, 0, &mut bits, 0, 0);
        if dib == 0 || bits.is_null() { DestroyWindow(hwnd); return; }
        let old = SelectObject(mem, dib);
        let canvas = std::slice::from_raw_parts_mut(bits, W * H * 4);
        let (pos, size, origin, blend) = (Pt { x, y }, Sz { cx: W as i32, cy: H as i32 }, Pt { x: 0, y: 0 }, Blend { op: 0, flags: 0, alpha: 255, format: 1 });

        let t0 = Instant::now();
        let (mut shown, mut value, mut last) = (usize::MAX, -1.0f64, Instant::now());
        let (mut logo, mut ghost) = (Vec::new(), Vec::new());
        let mut full_since: Option<Instant> = None;
        loop {
            let el = t0.elapsed().as_secs_f64();
            let target = step_target(REACHED.load(Relaxed));
            let dt = last.elapsed().as_secs_f64().min(0.04); // a stall of the thread must not skip the animation
            last = Instant::now();
            let now_value = if value < 0.0 { 0.0 } else { (value + FILL_SPEED * dt).min(target) };
            let idx = frame_index(el);
            if idx != shown || (now_value - value).abs() > 1e-6 {
                if idx != shown {
                    match (decode(crate::splash_frames::LOGO[idx]), decode(crate::splash_frames::GHOST[idx])) { (Some(a), Some(b)) => { logo = a; ghost = b; } _ => break }
                    shown = idx;
                }
                value = now_value;
                wipe(&logo, &ghost, value, canvas);
                UpdateLayeredWindow(hwnd, screen, &pos, &size, mem, &origin, 0, &blend, 2);
                if el < 0.1 { ShowWindow(hwnd, 4); } // SW_SHOWNOACTIVATE, after the first frame is in place
            }
            let mut m = Msg { hwnd: 0, message: 0, wparam: 0, lparam: 0, time: 0, pt: Pt { x: 0, y: 0 } };
            while PeekMessageW(&mut m, 0, 0, 0, 1) != 0 { TranslateMessage(&m); DispatchMessageW(&m); }
            // finished: animation over, everything loaded and shown, then a short hold
            if idx == FRAMES - 1 && value >= 1.0 - 1e-6 { full_since.get_or_insert_with(Instant::now); }
            if full_since.is_some_and(|t| t.elapsed() >= Duration::from_secs_f64(HOLD)) || el > GIVE_UP { break; }
            std::thread::sleep(Duration::from_millis(8));
        }
        SelectObject(mem, old);
        DeleteObject(dib);
        DeleteDC(mem);
        ReleaseDC(0, screen);
        DestroyWindow(hwnd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_follow_the_clock() {
        assert_eq!((frame_index(0.0), frame_index(LEAD_IN)), (0, 0), "the T waits alone first");
        assert_eq!(frame_index(LEAD_IN + REVEAL / 2.0), (FRAMES - 1) / 2);
        assert_eq!(frame_index(99.0), FRAMES - 1);
    }

    #[test]
    fn progress_is_the_weight_of_the_last_milestone_reached() {
        assert_eq!(step_target(0), 0.0);
        assert_eq!(step_target(1 << 4), 1.0, "the last milestone means everything before it is done");
        assert!((step_target(0b11) - 0.2).abs() < 1e-9);
    }

    #[test]
    fn cover_goes_from_nothing_to_all_the_ink() {
        assert_eq!(cover(INK.0 as usize, 0.0), 0.0);
        assert_eq!(cover(INK.1 as usize, 1.0), 1.0);
        assert_eq!(cover(0, 0.0), 1.0, "left of the ink is always logo");
    }

    #[test]
    fn wipe_mixes_logo_and_ghost_and_premultiplies() {
        let (logo, ghost) = (vec![255, 255, 255, 255].repeat(W * H), vec![0, 0, 0, 128].repeat(W * H));
        let mut out = vec![0; W * H * 4];
        wipe(&logo, &ghost, 1.0, &mut out);
        assert_eq!(&out[..4], &[255, 255, 255, 255], "loaded: the logo");
        wipe(&logo, &ghost, 0.0, &mut out);
        let right = (W - 1) * 4;
        assert_eq!(&out[right..right + 4], &[0, 0, 0, 128], "not loaded: the ghost, black stays black");
    }

    #[test]
    fn every_embedded_frame_decodes() {
        for i in [0, FRAMES / 2, FRAMES - 1] {
            assert!(decode(crate::splash_frames::LOGO[i]).is_some() && decode(crate::splash_frames::GHOST[i]).is_some(), "frame {i}");
        }
    }
}
