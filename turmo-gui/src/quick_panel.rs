//! Tray quick panel (v3 quick_panel.py): a left click on the tray icon opens a small card above the taskbar with the Monitor state,
//! CPU / GPU / RAM, Start / Stop, brightness and "Open TURMO". It is a second egui window drawn from the main `ui()` pass.
use super::*;

const W: f32 = 300.0;
const H: f32 = 300.0;
const MARGIN: f32 = 12.0;
const SLIDE: f32 = 24.0;
const SLIDE_MS: u128 = 150;
/// Focus loss is ignored right after opening: the click on the tray icon is still settling.
const GRACE: Duration = Duration::from_millis(500);
/// A click on the icon takes the focus away (closing the panel) and then arrives: it must not reopen it.
const REOPEN: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Panel {
    opened: Option<Instant>,
    closed: Option<Instant>,
    /// Final top-left corner (logical px) and the work area it came from.
    pos: Pos2,
    focused: bool,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Pt { x: i32, y: i32 }
#[repr(C)]
#[derive(Default)]
struct MonitorInfo { size: u32, monitor: [i32; 4], work: [i32; 4], flags: u32 }
unsafe extern "system" {
    fn GetCursorPos(p: *mut Pt) -> i32;
    fn MonitorFromPoint(p: Pt, flags: u32) -> isize;
    fn GetMonitorInfoW(m: isize, info: *mut MonitorInfo) -> i32;
}

/// Work area (left, top, right, bottom, physical px) of the screen under the mouse; None if Windows says no.
fn work_area() -> Option<[i32; 4]> {
    let mut p = Pt::default();
    let mut info = MonitorInfo { size: size_of::<MonitorInfo>() as u32, ..Default::default() };
    unsafe {
        GetCursorPos(&mut p);
        (GetMonitorInfoW(MonitorFromPoint(p, 2 /* NEAREST */), &mut info) != 0).then_some(info.work)
    }
}

/// Top-left corner (logical px) of a `w` x `h` panel: bottom right of the work area, `MARGIN` from the right edge.
fn panel_pos(work: [i32; 4], ppp: f32, w: f32, h: f32) -> Pos2 {
    let [l, t, r, b] = work.map(|v| v as f32 / ppp);
    Pos2::new((r - w - MARGIN).max(l), (b - h).max(t))
}

/// Bar colour: red from 90 %, orange from 75 %, else the accent.
fn level(pct: f64) -> Color32 { if pct >= 90.0 { c_crit() } else if pct >= 75.0 { c_warn() } else { c_cyan() } }

/// "36% 57°", "36%" without a temperature, "—" without a load.
fn meter_text(load: Option<f64>, temp: Option<f64>) -> String {
    match (load, temp) { (None, _) => "—".into(), (Some(l), None) => format!("{l:.0}%"), (Some(l), Some(t)) => format!("{l:.0}% {t:.0}°") }
}

pub(crate) fn meter(ui: &mut egui::Ui, name: &str, load: Option<f64>, temp: Option<f64>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    let p = ui.painter();
    let (label_w, value_w) = (40.0, 74.0);
    p.text(Pos2::new(rect.min.x, rect.center().y), egui::Align2::LEFT_CENTER, name, FontId::proportional(11.5), c_muted());
    let track = Rect::from_center_size(Pos2::new(rect.min.x + label_w + (rect.width() - label_w - value_w) / 2.0, rect.center().y), Vec2::new(rect.width() - label_w - value_w, 6.0));
    p.rect_filled(track, CornerRadius::same(3), c_bg3());
    if let Some(l) = load {
        let fill = Rect::from_min_size(track.min, Vec2::new(track.width() * (l / 100.0).clamp(0.0, 1.0) as f32, track.height()));
        p.rect_filled(fill, CornerRadius::same(3), level(l));
    }
    p.text(Pos2::new(rect.max.x, rect.center().y), egui::Align2::RIGHT_CENTER, meter_text(load, temp), FontId::proportional(11.5), c_text());
}

impl App {
    /// Called every pass of the main window: handles the tray click, draws the panel while it is open.
    pub fn quick_panel(&mut self, ctx: &egui::Context) {
        if tray::PANEL_CLICK.swap(false, Relaxed) {
            if !settings_page::raw().get(settings_page::QUICK_PANEL_KEY).and_then(Value::as_bool).unwrap_or(true) { tray::show(); }
            else if self.panel.opened.is_some() { self.close_panel(); }
            else if self.panel.closed.is_none_or(|t| t.elapsed() > REOPEN) {
                let ppp = ctx.pixels_per_point();
                // shortcut: the scale of the main window is used for the screen under the mouse; fix if the screens have different scales
                self.panel.pos = work_area().map_or(Pos2::new(100.0, 100.0), |w| panel_pos(w, ppp, W, H));
                self.panel.opened = Some(Instant::now());
                self.panel.focused = false;
            }
        }
        let Some(since) = self.panel.opened else { return };
        let (readings, st) = { let g = self.shared.lock().unwrap(); (g.readings.clone(), g.settings.clone()) };
        let (running, busy, port) = (self.running.is_some(), *self.busy.lock().unwrap(), self.port_text(&st));
        let id = egui::ViewportId::from_hash_of("quick-panel");
        let t = since.elapsed();
        let slide = if (t.as_millis()) < SLIDE_MS { let k = 1.0 - t.as_millis() as f32 / SLIDE_MS as f32; SLIDE * k * k } else { 0.0 };
        let pos = self.panel.pos + Vec2::new(0.0, slide);
        let builder = egui::ViewportBuilder::default().with_title("TURMO quick panel").with_decorations(false).with_resizable(false).with_transparent(true)
            .with_always_on_top().with_taskbar(false).with_has_shadow(false).with_inner_size([W, H]).with_position(pos);
        let mut close = false;
        let mut open_main = false;
        ctx.show_viewport_immediate(id, builder, |ui, _| {
            let ctx = ui.ctx().clone();
            if slide > 0.0 { ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos)); ctx.request_repaint(); }
            if since.elapsed() < Duration::from_millis(100) { ctx.send_viewport_cmd(egui::ViewportCommand::Focus); }
            if since.elapsed() < Duration::from_millis(400) { { let l = c_line(); crate::tray::round_panel([l.r(), l.g(), l.b()]); } }
            let focused = ctx.input(|i| i.viewport().focused);
            if focused == Some(true) { self.panel.focused = true; }
            // closes on Esc or when the focus goes elsewhere; a panel that never got the focus closes by itself after 2 s
            let lost = since.elapsed() > GRACE && (self.panel.focused && focused == Some(false) || since.elapsed() > Duration::from_secs(2) && !self.panel.focused);
            if lost || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(c_bg1()).inner_margin(Margin::same(14)))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("TURMO").strong().size(13.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if running { badge(ui, tr("running"), c_green()) } else { badge(ui, tr("stopped"), c_muted()) }
                        });
                    });
                    ui.label(egui::RichText::new(&port).size(11.5).color(c_muted()));
                    ui.add_space(6.0);
                    for (name, load, temp) in [("CPU", "cpu.load", Some("cpu.temp")), ("GPU", "gpu.load", Some("gpu.temp")), ("RAM", "mem.load", None)] {
                        meter(ui, name, val(&readings, load), temp.and_then(|k| val(&readings, k)));
                    }
                    ui.add_space(8.0);
                    let ((text, (fill, fg)), job): ((&str, _), fn() -> String) = if running { (("Stop Monitor", pal_plain()), stop_monitor) } else { (("Start Monitor", pal_primary()), start_monitor) };
                    let b = egui::Button::new(centred(egui::RichText::new(tr(text)).size(13.0).strong().color(fg))).fill(fill).min_size(Vec2::new(ui.available_width(), BTN_BIG));
                    if ui.add_enabled(!busy, b).clicked() { self.run(&ctx, job); }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Brightness")).size(11.5).color(c_muted()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(egui::RichText::new(format!("{} %", self.bright.round() as i64)).size(11.5)));
                    });
                    if self.bright_hold.is_none_or(|t| t.elapsed() > Duration::from_millis(1500)) { self.bright = st.brightness as f32; }
                    ui.spacing_mut().slider_width = ui.available_width();
                    let r = ui.add(egui::Slider::new(&mut self.bright, 10.0..=100.0).integer().show_value(false));
                    if r.dragged() { self.bright_hold = Some(Instant::now()); }
                    if r.drag_stopped() || (r.changed() && !r.dragged()) {
                        self.bright_hold = Some(Instant::now());
                        self.save("brightness", json!(self.bright.round() as i64));
                    }
                    ui.add_space(4.0);
                    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                    if r.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
                    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, tr("Open TURMO"), FontId::proportional(12.5), if r.hovered() { c_text() } else { c_cyan() });
                    if r.clicked() { open_main = true; }
                });
        });
        if open_main { tray::show(); close = true; }
        if close { self.close_panel(); ctx.request_repaint_of(egui::ViewportId::ROOT); }
    }

    fn close_panel(&mut self) { self.panel.opened = None; self.panel.closed = Some(Instant::now()); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sits_bottom_right_of_the_work_area() {
        // 1920x1080 screen, 48 px taskbar: work area ends at 1032
        assert_eq!(panel_pos([0, 0, 1920, 1032], 1.0, 300.0, 300.0), Pos2::new(1608.0, 732.0));
        // 150 % scale: the same area is 1280 x 688 logical px
        assert_eq!(panel_pos([0, 0, 1920, 1032], 1.5, 300.0, 300.0), Pos2::new(968.0, 388.0));
        // never past the top-left corner of a small area; a second screen keeps its own offset
        assert_eq!(panel_pos([-400, 20, -200, 220], 1.0, 300.0, 300.0), Pos2::new(-400.0, 20.0));
    }

    #[test]
    fn bar_colour_and_text() {
        assert_eq!(level(10.0), c_cyan());
        assert_eq!(level(75.0), c_warn());
        assert_eq!(level(89.9), c_warn());
        assert_eq!(level(90.0), c_crit());
        assert_eq!(meter_text(Some(36.4), Some(57.2)), "36% 57°");
        assert_eq!(meter_text(Some(36.6), None), "37%");
        assert_eq!(meter_text(None, Some(50.0)), "—");
    }
}
