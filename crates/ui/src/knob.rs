//! Rotary knobs in the theme: an accent arc from the minimum to the value,
//! a mark at the value, the value in the middle and a label underneath.
//!
//! Dragging up raises the value and dragging down lowers it, over
//! [`DRAG_SPAN`] points; Alt held makes it ten times finer, a double click
//! puts it back to zero, arrow keys and the wheel move it by a hundredth.

use egui::{
    Align2, FontId, Pos2, Response, Sense, Shape, Stroke, Ui, Widget, WidgetInfo, pos2, vec2,
};

use crate::panel::{drag_offset, follow_drag};
use crate::theme;

/// Points of drag that cover the whole range.
pub(crate) const DRAG_SPAN: f32 = 150.0;
/// A fine drag (Alt held) is this many times slower.
const FINE: f32 = 10.0;
/// What an arrow key or a wheel notch moves.
const STEP: f32 = 0.01;
/// Diameter of the dial, in points.
const DIAL: f32 = 40.0;
/// Height of the label under the dial, in points.
const LABEL: f32 = 14.0;
/// The arc starts here (screen angle: 0 is east, clockwise) ...
const ARC_START: f32 = 135.0_f32.to_radians();
/// ... and sweeps this far.
const ARC_SWEEP: f32 = 270.0_f32.to_radians();

/// The value after the pointer went `dy` points down since `start` (a value
/// in `0.0..=1.0`); `fine` slows it down. Not a number leaves `start`.
pub(crate) fn drag_value(start: f32, dy: f32, fine: bool) -> f32 {
    if dy.is_nan() {
        return start;
    }
    let speed = if fine { FINE } else { 1.0 };
    (start - dy / (DRAG_SPAN * speed)).clamp(0.0, 1.0)
}

/// A knob for a value in `0.0..=1.0`.
pub(crate) struct Knob<'a> {
    value: &'a mut f32,
    label: String,
    used: bool,
}

impl<'a> Knob<'a> {
    pub(crate) fn new(value: &'a mut f32) -> Self {
        Self {
            value,
            label: String::new(),
            used: false,
        }
    }

    /// Marks the knob as driving something: a dot at the top of the dial.
    pub(crate) fn used(mut self, used: bool) -> Self {
        self.used = used;
        self
    }

    /// The text under the dial.
    pub(crate) fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

impl Widget for Knob<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, mut response) =
            ui.allocate_exact_size(vec2(DIAL + 8.0, DIAL + LABEL), Sense::click_and_drag());
        let before = *self.value;
        // A right click opens the menu of the random value: it moves nothing.
        let right = crate::random::right_gesture(ui, rect);
        if let Some(start) = follow_drag(ui, &response, before).filter(|_| !right) {
            let fine = ui.input(|input| input.modifiers.alt);
            *self.value = drag_value(start, drag_offset(ui).y, fine);
        }
        if response.double_clicked() {
            *self.value = 0.0;
        }
        let mut notches = 0.0;
        if response.has_focus() {
            ui.input(|input| {
                for (key, sign) in [
                    (egui::Key::ArrowUp, 1.0),
                    (egui::Key::ArrowRight, 1.0),
                    (egui::Key::ArrowDown, -1.0),
                    (egui::Key::ArrowLeft, -1.0),
                ] {
                    if input.key_pressed(key) {
                        notches += sign;
                    }
                }
            });
        }
        if response.hovered() {
            let wheel = ui.input(|input| input.smooth_scroll_delta.y);
            if wheel != 0.0 {
                notches += wheel.signum();
            }
        }
        if notches != 0.0 {
            *self.value = (*self.value + notches * STEP).clamp(0.0, 1.0);
        }
        if crate::random::random_menu(&response) {
            *self.value = crate::random::Dice::new().unit();
        }
        if *self.value != before {
            response.mark_changed();
        }
        let value = *self.value;
        let label = self.label.clone();
        response
            .widget_info(|| WidgetInfo::slider(ui.is_enabled(), f64::from(value), label.clone()));
        if ui.is_rect_visible(rect) {
            paint(ui, &response, rect, value, &label, self.used);
        }
        response
    }
}

/// Points of the arc from `from` to `to` (fractions of the sweep).
fn arc(center: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    let steps = (((to - from) * 48.0).ceil() as usize).max(2);
    (0..=steps)
        .map(|step| {
            let t = from + (to - from) * step as f32 / steps as f32;
            let angle = ARC_START + ARC_SWEEP * t;
            center + radius * vec2(angle.cos(), angle.sin())
        })
        .collect()
}

fn paint(ui: &Ui, response: &Response, rect: egui::Rect, value: f32, label: &str, used: bool) {
    let palette = theme::palette(ui);
    let painter = ui.painter();
    let center = pos2(rect.center().x, rect.top() + DIAL / 2.0);
    let radius = DIAL / 2.0 - 4.0;
    let enabled = ui.is_enabled();
    let active = enabled && (response.hovered() || response.dragged());
    painter.circle_filled(center, DIAL / 2.0 - 5.0, palette.bg_secondary);
    painter.add(Shape::line(
        arc(center, radius, 0.0, 1.0),
        Stroke::new(3.0, palette.bg_tertiary),
    ));
    let accent = if enabled {
        palette.brand
    } else {
        palette.text_tertiary
    };
    if value > 0.0 {
        painter.add(Shape::line(
            arc(center, radius, 0.0, value),
            Stroke::new(if active { 4.0 } else { 3.0 }, accent),
        ));
    }
    let angle = ARC_START + ARC_SWEEP * value;
    let dir = vec2(angle.cos(), angle.sin());
    painter.line_segment(
        [center + dir * 3.0, center + dir * (radius - 5.0)],
        Stroke::new(
            2.0,
            if enabled {
                palette.text
            } else {
                palette.text_tertiary
            },
        ),
    );
    if used {
        painter.circle_filled(
            center + vec2(DIAL / 2.0 - 2.0, -DIAL / 2.0 + 4.0),
            3.0,
            palette.brand_text,
        );
    }
    if response.has_focus() {
        painter.circle_stroke(center, DIAL / 2.0, Stroke::new(1.5, palette.brand_text));
    }
    // The value replaces the label while the knob is touched.
    let (text, color) = if active {
        (format!("{value:.2}"), palette.text)
    } else {
        (label.to_owned(), palette.text_secondary)
    };
    painter.text(
        pos2(center.x, rect.bottom() - 1.0),
        Align2::CENTER_BOTTOM,
        text,
        FontId::proportional(11.0),
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_up_raises_value() {
        assert_eq!(drag_value(0.5, -DRAG_SPAN / 2.0, false), 1.0);
    }

    #[test]
    fn drag_down_lowers_value() {
        assert_eq!(drag_value(0.5, DRAG_SPAN / 2.0, false), 0.0);
    }

    #[test]
    fn fine_drag_is_ten_times_slower() {
        let value = drag_value(0.5, -DRAG_SPAN / 10.0, true);
        assert!((value - 0.51).abs() < 1e-6, "{value}");
    }

    #[test]
    fn value_is_clamped() {
        assert_eq!(drag_value(0.9, -300.0, false), 1.0);
        assert_eq!(drag_value(0.1, 300.0, false), 0.0);
    }

    #[test]
    fn nan_offset_keeps_start() {
        assert_eq!(drag_value(0.3, f32::NAN, false), 0.3);
    }
}
