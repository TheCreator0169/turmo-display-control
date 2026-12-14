//! Theme renderer (port of libre_panel.render.renderer, widget by widget).
//! Done: rect (gradient, radius, outline), image (stretch/contain/cover), text, metric, clock.
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use tiny_skia::*;
use crate::widgets;

pub type Rgba = [u8; 4];
/// Recent values per sensor (oldest first, NaN = gap), for the graphs.
pub type History = HashMap<String, Vec<f64>>;

const FONTS: &[(&str, &[u8])] = &[
    ("Barlow-Bold", include_bytes!("../assets/fonts/Barlow-Bold.ttf")),
    ("Barlow-Medium", include_bytes!("../assets/fonts/Barlow-Medium.ttf")),
    ("Barlow-Regular", include_bytes!("../assets/fonts/Barlow-Regular.ttf")),
    ("Barlow-SemiBold", include_bytes!("../assets/fonts/Barlow-SemiBold.ttf")),
    ("BarlowCondensed-Medium", include_bytes!("../assets/fonts/BarlowCondensed-Medium.ttf")),
    ("BarlowCondensed-SemiBold", include_bytes!("../assets/fonts/BarlowCondensed-SemiBold.ttf")),
    ("JetBrainsMono-Bold", include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf")),
    ("JetBrainsMono-Medium", include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf")),
    ("LiberationSans-Bold", include_bytes!("../assets/fonts/LiberationSans-Bold.ttf")),
    ("LiberationSans-Regular", include_bytes!("../assets/fonts/LiberationSans-Regular.ttf")),
];

/// One sensor reading: a number (or text) with its unit and label.
#[derive(Clone, Default)]
pub struct Reading { pub value: Option<f64>, pub unit: String, pub label: String, pub text: Option<String> }
pub type Readings = HashMap<String, Reading>;

#[derive(Clone)]
pub struct Theme {
    pub root: PathBuf,
    pub w: u32,
    pub h: u32,
    pub(crate) palette: HashMap<String, String>,
    font: String,
    bg: Option<String>,
    pub widgets: Vec<Value>,
}

impl Theme {
    pub fn load(file: &std::path::Path) -> Result<Theme, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        Theme::from_value(file.parent().unwrap_or(std::path::Path::new(".")), &v).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// A theme from its JSON document (the editor draws the widgets it is changing before they are saved).
    pub fn from_value(root: &std::path::Path, v: &Value) -> Result<Theme, String> {
        let num = |p: &str| v.pointer(p).and_then(Value::as_u64).map(|n| n as u32);
        let palette = v["palette"].as_object().map(|m| m.iter().filter_map(|(k, c)| Some((k.clone(), c.as_str()?.to_string()))).collect()).unwrap_or_default();
        Ok(Theme {
            root: root.to_path_buf(),
            w: num("/display/width").ok_or("display.width missing")?,
            h: num("/display/height").ok_or("display.height missing")?,
            palette,
            font: v["font"].as_str().unwrap_or("builtin:Barlow-Medium").to_string(),
            bg: v.pointer("/background/color").and_then(Value::as_str).map(String::from),
            widgets: crate::modules::expand(v),
        })
    }

    /// "@name" (palette), "#rgb", "#rrggbb", "#rrggbbaa"; unknown palette names are magenta, as in Python.
    pub fn color(&self, s: &str) -> Rgba {
        let s = match s.strip_prefix('@') { Some(n) => self.palette.get(n).map(String::as_str).unwrap_or("#ff00ff"), None => s };
        parse_hex(s).unwrap_or([255, 0, 255, 255])
    }
}

pub(crate) fn parse_hex(s: &str) -> Option<Rgba> {
    let h = s.strip_prefix('#')?;
    let b = |i: usize, n: usize| u8::from_str_radix(h.get(i..i + n)?, 16).ok();
    match h.len() {
        3 => Some([b(0, 1)? * 17, b(1, 1)? * 17, b(2, 1)? * 17, 255]),
        6 => Some([b(0, 2)?, b(2, 2)?, b(4, 2)?, 255]),
        8 => Some([b(0, 2)?, b(2, 2)?, b(4, 2)?, b(6, 2)?]),
        _ => None,
    }
}

pub(crate) fn int(w: &Value, k: &str, d: i64) -> i64 { w.get(k).and_then(Value::as_f64).map(|f| f as i64).unwrap_or(d) }
pub(crate) fn text<'a>(w: &'a Value, k: &str) -> Option<&'a str> { w.get(k).and_then(Value::as_str) }

pub(crate) fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = r * 0.552_284_75; // circle by four cubic curves
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    p.close();
    p.finish()
}

pub(crate) fn skia(c: Rgba) -> Color { Color::from_rgba8(c[0], c[1], c[2], c[3]) }
pub(crate) fn num(w: &Value, k: &str, d: f64) -> f64 { w.get(k).and_then(Value::as_f64).unwrap_or(d) }

pub(crate) fn lerp(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// Position of `value` between `lo` and `hi` (0..1), as the Python `_fraction`.
pub(crate) fn fraction(value: Option<f64>, lo: f64, hi: f64, scale: &str) -> f64 {
    let Some(v) = value else { return 0.0 };
    if hi == lo { return 0.0; }
    let linear = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
    match scale {
        "sqrt" => linear.sqrt(),
        "log" => { let span = (hi - lo).abs(); (linear * span).ln_1p() / span.ln_1p() }
        _ => linear,
    }
}

pub(crate) fn fill_rr(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, shader: Shader) {
    if let Some(path) = rounded_rect(x, y, w, h, r) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.shader = shader;
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

pub struct Renderer { pub theme: Theme, fonts: HashMap<String, FontRef<'static>>, images: HashMap<PathBuf, Option<Pixmap>> }

impl Renderer {
    pub fn new(theme: Theme) -> Renderer {
        let fonts = FONTS.iter().filter_map(|(n, d)| Some((n.to_string(), FontRef::try_from_slice(d).ok()?))).collect();
        Renderer { theme, fonts, images: HashMap::new() }
    }

    pub(crate) fn font(&self, wanted: &str) -> &FontRef<'static> {
        let name = if wanted.is_empty() { &self.theme.font } else { wanted };
        let name = name.strip_prefix("builtin:").unwrap_or(name);
        self.fonts.get(name).or_else(|| self.fonts.get("Barlow-Medium")).expect("builtin fonts")
    }

    /// The frame as RGB888 (w*h*3), the background being opaque.
    pub fn render(&mut self, readings: &Readings, history: &History, now: &LocalTime) -> Vec<u8> {
        let (w, h) = (self.theme.w, self.theme.h);
        let mut pm = Pixmap::new(w, h).expect("size");
        let bg = self.theme.bg.clone().map(|c| self.theme.color(&c)).unwrap_or([0, 0, 0, 255]);
        pm.fill(skia(bg));
        let widgets = self.theme.widgets.clone();
        for wd in &widgets {
            if !visible(wd, readings, history) { continue; }
            match text(wd, "type").unwrap_or("") {
                "rect" => self.rect(&mut pm, wd),
                "image" => self.image(&mut pm, wd),
                "text" => { let s = text(wd, "text").unwrap_or("Label").to_string(); let s = if wd["uppercase"].as_bool() == Some(true) { s.to_uppercase() } else { s }; self.text(&mut pm, wd, &s, None) }
                "metric" => self.metric(&mut pm, wd, readings),
                "clock" => { let s = now.strftime(text(wd, "format").unwrap_or("%H:%M")); let s = if wd["uppercase"].as_bool() == Some(true) { s.to_uppercase() } else { s }; self.text(&mut pm, wd, &s, Some(true)) }
                "bar" => self.bar(&mut pm, wd, readings),
                "gauge" => self.gauge(&mut pm, wd, readings),
                "graph" => self.graph(&mut pm, wd, history),
                "icon" => self.icon(&mut pm, wd),
                "analog" => self.analog(&mut pm, wd, now),
                "list" => self.list(&mut pm, wd, readings),
                _ => {} // other module kinds: not ported (custom themes only)
            }
        }
        pm.data().chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect()
    }

    /// A number or text from a sensor, in the threshold's colour when a rule applies.
    fn metric(&self, pm: &mut Pixmap, wd: &Value, readings: &Readings) {
        let r = readings.get(text(wd, "sensor").unwrap_or("cpu.load"));
        let fmt = text(wd, "format").unwrap_or("{value:.0f}{unit}");
        let s = match r {
            Some(r) if r.text.is_some() => format_str(fmt, r.text.as_deref().unwrap_or("")),
            Some(Reading { value: Some(v), unit, label, .. }) => format_value(fmt, *v, unit, label),
            _ => text(wd, "fallback").unwrap_or("--").to_string(),
        };
        let rule = r.and_then(|r| r.value).and_then(|v| self.rule_color(wd, v));
        match rule {
            Some(c) => { let mut w2 = wd.clone(); w2["color"] = Value::String(hex(c)); self.text(pm, &w2, &s, Some(true)) }
            None => self.text(pm, wd, &s, Some(true)),
        }
    }

    /// The colour of the highest threshold in `color_rules` that `value` is above.
    pub(crate) fn rule_color(&self, wd: &Value, value: f64) -> Option<Rgba> {
        let mut rules: Vec<(f64, &str)> = wd.get("color_rules").and_then(Value::as_array).map(|a| a.iter().filter_map(|r| Some((r.get("above")?.as_f64()?, r.get("color")?.as_str()?))).collect()).unwrap_or_default();
        rules.sort_by(|a, b| a.0.total_cmp(&b.0));
        rules.iter().rev().find(|(above, _)| value > *above).map(|(_, c)| self.theme.color(c))
    }

    /// A line graph of the sensor's history (shortcuts: no `direction: down`, no range glide, no end dot).
    fn graph(&self, pm: &mut Pixmap, wd: &Value, history: &History) {
        let (x, y, w, h) = (int(wd, "x", 0), int(wd, "y", 0), int(wd, "w", 100).max(1) as u32, int(wd, "h", 40).max(1) as u32);
        let slots = (int(wd, "history", 120).max(2) as usize).min(600);
        let all = history.get(text(wd, "sensor").unwrap_or("")).map(Vec::as_slice).unwrap_or(&[]);
        let values = &all[all.len().saturating_sub(slots)..];
        let finite = || values.iter().copied().filter(|v| v.is_finite());
        let (mut lo, mut hi) = match (wd.get("min").and_then(Value::as_f64), wd.get("max").and_then(Value::as_f64)) {
            (Some(a), Some(b)) => (a, b),
            (a, b) => {
                let (mn, mx) = (finite().fold(f64::MAX, f64::min), finite().fold(f64::MIN, f64::max));
                if mn > mx { (0.0, 1.0) } else { let room = (mx - mn) * 0.1; (a.unwrap_or(mn - room), b.unwrap_or(mx + room)) }
            }
        };
        if hi <= lo { hi = lo + 1.0; } else if !lo.is_finite() { lo = 0.0; }
        let scale = text(wd, "scale").unwrap_or("linear").to_string();
        let color = self.theme.color(text(wd, "color").unwrap_or("#22d3ee"));
        let g = widgets::Graph {
            w, h, slots, color,
            background: text(wd, "background").map(|c| self.theme.color(c)).filter(|c| c[3] > 0),
            grid: int(wd, "grid", 0).max(0) as u32,
            grid_color: Some(self.theme.color(text(wd, "grid_color").unwrap_or("#ffffff0c"))),
            line_width: num(wd, "line_width", 2.0) as f32,
            smooth: wd.get("smooth").and_then(Value::as_bool).unwrap_or(true),
            fill: wd.get("fill").and_then(Value::as_bool).unwrap_or(false),
            fade: wd.get("fill_fade").and_then(Value::as_bool).unwrap_or(false),
            fill_alpha: num(wd, "fill_alpha", 0.0) as f32,
            inset: wd.get("inset").and_then(Value::as_bool).unwrap_or(true),
        };
        let layer = widgets::graph_layer(&g, values, |v| fraction(Some(v), lo, hi, &scale));
        let opacity = (num(wd, "opacity", 1.0) as f32).clamp(0.0, 1.0);
        let glow = num(wd, "glow", 0.0) as f32;
        if glow > 0.0 && !values.is_empty() {
            let radius = num(wd, "glow_radius", 8.0) as f32;
            let (halo, pad) = widgets::glow(&layer, radius.max(0.5), (1.0 + glow * 2.5) * glow);
            pm.draw_pixmap(x as i32 - pad, y as i32 - pad, halo.as_ref(), &PixmapPaint { opacity, ..PixmapPaint::default() }, Transform::identity(), None);
        }
        pm.draw_pixmap(x as i32, y as i32, layer.as_ref(), &PixmapPaint { opacity, ..PixmapPaint::default() }, Transform::identity(), None);
    }

    /// A clock face with hands (shortcuts: the second hand jumps, no `hand: sweep`, no `timezone`, no glow or shadow).
    fn analog(&self, pm: &mut Pixmap, wd: &Value, now: &LocalTime) {
        let opt = |k: &str| text(wd, k).filter(|c| !c.is_empty()).map(|c| self.theme.color(c));
        let (hour, minute, second) = now.hms();
        let seconds = wd.get("seconds").and_then(Value::as_bool).unwrap_or(false);
        let face = widgets::Analog {
            w: int(wd, "w", 200).max(8) as u32, h: int(wd, "h", 200).max(8) as u32,
            hour: hour % 12, minute, second: seconds.then_some(second),
            face: opt("face"), marks: opt("marks"),
            color: self.theme.color(text(wd, "color").unwrap_or("#ffffff")),
            accent: self.theme.color(text(wd, "color2").unwrap_or("#ff3b30")),
        };
        let layer = widgets::analog(&face);
        let opacity = (num(wd, "opacity", 1.0) as f32).clamp(0.0, 1.0);
        pm.draw_pixmap(int(wd, "x", 0) as i32, int(wd, "y", 0) as i32, layer.as_ref(), &PixmapPaint { opacity, ..PixmapPaint::default() }, Transform::identity(), None);
    }

    /// One of the library icons (unknown names draw nothing: the Python cloud fallback is not ported).
    fn icon(&self, pm: &mut Pixmap, wd: &Value) {
        let color = self.theme.color(text(wd, "color").unwrap_or("#ffffff"));
        let Some(icon) = widgets::draw_icon(text(wd, "icon").unwrap_or(""), int(wd, "size", 18).max(1) as u32, color, num(wd, "stroke", 2.0) as f32) else { return };
        pm.draw_pixmap(int(wd, "x", 0) as i32, int(wd, "y", 0) as i32, icon.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }

    /// A bar's or ring's colours for `value`: a threshold's colour (plain) or its own (`color` to `color2`).
    /// (shortcut: no easing between thresholds, the Python one fades; add when it matters.)
    fn paint_of(&self, wd: &Value, value: Option<f64>) -> (Rgba, Option<Rgba>) {
        if let Some(c) = value.and_then(|v| self.rule_color(wd, v)) { return (c, None); }
        (self.theme.color(text(wd, "color").unwrap_or("#22d3ee")), text(wd, "color2").map(|c| self.theme.color(c)))
    }

    fn bar(&self, pm: &mut Pixmap, wd: &Value, readings: &Readings) {
        let value = readings.get(text(wd, "sensor").unwrap_or("")).and_then(|r| r.value);
        let (lo, hi) = (num(wd, "min", 0.0), num(wd, "max", 100.0));
        let frac = fraction(value, lo, hi, text(wd, "scale").unwrap_or("linear")) as f32;
        let (a, b) = self.paint_of(wd, value);
        self.bar_paint(pm, wd, frac, a, b);
        self.bar_mark(pm, wd, readings, lo, hi);
    }

    /// The track and the filled part of a bar (colours `a` to `b`), `frac` of the way.
    pub(crate) fn bar_paint(&self, pm: &mut Pixmap, wd: &Value, frac: f32, a: Rgba, b: Option<Rgba>) {
        let (x, y, w, h) = (int(wd, "x", 0) as f32, int(wd, "y", 0) as f32, int(wd, "w", 100) as f32, int(wd, "h", 12) as f32);
        let dir = text(wd, "direction").unwrap_or("right");
        let horizontal = dir == "right" || dir == "left";
        let radius = (int(wd, "radius", 4) as f32).min(w / 2.0).min(h / 2.0);
        let track = text(wd, "background").map(|c| self.theme.color(c)).filter(|c| c[3] > 0);
        // the part p0..p1 (0 = start, 1 = end) of the bar: (x, y, w, h), never thinner than a pixel
        let span = |p0: f32, p1: f32| -> (f32, f32, f32, f32) {
            match dir {
                "left" => (x + (1.0 - p1) * w, y, ((p1 - p0) * w).max(1.0), h),
                "down" => (x, y + p0 * h, w, ((p1 - p0) * h).max(1.0)),
                "up" => (x, y + (1.0 - p1) * h, w, ((p1 - p0) * h).max(1.0)),
                _ => (x + p0 * w, y, ((p1 - p0) * w).max(1.0), h),
            }
        };
        let n = int(wd, "segments", 0).max(0) as usize;
        if n > 0 {
            let gap = int(wd, "segment_gap", 2) as f32 / if horizontal { w } else { h };
            let cell = (1.0 - gap * (n as f32 - 1.0)) / n as f32;
            let rising = num(wd, "rising", 0.0) as f32;
            for i in 0..n {
                let (bx, mut by, mut bw, mut bh) = span(i as f32 * (cell + gap), i as f32 * (cell + gap) + cell);
                if rising > 0.0 {
                    let share = rising + (1.0 - rising) * i as f32 / (n as f32 - 1.0).max(1.0);
                    if horizontal { let nh = (share * h).max(1.0); by = by + bh - nh; bh = nh; } else { bw = (share * w).max(1.0); }
                }
                let r = radius.min(bw / 2.0).min(bh / 2.0);
                let amount = (frac * n as f32 - i as f32).clamp(0.0, 1.0);
                if amount == 0.0 { if let Some(t) = track { fill_rr(pm, bx, by, bw, bh, r, Shader::SolidColor(skia(t))); } } // a partial segment replaces its track (as Python's layer draw does)
                if amount > 0.0 {
                    let mut c = match b { Some(b) => lerp(a, b, i as f32 / (n as f32 - 1.0).max(1.0)), None => a };
                    c[3] = (c[3] as f32 * amount).round() as u8;
                    fill_rr(pm, bx, by, bw, bh, r, Shader::SolidColor(skia(c)));
                }
            }
        } else {
            if let Some(t) = track { fill_rr(pm, x, y, w, h, radius, Shader::SolidColor(skia(t))); }
            if frac > 0.0 {
                let (bx, by, bw, bh) = span(0.0, frac);
                let r = radius.min(bw / 2.0).min(bh / 2.0);
                let shader = match b {
                    None => Shader::SolidColor(skia(a)),
                    Some(b) => {
                        // the gradient spans the whole track, so a colour always means the same value
                        let (first, last) = if dir == "left" || dir == "up" { (b, a) } else { (a, b) };
                        let (p0, p1) = if horizontal { (Point::from_xy(x, y), Point::from_xy(x + w, y)) } else { (Point::from_xy(x, y), Point::from_xy(x, y + h)) };
                        LinearGradient::new(p0, p1, vec![GradientStop::new(0.0, skia(first)), GradientStop::new(1.0, skia(last))], SpreadMode::Pad, Transform::identity()).unwrap_or(Shader::SolidColor(skia(a)))
                    }
                };
                fill_rr(pm, bx, by, bw, bh, r, shader);
            }
        }
    }

    fn bar_mark(&self, pm: &mut Pixmap, wd: &Value, readings: &Readings, lo: f64, hi: f64) {
        let (x, y, w, h) = (int(wd, "x", 0) as f32, int(wd, "y", 0) as f32, int(wd, "w", 100) as f32, int(wd, "h", 12) as f32);
        let dir = text(wd, "direction").unwrap_or("right");
        let horizontal = dir == "right" || dir == "left";
        if let Some(mark) = text(wd, "mark").and_then(|k| readings.get(k)).and_then(|r| r.value) {
            let (length, across) = if horizontal { (w, h) } else { (h, w) };
            let thick = (int(wd, "mark_width", 2) as f32).clamp(1.0, length);
            let f = fraction(Some(mark), lo, hi, text(wd, "scale").unwrap_or("linear")) as f32;
            let mut along = ((length - thick) * f).floor();
            if dir == "left" || dir == "up" { along = length - thick - along; }
            let reach = (across * 0.22).round();
            let c = self.theme.color(text(wd, "mark_color").unwrap_or("#ffffff"));
            if horizontal { fill_rr(pm, x + along, y - reach, thick, h + 2.0 * reach, 0.0, Shader::SolidColor(skia(c))); }
            else { fill_rr(pm, x - reach, y + along, w + 2.0 * reach, thick, 0.0, Shader::SolidColor(skia(c))); }
        }
    }

    fn gauge(&self, pm: &mut Pixmap, wd: &Value, readings: &Readings) {
        let (x, y, w, h) = (int(wd, "x", 0) as f32, int(wd, "y", 0) as f32, int(wd, "w", 100) as f32, int(wd, "h", 100) as f32);
        let th = (int(wd, "thickness", 12).max(1)) as f32;
        let (start, end) = (num(wd, "start_angle", 135.0) as f32, num(wd, "end_angle", 405.0) as f32);
        let (cx, cy, rx, ry) = (x + w / 2.0, y + h / 2.0, (w - th) / 2.0, (h - th) / 2.0);
        let round = text(wd, "cap").unwrap_or("round") == "round";
        let value = readings.get(text(wd, "sensor").unwrap_or("")).and_then(|r| r.value);
        let frac = fraction(value, num(wd, "min", 0.0), num(wd, "max", 100.0), text(wd, "scale").unwrap_or("linear")) as f32;
        let (a, b) = self.paint_of(wd, value);
        let at = |deg: f32| { let r = deg.to_radians(); (cx + rx * r.cos(), cy + ry * r.sin()) };
        let arc = |pm: &mut Pixmap, a0: f32, a1: f32, c: Rgba, cap: bool| {
            let steps = ((a1 - a0).abs().ceil() as usize).max(1);
            let mut pb = PathBuilder::new();
            for i in 0..=steps { let (px, py) = at(a0 + (a1 - a0) * i as f32 / steps as f32); if i == 0 { pb.move_to(px, py) } else { pb.line_to(px, py) } }
            if let Some(p) = pb.finish() {
                let mut paint = Paint::default(); paint.anti_alias = true; paint.set_color(skia(c));
                pm.stroke_path(&p, &paint, &Stroke { width: th, line_cap: if cap { LineCap::Round } else { LineCap::Butt }, ..Stroke::default() }, Transform::identity(), None);
            }
        };
        if let Some(t) = text(wd, "background").map(|c| self.theme.color(c)).filter(|c| c[3] > 0) { arc(pm, start, end, t, round); }
        let ticks = int(wd, "ticks", 0).max(0);
        if ticks > 0 {
            let tc = self.theme.color(text(wd, "tick_color").or(text(wd, "background")).or(text(wd, "color")).unwrap_or("#ffffff"));
            for i in 0..=ticks {
                let deg = start + (end - start) * i as f32 / ticks as f32;
                let r = deg.to_radians();
                let (i0, i1) = (th / 2.0 + 2.0, th / 2.0 + 2.0 + th * 0.6);
                let mut pb = PathBuilder::new();
                pb.move_to(cx + (rx - i0) * r.cos(), cy + (ry - i0) * r.sin());
                pb.line_to(cx + (rx - i1) * r.cos(), cy + (ry - i1) * r.sin());
                if let Some(p) = pb.finish() { let mut paint = Paint::default(); paint.anti_alias = true; paint.set_color(skia(tc)); pm.stroke_path(&p, &paint, &Stroke { width: 1.0, ..Stroke::default() }, Transform::identity(), None); }
            }
        }
        if frac > 0.0 {
            let stop = start + (end - start) * frac;
            match b {
                None => arc(pm, start, stop, a, round),
                Some(b) => {
                    // colour along the scale: `start` is a, `end` is b (small wedges, 1.5 degrees each)
                    let steps = (((stop - start).abs() / 1.5).ceil() as usize).max(1);
                    for i in 0..steps {
                        let (s0, s1) = (start + (stop - start) * i as f32 / steps as f32, start + (stop - start) * (i + 1) as f32 / steps as f32);
                        let t = (s0 - start) / (end - start);
                        arc(pm, s0, s1 + (s1 - s0).signum() * 0.4, lerp(a, b, t), false);
                    }
                    if round { arc(pm, start, start, a, true); arc(pm, stop, stop, lerp(a, b, frac), true); }
                }
            }
        }
    }

    fn rect(&self, pm: &mut Pixmap, wd: &Value) {
        let (x, y, w, h) = (int(wd, "x", 0) as f32, int(wd, "y", 0) as f32, int(wd, "w", 100) as f32, int(wd, "h", 50) as f32);
        let r = int(wd, "radius", 0) as f32;
        let color = if wd.get("color").is_some_and(Value::is_null) { None } else { Some(text(wd, "color").unwrap_or("#1f2937")) };
        if let (Some(c), Some(path)) = (color, rounded_rect(x, y, w, h, r)) {
            let a = self.theme.color(c);
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.shader = match text(wd, "color2") {
                Some(c2) => {
                    let b = self.theme.color(c2);
                    let (p0, p1) = if text(wd, "gradient") == Some("horizontal") { (Point::from_xy(x, y), Point::from_xy(x + w, y)) } else { (Point::from_xy(x, y), Point::from_xy(x, y + h)) };
                    LinearGradient::new(p0, p1, vec![GradientStop::new(0.0, skia(a)), GradientStop::new(1.0, skia(b))], SpreadMode::Pad, Transform::identity())
                        .unwrap_or(Shader::SolidColor(skia(a)))
                }
                None => Shader::SolidColor(skia(a)),
            };
            pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
        if let Some(o) = text(wd, "outline") {
            let ow = int(wd, "outline_width", 1) as f32;
            if let Some(path) = rounded_rect(x + ow / 2.0, y + ow / 2.0, w - ow, h - ow, (r - ow / 2.0).max(0.0)) {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(skia(self.theme.color(o)));
                pm.stroke_path(&path, &paint, &Stroke { width: ow, ..Stroke::default() }, Transform::identity(), None);
            }
        }
    }

    fn load_png(&mut self, path: &std::path::Path) -> Option<&Pixmap> {
        self.images.entry(path.to_path_buf()).or_insert_with(|| {
            let mut dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?));
            dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
            let mut rd = dec.read_info().ok()?;
            let mut buf = vec![0; rd.output_buffer_size()?];
            let info = rd.next_frame(&mut buf).ok()?;
            let rgba: Vec<u8> = match info.color_type {
                png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
                png::ColorType::Rgb => buf[..info.buffer_size()].chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
                png::ColorType::GrayscaleAlpha => buf[..info.buffer_size()].chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
                png::ColorType::Grayscale => buf[..info.buffer_size()].iter().flat_map(|&g| [g, g, g, 255]).collect(),
                _ => return None,
            };
            let mut pm = Pixmap::new(info.width, info.height)?;
            for (d, s) in pm.pixels_mut().iter_mut().zip(rgba.chunks_exact(4)) {
                *d = ColorU8::from_rgba(s[0], s[1], s[2], s[3]).premultiply();
            }
            Some(pm)
        }).as_ref()
    }

    fn image(&mut self, pm: &mut Pixmap, wd: &Value) {
        let Some(src) = text(wd, "src").filter(|s| !s.is_empty()) else { return };
        let path = self.theme.root.join(src);
        let (x, y) = (int(wd, "x", 0) as f32, int(wd, "y", 0) as f32);
        let (bw, bh) = (int(wd, "w", 0) as f32, int(wd, "h", 0) as f32);
        let fit = text(wd, "fit").unwrap_or("stretch").to_string();
        let align = text(wd, "align").unwrap_or("center").to_string();
        let Some(img) = self.load_png(&path) else { return };
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let (bw, bh) = if bw > 0.0 && bh > 0.0 { (bw, bh) } else { (iw, ih) };
        let (sx, sy, ox, oy) = match fit.as_str() {
            "contain" | "cover" => {
                let s = if fit == "contain" { (bw / iw).min(bh / ih) } else { (bw / iw).max(bh / ih) };
                let free = bw - iw * s;
                let ox = match align.as_str() { "left" => 0.0, "right" => free, _ => free / 2.0 };
                (s, s, ox, (bh - ih * s) / 2.0)
            }
            _ => (bw / iw, bh / ih, 0.0, 0.0),
        };
        let mut paint = PixmapPaint::default();
        paint.quality = FilterQuality::Bilinear;
        let (img, tf) = (img.clone(), Transform::from_row(sx, 0.0, 0.0, sy, x + ox, y + oy));
        // contain/cover must not spill out of the box: clip to it
        let mut mask = Mask::new(pm.width(), pm.height()).unwrap();
        mask.fill_path(&PathBuilder::from_rect(Rect::from_xywh(x, y, bw, bh).unwrap()), FillRule::Winding, false, Transform::identity());
        pm.draw_pixmap(0, 0, img.as_ref(), &paint, tf, Some(&mask));
    }

    /// PIL anchors "la"/"ma"/"ra": x is the left/middle/right of the advance, y the ascender line.
    /// `max_width` fits the text: `fit: ellipsis` cuts it, else the size shrinks (as the Python `_fit`).
    pub(crate) fn text(&self, pm: &mut Pixmap, wd: &Value, s: &str, tabular_default: Option<bool>) {
        let font = self.font(text(wd, "font").unwrap_or(""));
        let mut size = int(wd, "font_size", 24).clamp(4, 512) as f32;
        let spacing = wd.get("letter_spacing").and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let tabular = wd.get("tabular").and_then(Value::as_bool).unwrap_or(tabular_default.unwrap_or(false));
        let mut s = s.to_string();
        let limit = int(wd, "max_width", 0) as f32;
        if limit > 0.0 && !s.is_empty() && !s.contains('\n') {
            let measured = run(font, size, &s, spacing, tabular, false).1;
            if measured > limit {
                if text(wd, "fit") == Some("ellipsis") {
                    while s.chars().count() > 1 && run(font, size, &format!("{}\u{2026}", s.trim_end()), spacing, tabular, false).1 > limit { s.pop(); }
                    s = format!("{}\u{2026}", s.trim_end());
                } else {
                    size = ((size * limit / measured) as i64).max(6) as f32;
                }
            }
        }
        let sc = font.as_scaled(px_scale(font, size));
        let (pens, total) = run(font, size, &s, spacing, tabular, true);
        let (x, y) = (int(wd, "x", 0) as f32, int(wd, "y", 0) as f32);
        let left = match text(wd, "align").unwrap_or("left") { "center" => x - total / 2.0, "right" => x - total, _ => x };
        let col = self.theme.color(text(wd, "color").unwrap_or("#ffffff"));
        let base = y + sc.ascent();
        for (c, p) in s.chars().zip(pens) {
            let f = face(font, c);
            let g = f.glyph_id(c).with_scale_and_position(px_scale(f, size), ab_glyph::point(left + p, base));
            if let Some(o) = f.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|gx, gy, cov| {
                    let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                    if px < 0 || py < 0 || px >= pm.width() as i32 || py >= pm.height() as i32 { return; }
                    let a = cov * col[3] as f32 / 255.0;
                    let i = (py as u32 * pm.width() + px as u32) as usize * 4;
                    let d = pm.data_mut();
                    for k in 0..3 { d[i + k] = (col[k] as f32 * a + d[i + k] as f32 * (1.0 - a)).round() as u8; }
                    d[i + 3] = (255.0 * a + d[i + 3] as f32 * (1.0 - a)).round() as u8;
                });
            }
        }
    }
}

fn px_scale(f: &FontRef<'static>, size: f32) -> PxScale { PxScale::from(size * f.height_unscaled() / f.units_per_em().unwrap_or(1000.0)) }

/// System fonts for what the bundled ones lack (arrows, symbols), in the order the Python fallback tries them.
fn fallbacks() -> &'static [FontRef<'static>] {
    static F: std::sync::OnceLock<Vec<FontRef<'static>>> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
        ["segoeui.ttf", "seguisym.ttf"].iter().filter_map(|n| {
            let bytes: &'static [u8] = Box::leak(std::fs::read(dir.join(n)).ok()?.into_boxed_slice());
            FontRef::try_from_slice(bytes).ok()
        }).collect()
    })
}

/// The face that draws `c`: the font itself, else the first system font that has it.
fn face<'a>(font: &'a FontRef<'static>, c: char) -> &'a FontRef<'static> {
    if c.is_ascii() || font.glyph_id(c).0 != 0 { return font; }
    fallbacks().iter().find(|f| f.glyph_id(c).0 != 0).unwrap_or(font)
}

/// Pen position of every char and the total advance; kerning only when `kern` and no spacing or tabular digit.
pub(crate) fn run(font: &FontRef<'static>, size: f32, s: &str, spacing: f32, tabular: bool, kern: bool) -> (Vec<f32>, f32) {
    let sc = font.as_scaled(px_scale(font, size));
    let cell = ('0'..='9').map(|d| sc.h_advance(font.glyph_id(d)).round()).fold(0.0, f32::max);
    let mut pens = vec![];
    let (mut pen, mut prev) = (0.0f32, None);
    for c in s.chars() {
        let f = face(font, c);
        let own = std::ptr::eq(f, font);
        let id = f.glyph_id(c);
        let digit = tabular && c.is_ascii_digit();
        if let (Some(p), true) = (prev, kern && own && spacing == 0.0 && !digit) { pen += sc.kern(p, id); }
        let adv = (if own { sc.h_advance(id) } else { f.as_scaled(px_scale(f, size)).h_advance(id) }).round(); // PIL's hinted advances are whole pixels
        pens.push(if digit { pen + (cell - adv) / 2.0 } else { pen });
        pen += (if digit { cell } else { adv }) + spacing;
        prev = own.then_some(id);
    }
    (pens, (pen - spacing).max(0.0))
}

pub(crate) fn hex(c: Rgba) -> String { format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]) }

/// Does this reading condition hold? `key`, `!key`, or `key op value`.
fn holds(cond: &str, readings: &Readings) -> bool {
    let cond = cond.trim();
    if let Some(k) = cond.strip_prefix('!') { return !holds(k, readings); }
    for op in ["==", "!=", ">=", "<=", "=", ">", "<"] {
        if let Some((k, v)) = cond.split_once(op) {
            let Some(r) = readings.get(k.trim()) else { return false };
            let v = v.trim();
            if let (Some(a), Ok(b)) = (r.value, v.parse::<f64>()) {
                return match op { "==" | "=" => a == b, "!=" => a != b, ">=" => a >= b, "<=" => a <= b, ">" => a > b, _ => a < b };
            }
            let a = r.text.clone().or(r.value.map(|x| x.to_string())).unwrap_or_default();
            return match op { "==" | "=" => a == v, "!=" => a != v, _ => false };
        }
    }
    readings.get(cond).is_some_and(|r| r.value.is_some() || r.text.is_some())
}

/// Python's `visible` plus `needs` plus `hide_if_missing`.
fn visible(wd: &Value, readings: &Readings, history: &History) -> bool {
    if wd.get("visible").and_then(Value::as_bool) == Some(false) { return false; }
    if let Some(n) = text(wd, "needs") { if n.split(',').any(|c| !c.trim().is_empty() && !holds(c, readings)) { return false; } }
    if wd.get("hide_if_missing").and_then(Value::as_bool) == Some(true) {
        let sensor = text(wd, "sensor").unwrap_or("");
        if text(wd, "type") == Some("graph") { return history.get(sensor).is_some_and(|h| h.iter().filter(|v| v.is_finite()).count() >= 2); }
        return readings.get(sensor).is_some_and(|r| r.value.is_some() || r.text.is_some());
    }
    true
}

/// A text reading in a format: every `{value...}` field is the text.
pub fn format_str(fmt: &str, t: &str) -> String {
    let mut out = String::new();
    let mut rest = fmt;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('}') else { break };
        if rest[i + 1..i + j].starts_with("value") { out.push_str(t); }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

pub fn human_duration(s: f64) -> String {
    let s = s.max(0.0) as u64;
    let (d, h, m) = (s / 86400, s % 86400 / 3600, s % 3600 / 60);
    if d > 0 { format!("{d}d {h}h") } else if h > 0 { format!("{h}h {m}m") } else { format!("{m}m") }
}

/// `{value:.Nf}`, `{value}`, `{unit}`, `{label}` â€” what the shipped themes use.
pub fn human_bytes(mut v: f64) -> String {
    for u in ["B", "KB", "MB", "GB"] {
        if v.abs() < 1000.0 { return if u == "B" { format!("{v:.0} {u}") } else { format!("{v:.1} {u}") }; }
        v /= 1000.0;
    }
    format!("{v:.1} TB")
}

pub fn format_value(fmt: &str, v: f64, unit: &str, label: &str) -> String {
    let mut out = String::new();
    let mut rest = fmt;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('}') else { break };
        let field = &rest[i + 1..i + j];
        let (name, spec) = field.split_once(':').unwrap_or((field, ""));
        match name {
            "unit" => out.push_str(unit),
            "label" => out.push_str(label),
            "value" => out.push_str(&match spec.strip_prefix('.').and_then(|s| s.strip_suffix('f')).and_then(|n| n.parse::<usize>().ok()) {
                Some(n) => format!("{v:.n$}"),
                None if spec == "d" => format!("{}", v.round() as i64),
                // data rate (bytes/s): whole KB/s below 1 MB/s, else MB/s with a decimal; `rate_unit` is its unit
                None if spec == "rate" || spec == "rate_unit" => {
                    let kb = v / 1024.0;
                    let (num, u) = if kb < 1024.0 { (format!("{kb:.0}"), "KB/s") } else { (format!("{:.1}", kb / 1024.0), "MB/s") };
                    if spec == "rate" { num } else { u.to_string() }
                }
                None if spec == "bytes" => human_bytes(v),
                None if spec == "gb" => format!("{v:.1}"),
                None if spec == "duration" => human_duration(v),
                None => if v.fract() == 0.0 { format!("{v:.1}") } else { format!("{v}") },
            }),
            _ => {}
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

// ---- local time (Win32) and a small strftime ----
#[repr(C)] #[derive(Default, Clone, Copy)]
struct SystemTime { year: u16, month: u16, dow: u16, day: u16, hour: u16, min: u16, sec: u16, ms: u16 }
#[link(name = "kernel32")]
unsafe extern "system" { fn GetLocalTime(t: *mut SystemTime); }

#[derive(Clone, Copy)]
pub struct LocalTime(SystemTime);
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

impl LocalTime {
    pub fn now() -> LocalTime { let mut t = SystemTime::default(); unsafe { GetLocalTime(&mut t) }; LocalTime(t) }
    pub fn from_parts(year: u16, month: u16, day: u16, dow: u16, hour: u16, min: u16, sec: u16) -> LocalTime { LocalTime(SystemTime { year, month, dow, day, hour, min, sec, ms: 0 }) }
    pub fn hms(&self) -> (u32, u32, u32) { (self.0.hour as u32, self.0.min as u32, self.0.sec as u32) }
    pub fn strftime(&self, f: &str) -> String {
        let t = &self.0;
        let mut out = String::new();
        let mut it = f.chars();
        while let Some(c) = it.next() {
            if c != '%' { out.push(c); continue; }
            match it.next() {
                Some('H') => out += &format!("{:02}", t.hour),
                Some('M') => out += &format!("{:02}", t.min),
                Some('S') => out += &format!("{:02}", t.sec),
                Some('I') => out += &format!("{:02}", if t.hour % 12 == 0 { 12 } else { t.hour % 12 }),
                Some('p') => out += if t.hour < 12 { "AM" } else { "PM" },
                Some('d') => out += &format!("{:02}", t.day),
                Some('m') => out += &format!("{:02}", t.month),
                Some('Y') => out += &format!("{}", t.year),
                Some('y') => out += &format!("{:02}", t.year % 100),
                Some('A') => out += DAYS[t.dow as usize % 7],
                Some('a') => out += &DAYS[t.dow as usize % 7][..3],
                Some('B') => out += MONTHS[(t.month as usize + 11) % 12],
                Some('b') => out += &MONTHS[(t.month as usize + 11) % 12][..3],
                Some('%') => out.push('%'),
                Some(o) => { out.push('%'); out.push(o) }
                None => out.push('%'),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn colors() { assert_eq!(parse_hex("#3aa8ff"), Some([0x3a, 0xa8, 0xff, 255])); assert_eq!(parse_hex("#fff"), Some([255; 4])); assert_eq!(parse_hex("#00000080"), Some([0, 0, 0, 128])); }
    #[test] fn formats() {
        assert_eq!(format_value("{value:.0f}{unit}", 41.6, "Â°C", ""), "42Â°C");
        assert_eq!(format_value("{value:.1f} {label}", 3.14159, "", "GB"), "3.1 GB");
        // same texts as formatting.py rate_parts: 86034 B/s -> 84 KB/s, 3 MiB/s -> 3.0 MB/s
        assert_eq!(format_value("{value:rate} {value:rate_unit}", 86034.147, "", ""), "84 KB/s");
        assert_eq!(format_value("{value:rate} {value:rate_unit}", 3.0 * 1048576.0, "", ""), "3.0 MB/s");
        assert_eq!(format_value("{value:bytes}", 1234.0, "", ""), "1.2 KB");
    }
    #[test] fn clock() { assert_eq!(LocalTime::from_parts(2026, 12, 13, 0, 9, 5, 0).strftime("%A %d %B %H:%M"), "Sunday 13 December 09:05"); }
}
