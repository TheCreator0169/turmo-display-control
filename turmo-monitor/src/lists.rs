//! The `list` widget: a few readings as rows, bars, columns or cells (port of render/lists.py and
//! the list part of renderer.py). Shortcuts: no `fans` style, no `hide_unused`, no origin
//! de-duplication, `[..]` sets are not in the glob, no glide between values.
use crate::modules::pyround;
use crate::render::*;
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::HashSet;
use tiny_skia::{FillRule, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Shader, Transform};

const MAX_ITEMS: usize = 64;

struct Item { name: String, number: Option<f64>, text: Option<String>, unit: String, detail: Option<(f64, String)> }

struct Row { name: String, detail: String, value: String, frac: f32, rule: Option<Rgba> }

fn pr(x: f32) -> f32 { pyround(x as f64) as f32 }

/// `*` and `?` (the only wildcards the readings' keys need).
fn glob(p: &[char], s: &[char]) -> bool {
    match p.first() {
        None => s.is_empty(),
        Some('*') => (0..=s.len()).any(|i| glob(&p[1..], &s[i..])),
        Some('?') => !s.is_empty() && glob(&p[1..], &s[1..]),
        Some(c) => s.first() == Some(c) && glob(&p[1..], &s[1..]),
    }
}
fn matches(pattern: &str, key: &str) -> bool { glob(&pattern.chars().collect::<Vec<_>>(), &key.chars().collect::<Vec<_>>()) }

/// "cpu.core.2.load" before "cpu.core.10.load".
fn natural(a: &str, b: &str) -> Ordering {
    fn chunks(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = vec![];
        for c in s.chars() {
            let d = c.is_ascii_digit();
            match out.last_mut() { Some((k, t)) if *k == d => t.push(c), _ => out.push((d, c.to_string())) }
        }
        out
    }
    let (x, y) = (chunks(a), chunks(b));
    for (p, q) in x.iter().zip(&y) {
        let o = if p.0 && q.0 { p.1.parse::<u64>().unwrap_or(0).cmp(&q.1.parse::<u64>().unwrap_or(0)) } else { p.1.to_lowercase().cmp(&q.1.to_lowercase()) };
        if o != Ordering::Equal { return o; }
    }
    x.len().cmp(&y.len())
}

struct Entry { pattern: String, name: Option<String>, exclude: bool }

fn parse_items(src: &str) -> Vec<Entry> {
    src.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| {
        let (exclude, l) = match l.strip_prefix('!') { Some(r) => (true, r.trim()), None => (false, l) };
        match l.split_once('=') {
            Some((p, n)) => Entry { pattern: p.trim().to_string(), name: Some(n.trim().to_string()).filter(|n| !n.is_empty()), exclude },
            None => Entry { pattern: l.to_string(), name: None, exclude },
        }
    }).collect()
}

fn pick(wd: &Value, readings: &Readings) -> Vec<Item> {
    let entries = parse_items(text(wd, "items").unwrap_or(""));
    let detail_key = text(wd, "detail").unwrap_or("");
    let excluded: Vec<&str> = entries.iter().filter(|e| e.exclude).map(|e| e.pattern.as_str()).collect();
    let (mut seen, mut out) = (HashSet::new(), vec![]);
    for e in entries.iter().filter(|e| !e.exclude) {
        let mut keys: Vec<&String> = if e.pattern.contains(['*', '?']) { readings.keys().filter(|k| matches(&e.pattern, k)).collect() } else { readings.keys().filter(|k| **k == e.pattern).collect() };
        keys.sort_by(|a, b| natural(a, b));
        for key in keys {
            let r = &readings[key];
            if (r.value.is_none() && r.text.is_none()) || seen.contains(key) || excluded.iter().any(|p| matches(p, key)) { continue; }
            seen.insert(key.clone());
            let head = key.rsplit_once('.').map(|x| x.0).unwrap_or("");
            let name = e.name.clone()
                .or_else(|| readings.get(&format!("{head}.name")).and_then(|n| n.text.clone()))
                .unwrap_or_else(|| if r.label.is_empty() { key.clone() } else { r.label.clone() });
            let detail = if detail_key.is_empty() { None } else { readings.get(&format!("{head}.{detail_key}")).and_then(|d| Some((d.value?, d.unit.clone()))) };
            out.push(Item { name, number: r.value, text: r.text.clone(), unit: r.unit.clone(), detail });
            if out.len() >= MAX_ITEMS { return out; }
        }
    }
    match text(wd, "sort").unwrap_or("none") {
        "high" | "low" => {
            let high = text(wd, "sort") == Some("high");
            out.sort_by(|a, b| match (a.number, b.number) {
                (Some(x), Some(y)) => if high { y.total_cmp(&x) } else { x.total_cmp(&y) },
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                _ => Ordering::Equal,
            });
        }
        "name" => out.sort_by(|a, b| natural(&a.name, &b.name)),
        _ => {}
    }
    out
}

fn auto_format(v: f64, unit: &str) -> String {
    match unit {
        "B/s" => format!("{}/s", human_bytes(v)),
        "B" => human_bytes(v),
        "s" => human_duration(v),
        "GiB" | "GB" => if v.abs() < 100.0 { format!("{v:.1} GB") } else { format!("{v:.0} GB") },
        "%" | "°C" | "°F" | "°" => format!("{v:.0}{unit}"),
        _ => {
            let n = if v.abs() < 10.0 && v.fract() != 0.0 { format!("{v:.1}") } else { format!("{v:.0}") };
            if unit.is_empty() { n } else { format!("{n} {unit}") }
        }
    }
}

/// Drops the leading words every name shares ("CPU Core 1", "CPU Core 2" -> "1", "2").
fn short_names(names: &[String]) -> Vec<String> {
    if names.len() < 2 { return names.to_vec(); }
    let words: Vec<Vec<&str>> = names.iter().map(|n| n.split_whitespace().collect()).collect();
    let mut common = 0;
    while words.iter().all(|w| w.len() > common + 1 && w[common] == words[0][common]) { common += 1; }
    words.iter().map(|w| w[common..].join(" ")).collect()
}

/// (columns, column width, rows per column, row height, name and bar on one line)
fn layout(wd: &Value, w: f32, h: f32, fs: f32, count: usize, bars: bool) -> (usize, f32, usize, f32, bool) {
    let gap = fs * 1.2;
    let fixed = int(wd, "columns", 0).max(0) as usize;
    let choices: Vec<usize> = if fixed > 0 { vec![fixed] } else { (1..=(((w + gap) / (fs * 10.0 + gap)).floor().max(1.0) as usize)).collect() };
    let has_detail = text(wd, "detail").is_some_and(|d| !d.is_empty());
    let mut out = (1, w, 0, fs * 1.75, false);
    for (i, &c) in choices.iter().enumerate() {
        let cw = (w - (c as f32 - 1.0) * gap) / c as f32;
        let beside = bars && !has_detail && cw >= fs * 15.0;
        let row_h = fs * if beside { 1.8 } else if bars { 2.5 } else { 1.75 };
        let per = (h / row_h).floor() as usize;
        out = (c, cw, per, row_h, beside);
        if per * c >= count || i == choices.len() - 1 { break; }
    }
    out
}

impl Renderer {
    pub(crate) fn list(&self, pm: &mut Pixmap, wd: &Value, readings: &Readings) {
        let (x, y) = (int(wd, "x", 0) as i32, int(wd, "y", 0) as i32);
        let (w, h) = (int(wd, "w", 240).max(1) as f32, int(wd, "h", 160).max(1) as f32);
        let style = text(wd, "style").unwrap_or("bars");
        if style == "fans" { return; }
        let fs = int(wd, "font_size", 18).max(6) as f32;
        let levels = wd.get("levels").and_then(Value::as_bool).unwrap_or(true);
        let bars = style == "bars" && levels;
        let mut items = pick(wd, readings);
        let limit = int(wd, "max_items", 0).max(0) as usize;
        let room = match style {
            "columns" => (w / (fs * 0.45).max(4.0)) as usize,
            "cells" => (w / 12.0).floor() as usize * (h / 12.0).floor() as usize,
            _ => { let l = layout(wd, w, h, fs, items.len(), bars); l.0 * l.2 }
        };
        items.truncate(if limit > 0 { limit.min(room) } else { room });
        let Some(mut layer) = Pixmap::new(w as u32, h as u32) else { return };
        let (lo, mut hi) = (num(wd, "min", 0.0), num(wd, "max", 100.0));
        if hi <= lo { hi = (lo + 1e-9).max(items.iter().filter_map(|i| i.number).fold(f64::MIN, f64::max)); }
        let scale = text(wd, "scale").unwrap_or("linear");
        let format = text(wd, "format").unwrap_or("auto");
        let detail_format = text(wd, "detail_format").unwrap_or("{value:.0f} {unit}");
        let upper = wd.get("uppercase").and_then(Value::as_bool).unwrap_or(true);
        let rows: Vec<Row> = items.iter().map(|i| {
            let value = match (i.number, &i.text) {
                (Some(v), _) => if format.is_empty() || format == "auto" { auto_format(v, &i.unit) } else { format_value(format, v, &i.unit, &i.name) },
                (None, Some(t)) => t.clone(),
                _ => "--".to_string(),
            };
            let detail = i.detail.as_ref().map(|(v, u)| format_value(detail_format, *v, u, &i.name)).unwrap_or_default();
            let frac = ((fraction(i.number, lo, hi, scale) * 1000.0).round() / 1000.0) as f32;
            Row { name: if upper { i.name.to_uppercase() } else { i.name.clone() }, detail, value, frac, rule: i.number.and_then(|v| self.rule_color(wd, v)) }
        }).collect();
        let c = |k: &str, d: &str| self.theme.color(text(wd, k).unwrap_or(d));
        let (color, muted) = (c("color", "#ffffff"), c("muted", "#8a97a8"));
        let font = text(wd, "font").unwrap_or("").to_string();
        let label_font = text(wd, "label_font").unwrap_or("").to_string();
        let ctx = Ctx { wd, w, h, fs, color, muted, font: &font, label_font: &label_font, upper, bars, levels };
        if rows.is_empty() {
            if let Some(e) = text(wd, "empty").filter(|e| !e.is_empty()) {
                let size = (fs * 0.7).max(7.0);
                self.lt(&mut layer, e, w / 2.0, h / 2.0 - 0.35 * size, size, muted, &label_font, "center", w, false);
            }
        } else {
            match style {
                "columns" => self.list_columns(&mut layer, &ctx, &rows),
                "cells" => self.list_cells(&mut layer, &ctx, &rows, &items),
                _ => self.list_rows(&mut layer, &ctx, &rows),
            }
        }
        let opacity = (num(wd, "opacity", 1.0) as f32).clamp(0.0, 1.0);
        pm.draw_pixmap(x, y, layer.as_ref(), &PixmapPaint { opacity, ..PixmapPaint::default() }, Transform::identity(), None);
    }

    fn tw(&self, font: &str, size: f32, s: &str) -> f32 { run(self.font(font), size, s, 0.0, true, false).1 }

    /// One piece of list text (a `text` widget with ellipsis fit); `label` spaces the letters.
    #[allow(clippy::too_many_arguments)]
    fn lt(&self, pm: &mut Pixmap, s: &str, x: f32, cap_top: f32, size: f32, color: Rgba, font: &str, align: &str, width: f32, label: bool) {
        if s.is_empty() { return; }
        let size = (pr(size) as i64).max(6);
        let wd = json!({
            "x": pr(x) as i64, "y": pr(cap_top - 0.3 * size as f32) as i64, "font": font, "font_size": size, "align": align,
            "max_width": (pr(width) as i64).max(0), "fit": "ellipsis",
            "letter_spacing": if label { (pr(size as f32 * 0.12) as i64).max(1) } else { 0 }, "tabular": !label, "color": hex(color),
        });
        self.text(pm, &wd, s, None);
    }

    /// A bar of `frac` in the box: the accent fades from the track's colour, or a rule's plain colour.
    #[allow(clippy::too_many_arguments)]
    fn lbar(&self, pm: &mut Pixmap, c: &Ctx, frac: f32, rule: Option<Rgba>, bx: (f32, f32, f32, f32), dir: &str) {
        let (x, y, w, h) = (pr(bx.0) as i64, pr(bx.1) as i64, pr(bx.2) as i64, pr(bx.3) as i64);
        if w < 2 || h < 2 { return; }
        let accent = self.theme.color(text(c.wd, "color2").unwrap_or("#22d3ee"));
        let track = self.theme.color(text(c.wd, "background").unwrap_or("#1f2937"));
        let deep = lerp(accent, track, 0.55);
        let bw = json!({ "x": x, "y": y, "w": w, "h": h, "radius": w.min(h) / 2, "direction": dir, "background": hex(track) });
        let (a, b) = match rule { Some(r) => (r, None), None => (deep, Some(accent)) };
        self.bar_paint(pm, &bw, frac, a, b);
    }

    fn list_rows(&self, pm: &mut Pixmap, c: &Ctx, rows: &[Row]) {
        let (w, h, fs) = (c.w, c.h, c.fs);
        let (cols0, mut column_w, _, row_h, beside) = layout(c.wd, w, h, fs, rows.len(), c.bars);
        let columns = cols0.max(1).min(rows.len());
        let gap = fs * 1.2;
        if int(c.wd, "columns", 0) <= 0 { column_w = (w - (columns as f32 - 1.0) * gap) / columns as f32; }
        let per_column = rows.len().div_ceil(columns);
        let pitch = (h / per_column as f32).min(row_h * 1.45);
        let ls = (fs * 0.62).max(7.0);
        let bar_h = pr(fs * 0.26).max(3.0);
        let widest = rows.iter().map(|r| self.tw(c.font, fs, &r.value)).fold(0.0, f32::max);
        let value_w = (widest + fs * 0.2).min(column_w * if c.bars { 0.5 } else { 0.62 });
        for (i, r) in rows.iter().enumerate() {
            let (col, row) = (i / per_column, i % per_column);
            let x0 = col as f32 * (column_w + gap);
            let top = row as f32 * pitch + (pitch - row_h) / 2.0;
            let color = r.rule.unwrap_or(c.color);
            if beside {
                let mid = top + row_h / 2.0;
                let name_w = column_w * 0.3;
                self.lt(pm, &r.name, x0, mid - 0.35 * ls, ls, c.muted, c.label_font, "left", name_w - fs * 0.4, c.upper);
                self.lbar(pm, c, r.frac, r.rule, (x0 + name_w, mid - bar_h / 2.0, column_w - name_w - value_w - fs * 0.5, bar_h), "right");
                self.lt(pm, &r.value, x0 + column_w, mid - 0.35 * fs, fs, color, c.font, "right", value_w, false);
            } else {
                let cap = top + (row_h - (0.7 * fs + if c.bars { fs * 0.45 + bar_h } else { 0.0 })) / 2.0;
                let name_w = column_w - value_w - fs * 0.6;
                let name_cap = cap + 0.35 * (fs - ls);
                self.lt(pm, &r.name, x0, name_cap, ls, c.muted, c.label_font, "left", name_w, c.upper);
                if !r.detail.is_empty() {
                    let spacing = if c.upper { pr(ls * 0.12).max(1.0) } else { 0.0 };
                    let used = self.tw(c.label_font, ls, &r.name) + spacing * r.name.chars().count() as f32 + ls * 0.7;
                    if used < name_w - ls * 3.0 { self.lt(pm, &r.detail, x0 + used, name_cap, ls, c.muted, c.label_font, "left", name_w - used, false); }
                }
                self.lt(pm, &r.value, x0 + column_w, cap, fs, color, c.font, "right", column_w * 0.6, false);
                if c.bars { self.lbar(pm, c, r.frac, r.rule, (x0, cap + 0.7 * fs + fs * 0.45, column_w, bar_h), "right"); }
            }
        }
    }

    fn list_columns(&self, pm: &mut Pixmap, c: &Ctx, rows: &[Row]) {
        let (w, h, fs) = (c.w, c.h, c.fs);
        let slot = w / rows.len() as f32;
        let ls = (fs * 0.62).min(slot * 0.5).max(6.0);
        let names = short_names(&rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>());
        let longest = names.iter().map(|n| n.chars().count()).max().unwrap_or(0) as f32;
        let show_names = slot >= ls * 1.4 && longest * ls * 0.62 <= slot;
        let vs = fs.min(slot / 2.3);
        let show_values = vs >= 7.0;
        let top = if show_values { vs * 0.7 + vs * 0.6 } else { 0.0 };
        let bottom = h - if show_names { ls * 0.7 + ls * 0.6 } else { 0.0 };
        let bar_w = (slot * 0.62).min(slot - 2.0).min(fs * 1.3).max(2.0);
        for (i, r) in rows.iter().enumerate() {
            let cx = slot * i as f32 + slot / 2.0;
            self.lbar(pm, c, r.frac, r.rule, (cx - bar_w / 2.0, top, bar_w, bottom - top), "up");
            if show_values { self.lt(pm, &r.value, cx, 0.0, vs, r.rule.unwrap_or(c.color), c.font, "center", slot, false); }
            if show_names { self.lt(pm, &names[i], cx, h - ls * 0.7, ls, c.muted, c.label_font, "center", slot, c.upper); }
        }
    }

    fn list_cells(&self, pm: &mut Pixmap, c: &Ctx, rows: &[Row], _items: &[Item]) {
        let (w, h, fs) = (c.w, c.h, c.fs);
        let n = rows.len();
        let gap = pr(w.min(h) * 0.03).max(2.0);
        let fixed = int(c.wd, "columns", 0).max(0) as usize;
        let range: Vec<usize> = if fixed > 0 { vec![fixed.min(n)] } else { (1..=n).collect() };
        let (mut best, mut columns, mut lines) = (-1.0f32, 1usize, n);
        for cols in range {
            let l = n.div_ceil(cols);
            let size = ((w - (cols as f32 - 1.0) * gap) / cols as f32).min((h - (l as f32 - 1.0) * gap) / l as f32 * 1.6);
            if size > best { (best, columns, lines) = (size, cols, l); }
        }
        let cell_w = (w - (columns as f32 - 1.0) * gap) / columns as f32;
        let cell_h = (h - (lines as f32 - 1.0) * gap) / lines as f32;
        let names: Vec<String> = if c.levels { short_names(&rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>()) } else { rows.iter().map(|r| r.name.clone()).collect() };
        let track = self.theme.color(text(c.wd, "background").unwrap_or("#1f2937"));
        let accent = self.theme.color(text(c.wd, "color2").unwrap_or("#22d3ee"));
        for (i, r) in rows.iter().enumerate() {
            let (row, col) = (i / columns, i % columns);
            let (x0, y0) = (col as f32 * (cell_w + gap), row as f32 * (cell_h + gap));
            let (cw, ch) = (pr(x0 + cell_w) - pr(x0), pr(y0 + cell_h) - pr(y0));
            let (px, py) = (pr(x0), pr(y0));
            let radius = cw.min(ch) * 0.16;
            fill_rr(pm, px, py, cw, ch, radius, Shader::SolidColor(skia(track)));
            if c.levels && r.frac > 0.0 {
                let mut fill = r.rule.unwrap_or(accent);
                fill[3] = 170;
                let mut mask = Mask::new(pm.width(), pm.height()).unwrap();
                let top = py + (1.0 - r.frac) * ch;
                if let Some(rect) = Rect::from_xywh(px, top, cw, (py + ch - top).max(0.5)) { mask.fill_path(&PathBuilder::from_rect(rect), FillRule::Winding, false, Transform::identity()); }
                if let Some(path) = rounded_rect(px, py, cw, ch, radius) {
                    let mut paint = Paint::default();
                    paint.anti_alias = true;
                    paint.set_color(skia(fill));
                    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), Some(&mask));
                }
            }
            let vs = fs.min(ch * 0.34).min(cw / (2.2f32).max(r.value.chars().count() as f32 * 0.62));
            let ls = (vs * 0.62).min(ch * 0.2).max(6.0);
            let with_name = ch >= vs * 0.7 + ls * 0.7 + ls * 1.6 && cw >= ls * 2.0 && ls >= 7.5;
            let block = 0.7 * vs + if with_name { ls * 0.7 + ls * 0.7 } else { 0.0 };
            let mut cap = py + (ch - block) / 2.0;
            let cx = px + cw / 2.0;
            if with_name {
                self.lt(pm, &names[i], cx, cap, ls, c.muted, c.label_font, "center", cw * 0.9, c.upper);
                cap += ls * 1.4;
            }
            self.lt(pm, &r.value, cx, cap, vs, r.rule.unwrap_or(c.color), c.font, "center", cw * 0.9, false);
        }
    }
}

struct Ctx<'a> { wd: &'a Value, w: f32, h: f32, fs: f32, color: Rgba, muted: Rgba, font: &'a str, label_font: &'a str, upper: bool, bars: bool, levels: bool }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn globs() {
        assert!(matches("cpu.pcore.*.load", "cpu.pcore.12.load"));
        assert!(!matches("cpu.pcore.*.load", "cpu.core.1.load"));
        assert!(matches("disk.?.load", "disk.c.load"));
    }
    #[test] fn natural_order() {
        let mut k = vec!["c.10", "c.2", "c.1"];
        k.sort_by(|a, b| natural(a, b));
        assert_eq!(k, ["c.1", "c.2", "c.10"]);
    }
    #[test] fn names() { assert_eq!(short_names(&["CPU Core 1".into(), "CPU Core 2".into()]), ["1", "2"]); }
    #[test] fn auto() {
        assert_eq!(auto_format(37.4, "%"), "37%");
        assert_eq!(auto_format(2048.0, "B/s"), "2.0 KB/s");
        assert_eq!(auto_format(3725.0, "s"), "1h 2m");
        assert_eq!(auto_format(120.0, "GB"), "120 GB");
    }
}
