//! About page: what the app is, the device it drives, where its files live, and the "Update" button (`update.rs`).
//! The feature list says only what the v4 build does today.
use super::*;

const VERSION: &str = crate::VERSION_TAG;
const FEATURES: [&str; 12] = [
    "Real-time CPU, GPU, RAM, network and disk readings",
    "CPU temperature through the elevated helper (Intel for now)",
    "NVIDIA GPU readings through NVML",
    "Themes in portrait and landscape, with a visual editor",
    "Your own themes are saved in your profile and run on the LCD",
    "Built-in themes are protected; create your own in the editor",
    "Automatic USB detection and reconnection",
    "Live preview with a configurable frame rate",
    "Written in Rust: one small native app, no runtime to install",
    "GPU-accelerated interface",
    "Separate Monitor process: the display keeps running while the window is in the tray",
    "No cloud dependency: fully local",
];

/// `path` with the user folder written as `%USERPROFILE%`, as the v3 page does (a screenshot must not show the user name).
pub fn shown(path: &std::path::Path, home: Option<&std::path::Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) => format!("%USERPROFILE%\\{}", rest.display()),
        None => path.display().to_string(),
    }
}

fn fact(ui: &mut egui::Ui, name: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tr(name)).color(c_muted()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.label(egui::RichText::new(value).monospace().size(12.0)); });
    });
}

/// `path` for the screen: the user folder as `%USERPROFILE%` (the real home comes from the environment).
pub fn pshown(path: &std::path::Path) -> String { shown(path, std::env::var_os("USERPROFILE").map(PathBuf::from).as_deref()) }

/// A path as text: a click copies exactly what is shown and says so in the toast.
pub fn path_label(ui: &mut egui::Ui, note: &Arc<Mutex<String>>, text: &str, size: f32, truncate: bool) {
    let mut l = egui::Label::new(egui::RichText::new(text).monospace().size(size)).sense(egui::Sense::click());
    if truncate { l = l.truncate(); }
    let r = ui.add(l).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr("Click to copy"));
    if r.clicked() { ui.ctx().copy_text(text.to_string()); *note.lock().unwrap() = tr("Copied").into(); }
}

fn path_row(ui: &mut egui::Ui, note: &Arc<Mutex<String>>, name: &str, value: &str) {
    ui.label(egui::RichText::new(tr(name)).size(12.0).color(c_muted()));
    path_label(ui, note, value, 11.5, false);
    ui.add_space(6.0);
}

impl App {
    pub fn about_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (_, st, _, _, _) = self.snapshot();
        let note = self.note.clone();
        let port = if st.port.is_empty() { self.ports.first().cloned().unwrap_or_else(|| tr("auto").into()) } else { st.port.clone() };
        let state = self.update.get();
        // the title block on the left, the Update button on the right (v3 header), one request to GitHub only when it is pressed
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(tr("TURMO Display Control")).size(22.0).strong());
                ui.label(egui::RichText::new(format!("{VERSION} · {}", tr("USB display monitor for the TURMO 3.5″ panel"))).size(12.5).color(c_muted()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let busy = matches!(state, update::State::Checking | update::State::Downloading(_));
                let label = match state { update::State::Checking => "Checking for updates...", update::State::Downloading(_) => "Downloading...", _ => "Update" };
                if btn(ui, !busy, label, "", pal_plain(), 150.0) { self.update.check(ctx); }
                let line = match &state {
                    update::State::Latest => Some((trf("You have the latest version ({version}).", &[("version", VERSION)]), c_green())),
                    update::State::Downloading(p) => Some((format!("{} {p} %", tr("Downloading...")), c_muted())),
                    _ => None,
                };
                if let Some((t, col)) = line { ui.label(egui::RichText::new(t).size(12.5).color(col)); }
            });
        });
        ui.add_space(20.0);
        let bottom = ui.cursor().min.y + ui.available_height();
        ui.vertical(|ui| {
            columns_gap(ui, |c| {
                card(&mut c[0], |ui| {
                    caption(ui, "DEVICE");
                    ui.add_space(4.0);
                    fact(ui, "USB ID", "1A86:5722");
                    fact(ui, "Serial chip", "CH340");
                });
                gap(&mut c[0]);
                card_to(&mut c[0], bottom, |ui| {
                    caption(ui, "CONFIGURATION");
                    ui.add_space(6.0);
                    path_row(ui, &note, "Settings file", &pshown(&settings::path()));
                    path_row(ui, &note, "Custom themes", &pshown(&Themes::custom()));
                    fact(ui, "Version", VERSION);
                    fact(ui, "License", "GPL-3.0-or-later");
                    fact(ui, "Display", "480 × 320 / 320 × 480");
                    fact(ui, "Port", &format!("{port} · 115200 baud")); // baud: technical, same in every language
                    ui.add_space(6.0);
                    let log = turmo_monitor::lock::local_dir().join("monitor_stderr.txt");
                    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).and_then(|l| log.strip_prefix(l).ok().map(|r| format!("%LOCALAPPDATA%\\{}", r.display())));
                    path_row(ui, &note, "Monitor log", &local.unwrap_or_else(|| pshown(&log)));
                });
                card_to(&mut c[1], bottom, |ui| {
                    caption(ui, "FEATURES");
                    ui.add_space(6.0);
                    for f in FEATURES {
                        ui.horizontal_top(|ui| {
                            ui.label(egui::RichText::new("●").size(8.0).color(c_cyan()));
                            ui.add(egui::Label::new(egui::RichText::new(tr(f))).wrap());
                        });
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn the_user_folder_is_hidden() {
        let home = Path::new(r"C:\Users\someone");
        assert_eq!(shown(Path::new(r"C:\Users\someone\AppData\Roaming\TURMO\settings.json"), Some(home)), r"%USERPROFILE%\AppData\Roaming\TURMO\settings.json");
        assert_eq!(shown(Path::new(r"D:\data\x.json"), Some(home)), r"D:\data\x.json");
        assert_eq!(shown(Path::new(r"C:\a"), None), r"C:\a");
    }
}
