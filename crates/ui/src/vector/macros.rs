//! The macros of a scene: eight knobs that settings of the scene's
//! generators and effects can follow.

use egui::RichText;
use prism_core::vector::Scene;
use prism_core::{DASHBOARD_SIZE, Unit};

use crate::knob::Knob;
use crate::macros::macro_label;
use crate::theme::Emphasis;

/// Narrowest room of a knob, in points.
const KNOB_SLOT_MIN: f32 = 52.0;

/// Sets macro `index` of `scene`; false when there is no such macro.
pub(crate) fn set_macro(scene: &mut Scene, index: usize, value: f32) -> bool {
    match scene.macros.get_mut(index) {
        Some(macro_) => {
            *macro_ = Unit::new(value);
            true
        }
        None => false,
    }
}

/// The band of knobs. Returns whether one is being dragged.
pub(crate) fn macros_bar(ui: &mut egui::Ui, scene: &mut Scene) -> bool {
    let values = scene.macros.map(Unit::get);
    let mut dragging = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Macros").semibold());
        ui.add_space(8.0);
        let slot_width = (ui.available_width() / DASHBOARD_SIZE as f32).max(KNOB_SLOT_MIN);
        ui.spacing_mut().item_spacing.x = 0.0;
        for (index, mut value) in values.into_iter().enumerate() {
            let response = ui
                .allocate_ui_with_layout(
                    egui::vec2(slot_width, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| ui.add(Knob::new(&mut value).label((index + 1).to_string())),
                )
                .inner
                .on_hover_text(format!(
                    "{} : un réglage de générateur ou d'effet peut la suivre",
                    macro_label(index)
                ));
            if response.changed() {
                set_macro(scene, index, value);
            }
            dragging |= response.dragged();
        }
    });
    dragging
}

#[cfg(test)]
mod tests {
    use prism_core::vector::Scene;

    use super::set_macro;

    #[test]
    fn a_knob_writes_only_its_macro_and_stays_within_zero_and_one() {
        let mut scene = Scene::new("t");
        assert!(set_macro(&mut scene, 2, 0.75));
        assert_eq!(scene.macros[2].get(), 0.75);
        assert_eq!(scene.macros[1].get(), 0.0);
        assert!(set_macro(&mut scene, 3, 4.0));
        assert_eq!(scene.macros[3].get(), 1.0);
        assert!(!set_macro(&mut scene, 8, 0.5));
    }
}
