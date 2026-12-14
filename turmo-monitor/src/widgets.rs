//! Graph and icon widgets (ports of `_curve`/`_halo` in renderer.py and `libre_panel/icons.py`).
//! Not ported yet: graph `direction: "down"`, `range_step`, the glide of a graph's own range, `end_dot`.
use crate::render::Rgba;
use tiny_skia::*;

fn skia(c: Rgba) -> Color { Color::from_rgba8(c[0], c[1], c[2], c[3]) }

/// Catmull-Rom spline through all points, 6 samples per span (as `_catmull_rom`).
pub fn catmull_rom(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    if points.len() < 3 { return points.to_vec(); }
    let mut out = vec![points[0]];
    let mut padded = vec![points[0]];
    padded.extend_from_slice(points);
    padded.push(points[points.len() - 1]);
    for i in 1..padded.len() - 2 {
        let (p0, p1, p2, p3) = (padded[i - 1], padded[i], padded[i + 1], padded[i + 2]);
        for step in 1..=6 {
            let t = step as f32 / 6.0;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3);
            out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out
}

/// One graph's look, read from its widget (colours already resolved).
pub struct Graph {
    pub w: u32, pub h: u32,
    pub slots: usize,
    pub color: Rgba,
    pub background: Option<Rgba>,
    pub grid: u32, pub grid_color: Option<Rgba>,
    pub line_width: f32,
    pub smooth: bool, pub fill: bool, pub fade: bool, pub fill_alpha: f32,
    pub inset: bool,
}

const SS: f32 = 3.0; // the Python graph is drawn 3x and brought down

/// The graph's own layer (w x h), transparent where nothing is drawn. `values` are the newest `slots` readings, NaN = gap.
pub fn graph_layer(g: &Graph, values: &[f64], fraction: impl Fn(f64) -> f64) -> Pixmap {
    let mut pm = Pixmap::new(g.w, g.h).expect("graph size");
    let (w, h) = (g.w as f32, g.h as f32);
    let fill_rect = |pm: &mut Pixmap, x: f32, y: f32, rw: f32, rh: f32, c: Rgba| {
        if let Some(r) = Rect::from_xywh(x, y, rw, rh) {
            let mut p = Paint::default(); p.set_color(skia(c)); p.anti_alias = true;
            pm.fill_rect(r, &p, Transform::identity(), None);
        }
    };
    if let Some(bg) = g.background { fill_rect(&mut pm, 0.0, 0.0, w, h, bg); }
    if g.grid > 0 && let Some(gc) = g.grid_color {
        for i in 1..=g.grid {
            let gy = (h * SS * i as f32 / (g.grid + 1) as f32).round() / SS; // as the Python row, in output pixels
            fill_rect(&mut pm, 0.0, gy, w, 0.5, gc);
        }
    }
    let numbers = values.iter().filter(|v| v.is_finite()).count();
    if numbers < 2 { return pm; }
    // rows (at SS) the top and bottom values lie on
    let (first, last) = if g.inset { (g.line_width * SS, h * SS - 1.0 - g.line_width * SS) } else { (0.0, (h - 1.0) * SS) };
    let step = (w * SS - 1.0) / (g.slots - 1) as f32;
    let start = g.slots.saturating_sub(values.len());
    let mut runs: Vec<Vec<(f32, f32)>> = vec![vec![]];
    for (i, v) in values.iter().enumerate() {
        if !v.is_finite() { if !runs.last().unwrap().is_empty() { runs.push(vec![]); } continue; }
        let row = first + (last - first) * (1.0 - fraction(*v) as f32);
        runs.last_mut().unwrap().push((((start + i) as f32 * step + 0.5) / SS, (row + 0.5) / SS));
    }
    runs.retain(|r| r.len() >= 2);
    if g.smooth {
        let (top, bottom) = ((first + 0.5) / SS, (last + 0.5) / SS);
        for run in &mut runs { *run = catmull_rom(run).into_iter().map(|(x, y)| (x, y.clamp(top, bottom))).collect(); }
    }
    let color = g.color;
    if g.fill && !runs.is_empty() {
        let base = if g.inset { h - 0.5 / SS } else { (last + 0.5) / SS };
        let solid = g.fill_alpha.clamp(0.0, 1.0);
        let top = runs.iter().flatten().map(|p| p.1).fold(f32::MAX, f32::min).floor();
        let ca = color[3] as f32 / 255.0;
        let paint_for = |alpha: f32| Color::from_rgba8(color[0], color[1], color[2], (alpha * ca * 255.0).round().clamp(0.0, 255.0) as u8);
        let mut paint = Paint::default();
        paint.anti_alias = true;
        if g.fade {
            let peak = if solid > 0.0 { solid } else { 115.0 / 255.0 };
            paint.shader = if h - top >= 1.0 {
                LinearGradient::new(Point::from_xy(0.0, top), Point::from_xy(0.0, h), vec![GradientStop::new(0.0, paint_for(peak)), GradientStop::new(1.0, paint_for(0.0))], SpreadMode::Pad, Transform::identity())
                    .unwrap_or(Shader::SolidColor(paint_for(peak)))
            } else { Shader::SolidColor(paint_for(peak)) };
        } else {
            paint.shader = Shader::SolidColor(paint_for(if solid > 0.0 { solid } else { 0.25 }));
        }
        for run in &runs {
            let mut pb = PathBuilder::new();
            pb.move_to(run[0].0, run[0].1);
            for p in &run[1..] { pb.line_to(p.0, p.1); }
            pb.line_to(run[run.len() - 1].0, base);
            pb.line_to(run[0].0, base);
            pb.close();
            if let Some(path) = pb.finish() { pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None); }
        }
    }
    let mut paint = Paint::default();
    paint.set_color(skia(color));
    paint.anti_alias = true;
    // PIL's wide lines come out one 3x pixel thicker than asked (measured: 1.3x the ink of a plain 1 px stroke)
    let stroke = Stroke { width: g.line_width + 1.0 / SS, line_join: LineJoin::Round, ..Stroke::default() };
    for run in &runs {
        let mut pb = PathBuilder::new();
        pb.move_to(run[0].0, run[0].1);
        for p in &run[1..] { pb.line_to(p.0, p.1); }
        if let Some(path) = pb.finish() { pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None); }
    }
    pm
}

/// Three box passes (a Gaussian of `sigma`) on one channel, zero outside.
fn blur_channel(buf: &mut [f32], w: usize, h: usize, sigma: f32) {
    let n = 3.0f32;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = ideal.floor() as i32;
    if wl % 2 == 0 { wl -= 1; }
    let wu = wl + 2;
    let m = ((12.0 * sigma * sigma - n * (wl * wl) as f32 - 4.0 * n * wl as f32 - 3.0 * n) / (-4.0 * wl as f32 - 4.0)).round() as i32;
    let mut line = vec![0.0f32; w.max(h)];
    let mut out = vec![0.0f32; w.max(h)];
    for pass in 0..3 {
        let r = (if pass < m { wl } else { wu } - 1).max(0) as usize / 2;
        let norm = 1.0 / (2 * r + 1) as f32;
        for vertical in [false, true] {
            let (len, lines) = if vertical { (h, w) } else { (w, h) };
            for l in 0..lines {
                let at = |i: usize| if vertical { i * w + l } else { l * w + i };
                for i in 0..len { line[i] = buf[at(i)]; }
                let mut sum: f32 = line[..(r + 1).min(len)].iter().sum();
                for i in 0..len {
                    out[i] = sum * norm;
                    if i + r + 1 < len { sum += line[i + r + 1]; }
                    if i >= r { sum -= line[i - r]; }
                }
                for i in 0..len { buf[at(i)] = out[i]; }
            }
        }
    }
}

/// The glow of `layer` (`radius` = sigma) with its alpha times `gain`, as `_halo`: `pad` pixels larger on every side.
pub fn glow(layer: &Pixmap, radius: f32, gain: f32) -> (Pixmap, i32) {
    let pad = (radius * 2.0).ceil() as i32;
    let (w, h) = (layer.width() as usize + 2 * pad as usize, layer.height() as usize + 2 * pad as usize);
    let mut ch = vec![vec![0.0f32; w * h]; 4];
    for y in 0..layer.height() as usize {
        for x in 0..layer.width() as usize {
            let p = layer.pixels()[y * layer.width() as usize + x];
            let i = (y + pad as usize) * w + x + pad as usize;
            for (k, v) in [p.red(), p.green(), p.blue(), p.alpha()].into_iter().enumerate() { ch[k][i] = v as f32; }
        }
    }
    for c in &mut ch { blur_channel(c, w, h, radius); }
    let mut out = Pixmap::new(w as u32, h as u32).expect("glow size");
    for (i, d) in out.pixels_mut().iter_mut().enumerate() {
        let a = (ch[3][i] * gain).min(255.0);
        let s = if ch[3][i] > 0.0 { a / ch[3][i] } else { 0.0 }; // premultiplied colour keeps its ratio to the alpha
        let c = |k: usize| (ch[k][i] * s).round().clamp(0.0, a.round()) as u8;
        *d = PremultipliedColorU8::from_rgba(c(0), c(1), c(2), a.round() as u8).unwrap_or(PremultipliedColorU8::TRANSPARENT);
    }
    (out, pad)
}

// ---------------- analog clock ----------------

pub struct Analog { pub w: u32, pub h: u32, pub hour: u32, pub minute: u32, pub second: Option<u32>, pub face: Option<Rgba>, pub marks: Option<Rgba>, pub color: Rgba, pub accent: Rgba }

/// The face of `_analog_piece`: ticks, hour and minute hands, an optional second hand and the dot in the middle.
pub fn analog(a: &Analog) -> Pixmap {
    let mut pm = Pixmap::new(a.w, a.h).expect("analog size");
    let (cx, cy) = (a.w as f32 / 2.0, a.h as f32 / 2.0);
    let r = a.w.min(a.h) as f32 / 2.0;
    let paint = |c: Rgba| { let mut p = Paint::default(); p.set_color(skia(c)); p.anti_alias = true; p };
    let at = |angle: f32, len: f32| { let t = (angle - 90.0).to_radians(); (cx + len * t.cos(), cy + len * t.sin()) };
    let hand = |pm: &mut Pixmap, angle: f32, len: f32, width: f32, c: Rgba, tail: f32| {
        let (s, e) = (at(angle + 180.0, tail), at(angle, len));
        let mut pb = PathBuilder::new();
        pb.move_to(s.0, s.1); pb.line_to(e.0, e.1);
        if let Some(path) = pb.finish() {
            let st = Stroke { width: width.max(1.0 / SS), line_cap: LineCap::Round, ..Stroke::default() };
            pm.stroke_path(&path, &paint(c), &st, Transform::identity(), None);
        }
    };
    if let Some(f) = a.face && let Some(disc) = PathBuilder::from_circle(cx, cy, r) { pm.fill_path(&disc, &paint(f), FillRule::Winding, Transform::identity(), None); }
    if let Some(m) = a.marks {
        let rim = [m[0], m[1], m[2], (m[3] as f32 * 0.4).round() as u8];
        if let Some(ring) = PathBuilder::from_circle(cx, cy, r - r * 0.006) {
            pm.stroke_path(&ring, &paint(rim), &Stroke { width: (r * 0.012).max(1.0 / SS), ..Stroke::default() }, Transform::identity(), None);
        }
        let fine = a.w.min(a.h) >= 110;
        for tick in 0..60u32 {
            let hourly = tick % 5 == 0;
            if !hourly && !fine { continue; }
            let inner = r * if tick % 15 == 0 { 0.8 } else if hourly { 0.84 } else { 0.9 };
            let width = r * if tick % 15 == 0 { 0.055 } else if hourly { 0.04 } else { 0.014 };
            hand(&mut pm, tick as f32 * 6.0, r * 0.93, width, m, -inner);
        }
    }
    hand(&mut pm, (a.hour as f32 + a.minute as f32 / 60.0) * 30.0, r * 0.5, r * 0.085, a.color, r * 0.08);
    hand(&mut pm, (a.minute as f32 + a.second.unwrap_or(0) as f32 / 60.0) * 6.0, r * 0.76, r * 0.055, a.color, r * 0.08);
    if let Some(s) = a.second { hand(&mut pm, s as f32 * 6.0, r * 0.84, r * 0.022, a.accent, r * 0.18); }
    if let Some(dot) = PathBuilder::from_circle(cx, cy, r * 0.065) { pm.fill_path(&dot, &paint(a.accent), FillRule::Winding, Transform::identity(), None); }
    pm
}

// ---------------- icons ----------------

const ICON_SS: u32 = 4;

struct Pen { s: f32, w: f32, pm: Pixmap, color: Rgba }

impl Pen {
    fn new(size: u32, color: Rgba, stroke: f32) -> Pen {
        let w = (stroke * ICON_SS as f32 * size as f32 / 24.0).round().max(1.0);
        Pen { s: (size * ICON_SS) as f32 / 24.0, w, pm: Pixmap::new(size * ICON_SS, size * ICON_SS).expect("icon size"), color }
    }
    fn paint(&self) -> Paint<'static> { let mut p = Paint::default(); p.set_color(skia(self.color)); p.anti_alias = true; p }
    fn stroke_path(&mut self, path: &tiny_skia::Path, round: bool) {
        let st = Stroke { width: self.w, line_cap: if round { LineCap::Round } else { LineCap::Butt }, line_join: LineJoin::Round, ..Stroke::default() };
        let paint = self.paint();
        self.pm.stroke_path(path, &paint, &st, Transform::identity(), None);
    }
    fn line(&mut self, pts: &[(f32, f32)]) {
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0 * self.s, pts[0].1 * self.s);
        for p in &pts[1..] { pb.line_to(p.0 * self.s, p.1 * self.s); }
        if let Some(path) = pb.finish() { self.stroke_path(&path, true); }
    }
    /// Outline inside the box, as PIL draws it: the stroke is centred half a width in.
    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) {
        let hw = self.w / 2.0;
        if let Some(path) = rrect_path(x0 * self.s + hw, y0 * self.s + hw, (x1 - x0) * self.s - self.w, (y1 - y0) * self.s - self.w, (r * self.s - hw).max(0.0)) { self.stroke_path(&path, false); }
    }
    fn circle(&mut self, cx: f32, cy: f32, r: f32, fill: bool) {
        let (cx, cy, r) = (cx * self.s, cy * self.s, r * self.s);
        if fill {
            if let Some(path) = PathBuilder::from_circle(cx, cy, r) { let paint = self.paint(); self.pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None); }
        } else if let Some(path) = PathBuilder::from_circle(cx, cy, (r - self.w / 2.0).max(0.1)) { self.stroke_path(&path, false); }
    }
}

fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = r * 0.552_284_75;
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

/// The thermometer: the outline of two joined shapes, a stroke wide, inside them (the Python `shape`).
fn thermometer(pen: &mut Pen) {
    let s = pen.s;
    let mut mask = Pixmap::new(pen.pm.width(), pen.pm.height()).expect("mask");
    let mut paint = Paint::default(); paint.set_color(Color::WHITE); paint.anti_alias = true;
    if let Some(p) = rrect_path(8.5 * s, 1.5 * s, 7.0 * s, 13.5 * s, 3.5 * s) { mask.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None); }
    if let Some(p) = PathBuilder::from_circle(12.0 * s, 17.5 * s, 5.2 * s) { mask.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None); }
    let (w, h) = (mask.width() as i32, mask.height() as i32);
    let alpha: Vec<u8> = mask.pixels().iter().map(|p| p.alpha()).collect();
    let r = pen.w.round() as i32;
    let reach: Vec<(i32, i32)> = (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (dx, dy))).filter(|(dx, dy)| dx * dx + dy * dy <= r * r).collect();
    let col = pen.color;
    for y in 0..h {
        for x in 0..w {
            let a = alpha[(y * w + x) as usize];
            if a == 0 { continue; }
            // grayscale erosion: the least alpha within a stroke's width (outside the canvas: nothing)
            let inner = reach.iter().map(|(dx, dy)| { let (px, py) = (x + dx, y + dy); if px < 0 || py < 0 || px >= w || py >= h { 0 } else { alpha[(py * w + px) as usize] } }).min().unwrap_or(0);
            let ring = a - inner.min(a);
            if ring > 0 {
                let v = (ring as u32 * col[3] as u32 / 255) as u8;
                pen.pm.pixels_mut()[(y * w + x) as usize] = ColorU8::from_rgba(col[0], col[1], col[2], v).premultiply();
            }
        }
    }
}

/// An icon of the library, `size` x `size`. None for a name not ported yet.
pub fn draw_icon(name: &str, size: u32, color: Rgba, stroke: f32) -> Option<Pixmap> {
    let size = size.clamp(8, 512);
    let mut pen = Pen::new(size, color, stroke);
    match name {
        "cpu" => {
            pen.rect(5.0, 5.0, 19.0, 19.0, 2.0);
            pen.rect(9.0, 9.0, 15.0, 15.0, 1.0);
            for v in [9.0, 12.0, 15.0] {
                pen.line(&[(v, 2.0), (v, 5.0)]); pen.line(&[(v, 19.0), (v, 22.0)]);
                pen.line(&[(2.0, v), (5.0, v)]); pen.line(&[(19.0, v), (22.0, v)]);
            }
        }
        "gpu" => {
            pen.rect(2.0, 6.0, 22.0, 17.0, 2.0);
            pen.circle(9.0, 11.5, 3.0, false);
            pen.line(&[(15.0, 9.5), (19.0, 9.5)]);
            pen.line(&[(15.0, 13.5), (19.0, 13.5)]);
            for x in [6.0, 10.0, 14.0] { pen.line(&[(x, 17.0), (x, 20.0)]); }
        }
        "ram" => {
            pen.rect(2.0, 7.0, 22.0, 15.0, 1.5);
            for x in [5.0, 10.5, 16.0] { pen.rect(x, 9.5, x + 3.0, 12.5, 0.5); }
            for x in [6.0, 10.0, 14.0, 18.0] { pen.line(&[(x, 15.0), (x, 18.0)]); }
        }
        "temperature" => {
            thermometer(&mut pen);
            pen.circle(12.0, 17.5, 2.2, true);
            pen.line(&[(12.0, 6.5), (12.0, 17.0)]);
        }
        "calendar" => {
            pen.rect(3.0, 5.0, 21.0, 21.0, 2.0);
            pen.line(&[(3.0, 10.0), (21.0, 10.0)]);
            pen.line(&[(8.0, 2.5), (8.0, 6.5)]);
            pen.line(&[(16.0, 2.5), (16.0, 6.5)]);
            for (x, y) in [(8.0, 14.0), (12.0, 14.0), (16.0, 14.0), (8.0, 17.5), (12.0, 17.5)] { pen.circle(x, y, 0.9, true); }
        }
        "ethernet" => {
            pen.line(&[(5.0, 9.0), (8.0, 9.0), (8.0, 6.0), (16.0, 6.0), (16.0, 9.0), (19.0, 9.0), (19.0, 19.0), (5.0, 19.0), (5.0, 9.0)]);
            for x in [9.5, 12.0, 14.5] { pen.line(&[(x, 13.0), (x, 16.0)]); }
        }
        "disk" => {
            pen.rect(3.0, 4.0, 21.0, 20.0, 2.5);
            pen.circle(12.0, 11.0, 4.0, false);
            pen.circle(12.0, 11.0, 0.9, true);
            pen.line(&[(7.0, 17.0), (9.5, 17.0)]);
        }
        "download" => { pen.line(&[(12.0, 3.0), (12.0, 15.0)]); pen.line(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]); pen.line(&[(5.0, 20.0), (19.0, 20.0)]); }
        "upload" => { pen.line(&[(12.0, 15.0), (12.0, 3.0)]); pen.line(&[(7.0, 8.0), (12.0, 3.0), (17.0, 8.0)]); pen.line(&[(5.0, 20.0), (19.0, 20.0)]); }
        "power" => pen.line(&[(13.0, 2.0), (4.0, 14.0), (11.0, 14.0), (10.0, 22.0), (20.0, 9.5), (13.0, 9.5), (13.0, 2.0)]),
        "up" => { pen.line(&[(12.0, 20.0), (12.0, 4.5)]); pen.line(&[(6.0, 10.5), (12.0, 4.5), (18.0, 10.5)]); }
        "down" => { pen.line(&[(12.0, 4.0), (12.0, 19.5)]); pen.line(&[(6.0, 13.5), (12.0, 19.5), (18.0, 13.5)]); }
        _ => return None,
    }
    // down to size: the mean of each ICON_SS x ICON_SS block (premultiplied)
    let mut out = Pixmap::new(size, size)?;
    let src = pen.pm.pixels();
    let n = (ICON_SS * ICON_SS) as u32;
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0u32; 4];
            for dy in 0..ICON_SS { for dx in 0..ICON_SS {
                let p = src[((y * ICON_SS + dy) * size * ICON_SS + x * ICON_SS + dx) as usize];
                acc[0] += p.red() as u32; acc[1] += p.green() as u32; acc[2] += p.blue() as u32; acc[3] += p.alpha() as u32;
            } }
            let c = |v: u32| ((v + n / 2) / n) as u8;
            let a = c(acc[3]);
            out.pixels_mut()[(y * size + x) as usize] = PremultipliedColorU8::from_rgba(c(acc[0]).min(a), c(acc[1]).min(a), c(acc[2]).min(a), a).unwrap_or(PremultipliedColorU8::TRANSPARENT);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(p: &Pixmap) -> usize { p.pixels().iter().filter(|p| p.alpha() > 0).count() }

    #[test] fn spline_passes_through_its_points() {
        let pts = [(0.0, 0.0), (10.0, 5.0), (20.0, 0.0), (30.0, 8.0)];
        let c = catmull_rom(&pts);
        assert_eq!(c.len(), 1 + 3 * 6);
        for (i, p) in pts.iter().enumerate().skip(1) { let q = c[(i - 1) * 6 + 6 - 6 + 6]; assert!((q.0 - p.0).abs() < 1e-3 && (q.1 - p.1).abs() < 1e-3, "{q:?} {p:?}"); }
    }

    #[test] fn icons_draw_and_unknown_is_none() {
        for n in ["cpu", "gpu", "ram", "temperature", "calendar", "ethernet", "up", "down", "disk", "download", "upload", "power"] {
            let p = draw_icon(n, 18, [255, 255, 255, 255], 2.0).unwrap_or_else(|| panic!("{n}"));
            assert!(solid(&p) > 20 && solid(&p) < 18 * 18, "{n}: {}", solid(&p));
        }
        assert!(draw_icon("nope", 18, [255; 4], 2.0).is_none());
    }

    #[test] fn analog_hands_point_right() {
        let a = Analog { w: 100, h: 100, hour: 3, minute: 0, second: None, face: None, marks: None, color: [255, 255, 255, 255], accent: [255, 0, 0, 255] };
        let p = analog(&a);
        assert!(p.pixel(70, 50).unwrap().alpha() > 200, "hour hand at 3 o'clock points right");
        assert!(p.pixel(50, 20).unwrap().alpha() > 200, "minute hand at 0 points up");
        assert_eq!(p.pixel(20, 50).unwrap().alpha(), 0, "nothing on the left");
        assert!(p.pixel(50, 50).unwrap().red() > 200 && p.pixel(50, 50).unwrap().green() < 80, "red dot in the middle");
    }

    #[test] fn blur_keeps_light() {
        let mut b = vec![0.0f32; 40 * 40];
        b[20 * 40 + 20] = 1000.0;
        blur_channel(&mut b, 40, 40, 3.0);
        let total: f32 = b.iter().sum();
        assert!((total - 1000.0).abs() < 5.0, "{total}");
        assert!(b[20 * 40 + 20] < 100.0 && b[20 * 40 + 20] > b[20 * 40 + 28]);
    }

    #[test] fn graph_draws_a_line_and_fill() {
        let g = Graph { w: 60, h: 20, slots: 10, color: [255, 0, 0, 255], background: None, grid: 0, grid_color: None, line_width: 1.0, smooth: true, fill: true, fade: true, fill_alpha: 0.25, inset: true };
        let v: Vec<f64> = (0..10).map(|i| i as f64 * 10.0).collect();
        let p = graph_layer(&g, &v, |x| x / 100.0);
        assert!(solid(&p) > 100);
        let top_right = (0..6).map(|y| p.pixel(59, y).unwrap().alpha()).max().unwrap();
        let under = p.pixel(59, 6).unwrap().alpha();
        let bottom_left = p.pixel(59, 19).unwrap().alpha();
        assert!(under > 30 && under < 70, "fill under the line: {under}");
        assert!(top_right > 100, "line at the top right: {top_right}");
        assert!(bottom_left < under / 2, "fill faded at the bottom: {bottom_left}");
        let empty = graph_layer(&g, &[5.0], |x| x / 100.0);
        assert_eq!(solid(&empty), 0);
    }
}
