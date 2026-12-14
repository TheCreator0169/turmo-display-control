//! Sensors & Graphs page: live sensor values, a live chart, the graphs the current theme draws (editable, saved
//! into the custom theme) and the temperature unit. Unlike v3, saving keeps each graph's position, size and style
//! (v3 reset every graph to one fixed rectangle) and keeps the widgets' order; the graph is edited in place.
use super::*;
use crate::theme_editor::{choice_field, colour_field, new_widget, nums};

/// (key, name): the sensors listed first; any other sensor a graph uses is added below them.
const SENSORS: [(&str, &str); 10] = [
    ("cpu.load", "CPU load"), ("cpu.temp", "CPU temp"), ("gpu.load", "GPU load"), ("gpu.temp", "GPU temp"),
    ("mem.load", "RAM %"), ("mem.used", "RAM used"), ("gpu.vram_used", "VRAM used"), ("disk.1.load", "Disk %"), ("net.down", "Network ↓"), ("net.up", "Network ↑"),
];
/// The graphs every theme starts with: they cannot be removed or renamed.
const LOCKED: [&str; 3] = ["cpu-graph", "gpu-graph", "ram-graph"];

#[derive(Default)]
pub struct GraphUi {
    loaded: String,
    doc: Value,
    /// (index in the document's widgets, the graph); `None` for a graph added here.
    graphs: Vec<(Option<usize>, Value)>,
    sel: Option<usize>,
    chart: String,
    dirty: bool,
    note: String,
}

fn read_doc(dir: &str) -> Result<Value, String> {
    let file = Themes::find(None).folder(dir).join("theme.json");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", file.display()))
}

fn graphs_of(doc: &Value) -> Vec<(Option<usize>, Value)> {
    doc["widgets"].as_array().map_or_else(Vec::new, |a| {
        a.iter().enumerate().filter(|(_, w)| w["type"].as_str() == Some("graph")).map(|(i, w)| (Some(i), w.clone())).collect()
    })
}

/// The document's widgets with the graphs replaced by the edited list: a kept graph stays where it was, a removed
/// one is gone, a new one goes last.
pub fn merge(all: &[Value], graphs: &[(Option<usize>, Value)]) -> Vec<Value> {
    let mut out = Vec::new();
    for (i, w) in all.iter().enumerate() {
        if w["type"].as_str() != Some("graph") { out.push(w.clone()); }
        else if let Some((_, g)) = graphs.iter().find(|(at, _)| *at == Some(i)) { out.push(g.clone()); }
    }
    out.extend(graphs.iter().filter(|(at, _)| at.is_none()).map(|(_, g)| g.clone()));
    out
}

/// A sensor value as the v3 page writes it.
pub fn sensor_text(key: &str, v: f64) -> String {
    match key {
        "cpu.temp" | "gpu.temp" => format!("{v:.0}°C"),
        "mem.used" | "gpu.vram_used" => format!("{v:.1} GB"),
        "net.down" | "net.up" => human_rate(v),
        k if k.ends_with("load") => format!("{v:.0}%"),
        _ => format!("{v:.1}"),
    }
}

fn name_of(key: &str) -> &str { SENSORS.iter().find(|s| s.0 == key).map_or(key, |s| s.1) }

/// The sensor's name for this page; the disk says which drive it reads ("Disk C: %"). Other pages and themes keep "Disk %".
fn sensor_label(key: &str, r: &Readings) -> String {
    let Some(n) = disk_index(key) else { return tr(name_of(key)).to_string() };
    let t = tr(name_of("disk.1.load"));
    match r.get(&format!("disk.{n}.name")).and_then(|x| x.text.as_deref()) {
        Some(d) => t.replacen('%', &format!("{d} %"), 1),
        None => t.to_string(),
    }
}

/// `disk.<N>.load` gives N.
fn disk_index(key: &str) -> Option<&str> {
    key.strip_prefix("disk.")?.strip_suffix(".load").filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// SENSORS with every further drive the Monitor reports ("Disk D: %", "Disk E: %") right after the first one.
fn sensor_keys(r: &Readings) -> Vec<String> {
    let mut disks: Vec<u32> = r.keys().filter_map(|k| disk_index(k)?.parse().ok()).filter(|&n| n > 1).collect();
    disks.sort();
    let mut keys = Vec::new();
    for s in SENSORS {
        keys.push(s.0.to_string());
        if s.0 == "disk.1.load" { keys.extend(disks.iter().map(|n| format!("disk.{n}.load"))); }
    }
    keys
}

/// A row button in the look of the °C / °F choices: `chip` size, fill and text, `ACTION_W` wide at least.
/// `widest` is the longest text this button can show (in its language), so the width does not change between two labels.
fn action(ui: &mut egui::Ui, enabled: bool, text: &str, widest: &str, primary: bool) -> egui::Response {
    let (fill, fg) = if primary { (c_cyan(), c_on_accent()) } else { (c_bg3(), c_text()) };
    let need = ui.painter().layout_no_wrap(tr(widest).to_string(), egui::FontId::proportional(12.0), fg).size().x + 20.0;
    ui.add_enabled(enabled, egui::Button::new(centred(egui::RichText::new(tr(text)).size(12.0).color(fg))).fill(fill).min_size(Vec2::new(ACTION_W.max(need), BTN_SMALL)))
}
const ACTION_W: f32 = 110.0;

impl GraphUi {
    fn load(&mut self, dir: &str) {
        self.loaded = dir.to_string();
        self.sel = None;
        self.dirty = false;
        match read_doc(dir) {
            Ok(d) => { self.graphs = graphs_of(&d); self.doc = d; self.note.clear(); }
            Err(e) => { self.graphs.clear(); self.doc = Value::Null; self.note = e; }
        }
    }

    fn save(&mut self) -> Result<String, String> {
        let dir = self.loaded.clone();
        if !Themes::is_custom(&dir) { return Err(tr("Built-in themes cannot be changed. Only your own themes can be edited.").into()); }
        let file = Themes::find(None).folder(&dir).join("theme.json");
        let mut doc = read_doc(&dir)?; // the file as it is now: only the graphs change
        let all = doc["widgets"].as_array().cloned().unwrap_or_default();
        doc["widgets"] = Value::Array(merge(&all, &self.graphs));
        let _ = std::fs::copy(&file, file.with_extension("json.bak"));
        let tmp = file.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())? + "\n";
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &file)).map_err(|e| format!("{}: {e}", file.display()))?;
        self.load(&dir);
        Ok(trf("Graphs saved in “{dir}”. The Monitor picks them up by itself.", &[("dir", &dir)]))
    }

    fn add(&mut self) {
        let mut all = self.doc["widgets"].as_array().cloned().unwrap_or_default();
        all.extend(self.graphs.iter().filter(|g| g.0.is_none()).map(|g| g.1.clone()));
        let mut w = new_widget("graph", &all, &self.doc["palette"]);
        for (k, v) in [("min", json!(0)), ("max", json!(100)), ("history", json!(120)), ("fill", json!(true)), ("smooth", json!(true)), ("color", json!("@accent"))] { w[k] = v; }
        self.graphs.push((None, w));
        self.sel = Some(self.graphs.len() - 1);
        self.dirty = true;
    }
}

fn series_chart(ui: &mut egui::Ui, key: &str, data: &[f64], up: &[f64], color: Color32, gauge: Option<f32>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 90.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(8), c_bg1(), Stroke::new(1.0, c_line()), StrokeKind::Inside);
    if let Some(f) = gauge {
        draw_segments(&p, Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 28.0, 34.0)), f, color);
        return;
    }
    if key.starts_with("net.") {
        let (d, u): (Vec<f64>, Vec<f64>) = (data.iter().copied().filter(|v| v.is_finite()).collect(), up.iter().copied().filter(|v| v.is_finite()).collect());
        if d.len() > 1 && u.len() > 1 { draw_net(&p, rect.shrink2(Vec2::new(14.0, 14.0)), &d, &u, c_bg1()); }
        return;
    }
    let vals: Vec<f64> = data.iter().copied().filter(|v| v.is_finite()).collect();
    if vals.len() < 2 { return; }
    let fixed = key.ends_with("load").then_some((0.0, 100.0));
    let area = rect.shrink2(Vec2::new(14.0, 14.0));
    draw_spark(&p, area, &spark_norm(&vals, fixed), color, c_bg1());
}

impl App {
    pub fn graph_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (readings, st, dir, _, _) = self.snapshot();
        if self.graph.loaded != dir { self.graph.load(&dir); }
        if self.graph.chart.is_empty() { self.graph.chart = "cpu.load".into(); }
        header(ui, "Sensors & Graphs", "Live sensor values, the graphs your theme draws and the units.");
        let left_w = 300.0;
        let right_w = (ui.available_width() - left_w - GAP).max(300.0);
        let bottom = ui.cursor().min.y + ui.available_height();
        ui.vertical(|ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.vertical(|ui| {
                    ui.set_width(left_w);
                    ui.set_max_width(left_w);
                    card_to(ui, bottom, |ui| {
                        caption(ui, "ACTIVE SENSORS");
                        ui.add_space(6.0);
                        let mut keys = sensor_keys(&readings);
                        let extra: Vec<String> = self.graph.graphs.iter().filter_map(|g| g.1["sensor"].as_str().map(String::from))
                            .filter(|s| !keys.contains(s)).collect();
                        keys.extend(extra);
                        for (i, key) in keys.iter().enumerate() {
                            if i > 0 { ui.add_space(2.0); }
                            let v = val(&readings, key);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("●").size(9.0).color(if v.is_some() { c_green() } else { c_dim() }));
                                ui.label(sensor_label(key, &readings));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(egui::RichText::new(v.map_or("—".into(), |v| sensor_text(key, v))).monospace());
                                });
                            });
                        }
                    });
                });
                ui.vertical(|ui| {
                    ui.set_width(right_w);
                    ui.set_max_width(right_w);
                    self.main_graph(ui, &readings);
                    gap(ui);
                    self.theme_graphs(ui, &readings, &dir);
                    gap(ui);
                    card_to(ui, bottom, |ui| {
                        caption(ui, "UNITS");
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(tr("Temperature"));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.horizontal(|ui| {
                                    let cur = if st.fahrenheit { "fahrenheit" } else { "celsius" };
                                    if let Some(v) = segmented(ui, cur, &[("celsius", "°C"), ("fahrenheit", "°F")]) {
                                        *self.note.lock().unwrap() = settings_page::save_nested("units", "temp", json!(v));
                                    }
                                });
                            });
                        });
                    });
                });
            });
        });
        let _ = ctx;
    }

    fn main_graph(&mut self, ui: &mut egui::Ui, readings: &Readings) {
        // Network is one choice that draws both directions; the download key stands for it
        if self.graph.chart == "net.up" { self.graph.chart = "net.down".into(); }
        let (history, up_history) = { let sh = self.shared.lock().unwrap(); (sh.history.get(&self.graph.chart).cloned().unwrap_or_default(), sh.history.get("net.up").cloned().unwrap_or_default()) };
        card(ui, |ui| {
            caption(ui, "MAIN GRAPH");
            ui.add_space(4.0);
            let key = self.graph.chart.clone();
            ui.horizontal(|ui| {
                let label = |k: &str| if k == "net.down" { tr("Network").to_string() } else { sensor_label(k, readings) };
                egui::ComboBox::from_id_salt("chart-sensor").width(170.0).selected_text(label(&key)).show_ui(ui, |ui| {
                    for k in sensor_keys(readings).iter().filter(|k| *k != "net.up") { if ui.selectable_label(*k == key, label(k)).clicked() { self.graph.chart = k.clone(); } }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let shown = |k: &str| val(readings, k).map_or("—".into(), |v| sensor_text(k, v));
                    if key == "net.down" {
                        ui.label(egui::RichText::new(format!("↑ {}", shown("net.up"))).size(16.0).monospace().color(c_crit()));
                        ui.label(egui::RichText::new(format!("↓ {}", shown("net.down"))).size(16.0).monospace().color(c_green()));
                    } else {
                        ui.label(egui::RichText::new(shown(&key)).size(20.0).monospace().color(c_cyan()));
                    }
                });
            });
            ui.add_space(8.0);
            series_chart(ui, &key, &history, &up_history, c_cyan(), gauge_of(readings, &key));
        });
    }

    fn theme_graphs(&mut self, ui: &mut egui::Ui, readings: &Readings, dir: &str) {
        let editable = Themes::is_custom(dir);
        let mut sensors: Vec<String> = SENSORS.iter().map(|s| s.0.to_string()).chain(readings.iter().filter(|r| r.1.value.is_some()).map(|r| r.0.clone())).collect();
        sensors.sort();
        sensors.dedup();
        card(ui, |ui| {
            let g = &mut self.graph;
            caption(ui, "GRAPHS IN THE THEME");
            ui.label(egui::RichText::new(trf("Theme folder: {dir}", &[("dir", dir)])).size(12.0).color(c_muted()));
            ui.add_space(6.0);
            if g.graphs.is_empty() { ui.label(egui::RichText::new(tr("This theme draws no graph.")).color(c_muted())); }
            else {
                egui::Grid::new("graph-table").striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
                    for h in ["ID", "Sensor", "Min", "Max", "Color", "Fill", "History", "Smooth"] { ui.label(egui::RichText::new(tr(h)).size(11.0).color(c_muted()).strong()); }
                    ui.end_row();
                    for (i, (_, w)) in g.graphs.iter().enumerate() {
                        let num = |k: &str| w[k].as_f64().map_or("—".into(), |v| format!("{v}"));
                        let yes = |k: &str| if w[k].as_bool().unwrap_or(true) { tr("Yes") } else { tr("No") };
                        if ui.selectable_label(g.sel == Some(i), w["id"].as_str().unwrap_or("?")).clicked() { g.sel = Some(i); }
                        ui.label(w["sensor"].as_str().unwrap_or("cpu.load"));
                        ui.label(num("min"));
                        ui.label(num("max"));
                        ui.label(w["color"].as_str().unwrap_or("@accent"));
                        ui.label(yes("fill"));
                        ui.label(num("history"));
                        ui.label(yes("smooth"));
                        ui.end_row();
                    }
                });
            }
            if let Some(i) = g.sel.filter(|i| *i < g.graphs.len()) {
                ui.add_space(8.0);
                ui.separator();
                let palette = g.doc["palette"].clone();
                let locked = LOCKED.contains(&g.graphs[i].1["id"].as_str().unwrap_or(""));
                let mut changed = false;
                let w = &mut g.graphs[i].1;
                field(ui, "Graph ID", |ui| {
                    let mut s = w["id"].as_str().unwrap_or("").to_string();
                    if ui.add_enabled(!locked, egui::TextEdit::singleline(&mut s).desired_width(220.0)).on_disabled_hover_text(tr("A default graph keeps its name")).changed() && !s.trim().is_empty() { w["id"] = json!(s); changed = true; }
                });
                choice_field(ui, w, "Sensor", "sensor", &sensors, &mut changed);
                field(ui, "Range and history", |ui| nums(ui, w, &[("min", "Min", 0.0), ("max", "Max", 100.0), ("history", "History", 120.0)], &mut changed));
                colour_field(ui, w, &palette, "Color", "color", &mut changed);
                ui.horizontal(|ui| {
                    for (k, label) in [("fill", "Fill area"), ("smooth", "Smooth lines")] {
                        let mut b = w[k].as_bool().unwrap_or(true);
                        if ui.checkbox(&mut b, tr(label)).changed() { w[k] = json!(b); changed = true; }
                    }
                });
                g.dirty |= changed;
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if action(ui, editable, "Add graph", "Add graph", false).on_disabled_hover_text(tr("Built-in theme: duplicate it in the Gallery first")).clicked() { g.add(); }
                let removable = g.sel.is_some_and(|i| i < g.graphs.len() && !LOCKED.contains(&g.graphs[i].1["id"].as_str().unwrap_or("")));
                if action(ui, editable && removable, "Remove", "Remove", false).on_disabled_hover_text(tr("Select a graph; the default graphs stay")).clicked() {
                    if let Some(i) = g.sel.take() { g.graphs.remove(i); g.dirty = true; }
                }
                if action(ui, true, "Load from theme", "Load from theme", false).on_hover_text(tr("Discard the edits")).clicked() { let d = g.loaded.clone(); g.load(&d); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if g.dirty { "Save to theme ●" } else { "Save to theme" };
                    if action(ui, editable && g.dirty, label, "Save to theme ●", true).on_disabled_hover_text(tr(if editable { "Nothing to save" } else { "Built-in themes cannot be changed" })).clicked() {
                        g.note = match g.save() { Ok(m) | Err(m) => m };
                    }
                });
            });
            if !editable { ui.label(egui::RichText::new(tr("Built-in theme: read only. Only your own themes can be edited.")).size(12.0).color(c_muted())); }
            if !g.note.is_empty() { ui.label(egui::RichText::new(&g.note).size(12.0).color(c_muted())); }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(t: &str, id: &str) -> Value { json!({"type": t, "id": id}) }

    #[test]
    fn merge_keeps_order_drops_removed_and_appends_new() {
        let all = vec![w("rect", "bg"), w("graph", "a"), w("text", "t"), w("graph", "b")];
        let mut edited = json!({"type": "graph", "id": "a", "x": 1, "max": 50});
        edited["max"] = json!(80);
        let graphs = vec![(Some(1), edited), (None, w("graph", "new"))]; // "b" was removed
        let out: Vec<String> = merge(&all, &graphs).iter().map(|x| x["id"].as_str().unwrap().to_string()).collect();
        assert_eq!(out, ["bg", "a", "t", "new"]);
        assert_eq!(merge(&all, &graphs)[1]["max"], 80);
        assert_eq!(merge(&all, &graphs)[1]["x"], 1, "position and style survive");
    }

    #[test]
    fn sensor_values_are_written_like_v3() {
        assert_eq!(sensor_text("cpu.load", 12.6), "13%");
        assert_eq!(sensor_text("gpu.temp", 61.2), "61°C");
        assert_eq!(sensor_text("mem.used", 9.04), "9.0 GB");
        assert_eq!(sensor_text("net.down", 2048.0), human_rate(2048.0));
    }

    #[test]
    fn save_refuses_a_built_in_theme() {
        let _g = crate::theme_editor::ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ui = GraphUi { loaded: "definitely-not-a-theme".into(), ..Default::default() };
        assert!(ui.save().unwrap_err().contains("Built-in"));
    }

    #[test]
    fn every_internal_drive_is_listed_with_its_own_letter() {
        use turmo_monitor::render::Reading;
        let mut r = Readings::new();
        for (n, d) in [(1, "C:"), (2, "D:"), (3, "E:")] {
            r.insert(format!("disk.{n}.load"), Reading { value: Some(5.0), unit: "%".into(), label: String::new(), text: None });
            r.insert(format!("disk.{n}.name"), Reading { value: None, unit: String::new(), label: String::new(), text: Some(d.into()) });
        }
        let keys = sensor_keys(&r);
        let i = keys.iter().position(|k| k == "disk.1.load").unwrap();
        assert_eq!(&keys[i..i + 3], ["disk.1.load", "disk.2.load", "disk.3.load"]);
        assert!(sensor_label("disk.3.load", &r).contains("E:") && sensor_label("disk.2.load", &r).contains("D:"));
        assert_eq!(disk_index("disk.12.load"), Some("12"));
        assert_eq!(disk_index("disk.read"), None);
        r.get_mut("disk.3.load").unwrap().value = Some(50.0);
        assert_eq!(crate::gauge_of(&r, "disk.3.load"), Some(0.5)); // same bar as Disk C:
    }
}
