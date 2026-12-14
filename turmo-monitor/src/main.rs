//! TURMO v4 Monitor, step 1: COM link and frames (TURZX "turing-rev-a" 3.5" protocol).
//! std only: Win32 calls are declared by hand, no crate to download.
use turmo_monitor::{diff, link, lock, render, settings, telemetry};
use std::ffi::c_void;
use std::time::{Duration, Instant};

const VID_PID: &str = "VID_1A86&PID_5722";
const BAUD: u32 = 115_200;
const CMD_SCREEN_ON: u8 = 109;
const CMD_DISPLAY_BITMAP: u8 = 197;
const CMD_SET_ORIENTATION: u8 = 121;
const PORTRAIT: (u32, u32) = (320, 480);
const LANDSCAPE: (u32, u32) = (480, 320);

// ---- Win32 (kernel32 / advapi32) ----
#[repr(C)]
struct Dcb {
    length: u32, baud: u32, flags: u32, w_res: u16, xon_lim: u16, xoff_lim: u16,
    byte_size: u8, parity: u8, stop_bits: u8, xon: i8, xoff: i8, err: i8, eof: i8, evt: i8, w_res1: u16,
}
#[repr(C)]
struct Timeouts { read_interval: u32, read_mult: u32, read_const: u32, write_mult: u32, write_const: u32 }

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileW(name: *const u16, access: u32, share: u32, sec: *const c_void, disp: u32, flags: u32, tpl: *const c_void) -> isize;
    fn CloseHandle(h: isize) -> i32;
    fn WriteFile(h: isize, buf: *const u8, n: u32, written: *mut u32, ov: *mut c_void) -> i32;
    fn ReadFile(h: isize, buf: *mut u8, n: u32, read: *mut u32, ov: *mut c_void) -> i32;
    fn GetCommState(h: isize, dcb: *mut Dcb) -> i32;
    fn SetCommState(h: isize, dcb: *const Dcb) -> i32;
    fn SetCommTimeouts(h: isize, t: *const Timeouts) -> i32;
    fn GetLastError() -> u32;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(key: isize, sub: *const u16, opts: u32, sam: u32, out: *mut isize) -> i32;
    fn RegEnumKeyExW(key: isize, idx: u32, name: *mut u16, len: *mut u32, res: *mut u32, cls: *mut u16, clen: *mut u32, t: *mut c_void) -> i32;
    fn RegQueryValueExW(key: isize, name: *const u16, res: *mut u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// COM ports of every TURMO listed in the registry (stale entries are weeded out by open()).
fn find_ports() -> Vec<String> {
    const HKLM: isize = 0x8000_0002u32 as i32 as isize;
    let base = format!(r"SYSTEM\CurrentControlSet\Enum\USB\{VID_PID}");
    let mut out = vec![];
    unsafe {
        let mut k = 0isize;
        if RegOpenKeyExW(HKLM, wide(&base).as_ptr(), 0, 0x20019, &mut k) != 0 { return out; }
        let mut i = 0;
        loop {
            let mut buf = [0u16; 256];
            let mut len = 256u32;
            if RegEnumKeyExW(k, i, buf.as_mut_ptr(), &mut len, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 { break; }
            i += 1;
            let inst = String::from_utf16_lossy(&buf[..len as usize]);
            let sub = format!(r"{base}\{inst}\Device Parameters");
            let mut p = 0isize;
            if RegOpenKeyExW(HKLM, wide(&sub).as_ptr(), 0, 0x20019, &mut p) != 0 { continue; }
            let mut data = [0u8; 128];
            let mut dl = 128u32;
            if RegQueryValueExW(p, wide("PortName").as_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), data.as_mut_ptr(), &mut dl) == 0 {
                let u: Vec<u16> = data[..dl as usize].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
                out.push(String::from_utf16_lossy(&u));
            }
            RegCloseKey(p);
        }
        RegCloseKey(k);
    }
    out
}

// ---- serial port ----
struct Port(isize);
impl Port {
    fn open(name: &str) -> Result<Port, String> {
        unsafe {
            let h = CreateFileW(wide(&format!(r"\\.\{name}")).as_ptr(), 0xC000_0000, 0, std::ptr::null(), 3, 0, std::ptr::null());
            if h == -1 { return Err(format!("{name}: open failed, error {}", GetLastError())); }
            let p = Port(h);
            let mut d: Dcb = std::mem::zeroed();
            d.length = std::mem::size_of::<Dcb>() as u32;
            if GetCommState(h, &mut d) == 0 { return Err(format!("GetCommState error {}", GetLastError())); }
            d.baud = BAUD; d.byte_size = 8; d.parity = 0; d.stop_bits = 0;
            d.flags = 1; // fBinary on; no flow control (pyserial rtscts=False)
            if SetCommState(h, &d) == 0 { return Err(format!("SetCommState error {}", GetLastError())); }
            let t = Timeouts { read_interval: u32::MAX, read_mult: u32::MAX, read_const: 1000, write_mult: 0, write_const: 10_000 };
            SetCommTimeouts(h, &t);
            Ok(p)
        }
    }
    fn write(&self, mut buf: &[u8]) -> Result<(), String> {
        while !buf.is_empty() {
            let mut n = 0u32;
            let ok = unsafe { WriteFile(self.0, buf.as_ptr(), buf.len() as u32, &mut n, std::ptr::null_mut()) };
            if ok == 0 || n == 0 { return Err(format!("write failed, error {}", unsafe { GetLastError() })); }
            buf = &buf[n as usize..];
        }
        Ok(())
    }
    fn read(&self, max: usize) -> Vec<u8> {
        let mut b = vec![0u8; max];
        let mut n = 0u32;
        unsafe { ReadFile(self.0, b.as_mut_ptr(), max as u32, &mut n, std::ptr::null_mut()) };
        b.truncate(n as usize);
        b
    }
}
impl Drop for Port { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }

// ---- protocol ----
fn header(cmd: u8, x: u32, y: u32, ex: u32, ey: u32) -> [u8; 6] {
    [(x >> 2) as u8, (((x & 3) << 6) + (y >> 4)) as u8, (((y & 15) << 4) + (ex >> 6)) as u8,
     (((ex & 63) << 2) + (ey >> 8)) as u8, (ey & 255) as u8, cmd]
}

/// RGB888 -> RGB565, little-endian (low byte first), as the Python `rgb565(.., "little")`.
fn rgb565(rgb: &[u8], out: &mut Vec<u8>) {
    for p in rgb.chunks_exact(3) {
        let (r, g, b) = (p[0], p[1], p[2]);
        out.push(((g & 0x1C) << 3) + (b >> 3));
        out.push((r & 0xF8) + (g >> 5));
    }
}

const REPAIR_BANDS: u32 = 16;
const REPAIR_SECONDS: f64 = 60.0;

struct Display { port: Port, size: (u32, u32), shown: Option<Vec<u8>>, band: u32, band_at: Instant }
impl Display {
    fn open(name: &str, size: (u32, u32)) -> Result<Display, String> {
        let port = Port::open(name)?;
        port.write(&header(CMD_SCREEN_ON, 0, 0, 0, 0))?;
        let _ = port.read(64);
        std::thread::sleep(Duration::from_millis(500));
        let d = Display { port, size, shown: None, band: 0, band_at: Instant::now() };
        d.send_orientation()?;
        Ok(d)
    }
    fn send_orientation(&self) -> Result<(), String> {
        let (w, h) = self.size;
        let mut c = [0u8; 16];
        c[..6].copy_from_slice(&header(CMD_SET_ORIENTATION, 0, 0, 0, 0));
        c[6] = if w > h { 2 } else { 0 } + 100;
        c[7..11].copy_from_slice(&[(w >> 8) as u8, w as u8, (h >> 8) as u8, h as u8]);
        self.port.write(&c)
    }
    /// One box of an RGB888 frame (`frame` is w*h*3), written in chunks of W*8 bytes.
    fn send_box(&self, frame: &[u8], (x0, y0, x1, y1): (u32, u32, u32, u32)) -> Result<(), String> {
        let w = self.size.0 as usize;
        let mut pix = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 2) as usize);
        for y in y0..y1 {
            let s = (y as usize * w + x0 as usize) * 3;
            rgb565(&frame[s..s + (x1 - x0) as usize * 3], &mut pix);
        }
        self.port.write(&header(CMD_DISPLAY_BITMAP, x0, y0, x1 - 1, y1 - 1))?;
        for chunk in pix.chunks(w * 8) { self.port.write(chunk)?; }
        Ok(())
    }
    /// Changed boxes only, plus one 1/16 repair band every 3.75 s (the whole screen in 60 s).
    /// After an error `shown` stays empty, so the next call repaints the whole screen.
    fn send_bitmap(&mut self, frame: &[u8]) -> Result<usize, String> {
        let (w, h) = self.size;
        let full = self.shown.is_none();
        let mut boxes = diff::changed_regions(self.shown.as_deref(), frame, w, h, 24, 4);
        let now = Instant::now();
        if full {
            self.band = 0;
            self.band_at = now;
        } else if now.duration_since(self.band_at).as_secs_f64() >= REPAIR_SECONDS / REPAIR_BANDS as f64 {
            boxes.push((0, h * self.band / REPAIR_BANDS, w, h * (self.band + 1) / REPAIR_BANDS));
            self.band = (self.band + 1) % REPAIR_BANDS;
            self.band_at = now;
        }
        self.shown = None;
        let t = Instant::now();
        for b in &boxes { self.send_box(frame, *b)?; }
        if !boxes.is_empty() { link::note_write(t.elapsed()); }
        self.shown = Some(frame.to_vec());
        Ok(boxes.len())
    }
}

fn test_frame((w, h): (u32, u32)) -> Vec<u8> {
    let mut f = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h { for x in 0..w { f.extend([(x * 255 / w) as u8, (y * 255 / h) as u8, 128]); } }
    f
}

fn fake_readings() -> render::Readings {
    let list: Vec<serde_json::Value> = serde_json::from_str(include_str!("../tests/fake_readings.json")).expect("fake_readings.json");
    list.iter().map(|d| {
        let s = |k: &str| d[k].as_str().unwrap_or("").to_string();
        (s("key"), render::Reading { value: d["value"].as_f64(), unit: s("unit"), label: s("label"), text: d["text"].as_str().map(String::from) })
    }).collect()
}

/// A wavy history ending on each fake reading, so `--render` shows the graphs.
fn fake_history() -> render::History {
    fake_readings().into_iter().filter_map(|(k, r)| {
        let v = r.value?;
        Some((k, (0..120).map(|i| (v + 14.0 * (i as f64 / 9.0).sin() * (i as f64 / 120.0)).clamp(0.0, 100.0)).collect()))
    }).collect()
}

/// Options of the live Monitor (CLI flags override settings.json, as in Python).
#[derive(Default)]
struct Run { theme: Option<String>, themes: Option<String>, landscape: Option<bool>, port: Option<String>, seconds: Option<u64> }

impl Run {
    fn parse(args: &[String]) -> Run {
        let val = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
        let landscape = if args.iter().any(|a| a == "--landscape") { Some(true) } else if args.iter().any(|a| a == "--portrait") { Some(false) } else { None };
        Run { theme: val("--theme"), themes: val("--themes"), landscape, port: val("--port"), seconds: val("--seconds").and_then(|s| s.parse().ok()) }
    }
}

fn size_of(landscape: bool) -> (u32, u32) { if landscape { LANDSCAPE } else { PORTRAIT } }

/// A theme folder loaded for a screen of `size`; a theme drawn for another size would break the frame protocol.
fn load_for(themes: &settings::Themes, dir: &str, size: (u32, u32)) -> Result<render::Theme, String> {
    let t = themes.load(dir)?;
    if (t.w, t.h) != size { return Err(format!("theme '{dir}' is {}x{}, the screen is {}x{}", t.w, t.h, size.0, size.1)); }
    Ok(t)
}

/// The live Monitor: one instance (lock), a display that may come and go (link), settings read every tick, render, send.
fn live(o: Run) -> i32 {
    let themes = settings::Themes::find(o.themes.as_deref());
    let (first, setting_theme) = settings::load_once();
    let mut landscape = o.landscape.unwrap_or(first.orientation != "portrait");
    let target = settings::alias(&o.theme.unwrap_or_else(|| first.theme.clone()));
    let dir = themes.live_dir(&target, landscape);
    let mut r = match load_for(&themes, &dir, size_of(landscape)) {
        Ok(t) => render::Renderer::new(t),
        Err(e) => { eprintln!("ERROR: theme '{dir}' cannot be rendered: {e}"); return 1; }
    };
    if !lock::acquire() { eprintln!("ERROR: another TURMO monitor is already running (lock: {})", lock::lock_path().display()); return 1; }
    let _lock = lock::LockGuard;
    lock::handle_ctrl_c();
    let mut status = link::StatusFile::new();
    let mut link: link::Link<Display> = link::Link::new(Box::new(move |e| {
        if e.changed {
            println!("[turmo] USB: {} ({}){}", e.state.text(), e.port.unwrap_or("no port"), if e.why.is_empty() { String::new() } else { format!(": {}", e.why) });
        }
        status.write(e);
    }));
    let _ = setting_theme;
    let mut watch = settings::Watch { target, seen_setting: settings::alias(&first.theme), current: (dir.clone(), themes.stamp(&dir)), bad: None };
    let mut seen_orientation = first.orientation.clone();
    let mut celsius_only = settings::keeps_celsius(&r.theme);
    let mut rf: Option<render::Renderer> = None; // the Fahrenheit renderer of the current theme
    let mut panel: (Option<[i32; 3]>, [[u8; 256]; 3]) = (None, [[0; 256]; 3]);
    let (mut tele, mut soft) = (telemetry::Telemetry::new(), std::collections::HashMap::new());
    let mut hist = render::History::new();
    let (start, mut frames, mut last) = (Instant::now(), 0u32, Instant::now());
    println!("[turmo] Live mode: theme {dir}, {}, refresh {} s (Ctrl+C to stop, lock: {})", if landscape { "landscape" } else { "portrait" }, first.refresh_seconds(), lock::lock_path().display());
    let mut warned_size = false;
    let mut duplicate = false;
    while o.seconds.is_none_or(|s| start.elapsed().as_secs() < s) {
        if let Err(pid) = lock::keep_or_yield() { println!("[turmo] Another Monitor (PID {pid}) holds the lock: leaving."); duplicate = true; break; }
        if lock::stop_requested() { println!("[turmo] Stop requested via stop file, exiting gracefully."); break; }
        if lock::stopping() { println!("[turmo] Stopping."); break; }
        let tick = Instant::now();
        let (live, setting_theme) = settings::load_once();
        let interval = Duration::from_secs_f64(live.refresh_seconds());

        // Portrait/Landscape from settings.json reaches the panel without a restart.
        let (seen, new_landscape, turned) = settings::orientation_to_draw(&seen_orientation, &live.orientation, landscape);
        seen_orientation = seen;
        if turned {
            landscape = new_landscape;
            link.reopen(); // the panel gets its new orientation when the port is opened again
            println!("[turmo] Orientation changed to {} without a restart", if landscape { "landscape" } else { "portrait" });
        }
        // A new theme (Quick theme, Gallery, a custom theme saved in the editor) shows without a restart; a broken one leaves the old one.
        if let Some(want) = themes.to_draw(&mut watch, setting_theme.as_deref(), landscape) {
            match load_for(&themes, &want.0, size_of(landscape)) {
                Ok(t) => {
                    r = render::Renderer::new(t);
                    celsius_only = settings::keeps_celsius(&r.theme);
                    rf = None;
                    println!("[turmo] Theme changed to '{}' without a restart", want.0);
                    watch.current = want;
                }
                Err(e) => { eprintln!("WARN: theme '{}' cannot be drawn, keeping '{}': {e}", want.0, watch.current.0); watch.bad = Some(want); }
            }
        }
        let size = size_of(landscape);
        if !link.ready() { // lost, not found or not opened yet: no drawing, one attempt when due
            let mut ports = find_ports();
            if let Some(p) = o.port.as_deref().or(Some(live.port.as_str()).filter(|p| !p.is_empty())) { ports.retain(|x| x != p); ports.insert(0, p.to_string()); }
            link.maintain(Instant::now(), &ports, |p| Display::open(p, size));
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        if (r.theme.w, r.theme.h) != size { // orientation turned and the theme of that size is not drawn yet
            if !warned_size { eprintln!("WARN: no theme of {}x{} to draw, waiting", size.0, size.1); warned_size = true; }
            std::thread::sleep(interval);
            continue;
        }
        warned_size = false;
        link.heartbeat();
        let readings = tele.sample();
        let t_sample = tick.elapsed();
        let drawn = settings::smooth(&readings, &mut soft, last.elapsed().as_secs_f64());
        last = Instant::now();
        let fahrenheit = live.fahrenheit && !celsius_only;
        let rr = if fahrenheit {
            if rf.is_none() { rf = Some(render::Renderer::new(settings::fahrenheit_theme(&r.theme).unwrap_or_else(|| r.theme.clone()))); }
            rf.as_mut().unwrap()
        } else { &mut r };
        settings::push_history(&mut hist, &drawn);
        let mut frame = if fahrenheit { rr.render(&settings::to_fahrenheit(&drawn), &settings::history_fahrenheit(&hist), &render::LocalTime::now()) } else { rr.render(&drawn, &hist, &render::LocalTime::now()) };
        settings::dim(&mut frame, live.brightness);
        if live.color_correction {
            if panel.0 != Some(live.gain) { panel = (Some(live.gain), settings::panel_tables(live.gain)); }
            settings::correct_panel(&mut frame, &panel.1);
        }
        let t_render = tick.elapsed() - t_sample;
        let t = Instant::now();
        if link.send(Instant::now(), |d| d.send_bitmap(&frame)) { frames += 1; }
        let t_send = t.elapsed();
        if frames <= 6 || frames % 20 == 0 {
            println!("sample {t_sample:?} render {t_render:?} send {t_send:?}");
            let g = |k: &str| readings.get(k).and_then(|r| r.value).map_or("--".to_string(), |v| format!("{v:.0}"));
            println!("cpu {}% gpu {}% ram {}% cpu.temp {} gpu.temp {} net {}/{} B/s", g("cpu.load"), g("gpu.load"), g("mem.load"), g("cpu.temp"), g("gpu.temp"), g("net.down"), g("net.up"));
        }
        std::thread::sleep(interval.saturating_sub(tick.elapsed()));
    }
    link.close();
    if !duplicate { link::clear_status(); } // the status file is then the holder's
    println!("{frames} frames in {:?}", start.elapsed());
    0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let size = if args.iter().any(|a| a == "--landscape") { LANDSCAPE } else { PORTRAIT };
    let ports = find_ports();
    match args.first().map(String::as_str) {
        Some("--check") => println!("TURMO ports in registry: {ports:?}"),
        Some("--sensors") => { // every reading, sorted: what a theme can show on this machine
            let mut t = telemetry::Telemetry::new();
            t.sample();
            std::thread::sleep(std::time::Duration::from_millis(500));
            let mut all: Vec<_> = t.sample().into_iter().collect();
            all.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, r) in all { println!("{k} = {} {} ({})", r.text.or(r.value.map(|v| format!("{v:.2}"))).unwrap_or_default(), r.unit, r.label); }
        }
        Some("--test-image") => {
            let Some(port) = ports.iter().find(|p| Port::open(p).is_ok()) else {
                eprintln!("no TURMO port openable (found: {ports:?})");
                std::process::exit(2)
            };
            let t = Instant::now();
            let r = Display::open(port, size).and_then(|mut d| {
                let mut f = test_frame(size);
                println!("{port}: open {:?}", t.elapsed());
                let t1 = Instant::now();
                d.send_bitmap(&f)?;
                println!("full frame {:?}", t1.elapsed());
                // a small change: a white 40x40 square, must go as one small box
                for y in 100..140 { for x in 100..140 { let i = ((y * size.0 + x) * 3) as usize; f[i..i + 3].copy_from_slice(&[255, 255, 255]); } }
                let t2 = Instant::now();
                let n = d.send_bitmap(&f)?;
                println!("delta: {n} box(es) in {:?}", t2.elapsed());
                Ok(())
            });
            if let Err(e) = r { eprintln!("{e}"); std::process::exit(1) }
        }
        Some("--render") => {
            // --render <theme.json> [--png out.png] [--send]   (fake readings until the sensors are ported)
            let Some(file) = args.get(1) else { eprintln!("--render <theme.json>"); std::process::exit(2) };
            let theme = render::Theme::load(std::path::Path::new(file)).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
            let (w, h) = (theme.w, theme.h);
            let mut r = render::Renderer::new(theme);
            let t = Instant::now();
            let frame = r.render(&fake_readings(), &fake_history(), &render::LocalTime::now());
            println!("rendered {w}x{h} in {:?}", t.elapsed());
            if let Some(i) = args.iter().position(|a| a == "--png") {
                let f = std::fs::File::create(&args[i + 1]).expect("png file");
                let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
                enc.set_color(png::ColorType::Rgb);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header().and_then(|mut wr| wr.write_image_data(&frame)).expect("png write");
            }
            if args.iter().any(|a| a == "--send") {
                let Some(port) = ports.iter().find(|p| Port::open(p).is_ok()) else { eprintln!("no TURMO port openable"); std::process::exit(2) };
                match Display::open(port, (w, h)).and_then(|mut d| d.send_bitmap(&frame)) {
                    Ok(n) => println!("{port}: sent ({n} box)"),
                    Err(e) => { eprintln!("{e}"); std::process::exit(1) }
                }
            }
        }
        Some("--run") => std::process::exit(live(Run::parse(&args))),
        _ => println!("turmo-monitor v4  --check | --test-image [--landscape] | --render <theme.json> [--png f] [--send] | --run [--theme NAME] [--themes DIR] [--portrait|--landscape] [--port COMx] [--seconds N]"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn header_matches_python() {
        assert_eq!(header(197, 0, 0, 319, 479), [0, 0, 4, 253, 223, 197]);
    }
    #[test] fn rgb565_little() {
        let mut o = vec![]; rgb565(&[255, 0, 0, 0, 255, 0, 0, 0, 255], &mut o);
        assert_eq!(o, [0x00, 0xF8, 0xE0, 0x07, 0x1F, 0x00]);
    }
}
