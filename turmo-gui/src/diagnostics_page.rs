//! Diagnostics page: four status tiles, background workers, the Monitor's live log, recent problems and
//! recovery actions. The v4 Monitor writes only warnings and errors on its error stream (`monitor_stderr.txt`),
//! so that file is the log; it has no timestamps. Serial latency is the Monitor's last frame write time (`write_ms` in its status file),
//! the Tray worker (no tray yet), Flush buffer and Hardware reset (no documented device command, as in v3).
use super::*;
use std::io::{Read, Seek, SeekFrom};

const TAIL: u64 = 65536;
const KEEP: usize = 300;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level { Info, Warn, Err }

#[derive(Default)]
pub struct Diag {
    cleared: u64,
    log: Vec<(Level, String)>,
    polled: Option<Instant>,
    helper: bool,
    helper_polled: Option<Instant>,
    cpu: Option<(Instant, u64)>,
    cpu_pct: Option<f32>,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn GetProcessTimes(h: isize, creation: *mut u64, exit: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
}

/// CPU time (kernel + user, 100 ns units) used so far by this process.
fn cpu_time() -> Option<u64> {
    let (mut c, mut e, mut k, mut u) = (0u64, 0u64, 0u64, 0u64);
    // SAFETY: the pseudo-handle of the current process is always valid; the four out-pointers are live locals.
    let ok = unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) } != 0;
    ok.then_some(k + u)
}

/// Lines of the log with their level, from the prefix the Monitor writes ("ERROR:" / "WARN:").
pub fn parse_log(text: &str) -> Vec<(Level, String)> {
    text.lines().map(str::trim_end).filter(|l| !l.is_empty()).map(|l| {
        let up = l.trim_start().to_ascii_uppercase();
        let level = if up.starts_with("ERROR") || up.starts_with("FATAL") { Level::Err } else if up.starts_with("WARN") { Level::Warn } else { Level::Info };
        (level, l.to_string())
    }).collect()
}

/// The last `limit` warnings and errors, oldest first.
pub fn problems(entries: &[(Level, String)], limit: usize) -> Vec<(Level, String)> {
    let all: Vec<_> = entries.iter().filter(|e| e.0 != Level::Info).cloned().collect();
    all[all.len().saturating_sub(limit)..].to_vec()
}

fn log_path() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("TURMO").join("monitor_stderr.txt")) }

/// (text from the tail of the file but never before `from`, file size). A file that shrank (the GUI truncates it
/// at each Monitor start) restarts the clear point at 0.
fn read_log(from: u64) -> (String, u64) {
    let Some(mut f) = log_path().and_then(|p| std::fs::File::open(p).ok()) else { return (String::new(), 0) };
    let len = f.metadata().map_or(0, |m| m.len());
    let start = if from > len { 0 } else { from }.max(len.saturating_sub(TAIL));
    let mut buf = Vec::new();
    if f.seek(SeekFrom::Start(start)).is_err() || f.read_to_end(&mut buf).is_err() { return (String::new(), len); }
    (String::from_utf8_lossy(&buf).into_owned(), len)
}

/// (word, colour, line under it) for the Connection tile.
pub fn connection<'a>(running: bool, link: Option<(&str, &str)>, ports: &[String]) -> (&'a str, Color32, String) {
    match (running, link) {
        (true, Some((state, port))) => match state {
            "connected" => (tr("Connected"), c_green(), format!("{port} (1A86:5722)")),
            "busy" => (tr("Busy"), c_warn(), tr("Port in use by another program").into()),
            "retrying" => (tr("Reconnecting"), c_warn(), tr("The Monitor keeps trying by itself").into()),
            _ => (tr("Not found"), c_crit(), tr("The Monitor keeps trying by itself").into()),
        },
        _ => match ports.first() {
            Some(p) => (tr("Detected"), c_cyan(), trf("{p}: the Monitor is stopped", &[("p", p)])),
            None => (tr("Disconnected"), c_crit(), tr("No TURMO display found").into()),
        },
    }
}

fn tile(ui: &mut egui::Ui, w: f32, title: &str, value: &str, sub: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 92.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(12), c_bg2(), Stroke::new(1.0, c_line()), StrokeKind::Inside);
    p.text(rect.min + Vec2::new(14.0, 12.0), egui::Align2::LEFT_TOP, tr(title).to_uppercase(), FontId::proportional(10.5), c_muted());
    p.circle_filled(Pos2::new(rect.max.x - 22.0, rect.min.y + 22.0), 5.0, color);
    p.text(rect.min + Vec2::new(14.0, 32.0), egui::Align2::LEFT_TOP, value, FontId::monospace(if value.chars().count() < 10 { 22.0 } else { 17.0 }), color);
    p.text(rect.min + Vec2::new(14.0, 66.0), egui::Align2::LEFT_TOP, sub, FontId::proportional(11.5), c_muted());
}

fn card_title(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(egui::RichText::new(tr(title)).size(15.0).strong());
    if !sub.is_empty() { ui.label(egui::RichText::new(tr(sub)).size(12.0).color(c_muted())); }
    ui.add_space(8.0);
}

/// One worker row; true when its Restart button was clicked.
fn worker(ui: &mut egui::Ui, name: &str, state: &str, color: Color32, restart: Option<bool>) -> bool {
    let mut clicked = false;
    egui::Frame::new().fill(c_bg1()).stroke(Stroke::new(1.0, c_line())).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr(name)).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(enabled) = restart { clicked = ui.add_enabled(enabled, egui::Button::new(tr("Restart"))).clicked(); }
                    ui.label(egui::RichText::new(state).monospace().color(color));
                });
            });
        });
    ui.add_space(6.0);
    clicked
}

impl App {
    fn diag_poll(&mut self) {
        if self.diag.polled.is_some_and(|t| t.elapsed() < Duration::from_millis(700)) { return; }
        let (text, len) = read_log(self.diag.cleared);
        self.diag.cleared = self.diag.cleared.min(len);
        let mut log = parse_log(&text);
        log.drain(..log.len().saturating_sub(KEEP));
        self.diag.log = log;
        if self.diag.helper_polled.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.diag.helper = settings_page::helper_up();
            self.diag.helper_polled = Some(Instant::now());
        }
        let now = Instant::now();
        let used = cpu_time();
        self.diag.cpu_pct = match (self.diag.cpu, used) {
            (Some((t, c0)), Some(c1)) if t.elapsed() < Duration::from_secs(5) => {
                Some((c1.saturating_sub(c0) as f64 / (t.elapsed().as_secs_f64() * 1e7) * 100.0) as f32)
            }
            _ => None,
        };
        self.diag.cpu = used.map(|c| (now, c));
        self.diag.polled = Some(now);
    }

    fn export_log(&self) -> String {
        let Some(src) = log_path().filter(|p| p.is_file()) else { return tr("No Monitor log yet.").into() };
        let Some(dir) = std::env::var_os("USERPROFILE").map(|d| PathBuf::from(d).join("Documents")) else { return tr("No Documents folder.").into() };
        let _ = std::fs::create_dir_all(&dir);
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let dest = dir.join(format!("turmo_monitor_{secs}.log"));
        match std::fs::copy(src, &dest) { Ok(_) => trf("Logs exported to {path}", &[("path", &dest.display().to_string())]), Err(e) => trf("Could not export the logs: {e}", &[("e", &e.to_string())]) }
    }

    pub fn diagnostics_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.diag_poll();
        let (_, _, _, _, frame_id) = self.snapshot();
        let busy = *self.busy.lock().unwrap();
        let note = self.note.lock().unwrap().clone();
        let running = self.running.is_some();
        header(ui, "Diagnostics & Log", "USB link health, background workers and the live log.");
        let bottom = ui.cursor().min.y + ui.available_height();
        ui.vertical(|ui| {
            let (word, col, sub) = connection(running, self.link.as_ref().map(|(s, p)| (s.as_str(), p.as_str())), &self.ports);
            let w = (ui.available_width() - 3.0 * GAP) / 4.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                tile(ui, w, "Connection", word, &sub, col);
                tile(ui, w, "Frames", &format!("#{frame_id}"), tr("Live Preview frames"), c_cyan());
                tile(ui, w, "Serial latency", &self.write_ms.map_or("—".into(), |m| format!("{m:.0} ms")), tr(if self.write_ms.is_some() { "Last frame written to the screen" } else { "Not measured" }), c_blue());
                tile(ui, w, "App CPU", &self.diag.cpu_pct.map_or("—".into(), |c| format!("{c:.1}%")), tr("This app only"), c_violet());
            });
            gap(ui);
            columns_gap(ui, |c| {
                card(&mut c[0], |ui| {
                    card_title(ui, "Background workers", "Processes and threads that monitor and render.");
                    worker(ui, "GUI", &format!("PID {}", std::process::id()), c_text(), None);
                    let monitor = self.running.map_or((tr("stopped").to_string(), c_muted()), |p| (format!("PID {p}"), c_green()));
                    if worker(ui, "Monitor worker", &monitor.0, monitor.1, Some(!busy && running)) { self.run(ctx, || { stop_monitor(); start_monitor() }); }
                    worker(ui, "Live Preview", if self.preview_on { tr("running") } else { tr("stopped") }, if self.preview_on { c_green() } else { c_muted() }, None);
                    worker(ui, "CPU helper", if self.diag.helper { tr("answering") } else { tr("not answering") }, if self.diag.helper { c_green() } else { c_muted() }, None);
                });
                gap(&mut c[0]);
                card_to(&mut c[0], bottom, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Live log")).size(15.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if small_btn(ui, "Clear").on_hover_text(tr("Empties the view; the log file stays")).clicked() {
                                self.diag.cleared = std::fs::metadata(log_path().unwrap_or_default()).map_or(0, |m| m.len());
                                self.diag.log.clear();
                            }
                        });
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().max_height(260.0).auto_shrink([false, true]).stick_to_bottom(true).show(ui, |ui| {
                        if self.diag.log.is_empty() {
                            ui.label(egui::RichText::new(tr("No Monitor output yet (only warnings and errors are logged here).")).size(12.0).color(c_muted()));
                        }
                        for (level, line) in &self.diag.log {
                            let col = match level { Level::Err => c_crit(), Level::Warn => c_warn(), Level::Info => c_text() };
                            ui.label(egui::RichText::new(line).monospace().size(11.5).color(col));
                        }
                    });
                });

                card(&mut c[1], |ui| {
                    card_title(ui, "Recent errors", "Alerts from the Monitor's log.");
                    let list = problems(&self.diag.log, 6);
                    if list.is_empty() {
                        alert(ui, "No active errors", tr("No error in the recent part of the Monitor log."), c_green());
                    }
                    for (level, line) in &list {
                        alert(ui, if *level == Level::Err { "Error" } else { "Warning" }, line, if *level == Level::Err { c_crit() } else { c_warn() });
                    }
                });
                gap(&mut c[1]);
                card_to(&mut c[1], bottom, |ui| {
                    card_title(ui, "Recovery actions", "Tools for when the USB display freezes.");
                    ui.columns(2, |b| {
                        if button(&mut b[0], !busy && running, "Restart Monitor", "Reset the USB link", true) { self.run(ctx, || { stop_monitor(); start_monitor() }); }
                        if button(&mut b[1], true, "Export logs", "Copy the Monitor log to Documents", false) { *self.note.lock().unwrap() = self.export_log(); }
                    });
                    ui.add_space(4.0);
                    ui.columns(2, |b| {
                        button(&mut b[0], false, "Flush buffer", "No documented device command yet", false);
                        button(&mut b[1], false, "Hardware reset", "No documented device command yet", false);
                    });
                    ui.label(egui::RichText::new(tr("Flush and reset: no documented device command yet.")).size(11.0).color(c_dim()));
                    if !note.is_empty() { ui.add_space(4.0); ui.label(egui::RichText::new(&note).size(12.0).color(c_muted())); }
                });
            });
        });
    }
}

fn alert(ui: &mut egui::Ui, title: &str, text: &str, color: Color32) {
    egui::Frame::new().fill(color.gamma_multiply(0.08)).stroke(Stroke::new(1.0, c_line())).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(tr(title)).strong().color(color));
            ui.label(egui::RichText::new(text).size(12.0).color(c_muted()));
        });
    ui.add_space(6.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_levels_come_from_the_prefix() {
        let e = parse_log("ERROR: theme 'x' cannot be rendered: bad\n\nWARN: no theme of 480x320\nno TURMO port openable\n");
        assert_eq!(e.iter().map(|x| x.0).collect::<Vec<_>>(), [Level::Err, Level::Warn, Level::Info]);
        assert_eq!(e.len(), 3, "blank lines are dropped");
    }

    #[test]
    fn only_the_last_problems_are_kept() {
        let text: String = (0..10).map(|i| format!("ERROR: e{i}\ninfo {i}\n")).collect();
        let p = problems(&parse_log(&text), 6);
        assert_eq!(p.len(), 6);
        assert_eq!(p[0].1, "ERROR: e4");
        assert_eq!(p[5].1, "ERROR: e9");
        assert!(problems(&parse_log("all fine\n"), 6).is_empty());
    }

    #[test]
    fn connection_tile_follows_the_link() {
        assert_eq!(connection(true, Some(("connected", "COM4")), &[]).0, "Connected");
        assert_eq!(connection(true, Some(("busy", "COM4")), &[]).0, "Busy");
        assert_eq!(connection(true, Some(("not_found", "")), &[]).0, "Not found");
        assert_eq!(connection(false, Some(("connected", "COM4")), &["COM4".into()]).0, "Detected", "a stale status does not count when the Monitor is stopped");
        assert_eq!(connection(false, None, &[]).0, "Disconnected");
    }

    #[test]
    fn this_process_has_cpu_time() {
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_millis(60) { std::hint::black_box(0u64.wrapping_add(1)); } // the clock ticks every ~15 ms
        assert!(cpu_time().is_some_and(|t| t > 0));
    }
}
