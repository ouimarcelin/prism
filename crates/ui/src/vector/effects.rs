//! The effects of a scene: add from the catalog, from a file or from the
//! plugin folder; bypass, remove, and every setting with its animation and
//! what drives it (a macro of the scene, a band of the sound).

use prism_core::{Effect, EffectOwner};
use prism_fx::CATALOG;

use crate::effects::{describe, isf_effect, pick_isf_file, settings};
use crate::learn::Learn;
use crate::plugins::PluginShelf;
use crate::theme;

use super::icons::{Glyph, bare_icon_button};

/// One row per setting of `effect`, described by `info`, with its animation
/// and what drives it. Returns whether anything changed.
pub(crate) fn params_editor(
    ui: &mut egui::Ui,
    id: &str,
    info: &prism_fx::EffectInfo,
    effect: &mut Effect,
) -> bool {
    let before = effect.clone();
    // Controller mappings are not offered on these settings.
    let place = (EffectOwner::Composition, 0);
    ui.push_id(id, |ui| {
        settings(ui, info, effect, true, &mut Learn::default(), place);
    });
    *effect != before
}

/// The effects of a scene: a row with the add button, then one row per
/// effect (its name, the settings button, the eye that pauses it, the
/// remove button) with its settings folded under it. Returns whether
/// anything changed.
pub(crate) fn effects_panel(
    ui: &mut egui::Ui,
    id: &str,
    effects: &mut Vec<Effect>,
    plugins: &mut PluginShelf,
) -> bool {
    let palette = theme::palette(ui);
    let mut changed = false;
    let mut remove = None;
    let mut added = None;

    ui.horizontal(|ui| {
        if effects.is_empty() {
            ui.label(egui::RichText::new("Aucun effet").color(palette.text_tertiary))
                .on_hover_text("Un effet s'applique à toute la scène");
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = bare_icon_button(ui, Glyph::Plus, "Ajouter un effet", true);
            egui::Popup::menu(&button).show(|ui| {
                for info in CATALOG {
                    if ui.selectable_label(false, info.label).clicked() {
                        added = Some(info.create());
                        ui.close();
                    }
                }
                ui.separator();
                if ui
                    .selectable_label(false, "Shader ISF…")
                    .on_hover_text("Choisir un fichier ISF (.fs)")
                    .clicked()
                    && let Some(path) = pick_isf_file()
                {
                    added = Some(isf_effect(&path));
                    ui.close();
                }
                ui.separator();
                if let Some(path) = plugins.menu_items(ui, true) {
                    added = Some(isf_effect(&path));
                    ui.close();
                }
            });
        });
    });

    for (index, effect) in effects.iter_mut().enumerate() {
        let info = match describe(effect) {
            Ok(info) => info,
            Err(message) => {
                ui.label(egui::RichText::new(message).weak());
                continue;
            }
        };
        let row_id = format!("{id}-{index}");
        let open_key = ui.make_persistent_id(("effect-open", &row_id));
        let mut open = ui
            .data_mut(|d| d.get_persisted::<bool>(open_key))
            .unwrap_or(true);
        let bypassed = effect.bypass;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_2;
            let width = ui.available_width() - 3.0 * theme::CONTROL_HEIGHT - 3.0 * theme::SPACE_2;
            egui::Frame::new()
                .fill(palette.bg_secondary)
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin::symmetric(8, 0))
                .show(ui, |ui| {
                    ui.set_width(width.max(80.0) - 16.0);
                    ui.set_height(theme::CONTROL_HEIGHT);
                    ui.horizontal_centered(|ui| {
                        let color = if bypassed {
                            palette.text_tertiary
                        } else {
                            palette.text
                        };
                        ui.add(
                            egui::Label::new(egui::RichText::new(info.label).color(color))
                                .truncate(),
                        );
                    });
                });
            if bare_icon_button(ui, Glyph::Sliders, "Réglages de l'effet", true).clicked() {
                open = !open;
            }
            let (glyph, tip) = if bypassed {
                (Glyph::EyeOff, "Effet en pause : cliquer pour l'activer")
            } else {
                (Glyph::Eye, "Effet actif : cliquer pour le mettre en pause")
            };
            if bare_icon_button(ui, glyph, tip, true).clicked() {
                effect.bypass = !effect.bypass;
                changed = true;
            }
            if bare_icon_button(ui, Glyph::Minus, "Retirer l'effet", true).clicked() {
                remove = Some(index);
            }
        });
        if open {
            changed |= params_editor(ui, &row_id, info, effect);
        }
        ui.data_mut(|d| d.insert_persisted(open_key, open));
    }
    if let Some(index) = remove {
        effects.remove(index);
        changed = true;
    }
    if let Some(effect) = added {
        effects.push(effect);
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use prism_core::Effect;

    use super::params_editor;

    #[test]
    fn the_right_click_menu_of_a_setting_offers_random_and_default() {
        let info = prism_fx::find_generator("fractal_noise").unwrap();
        let mut effect = Effect::new("fractal_noise");
        let mut harness = Harness::new_ui(|ui| {
            crate::theme::apply_theme(ui.ctx());
            params_editor(ui, "test", info, &mut effect);
        });
        harness.run_steps(3);
        harness
            .get_all_by_role(egui::accesskit::Role::Slider)
            .next()
            .unwrap()
            .click_secondary();
        harness.run_steps(3);
        assert!(harness.query_by_label("Valeur par défaut").is_some());
        harness.get_by_label("Aléatoire").click();
        harness.run_steps(3);
        drop(harness);
        assert!(
            !effect.params.is_empty(),
            "a random value was stored: {:?}",
            effect.params
        );
    }

    #[test]
    fn for_a_selection_the_slider_leaves_the_random_value_to_the_caller() {
        let info = prism_fx::find_generator("fractal_noise").unwrap();
        let mut effect = Effect::new("fractal_noise");
        let mut asked = None;
        let mut harness = Harness::new_ui(|ui| {
            crate::theme::apply_theme(ui.ctx());
            crate::random::set_per_item(ui.ctx(), true);
            params_editor(ui, "test", info, &mut effect);
            crate::random::set_per_item(ui.ctx(), false);
            if let Some(param) = crate::random::take_param(ui.ctx()) {
                asked = Some(param);
            }
        });
        harness.run_steps(3);
        harness
            .get_all_by_role(egui::accesskit::Role::Slider)
            .next()
            .unwrap()
            .click_secondary();
        harness.run_steps(3);
        harness.get_by_label("Aléatoire").click();
        harness.run_steps(3);
        drop(harness);
        assert!(asked.is_some(), "the setting was asked at random");
        assert!(effect.params.is_empty(), "nothing is set for all the items");
    }
}
