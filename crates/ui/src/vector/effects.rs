//! Editing the settings of a generator or an effect: a slider or a choice
//! per setting, and what can drive it (a macro of the scene, a band of the
//! sound).

use prism_core::{Band, DASHBOARD_SIZE, Effect};
use prism_fx::{CATALOG, EffectInfo, ParamInfo};

use crate::macros::macro_label;

/// The macro (from 0) that drives `param` of `effect`, if any.
pub(crate) fn macro_of(effect: &Effect, param: &str) -> Option<usize> {
    effect.links.get(param).copied()
}

/// Makes `param` of `effect` follow macro `index`, or no macro for `None`.
pub(crate) fn link_macro(effect: &mut Effect, param: &str, index: Option<usize>) {
    match index {
        Some(index) if index < DASHBOARD_SIZE => {
            effect.links.insert(param.to_owned(), index);
        }
        _ => {
            effect.links.remove(param);
        }
    }
}

/// Makes `param` of `effect` follow `band` of the sound, or nothing for
/// `None`.
pub(crate) fn link_band(effect: &mut Effect, param: &str, band: Option<Band>) {
    match band {
        Some(band) => {
            effect.audio.insert(param.to_owned(), band);
        }
        None => {
            effect.audio.remove(param);
        }
    }
}

fn param_row(ui: &mut egui::Ui, id: &str, param: &ParamInfo, effect: &mut Effect) -> bool {
    let mut changed = false;
    let mut value = effect.param(param.id).unwrap_or(param.default);
    let before = value;
    let driven = effect.links.contains_key(param.id) || effect.audio.contains_key(param.id);
    ui.horizontal(|ui| {
        ui.label(param.label);
        ui.add_enabled_ui(!driven, |ui| {
            if param.choices.is_empty() {
                ui.add(egui::Slider::new(&mut value, param.min..=param.max));
            } else {
                let at = (value.round().max(0.0) as usize).min(param.choices.len() - 1);
                egui::ComboBox::from_id_salt((id, param.id))
                    .selected_text(param.choices[at])
                    .show_ui(ui, |ui| {
                        for (index, name) in param.choices.iter().enumerate() {
                            ui.selectable_value(&mut value, index as f32, *name);
                        }
                    });
            }
        });
        let mut link = macro_of(effect, param.id);
        let shown = link.map_or_else(|| "—".to_owned(), |i| (i + 1).to_string());
        egui::ComboBox::from_id_salt((id, param.id, "link"))
            .width(44.0)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if ui.selectable_label(link.is_none(), "—").clicked() {
                    link = None;
                    changed = true;
                    link_macro(effect, param.id, None);
                }
                for index in 0..DASHBOARD_SIZE {
                    if ui
                        .selectable_label(link == Some(index), macro_label(index))
                        .clicked()
                    {
                        link_macro(effect, param.id, Some(index));
                        changed = true;
                    }
                }
            })
            .response
            .on_hover_text("Macro de la scène qui pilote ce réglage");
        let mut band = effect.audio.get(param.id).copied();
        let before_band = band;
        crate::effects::band_menu(ui, &format!("{id}-{}", param.id), &mut band);
        if band != before_band {
            link_band(effect, param.id, band);
            changed = true;
        }
    });
    if value != before {
        effect.set_param(param.id, value);
        changed = true;
    }
    changed
}

/// One row per own setting of `effect`, described by `info`. Returns
/// whether anything changed.
pub(crate) fn params_editor(
    ui: &mut egui::Ui,
    id: &str,
    info: &EffectInfo,
    effect: &mut Effect,
) -> bool {
    let own = info.common.unwrap_or(info.params.len());
    let mut changed = false;
    for param in &info.params[..own] {
        changed |= param_row(ui, id, param, effect);
    }
    changed
}

/// The effects of a scene: add from the catalog, bypass, remove, settings.
/// Returns whether anything changed.
pub(crate) fn effects_panel(ui: &mut egui::Ui, id: &str, effects: &mut Vec<Effect>) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (index, effect) in effects.iter_mut().enumerate() {
        let Some(info) = prism_fx::find(&effect.kind) else {
            ui.label(egui::RichText::new(format!("Effet inconnu : {}", effect.kind)).weak());
            continue;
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
        });
    changed
}

#[cfg(test)]
mod tests {
    use prism_core::{Band, Effect};

    use super::{link_band, link_macro, macro_of};

    #[test]
    fn a_setting_follows_one_macro_at_a_time_and_lets_go() {
        let mut effect = Effect::new("blur");
        assert_eq!(macro_of(&effect, "radius"), None);
        link_macro(&mut effect, "radius", Some(3));
        assert_eq!(macro_of(&effect, "radius"), Some(3));
        link_macro(&mut effect, "radius", Some(5));
        assert_eq!(macro_of(&effect, "radius"), Some(5));
        link_macro(&mut effect, "radius", None);
        assert_eq!(macro_of(&effect, "radius"), None);
    }

    #[test]
    fn a_macro_past_the_last_one_is_refused() {
        let mut effect = Effect::new("blur");
        link_macro(&mut effect, "radius", Some(8));
        assert_eq!(macro_of(&effect, "radius"), None);
    }

    #[test]
    fn a_band_is_linked_and_released() {
        let mut effect = Effect::new("blur");
        link_band(&mut effect, "radius", Some(Band::ALL[0]));
        assert_eq!(effect.audio.get("radius"), Some(&Band::ALL[0]));
        link_band(&mut effect, "radius", None);
        assert!(effect.audio.is_empty());
    }
}
