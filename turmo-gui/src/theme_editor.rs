//! Theme Editor page: add, move and tune widgets on a canvas drawn by the display's own renderer, then save the
//! theme as a custom theme (`%APPDATA%\TURMO\themes\custom`). Widgets stay plain JSON objects, so any key the
//! editor does not know (icon, glow, radius...) is kept as it was in the file.
use super::*;
use turmo_monitor::render::{LocalTime, Theme};

const TILES: [(&str, &str, &str); 9] = [
    ("rect", "Rect", "Card or fill"), ("clock", "Clock", "Time and date"), ("metric", "Metric", "Number + unit"), ("gauge", "Gauge", "Value ring"),
    ("bar", "Bar", "Progress bar"), ("graph", "Graph", "Sensor history"), ("text", "Text", "Static label"), ("icon", "Icon", "Round icon"),
    ("image", "Image", "Picture box"),
];
const WALL: &str = "background-image";
const FALLBACK_SENSORS: [&str; 8] = ["cpu.load", "cpu.temp", "gpu.load", "gpu.temp", "mem.load", "mem.used", "net.down", "net.up"];
/// Tests that point APPDATA elsewhere take this lock.
#[cfg(test)]
pub(crate) static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
const SELECT: Color32 = hex(0xFF2BD6);

/// A small drawn icon for a widget type (no font needed), centred in `r`.
fn type_icon(p: &egui::Painter, r: Rect, kind: &str, col: Color32) {
    let (c, u) = (r.center(), r.width() / 16.0);
    let st = Stroke::new(1.4, col);
    let at = |x: f32, y: f32| Pos2::new(c.x + x * u, c.y + y * u);
    match kind {
        "rect" => { p.rect_stroke(Rect::from_center_size(c, Vec2::splat(13.0 * u)), CornerRadius::same(3), st, StrokeKind::Inside); }
        "clock" => {
            p.circle_stroke(c, 7.0 * u, st);
            p.line_segment([c, at(0.0, -4.5)], st);
            p.line_segment([c, at(3.5, 1.5)], st);
        }
        "metric" => { p.text(c, egui::Align2::CENTER_CENTER, "42", FontId::proportional(11.5 * u), col); }
        "gauge" => {
            let pts: Vec<Pos2> = (0..=16).map(|i| { let a = (150.0 + 240.0 * i as f32 / 16.0).to_radians(); at(7.0 * a.cos(), 7.0 * a.sin()) }).collect();
            p.add(egui::Shape::line(pts, st));
            p.line_segment([c, at(3.5, -4.0)], st);
        }
        "bar" => {
            let bar = Rect::from_center_size(c, Vec2::new(15.0 * u, 7.0 * u));
            p.rect_stroke(bar, CornerRadius::same(3), st, StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(bar.min + Vec2::splat(1.5 * u), Vec2::new(6.0 * u, 4.0 * u)), CornerRadius::same(2), col);
        }
        "graph" => { p.add(egui::Shape::line(vec![at(-7.0, 4.0), at(-3.0, -2.0), at(0.0, 2.0), at(3.0, -5.0), at(7.0, -1.0)], st)); }
        "text" => { p.text(c, egui::Align2::CENTER_CENTER, "T", FontId::proportional(14.0 * u), col); }
        "icon" => { p.circle_stroke(c, 7.0 * u, st); p.circle_filled(c, 3.0 * u, col); }
        "image" => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(14.0 * u, 11.0 * u)), CornerRadius::same(2), st, StrokeKind::Inside);
            p.add(egui::Shape::line(vec![at(-6.0, 4.0), at(-2.0, -1.0), at(1.0, 2.0), at(3.0, 0.0), at(6.0, 4.0)], st));
            p.circle_filled(at(3.5, -2.5), 1.4 * u, col);
        }
        _ => { p.circle_stroke(c, 5.0 * u, st); }
    }
}

/// One orientation of a theme: the file's document, the widgets being edited and those kept out of the list.
struct Variant { doc: Value, widgets: Vec<Value>, locked: Vec<Value>, dir: PathBuf }

impl Variant {
    fn read(dir: PathBuf) -> Result<Variant, String> {
        let file = dir.join("theme.json");
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let doc: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", file.display()))?;
        let all = doc["widgets"].as_array().cloned().unwrap_or_default();
        let (locked, widgets) = all.into_iter().partition(|w| w["locked"].as_bool() == Some(true));
        Ok(Variant { doc, widgets, locked, dir })
    }
    /// The whole document with the edited widgets (locked ones stay underneath).
    fn full(&self) -> Value {
        let mut d = self.doc.clone();
        d["widgets"] = Value::Array(self.locked.iter().chain(&self.widgets).cloned().collect());
        d
    }
}

#[derive(Default)]
pub struct Editor {
    init: bool,
    base: String,
    name: String,
    draft: bool,
    builtin_src: bool,
    vars: [Option<Variant>; 2],
    orient: usize,
    sel: Option<usize>,
    zoom: f32,
    grid: bool,
    carry: Vec2,
    tex: Option<egui::TextureHandle>,
    tex_size: (usize, usize),
    light: bool, // the picture is mostly bright: the grid is drawn dark
    renderer: Option<Renderer>,
    dirty: bool,
    last: Option<Instant>,
    note: String,
    loadable: Vec<String>,
    bg_open: bool,
    bg_thumbs: Option<((usize, usize), Vec<(egui::TextureHandle, String)>)>, // thumbnail and stored file name of each built-in background
    /// The Gallery asked for "Import theme": run it once the editor page is up.
    pub(crate) pending_import: bool,
    /// ...into a new draft, so a click on Save theme never overwrites the theme that happened to be open.
    pub(crate) import_new: bool,
}

/// ASCII, lower case, words joined by "-", without the portrait suffix.
pub(crate) fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let c = match c {
            'à' | 'á' | 'â' | 'ä' | 'À' | 'Â' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' => 'e',
            'î' | 'ï' | 'í' | 'Î' => 'i',
            'ô' | 'ö' | 'ó' | 'Ô' => 'o',
            'ù' | 'û' | 'ü' | 'ú' | 'Ù' => 'u',
            'ç' | 'Ç' => 'c',
            c => c,
        };
        if c.is_ascii_alphanumeric() { out.push(c.to_ascii_lowercase()) } else if !out.ends_with('-') { out.push('-') }
    }
    let out = out.trim_matches('-');
    let out = out.strip_suffix("-320x480").unwrap_or(out).trim_matches('-');
    if out.is_empty() { "custom-theme".into() } else { out.into() }
}

fn is_wall(w: &Value) -> bool { w["id"].as_str() == Some(WALL) }
fn kind(w: &Value) -> &str { w["type"].as_str().unwrap_or("") }

/// Where a widget sits on the canvas: (x, y, w, h). Text-like widgets have no size in the file: estimated from the font.
fn extent(w: &Value) -> Rect {
    let n = |k: &str, d: f64| w.get(k).and_then(Value::as_f64).unwrap_or(d) as f32;
    let (x, y) = (n("x", 0.0), n("y", 0.0));
    let (mut wd, mut ht) = (n("w", 0.0), n("h", 0.0));
    if wd <= 0.0 || ht <= 0.0 {
        if kind(w) == "icon" { let s = n("size", 48.0); wd = s; ht = s; } else {
            let fs = n("font_size", 16.0);
            let chars = w["text"].as_str().map_or(5, |t| t.chars().count()).max(5) as f32;
            wd = chars * fs * 0.55; ht = fs * 1.25;
        }
    }
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(wd.max(16.0), ht.max(16.0)))
}

fn resolve(palette: &Value, c: &str) -> Color32 {
    let c = match c.strip_prefix('@') { Some(n) => palette[n].as_str().unwrap_or("#ff00ff"), None => c };
    let h = c.trim_start_matches('#');
    let p = |i: usize, n: usize| u8::from_str_radix(h.get(i..i + n)?, 16).ok();
    let rgba = match h.len() {
        3 => (|| Some([p(0, 1)? * 17, p(1, 1)? * 17, p(2, 1)? * 17, 255]))(),
        6 => (|| Some([p(0, 2)?, p(2, 2)?, p(4, 2)?, 255]))(),
        8 => (|| Some([p(0, 2)?, p(2, 2)?, p(4, 2)?, p(6, 2)?]))(),
        _ => None,
    };
    rgba.map_or(SELECT, |v| Color32::from_rgba_unmultiplied(v[0], v[1], v[2], v[3]))
}

/// A new widget with the same defaults as the Python editor (only the keys it writes).
pub(crate) fn new_widget(kind: &str, widgets: &[Value], palette: &Value) -> Value {
    let mut n = 1;
    let id = loop {
        let id = format!("{kind}_{n}");
        if !widgets.iter().any(|w| w["id"].as_str() == Some(&id)) { break id; }
        n += 1;
    };
    let o = (40 + (widgets.len() % 8) * 16) as i64;
    let sensor = "cpu.load";
    let mut w = match kind {
        "rect" => json!({"w": 96, "h": 60, "color": if palette.get("card").is_some() { "@card" } else { "@accent" }, "radius": 12, "outline": "@accent", "outline_width": 1}),
        "clock" => json!({"format": "%H:%M", "font_size": 32, "color": "#ffffff"}),
        "metric" => json!({"sensor": sensor, "format": "{value:.0f}%", "font_size": 28, "color": "#ffffff"}),
        "gauge" => json!({"w": 96, "h": 96, "sensor": sensor, "background": "@track", "thickness": 8, "color": "#ffffff"}),
        "bar" => json!({"w": 140, "h": 14, "sensor": sensor, "background": "@track", "radius": 7, "color": "#ffffff"}),
        "graph" => json!({"w": 140, "h": 50, "sensor": sensor, "background": "@track", "color": "#ffffff"}),
        "text" => json!({"text": "Label", "font_size": 16, "color": "#ffffff"}),
        "icon" => json!({"icon": "cpu", "size": 48, "stroke": 2, "color": "#ffffff"}),
        "image" => json!({"w": 96, "h": 96, "src": "", "fit": "contain"}),
        _ => json!({"color": "#ffffff"}),
    };
    w["id"] = json!(id);
    w["type"] = json!(kind);
    w["x"] = json!(o);
    w["y"] = json!(o);
    w
}

// ---- property editors: each writes its key only when the user changes it ----

pub(crate) fn nums(ui: &mut egui::Ui, w: &mut Value, fields: &[(&str, &str, f64)], changed: &mut bool) {
    ui.horizontal(|ui| {
        for (key, label, default) in fields {
            let mut v = w.get(*key).and_then(Value::as_f64).unwrap_or(*default);
            if ui.add(egui::DragValue::new(&mut v).prefix(format!("{} ", tr(label))).speed(1.0)).changed() { w[*key] = json!(v.round() as i64); *changed = true; }
        }
    });
}

fn text_field(ui: &mut egui::Ui, w: &mut Value, label: &str, key: &str, changed: &mut bool) {
    field(ui, label, |ui| {
        let mut s = w.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        if ui.add(egui::TextEdit::singleline(&mut s).desired_width(ui.available_width())).changed() { w[key] = json!(s); *changed = true; }
    });
}

pub(crate) fn colour_field(ui: &mut egui::Ui, w: &mut Value, palette: &Value, label: &str, key: &str, changed: &mut bool) {
    field(ui, label, |ui| {
        ui.horizontal(|ui| {
            let mut s = w.get(key).and_then(Value::as_str).unwrap_or("").to_string();
            let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(5), resolve(palette, &s));
            ui.painter().rect_stroke(r, CornerRadius::same(5), Stroke::new(1.0, c_line()), StrokeKind::Inside);
            if ui.add(egui::TextEdit::singleline(&mut s).desired_width(ui.available_width())).changed() { w[key] = json!(s); *changed = true; }
        });
    });
}

pub(crate) fn choice_field(ui: &mut egui::Ui, w: &mut Value, label: &str, key: &str, options: &[String], changed: &mut bool) {
    field(ui, label, |ui| {
        let cur = w.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        egui::ComboBox::from_id_salt(format!("pick-{key}")).width(ui.available_width()).selected_text(cur.clone()).show_ui(ui, |ui| {
            for o in options { if ui.selectable_label(*o == cur, o).clicked() && *o != cur { w[key] = json!(o); *changed = true; } }
        });
    });
}

/// What the editor opens first: the applied theme if it is the user's own, otherwise a new theme on the blank
/// canvas. A built-in theme is never loaded for editing (as in v3).
fn start_theme(active: &str) -> (String, bool) {
    if Themes::is_custom(active.trim_end_matches("-320x480")) { (active.to_string(), false) } else { ("custom-blank-canvas".to_string(), true) }
}

impl Editor {
    fn refresh_list(&mut self) {
        self.loadable = Themes::find(None).names().into_iter().filter(|n| Themes::is_custom(n)).collect();
    }

    /// Gallery "Edit": open this theme (in the orientation the Gallery shows).
    pub(crate) fn edit(&mut self, name: &str, landscape: bool) {
        self.init = true;
        self.open(name, false);
        if !landscape && self.vars[1].is_some() { self.orient = 1; }
    }

    /// A theme was deleted: refresh the "Load theme" list and drop it if it is the one being edited.
    pub(crate) fn forget(&mut self, slug: &str) {
        self.refresh_list();
        if self.base == slug { self.init = false; }
    }

    /// Open a theme (both orientations). A built-in theme, or `draft`, starts a copy under a new name.
    pub(crate) fn open(&mut self, name: &str, draft: bool) {
        let themes = Themes::find(None);
        let base = name.trim_end_matches("-320x480").to_string();
        let land = match Variant::read(themes.folder(&base)) { Ok(v) => v, Err(e) => { self.note = e; return; } };
        let port = Variant::read(themes.folder(&format!("{base}-320x480"))).ok();
        self.builtin_src = !Themes::is_custom(&base);
        self.draft = draft || self.builtin_src;
        self.name = if draft { free_name(&format!("custom-{}", LocalTime::now().strftime("%Y%m%d")), |n| Themes::is_custom(n) || themes.is_builtin(n)) } else if self.builtin_src { format!("{base}-copy") } else { base.clone() };
        self.base = base;
        self.vars = [Some(land), port];
        self.orient = 0;
        self.sel = None;
        self.dirty = true;
        self.note.clear();
        self.refresh_list();
    }

    fn redraw(&mut self, ctx: &egui::Context, readings: &Readings, history: &History) {
        let Some(v) = self.vars[self.orient].as_ref() else { return };
        match Theme::from_value(&v.dir, &v.full()) {
            Ok(t) => {
                let r = self.renderer.get_or_insert_with(|| Renderer::new(t.clone()));
                r.theme = t;
                let rgb = r.render(readings, history, &LocalTime::now());
                let (w, h) = (r.theme.w as usize, r.theme.h as usize);
                self.light = is_light(&rgb);
                let img = egui::ColorImage::from_rgb([w, h], &rgb);
                self.tex_size = (w, h);
                match &mut self.tex {
                    Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                    None => self.tex = Some(ctx.load_texture("editor", img, egui::TextureOptions::LINEAR)),
                }
            }
            Err(e) => self.note = e,
        }
    }

    fn save(&mut self) -> Result<String, String> {
        let themes = Themes::find(None);
        let slug = slug(&self.name);
        let renamed = self.draft || slug != self.base;
        if themes.is_builtin(&slug) && (renamed || !Themes::is_custom(&slug)) {
            return Err(tr("Built-in themes cannot be changed. Give it another name to save a copy.").into());
        }
        if renamed && Themes::is_custom(&slug) { return Err(trf("A theme named “{slug}” already exists. Pick another name.", &[("slug", &slug)])); }
        let root = Themes::custom();
        for (i, v) in self.vars.iter_mut().enumerate() {
            let Some(v) = v else { continue };
            let dest = root.join(if i == 0 { slug.clone() } else { format!("{slug}-320x480") });
            std::fs::create_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
            if v.dir != dest { copy_assets(&v.dir, &dest); }
            let mut doc = v.full();
            if renamed { doc["name"] = json!(if i == 0 { slug.clone() } else { format!("{slug}-320x480") }); }
            let file = dest.join("theme.json");
            if file.is_file() { let _ = std::fs::copy(&file, dest.join("theme.json.bak")); }
            let tmp = dest.join("theme.json.tmp");
            let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())? + "\n";
            std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &file)).map_err(|e| format!("{}: {e}", file.display()))?;
            transfer::prune_pictures(&dest, &doc);
            v.dir = dest;
            v.doc = doc;
            v.doc["widgets"] = Value::Array(Vec::new());
        }
        self.base = slug.clone();
        self.name = slug.clone();
        self.draft = false;
        self.builtin_src = false;
        self.refresh_list();
        Ok(trf("Saved “{slug}” in the custom themes folder.", &[("slug", &slug)]))
    }
}

/// Where a picture comes from.
#[derive(Clone, Copy)]
enum Pic<'a> { Wallpaper, Box, Builtin(&'a str), Replace(usize) }

impl Editor {
    /// Pictures go into this orientation's folder, and only when it is a saved custom theme (built-in themes are never written).
    fn pic_dir(&self) -> Option<PathBuf> {
        let v = self.vars[self.orient].as_ref()?;
        (!self.draft && v.dir.starts_with(Themes::custom())).then(|| v.dir.clone())
    }

    /// Puts `src` under every other widget as the full-screen background picture; "" removes it.
    fn set_wall(&mut self, src: &str) {
        let (w, h) = self.tex_size;
        let Some(v) = self.vars[self.orient].as_mut() else { return };
        v.widgets.retain(|x| !is_wall(x));
        if !src.is_empty() { v.widgets.insert(0, json!({"id": WALL, "type": "image", "x": 0, "y": 0, "w": w, "h": h, "src": src, "fit": "cover"})); }
        self.sel = None;
        self.dirty = true;
    }

    /// True when a picture was put in place.
    fn use_picture(&mut self, how: Pic) -> bool {
        let (tw, th) = (self.tex_size.0 as u32, self.tex_size.1 as u32);
        if tw == 0 || th == 0 { return false; }
        let made = match how {
            Pic::Builtin(n) => transfer::background(n, tw, th).ok_or_else(|| n.to_string()),
            _ => {
                let Some(file) = filedlg::open(tr("Choose picture"), &[("PNG", "*.png")]) else { return false };
                transfer::read_picture_file(&file).map(|p| if matches!(how, Pic::Wallpaper) { transfer::cover(&p, tw, th) } else { transfer::shrink(p, tw.max(th)) })
            }
        };
        // A new or built-in copy has no folder yet: save it now (after the file is chosen, so cancelling writes nothing).
        if self.pic_dir().is_none() {
            match self.save() { Ok(m) => self.note = m, Err(e) => { self.note = e; return false; } }
        }
        let Some(dir) = self.pic_dir() else { return false };
        let stored = made.and_then(|p| transfer::store_picture(&dir, &p).map(|s| (s, p.w, p.h)));
        let (src, pw, ph) = match stored { Ok(s) => s, Err(e) => { self.note = trf("Could not use this picture: {reason}", &[("reason", &e)]); return false } };
        match how {
            Pic::Wallpaper | Pic::Builtin(_) => self.set_wall(&src),
            Pic::Box => {
                let Some(v) = self.vars[self.orient].as_mut() else { return false };
                let mut w = new_widget("image", &v.widgets, &v.doc["palette"]);
                let s = (160.0 / pw.max(ph) as f32).min(1.0); // a picture box starts at most 160 px wide, aspect kept
                w["src"] = json!(src);
                w["w"] = json!((pw as f32 * s).round().max(1.0) as i64);
                w["h"] = json!((ph as f32 * s).round().max(1.0) as i64);
                v.widgets.push(w);
                self.sel = Some(v.widgets.len() - 1);
            }
            Pic::Replace(i) => { if let Some(w) = self.vars[self.orient].as_mut().and_then(|v| v.widgets.get_mut(i)) { w["src"] = json!(src); } }
        }
        self.dirty = true;
        true
    }

    /// One file: a .zip when a widget uses pictures (theme.json + images/), otherwise plain .json. Current orientation.
    fn export_theme(&mut self) {
        let Some(v) = self.vars[self.orient].as_ref() else { return };
        let slug = slug(&self.name);
        let mut doc = v.full();
        doc["name"] = json!(slug);
        let zip = !transfer::used_pictures(doc["widgets"].as_array().map_or(&[], |a| a)).is_empty();
        let (ext, kind) = if zip { ("zip", ("ZIP", "*.zip")) } else { ("json", ("JSON", "*.json")) };
        let Some(to) = filedlg::save(tr("Export JSON"), &[kind], &format!("{slug}_custom.{ext}"), ext) else { return };
        let done = if zip { transfer::pack(&to, &doc, &v.dir).map(|_| ()) } else {
            serde_json::to_string_pretty(&doc).map_err(|e| e.to_string()).and_then(|t| std::fs::write(&to, t + "\n").map_err(|e| transfer::friendly_io(&e)))
        };
        self.note = match done {
            Ok(()) => trf("Theme exported to {path}", &[("path", &crate::about_page::pshown(&to))]),
            Err(e) => trf("Could not save {slug}: {reason}", &[("slug", &to.file_name().map_or_else(String::new, |n| n.to_string_lossy().into())), ("reason", &e)]),
        };
    }

    /// Takes the widgets and the palette of a .json or .zip into the current orientation; nothing is saved until "Save theme".
    fn import_theme(&mut self) {
        let Some(file) = filedlg::open(tr("Import JSON"), &[("Theme", "*.zip;*.json")]) else { return };
        self.import_file(&file);
    }

    fn import_file(&mut self, file: &std::path::Path) {
        let name = file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into());
        let zip = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"));
        // A new theme has no folder for the pictures yet: they go to a staging folder and move over once the theme is saved.
        let stage = (zip && self.pic_dir().is_none()).then(|| transfer::temp_dir_path("turmo-import"));
        let read = if zip { transfer::unpack(file, stage.clone().or_else(|| self.pic_dir()).as_deref()) } else {
            transfer::read_theme_json(file).map(|mut d| {
                for w in d["widgets"].as_array_mut().into_iter().flatten().filter(|w| w["type"] == "image") { w["src"] = json!(""); } // a bare .json carries no pictures
                (d, 0, 0)
            })
        };
        let drop_stage = || if let Some(s) = &stage { let _ = std::fs::remove_dir_all(s); };
        let (doc, kept, lost) = match read { Ok(r) => r, Err(e) => { drop_stage(); self.note = trf("Could not import {name}: {reason}", &[("name", &name), ("reason", &e)]); return } };
        if self.draft {
            let stem = file.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into());
            self.name = slug(doc["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&stem));
        }
        if let (Some(s), true) = (&stage, kept > 0) {
            match self.save() {
                Ok(_) => if let Some(dir) = self.pic_dir() { copy_assets(s, &dir); },
                Err(e) => { drop_stage(); self.note = trf("Could not import {name}: {reason}", &[("name", &name), ("reason", &e)]); return }
            }
        }
        drop_stage();
        let widgets: Vec<Value> = doc["widgets"].as_array().cloned().unwrap_or_default().into_iter().filter(|w| w["locked"] != true).collect();
        let Some(v) = self.vars[self.orient].as_mut() else { return };
        if doc["palette"].is_object() { v.doc["palette"] = doc["palette"].clone(); }
        let count = widgets.len();
        v.widgets = widgets;
        self.sel = None;
        self.dirty = true;
        self.note = trf("Imported {count} widgets from {name}. Click Save theme to keep them.", &[("count", &count.to_string()), ("name", &name)]);
        if lost > 0 { self.note += &format!(" · {} ({lost})", trf("Could not use this picture: {reason}", &[("reason", tr("The file is not valid."))])); }
    }

    fn backgrounds_dialog(&mut self, ctx: &egui::Context) {
        if !self.bg_open { return; }
        let (tw, th) = self.tex_size;
        if tw == 0 || th == 0 { self.bg_open = false; return; }
        if self.bg_thumbs.as_ref().is_none_or(|(s, _)| *s != (tw, th)) {
            let (dw, dh) = ((tw / 4).max(1) as u32, (th / 4).max(1) as u32);
            let thumbs = transfer::BACKGROUNDS.iter().filter_map(|n| transfer::background(n, tw as u32, th as u32)).map(|p| {
                let s = transfer::resample(&p, (0.0, 0.0, p.w as f32, p.h as f32), dw, dh);
                (ctx.load_texture("bg-thumb", egui::ColorImage::from_rgba_unmultiplied([dw as usize, dh as usize], &s.rgba), egui::TextureOptions::LINEAR), transfer::picture_name(&p))
            }).collect();
            self.bg_thumbs = Some(((tw, th), thumbs));
        }
        #[derive(Clone, Copy)]
        enum Act { Close, Wall(usize), Mine, Remove }
        let mut act = None;
        let thumbs = self.bg_thumbs.as_ref().map(|t| t.1.clone()).unwrap_or_default();
        let note = self.note.clone();
        let current = self.vars[self.orient].as_ref().and_then(|v| v.widgets.iter().find(|w| is_wall(w))).and_then(|w| w["src"].as_str()).map(|s| s.rsplit('/').next().unwrap_or(s).to_string());
        let m =egui::Modal::new(egui::Id::unique("backgrounds")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(egui::RichText::new(tr("Backgrounds")).size(16.0).strong());
            ui.add_space(8.0);
            let size = Vec2::new(110.0, 110.0 * th as f32 / tw as f32);
            for (r, chunk) in thumbs.chunks(3).enumerate() {
                ui.horizontal(|ui| {
                    for (c, (tex, file)) in chunk.iter().enumerate() {
                        let i = r * 3 + c;
                        let chosen = current.as_deref() == Some(file.as_str());
                        ui.vertical(|ui| {
                            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                            ui.painter().image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                            let lit = chosen || resp.hovered();
                            ui.painter().rect_stroke(rect, CornerRadius::same(2), Stroke::new(if lit { 2.0 } else { 1.0 }, if lit { c_cyan() } else { c_line() }), StrokeKind::Inside);
                            ui.add_sized([size.x, 16.0], egui::Label::new(egui::RichText::new(tr(transfer::BACKGROUNDS[i])).size(12.0).color(if chosen { c_cyan() } else { c_muted() })));
                            if resp.clicked() { act = Some(Act::Wall(i)); }
                        });
                    }
                });
            }
            ui.add_space(8.0);
            if !note.is_empty() { ui.label(egui::RichText::new(&note).size(12.0).color(c_muted())); ui.add_space(4.0); } // the page behind the dialog is hidden: say why nothing happened here
            ui.horizontal(|ui| {
                if small_btn(ui, "Your picture").clicked() { act = Some(Act::Mine); }
                if small_btn(ui, "Remove").clicked() { act = Some(Act::Remove); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if small_btn(ui, "Close").clicked() { act = Some(Act::Close); } });
            });
        });
        if act.is_none() && m.should_close() { act = Some(Act::Close); }
        let Some(act) = act else { return };
        self.note.clear();
        let done = match act {
            Act::Close => true,
            Act::Wall(i) => self.use_picture(Pic::Builtin(transfer::BACKGROUNDS[i])),
            Act::Mine => self.use_picture(Pic::Wallpaper),
            Act::Remove => { self.set_wall(""); true }
        };
        if done { self.bg_open = false; }
    }
}

/// `base`, or `base-2`, `base-3`... the first name `taken` does not know (a second new theme on the same day).
fn free_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..).map(|i| if i == 1 { base.to_string() } else { format!("{base}-{i}") }).find(|n| !taken(n)).unwrap_or_default()
}

fn copy_assets(from: &std::path::Path, to: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(from) else { return };
    for e in rd.flatten() {
        let (p, name) = (e.path(), e.file_name());
        if name == "theme.json" || name == "theme.json.bak" { continue; }
        if p.is_dir() { let d = to.join(&name); let _ = std::fs::create_dir_all(&d); copy_assets(&p, &d); } else { let _ = std::fs::copy(&p, to.join(&name)); }
    }
}

impl App {
    pub fn editor_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (readings, st, ..) = self.snapshot();
        let history = self.shared.lock().unwrap().history.clone();
        let mut sensors: Vec<String> = FALLBACK_SENSORS.iter().map(|s| s.to_string()).chain(readings.keys().cloned()).collect();
        sensors.sort();
        sensors.dedup();
        let ed = &mut self.editor;
        if !ed.init {
            ed.init = true;
            let (start, draft) = start_theme(&settings::alias(&st.theme));
            let forced = std::env::var("TURMO_EDITOR_THEME").ok(); // capture helper
            if let Some(n) = &forced { ed.open(n, false); } else { ed.open(&start, draft); }
            if (forced.is_some() || !st.orientation.eq_ignore_ascii_case("landscape")) && ed.vars[1].is_some() { ed.orient = 1; }
            if std::env::var_os("TURMO_EDITOR_LANDSCAPE").is_some() { ed.orient = 0; } // capture helper
        }
        if ed.dirty || ed.last.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            let t0 = Instant::now();
            ed.redraw(ctx, &readings, &history);
            let ms = t0.elapsed().as_millis();
            if ms > 40 { crate::guilog::line(&format!("editor: slow redraw {ms} ms ({} {})", ed.base, ed.orient)); }
            ed.dirty = false;
            ed.last = Some(Instant::now());
        }
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(tr("Theme Editor")).size(22.0).strong());
                ui.label(egui::RichText::new(tr("Drag widgets onto the canvas, then tune them.")).size(12.5).color(c_muted()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if btn(ui, true, "Save theme", "Write the theme to your custom themes folder", pal_primary(), 110.0) {
                    ed.note = match ed.save() { Ok(m) | Err(m) => m };
                }
                if btn(ui, true, "New theme", "Start from the blank canvas", pal_plain(), 100.0) { ed.open("custom-blank-canvas", true); }
                let mut pick = None;
                ui.scope(|ui| {
                    ui.spacing_mut().interact_size.y = BTN_BIG;
                    egui::ComboBox::from_id_salt("load-theme").selected_text(tr("Load theme")).width(110.0).show_ui(ui, |ui| {
                        if ed.loadable.is_empty() { ui.label(egui::RichText::new(tr("No custom theme yet.")).color(c_muted())); }
                        for n in &ed.loadable { if ui.selectable_label(*n == ed.base, n).clicked() { pick = Some(n.clone()); } }
                    });
                });
                if let Some(n) = pick { ed.open(&n, false); }
            });
        });
        if std::mem::take(&mut ed.pending_import) {
            if std::mem::take(&mut ed.import_new) {
                ed.open("custom-blank-canvas", true);
                if !st.orientation.eq_ignore_ascii_case("landscape") && ed.vars[1].is_some() { ed.orient = 1; }
            }
            ed.import_theme();
        }
        ed.backgrounds_dialog(ctx);
        if !ed.note.is_empty() { ui.label(egui::RichText::new(ed.note.clone()).size(12.0).color(c_muted())); }
        gap(ui);
        let (left_w, right_w, gx) = (230.0, 250.0, GAP);
        let centre_w = (ui.available_width() - left_w - right_w - 2.0 * gx).max(300.0);
        let h = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gx;
            ui.allocate_ui_with_layout(Vec2::new(left_w, h), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(left_w); ui.set_max_width(left_w); ed.left(ui); });
            ui.allocate_ui_with_layout(Vec2::new(centre_w, h), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(centre_w); ui.set_max_width(centre_w); ed.centre(ui, h); });
            ui.allocate_ui_with_layout(Vec2::new(right_w, h), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(right_w); ui.set_max_width(right_w); ed.right(ui, &sensors); });
        });
    }
}

impl Editor {
    fn left(&mut self, ui: &mut egui::Ui) {
        let palette = self.vars[self.orient].as_ref().map(|v| v.doc["palette"].clone()).unwrap_or(Value::Null);
        let mut add = None;
        let mut swap: Option<(usize, usize)> = None;
        let mut pick = None;
        let left_w_inner = 200.0;
        card_fill(ui, 0.0, |ui| {
            caption(ui, "WIDGETS");
            ui.add_space(4.0);
            for pair in TILES.chunks(2) {
                ui.columns(2, |c| {
                    for (i, (k, name, sub)) in pair.iter().enumerate() {
                        let (rect, resp) = c[i].allocate_exact_size(Vec2::new(c[i].available_width(), 32.0), Sense::click());
                        let resp = resp.on_hover_text(tr(sub));
                        let p = c[i].painter();
                        p.rect_filled(rect, CornerRadius::same(6), if resp.hovered() { c_line() } else { c_bg3() });
                        type_icon(p, Rect::from_center_size(Pos2::new(rect.min.x + 16.0, rect.center().y), Vec2::splat(16.0)), k, c_cyan());
                        let label = tr(name);
                        let mut fs = 13.0; // longer translations shrink to fit the tile
                        while fs > 10.5 && p.layout_no_wrap(label.to_string(), FontId::proportional(fs), c_text()).size().x > rect.width() - 36.0 { fs -= 0.5; }
                        p.text(Pos2::new(rect.min.x + 31.0, rect.center().y), egui::Align2::LEFT_CENTER, label, FontId::proportional(fs), c_text());
                        if resp.clicked() { add = Some(*k); }
                    }
                });
            }
            ui.add_space(10.0);
            let n = self.vars[self.orient].as_ref().map_or(0, |v| v.widgets.iter().filter(|w| !is_wall(w)).count());
            ui.label(egui::RichText::new(trf("IN THIS THEME ({n})", &[("n", &n.to_string())])).size(11.0).color(c_muted()).strong());
            ui.add_space(4.0);
            let list_h = (ui.available_height() - 4.0).max(80.0);
            egui::ScrollArea::vertical().max_height(list_h).max_width(left_w_inner).auto_shrink([false, false]).show(ui, |ui| {
                let Some(v) = self.vars[self.orient].as_ref() else { return };
                if n == 0 { ui.label(egui::RichText::new(tr("No widget yet. Click a tile above to add one.")).size(12.0).color(c_muted())); }
                for i in (0..v.widgets.len()).rev() {
                    let w = &v.widgets[i];
                    if is_wall(w) { continue; }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(BTN_SMALL), Sense::hover());
                        type_icon(ui.painter(), ir.shrink(5.0), kind(w), c_muted());
                        let label = w["id"].as_str().unwrap_or("?").to_string();
                        let b = egui::Button::selectable(self.sel == Some(i), egui::RichText::new(label).size(12.0)).min_size(Vec2::new(78.0, BTN_SMALL)).truncate();
                        if ui.add(b).on_hover_text(kind(w)).clicked() { pick = Some(i); }
                        if ui.add(egui::Button::new(egui::RichText::new("▲").size(10.0)).min_size(Vec2::splat(BTN_SMALL))).on_hover_text(tr("Move up")).clicked() && i + 1 < v.widgets.len() { swap = Some((i, i + 1)); }
                        if ui.add(egui::Button::new(egui::RichText::new("▼").size(10.0)).min_size(Vec2::splat(BTN_SMALL))).on_hover_text(tr("Move down")).clicked() && i > 0 && !is_wall(&v.widgets[i - 1]) { swap = Some((i, i - 1)); }
                    });
                }
            });
        });
        if let Some(i) = pick { self.sel = Some(i); }
        if let Some(k) = add {
            if let Some(v) = self.vars[self.orient].as_mut() {
                v.widgets.push(new_widget(k, &v.widgets, &palette));
                self.sel = Some(v.widgets.len() - 1);
                self.dirty = true;
            }
        }
        if let Some((a, b)) = swap {
            if let Some(v) = self.vars[self.orient].as_mut() { v.widgets.swap(a, b); }
            if self.sel == Some(a) { self.sel = Some(b); } else if self.sel == Some(b) { self.sel = Some(a); }
            self.dirty = true;
        }
    }

    fn centre(&mut self, ui: &mut egui::Ui, avail_h: f32) {
        let have = [self.vars[0].is_some(), self.vars[1].is_some()];
        let (w, h) = self.tex_size;
        // three toolbar rows of one height, centred; the picture takes what is left down to the bottom of the side cards
        const ROW_GAP: f32 = 8.0;
        let (fit_w, fit_h) = (ui.max_rect().width(), avail_h - 3.0 * (BTN_SMALL + ROW_GAP) - 2.0);
        let fit = fit_zoom(fit_w, fit_h, w, h); // zoom 0 = fit
        let shown = if self.zoom == 0.0 { fit } else { self.zoom };
        let row = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), BTN_SMALL), egui::Layout::left_to_right(egui::Align::Center), |ui| { ui.spacing_mut().item_spacing.x = 8.0; add(ui) });
        };
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        row(ui, &mut |ui| {
            let cur = if self.orient == 0 { "landscape" } else { "portrait" };
            if let Some(o) = segmented(ui, cur, &[("landscape", "Landscape"), ("portrait", "Portrait")]) {
                let i = usize::from(o == "portrait");
                crate::guilog::line(&format!("editor: {cur} -> {o} (have {have:?}, tex {w}x{h})"));
                if have[i] { self.orient = i; self.sel = None; self.dirty = true; self.zoom = 0.0; } else { self.note = trf("This theme has no {o} version.", &[("o", tr(&o))]); }
            }
            if chip(ui, "Grid", self.grid, 0.0) { self.grid = !self.grid; }
        });
        row(ui, &mut |ui| {
            ui.label(egui::RichText::new(tr("Zoom")).size(12.0).color(c_muted()));
            let mut z = shown;
            ui.spacing_mut().slider_width = 120.0;
            if ui.add(egui::Slider::new(&mut z, 0.3..=2.0).show_value(false)).changed() { self.zoom = z; }
            if small_btn(ui, "Fit").clicked() { self.zoom = 0.0; }
            ui.label(egui::RichText::new(format!("{w} × {h} · {:.0}%", shown * 100.0)).size(12.0).color(c_muted()));
        });
        row(ui, &mut |ui| {
            if small_btn(ui, "Backgrounds").clicked() { self.bg_open = true; self.note.clear(); }
            if small_btn(ui, "Picture box").clicked() { self.note.clear(); self.use_picture(Pic::Box); }
            if small_btn(ui, "Export JSON").clicked() { self.export_theme(); }
            if small_btn(ui, "Import JSON").clicked() { self.import_theme(); }
        });
        let Some(tex) = self.tex.clone() else { return };
        let zoom = if self.zoom == 0.0 { fit } else { self.zoom }.max(0.3);
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w as f32 * zoom, h as f32 * zoom), Sense::click_and_drag());
            let p = ui.painter_at(rect);
            p.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            let at = |x: f32, y: f32| Pos2::new(rect.min.x + x * zoom, rect.min.y + y * zoom);
            if self.grid {
                // thin lines every 20 px of the picture, on whole device pixels, stopping on its edges
                use egui::emath::GuiRounding;
                let tint = if self.light { Color32::from_black_alpha(50) } else { Color32::from_white_alpha(40) };
                let (ppp, line) = (ui.ctx().pixels_per_point(), Stroke::new(1.0, tint));
                for gx in (20..w).step_by(20) { let x = at(gx as f32, 0.0).x.round_to_pixel_center(ppp); p.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)], line); }
                for gy in (20..h).step_by(20) { let y = at(0.0, gy as f32).y.round_to_pixel_center(ppp); p.line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)], line); }
            }
            let Some(v) = self.vars[self.orient].as_mut() else { return };
            if resp.drag_started() || resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let (x, y) = ((pos.x - rect.min.x) / zoom, (pos.y - rect.min.y) / zoom);
                    self.sel = (0..v.widgets.len()).rev().find(|&i| !is_wall(&v.widgets[i]) && extent(&v.widgets[i]).contains(Pos2::new(x, y)));
                    self.carry = Vec2::ZERO;
                }
            }
            if resp.dragged() {
                if let Some(i) = self.sel.filter(|&i| i < v.widgets.len()) {
                    self.carry += resp.drag_delta() / zoom;
                    let (dx, dy) = (self.carry.x.trunc(), self.carry.y.trunc());
                    if dx != 0.0 || dy != 0.0 {
                        self.carry -= Vec2::new(dx, dy);
                        let wd = &mut v.widgets[i];
                        let (x, y) = (wd["x"].as_f64().unwrap_or(0.0), wd["y"].as_f64().unwrap_or(0.0));
                        wd["x"] = json!((x + dx as f64).round() as i64);
                        wd["y"] = json!((y + dy as f64).round() as i64);
                        self.dirty = true;
                    }
                }
            }
            if let Some(wd) = self.sel.and_then(|i| v.widgets.get(i)) {
                let e = extent(wd);
                let (a, b) = (at(e.min.x, e.min.y), at(e.max.x, e.max.y));
                let pts = [a, Pos2::new(b.x, a.y), b, Pos2::new(a.x, b.y), a];
                p.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.5, SELECT), 5.0, 3.0));
                p.text(Pos2::new(a.x, (a.y - 3.0).max(rect.min.y + 8.0)), egui::Align2::LEFT_BOTTOM, wd["id"].as_str().unwrap_or(""), FontId::proportional(11.0), SELECT);
            }
        }));
    }

    fn right(&mut self, ui: &mut egui::Ui, sensors: &[String]) {
        let mut changed = false;
        let mut choose = false;
        let mut action = None;
        let sel = self.sel;
        card_fill(ui, 0.0, |ui| {
            caption(ui, "THEME NAME");
            ui.add_space(2.0);
            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(ui.available_width()).hint_text("custom-theme"));
            let slug = slug(&self.name);
            let hint = trf(if self.draft { "New theme: saved as “{slug}”." } else { "Saved as “{slug}”." }, &[("slug", &slug)]);
            ui.label(egui::RichText::new(hint).size(11.5).color(c_dim()));
            ui.add_space(8.0);
            caption(ui, "PROPERTIES");
            let palette = self.vars[self.orient].as_ref().map(|v| v.doc["palette"].clone()).unwrap_or(Value::Null);
            let w = sel.and_then(|i| self.vars[self.orient].as_mut().and_then(|v| v.widgets.get_mut(i)));
            let Some(w) = w else {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(tr("Select a widget on the canvas or in the list to edit it.")).size(12.0).color(c_muted()));
                return;
            };
            egui::ScrollArea::vertical().max_height((ui.available_height() - 50.0).max(120.0)).auto_shrink([false, false]).show(ui, |ui| {
                let t = kind(w).to_string();
                ui.label(egui::RichText::new(&t).size(12.0).color(c_muted()));
                text_field(ui, w, "ID", "id", &mut changed);
                field(ui, "Position", |ui| nums(ui, w, &[("x", "X", 0.0), ("y", "Y", 0.0)], &mut changed));
                if ["rect", "gauge", "bar", "graph", "image"].contains(&t.as_str()) || w.get("w").is_some() {
                    field(ui, "Size", |ui| nums(ui, w, &[("w", "W", 0.0), ("h", "H", 0.0)], &mut changed));
                }
                if ["gauge", "metric", "graph", "bar"].contains(&t.as_str()) { choice_field(ui, w, "Sensor", "sensor", sensors, &mut changed); }
                if ["clock", "metric"].contains(&t.as_str()) { text_field(ui, w, "Format", "format", &mut changed); }
                if t == "text" { text_field(ui, w, "Text", "text", &mut changed); }
                if ["clock", "metric", "text"].contains(&t.as_str()) {
                    field(ui, "Font size", |ui| nums(ui, w, &[("font_size", "Size", 16.0)], &mut changed));
                    choice_field(ui, w, "Align", "align", &["left".into(), "center".into(), "right".into()], &mut changed);
                }
                if t != "image" { colour_field(ui, w, &palette, "Colour", "color", &mut changed); }
                if ["gauge", "bar", "graph"].contains(&t.as_str()) { colour_field(ui, w, &palette, "Background", "background", &mut changed); }
                if t == "gauge" { field(ui, "Thickness", |ui| nums(ui, w, &[("thickness", "px", 8.0)], &mut changed)); }
                if t == "icon" {
                    text_field(ui, w, "Icon", "icon", &mut changed);
                    field(ui, "Size and stroke", |ui| nums(ui, w, &[("size", "Size", 48.0), ("stroke", "Stroke", 2.0)], &mut changed));
                }
                if t == "rect" || t == "bar" { field(ui, "Corner radius", |ui| nums(ui, w, &[("radius", "px", 0.0)], &mut changed)); }
                if t == "rect" {
                    colour_field(ui, w, &palette, "Outline", "outline", &mut changed);
                    field(ui, "Outline width", |ui| nums(ui, w, &[("outline_width", "px", 0.0)], &mut changed));
                }
                if t == "image" {
                    field(ui, "Picture file", |ui| {
                        ui.horizontal(|ui| {
                            if small_btn(ui, "Choose picture").clicked() { choose = true; }
                            ui.add(egui::Label::new(egui::RichText::new(w["src"].as_str().unwrap_or("")).size(11.5).color(c_muted())).truncate());
                        });
                    });
                    choice_field(ui, w, "Fit", "fit", &["contain".into(), "cover".into(), "stretch".into()], &mut changed);
                }
            });
            ui.add_space(6.0);
            ui.columns(2, |c| {
                if button(&mut c[0], true, "Duplicate", "Copy this widget", false) { action = Some(true); }
                let wd = c[1].available_width();
                if btn(&mut c[1], true, "Delete", "Remove this widget", pal_danger(), wd) { action = Some(false); }
            });
        });
        if changed { self.dirty = true; }
        let Some(i) = sel else { return };
        if choose { self.use_picture(Pic::Replace(i)); }
        let Some(v) = self.vars[self.orient].as_mut() else { return };
        match action {
            Some(true) if i < v.widgets.len() => {
                let mut c = v.widgets[i].clone();
                let base = c["id"].as_str().unwrap_or("widget").to_string();
                let mut id = format!("{base}_copy");
                let mut n = 2;
                while v.widgets.iter().any(|w| w["id"].as_str() == Some(&id)) { id = format!("{base}_copy{n}"); n += 1; }
                c["id"] = json!(id);
                for k in ["x", "y"] { if let Some(p) = c[k].as_f64() { c[k] = json!(p as i64 + 16); } }
                v.widgets.insert(i + 1, c);
                self.sel = Some(i + 1);
                self.dirty = true;
            }
            Some(false) if i < v.widgets.len() => { v.widgets.remove(i); self.sel = None; self.dirty = true; }
            _ => {}
        }
    }
}

/// Mean brightness of an RGB buffer (every 16th pixel) is above half.
fn is_light(rgb: &[u8]) -> bool {
    let px: Vec<&[u8]> = rgb.chunks_exact(3).step_by(16).collect();
    !px.is_empty() && px.iter().map(|p| (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000).sum::<u32>() / px.len() as u32 > 127
}

/// Zoom that fits a `w`×`h` picture in the box, kept inside the slider's range; 1.0 while there is no picture.
fn fit_zoom(box_w: f32, box_h: f32, w: usize, h: usize) -> f32 {
    if w == 0 || h == 0 { return 1.0; }
    (box_w / w as f32).min(box_h / h as f32).clamp(0.3, 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_picture_is_detected() {
        assert!(is_light(&[255; 300]));
        assert!(!is_light(&[0; 300]));
        assert!(!is_light(&[]));
    }

    #[test]
    fn fit_zoom_stays_in_range_and_inside_the_box() {
        assert_eq!(fit_zoom(366.0, 500.0, 480, 320), 366.0 / 480.0); // width limits
        assert_eq!(fit_zoom(1000.0, 300.0, 480, 320), 300.0 / 320.0); // height limits
        assert_eq!(fit_zoom(5000.0, 5000.0, 480, 320), 2.0);
        assert_eq!(fit_zoom(10.0, 10.0, 480, 320), 0.3);
        assert_eq!(fit_zoom(366.0, 500.0, 0, 0), 1.0);
        assert_eq!(fit_zoom(366.0, 500.0, 480, 0), 1.0);
    }

    #[test]
    fn slug_folds_and_strips() {
        assert_eq!(slug("Mon Thème  Été!"), "mon-theme-ete");
        assert_eq!(slug("neon-320x480"), "neon");
        assert_eq!(slug("  ---  "), "custom-theme");
    }

    #[test]
    fn new_widgets_have_unique_ids_and_defaults() {
        let pal = json!({"card": "#111111"});
        let mut ws = Vec::new();
        for _ in 0..2 { let w = new_widget("gauge", &ws, &pal); ws.push(w); }
        assert_eq!(ws[0]["id"], "gauge_1");
        assert_eq!(ws[1]["id"], "gauge_2");
        assert_eq!(ws[1]["x"], 56);
        assert_eq!(ws[0]["thickness"], 8);
        assert_eq!(new_widget("rect", &ws, &pal)["color"], "@card");
        assert_eq!(new_widget("rect", &ws, &json!({}))["color"], "@accent");
    }

    #[test]
    fn unknown_keys_survive_and_locked_stay_under() {
        let dir = std::env::temp_dir().join(format!("turmo-ed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let doc = json!({"display": {"width": 480, "height": 320}, "widgets": [
            {"id": "lock", "type": "rect", "locked": true, "w": 5, "h": 5},
            {"id": "a", "type": "icon", "icon": "cpu", "glow": 0.4, "x": 3, "y": 4}]});
        std::fs::write(dir.join("theme.json"), doc.to_string()).unwrap();
        let mut v = Variant::read(dir.clone()).unwrap();
        assert_eq!((v.locked.len(), v.widgets.len()), (1, 1));
        v.widgets[0]["x"] = json!(9);
        let full = v.full();
        assert_eq!(full["widgets"][0]["id"], "lock");
        assert_eq!(full["widgets"][1]["glow"], 0.4);
        assert_eq!(full["widgets"][1]["x"], 9);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn save_copies_a_built_in_theme_and_refuses_its_name() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("turmo-ed-save-{}", std::process::id()));
        let builtin = root.join("themes");
        std::fs::create_dir_all(builtin.join("base-theme")).unwrap();
        std::fs::write(builtin.join("base-theme").join("theme.json"), json!({"name": "base-theme", "display": {"width": 480, "height": 320}, "palette": {"accent": "#13e5d7"}, "widgets": []}).to_string()).unwrap();
        std::fs::write(builtin.join("base-theme").join("pic.png"), b"x").unwrap();
        unsafe { std::env::set_var("APPDATA", root.join("appdata")); std::env::set_var("TURMO_THEMES", &builtin); }
        let mut ed = Editor::default();
        ed.open("base-theme", false);
        assert!(ed.draft && ed.name == "base-theme-copy");
        let v = ed.vars[0].as_mut().unwrap();
        let w = new_widget("text", &v.widgets, &v.doc["palette"]);
        v.widgets.push(w);
        ed.name = "base-theme".into();
        assert!(ed.save().unwrap_err().starts_with("Built-in"));
        ed.name = "Mon Copie".into();
        assert!(ed.save().is_ok());
        let dest = Themes::custom().join("mon-copie");
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(dest.join("theme.json")).unwrap()).unwrap();
        assert_eq!((saved["name"].as_str(), saved["widgets"][0]["id"].as_str()), (Some("mon-copie"), Some("text_1")));
        assert!(dest.join("pic.png").is_file());
        assert!(!ed.draft && ed.base == "mon-copie");
        assert!(ed.save().is_ok() && dest.join("theme.json.bak").is_file());
        assert_eq!(start_theme("base-theme"), ("custom-blank-canvas".to_string(), true));
        assert_eq!(start_theme("mon-copie-320x480"), ("mon-copie-320x480".to_string(), false));
        let mut other = Editor::default();
        other.open("base-theme", false);
        other.name = "mon-copie".into();
        assert!(other.save().unwrap_err().contains("already exists"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_second_new_theme_of_the_day_gets_a_free_name() {
        let taken = ["custom-20261214", "custom-20261214-2"];
        assert_eq!(free_name("custom-20261214", |_| false), "custom-20261214");
        assert_eq!(free_name("custom-20261214", |n| taken.contains(&n)), "custom-20261214-3");
        assert_eq!(free_name("x", |_| false), "x");
    }

    #[test]
    fn importing_a_theme_with_pictures_into_a_new_theme_saves_it_first() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("turmo-ed-imp-{}", std::process::id()));
        let builtin = root.join("themes");
        std::fs::create_dir_all(builtin.join("base-theme")).unwrap();
        std::fs::write(builtin.join("base-theme").join("theme.json"), json!({"name": "base-theme", "display": {"width": 480, "height": 320}, "widgets": []}).to_string()).unwrap();
        unsafe { std::env::set_var("APPDATA", root.join("appdata")); std::env::set_var("TURMO_THEMES", &builtin); }
        let (src, zip) = (root.join("src"), root.join("pack.zip"));
        let rel = transfer::store_picture(&src, &transfer::Picture { w: 4, h: 3, rgba: vec![200; 48] }).unwrap();
        let doc = json!({"name": "Pack One", "widgets": [{"id": "image_1", "type": "image", "src": rel, "x": 0, "y": 0, "w": 4, "h": 3}]});
        transfer::pack(&zip, &doc, &src).unwrap();
        let mut ed = Editor::default();
        ed.open("base-theme", true); // a new theme: no folder yet, as after Gallery > Import theme
        assert!(ed.pic_dir().is_none());
        ed.import_file(&zip);
        assert!(!ed.draft && ed.name == "pack-one", "{}", ed.note);
        let dir = ed.pic_dir().expect("saved custom theme");
        let w = &ed.vars[0].as_ref().unwrap().widgets[0];
        assert!(dir.join(w["src"].as_str().unwrap()).is_file(), "the picture came along: {w}");
        // a picture no widget uses any more goes at the next save; one that is used stays
        let used = w["src"].as_str().unwrap().to_string();
        let orphan = transfer::store_picture(&dir, &transfer::Picture { w: 2, h: 2, rgba: vec![9; 16] }).unwrap();
        assert!(ed.save().is_ok());
        assert!(dir.join(&used).is_file() && !dir.join(&orphan).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_background_needs_a_saved_theme_then_sits_under_the_widgets() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("turmo-ed-bg-{}", std::process::id()));
        let builtin = root.join("themes");
        std::fs::create_dir_all(builtin.join("base-theme")).unwrap();
        std::fs::write(builtin.join("base-theme").join("theme.json"), json!({"name": "base-theme", "display": {"width": 480, "height": 320}, "widgets": [{"id": "bg", "type": "image", "src": "bg.png", "locked": true}]}).to_string()).unwrap();
        unsafe { std::env::set_var("APPDATA", root.join("appdata")); std::env::set_var("TURMO_THEMES", &builtin); }
        let mut ed = Editor::default();
        ed.open("base-theme", false);
        ed.tex_size = (480, 320);
        assert!(ed.pic_dir().is_none());
        ed.name = "base-theme".into();
        assert!(!ed.use_picture(Pic::Builtin("Grid"))); // the name of a built-in theme cannot be saved: nothing is written
        assert!(ed.note.starts_with("Built-in") && ed.pic_dir().is_none());
        ed.name = "with-bg".into();
        assert!(ed.use_picture(Pic::Builtin("Grid")) && !ed.draft); // a copy is saved first, then gets its picture
        let dir = ed.pic_dir().expect("saved custom theme");
        ed.set_wall("");
        let w = new_widget("text", &[], &Value::Null);
        ed.vars[0].as_mut().unwrap().widgets.push(w);
        assert!(ed.use_picture(Pic::Builtin("Grid")));
        let v = ed.vars[0].as_ref().unwrap();
        assert!(is_wall(&v.widgets[0]) && v.widgets.len() == 2);
        let src = v.widgets[0]["src"].as_str().unwrap().to_string();
        assert!(dir.join(&src).is_file());
        assert!(src.ends_with(&transfer::picture_name(&transfer::background("Grid", 480, 320).unwrap()))); // the dialog finds the chosen thumbnail by this name
        assert!(ed.use_picture(Pic::Builtin("Dots"))); // replaces, never stacks
        assert_eq!(ed.vars[0].as_ref().unwrap().widgets.iter().filter(|w| is_wall(w)).count(), 1);
        ed.set_wall("");
        assert_eq!(ed.vars[0].as_ref().unwrap().widgets.len(), 1);
        assert_eq!(ed.vars[0].as_ref().unwrap().locked.len(), 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn every_theme_renders_in_both_orientations_after_a_switch() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::path::Path::new(r"C:\turmo-build\v4\run\themes");
        if !dir.is_dir() { return; }
        unsafe { std::env::set_var("TURMO_THEMES", dir); }
        let ctx = egui::Context::default();
        let (readings, history) = (Readings::default(), History::default());
        let mut n = 0;
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.ends_with("-320x480") { continue; }
            let mut ed = Editor::default();
            ed.open(&name, false);
            for o in [0usize, 1, 0, 1] {
                if ed.vars[o].is_none() { continue; }
                ed.orient = o;
                ed.redraw(&ctx, &readings, &history);
                assert!(ed.note.is_empty(), "{name} orient {o}: {}", ed.note);
                assert_eq!(ed.tex_size, if o == 0 { (480, 320) } else { (320, 480) }, "{name}");
                n += 1;
            }
        }
        assert!(n > 50, "only {n} renders");
    }
}
