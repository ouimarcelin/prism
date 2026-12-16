//! The effects of a scene: add from the catalog, from a file or from the
//! plugin folder; bypass, remove, and every setting with its animation and
//! what drives it (a macro of the scene, a band of the sound).

use prism_core::{Effect, EffectOwner};
use prism_fx::CATALOG;

use crate::effects::{describe, isf_effect, pick_isf_file, settings};
use crate::learn::Learn;
use crate::plugins::PluginShelf;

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

/// The effects of a scene: add from the catalog, bypass, remove, settings.
/// Returns whether anything changed.
pub(crate) fn effects_panel(
    ui: &mut egui::Ui,
    id: &str,
    effects: &mut Vec<Effect>,
    plugins: &mut PluginShelf,
) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (index, effect) in effects.iter_mut().enumerate() {
        let info = match describe(effect) {
            Ok(info) => info,
            Err(message) => {
                ui.label(egui::RichText::new(message).weak());
                continue;
            }
        };
        let row_id = format!("{id}-{index}");
        egui::CollapsingHeader::new(info.label)
            .id_salt(&row_id)
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut on = !effect.bypass;
                    if ui.checkbox(&mut on, "Actif").changed() {
                        effect.bypass = !on;
                        changed = true;
                    }
                    if ui.button("Retirer").clicked() {
                        remove = Some(index);
                    }
                });
                changed |= params_editor(ui, &row_id, info, effect);
            });
    }
    if let Some(index) = remove {
        effects.remove(index);
        changed = true;
    }
    egui::ComboBox::from_id_salt((id, "add"))
        .selected_text("Ajouter un effet…")
        .show_ui(ui, |ui| {
            for info in CATALOG {
                if ui.selectable_label(false, info.label).clicked() {
                    effects.push(info.create());
                    changed = true;
                }
            }
            ui.separator();
            if ui
                .selectable_label(false, "Shader ISF…")
                .on_hover_text("Choisir un fichier ISF (.fs)")
                .clicked()
                && let Some(path) = pick_isf_file()
            {
                effects.push(isf_effect(&path));
                changed = true;
            }
            ui.separator();
            if let Some(path) = plugins.menu_items(ui, true) {
                effects.push(isf_effect(&path));
                changed = true;
            }
        });
    changed
}
