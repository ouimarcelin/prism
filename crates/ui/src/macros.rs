//! The macros: the eight sliders of the selected clip's dashboard, drawn as
//! knobs in the band at the top of the window.

use egui::RichText;
use prism_core::{ControlTarget, DASHBOARD_SIZE, Slot, Unit};

use crate::knob::Knob;
use crate::panel::ControlPanel;
use crate::theme::Emphasis;

/// Narrowest room of a knob in the band, in points.
const KNOB_SLOT_MIN: f32 = 52.0;

/// Name of macro `index` (from 0) in the interface.
pub(crate) fn macro_label(index: usize) -> String {
    format!("Macro {}", index + 1)
}

/// What a controller learns when it is bound to macro `index` of the clip
/// in `slot`.
pub(crate) fn macro_target(slot: Slot, index: usize) -> ControlTarget {
    ControlTarget::Dashboard {
        slot,
        slider: index,
    }
}

impl ControlPanel {
    /// The macros of the selected clip, or `None` when no clip is selected.
    pub(crate) fn macro_values(&self) -> Option<[f32; DASHBOARD_SIZE]> {
        let clip = self.document.composition().clip(self.selected?)?;
        Some(clip.dashboard.map(Unit::get))
    }

    /// Sets macro `index` of the clip in `slot`; false when there is no such
    /// clip or macro.
    pub(crate) fn set_macro(&mut self, slot: Slot, index: usize, value: f32) -> bool {
        let Some(clip) = self.document.composition_mut().clip_mut(slot) else {
            return false;
        };
        let Some(macro_) = clip.dashboard.get_mut(index) else {
            return false;
        };
        *macro_ = Unit::new(value);
        true
    }

    /// The band of macros: one knob per slider of the selected clip's
    /// dashboard, greyed while no clip is selected.
    pub(crate) fn macros_bar(&mut self, ui: &mut egui::Ui) {
        let slot = self
            .selected
            .filter(|slot| self.document.composition().clip(*slot).is_some());
        let values = self.macro_values().unwrap_or([0.0; DASHBOARD_SIZE]);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Macros").semibold());
            ui.add_space(8.0);
            // The knobs share the width of the band.
            let slot_width = (ui.available_width() / DASHBOARD_SIZE as f32).max(KNOB_SLOT_MIN);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_enabled_ui(slot.is_some(), |ui| {
                for (index, mut value) in values.into_iter().enumerate() {
                    let response = ui
                        .allocate_ui_with_layout(
                            egui::vec2(slot_width, ui.available_height()),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| ui.add(Knob::new(&mut value).label((index + 1).to_string())),
                        )
                        .inner
                        .on_hover_text(format!(
                            "{} : un réglage d'effet peut la suivre (menu « — » à côté du réglage)",
                            macro_label(index)
                        ));
                    if let Some(slot) = slot {
                        if response.changed() {
                            self.set_macro(slot, index, value);
                        }
                        self.learn
                            .cover(ui, response.rect, macro_target(slot, index));
                    }
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;
    use prism_core::{Clip, Composition, ControlTarget, Slot};

    fn panel_with(clip: Clip) -> (ControlPanel, Slot) {
        let mut composition = Composition::default();
        let slot = Slot::new(composition.layers()[0].id(), composition.columns()[0].id());
        composition.set_clip(slot, Some(clip)).unwrap();
        let mut panel = ControlPanel::new(Document::new(composition), Vec::new());
        panel.select(Some(slot));
        (panel, slot)
    }

    #[test]
    fn macro_label_is_one_based() {
        assert_eq!(macro_label(0), "Macro 1");
        assert_eq!(macro_label(7), "Macro 8");
    }

    #[test]
    fn knob_writes_the_dashboard_of_the_selected_clip() {
        let (mut panel, slot) = panel_with(Clip::from_file("/media/a.mov"));
        assert!(panel.set_macro(slot, 2, 0.75));
        let dashboard = panel.document.composition().clip(slot).unwrap().dashboard;
        assert_eq!(dashboard[2].get(), 0.75);
        assert_eq!(dashboard[1].get(), 0.0);
        assert_eq!(dashboard[3].get(), 0.0);
    }

    #[test]
    fn set_macro_does_nothing_without_a_clip() {
        let mut panel = ControlPanel::new(Document::new(Composition::default()), Vec::new());
        let composition = panel.document.composition();
        let slot = Slot::new(composition.layers()[0].id(), composition.columns()[0].id());
        assert!(!panel.set_macro(slot, 0, 0.5));
        assert_eq!(panel.macro_values(), None);
        panel.select(Some(slot));
        assert_eq!(panel.macro_values(), None);
    }

    #[test]
    fn set_macro_refuses_an_index_out_of_range() {
        let (mut panel, slot) = panel_with(Clip::from_file("/media/a.mov"));
        assert!(!panel.set_macro(slot, 8, 0.5));
    }

    #[test]
    fn macros_follow_the_selection() {
        let mut composition = Composition::default();
        let first = Slot::new(composition.layers()[0].id(), composition.columns()[0].id());
        let second = Slot::new(composition.layers()[0].id(), composition.columns()[1].id());
        composition
            .set_clip(first, Some(Clip::from_file("/media/a.mov")))
            .unwrap();
        composition
            .set_clip(second, Some(Clip::from_file("/media/b.mov")))
            .unwrap();
        let mut panel = ControlPanel::new(Document::new(composition), Vec::new());
        panel.select(Some(first));
        panel.set_macro(first, 0, 0.25);
        panel.select(Some(second));
        assert_eq!(panel.macro_values().unwrap()[0], 0.0);
        panel.select(Some(first));
        assert_eq!(panel.macro_values().unwrap()[0], 0.25);
    }

    #[test]
    fn every_kind_of_clip_has_macros() {
        for clip in [
            Clip::from_generator("Couleur", "solid"),
            Clip::from_camera("cam", "Caméra"),
            Clip::from_patch("Patch", prism_core::Patch::default()),
        ] {
            let (mut panel, slot) = panel_with(clip);
            assert!(panel.set_macro(slot, 7, 1.0));
            assert_eq!(panel.macro_values().unwrap()[7], 1.0);
        }
    }

    #[test]
    fn learn_target_is_the_dashboard_slider() {
        let (_, slot) = panel_with(Clip::from_file("/media/a.mov"));
        assert_eq!(
            macro_target(slot, 4),
            ControlTarget::Dashboard { slot, slider: 4 }
        );
    }
}
