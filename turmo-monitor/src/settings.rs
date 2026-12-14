//! What the Monitor takes from %APPDATA%\TURMO\settings.json, and the drawing steps that depend on it:
//! brightness, panel colour curve, °F, soft readings, theme folders (custom wins) and live theme/orientation watching.
//! Ported from scripts\settings.py and turmo_runtime.py; the maths must match.
use crate::render::{Reading, Readings, Theme};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub theme: String,
    pub orientation: String,
    pub refresh_ms: f64,
    pub brightness: i64,
    pub fahrenheit: bool,
    pub port: String,
    pub color_correction: bool,
    pub gain: [i32; 3],
    /// Which NVIDIA card feeds the GPU readings (0 = first).
    pub gpu_index: u32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { theme: "cyberpunk-neon".into(), orientation: "landscape".into(), refresh_ms: 500.0, brightness: 100,
                   fahrenheit: false, port: String::new(), color_correction: true, gain: [100; 3], gpu_index: 0 }
    }
}

impl Settings {
    pub fn refresh_seconds(&self) -> f64 { (self.refresh_ms / 1000.0).max(0.1) }
}

/// Python: `str(x).lower()` in ("false","0","no","off","none","") is off, anything else on.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Null => false,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !matches!(s.trim().to_lowercase().as_str(), "false" | "0" | "no" | "off" | "none" | ""),
        _ => true,
    }
}

fn gain_of(v: Option<&Value>) -> [i32; 3] {
    let mut out = [100; 3];
    for (i, k) in ["r", "g", "b"].iter().enumerate() {
        let n = match v.and_then(|g| g.get(k)) {
            Some(Value::Number(n)) => n.as_f64().filter(|f| f.is_finite()).map_or(100, |f| f.round_ties_even() as i32),
            Some(Value::String(s)) => s.trim().parse::<f64>().ok().filter(|f| f.is_finite()).map_or(100, |f| f.round_ties_even() as i32),
            _ => 100,
        };
        out[i] = n.clamp(70, 130);
    }
    out
}

/// (settings, theme name) from the text of the file; the theme is None when the file is unusable (the loop must not
/// flash the default theme then) or names no string.
pub fn parse(text: &str) -> (Settings, Option<String>) {
    let mut s = Settings::default();
    let Ok(Value::Object(m)) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else { return (s, None) };
    let theme = m.get("theme").and_then(Value::as_str).map(String::from);
    if let Some(t) = &theme { s.theme = t.clone(); }
    if let Some(o) = m.get("orientation").and_then(Value::as_str) { s.orientation = o.into(); }
    if let Some(r) = m.get("refresh_ms").and_then(Value::as_f64).filter(|r| r.is_finite()) { s.refresh_ms = r; }
    match m.get("brightness") { // Python int(): a number cuts the decimals, a numeric text parses, the rest means 100
        Some(Value::Number(n)) => if let Some(f) = n.as_f64().filter(|f| f.is_finite()) { s.brightness = f as i64 },
        Some(Value::String(t)) => if let Ok(i) = t.trim().parse::<i64>() { s.brightness = i },
        _ => {}
    }
    s.fahrenheit = m.get("units").and_then(|u| u.get("temp")).and_then(Value::as_str) == Some("fahrenheit");
    if let Some(p) = m.get("port").and_then(Value::as_str) { s.port = p.into(); }
    if let Some(c) = m.get("color_correction") { s.color_correction = truthy(c); }
    s.gain = gain_of(m.get("color_gain"));
    s.gpu_index = m.get("gpu_index").and_then(Value::as_u64).map_or(0, |i| i.min(64) as u32);
    (s, theme)
}

pub fn path() -> PathBuf { crate::lock::config_dir().join("settings.json") }

/// One read of the file: defaults (and no theme) when it is missing, half written or locked.
pub fn load_once() -> (Settings, Option<String>) {
    match std::fs::read_to_string(path()) { Ok(t) => parse(&t), Err(_) => (Settings::default(), None) }
}

// ---- soft readings ----

pub const SMOOTH_SECONDS: f64 = 0.8;

/// Loads, temperatures, clocks and network speeds ease towards each new reading (63 % of a jump after SMOOTH_SECONDS).
pub fn smooth(readings: &Readings, state: &mut HashMap<String, f64>, elapsed: f64) -> Readings {
    let share = 1.0 - (-elapsed.max(0.0) / SMOOTH_SECONDS).exp();
    let mut out = readings.clone();
    for (key, rd) in readings {
        if !(key.contains("load") || [".temp", ".freq", ".down", ".up"].iter().any(|e| key.ends_with(e))) { continue; }
        let Some(v) = rd.value.filter(|v| v.is_finite()) else { state.remove(key); continue };
        let prev = *state.get(key).unwrap_or(&v);
        let now = prev + (v - prev) * share;
        state.insert(key.clone(), now);
        out.insert(key.clone(), Reading { value: Some(now), ..rd.clone() });
    }
    state.retain(|k, _| readings.contains_key(k));
    out
}

// ---- °F ----

pub fn to_fahrenheit(readings: &Readings) -> Readings {
    let mut out = readings.clone();
    for (key, rd) in readings {
        if let Some(v) = rd.value && key.ends_with(".temp") && (rd.unit == "°C" || rd.unit.is_empty()) {
            out.insert(key.clone(), Reading { value: Some(v * 9.0 / 5.0 + 32.0), unit: "°F".into(), label: rd.label.clone(), text: None });
        }
    }
    out
}

pub const HISTORY_MAX: usize = 600;

/// Adds this tick's values to the per-sensor history (kept in °C), newest last.
pub fn push_history(history: &mut crate::render::History, readings: &Readings) {
    for (key, rd) in readings {
        if let Some(v) = rd.value.filter(|v| v.is_finite()) {
            let h = history.entry(key.clone()).or_default();
            h.push(v);
            if h.len() > HISTORY_MAX { h.drain(..h.len() - HISTORY_MAX); }
        }
    }
}

/// The history with the temperatures in °F, as `to_fahrenheit` does for the readings.
pub fn history_fahrenheit(history: &crate::render::History) -> crate::render::History {
    history.iter().map(|(k, v)| (k.clone(), if k.ends_with(".temp") { v.iter().map(|c| c * 9.0 / 5.0 + 32.0).collect() } else { v.clone() })).collect()
}

/// The theme to draw in Fahrenheit: a bare "°" after a temperature becomes "°F", and the scales of bars, gauges and
/// graphs on a temperature move to °F. None when nothing changes.
pub fn fahrenheit_theme(theme: &Theme) -> Option<Theme> {
    let mut t = theme.clone();
    let mut changed = false;
    for w in &mut t.widgets {
        let temp = w["sensor"].as_str().is_some_and(|s| s.ends_with(".temp"));
        let kind = w["type"].as_str().unwrap_or("").to_string();
        if kind == "metric" && temp && let Some(f) = w["format"].as_str().filter(|f| f.ends_with('°')) {
            w["format"] = Value::String(format!("{f}F"));
            changed = true;
        }
        if temp && matches!(kind.as_str(), "bar" | "gauge" | "graph") {
            for k in ["min", "max"] {
                if let Some(n) = w[k].as_f64().filter(|n| n.abs() < 1e9) { w[k] = Value::from(n * 9.0 / 5.0 + 32.0); changed = true; }
            }
        }
    }
    changed.then_some(t)
}

/// A "temps" module writes °C by itself: the LCD keeps Celsius for those themes.
pub fn keeps_celsius(theme: &Theme) -> bool {
    theme.widgets.iter().any(|w| w["type"] == "module" && matches!(w["module"].as_str(), Some("temps" | "ring" | "stat")))
}

// ---- brightness and panel colour ----

/// `frame` is RGB888. 100 or more leaves it alone.
pub fn dim(frame: &mut [u8], percent: i64) {
    if percent >= 100 { return; }
    let factor = percent.max(0) as f64 / 100.0;
    let table: Vec<u8> = (0..256).map(|i| (i as f64 * factor + 0.5) as u8).collect();
    for b in frame.iter_mut() { *b = table[*b as usize]; }
}

const PANEL_LEVELS: [f64; 8] = [0.0, 36.0, 73.0, 109.0, 146.0, 182.0, 219.0, 255.0];
const PANEL_SHARE: [[f64; 8]; 3] = [[0.0, 16.0, 46.0, 87.0, 114.0, 131.0, 148.0, 168.0], [0.0, 27.0, 58.0, 103.0, 124.0, 144.0, 158.0, 180.0],
                                    [0.0, 57.0, 94.0, 123.0, 142.0, 152.0, 170.0, 194.0]];

fn interp(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    if x <= xs[0] { return ys[0]; }
    for i in 1..xs.len() {
        if x <= xs[i] { return ys[i - 1] + (ys[i] - ys[i - 1]) * (x - xs[i - 1]) / (xs[i] - xs[i - 1]); }
    }
    ys[ys.len() - 1]
}

/// Three 256-entry tables (R, G, B): the three colours follow one grey curve (their mean), then the white balance `gain` (%).
pub fn panel_tables(gain: [i32; 3]) -> [[u8; 256]; 3] {
    let shares: Vec<Vec<f64>> = PANEL_SHARE.iter().map(|ys| {
        let last = ys[7];
        (0..8).map(|i| ys[..=i].iter().cloned().fold(f64::MIN, f64::max) / last).collect()
    }).collect();
    let mean: Vec<f64> = (0..8).map(|i| (shares[0][i] + shares[1][i] + shares[2][i]) / 3.0).collect();
    let mut out = [[0u8; 256]; 3];
    for c in 0..3 {
        for x in 0..256usize {
            let v = interp(interp(x as f64, &PANEL_LEVELS, &mean), &shares[c], &PANEL_LEVELS).round_ties_even();
            out[c][x] = if x == 0 { 0 } else if x == 255 { 255 } else { v.clamp(0.0, 255.0) as u8 };
            if gain[c] != 100 { out[c][x] = (out[c][x] as f64 * gain[c] as f64 / 100.0).round_ties_even().min(255.0) as u8; }
        }
    }
    out
}

pub fn correct_panel(frame: &mut [u8], t: &[[u8; 256]; 3]) {
    for p in frame.chunks_exact_mut(3) { for c in 0..3 { p[c] = t[c][p[c] as usize]; } }
}

// ---- theme folders and live watching ----

pub struct Themes { builtin: PathBuf }
pub type Stamp = (String, Option<u128>);

/// What the loop draws now and what it has seen, so a change shows without a restart.
pub struct Watch { pub target: String, pub seen_setting: String, pub current: Stamp, pub bad: Option<Stamp> }

pub fn alias(name: &str) -> String { if name == "minimal" { "minimal-dark".into() } else { name.into() } }

impl Themes {
    /// `--themes DIR`, else TURMO_THEMES, else `themes` next to the exe, else `themes` in the current folder.
    pub fn find(arg: Option<&str>) -> Themes {
        let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("themes")));
        let from_env = std::env::var("TURMO_THEMES").ok().map(PathBuf::from);
        let builtin = arg.map(PathBuf::from).or(from_env).into_iter().chain(exe).chain([PathBuf::from("themes")])
            .find(|p| p.is_dir()).unwrap_or_else(|| PathBuf::from("themes"));
        Themes { builtin }
    }
    #[cfg(test)]
    pub fn at(builtin: PathBuf) -> Themes { Themes { builtin } }
    pub fn custom() -> PathBuf { crate::lock::config_dir().join("themes").join("custom") }

    pub fn is_custom(name: &str) -> bool { Self::custom().join(name).join("theme.json").is_file() }
    pub fn is_builtin(&self, name: &str) -> bool { self.builtin.join(name).join("theme.json").is_file() }

    /// A custom theme of the same name wins over the official one.
    pub fn folder(&self, name: &str) -> PathBuf {
        let mine = Self::custom().join(name);
        if mine.join("theme.json").is_file() { mine } else { self.builtin.join(name) }
    }
    /// Portrait draws `<theme>-320x480` when that folder exists.
    pub fn live_dir(&self, name: &str, landscape: bool) -> String {
        if !landscape && self.folder(&format!("{name}-320x480")).is_dir() { format!("{name}-320x480") } else { name.into() }
    }
    pub fn stamp(&self, dir: &str) -> Option<u128> {
        let t = std::fs::metadata(self.folder(dir).join("theme.json")).ok()?.modified().ok()?;
        t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_nanos())
    }
    pub fn load(&self, dir: &str) -> Result<Theme, String> { Theme::load(&self.folder(dir).join("theme.json")) }
    /// Every selectable theme (official and custom), without the portrait variants, sorted.
    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = [&self.builtin, &Self::custom()].into_iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten()
            .filter(|e| e.path().join("theme.json").is_file()).filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| !n.ends_with("-320x480")).collect();
        v.sort();
        v.dedup();
        v
    }

    /// The stamp to load now, if it differs from what is on screen and did not already fail. A `--theme` stays until
    /// the theme in settings.json changes; anything but a non-empty text there keeps what is drawn.
    pub fn to_draw(&self, w: &mut Watch, setting_theme: Option<&str>, landscape: bool) -> Option<Stamp> {
        if let Some(t) = setting_theme.filter(|t| !t.is_empty()) {
            let chosen = alias(t);
            if chosen != w.seen_setting { w.seen_setting = chosen.clone(); w.target = chosen; }
        }
        let dir = self.live_dir(&w.target, landscape);
        let want = (dir.clone(), self.stamp(&dir));
        (want != w.current && Some(&want) != w.bad.as_ref()).then_some(want)
    }
}

/// (seen, landscape, changed): the orientation in settings.json changed since the last frame. Anything but
/// "landscape" or "portrait" keeps what is drawn.
pub fn orientation_to_draw(seen: &str, setting: &str, landscape: bool) -> (String, bool, bool) {
    if !matches!(setting, "landscape" | "portrait") || setting == seen { return (seen.into(), landscape, false); }
    let want = setting == "landscape";
    (setting.into(), want, want != landscape)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rd(v: f64, u: &str) -> Reading { Reading { value: Some(v), unit: u.into(), label: String::new(), text: None } }

    #[test] fn the_gpu_index_is_read_and_defaults_to_the_first_card() {
        assert_eq!(parse("{\"gpu_index\":1}").0.gpu_index, 1);
        for bad in ["{}", "{\"gpu_index\":-1}", "{\"gpu_index\":\"1\"}", "{\"gpu_index\":1.5}"] { assert_eq!(parse(bad).0.gpu_index, 0, "{bad}"); }
        assert_eq!(parse("{\"gpu_index\":9999}").0.gpu_index, 64);
    }

    #[test] fn parses_like_python() {
        let (s, t) = parse("\u{feff}{\"theme\":\"minimal\",\"orientation\":\"portrait\",\"refresh_ms\":1000,\"brightness\":\"40\",\"units\":{\"temp\":\"fahrenheit\"},\"color_correction\":\"off\",\"color_gain\":{\"r\":150,\"g\":\"90\",\"b\":true}}");
        assert_eq!(t.as_deref(), Some("minimal"));
        assert_eq!((s.orientation.as_str(), s.refresh_ms, s.brightness, s.fahrenheit, s.color_correction), ("portrait", 1000.0, 40, true, false));
        assert_eq!(s.gain, [130, 90, 100]);
        assert_eq!(parse("not json"), (Settings::default(), None));
        assert_eq!(parse("[1]"), (Settings::default(), None));
        assert_eq!(parse("{\"theme\":3}").1, None);
        assert_eq!(Settings { refresh_ms: 20.0, ..Default::default() }.refresh_seconds(), 0.1);
    }
    #[test] fn smoothing_eases() {
        let mut st = HashMap::new();
        let first: Readings = [("cpu.load".to_string(), rd(0.0, "%")), ("mem.used".to_string(), rd(4.0, "GB"))].into();
        smooth(&first, &mut st, 0.5);
        let jump: Readings = [("cpu.load".to_string(), rd(100.0, "%")), ("mem.used".to_string(), rd(8.0, "GB"))].into();
        let out = smooth(&jump, &mut st, SMOOTH_SECONDS);
        assert!((out["cpu.load"].value.unwrap() - 63.2).abs() < 0.1);
        assert_eq!(out["mem.used"].value, Some(8.0)); // not a smoothed kind
        smooth(&Readings::new(), &mut st, 0.5);
        assert!(st.is_empty());
    }
    #[test] fn fahrenheit() {
        let r: Readings = [("cpu.temp".to_string(), rd(100.0, "°C")), ("cpu.load".to_string(), rd(5.0, "%"))].into();
        let f = to_fahrenheit(&r);
        assert_eq!((f["cpu.temp"].value, f["cpu.temp"].unit.as_str()), (Some(212.0), "°F"));
        assert_eq!(f["cpu.load"].value, Some(5.0));
    }
    #[test] fn dim_and_panel() {
        let mut f = vec![255, 100, 0];
        dim(&mut f, 50);
        assert_eq!(f, [128, 50, 0]);
        let mut g = vec![1, 2, 3]; dim(&mut g, 100); assert_eq!(g, [1, 2, 3]);
        let t = panel_tables([100; 3]);
        for c in 0..3 { assert_eq!((t[c][0], t[c][255]), (0, 255)); assert!(t[c].windows(2).all(|w| w[0] <= w[1])); }
        assert!(t[2][100] < 100 && t[0][100] > t[2][100]); // blue is brought down, red up (panel's blue-heavy curve)
        assert_eq!(panel_tables([70, 100, 130])[0][255], 178); // Python round(178.5) = 178 (ties to even)
    }
    #[test] fn panel_tables_equal_python() { // numbers printed by scripts\settings.py (_panel_tables) on 2026-12-13
        for (gain, sum, r, g, b) in [([100, 100, 100], 40607329u64, [0, 69, 112, 160, 205, 255], [0, 58, 103, 155, 202, 255], [0, 31, 85, 140, 205, 255]),
                                     ([85, 112, 130], 45710658, [0, 59, 95, 136, 174, 217], [0, 65, 115, 174, 226, 255], [0, 40, 110, 182, 255, 255])] {
            let t = panel_tables(gain);
            let flat: Vec<u8> = t.iter().flatten().copied().collect();
            assert_eq!(flat.iter().enumerate().map(|(i, v)| (i as u64 + 1) * *v as u64).sum::<u64>(), sum, "gain {gain:?}");
            for (c, want) in [r, g, b].iter().enumerate() { assert_eq!(t[c].iter().step_by(51).copied().collect::<Vec<_>>(), want); }
        }
    }
    #[test] fn orientation() {
        assert_eq!(orientation_to_draw("landscape", "portrait", true), ("portrait".into(), false, true));
        assert_eq!(orientation_to_draw("portrait", "portrait", false).2, false);
        assert_eq!(orientation_to_draw("portrait", "sideways", false).2, false);
    }
    #[test] fn theme_watch() {
        let dir = std::env::temp_dir().join(format!("turmo-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for n in ["aa", "aa-320x480", "bb"] { std::fs::create_dir_all(dir.join(n)).unwrap(); std::fs::write(dir.join(n).join("theme.json"), "{}").unwrap(); }
        let t = Themes::at(dir.clone());
        assert_eq!(t.live_dir("aa", true), "aa");
        assert_eq!(t.live_dir("aa", false), "aa-320x480");
        assert_eq!(t.live_dir("bb", false), "bb");
        let mut w = Watch { target: "aa".into(), seen_setting: "other".into(), current: ("aa".into(), t.stamp("aa")), bad: None };
        assert_eq!(t.to_draw(&mut w, None, true), None);            // unreadable settings: keep
        assert_eq!(t.to_draw(&mut w, Some("other"), true), None);   // the --theme stays until the setting changes
        assert_eq!(t.to_draw(&mut w, Some("bb"), true).map(|s| s.0), Some("bb".into()));
        w.bad = Some(("bb".into(), t.stamp("bb")));
        assert_eq!(t.to_draw(&mut w, Some("bb"), true), None);      // failed once: not retried until the file changes
        assert_eq!(t.to_draw(&mut w, Some("minimal"), true).map(|s| s.0), Some("minimal-dark".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
