//! Minimalist view (v3 minimal_ui.py): a fixed 540 x 560 window with a header (state, port, Start/Stop) and four tabs.
//! Everything it shows already exists in the full window; "Edit in full window" and "Open full diagnostics" switch back to it.
use super::*;
use settings_page::{raw, save_nested, toggle};

const TABS: [(&str, &str); 4] = [("0", "Home"), ("1", "Themes"), ("2", "Settings"), ("3", "More")];
const LOG_LINES: usize = 10;

/// Official themes first, the user's own last; each group keeps its order.
fn official_first(names: Vec<String>, is_custom: impl Fn(&str) -> bool) -> Vec<String> {
    let (own, official): (Vec<String>, Vec<String>) = names.into_iter().partition(|n| is_custom(n));
    official.into_iter().chain(own).collect()
}

fn log_colour(line: &str) -> Color32 {
    let l = line.to_lowercase();
    if l.contains("error") || l.contains("traceback") { c_crit() } else if l.contains("warn") { c_warn() } else { c_muted() }
}

/// One line of the Settings tab: the title (its description on hover) and the control on the right.
fn mrow(ui: &mut egui::Ui, title: &str, desc: &str, control: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let t = ui.label(egui::RichText::new(tr(title)).size(13.0));
        if !desc.is_empty() { t.on_hover_text(tr(desc)); }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| control(ui));
    });
    ui.add_space(2.0);
}

impl App {
    pub fn minimal_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (readings, st, dir, ..) = self.snapshot();
        let (busy, running) = (*self.busy.lock().unwrap(), self.running.is_some());
        let (state, col) = match (&self.running, &self.link) {
            (Some(_), Some((s, _))) if !s.eq_ignore_ascii_case("connected") => ("Waiting for the display", c_warn()),
            (Some(_), _) => ("Running", c_green()),
            _ => ("Stopped", c_muted()),
        };
        let mut act = None;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(c_bg0()).inner_margin(Margin::same(16))).show(ui, |ui| {
            let tw = ((ui.available_width() - 3.0 * 4.0) / 4.0).floor();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("TURMO").size(20.0).strong());
                badge(ui, tr(state), col);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { // as wide as a tab, so it sits above the last one
                    let (text, pal) = if running { ("Stop", pal_danger()) } else { ("Start", pal_primary()) };
                    if btn(ui, !busy, text, "", pal, tw) { act = Some(running); }
                });
            });
            ui.label(egui::RichText::new(self.port_text(&st)).size(11.5).color(c_muted()));
            ui.add_space(10.0);
            if let Some(v) = segmented_w(ui, &self.look.tab.to_string(), &TABS, None) { self.look.tab = v.parse().unwrap_or(0); self.look.page_changed(); }
            gap(ui);
            ui.set_opacity(self.look.opacity(ctx));
            match self.look.tab {
                0 => self.minimal_home(ui, &readings, &st),
                1 => self.minimal_themes(ui, &dir),
                2 => self.minimal_settings(ui, &st),
                _ => self.minimal_more(ui, &st),
            }
        });
        match act {
            Some(true) => self.run(ctx, stop_monitor),
            Some(false) => self.run(ctx, start_monitor),
            None => {}
        }
        self.language_confirm(ctx);
    }

    fn minimal_home(&mut self, ui: &mut egui::Ui, r: &Readings, st: &Settings) {
        card(ui, |ui| {
            for (name, load, temp) in [("CPU", "cpu.load", Some("cpu.temp")), ("GPU", "gpu.load", Some("gpu.temp")), ("RAM", "mem.load", None)] {
                quick_panel::meter(ui, name, val(r, load), temp.and_then(|k| val(r, k)));
            }
            ui.add_space(6.0);
            let line = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover()).0;
            ui.painter().rect_filled(line, 0.0, c_line());
            ui.add_space(8.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
            let extras = [("CPU temp", fmt(val(r, "cpu.temp"), |v| format!("{v:.0}°C"))), ("GPU temp", fmt(val(r, "gpu.temp"), |v| format!("{v:.0}°C"))),
                          ("RAM used", fmt(val(r, "mem.used"), |v| format!("{v:.1} GB"))), ("Net down", fmt(val(r, "net.down"), human_rate)), ("Net up", fmt(val(r, "net.up"), human_rate))];
            let w = rect.width() / extras.len() as f32;
            for (i, (name, value)) in extras.iter().enumerate() {
                let x = rect.min.x + w * (i as f32 + 0.5);
                ui.painter().text(Pos2::new(x, rect.min.y + 6.0), egui::Align2::CENTER_CENTER, tr(name), FontId::proportional(10.5), c_muted());
                ui.painter().text(Pos2::new(x, rect.min.y + 24.0), egui::Align2::CENTER_CENTER, value, FontId::monospace(12.0), c_text());
            }
        });
        gap(ui);
        card(ui, |ui| {
            field(ui, "Orientation", |ui| {
                let cur = if st.orientation.eq_ignore_ascii_case("portrait") { "portrait" } else { "landscape" };
                if let Some(v) = segmented_w(ui, cur, &[("landscape", "Landscape"), ("portrait", "Portrait")], None) { self.save("orientation", json!(v)); }
            });
            self.brightness_field(ui, st);
        });
    }

    fn minimal_themes(&mut self, ui: &mut egui::Ui, dir: &str) {
        if self.gallery.names.is_empty() { self.gallery.load_meta(); }
        let names = official_first(self.gallery.ordered(), Themes::is_custom);
        let active = dir.trim_end_matches("-320x480");
        egui::ScrollArea::vertical().max_height(ui.available_height() - BTN_BIG - GAP).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for (i, slug) in names.iter().enumerate() {
                let Some(m) = self.gallery.meta.get(slug) else { continue };
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width() - 8.0, 38.0), Sense::hover());
                let picked = theme_chip(ui, ui.make_persistent_id(("minimal-theme", i)), rect, &m.name, m.accent, slug == active);
                let c = Pos2::new(rect.max.x - 18.0, rect.center().y);
                ui.painter().circle(c, 7.0, m.bg, Stroke::new(1.0, c_line()));
                ui.painter().circle_filled(c - Vec2::new(16.0, 0.0), 7.0, m.accent);
                if picked { self.save("theme", json!(slug)); }
            }
        });
        gap(ui);
        ui.horizontal(|ui| {
            if btn(ui, true, "New theme", "Start from the blank canvas", pal_primary(), 120.0) { self.to_full(4); self.editor.open("custom-blank-canvas", true); }
            if ghost(ui, "Edit in full window").clicked() { self.to_full(4); }
        });
    }

    fn minimal_settings(&mut self, ui: &mut egui::Ui, st: &Settings) {
        card(ui, |ui| {
            mrow(ui, "App theme", "Default brings back the full window.", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (on, name) in [(true, "Minimalist"), (false, "Default")] { // the row lays its controls out right to left: written in reverse
                        if chip(ui, name, self.look.minimal == on, 82.0) && self.look.minimal != on { self.set_minimal(on); }
                    }
                });
            });
            mrow(ui, "Language", "Language of this window.", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (code, name) in i18n::LANGS.into_iter().rev() {
                        if chip(ui, name, i18n::code() == code, 76.0) && i18n::code() != code { self.settings_ui.ask_lang = Some(code); }
                    }
                });
            });
        });
        gap(ui);
        card(ui, |ui| {
            let (cur, ours) = (startup::current(), startup::command());
            let on = cur.is_some() && cur == ours;
            mrow(ui, "Start with Windows", "Opens hidden in the tray and starts the Monitor.", |ui| {
                if toggle(ui, on) { *self.note.lock().unwrap() = startup::set(!on).err().unwrap_or_default(); }
            });
            let quick = raw().get(settings_page::QUICK_PANEL_KEY).and_then(Value::as_bool).unwrap_or(true);
            mrow(ui, "Quick panel on tray click", "A click on the tray icon opens a small panel above the taskbar; a double click opens this window.", |ui| {
                if toggle(ui, quick) { self.save(settings_page::QUICK_PANEL_KEY, json!(!quick)); }
            });
            let units = raw().get("units").cloned().unwrap_or(Value::Null);
            let clock = units.get("clock").and_then(Value::as_str).unwrap_or("24h").to_string();
            let temp = if st.fahrenheit { "fahrenheit" } else { "celsius" };
            for (title, key, now, opts) in [("Temperature", "temp", temp.to_string(), [("fahrenheit", "Fahrenheit"), ("celsius", "Celsius")]), ("Clock", "clock", clock, [("24h", "24 h"), ("12h", "12 h")])] {
                mrow(ui, title, "", |ui| { ui.horizontal(|ui| {
                    if let Some(v) = segmented_w(ui, &now, &opts, Some(78.0)) { *self.note.lock().unwrap() = save_nested("units", key, json!(v)); }
                }); });
            }
        });
    }

    fn minimal_more(&mut self, ui: &mut egui::Ui, st: &Settings) {
        card(ui, |ui| {
            kv(ui, "Version", |ui| mono(ui, concat!("v", env!("CARGO_PKG_VERSION"))));
            kv(ui, "Port", |ui| mono(ui, self.port_text(st)));
            kv(ui, "Settings file", |ui| { ui.add(egui::Label::new(egui::RichText::new(settings::path().display().to_string()).monospace().size(11.0)).truncate()); });
        });
        gap(ui);
        card(ui, |ui| {
            ui.label(egui::RichText::new(tr("Monitor log")).size(14.0).strong());
            ui.add_space(4.0);
            let lines: Vec<&str> = self.log.lines().collect();
            for l in &lines[lines.len().saturating_sub(LOG_LINES)..] {
                ui.add(egui::Label::new(egui::RichText::new(*l).monospace().size(10.5).color(log_colour(l))).truncate());
            }
            ui.add_space(6.0);
            if ghost(ui, "Open full diagnostics").clicked() { self.to_full(7); }
        });
    }

    /// Back to the full window, on `page`.
    fn to_full(&mut self, page: usize) { self.set_minimal(false); self.page = page; }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_themes_go_last_and_keep_their_order() {
        let names = ["b", "mine-1", "a", "mine-2"].map(String::from).to_vec();
        assert_eq!(official_first(names, |n| n.starts_with("mine")), ["b", "a", "mine-1", "mine-2"]);
    }

    #[test]
    fn log_lines_are_coloured_by_level() {
        assert_eq!(log_colour("ERROR: link lost"), c_crit());
        assert_eq!(log_colour("2026 WARN slow write"), c_warn());
        assert_eq!(log_colour("started"), c_muted());
    }
}
