//! A different random value for each selected item: right click a value and
//! choose "Aléatoire".
//!
//! A value edited on a selection is written to every item alike. The menu
//! asks instead for a value of each item's own, drawn by [`Dice`].

use std::cell::Cell;
use std::time::{SystemTime, UNIX_EPOCH};

use egui::Response;
use prism_core::vector::Stack;

/// What the user asked to draw at random, for each selected item.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ask {
    /// The weight of the outline.
    StrokeWidth,
    /// The opacity of a colour of a stack.
    PaintOpacity(Stack, usize),
    /// The angle of a gradient of a stack.
    GradientAngle(Stack, usize),
    /// A setting of the generator of a stack: its name in the project file
    /// and its range.
    GeneratorParam(Stack, usize, String, f32, f32),
}

/// A setting that was asked to be drawn at random, before the owner of the
/// items knows whose it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ParamAsk {
    pub(crate) key: String,
    pub(crate) min: f32,
    pub(crate) max: f32,
}

fn param_id() -> egui::Id {
    egui::Id::new("random-param")
}

fn per_item_id() -> egui::Id {
    egui::Id::new("random-per-item")
}

fn drawn_id(widget: egui::Id) -> egui::Id {
    egui::Id::new(("random-drawn", widget))
}

/// While set, the sliders drawn leave the random value to their caller (it
/// is for each item of a selection), and report that it was asked.
pub(crate) fn set_per_item(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| {
        if on {
            d.insert_temp(per_item_id(), true);
        } else {
            d.remove::<bool>(per_item_id());
        }
    });
}

pub(crate) fn per_item(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(per_item_id()))
        .unwrap_or(false)
}

/// A slider says that its random value was asked and left to the caller.
pub(crate) fn mark_drawn(ctx: &egui::Context, widget: egui::Id) {
    ctx.data_mut(|d| d.insert_temp(drawn_id(widget), true));
}

/// Whether the slider `widget` was asked for a random value this frame.
pub(crate) fn take_drawn(ctx: &egui::Context, widget: egui::Id) -> bool {
    ctx.data_mut(|d| {
        let was = d.get_temp::<bool>(drawn_id(widget)).unwrap_or(false);
        d.remove::<bool>(drawn_id(widget));
        was
    })
}

/// Remembers a setting asked at random until its owner reads it.
pub(crate) fn ask_param(ctx: &egui::Context, ask: ParamAsk) {
    ctx.data_mut(|d| d.insert_temp(param_id(), ask));
}

pub(crate) fn take_param(ctx: &egui::Context) -> Option<ParamAsk> {
    ctx.data_mut(|d| {
        let what = d.get_temp::<ParamAsk>(param_id());
        d.remove::<ParamAsk>(param_id());
        what
    })
}

fn ask_id() -> egui::Id {
    egui::Id::new("random-ask")
}

/// Remembers the request until the panel that owns the items reads it.
pub(crate) fn ask(ctx: &egui::Context, what: Ask) {
    ctx.data_mut(|d| d.insert_temp(ask_id(), what));
}

/// The request made during this frame, if any.
pub(crate) fn take(ctx: &egui::Context) -> Option<Ask> {
    ctx.data_mut(|d| {
        let what = d.get_temp::<Ask>(ask_id());
        d.remove::<Ask>(ask_id());
        what
    })
}

/// Whether the right button is down on `rect`, or just let go there: a
/// slider takes it for a drag, which this lets the caller ignore.
pub(crate) fn right_gesture(ui: &egui::Ui, rect: egui::Rect) -> bool {
    ui.input(|i| {
        (i.pointer.button_down(egui::PointerButton::Secondary)
            || i.pointer.button_released(egui::PointerButton::Secondary))
            && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))
    })
}

/// What the context menu of a value answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Picked {
    /// Nothing was picked.
    Nothing,
    /// "Aléatoire".
    Random,
    /// "Valeur par défaut", offered when the value has one.
    Default,
}

/// The context menu of a value: "Aléatoire", and "Valeur par défaut" when
/// `has_default`. A press that moves a little still counts as a click.
pub(crate) fn value_menu(response: &Response, has_default: bool) -> Picked {
    let released = response.enabled()
        && response.ctx.input(|i| {
            i.pointer.button_released(egui::PointerButton::Secondary)
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| response.rect.contains(p))
        });
    let open = if response.secondary_clicked() || released {
        Some(egui::SetOpenCommand::Bool(true))
    } else if response.clicked() {
        Some(egui::SetOpenCommand::Bool(false))
    } else {
        None
    };
    let mut picked = Picked::Nothing;
    egui::Popup::menu(response)
        .open_memory(open)
        .at_pointer_fixed()
        .show(|ui| {
            if ui
                .button("Aléatoire")
                .on_hover_text("Une valeur différente pour chaque élément sélectionné")
                .clicked()
            {
                picked = Picked::Random;
                ui.close();
            }
            if has_default && ui.button("Valeur par défaut").clicked() {
                picked = Picked::Default;
                ui.close();
            }
        });
    picked
}

/// The context menu of a value with the one button, "Aléatoire". Returns
/// whether it was clicked.
pub(crate) fn random_menu(response: &Response) -> bool {
    value_menu(response, false) == Picked::Random
}

/// A small generator of numbers, enough to scatter values: xorshift seeded
/// from the clock, so each draw differs.
pub(crate) struct Dice(Cell<u64>);

impl Dice {
    pub(crate) fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0x9E37_79B9_7F4A_7C15, |d| d.as_nanos() as u64);
        Self(Cell::new(nanos | 1))
    }

    /// A number from 0 up to 1, never 1.
    pub(crate) fn unit(&self) -> f32 {
        let mut x = self.0.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0.set(x);
        (x >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A number from `low` up to `high`.
    pub(crate) fn between(&self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_in_range_and_differ() {
        let dice = Dice::new();
        let drawn: Vec<f32> = (0..200).map(|_| dice.between(2.0, 5.0)).collect();
        assert!(drawn.iter().all(|v| (2.0..5.0).contains(v)));
        let first = drawn[0];
        assert!(drawn.iter().any(|v| *v != first), "not constant");
        let mean = drawn.iter().sum::<f32>() / drawn.len() as f32;
        assert!((mean - 3.5).abs() < 0.4, "spread over the range: {mean}");
    }
}
