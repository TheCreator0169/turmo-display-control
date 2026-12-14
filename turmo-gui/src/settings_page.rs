//! Settings page: a section list on the left, one card of rows on the right (same sections as the Python page
//! that the Rust Monitor honours: Display, Screen colour, Units, CPU temperature, Port).
use super::*;

const SECTIONS: [(&str, &str); 10] = [
    ("Display", "Orientation and refresh rate of the 3.5″ screen."),
    ("Screen colour", "Match the screen's colours to the previews. Changes reach the running display at once."),
    ("Units", "How values are written on the display."),
    ("CPU temperature", "Helper that reads the CPU sensor."),
    ("Port", "Fix the COM port of the display."),
    ("Startup", "How TURMO starts and what the close button does."),
    ("Appearance", "Text size and spacing of this window."),
    ("Logs", "Keep the log files small: old ones are removed by themselves."),
    ("Language", "Language of this window."),
    ("Backup & restore", "Export or import all settings."),
];
const LOGS: usize = 7;
/// Off: a click on the tray icon opens the whole window instead of the small panel.
pub const QUICK_PANEL_KEY: &str = "quick_panel";
pub const LINK_NOTICE_KEY: &str = "link_notice";
const HELPER_ADDR: &str = "127.0.0.1:18234";
const CTRL_W: f32 = 270.0;

#[derive(Default)]
pub struct SettingsUi {
    pub section: usize,
    gain: [f32; 3],
    gain_hold: Option<Instant>,
    port: String,
    port_init: bool,
    /// NVIDIA cards found, asked once when the Display section first opens.
    gpus: Option<Vec<String>>,
    helper: Option<bool>,
    helper_polled: Option<Instant>,
    /// Logs folder (files, bytes), refreshed every 3 s while the Logs section is open.
    logs: (usize, u64),
    logs_polled: Option<Instant>,
    /// Result of the last "Clean now".
    logs_note: String,
    /// Language offered by a tile, waiting for the answer to the confirmation.
    pub ask_lang: Option<&'static str>,
}

/// Is the elevated CPU helper answering on its local port?
pub(crate) fn helper_up() -> bool {
    let Ok(addr) = HELPER_ADDR.parse() else { return false };
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

/// Registers the elevated helper task with the installer's own script (one UAC prompt) and waits for the helper to answer.
/// The paths travel in environment variables, so no quoting can break them.
pub(crate) fn enable_helper() -> String {
    let fail = |e: &str| trf("Cannot enable CPU temperature: {e}", &[("e", e)]);
    let Some(app) = std::env::current_exe().ok().and_then(|p| p.parent().map(std::path::Path::to_path_buf)) else { return fail("no install folder") };
    let (script, dir) = (app.join("installer").join("helper_task.ps1"), app.join("helper"));
    if !script.is_file() || !dir.join("turmo-helper.exe").is_file() { return fail("helper files not found next to the program"); }
    let cmd = r#"$p = Start-Process powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList ('-NoProfile -ExecutionPolicy Bypass -File "{0}" -Action install -Dir "{1}"' -f $env:TURMO_S, $env:TURMO_D); exit $p.ExitCode"#;
    let st = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", cmd])
        .env("TURMO_S", &script).env("TURMO_D", &dir).creation_flags(NO_WINDOW).status();
    match st {
        Ok(s) if s.success() => {}
        Ok(_) => return fail("cancelled or refused"),
        Err(e) => return fail(&e.to_string()),
    }
    for _ in 0..20 { if helper_up() { return tr("CPU temperature enabled.").into(); } std::thread::sleep(Duration::from_millis(500)); }
    fail("the helper does not answer")
}

/// iOS-style switch; true when clicked this frame.
pub fn toggle(ui: &mut egui::Ui, on: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(11), if on { c_cyan() } else { c_bg3() });
    let x = if on { rect.max.x - 11.0 } else { rect.min.x + 11.0 };
    p.circle_filled(Pos2::new(x, rect.center().y), 8.0, if on { c_on_accent() } else { c_muted() });
    resp.clicked()
}

/// A setting row: title and description on the left, the control on the right.
pub fn row(ui: &mut egui::Ui, title: &str, desc: &str, control: impl FnOnce(&mut egui::Ui)) { row_raw(ui, tr(title), tr(desc), control) }

/// Same, for texts that are already translated (built with `trf`).
pub fn row_raw(ui: &mut egui::Ui, title: &str, desc: &str, control: impl FnOnce(&mut egui::Ui)) {
    row_with(ui, title, |ui| { ui.label(egui::RichText::new(desc).size(12.0).color(c_muted())); }, control)
}

/// Same, with the description drawn by the caller (a clickable path, for one).
/// The control keeps the width it really took (measured one frame ago): the text beside it wraps in what is left, and when
/// that is under 160 px (a narrow window, five buttons) the control goes under the text.
pub fn row_with(ui: &mut egui::Ui, title: &str, desc: impl FnOnce(&mut egui::Ui), control: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(2.0);
    let id = ui.scope_id().with(("settings-row-control", title));
    let ctrl_w = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(CTRL_W);
    let measured = |ui: &mut egui::Ui, control: Box<dyn FnOnce(&mut egui::Ui) + '_>| { ui.push_id("control", control); ui.min_rect().width() }; // same ids whichever way the row is laid out
    let used = if ui.available_width() - ctrl_w - 16.0 < 160.0 {
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(title).size(14.0).strong());
            desc(ui);
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), ui.spacing().interact_size.y), egui::Layout::right_to_left(egui::Align::Center), |ui| measured(ui, Box::new(control))).inner
        }).inner
    } else {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width() - ctrl_w - 16.0);
                ui.label(egui::RichText::new(title).size(14.0).strong());
                desc(ui);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| measured(ui, Box::new(control))).inner
        }).inner
    };
    if (used - ctrl_w).abs() > 1.0 { ui.ctx().data_mut(|d| d.insert_temp(id, used)); ui.ctx().request_discard("settings row: control width measured"); ui.ctx().request_repaint(); }
}

/// Reads settings.json as a JSON object (empty when missing).
pub fn raw() -> Value {
    std::fs::read_to_string(settings::path()).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or_else(|| json!({}))
}

/// Sets `key.sub` in settings.json and keeps the rest of `key`.
pub fn save_nested(key: &str, sub: &str, value: Value) -> String {
    let mut obj = raw().get(key).and_then(Value::as_object).cloned().unwrap_or_default();
    obj.insert(sub.into(), value);
    save_setting(key, Value::Object(obj))
}

impl App {
    pub fn settings_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (_, st, ..) = self.snapshot();
        let ui_state = &mut self.settings_ui;
        if !ui_state.port_init { ui_state.port = st.port.clone(); ui_state.port_init = true; }
        if ui_state.gain_hold.is_none_or(|t| t.elapsed() > Duration::from_millis(1500)) { ui_state.gain = st.gain.map(|g| g as f32); }
        if ui_state.section == 3 && ui_state.helper_polled.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            ui_state.helper = Some(helper_up());
            ui_state.helper_polled = Some(Instant::now());
        }
        if ui_state.section == LOGS && ui_state.logs_polled.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            ui_state.logs = guilog::stats();
            ui_state.logs_polled = Some(Instant::now());
        }
        header(ui, "Settings", "Global configuration, the USB display and system preferences.");
        let bottom = ui.cursor().min.y + ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(190.0, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(190.0);
                for (i, (name, _)) in SECTIONS.iter().enumerate() {
                    let on = self.settings_ui.section == i;
                    let b = egui::Button::new(egui::RichText::new(tr(name)).size(13.5).color(if on { c_text() } else { c_muted() }))
                        .fill(if on { c_bg3() } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).min_size(Vec2::new(ui.available_width(), 34.0));
                    if ui.add(b).clicked() { self.settings_ui.section = i; }
                }
            });
            gap(ui);
            ui.vertical(|ui| {
                card_to(ui, bottom, |ui| {
                    let (name, sub) = SECTIONS[self.settings_ui.section];
                    ui.label(egui::RichText::new(tr(name)).size(16.0).strong());
                    ui.label(egui::RichText::new(tr(sub)).size(12.0).color(c_muted()));
                    match self.settings_ui.section {
                        0 => self.section_display(ui, &st),
                        1 => self.section_colour(ui, &st),
                        2 => self.section_units(ui, &st),
                        3 => self.section_helper(ui, ctx),
                        4 => self.section_port(ui, &st),
                        5 => self.section_startup(ui),
                        6 => self.section_appearance(ui),
                        LOGS => self.section_logs(ui),
                        9 => self.section_backup(ui),
                        _ => self.section_language(ui),
                    }
                });
            });
        });
        self.language_confirm(ctx);
    }

    fn section_logs(&mut self, ui: &mut egui::Ui) {
        let on = raw().get("logging_enabled").and_then(Value::as_bool).unwrap_or(true);
        row(ui, "Write logs", "Turn off to write no log file. Logs help when something goes wrong.", |ui| {
            if toggle(ui, on) {
                guilog::set_enabled(!on);
                *self.note.lock().unwrap() = save_setting("logging_enabled", json!(!on));
            }
        });
        let (days, mb) = guilog::rules();
        let pick = |ui: &mut egui::Ui, key: &str, cur: u32, all: &[u32]| {
            let labels: Vec<(String, String)> = all.iter().map(|v| (v.to_string(), v.to_string())).collect();
            let opts: Vec<(&str, &str)> = labels.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            segmented(ui, &cur.to_string(), &opts).map(|v| save_setting(key, json!(v.parse::<u32>().unwrap_or(cur))))
        };
        let mut saved = None;
        row(ui, "Keep logs for", "Days an old log file is kept.", |ui| saved = saved.take().or(pick(ui, "log_keep_days", days, &guilog::KEEP_DAYS)));
        row(ui, "Size limit", "Megabytes in all; the oldest logs go first.", |ui| saved = saved.take().or(pick(ui, "log_max_mb", mb, &guilog::MAX_MB)));
        if let Some(n) = saved { *self.note.lock().unwrap() = n; self.settings_ui.logs_note.clear(); }
        let (n, bytes) = self.settings_ui.logs;
        let now = format!("{n} {}, {:.1} MB{}", tr("files"), bytes as f64 / 1048576.0, if self.settings_ui.logs_note.is_empty() { String::new() } else { format!("\n{}", self.settings_ui.logs_note) });
        row_raw(ui, tr("Now"), &now, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if small_btn(ui, "Open folder").clicked() {
                    let dir = guilog::dir();
                    let _ = std::fs::create_dir_all(&dir);
                    if std::process::Command::new("explorer").arg(&dir).creation_flags(NO_WINDOW).spawn().is_err() {
                        self.settings_ui.logs_note = tr("Could not open the logs folder").into();
                    }
                }
                if small_btn(ui, "Clean now").clicked() {
                    let (removed, freed) = guilog::sweep(days, mb);
                    self.settings_ui.logs_note = if removed == 0 { tr("Nothing to remove: every log is within the days and the size you chose.").into() }
                        else { format!("{removed} {}, {:.1} MB", tr("files removed"), freed as f64 / 1048576.0) };
                    self.settings_ui.logs = guilog::stats();
                    self.settings_ui.logs_polled = Some(Instant::now());
                }
            });
        });
    }

    fn section_backup(&mut self, ui: &mut egui::Ui) {
        let json = [("JSON", "*.json")];
        let mut say = None;
        let note = self.note.clone();
        row_with(ui, tr("Export settings"), |ui| crate::about_page::path_label(ui, &note, &crate::about_page::pshown(&settings::path()), 12.0, false), |ui| {
            if small_btn(ui, "Export settings").clicked() {
                if let Some(to) = filedlg::save(tr("Export settings"), &json, "turmo-settings.json", "json") {
                    say = Some(match transfer::export_settings(&settings::path(), &to) {
                        Ok(()) => format!("{} · {}", tr("Exported"), crate::about_page::pshown(&to)),
                        Err(e) => format!("{}: {e}", tr("Could not export the settings")),
                    });
                }
            }
        });
        row_raw(ui, tr("Import settings"), "settings.json.bak", |ui| {
            if small_btn(ui, "Import settings").clicked() {
                if let Some(from) = filedlg::open(tr("Import settings"), &json) {
                    say = Some(match transfer::import_settings(&from, &settings::path()) {
                        Ok(()) => {
                            let now = raw(); // what the GUI keeps in memory follows the file; the Monitor already does
                            if let Some(l) = now.get("language").and_then(Value::as_str) { i18n::set(l); }
                            let look = appearance::Look::from(&now);
                            (self.look.minimal, self.look.compact, self.look.smooth, self.look.font) = (look.minimal, look.compact, look.smooth, look.font);
                            LIGHT.store(now.get("app_mode").and_then(Value::as_str) == Some("light"), Relaxed);
                            visuals(ui.ctx());
                            ui.ctx().set_zoom_factor(look.font);
                            format!("{} · {}", tr("Imported"), crate::about_page::pshown(&from))
                        }
                        Err(e) => format!("{}: {e}", tr("Could not import the settings")),
                    });
                }
            }
        });
        if let Some(s) = say { *self.note.lock().unwrap() = s; }
    }

    fn section_language(&mut self, ui: &mut egui::Ui) {
        row(ui, "Language", "Language of this window.", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (code, name) in i18n::LANGS.into_iter().rev() { // the row lays its controls out right to left
                    if chip(ui, name, i18n::code() == code, 92.0) && i18n::code() != code { self.settings_ui.ask_lang = Some(code); }
                }
            });
        });
    }

    /// The question is written in the language that is offered; the language changes only on Yes (as in v3).
    pub fn language_confirm(&mut self, ctx: &egui::Context) {
        let Some(code) = self.settings_ui.ask_lang else { return };
        let (title, question, yes, no) = i18n::prompt(code);
        let mut choice = 0; // 1 = no, 2 = yes
        let m = egui::Modal::new(egui::Id::unique("confirm-language")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(egui::RichText::new(title).size(16.0).strong());
            ui.add_space(6.0);
            ui.label(question);
            ui.add_space(12.0);
            ui.columns(2, |b| {
                if b[0].add(egui::Button::new(centred(egui::RichText::new(no))).min_size(Vec2::new(b[0].available_width(), BTN_BIG))).clicked() { choice = 1; }
                let fill = egui::Button::new(centred(egui::RichText::new(yes).strong().color(c_on_accent()))).fill(c_cyan()).min_size(Vec2::new(b[1].available_width(), BTN_BIG));
                if b[1].add(fill).clicked() { choice = 2; }
            });
        });
        if choice == 0 && m.should_close() { choice = 1; }
        if choice == 0 { return; }
        self.settings_ui.ask_lang = None;
        if choice == 2 {
            i18n::set(code);
            *self.note.lock().unwrap() = save_setting("language", json!(code));
            crate::guilog::line(&format!("language: {code}"));
        }
    }

    fn section_display(&mut self, ui: &mut egui::Ui, st: &Settings) {
        ui.add_space(4.0);
        self.display_controls(ui, st, false); // brightness lives on Monitor, Live Preview and the tray panel
        let gpus = self.settings_ui.gpus.get_or_insert_with(turmo_monitor::telemetry::gpu_names).clone();
        if gpus.len() > 1 {
            let cur = raw().get("gpu_index").and_then(Value::as_u64).map_or(0, |i| i as usize).min(gpus.len() - 1);
            row(ui, "Graphics card", "Which card the GPU readings come from. Applies when the Monitor restarts.", |ui| {
                egui::ComboBox::from_id_salt("gpu-pick").width(220.0).selected_text(gpus[cur].clone()).show_ui(ui, |ui| {
                    for (i, name) in gpus.iter().enumerate() {
                        if ui.selectable_label(i == cur, name).clicked() && i != cur { self.save("gpu_index", json!(i)); }
                    }
                });
            });
        }
    }

    fn section_colour(&mut self, ui: &mut egui::Ui, st: &Settings) {
        row(ui, "Colour correction", "Evens out the screen's blue-heavy greys. Off sends the picture unchanged.", |ui| {
            if toggle(ui, st.color_correction) { self.save("color_correction", json!(!st.color_correction)); }
        });
        let mut changed = false;
        for (i, (title, desc)) in [("Red", "Less red makes whites bluer."), ("Green", "Less green makes whites pinker."), ("Blue", "Less blue makes whites warmer.")].into_iter().enumerate() {
            row(ui, title, desc, |ui| {
                ui.spacing_mut().slider_width = 170.0;
                let r = ui.add(egui::Slider::new(&mut self.settings_ui.gain[i], 70.0..=130.0).integer().suffix(" %"));
                if r.dragged() { self.settings_ui.gain_hold = Some(Instant::now()); }
                if r.drag_stopped() || (r.changed() && !r.dragged()) { self.settings_ui.gain_hold = Some(Instant::now()); changed = true; }
            });
        }
        if changed {
            let g = self.settings_ui.gain.map(|v| v.round() as i64);
            self.save("color_gain", json!({"r": g[0], "g": g[1], "b": g[2]}));
        }
        row(ui, "Reset colours", "Back to 100% for red, green and blue.", |ui| {
            if small_btn(ui, "Reset").clicked() {
                self.settings_ui.gain = [100.0; 3];
                self.settings_ui.gain_hold = Some(Instant::now());
                self.save("color_gain", json!({"r": 100, "g": 100, "b": 100}));
            }
        });
    }

    fn section_units(&mut self, ui: &mut egui::Ui, st: &Settings) {
        let units = raw().get("units").cloned().unwrap_or(Value::Null);
        let cur = |k: &str, d: &str| units.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
        let temp = if st.fahrenheit { "fahrenheit" } else { "celsius" }.to_string();
        let rows: [(&str, &str, &str, String, [(&str, &str); 2]); 3] = [
            ("Temperature", "Celsius or Fahrenheit.", "temp", temp, [("celsius", "Celsius"), ("fahrenheit", "Fahrenheit")]),
            ("Clock", "12 or 24 hour clock.", "clock", cur("clock", "24h"), [("12h", "12 h"), ("24h", "24 h")]),
            ("Data", "Automatic or manual data units.", "data", cur("data", "auto"), [("auto", "Auto"), ("manual", "Manual")]),
        ];
        for (title, desc, key, now, opts) in rows {
            row(ui, title, desc, |ui| {
                ui.horizontal(|ui| {
                    if let Some(v) = segmented(ui, &now, &opts) { *self.note.lock().unwrap() = save_nested("units", key, json!(v)); }
                });
            });
        }
    }

    fn section_helper(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let txt = match self.settings_ui.helper {
            Some(true) => trf("Helper: running ({addr})", &[("addr", HELPER_ADDR)]),
            Some(false) => tr("Helper: not running").to_string(),
            None => tr("Helper: checking…").to_string(),
        };
        row_raw(ui, tr("Temperature helper"), &txt, |ui| {
            if small_btn(ui, "Check again").clicked() { self.settings_ui.helper = Some(helper_up()); self.settings_ui.helper_polled = Some(Instant::now()); }
        });
        let free = self.settings_ui.helper != Some(true) && !*self.busy.lock().unwrap();
        row(ui, "Install or remove", "Sets up the elevated scheduled task (one Windows prompt).", |ui| {
            if ui.add_enabled(free, egui::Button::new(tr("Enable CPU temperature"))).clicked() {
                self.run(ctx, || { let m = enable_helper(); crate::guilog::line(&format!("helper: {m}")); m });
                self.settings_ui.helper = None;
            }
        });
        row(ui, "PawnIO driver", "Needed by the helper on some CPUs.", |ui| {
            if small_btn(ui, "Get PawnIO (pawnio.eu)").clicked() {
                let _ = std::process::Command::new("cmd").args(["/C", "start", "", "https://pawnio.eu"]).creation_flags(NO_WINDOW).spawn();
            }
        });
    }

    fn section_startup(&mut self, ui: &mut egui::Ui) {
        let (cur, ours) = (startup::current(), startup::command());
        let on = cur.is_some() && cur == ours;
        let desc = match &cur {
            None => tr("Off.").to_string(),
            Some(_) if on => tr("On: opens hidden in the tray and starts the Monitor.").to_string(),
            Some(c) => trf("Another entry starts: {c}. Switching on replaces it.", &[("c", c)]),
        };
        row_raw(ui, tr("Start with Windows"), &desc, |ui| {
            if toggle(ui, on) {
                *self.note.lock().unwrap() = match startup::set(!on) {
                    Ok(()) => tr(if on { "Startup disabled." } else { "Startup enabled." }).into(),
                    Err(e) => e,
                };
            }
        });
        for (key, title, desc, dflt) in [
            ("close_to_tray", "Hide to tray on close", "The close button sends the window to the tray. Off: it quits TURMO.", true),
            ("autostart_monitor", "Start Monitor when TURMO opens", "Brings the display up as soon as the window opens.", false),
            (QUICK_PANEL_KEY, "Quick panel on tray click", "A click on the tray icon opens a small panel above the taskbar; a double click opens this window.", true),
            (crate::SPLASH_KEY, "Loading animation", "Show the TURMO logo while the window opens.", true),
            (LINK_NOTICE_KEY, "Windows notification", "A message from the tray icon when the display is disconnected or connected again.", true),
        ] {
            let on = raw().get(key).and_then(Value::as_bool).unwrap_or(dflt);
            row(ui, title, desc, |ui| { if toggle(ui, on) { *self.note.lock().unwrap() = save_setting(key, json!(!on)); } });
        }
    }

    fn section_port(&mut self, ui: &mut egui::Ui, st: &Settings) {
        row(ui, "COM port override", "Empty means automatic detection.", |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.settings_ui.port).desired_width(150.0).hint_text("auto"));
            if r.lost_focus() {
                let p = self.settings_ui.port.trim().to_string();
                if p != st.port { self.save("port", json!(p)); }
                self.settings_ui.port = p;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_control_never_covers_the_text_beside_it() {
        // 5 buttons (about 330 px) and a long French sentence: in narrow windows the control goes under the text, in wide ones beside it.
        let desc_text = "Nombre de jours pendant lesquels un ancien journal est gardé, puis supprimé au démarrage suivant.";
        for width in [360.0_f32, 400.0, 540.0, 900.0, 1200.0] {
            let ctx = egui::Context::default();
            for frame in 0..3 { // the control width is measured on the first frame and used on the next
                let rects = std::cell::Cell::new((egui::Rect::NOTHING, egui::Rect::NOTHING));
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 600.0))), ..Default::default() };
                let _ = ctx.run_ui(input, |ui| { {
                    row_with(ui, "Garder les journaux",
                        |ui| { rects.set((ui.label(desc_text).rect, rects.get().1)); },
                        |ui| { let r = ui.scope(|ui| { for n in ["1", "3", "7", "14", "30"] { ui.add_sized([60.0, 26.0], egui::Button::new(n)); } }).response.rect; rects.set((rects.get().0, r)); });
                } });
                let (text, control) = rects.get();
                assert!(text.is_finite() && control.is_finite(), "width {width}, frame {frame}: a rect was never drawn");
                assert!(!text.intersects(control), "width {width}, frame {frame}: text {text:?} is covered by the control {control:?}");
                if width < 450.0 { assert!(control.min.y >= text.max.y, "width {width}: the control should be under the text ({text:?} / {control:?})"); }
            }
        }
    }

    #[test]
    fn nested_save_keeps_the_other_keys() {
        let _g = crate::theme_editor::ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("turmo-gui-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("TURMO")).unwrap();
        std::fs::write(dir.join("TURMO").join("settings.json"), r#"{"theme":"x","units":{"temp":"celsius","clock":"24h"}}"#).unwrap();
        unsafe { std::env::set_var("APPDATA", &dir) };
        save_nested("units", "temp", json!("fahrenheit"));
        save_nested("color_gain", "r", json!(90));
        let v = raw();
        assert_eq!((v["theme"].as_str(), v["units"]["temp"].as_str(), v["units"]["clock"].as_str(), v["color_gain"]["r"].as_i64()),
                   (Some("x"), Some("fahrenheit"), Some("24h"), Some(90)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
