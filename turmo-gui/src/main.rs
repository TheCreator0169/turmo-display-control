//! TURMO GUI (egui). Slice 1: shell, sidebar, Dashboard, Start/Stop/Restart of the Rust Monitor, live LCD preview.
//! Look and labels follow the Python GUI (gui_design.PALETTE); the preview is drawn by the Monitor's own renderer.
#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use serde_json::{Value, json};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use turmo_monitor::render::{History, Readings, Renderer, human_bytes};
use turmo_monitor::settings::{self, Settings, Themes};
use turmo_monitor::{link, lock, telemetry};

mod about_page;
/// Release number in the project's own scheme (v0.3.9.15 -> v0.4.1.1); Cargo.toml cannot hold four parts, so it is kept here.
pub const VERSION: &str = "0.4.1.18";
pub const VERSION_TAG: &str = "v0.4.1.18";

mod appearance;
mod diagnostics_page;
mod filedlg;
mod gallery;
mod graph_page;
mod guilog;
mod i18n;
mod i18n_table;
mod minimal_view;
mod quick_panel;
mod settings_page;
mod splash;
mod splash_frames;
mod startup;
mod theme_editor;
mod transfer;
mod tray;
mod welcome;
mod update;
use std::sync::atomic::Ordering::Relaxed;
use i18n::{tr, trf};

const NO_WINDOW: u32 = 0x0800_0000;

// ---- palette (gui_design.PALETTE) ----
const fn hex(v: u32) -> Color32 { Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }
static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Colour accessors: dark value, light value (gui_design.DARK / LIGHT).
macro_rules! palette { ($($f:ident $d:literal $l:literal),*) => { $( fn $f() -> Color32 { hex(if LIGHT.load(Relaxed) { $l } else { $d }) } )* } }
palette! {
    c_bg0 0x0B0E14 0xF4F6FA, c_bg1 0x12161F 0xFFFFFF, c_bg2 0x1A2029 0xFFFFFF, c_bg3 0x232B36 0xE8EDF4,
    c_line 0x2C3540 0xDDE3EC, c_text 0xE9EDF3 0x0F172A, c_muted 0x8A93A0 0x5B6675, c_dim 0x5A6370 0x8A94A3,
    c_cyan 0x22D3EE 0x0891B2, c_blue 0x3B82F6 0x2563EB, c_violet 0x8B5CF6 0x7C3AED, c_green 0x22C55E 0x16A34A,
    c_warn 0xF59E0B 0xD97706, c_crit 0xEF4444 0xDC2626, c_on_accent 0x04121A 0xFFFFFF
}

const SIDEBAR_W: f32 = 252.0;
const LEFT_W: f32 = 280.0;

const NAV: [(&str, &[&str]); 3] = [
    ("MONITORING", &["Dashboard", "Monitor", "Live Preview"]),
    ("DESIGN", &["Gallery", "Theme Editor", "Sensors & Graphs"]),
    ("SYSTEM", &["Settings", "Diagnostics", "About"]),
];

/// What the sampler thread hands to the window.
#[derive(Default)]
struct Shared {
    readings: Readings,
    history: History,
    frame: Option<(usize, usize, Vec<u8>)>,
    frame_id: u64,
    settings: Settings,
    theme_dir: String,
    error: Option<String>,
    preview_on: bool,
    fps: f32,
}

fn sampler(ctx: egui::Context, shared: Arc<Mutex<Shared>>) {
    let mut tel = telemetry::Telemetry::new();
    let mut history = History::new();
    let mut readings = Readings::default();
    let mut last_sample: Option<Instant> = None;
    let mut cur: Option<((String, Option<u128>), Renderer)> = None;
    loop {
        let t0 = Instant::now();
        let (on, fps) = { let g = shared.lock().unwrap(); (g.preview_on, g.fps.clamp(0.5, 10.0)) };
        // Telemetry and its history advance at 2 Hz whatever the preview rate.
        if last_sample.is_none_or(|t| t.elapsed() >= Duration::from_millis(500)) {
            readings = tel.sample();
            settings::push_history(&mut history, &readings);
            last_sample = Some(Instant::now());
        }
        let (s, _) = settings::load_once();
        let landscape = !s.orientation.eq_ignore_ascii_case("portrait");
        let themes = Themes::find(None);
        let dir = themes.live_dir(&settings::alias(&s.theme), landscape);
        let key = (dir.clone(), themes.stamp(&dir));
        let mut error = None;
        if cur.as_ref().is_none_or(|(k, _)| *k != key) {
            match themes.load(&dir) {
                Ok(t) => cur = Some((key, Renderer::new(t))),
                Err(e) => { error = Some(e); cur = None; }
            }
        }
        let frame = if on { cur.as_mut().map(|(_, r)| {
            let rgb = r.render(&readings, &history, &turmo_monitor::render::LocalTime::now());
            (r.theme.w as usize, r.theme.h as usize, rgb)
        }) } else { None };
        {
            let mut g = shared.lock().unwrap();
            g.readings = readings.clone();
            g.history = history.clone();
            g.settings = s;
            g.theme_dir = dir;
            g.error = error;
            if frame.is_some() { g.frame = frame; g.frame_id += 1; }
        }
        ctx.request_repaint();
        let period = if on { Duration::from_secs_f32(1.0 / fps) } else { Duration::from_millis(500) };
        std::thread::sleep(period.saturating_sub(t0.elapsed()));
    }
}

// ---- Monitor control ----

/// Setting `splash` (default on): the logo animation while the window opens.
pub const SPLASH_KEY: &str = "splash";
/// The window was hidden for the logo and waits for it to end.
static SPLASH_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn monitor_exe() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok()?.parent()?.join("turmo-monitor.exe");
    [std::env::var_os("TURMO_MONITOR_EXE").map(PathBuf::from), Some(beside)].into_iter().flatten().find(|p| p.is_file())
}

fn stderr_file() -> Option<std::fs::File> {
    std::fs::File::create(turmo_monitor::lock::local_dir().join("monitor_stderr.txt")).ok()
}

fn command(args: &[&str]) -> Result<std::process::Command, String> {
    let exe = monitor_exe().ok_or("turmo-monitor.exe not found next to the GUI")?;
    let mut c = std::process::Command::new(exe);
    c.args(args).creation_flags(NO_WINDOW).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null());
    if let Some(f) = stderr_file() { c.stderr(f); }
    Ok(c)
}

/// PID of the Monitor this GUI started (Quit stops only that one, never a Monitor started elsewhere).
static OWN_MONITOR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn stop_own_monitor() {
    let own = OWN_MONITOR.load(std::sync::atomic::Ordering::Relaxed);
    if own != 0 && lock::holder_pid() == Some(own) { stop_monitor(); }
}

/// Start the Monitor unless one already runs. Returns a line for the user.
fn start_monitor() -> String {
    if let Some(pid) = lock::holder_pid() { return trf("A Monitor already runs (PID {pid}).", &[("pid", &pid.to_string())]); }
    let _ = std::fs::remove_file(lock::stop_request_path());
    match command(&["--run"]).and_then(|mut c| c.spawn().map_err(|e| transfer::friendly_io(&e))) {
        Ok(child) => { guilog::line(&format!("monitor: started PID {}", child.id())); OWN_MONITOR.store(child.id(), std::sync::atomic::Ordering::Relaxed); tr("Monitor started.").into() }
        Err(e) => trf("Cannot start the Monitor: {e}", &[("e", &e)]),
    }
}

/// Graceful stop through the request file, then (after 12 s) a kill of that exact PID tree.
fn stop_monitor() -> String {
    let Some(pid) = lock::holder_pid() else { return tr("The Monitor is not running.").into() };
    guilog::line(&format!("monitor: stop requested, PID {pid}"));
    let _ = std::fs::write(lock::stop_request_path(), b"stop");
    for _ in 0..60 {
        if lock::holder_pid() != Some(pid) { guilog::line("monitor: stopped"); return tr("Monitor stopped.").into(); }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = std::fs::remove_file(lock::stop_request_path());
    guilog::line(&format!("monitor: PID {pid} did not answer in 12 s, killed"));
    let killed = std::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).creation_flags(NO_WINDOW).status();
    if killed.is_ok_and(|s| s.success()) { link::clear_status(); tr("Monitor did not answer: stopped by force.").into() } else { tr("Cannot stop the Monitor.").into() }
}

fn test_image() -> String {
    if lock::holder_pid().is_some() { return tr("Stop the Monitor first: the port is in use.").into(); }
    match command(&["--test-image"]).and_then(|mut c| c.status().map_err(|e| transfer::friendly_io(&e))) {
        Ok(s) if s.success() => tr("Test image sent.").into(),
        Ok(s) if s.code() == Some(2) => tr("No display could be opened: unplugged, or another program holds the port.").into(),
        Ok(s) => match log_tail(1).trim() {
            "" => trf("Test image failed (exit {code}). See monitor_stderr.txt.", &[("code", &s.code().unwrap_or(-1).to_string())]),
            last => trf("Test image failed: {e}", &[("e", &transfer::friendly_text(last))]),
        },
        Err(e) => trf("Cannot run the test image: {e}", &[("e", &e)]),
    }
}

/// Changes one top-level key of settings.json (the Monitor sees it live) and keeps the others.
fn save_setting(key: &str, value: Value) -> String { try_save_setting(key, value).unwrap_or_else(|e| e) }

/// Same, but a failure is an `Err`, so a caller never has to read the text to know.
fn try_save_setting(key: &str, value: Value) -> Result<String, String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(()); // read-change-write: two saves at once would lose one key
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let path = settings::path();
    let mut v: Value = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or_else(|| json!({}));
    let Some(obj) = v.as_object_mut() else { return Err(tr("settings.json is not an object: left untouched.").into()) };
    obj.insert(key.into(), value.clone());
    let tmp = path.with_extension("tmp");
    match std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, &path)) {
        Ok(()) => Ok(format!("{key}: {}", value.as_str().map_or(value.to_string(), str::to_string))),
        Err(e) => Err(trf("Cannot save {key}: {e}", &[("key", key), ("e", &transfer::friendly_io(&e))])),
    }
}

/// COM ports of the TURMO devices listed in the registry (same key the Monitor reads).
fn scan_ports() -> Vec<String> {
    let out = std::process::Command::new("reg").args(["query", r"HKLM\SYSTEM\CurrentControlSet\Enum\USB\VID_1A86&PID_5722", "/s", "/v", "PortName"])
        .creation_flags(NO_WINDOW).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let mut v: Vec<String> = out.lines().filter(|l| l.trim_start().starts_with("PortName")).filter_map(|l| l.split_whitespace().last().map(String::from)).collect();
    v.sort();
    v.dedup();
    v
}

/// Last lines of what the Monitor wrote on its error stream.
fn log_tail(n: usize) -> String {
    let t = std::fs::read(turmo_monitor::lock::local_dir().join("monitor_stderr.txt")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let lines: Vec<&str> = t.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// Saves the frame as a PNG in Pictures; returns a line for the user.
fn capture(w: usize, h: usize, rgb: &[u8]) -> String {
    let Some(dir) = std::env::var_os("USERPROFILE").map(|d| PathBuf::from(d).join("Pictures")) else { return tr("No Pictures folder.").into() };
    let _ = std::fs::create_dir_all(&dir);
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    save_png(&dir.join(format!("turmo_screenshot_{secs}.png")), w, h, rgb)
}

fn save_png(path: &std::path::Path, w: usize, h: usize, rgb: &[u8]) -> String {
    let res = std::fs::File::create(path).map_err(|e| e.to_string()).and_then(|f| {
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().and_then(|mut x| x.write_image_data(rgb)).map_err(|e| e.to_string())
    });
    match res { Ok(()) => trf("Saved {path}", &[("path", &about_page::pshown(&path))]), Err(e) => trf("Cannot save the picture: {e}", &[("e", &e)]) }
}

/// (name, accent, bg) of a theme for the colour strip; falls back to the folder name.
fn theme_swatch(dir: &str) -> (String, Color32, Color32) {
    let p = Themes::find(None).folder(dir).join("theme.json");
    let v: Value = std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null);
    let col = |k: &str, d: Color32| v["palette"][k].as_str().and_then(|s| s.trim_start_matches('#').get(..6)).and_then(|s| u32::from_str_radix(s, 16).ok()).map_or(d, hex);
    (v["name"].as_str().unwrap_or(dir).to_string(), col("accent", c_cyan()), col("bg", c_bg1()))
}

/// (state name, port) written by the running Monitor.
/// Milliseconds the Monitor took to write its last frame to the port (None: not measured yet).
fn link_write_ms() -> Option<f64> { trusted_status()?["write_ms"].as_f64() }

fn link_status() -> Option<(String, String)> {
    let v = trusted_status()?;
    Some((v["state"].as_str()?.to_string(), v["port"].as_str().unwrap_or("").to_string()))
}

fn trusted_status() -> Option<Value> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(link::status_path()).ok()?).ok()?;
    status_is_current(&v, lock::holder_pid(), link::unix_now()).then_some(v)
}

/// A status file the GUI may show: written in the last 10 s, and by the Monitor that holds the lock (a second Monitor
/// stuck in "busy" used to overwrite the first one's "connected": the chip flickered to "Waiting for the display").
fn status_is_current(v: &Value, holder: Option<u32>, now: f64) -> bool {
    v["time"].as_f64().is_some_and(|t| now - t < 10.0) && v["pid"].as_u64().is_none_or(|p| Some(p as u32) == holder)
}

// ---- window ----

struct App {
    shared: Arc<Mutex<Shared>>,
    page: usize,
    shown_page: usize,
    panel: quick_panel::Panel,
    texture: Option<egui::TextureHandle>,
    seen_frame: u64,
    note: Arc<Mutex<String>>,
    busy: Arc<Mutex<bool>>,
    running: Option<u32>,
    link: Option<(String, String)>,
    write_ms: Option<f64>,
    polled: Instant,
    preview_on: bool,
    fps: f32,
    bright: f32,
    bright_hold: Option<Instant>,
    ports: Vec<String>,
    themes: Vec<String>,
    log: String,
    fps_mark: (Instant, u64),
    real_fps: f32,
    gallery: gallery::Gallery,
    settings_ui: settings_page::SettingsUi,
    editor: theme_editor::Editor,
    diag: diagnostics_page::Diag,
    graph: graph_page::GraphUi,
    logo: Option<egui::TextureHandle>,
    logged: (usize, Option<(i32, i32)>),
    update: update::Ui,
    look: appearance::Look,
    welcome: welcome::Welcome,
    /// The note on show in the toast and when it appeared.
    toast: (String, Instant),
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        let saved = settings_page::raw();
        LIGHT.store(saved.get("app_mode").and_then(Value::as_str) == Some("light") || std::env::var_os("TURMO_LIGHT").is_some(), Relaxed); // env: capture helper
        cc.egui_ctx.set_zoom_factor(appearance::font_scale(&saved));
        style(&cc.egui_ctx);
        let _ = tray::CTX.set(cc.egui_ctx.clone());
        tray::start();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (c, s) = (cc.egui_ctx.clone(), shared.clone());
        std::thread::spawn(move || sampler(c, s));
        App { shared, page: 0, shown_page: 0, panel: Default::default(), texture: None, seen_frame: 0, note: Arc::default(), busy: Arc::default(), running: lock::holder_pid(),
              link: link_status(), write_ms: None, polled: Instant::now(), preview_on: true, fps: 2.0, bright: 100.0, bright_hold: None, ports: scan_ports(),
              themes: Themes::find(None).names(), log: log_tail(200), fps_mark: (Instant::now(), 0), real_fps: 0.0, gallery: Default::default(), settings_ui: Default::default(), editor: Default::default(), diag: Default::default(), graph: Default::default(), logo: None, logged: (usize::MAX, None), update: Default::default(), look: appearance::Look::from(&saved), welcome: welcome::start(), toast: (String::new(), Instant::now()) }
    }

    /// Bottom-right message for whatever was put in `note`: shown for `TOAST_SECS`, fades out, then the note is emptied
    /// (so the same text can be shown again).
    fn toast(&mut self, ctx: &egui::Context) {
        let text = self.note.lock().unwrap().clone();
        if text != self.toast.0 { self.toast = (text.clone(), Instant::now()); }
        if text.is_empty() { return; }
        let left = TOAST_SECS - self.toast.1.elapsed().as_secs_f32();
        if left <= 0.0 { self.note.lock().unwrap().clear(); self.toast.0.clear(); return; }
        let fade = (left / TOAST_FADE).min(1.0);
        ctx.request_repaint_after(Duration::from_secs_f32(if fade < 1.0 { 0.03 } else { left - TOAST_FADE }));
        egui::Area::new(egui::Id::unique("toast")).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -16.0)).interactable(false).show(ctx, |ui| {
            ui.set_opacity(fade);
            egui::Frame::new().fill(c_bg3()).stroke(Stroke::new(1.0, c_line())).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_max_width(360.0);
                ui.label(egui::RichText::new(&text).size(13.0).color(c_text()));
            });
        });
    }

    /// Runs a slow action off the UI thread; the buttons stay off until it ends.
    fn run(&self, ctx: &egui::Context, job: impl FnOnce() -> String + Send + 'static) {
        let (note, busy, ctx) = (self.note.clone(), self.busy.clone(), ctx.clone());
        *busy.lock().unwrap() = true;
        std::thread::spawn(move || {
            let msg = job();
            *note.lock().unwrap() = msg;
            *busy.lock().unwrap() = false;
            ctx.request_repaint();
        });
    }
}

fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (i, (name, file)) in [("segoe", "segoeui.ttf"), ("segsym", "seguisym.ttf")].into_iter().enumerate() {
        if let Ok(bytes) = std::fs::read(format!(r"C:\Windows\Fonts\{file}")) {
            fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(i, name.into());
        }
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segmdl2.ttf") { // sidebar icons, as in the Python GUI; plain text when the font is absent
        fonts.font_data.insert("icons".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts.families.insert(egui::FontFamily::Name("icons".into()), vec!["icons".into()]);
    }
    ctx.set_fonts(fonts);
    visuals(ctx);
}

/// Colours of the window for the current appearance (dark or light); called at start and when the switch is flipped.
fn visuals(ctx: &egui::Context) {
    // egui keeps the native title bar in step with this preference (it overrode a manual SetTheme at start-up)
    ctx.set_theme(if LIGHT.load(Relaxed) { egui::Theme::Light } else { egui::Theme::Dark });
    let mut v = if LIGHT.load(Relaxed) { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = c_bg0();
    v.window_fill = c_bg1();
    v.extreme_bg_color = c_bg0();
    v.override_text_color = Some(c_text());
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c_line());
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] { w.corner_radius = CornerRadius::same(8); }
    v.widgets.inactive.bg_fill = c_bg3();
    v.widgets.inactive.weak_bg_fill = c_bg3();
    v.widgets.hovered.weak_bg_fill = c_line();
    v.selection.bg_fill = c_cyan();
    ctx.set_visuals(v);
}

/// Page layout grid, the same on every page: 20 px inside a card, 16 px between cards and tiles.
const PAD: i8 = 20;
const GAP: f32 = 16.0;
/// Space between the window edge and the sidebar / panel, and between the two (the sidebar's right margin is the panel's left gap).
const EDGE: i8 = 12;
/// Big buttons are the actions of a card; small ones (chips) are options. One height each, everywhere.
const BTN_BIG: f32 = 34.0;
/// How long a toast stays, and the last part of it that fades.
const TOAST_SECS: f32 = 3.5;
const TOAST_FADE: f32 = 0.4;
const BTN_SMALL: f32 = 26.0;
/// Live Preview buttons: between the big and the small, so the left column fits the smallest window.
const BTN_MID: f32 = 28.0;
/// Width of a "Landscape / Portrait" chip: identical on the Gallery, the editor, Monitor and Live Preview.
const SEG_W: f32 = 84.0;

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new().fill(c_bg2()).stroke(Stroke::new(1.0, c_line())).corner_radius(CornerRadius::same(16)).inner_margin(Margin::same(PAD))
        .show(ui, |ui| { ui.set_width(ui.available_width()); add(ui) }).inner
}

/// Card whose bottom edge reaches `bottom` (screen y), when its content is shorter.
fn card_to<R>(ui: &mut egui::Ui, bottom: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card(ui, |ui| { ui.set_min_height((bottom - ui.cursor().min.y - PAD as f32 - 1.0).max(0.0)); add(ui) })
}
/// A card that stretches to the bottom of its column; `reserve` = height kept for what follows it.
fn card_fill<R>(ui: &mut egui::Ui, reserve: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let bottom = ui.max_rect().max.y - reserve;
    card_to(ui, bottom, add)
}

/// Exactly GAP between two blocks: egui already adds one `item_spacing` after the previous block, `add_space` adds only what it is given.
fn gap(ui: &mut egui::Ui) {
    let sp = if ui.layout().main_dir().is_horizontal() { ui.spacing().item_spacing.x } else { ui.spacing().item_spacing.y };
    ui.add_space((GAP - sp).max(0.0));
}

/// Two columns with exactly GAP between them and the usual 8 px spacing inside each (`ui.columns` uses one `item_spacing.x` for both).
fn columns_gap(ui: &mut egui::Ui, add: impl FnOnce(&mut [egui::Ui])) {
    let old = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = GAP;
    ui.columns(2, |c| { for u in c.iter_mut() { u.spacing_mut().item_spacing.x = old; } add(c) });
    ui.spacing_mut().item_spacing.x = old;
}

fn caption(ui: &mut egui::Ui, text: &str) { ui.label(egui::RichText::new(tr(text)).size(11.0).color(c_muted()).strong()); }

/// Sentence case of an existing translation ("QUICK SETTINGS" -> "Quick settings"): the wording stays the approved one.
fn sentence(s: &str) -> String {
    let low = s.to_lowercase();
    let mut c = low.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// Card title as on the Dashboard: 14 px bold, `right` aligned on the same line, 6 px below.
fn card_title(ui: &mut egui::Ui, text: &str, right: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(sentence(tr(text))).size(14.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    ui.add_space(6.0);
}

/// "label ..... value" line as on the Dashboard: 13 px muted label, value on the right.
fn kv(ui: &mut egui::Ui, label: &str, value: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tr(label)).size(13.0).color(c_muted()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), value);
    });
}

fn mono(ui: &mut egui::Ui, v: impl Into<String>) { ui.label(egui::RichText::new(v.into()).monospace().size(12.5)); }

/// A page column of width `w`, as the Dashboard builds its left column.
fn col<R>(ui: &mut egui::Ui, w: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(Vec2::new(w, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(w); add(ui) }).inner
}

fn btn(ui: &mut egui::Ui, enabled: bool, text: &str, hint: &str, pal: (Color32, Color32), w: f32) -> bool { btn_h(ui, enabled, text, hint, pal, w, BTN_BIG) }

/// `btn` with its own height (Live Preview uses `BTN_MID` to fit the smallest window).
fn btn_h(ui: &mut egui::Ui, enabled: bool, text: &str, hint: &str, (fill, fg): (Color32, Color32), w: f32, h: f32) -> bool {
    let b = egui::Button::new(centred(egui::RichText::new(tr(text)).size(13.0).strong().color(fg))).fill(fill).min_size(Vec2::new(w, h));
    let r = ui.add_enabled(enabled, b);
    if !hint.is_empty() { r.on_hover_text(tr(hint)).clicked() } else { r.clicked() }
}

/// A button's text in the middle: egui otherwise follows the parent layout, which is left-aligned in a column.
fn centred(t: egui::RichText) -> (egui::Atom<'static>, egui::RichText, egui::Atom<'static>) { (egui::Atom::grow(), t, egui::Atom::grow()) }

fn pal_primary() -> (Color32, Color32) { (c_cyan(), c_on_accent()) }
fn pal_plain() -> (Color32, Color32) { (c_bg3(), c_text()) }
fn pal_danger() -> (Color32, Color32) { (c_crit(), Color32::WHITE) }

fn button(ui: &mut egui::Ui, enabled: bool, text: &str, hint: &str, primary: bool) -> bool { button_h(ui, enabled, text, hint, primary, BTN_BIG) }

fn button_h(ui: &mut egui::Ui, enabled: bool, text: &str, hint: &str, primary: bool, h: f32) -> bool {
    let w = ui.available_width();
    btn_h(ui, enabled, text, hint, if primary { pal_primary() } else { pal_plain() }, w, h)
}

/// Small option button (chip): one height everywhere.
fn chip(ui: &mut egui::Ui, text: &str, on: bool, w: f32) -> bool {
    let b = egui::Button::new(centred(egui::RichText::new(tr(text)).size(12.0).color(if on { c_on_accent() } else { c_text() }))).fill(if on { c_cyan() } else { c_bg3() }).min_size(Vec2::new(w, BTN_SMALL));
    ui.add(b).clicked()
}

/// Small plain button for a secondary action (Refresh, Fit, Clear...).
fn small_btn(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(centred(egui::RichText::new(tr(text)).size(12.0))).min_size(Vec2::new(0.0, BTN_SMALL)))
}

/// Square icon button (Segoe MDL2 glyph): Edit and Delete beside Apply on a Gallery card. `danger` draws the glyph red.
fn icon_btn(ui: &mut egui::Ui, enabled: bool, glyph: char, danger: bool, hint: &str) -> bool {
    let t = egui::RichText::new(glyph).family(egui::FontFamily::Name("icons".into())).size(15.0).color(if danger && enabled { c_crit() } else { c_text() });
    ui.add_enabled(enabled, egui::Button::new(centred(t)).fill(c_bg3()).min_size(Vec2::splat(BTN_BIG))).on_hover_text(tr(hint)).clicked()
}

/// A row of exclusive choices of the common width (`SEG_W`); returns the value clicked.
fn segmented(ui: &mut egui::Ui, cur: &str, opts: &[(&str, &str)]) -> Option<String> { segmented_w(ui, cur, opts, Some(SEG_W)) }

/// Two exclusive choices as big buttons, the size and colours of "New theme" / "Save theme" (Gallery header).
fn segmented_big(ui: &mut egui::Ui, cur: &str, opts: &[(&str, &str)]) -> Option<String> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (v, label) in opts {
            if btn(ui, true, label, "", if *v == cur { pal_primary() } else { pal_plain() }, 100.0) && *v != cur { out = Some(v.to_string()); }
        }
    });
    out
}

/// Same, with `None` = the choices share the whole row.
fn segmented_w(ui: &mut egui::Ui, cur: &str, opts: &[(&str, &str)], width: Option<f32>) -> Option<String> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let w = width.unwrap_or_else(|| ((ui.available_width() - 4.0 * (opts.len() as f32 - 1.0)) / opts.len() as f32).floor());
        for (v, label) in opts { if chip(ui, label, *v == cur, w) && *v != cur { out = Some(v.to_string()); } }
    });
    out
}

/// "label ..... control" line.
fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr(label)).size(12.0).color(c_muted()));
    add(ui);
}

fn header(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(egui::RichText::new(tr(title)).size(22.0).strong());
    ui.label(egui::RichText::new(tr(sub)).size(12.5).color(c_muted()));
    ui.add_space(20.0);
}

fn metric(ui: &mut egui::Ui, w: f32, title: &str, value: &str, color: Color32, series: &[f64], gauge: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 78.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(12), c_bg2(), Stroke::new(1.0, c_line()), StrokeKind::Inside);
    p.text(rect.min + Vec2::new(12.0, 10.0), egui::Align2::LEFT_TOP, tr(title), FontId::proportional(10.5), c_muted());
    p.text(rect.min + Vec2::new(12.0, 26.0), egui::Align2::LEFT_TOP, value, FontId::proportional(22.0), color);
    let tail = &series[series.len().saturating_sub(60)..];
    if let Some(f) = gauge {
        draw_segments(&p, Rect::from_min_max(Pos2::new(rect.min.x + 12.0, rect.max.y - 21.0), Pos2::new(rect.max.x - 12.0, rect.max.y - 10.0)), f, color);
    } else if tail.len() > 1 {
        let area = Rect::from_min_max(Pos2::new(rect.min.x + 12.0, rect.max.y - 24.0), Pos2::new(rect.max.x - 14.0, rect.max.y - 9.0));
        draw_spark(&p, area, &spark_norm(tail, value.ends_with('%').then_some((0.0, 100.0))), color, c_bg2());
    }
}

const SEGMENTS: usize = 20;

/// How many of the `SEGMENTS` are lit for a fraction 0..=1: rounded, but any non-zero value lights at least one.
fn lit_segments(frac: f32) -> usize {
    let f = frac.clamp(0.0, 1.0);
    ((f * SEGMENTS as f32).round() as usize).max(usize::from(f > 0.0))
}

/// Segmented bar for a value that has a size (RAM, VRAM, disk): `SEGMENTS` rounded cells, the lit ones in `color`.
fn draw_segments(p: &egui::Painter, area: Rect, frac: f32, color: Color32) {
    let (gap, lit) = (2.0, lit_segments(frac));
    let w = (area.width() - gap * (SEGMENTS - 1) as f32) / SEGMENTS as f32;
    for i in 0..SEGMENTS {
        let x = area.min.x + i as f32 * (w + gap);
        p.rect_filled(Rect::from_min_size(Pos2::new(x, area.min.y), Vec2::new(w, area.height())), CornerRadius::same(2), if i < lit { color } else { c_line() });
    }
}

/// The 0..=1 fill of a sensor drawn as a segmented bar; None for the sensors that keep their curve.
fn gauge_of(r: &Readings, key: &str) -> Option<f32> {
    let of = |used: &str, total: &str| val(r, used).zip(val(r, total)).filter(|t| t.1 > 0.0).map_or(0.0, |(u, t)| (u / t).clamp(0.0, 1.0) as f32);
    match key {
        // loads are 0-100 %, temperatures are read on a 0-100 °C scale
        "mem.load" | "cpu.load" | "gpu.load" | "cpu.temp" | "gpu.temp" => Some(val(r, key).map_or(0.0, |v| (v / 100.0).clamp(0.0, 1.0) as f32)),
        k if k.starts_with("disk.") && k.ends_with(".load") => Some(val(r, key).map_or(0.0, |v| (v / 100.0).clamp(0.0, 1.0) as f32)), // every drive
        "mem.used" => Some(of("mem.used", "mem.total")),
        "gpu.vram_used" => Some(of("gpu.vram_used", "gpu.vram_total")),
        _ => None,
    }
}

/// Download and upload curves on one shared scale (the larger of the two windows' maxima), download green, upload red.
fn draw_net(p: &egui::Painter, area: Rect, down: &[f64], up: &[f64], bg: Color32) {
    let top = down.iter().chain(up).cloned().fold(0.0, f64::max).max(1e-9);
    draw_spark(p, area, &spark_norm(down, Some((0.0, top))), c_green(), bg);
    draw_spark(p, area, &spark_norm(up, Some((0.0, top))), c_crit(), bg);
}

/// One NET card for both directions: the two rates (↓ green, ↑ red) over the two curves. `glyph` None = the Live Preview look.
fn net_tile(ui: &mut egui::Ui, w: f32, h: f32, glyph: Option<char>, down: &str, up: &str, ds: &[f64], us: &[f64]) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(12), c_bg2(), Stroke::new(1.0, c_line()), StrokeKind::Inside);
    let (x, y) = (rect.min.x + 10.0, rect.min.y + 10.0);
    match glyph {
        Some(g) => {
            p.text(Pos2::new(x, y + 8.0), egui::Align2::LEFT_CENTER, g, FontId::new(14.0, egui::FontFamily::Name("icons".into())), c_green());
            p.text(Pos2::new(x + 22.0, y + 8.0), egui::Align2::LEFT_CENTER, "NET", FontId::proportional(10.0), c_muted());
        }
        None => { p.text(rect.min + Vec2::new(12.0, 10.0), egui::Align2::LEFT_TOP, "NET", FontId::proportional(10.5), c_muted()); }
    }
    let f = FontId::monospace(12.0);
    if w >= 210.0 {
        p.text(Pos2::new(rect.max.x - 10.0, rect.min.y + 18.0), egui::Align2::RIGHT_CENTER, format!("↓ {down}"), f.clone(), c_green());
        p.text(Pos2::new(rect.max.x - 10.0, rect.min.y + 34.0), egui::Align2::RIGHT_CENTER, format!("↑ {up}"), f, c_crit());
    } else {
        p.text(Pos2::new(x, y + 28.0), egui::Align2::LEFT_CENTER, format!("↓ {down}"), f.clone(), c_green());
        p.text(Pos2::new(x, y + 44.0), egui::Align2::LEFT_CENTER, format!("↑ {up}"), f, c_crit());
    }
    let (d, u) = (&ds[ds.len().saturating_sub(60)..], &us[us.len().saturating_sub(60)..]);
    if d.len() > 1 && u.len() > 1 {
        draw_net(&p, Rect::from_min_max(Pos2::new(rect.min.x + 12.0, rect.max.y - 36.0), Pos2::new(rect.max.x - 13.0, rect.max.y - 10.0)), d, u, c_bg2());
    }
}

/// Sparkline: hairline baseline, soft fill that fades to nothing, a 2 px curve and a dot on the latest value.
/// `norm` is 0..=1, left to right; `bg` is the colour under the dot's ring.
fn draw_spark(p: &egui::Painter, area: Rect, norm: &[f32], color: Color32, bg: Color32) {
    let n = norm.len();
    if n < 2 { return; }
    let pts: Vec<Pos2> = norm.iter().enumerate().map(|(i, &v)| Pos2::new(area.min.x + area.width() * i as f32 / (n - 1) as f32, area.max.y - area.height() * v)).collect();
    p.line_segment([Pos2::new(area.min.x, area.max.y), Pos2::new(area.max.x, area.max.y)], Stroke::new(1.0, c_line()));
    let mut mesh = egui::Mesh::default();
    for (i, pt) in pts.iter().enumerate() {
        mesh.colored_vertex(*pt, color.gamma_multiply(0.32));
        mesh.colored_vertex(Pos2::new(pt.x, area.max.y), Color32::TRANSPARENT);
        if i > 0 { let b = 2 * i as u32; mesh.add_triangle(b - 2, b - 1, b); mesh.add_triangle(b - 1, b, b + 1); }
    }
    p.add(egui::Shape::mesh(mesh));
    p.add(egui::Shape::line(pts.clone(), Stroke::new(2.0, color)));
    let last = pts[n - 1];
    p.circle_filled(last, 3.0, color);
    p.circle_stroke(last, 3.0, Stroke::new(1.5, bg));
}

/// Sparkline heights in 0..=1. `fixed` = the scale (a load is 0-100, so 5% never looks like a spike); None = the window's
/// own min..max. A flat line sits mid-height. A 3-point average takes the jitter out.
fn spark_norm(tail: &[f64], fixed: Option<(f64, f64)>) -> Vec<f32> {
    let (lo, hi) = fixed.unwrap_or_else(|| tail.iter().fold((f64::MAX, f64::MIN), |(l, h), &v| (l.min(v), h.max(v))));
    let n: Vec<f64> = tail.iter().map(|&v| if hi - lo < 1e-9 { 0.5 } else { ((v - lo) / (hi - lo)).clamp(0.0, 1.0) }).collect();
    (0..n.len()).map(|i| { let (a, b) = (i.saturating_sub(1), (i + 1).min(n.len() - 1)); (n[a..=b].iter().sum::<f64>() / (b - a + 1) as f64) as f32 }).collect()
}

// ---- Dashboard widgets (v3: Badge, ControlButton, ThemeChip, metric cards, live view card) ----

fn mix(a: Color32, b: Color32, t: f32) -> Color32 { b.lerp_to_gamma(a, t) }

/// Largest font size (down to 9) at which `text` fits `max_w`.
fn fit_font(p: &egui::Painter, text: &str, mut size: f32, max_w: f32) -> FontId {
    while size > 9.0 && p.layout_no_wrap(text.to_string(), FontId::proportional(size), Color32::WHITE).size().x > max_w { size -= 0.5; }
    FontId::proportional(size)
}

/// Small pill with a tinted fill (v3 Badge).
fn badge(ui: &mut egui::Ui, text: &str, col: Color32) {
    let g = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(11.5), col);
    let (rect, _) = ui.allocate_exact_size(g.size() + Vec2::new(20.0, 8.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same((rect.height() / 2.0) as u8), mix(col, c_bg2(), 0.16));
    ui.painter().galley(Pos2::new(rect.min.x + 10.0, rect.center().y - g.size().y / 2.0), g, col);
}

/// Plain text button without a frame ("See all →").
fn ghost(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(tr(text).to_string(), FontId::proportional(12.0), c_muted());
    let (rect, r) = ui.allocate_exact_size(Vec2::new(g.size().x + 20.0, BTN_SMALL), Sense::click());
    ghost_paint(ui, rect, &r, text);
    r
}

fn ghost_paint(ui: &egui::Ui, rect: Rect, r: &egui::Response, text: &str) {
    if r.hovered() { ui.painter().rect_filled(rect, CornerRadius::same(8), c_bg3()); ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, tr(text), FontId::proportional(12.0), if r.hovered() { c_text() } else { c_muted() });
}

/// Dashboard control (v3 ControlButton): icon tile, title, subtitle. `tint` colours the tile; None = cyan glyph on a neutral tile.
fn ctl_tile(ui: &mut egui::Ui, w: f32, on: bool, glyph: char, tint: Option<Color32>, title: &str, sub: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 96.0), if on { Sense::click() } else { Sense::hover() });
    let hot = on && r.hovered();
    if hot { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let fade = |c: Color32| if on { c } else { mix(c, c_bg2(), 0.45) };
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(16), fade(c_bg2()), Stroke::new(1.0, fade(if hot { mix(c_cyan(), c_line(), 0.4) } else { c_line() })), StrokeKind::Inside);
    let tile = Rect::from_min_size(rect.min + Vec2::splat(12.0), Vec2::splat(32.0));
    p.rect_filled(tile, CornerRadius::same(10), fade(tint.map_or(c_bg3(), |t| mix(t, c_bg2(), 0.16))));
    p.text(tile.center(), egui::Align2::CENTER_CENTER, glyph, FontId::new(15.0, egui::FontFamily::Name("icons".into())), fade(tint.unwrap_or(c_cyan())));
    let (title, sub) = (tr(title), tr(sub));
    let room = w - 24.0;
    p.text(Pos2::new(rect.min.x + 12.0, tile.max.y + 10.0), egui::Align2::LEFT_TOP, title, fit_font(&p, title, 13.5, room), fade(c_text()));
    p.text(Pos2::new(rect.min.x + 12.0, tile.max.y + 29.0), egui::Align2::LEFT_TOP, sub, fit_font(&p, sub, 11.5, room), fade(c_muted()));
    on && r.clicked()
}

/// Quick-theme chip (v3 ThemeChip): coloured dot and name; the active one has a cyan border and an 8 % cyan tint.
fn theme_chip(ui: &mut egui::Ui, id: egui::Id, rect: Rect, label: &str, dot: Color32, active: bool) -> bool {
    let r = ui.interact(rect, id, Sense::click());
    if r.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let fill = if r.hovered() { mix(dot, c_bg2(), 0.10) } else if active { mix(c_cyan(), c_bg2(), 0.08) } else { c_bg2() };
    let line = if active { c_cyan() } else if r.hovered() { dot } else { c_line() };
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(10), fill, Stroke::new(1.0, line), StrokeKind::Inside);
    p.circle_filled(Pos2::new(rect.min.x + 17.0, rect.center().y), 5.0, dot);
    p.text(Pos2::new(rect.min.x + 30.0, rect.center().y), egui::Align2::LEFT_CENTER, label, fit_font(&p, label, 12.5, rect.width() - 42.0), c_text());
    r.clicked()
}

/// Metric card of the Dashboard (v3 _metric_row): icon and title, value beside them (wide) or under them (narrow), history under.
/// `top` = the value the history is scaled to (None: its own maximum).
fn dash_metric(ui: &mut egui::Ui, w: f32, h: f32, title: &str, glyph: char, value: &str, color: Color32, series: &[f64], top: Option<f64>, gauge: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(12), c_bg2(), Stroke::new(1.0, c_line()), StrokeKind::Inside);
    let wide = w >= 210.0;
    let (x, y) = (rect.min.x + 10.0, rect.min.y + 10.0);
    p.text(Pos2::new(x, y + 8.0), egui::Align2::LEFT_CENTER, glyph, FontId::new(14.0, egui::FontFamily::Name("icons".into())), color);
    p.text(Pos2::new(x + 22.0, y + 8.0), egui::Align2::LEFT_CENTER, tr(title), FontId::proportional(if wide { 11.0 } else { 10.0 }), c_muted());
    if wide { p.text(Pos2::new(rect.max.x - 10.0, y + 8.0), egui::Align2::RIGHT_CENTER, value, FontId::monospace(16.0), c_text()); }
    else { p.text(Pos2::new(x, y + 28.0), egui::Align2::LEFT_CENTER, value, FontId::monospace(16.0), c_text()); }
    if let Some(f) = gauge {
        draw_segments(&p, Rect::from_min_max(Pos2::new(x, rect.max.y - 28.0), Pos2::new(rect.max.x - 13.0, rect.max.y - 12.0)), f, color);
        return;
    }
    let tail = &series[series.len().saturating_sub(60)..];
    if tail.len() < 2 { return; }
    let top = top.unwrap_or_else(|| tail.iter().cloned().fold(0.0, f64::max)).max(1e-9);
    let area = Rect::from_min_max(Pos2::new(x, rect.max.y - 36.0), Pos2::new(rect.max.x - 13.0, rect.max.y - 10.0));
    draw_spark(&p, area, &spark_norm(tail, Some((0.0, top))), color, c_bg2());
}

/// "Live view of the physical display" (v3 _build_dash_preview). Returns true when the orientation button was clicked.
fn live_card(ui: &mut egui::Ui, rect: Rect, frame: Option<(egui::TextureId, Vec2)>, on: bool, landscape: bool,
             meta: &[(&str, String, Color32)], go: &mut Option<usize>) -> bool {
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(16), c_bg0(), Stroke::new(1.0, c_line()), StrokeKind::Inside);
    let (head_h, meta_h) = (46.0, 40.0);
    let head_mid = rect.min.y + head_h / 2.0;
    p.text(Pos2::new(rect.min.x + 18.0, head_mid), egui::Align2::LEFT_CENTER, "●", FontId::proportional(11.0), if on { c_green() } else { c_dim() });
    p.text(Pos2::new(rect.min.x + 36.0, head_mid), egui::Align2::LEFT_CENTER, tr("Live view of the physical display"), FontId::proportional(13.5), c_text());
    let mut toggled = false;
    let mut right = rect.max.x - 12.0;
    for (i, (key, text)) in [("open", "Open Live Preview →"), ("orient", if landscape { "Landscape" } else { "Portrait" })].into_iter().enumerate() {
        let wd = p.layout_no_wrap(tr(text).to_string(), FontId::proportional(12.0), c_muted()).size().x + 20.0;
        let r = Rect::from_min_size(Pos2::new(right - wd, head_mid - BTN_SMALL / 2.0), Vec2::new(wd, BTN_SMALL));
        let resp = ui.interact(r, ui.make_persistent_id(("dash-live", key)), Sense::click());
        ghost_paint(ui, r, &resp, text);
        if resp.clicked() { if i == 0 { *go = Some(2); } else { toggled = true; } }
        right -= wd + 8.0;
    }
    let line = |y: f32| p.rect_filled(Rect::from_min_max(Pos2::new(rect.min.x + 1.0, y), Pos2::new(rect.max.x - 1.0, y + 1.0)), 0.0, c_line());
    line(rect.min.y + head_h);
    let stage = Rect::from_min_max(Pos2::new(rect.min.x + 1.0, rect.min.y + head_h + 1.0), Pos2::new(rect.max.x - 1.0, rect.max.y - meta_h - 1.0));
    p.rect_filled(stage, 0.0, hex(0x05070B));
    let base = if landscape { Vec2::new(360.0, 240.0) } else { Vec2::new(200.0, 300.0) };
    let fit = ((stage.width() - 40.0) / base.x).min((stage.height() - 40.0) / base.y).min(1.5);
    let size = Vec2::new((base.x * fit).max(60.0), (base.y * fit).max(40.0));
    let screen = Rect::from_center_size(stage.center(), size);
    p.rect(screen.expand(10.0), CornerRadius::same(18), hex(0x0B0E14), Stroke::new(1.0, c_line()), StrokeKind::Inside);
    match frame {
        Some((id, _)) if on => { p.image(id, screen, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE); }
        _ => {
            p.rect_filled(screen, 0.0, hex(0x05070B));
            p.text(screen.center() - Vec2::new(0.0, 9.0), egui::Align2::CENTER_CENTER, tr("Live Preview is off"), FontId::proportional(13.5), c_muted());
            p.text(screen.center() + Vec2::new(0.0, 12.0), egui::Align2::CENTER_CENTER, tr("Start it on the Live Preview tab"), FontId::proportional(11.5), c_dim());
        }
    }
    line(rect.max.y - meta_h);
    let mut x = rect.min.x + 18.0;
    let y = rect.max.y - meta_h / 2.0;
    for (label, value, col) in meta {
        let l = p.text(Pos2::new(x, y), egui::Align2::LEFT_CENTER, format!("{}: ", tr(label)), FontId::proportional(12.0), c_muted());
        let v = p.text(Pos2::new(l.max.x, y), egui::Align2::LEFT_CENTER, value, FontId::proportional(12.0), *col);
        x = v.max.x + 20.0;
    }
    toggled
}


fn val(r: &Readings, key: &str) -> Option<f64> { r.get(key).and_then(|x| x.value).filter(|v| v.is_finite()) }
fn fmt(v: Option<f64>, f: impl Fn(f64) -> String) -> String { v.map_or("—".into(), f) }
fn series<'a>(h: &'a History, key: &str) -> &'a [f64] { h.get(key).map_or(&[], |v| v.as_slice()) }
fn human_rate(v: f64) -> String { format!("{}/s", human_bytes(v)) }

impl eframe::App for App {
    /// Transparent, so the quick panel's rounded corners show the desktop (the main window is opaque and fully painted).
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { [0.0; 4] }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // egui sends the title-bar theme once, in the first frame, and Windows sometimes drops it: repeat it a few times early on
        if [3, 10, 30, 60].contains(&ui.ctx().cumulative_pass_nr()) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::SetTheme(if LIGHT.load(Relaxed) { egui::SystemTheme::Light } else { egui::SystemTheme::Dark }));
        }
        guilog::at("frame start");
        splash::step("frame");
        if SPLASH_HELD.load(Relaxed) && splash::done() { // the logo is gone: show the window (or never hide it, if it was not hidden yet)
            SPLASH_HELD.store(false, Relaxed);
            if tray::START_HIDDEN.swap(0, Relaxed) == 0 { tray::show(); }
        }
        if tray::ready() && tray::START_HIDDEN.load(Relaxed) > 0 && tray::START_HIDDEN.fetch_sub(1, Relaxed) == 1 { tray::hide(); }
        if tray::ready() && ui.ctx().input(|i| i.viewport().close_requested()) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if settings_page::raw().get("close_to_tray").and_then(Value::as_bool).unwrap_or(true) { tray::hide(); } else { tray::quit(); } // Quit is also in the tray menu
        }
        guilog::beat();
        let _frame = guilog::Frame::new(self.page);
        guilog::input(ui.ctx());
        let size = ui.ctx().input(|i| i.viewport().inner_rect).map(|r| (r.width().round() as i32, r.height().round() as i32));
        if (self.page, size) != self.logged { self.logged = (self.page, size); guilog::line(&format!("page {} window {:?}", self.page, size)); }
        let ctx = ui.ctx().clone();
        if self.polled.elapsed() > Duration::from_millis(800) {
            guilog::at("poll monitor");
            self.running = lock::holder_pid();
            self.link = if self.running.is_some() { link_status() } else { None };
            self.write_ms = if self.running.is_some() { link_write_ms() } else { None };
            self.log = log_tail(200);
            self.polled = Instant::now();
        }
        ctx.request_repaint_after(Duration::from_millis(800));
        guilog::at("quick panel");
        self.quick_panel(&ctx);
        guilog::at("update dialogs");
        self.update_dialogs(&ctx);
        guilog::at("apply mode");
        self.apply_mode(&ctx);
        self.welcome_dialog(&ctx);
        self.toast(&ctx);
        guilog::at("shared lock");
        {
            let mut g = self.shared.lock().unwrap();
            (g.preview_on, g.fps) = (self.preview_on, self.fps);
            let dt = self.fps_mark.0.elapsed().as_secs_f32();
            if dt >= 2.0 {
                self.real_fps = (g.frame_id - self.fps_mark.1) as f32 / dt;
                self.fps_mark = (Instant::now(), g.frame_id);
            }
            if g.frame_id != self.seen_frame {
                if let Some((w, h, rgb)) = &g.frame {
                    let img = egui::ColorImage::from_rgb([*w, *h], rgb);
                    match &mut self.texture {
                        Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                        None => self.texture = Some(ctx.load_texture("lcd", img, egui::TextureOptions::LINEAR)),
                    }
                }
                self.seen_frame = g.frame_id;
            }
        }

        guilog::at("page");
        if self.look.minimal { self.minimal_ui(ui, &ctx); return; }
        // no separator line: with it the sidebar edge and the panel border read as one double line, and the left gap looked like 0
        egui::Panel::left("sidebar").exact_size(SIDEBAR_W).resizable(false).show_separator_line(false)
            .frame(egui::Frame::new().fill(c_bg1()).inner_margin(Margin { left: EDGE, right: EDGE, top: 26, bottom: EDGE })).show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c_bg1()).inner_margin(Margin { left: 0, right: EDGE, top: EDGE, bottom: EDGE })).show(ui, |ui| { // left 0: the sidebar's own right margin (EDGE) is the gap
            egui::Frame::new().fill(c_bg0()).stroke(Stroke::new(1.0, c_line())).corner_radius(CornerRadius::same(16)).inner_margin(Margin::same(if self.look.compact { 16 } else { 28 })).show(ui, |ui| {
            ui.set_min_size(ui.available_size()); // the framed panel always reaches the bottom of the window
            if self.page != self.shown_page { self.shown_page = self.page; self.gallery.fresh = true; self.look.page_changed(); }
            ui.set_opacity(self.look.opacity(&ctx));
            match self.page {
                0 => self.dashboard(ui, &ctx),
                1 => self.monitor_page(ui, &ctx),
                2 => self.preview_page(ui, &ctx),
                3 => self.gallery_page(ui, &ctx),
                4 => self.editor_page(ui, &ctx),
                5 => self.graph_page(ui, &ctx),
                6 => self.settings_page(ui, &ctx),
                7 => self.diagnostics_page(ui, &ctx),
                8 => self.about_page(ui, &ctx),
                _ => {
                let name = NAV.iter().flat_map(|g| g.1.iter()).nth(self.page).copied().unwrap_or("");
                ui.heading(tr(name));
                ui.label(egui::RichText::new(tr("This page is not available yet.")).color(c_muted()));
                }
            }
            });
        });
    }
}

// Segoe MDL2 Assets glyphs, in NAV order (gui_design.SIDEBAR_GLYPHS).
const GLYPHS: [char; 9] = ['\u{E80F}', '\u{E7F4}', '\u{E7B3}', '\u{E790}', '\u{E70F}', '\u{E9D2}', '\u{E713}', '\u{E9F9}', '\u{E946}'];

impl App {
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| { ui.add_space(15.0); ui.label(egui::RichText::new(format!("{} · {}", crate::VERSION, tr("Desktop app"))).size(11.0).color(c_muted())); });
        ui.add_space(14.0);
        let mut idx = 0;
        for (group, items) in NAV {
            ui.horizontal(|ui| { ui.add_space(15.0); ui.label(egui::RichText::new(tr(group)).size(10.0).strong().color(c_dim())); });
            for name in items {
                let on = self.page == idx;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
                let p = ui.painter();
                if on { p.rect_filled(rect, CornerRadius::same(10), c_cyan().gamma_multiply(0.12)); }
                else if resp.hovered() { p.rect_filled(rect, CornerRadius::same(10), c_bg2()); }
                if on { p.rect_filled(Rect::from_center_size(Pos2::new(rect.min.x + 1.5, rect.center().y), Vec2::new(3.0, 20.0)), CornerRadius::same(2), c_cyan()); }
                p.text(Pos2::new(rect.min.x + 14.0, rect.center().y), egui::Align2::LEFT_CENTER, GLYPHS[idx],
                       FontId::new(15.0, egui::FontFamily::Name("icons".into())), if on { c_cyan() } else { c_muted() });
                p.text(Pos2::new(rect.min.x + 44.0, rect.center().y), egui::Align2::LEFT_CENTER, tr(name), FontId::proportional(14.0), if on { c_text() } else { c_muted() });
                if resp.clicked() { self.page = idx; }
                idx += 1;
            }
            ui.add_space(10.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(egui::RichText::new(tr("Theme")).size(12.5).color(c_muted()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(12.0);
                    if settings_page::toggle(ui, LIGHT.load(Relaxed)) { self.flip_appearance(ui.ctx()); }
                });
            });
            ui.add_space(8.0);
            self.device_chip(ui);
        });
    }

    /// The Theme switch: light <-> dark window, kept in settings.json (`app_mode`, same key as the Python GUI).
    fn flip_appearance(&mut self, ctx: &egui::Context) {
        let light = !LIGHT.load(Relaxed);
        LIGHT.store(light, Relaxed);
        guilog::line(&format!("appearance: {}", if light { "light" } else { "dark" }));
        let _ = save_setting("app_mode", json!(if light { "light" } else { "dark" }));
        visuals(ctx);
    }

    /// Framed "DEVICE / TURMO · COM4" card at the bottom of the sidebar (gui_design.device_chip_text).
    fn device_chip(&mut self, ui: &mut egui::Ui) {
        let (text, col) = match (&self.running, &self.link) {
            (Some(_), Some((s, p))) if s.eq_ignore_ascii_case("connected") => (format!("TURMO · {p}"), c_green()),
            (Some(_), Some(_)) => (tr("Waiting for the display").to_string(), c_warn()),
            (Some(_), None) => (tr("Monitor running").to_string(), c_warn()),
            (None, _) => match self.ports.first() { Some(p) => (format!("TURMO · {p}"), c_green()), None => (tr("No device").to_string(), c_dim()) },
        };
        if self.logo.is_none() {
            if let Some(i) = tray::window_icon() {
                self.logo = Some(ui.ctx().load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba), egui::TextureOptions::LINEAR));
            }
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 71.0), Sense::hover());
        let p = ui.painter();
        p.rect(rect, CornerRadius::same(14), c_bg2(), Stroke::new(1.0, c_line()), StrokeKind::Inside);
        p.circle_filled(Pos2::new(rect.min.x + 17.0, rect.min.y + 22.0), 3.5, col);
        p.text(Pos2::new(rect.min.x + 28.0, rect.min.y + 22.0), egui::Align2::LEFT_CENTER, tr("DEVICE"), FontId::proportional(10.0), c_muted());
        p.text(Pos2::new(rect.min.x + 14.0, rect.min.y + 47.0), egui::Align2::LEFT_CENTER, text, FontId::monospace(13.0), c_text());
        if let Some(t) = &self.logo {
            let r = Rect::from_center_size(Pos2::new(rect.max.x - 28.0, rect.center().y), Vec2::splat(30.0));
            p.image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), if LIGHT.load(Relaxed) { Color32::BLACK } else { Color32::WHITE }); // white T, black on the light look
        }
    }

    fn dashboard(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        enum Act { Start, Stop, Restart, Test }
        let (readings, history, st, dir, error) = {
            let g = self.shared.lock().unwrap();
            (g.readings.clone(), g.history.clone(), g.settings.clone(), g.theme_dir.clone(), g.error.clone())
        };
        let busy = *self.busy.lock().unwrap();
        let running = self.running.is_some();
        let landscape = !st.orientation.eq_ignore_ascii_case("portrait");
        let resolution = if landscape { "480 × 320" } else { "320 × 480" };
        let port = match (&self.link, st.port.as_str()) { (Some((_, p)), _) if !p.is_empty() => p.clone(), (_, "") => tr("auto").into(), (_, p) => p.into() };
        let (state, state_col) = match (&self.running, &self.link) {
            (Some(_), Some((s, _))) if !s.eq_ignore_ascii_case("connected") => ("Waiting for the display", c_warn()),
            (Some(_), _) => ("Monitor running", c_green()),
            (None, _) if self.ports.is_empty() => ("Disconnected", c_crit()),
            _ => ("Connected", c_green()),
        };
        let mut act = None;
        let mut go = None;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(LEFT_W, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(LEFT_W);
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Device status")).size(14.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| badge(ui, tr(state), state_col));
                    });
                    ui.add_space(6.0);
                    for (k, v) in [("TURMO port", port.clone()), ("Resolution", resolution.to_string()), ("Active theme", dir.clone())] {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(tr(k)).size(13.0).color(c_muted()));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.label(egui::RichText::new(v).monospace().size(12.5)); });
                        });
                    }
                    ui.add_space(8.0);
                    let r = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover()).0;
                    ui.painter().rect_filled(r, 0.0, c_line());
                    ui.add_space(8.0);
                    let tw = ((ui.available_width() - 6.0) / 2.0).floor();
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 12.0);
                        ui.horizontal(|ui| {
                            if ctl_tile(ui, tw, !busy && !running, '\u{E768}', Some(c_green()), "Start", "Worker") { act = Some(Act::Start); }
                            if ctl_tile(ui, tw, !busy && running, '\u{E71A}', Some(c_crit()), "Stop", "Free the port") { act = Some(Act::Stop); }
                        });
                        ui.horizontal(|ui| {
                            if ctl_tile(ui, tw, !busy && running, '\u{E72C}', None, "Restart", "Reset USB link") { act = Some(Act::Restart); }
                            if ctl_tile(ui, tw, !busy && !running, '\u{E91B}', None, "Test image", "RGB pattern") { act = Some(Act::Test); }
                        });
                    });
                    if let Some(e) = &error { ui.label(egui::RichText::new(e).size(12.0).color(c_crit())); }
                });
                gap(ui);
                card_fill(ui, 0.0, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Quick theme")).size(14.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ghost(ui, "See all →").clicked() { go = Some(3); } });
                    });
                    ui.add_space(10.0);
                    let w = ui.available_width();
                    if self.gallery.names.is_empty() { self.gallery.load_meta(); }
                    let favs = self.gallery.favorite_themes();
                    let free = ui.max_rect().max.y - ui.cursor().min.y - 1.0;
                    if favs.is_empty() { // nothing chosen yet: a centred hint and a link to the Gallery
                        let c = Rect::from_min_size(ui.cursor().min, Vec2::new(w, free.max(40.0))).center();
                        ui.painter().text(c - Vec2::new(0.0, 12.0), egui::Align2::CENTER_CENTER, tr("No favorite theme"), FontId::proportional(13.0), c_muted());
                        let link = Rect::from_center_size(c + Vec2::new(0.0, 10.0), Vec2::new(w.min(200.0), 22.0));
                        let resp = ui.interact(link, ui.make_persistent_id("dash-quick-gallery"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                        ui.painter().text(link.center(), egui::Align2::CENTER_CENTER, tr("Open the gallery"), FontId::proportional(13.0), if resp.hovered() { c_text() } else { c_cyan() });
                        if resp.clicked() { go = Some(3); }
                    }
                    // the chips keep the size of a full card of 6: fewer favorites leave empty room, never bigger chips
                    let (cw, rows) = (((w - 8.0) / 2.0).floor(), gallery::MAX_FAVORITES.div_ceil(2));
                    let rh = ((free - 8.0 * (rows as f32 - 1.0)) / rows as f32).floor().max(40.0);
                    let o = ui.cursor().min;
                    for (i, folder) in favs.iter().enumerate() {
                        let (label, accent) = self.gallery.meta.get(folder).map_or((folder.as_str(), c_cyan()), |m| (m.name.as_str(), m.accent));
                        let r = Rect::from_min_size(Pos2::new(o.x + (i % 2) as f32 * (cw + 8.0), o.y + (i / 2) as f32 * (rh + 8.0)), Vec2::new(cw, rh));
                        let on = dir.trim_end_matches("-320x480") == folder;
                        if theme_chip(ui, ui.make_persistent_id(("dash-quick", i)), r, label, accent, on) { *self.note.lock().unwrap() = save_setting("theme", json!(folder)); }
                    }
                    ui.allocate_rect(Rect::from_min_size(o, Vec2::new(w, rows as f32 * rh + 8.0 * (rows as f32 - 1.0))), Sense::hover());
                });
            });
            gap(ui);
            ui.vertical(|ui| {
                let cw = ((ui.available_width() - 3.0 * 12.0) / 4.0).floor();
                let mh = if cw >= 210.0 { 84.0 } else { 104.0 };
                let g = |k: &str| series(&history, k).to_vec();
                let r = &readings;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    dash_metric(ui, cw, mh, "CPU LOAD", '\u{E950}', &fmt(val(r, "cpu.load"), |v| format!("{v:.0}%")), c_cyan(), &g("cpu.load"), Some(100.0), gauge_of(r, "cpu.load"));
                    dash_metric(ui, cw, mh, "CPU TEMP", '\u{E950}', &fmt(val(r, "cpu.temp"), |v| format!("{v:.0}°C")), c_warn(), &g("cpu.temp"), Some(100.0), gauge_of(r, "cpu.temp"));
                    dash_metric(ui, cw, mh, "GPU LOAD", '\u{E7F4}', &fmt(val(r, "gpu.load"), |v| format!("{v:.0}%")), c_blue(), &g("gpu.load"), Some(100.0), gauge_of(r, "gpu.load"));
                    dash_metric(ui, cw, mh, "RAM USED", '\u{E964}', &fmt(val(r, "mem.used"), |v| format!("{v:.1} GB")), c_violet(), &g("mem.used"), None, gauge_of(r, "mem.used"));
                });
                gap(ui);
                let card_h = (ui.max_rect().max.y - ui.cursor().min.y - GAP - mh).max(200.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), card_h), Sense::hover());
                let frame = if self.preview_on { self.texture.as_ref().map(|t| (t.id(), t.resolution_vec2())) } else { None };
                let meta = [("Status", tr(if self.preview_on { "Active" } else { "Stopped" }).to_string(), if self.preview_on { c_green() } else { c_muted() }),
                            ("Resolution", resolution.to_string(), c_text()), ("Port", port.replace(" ✓", ""), c_text())];
                if live_card(ui, rect, frame, self.preview_on, landscape, &meta, &mut go) {
                    *self.note.lock().unwrap() = save_setting("orientation", json!(if landscape { "portrait" } else { "landscape" }));
                }
                gap(ui);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    dash_metric(ui, cw, mh, "VRAM", '\u{E7F4}', &fmt(val(r, "gpu.vram_used"), |v| format!("{v:.1} GB")), c_cyan(), &g("gpu.vram_used"), None, gauge_of(r, "gpu.vram_used"));
                    net_tile(ui, cw, mh, Some('\u{E774}'), &fmt(val(r, "net.down"), human_rate), &fmt(val(r, "net.up"), human_rate), &g("net.down"), &g("net.up"));
                    dash_metric(ui, cw, mh, "DISK", '\u{EDA2}', &fmt(val(r, "disk.1.load"), |v| format!("{v:.0}%")), c_warn(), &g("disk.1.load"), Some(100.0), gauge_of(r, "disk.1.load"));
                    dash_metric(ui, cw, mh, "GPU TEMP", '\u{E7F4}', &fmt(val(r, "gpu.temp"), |v| format!("{v:.0}°C")), c_crit(), &g("gpu.temp"), Some(100.0), gauge_of(r, "gpu.temp"));
                });
            });
        });
        match act {
            Some(Act::Start) => self.run(ctx, start_monitor),
            Some(Act::Stop) => self.run(ctx, stop_monitor),
            Some(Act::Restart) => self.run(ctx, || { stop_monitor(); start_monitor() }),
            Some(Act::Test) => self.run(ctx, test_image),
            None => {}
        }
        if let Some(p) = go { self.page = p; }
    }
}

// ---- Monitor and Live Preview pages ----

impl App {
    fn save(&self, key: &str, value: Value) { *self.note.lock().unwrap() = save_setting(key, value); }

    /// Orientation, refresh and brightness: the same three controls on both pages.
    fn display_controls(&mut self, ui: &mut egui::Ui, st: &Settings, brightness: bool) {
        field(ui, "Orientation", |ui| {
            let cur = if st.orientation.eq_ignore_ascii_case("portrait") { "portrait" } else { "landscape" };
            if let Some(v) = segmented(ui, cur, &[("landscape", "Landscape"), ("portrait", "Portrait")]) { self.save("orientation", json!(v)); }
        });
        field(ui, "Refresh", |ui| {
            let cur = (st.refresh_ms as i64).to_string();
            if let Some(v) = segmented_w(ui, &cur, &[("250", "250 ms"), ("500", "500 ms"), ("1000", "1 s"), ("2000", "2 s")], None) {
                self.save("refresh_ms", json!(v.parse::<i64>().unwrap_or(500)));
            }
        });
        if brightness { self.brightness_field(ui, st); }
    }

    pub(crate) fn brightness_field(&mut self, ui: &mut egui::Ui, st: &Settings) {
        field(ui, "Brightness", |ui| {
            if self.bright_hold.is_none_or(|t| t.elapsed() > Duration::from_millis(1500)) { self.bright = st.brightness as f32; }
            ui.spacing_mut().slider_width = (ui.available_width() - 76.0).max(80.0);
            let r = ui.add(egui::Slider::new(&mut self.bright, 10.0..=100.0).integer().suffix(" %"));
            if r.dragged() { self.bright_hold = Some(Instant::now()); }
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                self.bright_hold = Some(Instant::now());
                self.save("brightness", json!(self.bright.round() as i64));
            }
        });
    }

    fn snapshot(&self) -> (Readings, Settings, String, Option<(usize, usize, Vec<u8>)>, u64) {
        let g = self.shared.lock().unwrap();
        (g.readings.clone(), g.settings.clone(), g.theme_dir.clone(), g.frame.clone(), g.frame_id)
    }

    fn port_text(&self, st: &Settings) -> String {
        match (&self.link, st.port.as_str()) { (Some((_, p)), _) if !p.is_empty() => p.clone(), (_, "") => self.ports.first().cloned().unwrap_or_else(|| tr("none found").into()), (_, p) => p.into() }
    }

    fn monitor_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (_, st, dir, _, _) = self.snapshot();
        let busy = *self.busy.lock().unwrap();
        let running = self.running.is_some();
        header(ui, "Monitor", "The background worker that drives the display.");
        let w = ((ui.available_width() - GAP) / 2.0).floor();
        ui.horizontal_top(|ui| {
            col(ui, w, |ui| {
                card(ui, |ui| {
                    card_title(ui, "HARDWARE", |ui| {
                        if small_btn(ui, "Refresh").on_hover_text(tr("Scan the registry for TURMO screens")).clicked() { self.ports = scan_ports(); }
                    });
                    kv(ui, "TURMO port", |ui| mono(ui, self.port_text(&st)));
                    if self.ports.len() > 1 { ui.label(egui::RichText::new(trf("Found: {ports}", &[("ports", &self.ports.join(", "))])).size(12.0).color(c_muted())); }
                });
                gap(ui);
                card_fill(ui, 0.0, |ui| {
                    card_title(ui, "QUICK SETTINGS", |_| {});
                    field(ui, "Theme", |ui| {
                        let cur = settings::alias(&st.theme);
                        egui::ComboBox::from_id_salt("theme").width(ui.available_width()).selected_text(cur.clone()).show_ui(ui, |ui| {
                            for n in self.themes.clone() { if ui.selectable_label(n == cur, &n).clicked() && n != cur { self.save("theme", json!(n)); } }
                        });
                    });
                    self.display_controls(ui, &st, true);
                    ui.add_space(10.0);
                    if let Some(t) = &self.texture {
                        let s = t.resolution_vec2();
                        let k = (ui.available_width() / s.x).min((ui.max_rect().max.y - ui.cursor().min.y - PAD as f32 - 4.0).max(60.0) / s.y).min(1.0);
                        ui.vertical_centered(|ui| { ui.add(egui::Image::new((t.id(), s * k)).corner_radius(CornerRadius::same(8))); });
                    }
                });
            });
            gap(ui);
            let rw = ui.available_width();
            col(ui, rw, |ui| {
                card(ui, |ui| {
                    let (txt, col) = if running { ("Running", c_green()) } else { ("Stopped", c_muted()) };
                    card_title(ui, "MONITOR CONTROL", |ui| badge(ui, tr(txt), col));
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(GAP / 2.0, GAP / 2.0);
                        ui.columns(2, |b| {
                            if button(&mut b[0], !busy && !running, "Start monitor", "Worker", true) { self.run(ctx, start_monitor); }
                            if button(&mut b[1], !busy && running, "Stop monitor", "Free the port", false) { self.run(ctx, stop_monitor); }
                        });
                        ui.columns(2, |b| {
                            if button(&mut b[0], !busy && !running, "Send test image", "RGB pattern; the port must be free", false) { self.run(ctx, test_image); }
                            if button(&mut b[1], !busy && running, "Restart monitor", "Reset the USB link", false) { self.run(ctx, || { stop_monitor(); start_monitor() }); }
                        });
                    });
                });
                gap(ui);
                card_fill(ui, 0.0, |ui| {
                    card_title(ui, "MONITOR LOG", |_| {});
                    let text = if self.log.is_empty() { tr("No Monitor output yet (only warnings and errors are logged here).").to_string() } else { self.log.clone() };
                    let h = (ui.max_rect().max.y - ui.cursor().min.y - PAD as f32 - 2.0).max(40.0);
                    egui::ScrollArea::vertical().max_height(h).auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                        ui.label(egui::RichText::new(text).monospace().size(11.5).color(c_muted()));
                    });
                });
            });
        });
        let _ = dir;
    }

    fn preview_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (readings, st, dir, frame, frame_id) = self.snapshot();
        let busy = *self.busy.lock().unwrap();
        let running = self.running.is_some();
        let history = self.shared.lock().unwrap().history.clone();
        let (w, h) = frame.as_ref().map_or((0, 0), |f| (f.0, f.1));
        let landscape = !st.orientation.eq_ignore_ascii_case("portrait");
        header(ui, "Live Preview", "Draws the active theme with live readings, without touching the LCD.");
        let page_bottom = ui.max_rect().max.y;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(300.0, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(300.0);
                card(ui, |ui| {
                    card_title(ui, "DISPLAY", |_| {});
                    self.display_controls(ui, &st, true);
                    ui.add_space(10.0);
                    ui.columns(2, |b| {
                        if button_h(&mut b[0], frame.is_some(), "Capture", "Save the last frame as a PNG in Pictures", true, BTN_MID) {
                            if let Some((w, h, rgb)) = frame.clone() { self.run(ctx, move || capture(w, h, &rgb)); }
                        }
                        if button_h(&mut b[1], !busy && !running, "Pixel test", "Send the RGB test pattern (the port must be free)", false, BTN_MID) { self.run(ctx, test_image); }
                    });
                });
                gap(ui);
                card(ui, |ui| {
                    card_title(ui, "STATE", |_| {});
                    let (txt, col) = if self.preview_on { ("running", c_green()) } else { ("stopped", c_muted()) };
                    kv(ui, "Preview", |ui| badge(ui, tr(txt), col));
                    kv(ui, "Frames", |ui| mono(ui, format!("#{frame_id}")));
                    kv(ui, "Real FPS", |ui| mono(ui, format!("{:.1}", self.real_fps)));
                    kv(ui, "Port", |ui| mono(ui, self.port_text(&st)));
                });
                gap(ui);
                card_to(ui, page_bottom, |ui| {
                    card_title(ui, "ACTIVE THEME", |_| {});
                    let (name, accent, bg) = theme_swatch(&dir);
                    ui.label(egui::RichText::new(name).strong());
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), Sense::hover());
                    let third = rect.width() / 3.0;
                    for (i, c) in [accent, bg, c_text().gamma_multiply(0.6)].into_iter().enumerate() {
                        let r = Rect::from_min_size(Pos2::new(rect.min.x + third * i as f32, rect.min.y), Vec2::new(third, rect.height()));
                        ui.painter().rect_filled(r, CornerRadius::same(3), c);
                    }
                    ui.add_space(6.0);
                    ui.columns(2, |b| {
                        if button_h(&mut b[0], true, "Change theme", "Open the Gallery", false, BTN_MID) { self.page = 3; }
                        if button_h(&mut b[1], true, "Theme Editor", "Open the Theme Editor", false, BTN_MID) { self.page = 4; }
                    });
                });
            });
            gap(ui);
            // At the smallest window the left cards are taller than the page: the right column ends on their bottom line.
            let page_bottom = ui.min_rect().max.y.max(page_bottom);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if btn_h(ui, !self.preview_on, "Start Preview", "Draw frames again", pal_primary(), 104.0, BTN_MID) { self.preview_on = true; }
                    if btn_h(ui, self.preview_on, "Stop Preview", "Freeze the picture", pal_danger(), 104.0, BTN_MID) { self.preview_on = false; }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(tr("FPS")).color(c_muted()));
                    ui.add(egui::Slider::new(&mut self.fps, 0.5..=10.0).step_by(0.5));
                });
                gap(ui);
                // The two tile rows end on the page bottom, like the left cards; the picture takes what is left above them.
                // Exact layout: box + caption row + GAP + tiles fill the column, so the box ends GAP above the tiles at any window height.
                let tiles_h = 2.0 * 78.0 + GAP;
                const CAPTION_H: f32 = 22.0;
                let box_h = (page_bottom - tiles_h - GAP - CAPTION_H - ui.cursor().min.y).max(160.0);
                let (box_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), box_h), Sense::hover());
                ui.painter().rect(box_rect, CornerRadius::same(18), c_bg0(), Stroke::new(1.0, hex(0x38414E)), StrokeKind::Inside);
                let inner = box_rect.shrink(15.0);
                if let Some(t) = &self.texture {
                    let s = t.resolution_vec2();
                    let k = (inner.width() / s.x).min(inner.height() / s.y);
                    // paint_at, not put: `put` would move the layout cursor back up into the box.
                    egui::Image::new((t.id(), s * k)).corner_radius(CornerRadius::same(6)).paint_at(ui, Rect::from_center_size(inner.center(), s * k));
                } else {
                    ui.painter().text(inner.center(), egui::Align2::CENTER_CENTER, tr("No preview yet."), FontId::proportional(14.0), c_muted());
                }
                let (cap_rect, _) = ui.allocate_exact_size(Vec2::new(box_rect.width(), CAPTION_H), Sense::hover());
                let state = if self.preview_on { tr("running") } else { tr("stopped") };
                let shape = if landscape { tr("Landscape") } else { tr("Portrait") };
                ui.painter().text(cap_rect.center_top() + Vec2::new(0.0, 6.0), egui::Align2::CENTER_TOP, format!("{shape} · {w} × {h} · {} {state}", tr("Preview")), FontId::proportional(12.0), c_muted());
                ui.add_space(GAP);
                let cw = (ui.available_width() - 3.0 * GAP) / 4.0;
                let g = |k: &str| series(&history, k).to_vec();
                let r = &readings;
                let cells: [(&str, &str, Color32, fn(f64) -> String); 6] = [
                    ("CPU LOAD", "cpu.load", c_cyan(), |v| format!("{v:.0}%")), ("CPU TEMP", "cpu.temp", c_warn(), |v| format!("{v:.0}°C")),
                    ("GPU LOAD", "gpu.load", c_blue(), |v| format!("{v:.0}%")), ("GPU TEMP", "gpu.temp", c_crit(), |v| format!("{v:.0}°C")),
                    ("RAM LOAD", "mem.load", c_violet(), |v| format!("{v:.0}%")), ("RAM USED", "mem.used", c_violet(), |v| format!("{v:.1} GB"))];
                for (i, row) in cells.chunks(4).enumerate() {
                    if i > 0 { gap(ui); }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        for (t, k, c, f) in row { metric(ui, cw, t, &fmt(val(r, k), f), *c, &g(k), gauge_of(r, k)); }
                        if i == 1 { net_tile(ui, cw * 2.0 + GAP, 78.0, None, &fmt(val(r, "net.down"), human_rate), &fmt(val(r, "net.up"), human_rate), &g("net.down"), &g("net.up")); }
                    });
                }
            });
        });
    }
}

/// `--smoke FILE`: Start, wait, read the state, Stop, and write what happened (no window, no clicks needed).
fn smoke(out: &str) {
    let mut log = vec![start_monitor()];
    std::thread::sleep(Duration::from_secs(4));
    let pid = lock::holder_pid();
    log.push(format!("pid after start: {pid:?}; link: {:?}", link_status()));
    log.push(start_monitor());
    let t = Instant::now();
    log.push(stop_monitor());
    let px: Vec<u8> = (0..4 * 2 * 3).map(|i| (i * 10) as u8).collect();
    let png_path = PathBuf::from(format!("{out}.png"));
    log.push(save_png(&png_path, 4, 2, &px));
    log.push(format!("png bytes: {:?}", std::fs::metadata(&png_path).map(|m| m.len())));
    log.push(format!("ports: {:?}; themes: {}; log tail chars: {}", scan_ports(), Themes::find(None).names().len(), log_tail(50).len()));
    log.push(format!("stop took {:.1}s; pid after stop: {:?}; link: {:?}", t.elapsed().as_secs_f64(), lock::holder_pid(), link_status()));
    let _ = std::fs::write(out, log.join("\n"));
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--splash-only") { splash::start(); for n in ["settings", "monitor", "window", "app", "frame"] { splash::step(n); } while !splash::done() { std::thread::sleep(std::time::Duration::from_millis(20)); } return Ok(()); } // look at the logo alone
    if let Some(i) = args.iter().position(|a| a == "--smoke") { smoke(args.get(i + 1).map_or("smoke.txt", |s| s)); return Ok(()); }
    let page = args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(0);
    let section = args.iter().position(|a| a == "--section").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(0);
    if !tray::first_instance() { return Ok(()); }
    startup::register_app_name();
    let hidden = args.iter().any(|a| a == "--startup"); // started by Windows at sign-in: window stays in the tray
    // the logo shows first; the window is built behind it, hidden, and shown when the logo is gone
    if !hidden && settings_page::raw().get(SPLASH_KEY).and_then(Value::as_bool).unwrap_or(true) { splash::start(); SPLASH_HELD.store(true, Relaxed); }
    welcome::probe();
    guilog::init();
    i18n::init();
    tray::START_HIDDEN.store(if hidden || SPLASH_HELD.load(Relaxed) { 5 } else { 0 }, Relaxed);
    splash::step("settings");
    // Sign-in start, or "Start Monitor when TURMO opens": bring the display up too (no-op when a Monitor runs).
    if hidden || settings_page::raw().get("autostart_monitor").and_then(Value::as_bool).unwrap_or(false) { std::thread::spawn(|| { start_monitor(); }); }
    splash::step("monitor");
    // sizes are logical px: the UI font scale multiplies them, so the layout keeps its 1200 x 760 points
    let saved = settings_page::raw();
    let (minimal, k) = (appearance::minimal_saved(&saved), appearance::font_scale(&saved));
    let size = if minimal { appearance::MINIMAL } else { appearance::FULL } * k;
    let mut viewport = egui::ViewportBuilder::default().with_inner_size(size).with_min_inner_size(size).with_title("TURMO Display Control").with_visible(!hidden && !SPLASH_HELD.load(Relaxed))
        .with_resizable(!minimal).with_maximize_button(!minimal);
    if let Some(icon) = tray::window_icon() { viewport = viewport.with_icon(icon); }
    let opts = eframe::NativeOptions { viewport, ..Default::default() };
    guilog::at("creating the window");
    eframe::run_native("TURMO", opts, Box::new(move |cc| { guilog::at("building the app"); splash::step("window"); let mut app = App::new(cc); splash::step("app"); app.page = page; app.look.tab = page.min(3); app.settings_ui.section = section; Ok(Box::new(app)) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn status_from_a_stale_file_or_another_monitor_is_not_shown() {
        let s = |t: f64, pid: Option<u32>| json!({"state": "connected", "time": t, "pid": pid});
        assert!(status_is_current(&s(100.0, Some(7)), Some(7), 105.0), "fresh and from the lock holder");
        assert!(!status_is_current(&s(100.0, Some(7)), Some(7), 111.0), "older than 10 s: the Monitor is gone");
        assert!(!status_is_current(&s(100.0, Some(8)), Some(7), 101.0), "a second Monitor's file is not the holder's");
        assert!(!status_is_current(&s(100.0, Some(7)), None, 101.0), "no Monitor holds the lock");
        assert!(status_is_current(&json!({"state": "connected", "time": 100.0}), Some(7), 101.0), "an older Monitor writes no pid");
        assert!(!status_is_current(&json!({"state": "connected"}), Some(7), 101.0), "no time: not trusted");
    }

    #[test] fn segment_fill() {
        assert_eq!(lit_segments(0.0), 0);
        assert_eq!(lit_segments(0.01), 1); // never looks empty while something is used
        assert_eq!(lit_segments(0.5), 10);
        assert_eq!(lit_segments(1.0), SEGMENTS);
        assert_eq!(lit_segments(7.0), SEGMENTS);
        assert_eq!(lit_segments(f32::NAN.max(0.0)), 0);
    }

    #[test] fn sparkline_scale() {
        // a load uses 0-100, so a quiet 5% stays near the baseline
        let q = spark_norm(&[5.0, 5.0, 5.0, 5.0], Some((0.0, 100.0)));
        assert!(q.iter().all(|&v| (v - 0.05).abs() < 1e-6));
        // without a fixed scale the window's own range is used; the average keeps the ends inside 0..=1
        let r = spark_norm(&[10.0, 20.0, 30.0], None);
        assert!(r[0] >= 0.0 && r[2] <= 1.0 && r[0] < r[1] && r[1] < r[2]);
        // a flat line sits mid-height, one value does not panic
        assert_eq!(spark_norm(&[7.0, 7.0], None), vec![0.5, 0.5]);
        assert_eq!(spark_norm(&[7.0], None), vec![0.5]);
    }
}
