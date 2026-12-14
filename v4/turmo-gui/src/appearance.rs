//! Look of the window (v3 Settings > Appearance): Default or Minimalist view, UI font scale, compact margins, fade between pages.
//! Read once at start and kept in `App::look`, so the per-frame code never opens settings.json.
use super::*;

pub const FULL: Vec2 = Vec2::new(1200.0, 760.0);
pub const MINIMAL: Vec2 = Vec2::new(540.0, 560.0);
const FADE: Duration = Duration::from_millis(170);

pub struct Look {
    pub minimal: bool,
    pub compact: bool,
    pub smooth: bool,
    /// Slider value; applied by `font_scale()` at the next start, as in v3.
    pub font: f32,
    /// Minimalist tab: 0 Home, 1 Themes, 2 Settings, 3 More.
    pub tab: usize,
    /// Window mode last sent to Windows (None: the one the window was created in is not known yet).
    applied: Option<bool>,
    /// Size and position of the full window, kept while the Minimalist view is open.
    full: Option<(Pos2, Vec2)>,
    fade: Option<Instant>,
}

impl Look {
    pub fn from(v: &Value) -> Look {
        let b = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
        Look { minimal: minimal_saved(v), compact: b("compact", false), smooth: b("smooth_pages", true), font: font_scale(v), tab: 0, applied: None, full: None, fade: None }
    }

    /// Opacity of the page for this frame: 0 → 1 over `FADE` after a page change, 1 when smooth changes are off.
    pub fn opacity(&mut self, ctx: &egui::Context) -> f32 {
        let Some(t) = self.fade else { return 1.0 };
        let k = t.elapsed().as_secs_f32() / FADE.as_secs_f32();
        if k >= 1.0 || !self.smooth { self.fade = None; return 1.0; }
        ctx.request_repaint();
        k * k * (3.0 - 2.0 * k)
    }

    pub fn page_changed(&mut self) { if self.smooth { self.fade = Some(Instant::now()); } }
}

pub fn minimal_saved(v: &Value) -> bool { v.get("app_theme").and_then(Value::as_str) == Some("minimalist") }

/// 0.7 to 1.5 in steps of 0.05, 1.0 when missing or out of range.
pub fn font_scale(v: &Value) -> f32 {
    v.get("font_scale").and_then(Value::as_f64).map_or(1.0, |s| ((s as f32 * 20.0).round() / 20.0).clamp(0.7, 1.5))
}

impl App {
    /// Sends the window commands once per mode change (and not at all when the window was created in that mode).
    pub fn apply_mode(&mut self, ctx: &egui::Context) {
        let want = self.look.minimal;
        let was = self.look.applied.unwrap_or(want);
        self.look.applied = Some(want);
        if was == want { return; }
        let (size, min, buttons) = if want {
            let (inner, outer) = ctx.input(|i| (i.viewport().inner_rect, i.viewport().outer_rect));
            if let (Some(i), Some(o)) = (inner, outer) { self.look.full = Some((o.min, i.size())); }
            (MINIMAL, MINIMAL, false)
        } else {
            (self.look.full.map_or(FULL, |f| f.1), FULL, true)
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(buttons));
        ctx.send_viewport_cmd(egui::ViewportCommand::EnableButtons { close: true, minimized: true, maximize: buttons });
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(min));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        if let (false, Some((pos, _))) = (want, self.look.full) { ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos)); }
    }

    pub fn set_minimal(&mut self, on: bool) {
        self.look.minimal = on;
        self.look.tab = 0;
        self.save("app_theme", json!(if on { "minimalist" } else { "default" }));
    }

    pub(crate) fn section_appearance(&mut self, ui: &mut egui::Ui) {
        use settings_page::{row, toggle};
        row(ui, "App theme", "Default brings back the full window.", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (on, name) in [(true, "Minimalist"), (false, "Default")] { // the row lays its controls out right to left
                    if chip(ui, name, self.look.minimal == on, 92.0) && self.look.minimal != on { self.set_minimal(on); }
                }
            });
        });
        row(ui, "UI font scale", "Applies after a restart.", |ui| {
            ui.spacing_mut().slider_width = 150.0;
            let r = ui.add(egui::Slider::new(&mut self.look.font, 0.7..=1.5).step_by(0.05).fixed_decimals(2));
            if r.drag_stopped() || (r.changed() && !r.dragged()) { self.save("font_scale", json!((self.look.font * 100.0).round() / 100.0)); }
        });
        row(ui, "Compact layout", "Smaller margins.", |ui| {
            if toggle(ui, self.look.compact) { self.look.compact = !self.look.compact; self.save("compact", json!(self.look.compact)); }
        });
        row(ui, "Smooth page changes", "Fades to the new page once it is drawn. Off: pages change at once.", |ui| {
            if toggle(ui, self.look.smooth) { self.look.smooth = !self.look.smooth; self.save("smooth_pages", json!(self.look.smooth)); }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_defaults_and_saved_values() {
        let d = Look::from(&json!({}));
        assert_eq!((d.minimal, d.compact, d.smooth, d.font), (false, false, true, 1.0));
        let s = Look::from(&json!({"app_theme": "minimalist", "compact": true, "smooth_pages": false, "font_scale": 1.25}));
        assert_eq!((s.minimal, s.compact, s.smooth, s.font), (true, true, false, 1.25));
        assert!(!minimal_saved(&json!({"app_theme": "default"})));
    }

    #[test]
    fn font_scale_is_kept_in_range_and_on_the_step() {
        for (v, want) in [(json!(0.1), 0.7), (json!(9), 1.5), (json!(1.03), 1.05), (json!("x"), 1.0)] {
            assert_eq!(font_scale(&json!({"font_scale": v})), want);
        }
    }

    #[test]
    fn fade_runs_from_zero_to_one_and_is_off_without_smooth() {
        let ctx = egui::Context::default();
        let mut l = Look::from(&json!({}));
        assert_eq!(l.opacity(&ctx), 1.0);
        l.page_changed();
        assert!(l.opacity(&ctx) < 0.2);
        l.fade = Some(Instant::now() - FADE);
        assert_eq!(l.opacity(&ctx), 1.0);
        let mut off = Look::from(&json!({"smooth_pages": false}));
        off.page_changed();
        assert_eq!(off.opacity(&ctx), 1.0);
    }
}
