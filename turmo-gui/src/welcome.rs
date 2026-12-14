//! First-run dialog: language, display found, CPU temperature helper, look. Shown when settings.json did not exist at
//! start (never on an upgrade); `first_run_pending` stays in settings.json until Done, so a crash shows it again.
use super::*;

const KEY: &str = "first_run_pending";

/// True when neither settings.json nor the logs folder existed before this run (read before guilog creates it): a real first install.
static FRESH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn probe() { FRESH.store(!settings::path().exists() && !guilog::dir().exists(), Relaxed); }

#[derive(Default)]
pub struct Welcome {
    open: bool,
    helper: Option<bool>,
    display: bool,
    /// Answer of the last registry scan (`reg query` runs on its own thread: it must not block a frame).
    found: Arc<std::sync::atomic::AtomicBool>,
    /// A scan is running: a slow `reg query` must not pile up one thread per poll.
    scanning: Arc<std::sync::atomic::AtomicBool>,
    polled: Option<Instant>,
}

/// True when the dialog is due. A missing settings.json starts the first run and writes the flag.
pub fn start() -> Welcome {
    let path = settings::path();
    if !path.exists() && FRESH.load(Relaxed) { // an upgrader may have no settings.json yet: the logs folder tells
        let _ = save_setting(KEY, json!(true));
    }
    Welcome { open: pending(&settings_page::raw()), ..Default::default() }
}

fn pending(v: &Value) -> bool { v.get(KEY).and_then(Value::as_bool).unwrap_or(false) }

impl App {
    pub fn welcome_dialog(&mut self, ctx: &egui::Context) {
        if !self.welcome.open { return; }
        if self.welcome.polled.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.welcome.helper = Some(settings_page::helper_up());
            if !self.welcome.scanning.swap(true, Relaxed) {
                let (found, scanning) = (self.welcome.found.clone(), self.welcome.scanning.clone());
                std::thread::spawn(move || { found.store(!scan_ports().is_empty(), Relaxed); scanning.store(false, Relaxed); });
            }
            self.welcome.polled = Some(Instant::now());
        }
        self.welcome.display = self.welcome.found.load(Relaxed) || self.link.as_ref().is_some_and(|(s, _)| s.eq_ignore_ascii_case("connected"));
        let free = !*self.busy.lock().unwrap();
        let (mut done, mut enable, mut lang, mut minimal) = (false, false, None, None);
        egui::Modal::new(egui::Id::unique("welcome")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(egui::RichText::new(tr("Welcome to TURMO")).size(18.0).strong());
            ui.add_space(4.0);
            ui.label(egui::RichText::new(tr("Four quick checks. You can change all of this later in Settings.")).size(12.0).color(c_muted()));
            ui.add_space(8.0);
            settings_page::row_raw(ui, tr("Language"), "", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (code, name) in i18n::LANGS.into_iter().rev() { // the row lays its controls out right to left
                        if chip(ui, name, i18n::code() == code, 92.0) && i18n::code() != code { lang = Some(code); }
                    }
                });
            });
            let (txt, col) = if self.welcome.display { (tr("Connected"), c_green()) } else { (tr("Not found"), c_muted()) };
            settings_page::row(ui, "Display", "Plug it in and switch it on, the app will find it.", |ui| { ui.label(egui::RichText::new(txt).color(col)); });
            let up = self.welcome.helper == Some(true);
            settings_page::row(ui, "CPU temperature", "Helper that reads the CPU sensor.", |ui| {
                if up { ui.label(egui::RichText::new(tr("Enabled")).color(c_green())); }
                else if ui.add_enabled(free, egui::Button::new(tr("Enable (one-time admin prompt)"))).clicked() { enable = true; }
            });
            settings_page::row_raw(ui, tr("Look"), "", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (on, name) in [(true, "Minimalist"), (false, "Default")] {
                        if chip(ui, name, self.look.minimal == on, 92.0) && self.look.minimal != on { minimal = Some(on); }
                    }
                });
            });
            ui.add_space(10.0);
            done = btn(ui, true, "Done", "", (c_cyan(), c_on_accent()), ui.available_width());
        }); // no way to close it but Done: Esc and a click outside do nothing
        if let Some(code) = lang {
            i18n::set(code);
            *self.note.lock().unwrap() = save_setting("language", json!(code));
        }
        if let Some(on) = minimal { self.set_minimal(on); }
        if enable {
            self.run(ctx, || { let m = settings_page::enable_helper(); crate::guilog::line(&format!("helper: {m}")); m });
            self.welcome.helper = None;
            self.welcome.polled = None;
        }
        if done {
            self.welcome.open = false;
            *self.note.lock().unwrap() = save_setting(KEY, json!(false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flag_is_read_as_a_bool_and_defaults_to_off() {
        assert!(pending(&json!({"first_run_pending": true})));
        assert!(!pending(&json!({"first_run_pending": false})));
        assert!(!pending(&json!({"language": "en"})));
        assert!(!pending(&json!({"first_run_pending": "yes"})));
    }

    #[test]
    fn only_a_missing_settings_file_starts_the_first_run() {
        let _g = crate::theme_editor::ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("turmo-welcome-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        unsafe { std::env::set_var("APPDATA", &root); }
        FRESH.store(false, Relaxed);
        assert!(!start().open, "no file but an older install: no Welcome");
        FRESH.store(true, Relaxed);
        assert!(start().open, "no file, nothing before: first run");
        assert!(start().open, "still pending until Done");
        save_setting(KEY, json!(false));
        assert!(!start().open, "Done was pressed");
        std::fs::write(settings::path(), r#"{"language":"fr"}"#).unwrap();
        assert!(!start().open, "an upgrade has a settings file and no flag");
        let _ = std::fs::remove_dir_all(root);
    }
}
