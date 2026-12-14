//! Expands `module` widgets into plain widgets (port of libre_panel/theme/modules.py).
//! Only the seven kinds the official themes use (temps, cores, system, drives, network,
//! battery, power). Any other kind draws nothing. Fans are not drawn by `temps`.
use serde_json::{Value, json};
use std::collections::HashMap;

const CAP_TOP: f64 = 0.30;
const CAP: f64 = 0.70;
const ROLES: [(&str, &str); 16] = [
    ("bg", "#0A1119"), ("bg2", "#060A0F"), ("surface", "#14202E"), ("line", "#1F3147"),
    ("track", "#162332"), ("text", "#EEF6FF"), ("text2", "#B8CAE0"), ("text3", "#8CA0B8"),
    ("accent", "#13E5D7"), ("cpu", "#13E5D7"), ("gpu", "#A3AEFF"), ("mem", "#E0A8FF"),
    ("disk", "#8FD3FF"), ("net", "#7EE8A6"), ("warn", "#FFCB6B"), ("crit", "#FF7A85"),
];

/// Python's `round()`: halves go to the even neighbour.
pub fn pyround(x: f64) -> f64 {
    if (x - x.trunc()).abs() == 0.5 { 2.0 * (x / 2.0).round() } else { x.round() }
}
fn clamp(v: f64, lo: f64, hi: f64) -> f64 { lo.max(hi.min(v)) }

fn rgba(s: &str) -> Option<[u8; 4]> {
    let h = s.strip_prefix('#')?;
    let d: Vec<u8> = h.chars().map(|c| c.to_digit(16).map(|v| v as u8)).collect::<Option<_>>()?;
    match d.len() {
        3 => Some([d[0] * 17, d[1] * 17, d[2] * 17, 255]),
        6 => Some([d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5], 255]),
        8 => Some([d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5], d[6] * 16 + d[7]]),
        _ => None,
    }
}
fn hexnorm(s: &str) -> Option<String> {
    let c = rgba(s)?;
    let mut o = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
    if c[3] < 255 { o += &format!("{:02X}", c[3]); }
    Some(o)
}
fn faded(color: &str, share: f64) -> String {
    let c = rgba(color).unwrap_or([0, 0, 0, 255]);
    format!("#{:02X}{:02X}{:02X}{:02X}", c[0], c[1], c[2], pyround(c[3] as f64 * share) as u8)
}
fn mix(a: &str, b: &str, amount: f64) -> String {
    let (a, b) = (rgba(a).unwrap_or([0; 4]), rgba(b).unwrap_or([0; 4]));
    let ch = |i: usize| pyround(a[i] as f64 + (b[i] as f64 - a[i] as f64) * amount).clamp(0.0, 255.0) as u8;
    format!("#{:02X}{:02X}{:02X}", ch(0), ch(1), ch(2))
}

fn colors_of(palette: &Value) -> HashMap<String, String> {
    ROLES.iter().map(|(role, d)| {
        let v = palette.get(*role).and_then(Value::as_str).and_then(hexnorm);
        (role.to_string(), v.unwrap_or_else(|| d.to_string()))
    }).collect()
}

/// Does the format show a number that should glide (regex of the Python `counts`)?
fn counts(fmt: &str) -> bool {
    let mut rest = fmt;
    while let Some(i) = rest.find("{value:") {
        let tail = &rest[i + 7..];
        let Some(end) = tail.find(['{', '}']) else { return false };
        if tail.as_bytes()[end] == b'}' {
            let spec = &tail[..end];
            if matches!(spec, "bytes" | "rate" | "rate_unit" | "gb") { return true; }
            let mut it = spec.chars().rev();
            if let Some(last) = it.next() {
                let body: String = it.collect();
                if "bcdeEfFgGnoxX%".contains(last) && !body.chars().any(|c| c.is_ascii_alphabetic()) { return true; }
            }
        }
        rest = &tail[end.min(tail.len())..];
    }
    false
}

struct Style {
    card: String, radius: f64, glow: f64, backdrop: String, display_font: String, text_font: String,
    card_opacity: f64, frame_u: f64,
}
impl Style {
    fn from(theme: &Value, frame_u: f64) -> Style {
        let s = theme.get("style");
        let st = |k: &str, d: &str| s.and_then(|s| s.get(k)).and_then(Value::as_str).unwrap_or(d).to_string();
        let nm = |k: &str, d: f64| s.and_then(|s| s.get(k)).and_then(Value::as_f64).unwrap_or(d);
        Style {
            card: st("card", "glass"), radius: nm("radius", 18.0), glow: nm("glow", 0.6),
            backdrop: st("backdrop", "gradient"), display_font: st("display_font", "builtin:Barlow-SemiBold"),
            text_font: st("text_font", "builtin:Barlow-Medium"), card_opacity: nm("card_opacity", 1.0), frame_u,
        }
    }
}

struct Grid { left: f64, top: f64, cw: f64, ch: f64, gap: f64, columns: i64, rows: i64 }
impl Grid {
    fn make(w: f64, h: f64, g: Option<&Value>) -> Grid {
        let gi = |k: &str| g.and_then(|g| g.get(k)).and_then(Value::as_f64).unwrap_or(0.0);
        let short = w.min(h);
        let margin = if gi("margin") != 0.0 { gi("margin") } else { clamp(pyround(short * 0.05), 4.0, 28.0) };
        let gap = if gi("gap") != 0.0 { gi("gap") } else { clamp(pyround(short * 0.035), 3.0, 20.0) };
        let (uw, uh) = ((w - 2.0 * margin).max(1.0), (h - 2.0 * margin).max(1.0));
        let target = clamp(short / 2.0, 64.0, 240.0);
        let fitting = |mut cells: i64, fit: i64| {
            while cells > fit.max(48) && cells % 2 == 0 { cells /= 2; }
            cells.min(fit)
        };
        let cols = if gi("columns") != 0.0 { gi("columns") as i64 } else { (pyround(uw / target) as i64).max(1) };
        let rows = if gi("rows") != 0.0 { gi("rows") as i64 } else { (pyround(uh / target) as i64).max(1) };
        let columns = fitting(cols, (((uw + gap) / (4.0 + gap)).floor() as i64).max(1));
        let rows = fitting(rows, (((uh + gap) / (4.0 + gap)).floor() as i64).max(1));
        Grid {
            left: margin, top: margin, gap, columns, rows,
            cw: ((uw - (columns - 1) as f64 * gap) / columns as f64).max(1.0),
            ch: ((uh - (rows - 1) as f64 * gap) / rows as f64).max(1.0),
        }
    }
    fn box_(&self, col: i64, row: i64, cols: i64, rows: i64) -> [f64; 4] {
        let x0 = self.left + col as f64 * (self.cw + self.gap);
        let x1 = x0 + cols as f64 * self.cw + (cols - 1) as f64 * self.gap;
        let y0 = self.top + row as f64 * (self.ch + self.gap);
        let y1 = y0 + rows as f64 * self.ch + (rows - 1) as f64 * self.gap;
        let (a, b, c, d) = (pyround(x0), pyround(y0), pyround(x1), pyround(y1));
        [a, b, c - a, d - b]
    }
}

/// What Python's `normalize_widget` does to the numbers a part carries.
fn normalize(m: &mut serde_json::Map<String, Value>) {
    const INTS: [&str; 13] = ["x", "y", "w", "h", "font_size", "size", "radius", "glow_radius",
        "letter_spacing", "max_width", "history", "line_width", "outline_width"];
    for k in INTS {
        if let Some(f) = m.get(k).and_then(Value::as_f64) { m.insert(k.into(), json!(pyround(f))); }
    }
    if let Some(f) = m.get("glow").and_then(Value::as_f64) { m.insert("glow".into(), json!(pyround(f * 100.0) / 100.0)); }
    if let Some(f) = m.get("stroke").and_then(Value::as_f64) { m.insert("stroke".into(), json!(pyround(f * 10.0) / 10.0)); }
}

struct B<'a> {
    module: &'a Value, mid: String, colors: &'a HashMap<String, String>, style: &'a Style,
    tint: Option<String>, x: f64, y: f64, w: f64, h: f64, cols: i64, rows: i64,
    u: f64, card_on: bool, pad: f64, ix: f64, iy: f64, iw: f64, ih: f64, ts: f64, out: Vec<Value>,
}

impl<'a> B<'a> {
    fn new(module: &'a Value, mid: String, bx: [f64; 4], colors: &'a HashMap<String, String>, style: &'a Style, kind: &str) -> B<'a> {
        let [x, y, w, h] = bx;
        let u = w.min(h);
        let card = module.get("card").and_then(Value::as_str).unwrap_or("auto");
        let cardless = ["clock", "text", "analog", "image"].contains(&kind);
        let card_on = (card == "on" || (card == "auto" && !cardless)) && style.card != "none";
        let (pf, lo, hi) = if card_on { (0.1, 6.0, 26.0) } else { (0.04, 0.0, 65536.0) };
        let pad = pyround(clamp(u * pf, lo, hi));
        B {
            module, mid, colors, style, tint: module.get("color").and_then(Value::as_str).map(String::from),
            x, y, w, h, cols: module["cols"].as_i64().unwrap_or(1), rows: module["rows"].as_i64().unwrap_or(1), u, card_on, pad,
            ix: x + pad, iy: y + pad, iw: w - 2.0 * pad, ih: h - 2.0 * pad,
            ts: pyround(clamp(u * 0.075, 9.0, 22.0)), out: vec![],
        }
    }
    fn c(&self, role: &str) -> String { self.colors.get(role).cloned().unwrap_or_default() }
    fn tint(&self, role: &str) -> String { self.tint.clone().unwrap_or_else(|| self.c(role)) }
    fn aspect(&self) -> f64 { self.iw / self.ih.max(1.0) }
    fn large(&self) -> bool { self.cols >= 2 && self.rows >= 2 }
    fn mstr(&self, k: &str) -> String { self.module.get(k).and_then(Value::as_str).unwrap_or("").to_string() }
    fn font(&self, which: &str) -> String {
        if which == "text_font" { self.style.text_font.clone() } else { self.style.display_font.clone() }
    }

    fn add(&mut self, kind: &str, name: &str, mut f: Value) {
        let m = f.as_object_mut().expect("widget fields");
        m.insert("type".into(), json!(kind));
        m.insert("id".into(), json!(format!("{}/{}", self.mid, name)));
        m.insert("_module".into(), json!(self.mid));
        normalize(m);
        self.out.push(f);
    }
    fn card(&mut self) {
        if !self.card_on { return; }
        let frame_u = self.u.min(self.style.frame_u);
        let see = self.style.card_opacity;
        let sf = self.c("surface");
        let fill = match self.style.card.as_str() {
            "glass" => Some(faded(&sf, 0.9 * see)), "flat" => Some(faded(&sf, see)), _ => None,
        };
        let outline = matches!(self.style.card.as_str(), "glass" | "outline").then(|| self.c("line"));
        self.add("rect", "card", json!({
            "x": self.x, "y": self.y, "w": self.w, "h": self.h, "color": fill,
            "radius": pyround(self.style.radius * frame_u / 200.0), "outline": outline,
            "outline_width": pyround(frame_u / 160.0).max(1.0),
        }));
    }
    fn tf(&self, size: f64, cap_top: f64) -> (f64, f64) {
        let s = pyround(size).max(6.0);
        (s, pyround(cap_top - CAP_TOP * s))
    }
    #[allow(clippy::too_many_arguments)]
    fn label(&mut self, name: &str, text: &str, x: f64, cap_top: f64, size: f64, color: Option<String>, align: &str, width: Option<f64>) {
        let (fs, y) = self.tf(size, cap_top);
        let mut w = json!({
            "text": text.to_uppercase(), "x": pyround(x), "y": y, "font": self.font("text_font"), "font_size": fs,
            "color": color.unwrap_or_else(|| self.c("text3")), "letter_spacing": pyround(fs * 0.14).max(1.0),
            "align": align, "tabular": false,
        });
        if let Some(wd) = width { w["max_width"] = json!(pyround(wd)); }
        self.add("text", name, w);
    }
    /// `o` may carry: color, align, width, font ("text_font"), tabular, and any metric field.
    fn value(&mut self, name: &str, sensor: &str, fmt: &str, x: f64, cap_top: f64, size: f64, o: Value) {
        let (fs, y) = self.tf(size, cap_top);
        let font = self.font(o.get("font").and_then(Value::as_str).unwrap_or("display_font"));
        let mut w = json!({
            "sensor": sensor, "format": fmt, "x": pyround(x), "y": y, "font": font, "font_size": fs,
            "color": o.get("color").cloned().unwrap_or_else(|| json!(self.c("text"))),
            "align": o.get("align").cloned().unwrap_or(json!("left")),
            "tabular": o.get("tabular").cloned().unwrap_or(json!(true)),
            "smooth": counts(fmt),
        });
        if let Some(wd) = o.get("width").and_then(Value::as_f64) { w["max_width"] = json!(pyround(wd)); }
        for (k, v) in o.as_object().into_iter().flatten() {
            if !["color", "align", "width", "font", "tabular"].contains(&k.as_str()) { w[k] = v.clone(); }
        }
        self.add("metric", name, w);
    }
    #[allow(clippy::too_many_arguments)]
    fn graph(&mut self, name: &str, sensor: &str, x: f64, y: f64, w: f64, h: f64, color: &str, min: f64, max: Option<f64>, scale: &str, fill: bool) {
        let (w, h) = (pyround(w).max(8.0), pyround(h).max(8.0));
        self.add("graph", name, json!({
            "sensor": sensor, "x": x, "y": y, "w": w, "h": h, "min": min, "max": max, "scale": scale,
            "history": 30f64.max(300f64.min((w / 3.0).floor())), "color": color, "fill": fill, "fill_fade": true,
            "smooth": true, "line_width": pyround(self.u / 110.0).max(1.0),
            "glow": pyround(0.35 * self.style.glow * 100.0) / 100.0, "glow_radius": pyround(self.u / 40.0).max(2.0),
        }));
    }
    fn icon(&mut self, name: &str, icon: &str, x: f64, y: f64, size: f64, color: &str) {
        let size = pyround(size).max(8.0);
        self.add("icon", name, json!({
            "icon": icon, "x": x, "y": y, "size": size, "color": color,
            "stroke": pyround(clamp(size / 14.0, 1.5, 3.5) * 10.0) / 10.0,
        }));
    }
    #[allow(clippy::too_many_arguments)]
    fn listing(&mut self, name: &str, items: &str, x: f64, y: f64, w: f64, h: f64, color: &str, style: &str, size: f64, extra: Value) {
        let fs = pyround(if size != 0.0 { size } else { self.ts * 1.3 }).max(7.0);
        let mut l = json!({
            "items": items, "style": style, "x": x, "y": y, "w": pyround(w).max(4.0), "h": pyround(h).max(4.0),
            "font": self.font("display_font"), "label_font": self.font("text_font"), "font_size": fs,
            "color": self.c("text"), "muted": self.c("text3"), "color2": color, "background": self.c("track"),
        });
        for (k, v) in extra.as_object().into_iter().flatten() { l[k] = v.clone(); }
        self.add("list", name, l);
    }
    fn head(&mut self, icon: &str, title: &str, color: &str, room: f64) -> f64 {
        let ts = self.ts;
        self.icon("icon", icon, self.ix, self.iy - ts * 0.1, ts * 1.5, color);
        self.label("title", title, self.ix + ts * 2.1, self.iy + ts * 0.15, ts * 1.05, Some(color.into()), "left", Some(self.iw - ts * 2.1 - room));
        ts * 2.4
    }
    fn heat(&self, warn: f64, crit: f64) -> Value {
        json!([{"above": warn, "color": self.c("warn")}, {"above": crit, "color": self.c("crit")}])
    }
    fn title_or(&self, d: &str) -> String { let t = self.mstr("title"); if t.is_empty() { d.into() } else { t } }
}

// -- the kinds -----------------------------------------------------------------

fn temps(b: &mut B) {
    b.card();
    let color = b.tint("accent");
    let top = b.head("temperature", &b.title_or("Temperatures"), &color, 0.0);
    let mut items = b.mstr("items");
    if items.is_empty() { items = "cpu.temp = CPU\ngpu.temp = GPU\ntemp.*".into(); }
    let (x, y, w, h) = (b.ix, b.iy + top, b.iw, b.ih - top);
    let style = if h > b.ts * 4.5 { "bars" } else { "rows" };
    let rules = b.heat(75.0, 88.0);
    // shortcut: no fans next to or below the temperatures (no fan sensors yet), add with them
    b.listing("temps", &items, x, y, w, h, &color, style, 0.0, json!({
        "min": 20, "max": 100, "color_rules": rules, "format": "{value:.0f}°C", "empty": "No temperature readings",
    }));
}

fn cores(b: &mut B) {
    b.card();
    let color = b.tint("cpu");
    let total = b.module.get("total").and_then(Value::as_bool).unwrap_or(true);
    let threads = b.module.get("threads").and_then(Value::as_bool).unwrap_or(false);
    let (ts, a, pad) = (b.ts, b.aspect(), b.pad);
    let top = b.head("cpu", &b.title_or("CPU cores"), &color, ts * 3.6);
    if total {
        let (x, y, w) = (b.ix + b.iw, b.iy, b.iw * 0.3);
        b.value("value", "cpu.load", "{value:.0f}%", x, y, ts * 1.6, json!({"align": "right", "width": w}));
    }
    let (x, y, w, h) = (b.ix, b.iy + top, b.iw, b.ih - top);
    let shown: Vec<(&str, &str, &str)> = if threads {
        vec![("cores", "cpu.core.*.load", "")]
    } else {
        vec![("cores", "cpu.pcore.*.load", "cpu.pcore.1.load"), ("threads", "cpu.core.*.load", "!cpu.pcore.1.load")]
    };
    let big = b.large() && h > ts * 12.0;
    if total && big {
        let ch = h * 0.6;
        for (name, items, needs) in &shown {
            b.listing(name, items, x, y, w, ch, &color, "columns", ts * 1.1, json!({"needs": needs}));
        }
        let gy = y + ch + pad;
        let gh = b.iy + b.ih - gy;
        b.graph("history", "cpu.load", x, gy, w, gh, &color, 0.0, Some(100.0), "linear", true);
    } else {
        let (style, size) = if a >= 1.45 || big { ("columns", 1.1) } else { ("cells", 1.4) };
        for (name, items, needs) in &shown {
            b.listing(name, items, x, y, w, h, &color, style, ts * size, json!({"needs": needs}));
        }
    }
}

fn drives(b: &mut B) {
    b.card();
    let color = b.tint("disk");
    let ts = b.ts;
    let top = b.head("disk", &b.title_or("Drives"), &color, 0.0);
    let mut items = b.mstr("items");
    if items.is_empty() { items = "disk.*.load".into(); }
    let (x, y, w, mut h) = (b.ix, b.iy + top, b.iw, b.ih - top);
    let rates = b.large() && h > ts * 12.0;
    if rates { h -= ts * 3.4; }
    let rules = b.heat(85.0, 95.0);
    b.listing("drives", &items, x, y, w, h, &color, "bars", 0.0, json!({
        "detail": "free", "detail_format": "{value:.0f} GB free", "format": "{value:.0f}%", "color_rules": rules, "uppercase": false,
    }));
    if rates {
        let cap = b.iy + b.ih - CAP * ts * 1.3;
        let half = w / 2.0;
        for (i, (key, icon, name)) in [("disk.read", "download", "read"), ("disk.write", "upload", "write")].iter().enumerate() {
            let cx = x + i as f64 * half;
            let t3 = b.c("text3");
            b.icon(&format!("{name}-icon"), icon, cx, cap + CAP * ts * 0.65 - ts * 0.7, ts * 1.4, &t3);
            b.value(name, key, "{value:bytes}/s", cx + ts * 1.9, cap, ts * 1.3, json!({"width": half - ts * 2.2, "hide_if_missing": true}));
        }
    }
}

fn network(b: &mut B) {
    let color = b.tint("net");
    let up = mix(&color, &b.c("text"), 0.45);
    b.card();
    let (a, pad) = (b.aspect(), b.pad);
    let stacked = b.large() || a <= 0.72;
    let graph = a >= 1.45 || stacked;
    let column = if !graph || stacked { b.iw } else { (b.iw * 0.45).min(b.ih * 1.6) };
    let lines_h = if graph && stacked { b.ih * 0.45 } else { b.ih };
    let size = (lines_h * 0.26).min(column * 0.16);
    let icon = size * 0.95;
    for (i, (key, name, tone)) in [("net.down", "download", color.clone()), ("net.up", "upload", up.clone())].iter().enumerate() {
        let cap_top = b.iy + lines_h * (0.18 + 0.5 * i as f64);
        b.icon(&format!("{name}-icon"), name, b.ix, cap_top + CAP * size / 2.0 - icon / 2.0, icon, tone);
        b.value(name, key, "{value:bytes}/s", b.ix + icon * 1.35, cap_top, size, json!({"width": column - icon * 1.35}));
    }
    if graph {
        let (gx, gy, gw, gh) = if stacked {
            (b.ix, b.iy + lines_h + pad, b.iw, b.ih - lines_h - pad)
        } else {
            (b.ix + column + pad, b.iy, b.iw - column - pad, b.ih)
        };
        b.graph("down-history", "net.down", gx, gy, gw, gh, &color, 0.0, None, "sqrt", true);
        b.graph("up-history", "net.up", gx, gy, gw, gh, &up, 0.0, None, "sqrt", false);
    }
}

fn system(b: &mut B) {
    b.card();
    let ts = b.ts;
    let mut rows = vec![("cpu.name", "{value}", "CPU", "cpu"), ("gpu.name", "{value}", "GPU", "gpu"), ("sys.uptime", "{value:duration}", "Uptime", "accent")];
    let count = clamp((b.ih / (ts * 3.4)).floor(), 1.0, 4.0) as usize;
    if count == 4 { rows = vec![rows[0], rows[1], ("mem.name", "{value}", "RAM", "mem"), rows[2]]; }
    let row = b.ih / count as f64;
    for (i, (sensor, fmt, name, role)) in rows.iter().take(count).enumerate() {
        let top = b.iy + i as f64 * row + (row - (CAP * ts + ts * 0.7 + CAP * ts * 1.3)) / 2.0;
        let (ix, iw) = (b.ix, b.iw);
        let col = b.c(role);
        b.label(&format!("r{i}-label"), name, ix, top, ts, Some(col), "left", Some(iw));
        let t = b.c("text");
        b.value(&format!("r{i}"), sensor, fmt, ix, top + CAP * ts + ts * 0.7, ts * 1.3, json!({
            "color": t, "width": iw, "font": "text_font", "hide_if_missing": true, "fallback": "", "tabular": false, "fit": "ellipsis",
        }));
    }
}

fn battery_shape(b: &mut B, x: f64, y: f64, w: f64, h: f64, color: &str) {
    let _ = color;
    let line = pyround(h * 0.07).max(2.0);
    let nub = pyround(w * 0.06).max(3.0);
    let body = w - nub - line;
    let t2 = b.c("text2");
    b.add("rect", "battery", json!({
        "x": x, "y": y, "w": body, "h": h, "color": null, "outline": t2, "outline_width": line, "radius": pyround(h * 0.18),
    }));
    b.add("rect", "battery-nub", json!({
        "x": x + body + line * 0.6, "y": y + h * 0.32, "w": nub, "h": h * 0.36, "color": t2, "radius": (nub / 2.0).floor().max(1.0),
    }));
    let inset = line * 2.2;
    let rules = json!([{"above": 20, "color": b.c("warn")}, {"above": 40, "color": color}]);
    let crit = b.c("crit");
    let glow = pyround(0.3 * b.style.glow * 100.0) / 100.0;
    b.add("bar", "charge", json!({
        "x": x + inset, "y": y + inset, "w": body - 2.0 * inset, "h": h - 2.0 * inset, "sensor": "battery.load",
        "min": 0, "max": 100, "color": crit, "color2": null, "background": null, "radius": pyround(h * 0.08),
        "color_rules": rules, "glow": glow, "glow_radius": pyround(h * 0.1).max(2.0),
    }));
}

fn battery_state(b: &mut B, x: f64, cap: f64, width: f64, align: &str) {
    let ts = b.ts;
    let (t2, t3) = (b.c("text2"), b.c("text3"));
    b.value("state", "battery.state", "{value}", x, cap, ts * 1.1, json!({
        "color": t2, "align": align, "width": width, "font": "text_font", "tabular": false, "fallback": "", "hide_if_missing": true,
    }));
    b.value("left", "battery.left", "{value:duration}", x, cap + ts * 2.0, ts * 1.1, json!({
        "color": t3, "align": align, "width": width, "font": "text_font", "hide_if_missing": true,
    }));
}

fn battery(b: &mut B) {
    b.card();
    let start = b.out.len();
    let color = b.tint("net");
    let (a, ts, pad, ih, iw, ix, iy) = (b.aspect(), b.ts, b.pad, b.ih, b.iw, b.ix, b.iy);
    let below = (b.large() || a <= 0.72) && ih > ts * 14.0;
    let beside = !below && a >= 3.4;
    let main_h = if below { ih * 0.55 } else { ih };
    let main_w = if beside { iw * 0.45 } else { iw };
    if (main_w / main_h >= 1.45 && !(below && a <= 0.72)) || beside {
        let bh = (main_h * 0.5).min(main_w * 0.2);
        let bw = bh * 1.9;
        battery_shape(b, ix, iy + (main_h - bh) / 2.0, bw, bh, &color);
        let tx = ix + bw + pad * 1.6;
        let size = (main_h * 0.36).min((main_w - bw - pad * 1.6) * 0.3);
        let cap = iy + (main_h - (CAP * size + ts * 1.0 + CAP * ts * 1.1)) / 2.0;
        b.value("value", "battery.load", "{value:.0f}%", tx, cap, size, json!({"width": ix + main_w - tx}));
        battery_state(b, tx, cap + CAP * size + ts * 1.0, ix + main_w - tx, "left");
    } else {
        let bw = (main_w * 0.62).min(main_h * 0.7);
        let bh = bw / 1.9;
        let size = (main_h * 0.26).min(main_w * 0.3);
        let block = bh + ts * 0.9 + CAP * size + ts * 0.9 + CAP * ts * 1.1;
        let mut y = iy + (main_h - block) / 2.0;
        let cx = ix + main_w / 2.0;
        battery_shape(b, cx - bw / 2.0, y, bw, bh, &color);
        y += bh + ts * 0.9;
        b.value("value", "battery.load", "{value:.0f}%", cx, y, size, json!({"align": "center", "width": main_w}));
        battery_state(b, cx, y + CAP * size + ts * 0.9, main_w, "center");
    }
    if below {
        let gy = iy + main_h + pad;
        let gh = iy + ih - gy;
        b.graph("history", "battery.load", ix, gy, iw, gh, &color, 0.0, Some(100.0), "linear", true);
    } else if beside {
        let gx = ix + main_w + pad;
        b.graph("history", "battery.load", gx, iy + ih * 0.12, ix + iw - gx, ih * 0.76, &color, 0.0, Some(100.0), "linear", true);
    }
    for w in &mut b.out[start..] { w["needs"] = json!("battery.load"); }
    let t = b.c("text3");
    b.label("none", "No battery", ix + iw / 2.0, iy + ih / 2.0 - CAP * ts / 2.0, ts, Some(t), "center", Some(iw));
    if let Some(w) = b.out.last_mut() { w["needs"] = json!("!battery.load"); }
}

type Pair = (&'static str, &'static str, &'static str);

fn pairs(b: &mut B, list: &[Pair], x: f64, y: f64, w: f64, h: f64) {
    let ts = b.ts;
    let count = list.len().min((h / (ts * 1.9)).floor().max(0.0) as usize);
    if count < 1 || w < ts * 5.0 { return; }
    let row = (h / count as f64).min(ts * 3.0);
    let size = (row * 0.55).min(ts * 1.5).min(w * 0.11);
    let top = y + (h - row * count as f64) / 2.0;
    for (i, (sensor, fmt, name)) in list.iter().take(count).enumerate() {
        let base = top + i as f64 * row + (row - CAP * size) / 2.0;
        b.label(&format!("r{i}-label"), name, x, base + CAP * (size - ts) / 2.0, ts, None, "left", Some(w * 0.45));
        b.value(&format!("r{i}"), sensor, fmt, x + w, base, size, json!({"align": "right", "width": w * 0.53, "fallback": "--", "fit": "ellipsis"}));
    }
}

fn number_rows_history(b: &mut B, sensor: &str, fmt: &str, list: &[Pair], color: &str, top: f64, history: bool) {
    let (ts, a, pad, large) = (b.ts, b.aspect(), b.pad, b.large());
    let (x, y, w, h) = (b.ix, b.iy + top, b.iw, b.ih - top);
    let tall = a <= 0.72;
    let wide = a >= 2.0;
    let stacked = (large && !wide) || tall;
    let rows_h = list.len() as f64 * ts * 2.2;
    let number = |b: &mut B, nx: f64, ny: f64, nw: f64, nh: f64| {
        let size = (nh * 0.62).min(nw * 0.3);
        b.value("value", sensor, fmt, nx, ny + (nh - CAP * size) / 2.0, size, json!({"width": nw, "fallback": "--"}));
    };
    let graph = |b: &mut B, gx: f64, gy: f64, gw: f64, gh: f64| {
        b.graph("history", sensor, gx, gy, gw, gh, color, 0.0, None, "linear", true);
        if let Some(w) = b.out.last_mut() { w["needs"] = json!(sensor); }
    };
    if stacked {
        let nh = (h * 0.36).min(b.iw * 0.4);
        number(b, x, y, w, nh);
        let rest_y = y + nh + pad * 0.5;
        let rest = b.iy + b.ih - rest_y;
        let rows = rows_h.min(if !history { rest } else { rest * 0.5 });
        pairs(b, list, x, rest_y, w, rows);
        if history && rest - rows > ts * 3.0 {
            graph(b, x, rest_y + rows + pad * 0.5, w, rest - rows - pad * 0.5);
        }
    } else if wide {
        let big = large || a >= 3.2;
        let nw = w * if big && !list.is_empty() && history { 0.3 } else { 0.42 };
        number(b, x, y, nw, h);
        let rest_x = x + nw + pad;
        let rest_w = b.ix + b.iw - rest_x;
        if !list.is_empty() && history && big {
            let rows_w = rest_w * 0.55;
            pairs(b, list, rest_x, y, rows_w, h);
            graph(b, rest_x + rows_w + pad * 1.5, y, rest_w - rows_w - pad * 1.5, h);
        } else if !list.is_empty() {
            pairs(b, list, rest_x + pad, y, rest_w - pad, h);
        } else if history {
            graph(b, rest_x, y, rest_w, h);
        }
    } else {
        number(b, x, y, w, h);
    }
}

fn power(b: &mut B) {
    b.card();
    let color = b.tint("gpu");
    let top = b.head("power", &b.title_or("Power use"), &color, 0.0);
    let list: [Pair; 4] = [
        ("power.today", "{value:.2f} kWh", "Today"), ("power.today.cost", "{value:.2f} {unit}", "Cost today"),
        ("power.month", "{value:.1f} kWh", "This month"), ("power.month.cost", "{value:.2f} {unit}", "Cost this month"),
    ];
    let (a, large) = (b.aspect(), b.large());
    number_rows_history(b, "power.watts", "{value:.0f} W", &list, &color, top, a >= 3.2 || (large && a >= 2.0));
}

/// The theme's widgets with every `module` replaced by its parts.
pub fn expand(theme: &Value) -> Vec<Value> {
    let widgets: Vec<Value> = theme.get("widgets").and_then(Value::as_array).cloned().unwrap_or_default();
    let grid = theme.get("grid").filter(|g| g.as_object().is_some_and(|o| !o.is_empty()));
    if grid.is_none() && !widgets.iter().any(|w| w["type"] == "module") { return widgets; }
    let d = |k: &str, def: f64| theme.get("display").and_then(|d| d.get(k)).and_then(Value::as_f64).unwrap_or(def);
    let (tw, th) = (d("width", 480.0), d("height", 320.0));
    let g = Grid::make(tw, th, grid);
    let colors = colors_of(theme.get("palette").unwrap_or(&Value::Null));
    let style = Style::from(theme, tw.min(th) / 2.0);
    let mut out = Vec::new();
    if style.backdrop == "gradient" {
        out.push(json!({"type": "rect", "id": "\0backdrop", "x": 0, "y": 0, "w": tw, "h": th, "color": colors["bg"], "color2": colors["bg2"]}));
    }
    for wd in widgets {
        if wd["type"] != "module" { out.push(wd); continue; }
        if wd.get("visible").and_then(Value::as_bool) == Some(false) { continue; }
        let gi = |k: &str, def: i64| wd.get(k).and_then(Value::as_i64).unwrap_or(def);
        let col = gi("col", 0).max(0).min(g.columns - 1);
        let row = gi("row", 0).max(0).min(g.rows - 1);
        let cols = gi("cols", 1).max(1).min(g.columns - col);
        let rows = gi("rows", 1).max(1).min(g.rows - row);
        let mut placed = wd.clone();
        placed["cols"] = json!(cols);
        placed["rows"] = json!(rows);
        let mut color = wd.get("color").and_then(Value::as_str).unwrap_or("").to_string();
        if let Some(name) = color.strip_prefix('@') {
            color = theme.get("palette").and_then(|p| p.get(name)).and_then(Value::as_str).unwrap_or("").to_string();
        }
        placed["color"] = hexnorm(&color).map(Value::from).unwrap_or(Value::Null);
        let kind = wd.get("module").and_then(Value::as_str).unwrap_or("").to_string();
        let mid = wd.get("id").and_then(Value::as_str).unwrap_or("module").to_string();
        let mut b = B::new(&placed, mid, g.box_(col, row, cols, rows), &colors, &style, &kind);
        match kind.as_str() {
            "temps" => temps(&mut b), "cores" => cores(&mut b), "system" => system(&mut b),
            "drives" => drives(&mut b), "network" => network(&mut b), "battery" => battery(&mut b),
            "power" => power(&mut b), _ => {}
        }
        out.append(&mut b.out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(name: &str) -> Value {
        let p = format!("{}/tests/{name}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }
    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
            _ => match (a.as_f64(), b.as_f64()) { (Some(x), Some(y)) => (x - y).abs() < 1e-6, _ => a == b },
        }
    }
    fn check(theme: &str, truth: &str) {
        let mine: Vec<Value> = expand(&load(theme)).into_iter().filter(|w| w.get("_module").is_some()).collect();
        let truth = load(truth);
        let want: Vec<&Value> = truth["widgets"].as_array().unwrap().iter().filter(|w| w.get("_module").is_some()).collect();
        let ids = |v: Vec<&Value>| v.iter().map(|w| w["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let (mi, wi) = (ids(mine.iter().collect()), ids(want.clone()));
        let mut bad = vec![];
        if mi != wi { bad.push(format!("ids differ:\n mine {mi:?}\n want {wi:?}")); }
        let mut omitted = std::collections::BTreeSet::new();
        for m in &mine {
            let Some(t) = want.iter().find(|t| t["id"] == m["id"]) else { continue };
            for (k, v) in m.as_object().unwrap() {
                match t.get(k) {
                    Some(tv) if same(v, tv) => {}
                    Some(tv) => bad.push(format!("{} {k}: mine {v} want {tv}", m["id"])),
                    None if v.is_null() => {}
                    None => bad.push(format!("{} {k}: mine {v} want <absent>", m["id"])),
                }
            }
            for k in t.as_object().unwrap().keys() { if m.get(k).is_none() { omitted.insert(k.clone()); } }
        }
        println!("keys never emitted by some widget: {omitted:?}");
        assert!(bad.is_empty(), "{} differences:\n{}", bad.len(), bad.join("\n"));
    }

    #[test] fn landscape_matches_python() { check("hardware-dashboard.theme.json", "hardware-dashboard.expanded.json"); }
    #[test] fn portrait_matches_python() { check("hardware-dashboard-320x480.theme.json", "hardware-dashboard-320x480.expanded.json"); }
    #[test] fn pyround_is_bankers() { assert_eq!((pyround(0.5), pyround(1.5), pyround(2.5), pyround(-0.5), pyround(2.4)), (0.0, 2.0, 2.0, -0.0, 2.0)); }
    #[test] fn counts_formats() {
        assert!(counts("{value:.0f}%") && counts("{value:bytes}/s") && !counts("{value}") && !counts("{value:duration}"));
    }
}
