//! Gallery page: the theme cards, drawn by the Rust renderer with the live readings (the Python GUI ships PNGs).
use super::*;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const CATEGORIES: [&str; 9] = ["All", "Neon", "Clean", "HUD", "Terminal", "Light", "Tech", "Gaming", "Custom"];

/// Official themes and their category (gui_design.THEME_CATEGORIES); any other folder is the user's own.
const OFFICIAL: [(&str, &str); 57] = [
("amber-console", "Terminal"),
("amber-hifi", "HUD"),
("bauhaus", "Light"),
("block-stack", "Gaming"),
("blue-files", "Terminal"),
("blueprint", "Tech"),
("boot-log", "Terminal"),
("boss-fight", "Gaming"),
("chalkboard", "Tech"),
("clean-white", "Light"),
("core-city", "Neon"),
("core-matrix", "Tech"),
("custom-blank-canvas", "Custom"),
("cyberpunk-neon", "Neon"),
("daily-silicon", "Light"),
("deep-sonar", "HUD"),
("departures", "Clean"),
("dot-grid", "Clean"),
("e-paper", "Light"),
("elements", "Tech"),
("fish-tank", "Gaming"),
("flight-deck", "HUD"),
("futuristic-hud", "HUD"),
("hairline", "Clean"),
("hardware-dashboard", "HUD"),
("herbarium", "Light"),
("hero-sheet", "Gaming"),
("liftoff", "Gaming"),
("light-tubes", "Neon"),
("liquid-loop", "Tech"),
("matrix-terminal", "Terminal"),
("mech", "HUD"),
("minimal-dark", "Clean"),
("mixtape", "Clean"),
("neon-sign", "Neon"),
("orbit", "HUD"),
("pixel-pet", "Gaming"),
("plasma-rings", "Neon"),
("punch-card", "Terminal"),
("quiet-sky", "Clean"),
("quiet-station", "Clean"),
("receipt", "Light"),
("redline", "Gaming"),
("rgb-gaming", "Neon"),
("scope-3000", "Terminal"),
("server-rack", "Tech"),
("silicon-lab", "Tech"),
("silicon-metro", "Light"),
("storm-core", "Neon"),
("sunset-drive", "Neon"),
("swiss-poster", "Clean"),
("task-bars", "Terminal"),
("teletext", "Terminal"),
("the-hive", "Tech"),
("versus", "Gaming"),
("visor", "HUD"),
("zen-garden", "Light")
];

fn category(slug: &str, declared: Option<&str>) -> String {
    if let Some((_, c)) = OFFICIAL.iter().find(|(s, _)| *s == slug) { return c.to_string(); }
    CATEGORIES[1..].iter().find(|c| c.eq_ignore_ascii_case(declared.unwrap_or("").trim())).map_or("Custom", |c| c).to_string()
}

pub(crate) struct Meta { pub name: String, description: String, pub accent: Color32, pub bg: Color32, declared: Option<String> }

type Thumb = (String, usize, usize, Vec<u8>);

#[derive(Default)]
pub struct Gallery {
    /// Set on every page change: the next Gallery draw starts scrolled to the top.
    pub fresh: bool,
    category: usize,
    query: String,
    pub(crate) meta: HashMap<String, Meta>,
    pub(crate) names: Vec<String>,
    order: Vec<String>,
    tex: HashMap<String, egui::TextureHandle>,
    inbox: Arc<Mutex<Vec<Thumb>>>,
    generation: Arc<AtomicU64>,
    started_for: Option<bool>,
    open: HashSet<String>,
    chosen: Option<(String, Instant)>,
    confirm: Option<String>,
}

fn color_of(v: &Value, key: &str, d: Color32) -> Color32 {
    v["palette"][key].as_str().and_then(|s| s.trim_start_matches('#').get(..6)).and_then(|s| u32::from_str_radix(s, 16).ok()).map_or(d, hex)
}

/// 2x2 box filter: a 480x320 frame becomes a 240x160 card picture, smoother than letting the GPU shrink it.
fn half(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    let (nw, nh) = (w / 2, h / 2);
    let mut out = Vec::with_capacity(nw * nh * 3);
    for y in 0..nh { for x in 0..nw { for c in 0..3 {
        let at = |dx: usize, dy: usize| rgb[((y * 2 + dy) * w + x * 2 + dx) * 3 + c] as u32;
        out.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4) as u8);
    } } }
    out
}

fn render_all(shared: Arc<Mutex<Shared>>, inbox: Arc<Mutex<Vec<Thumb>>>, generation: Arc<AtomicU64>, mine: u64, landscape: bool, ctx: egui::Context, names: Vec<String>) {
    for _ in 0..30 { if !shared.lock().unwrap().readings.is_empty() { break; } std::thread::sleep(Duration::from_millis(100)); }
    let (readings, history) = { let g = shared.lock().unwrap(); (g.readings.clone(), g.history.clone()) };
    let themes = Themes::find(None);
    for slug in names {
        if generation.load(Ordering::SeqCst) != mine { return; }
        let Ok(t) = themes.load(&themes.live_dir(&slug, landscape)) else { continue };
        let mut r = Renderer::new(t);
        let rgb = r.render(&readings, &history, &turmo_monitor::render::LocalTime::now());
        let (w, h) = (r.theme.w as usize, r.theme.h as usize);
        inbox.lock().unwrap().push((slug, w / 2, h / 2, half(w, h, &rgb)));
        ctx.request_repaint();
    }
}

/// The folders of a custom theme (landscape and portrait). Refuses a name that could leave the custom folder.
fn victims(root: &Path, slug: &str) -> Result<Vec<PathBuf>, String> {
    if slug.is_empty() || slug.starts_with('.') || slug.contains(['/', '\\', ':']) { return Err(trf("“{slug}” is not a custom theme name.", &[("slug", slug)])); }
    let v: Vec<PathBuf> = [slug.to_string(), format!("{slug}-320x480")].iter().map(|n| root.join(n)).filter(|p| p.join("theme.json").is_file()).collect();
    if v.is_empty() { Err(trf("“{slug}” is not in your custom themes folder.", &[("slug", slug)])) } else { Ok(v) }
}

#[repr(C)]
struct ShFileOp { hwnd: isize, func: u32, from: *const u16, to: *const u16, flags: u16, aborted: i32, mappings: *mut core::ffi::c_void, title: *const u16 }
#[link(name = "shell32")]
unsafe extern "system" { fn SHFileOperationW(op: *mut ShFileOp) -> i32; }

/// Send folders to the Recycle Bin (nothing is erased for good): FO_DELETE + ALLOWUNDO, no prompt, no progress, no error box.
fn recycle(paths: &[PathBuf]) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let mut wide: Vec<u16> = Vec::new();
    for p in paths { wide.extend(p.as_os_str().encode_wide()); wide.push(0); }
    wide.push(0);
    let mut op = ShFileOp { hwnd: 0, func: 3, from: wide.as_ptr(), to: std::ptr::null(), flags: 0x40 | 0x10 | 0x4 | 0x400, aborted: 0, mappings: std::ptr::null_mut(), title: std::ptr::null() };
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 || op.aborted != 0 { Err(trf("Could not move the theme to the Recycle Bin (code {code}).", &[("code", &format!("{rc:#x}"))])) } else { Ok(()) }
}

impl Gallery {
    pub(crate) fn load_meta(&mut self) {
        let themes = Themes::find(None);
        self.names = themes.names().into_iter().filter(|n| n != "minimal").collect();
        self.meta.clear();
        for n in &self.names {
            let v: Value = std::fs::read_to_string(themes.folder(n).join("theme.json")).ok()
                .and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null);
            self.meta.insert(n.clone(), Meta {
                name: v["name"].as_str().unwrap_or(n).to_string(), description: v["description"].as_str().unwrap_or("").to_string(),
                accent: color_of(&v, "accent", c_cyan()), bg: color_of(&v, "bg", c_bg1()), declared: v["category"].as_str().map(String::from),
            });
        }
        let raw: Value = std::fs::read_to_string(settings::path()).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null);
        self.order = raw["theme_order"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    }

    /// Saved order first, then the others alphabetically; filtered by category and search text.
    pub(crate) fn ordered(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for s in self.order.iter().chain(&self.names) { if self.names.contains(s) && !v.contains(s) { v.push(s.clone()); } }
        v
    }

    fn shown(&self) -> Vec<String> {
        let v = self.ordered();
        let q = self.query.trim().to_lowercase();
        v.into_iter().filter(|s| {
            let m = &self.meta[s];
            (self.category == 0 || category(s, m.declared.as_deref()) == CATEGORIES[self.category])
                && (q.is_empty() || s.to_lowercase().contains(&q) || m.name.to_lowercase().contains(&q))
        }).collect()
    }
}

impl App {
    pub fn gallery_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let st = self.shared.lock().unwrap().settings.clone();
        let landscape = !st.orientation.eq_ignore_ascii_case("portrait");
        if self.gallery.names.is_empty() { self.gallery.load_meta(); }
        // thumbnails of the orientation in use: drawn again, in the background, when it changes
        if self.gallery.started_for != Some(landscape) {
            let gl = &mut self.gallery;
            let mine = gl.generation.fetch_add(1, Ordering::SeqCst) + 1;
            gl.tex.clear();
            gl.inbox.lock().unwrap().clear();
            gl.started_for = Some(landscape);
            let order = gl.ordered();
            let (sh, ib, gn, c) = (self.shared.clone(), gl.inbox.clone(), gl.generation.clone(), ctx.clone());
            std::thread::spawn(move || render_all(sh, ib, gn, mine, landscape, c, order));
        }
        let arrived: Vec<Thumb> = std::mem::take(&mut *self.gallery.inbox.lock().unwrap());
        for (slug, w, h, rgb) in arrived {
            self.gallery.tex.insert(slug.clone(), ctx.load_texture(format!("g-{slug}"), egui::ColorImage::from_rgb([w, h], &rgb), egui::TextureOptions::LINEAR));
        }
        let active = match &self.gallery.chosen {
            Some((s, t)) if t.elapsed() < Duration::from_millis(1500) => s.clone(),
            _ => settings::alias(&st.theme),
        };
        let note = self.note.lock().unwrap().clone();

        ui.horizontal_top(|ui| {
            ui.vertical(|ui| header(ui, "Theme gallery", "Pick or customise the look of the 3.5″ display."));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let cur = if landscape { "landscape" } else { "portrait" };
                if let Some(v) = segmented_big(ui, cur, &[("portrait", "Portrait"), ("landscape", "Landscape")]) { self.save("orientation", json!(v)); }
            });
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.gallery.query).hint_text(tr("🔍  Search themes…")).desired_width(240.0).margin(Margin::symmetric(10, 7)));
            ui.add_space(8.0);
            for (i, c) in CATEGORIES.iter().enumerate() {
                if chip(ui, c, self.gallery.category == i, 0.0) { self.gallery.category = i; }
            }
        });
        // own line, cut to the page width: beside the chips it pushed the whole page wider than the window
        // the line is always there, so the grid does not jump when a note appears
        ui.add(egui::Label::new(egui::RichText::new(if note.is_empty() { " " } else { &note }).size(12.0).color(c_muted())).truncate());
        ui.add_space(4.0);

        let shown = self.gallery.shown();
        if shown.is_empty() { ui.label(egui::RichText::new(tr("No theme matches.")).color(c_muted())); }
        let gx = GAP;
        let (mut applied, mut edit, mut ask): (Option<String>, Option<String>, Option<String>) = (None, None, None);
        // The only scrolling page; it opens at the top every time (the offset is not kept between pages).
        let mut scroll = egui::ScrollArea::vertical().id_salt("gallery-scroll").auto_shrink([false, false]);
        if std::mem::take(&mut self.gallery.fresh) { scroll = scroll.vertical_scroll_offset(0.0); }
        scroll.show(ui, |ui| {
            // measured inside the scroll area, so the scroll bar's width is already taken off
            let avail = ui.available_width();
            let (cols, card_w) = card_columns(avail, gx);
            for row in shown.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gx;
                    for slug in row {
                        let on = *slug == active;
                        let m = &self.gallery.meta[slug];
                        let tex = self.gallery.tex.get(slug);
                        let open = self.gallery.open.contains(slug);
                        let mut toggle = false;
                        ui.vertical(|ui| {
                            ui.set_width(card_w);
                            egui::Frame::new().fill(c_bg2()).stroke(Stroke::new(if on { 2.0 } else { 1.0 }, if on { c_cyan() } else { c_line() }))
                                .corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(if on { 10 } else { 11 })).show(ui, |ui| { // margin + stroke = 12 on both: every card is exactly card_w wide
                                    ui.set_width(card_w - 24.0);
                                    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 150.0), Sense::hover());
                                    match tex {
                                        Some(t) => {
                                            let s = t.resolution_vec2();
                                            let k = (rect.width() / s.x).min(rect.height() / s.y);
                                            let r = Rect::from_center_size(rect.center(), s * k);
                                            ui.painter().image(t.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                        }
                                        None => { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, tr("Rendering…"), FontId::proportional(12.0), c_dim()); }
                                    }
                                    if on {
                                        let b = Rect::from_min_size(rect.min + Vec2::new(2.0, 2.0), Vec2::new(54.0, 18.0));
                                        ui.painter().rect_filled(b, CornerRadius::same(9), c_cyan());
                                        ui.painter().text(b.center(), egui::Align2::CENTER_CENTER, tr("ACTIVE"), FontId::proportional(10.0), c_on_accent());
                                    }
                                    ui.add_space(6.0);
                                    let (strip, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
                                    let third = strip.width() / 3.0;
                                    for (i, c) in [m.accent, m.bg, c_text().gamma_multiply(0.3)].into_iter().enumerate() {
                                        ui.painter().rect_filled(Rect::from_min_size(Pos2::new(strip.min.x + third * i as f32, strip.min.y), Vec2::new(third - 3.0, 8.0)), CornerRadius::same(2), c);
                                    }
                                    ui.add_space(4.0);
                                    ui.label(egui::RichText::new(&m.name).size(14.0).strong());
                                    let font = FontId::proportional(12.0);
                                    let desc = tr(&m.description).to_string(); // theme descriptions are in the v3 table; a custom one falls back to its own text
                                    let long = desc.chars().count() > 60;
                                    let mut job = egui::text::LayoutJob::single_section(desc, egui::TextFormat::simple(font, c_muted()));
                                    job.wrap.max_width = ui.available_width();
                                    if !open { job.wrap.max_rows = 2; job.wrap.overflow_character = Some('…'); }
                                    // a card keeps the height of two lines so that Apply lines up across a row
                                    if open { ui.label(job); } else {
                                        let (rect_d, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::hover());
                                        let g = ui.painter().layout_job(job);
                                        ui.painter().galley(rect_d.min, g, c_muted());
                                    }
                                    // one fixed line whether or not there is a link, so Apply lines up across a row
                                    let (lr, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), if long { Sense::click() } else { Sense::hover() });
                                    if long {
                                        ui.painter().text(lr.left_center(), egui::Align2::LEFT_CENTER, tr(if open { "Show less" } else { "See more" }), FontId::proportional(11.5), c_cyan());
                                        if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                                        if resp.clicked() { toggle = true; }
                                    }
                                    ui.add_space(6.0);
                                    // [edit] Apply [delete]: the side slots stay (empty) on official themes, so every card has the same row
                                    let (mine, copy) = (Themes::is_custom(slug), slug == "custom-blank-canvas");
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let mid = ui.available_width() - 2.0 * (BTN_BIG + 6.0);
                                        if mine || copy {
                                            if icon_btn(ui, true, '\u{E70F}', false, if mine { "Open it in the Theme Editor" } else { "Open a copy in the Theme Editor" }) { edit = Some(slug.clone()); }
                                        } else { ui.allocate_space(Vec2::splat(BTN_BIG)); }
                                        if btn(ui, true, if on { "Active" } else { "Apply" }, "Use this theme", if on { pal_primary() } else { pal_plain() }, mid) { applied = Some(slug.clone()); }
                                        if mine {
                                            if icon_btn(ui, !on, '\u{E74D}', true, if on { "The active theme cannot be deleted" } else { "Move it to the Recycle Bin" }) { ask = Some(slug.clone()); }
                                        } else { ui.allocate_space(Vec2::splat(BTN_BIG)); }
                                    });
                                });
                        });
                        if toggle { if !self.gallery.open.remove(slug) { self.gallery.open.insert(slug.clone()); } }
                    }
                });
                gap(ui);
            }
        });
        if let Some(slug) = applied {
            *self.note.lock().unwrap() = trf("Applied {slug}  ·  {result}", &[("slug", &slug), ("result", &save_setting("theme", json!(slug)))]);
            self.gallery.chosen = Some((slug, Instant::now()));
        }
        if let Some(slug) = edit {
            self.editor.edit(&slug, landscape);
            self.page = 4;
        }
        if ask.is_some() { self.gallery.confirm = ask; }
        if let Some(slug) = self.gallery.confirm.clone() { self.confirm_delete(ctx, &slug, &st.theme); }
    }

    /// "Delete this theme?" dialog; the theme goes to the Recycle Bin, never the active one.
    fn confirm_delete(&mut self, ctx: &egui::Context, slug: &str, active: &str) {
        let name = self.gallery.meta.get(slug).map_or_else(|| slug.to_string(), |m| m.name.clone());
        let mut choice = 0; // 1 = cancel, 2 = delete
        let m = egui::Modal::new(egui::Id::unique("confirm-delete")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(egui::RichText::new(tr("Delete this theme?")).size(16.0).strong());
            ui.add_space(6.0);
            ui.label(trf("“{name}” (landscape and portrait) goes to the Recycle Bin. You can restore it from there.", &[("name", &name)]));
            ui.add_space(12.0);
            ui.columns(2, |b| {
                if button(&mut b[0], true, "Cancel", "Keep the theme", false) { choice = 1; }
                let w = b[1].available_width();
                if btn(&mut b[1], true, "Delete", "Move it to the Recycle Bin", pal_danger(), w) { choice = 2; }
            });
        });
        if choice == 0 && m.should_close() { choice = 1; }
        if choice == 0 { return; }
        self.gallery.confirm = None;
        if choice == 1 { return; }
        let result = if settings::alias(active).trim_end_matches("-320x480") == slug { Err(tr("The active theme cannot be deleted.").to_string()) }
            else { victims(&Themes::custom(), slug).and_then(|v| recycle(&v)) };
        *self.note.lock().unwrap() = match result { Ok(()) => trf("Deleted {slug} (Recycle Bin)", &[("slug", slug)]), Err(e) => e };
        crate::guilog::line(&format!("gallery: delete {slug}: {}", self.note.lock().unwrap()));
        self.gallery.names.clear();
        self.gallery.started_for = None;
        self.gallery.open.remove(slug);
        self.themes = Themes::find(None).names();
        self.editor.forget(slug);
    }
}

/// Columns of at least 210 px and the card width that makes the row end exactly on `avail`.
fn card_columns(avail: f32, gap: f32) -> (usize, f32) {
    let cols = (((avail + gap) / (210.0 + gap)).floor() as usize).max(1);
    (cols, (avail - gap * (cols as f32 - 1.0)) / cols as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fill_the_row_exactly() {
        for avail in [150.0_f32, 210.0, 600.0, 879.0, 1500.0, 1888.0] {
            let (cols, w) = card_columns(avail, GAP);
            assert!(cols >= 1);
            assert!((cols as f32 * w + (cols as f32 - 1.0) * GAP - avail).abs() < 0.01, "avail {avail}");
            if avail >= 210.0 { assert!(w >= 210.0, "avail {avail}: card {w}"); }
        }
    }

    #[test]
    fn delete_only_reaches_custom_theme_folders() {
        let root = std::env::temp_dir().join(format!("turmo-gallery-test-{}", std::process::id()));
        for d in ["mine", "mine-320x480"] { std::fs::create_dir_all(root.join(d)).unwrap(); std::fs::write(root.join(d).join("theme.json"), "{}").unwrap(); }
        std::fs::create_dir_all(root.join("no-json")).unwrap();
        assert_eq!(victims(&root, "mine").unwrap().len(), 2);
        for bad in ["", "..", ".hidden", "a/b", "a\\b", "C:", "no-json", "missing"] { assert!(victims(&root, bad).is_err(), "{bad:?} must be refused"); }
        let _ = std::fs::remove_dir_all(&root);
    }
}
