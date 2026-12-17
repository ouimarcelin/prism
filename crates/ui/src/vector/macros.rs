//! The macros of a scene: eight knobs that settings of the scene's
//! generators and effects can follow.

use egui::RichText;
use prism_core::vector::{Item, ItemKind, Paint, Scene};
use prism_core::{DASHBOARD_SIZE, Effect, MediaSource, Unit};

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

/// How many settings follow each macro of `scene`: those of its effects,
/// of its items' effects and of the generators that fill or outline them.
pub(crate) fn macro_usage(scene: &Scene) -> [usize; DASHBOARD_SIZE] {
    fn effect(effect: &Effect, out: &mut [usize; DASHBOARD_SIZE]) {
        for index in effect.links.values() {
            if let Some(count) = out.get_mut(*index) {
                *count += 1;
            }
        }
    }
    fn items(list: &[Item], out: &mut [usize; DASHBOARD_SIZE]) {
        for item in list {
            item.effects.iter().for_each(|e| effect(e, out));
            for state in item.appearance.states() {
                for paint in [&state.fill, &state.stroke].into_iter().flatten() {
                    if let Paint::Source {
                        source: MediaSource::Generator { generator },
                    } = paint
                    {
                        effect(generator, out);
                    }
                }
            }
            if let ItemKind::Group { children, .. } = &item.kind {
                items(children, out);
            }
        }
    }
    let mut out = [0; DASHBOARD_SIZE];
    scene.effects.iter().for_each(|e| effect(e, &mut out));
    items(scene.items(), &mut out);
    out
}

/// The band of knobs. Returns whether one is being dragged.
pub(crate) fn macros_bar(ui: &mut egui::Ui, scene: &mut Scene) -> bool {
    let values = scene.macros.map(Unit::get);
    let usage = macro_usage(scene);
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
                    |ui| {
                        ui.add(
                            Knob::new(&mut value)
                                .label((index + 1).to_string())
                                .used(usage[index] > 0),
                        )
                    },
                )
                .inner
                .on_hover_text(match usage[index] {
                    0 => format!(
                        "{} : un réglage de générateur ou d'effet peut la suivre",
                        macro_label(index)
                    ),
                    1 => format!("{} : 1 réglage la suit", macro_label(index)),
                    n => format!("{} : {n} réglages la suivent", macro_label(index)),
                });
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

    use prism_core::Effect;

    use super::{macro_usage, set_macro};

    #[test]
    fn usage_counts_the_settings_that_follow_each_macro() {
        let mut scene = Scene::new("t");
        let mut blur = Effect::new("blur");
        blur.links.insert("radius".into(), 2);
        let mut color = Effect::new("color");
        color.links.insert("contrast".into(), 2);
        color.links.insert("hue".into(), 0);
        scene.effects = vec![blur, color];
        let id = scene
            .add_shape(
                None,
                "s",
                prism_core::vector::rectangle(
                    prism_core::vector::Pos::new(0.0, 0.0),
                    prism_core::vector::Pos::new(1.0, 1.0),
                ),
                true,
            )
            .unwrap();
        let mut wave = Effect::new("blur");
        wave.links.insert("radius".into(), 7);
        scene.find_mut(id).unwrap().effects.push(wave);
        assert_eq!(macro_usage(&scene), [1, 0, 2, 0, 0, 0, 0, 1]);
    }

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
