//! Settings of an effect or a generator: a control per setting, its
//! animation, and what can drive it.

use std::fmt::Debug;
use std::path::{Path, PathBuf};

use egui::RichText;
use prism_core::{
    Animation, Band, ControlTarget, DASHBOARD_SIZE, Effect, EffectOwner, MIN_PERIOD, Period, Shape,
};
use prism_fx::{COMMON_PARAMS, EffectInfo, ISF_KIND, ParamInfo, find, find_generator, shader_of};

use crate::learn::Learn;
use crate::slider::Slider;

/// An effect read from the ISF file at `path`.
pub(crate) fn isf_effect(path: &Path) -> Effect {
    let mut effect = Effect::new(ISF_KIND);
    effect.file = Some(path.to_path_buf());
    effect
}

/// Asks for an ISF file.
pub(crate) fn pick_isf_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Choisir un shader ISF")
        .add_filter("Shader ISF", &["fs", "isf", "frag"])
        .pick_file()
}

/// What an effect is: its description, or why it is not rendered.
pub(crate) fn describe(effect: &Effect) -> Result<&'static EffectInfo, String> {
    if effect.kind == ISF_KIND {
        return shader_of(effect)
            .map(|shader| shader.info)
            .map_err(|error| match &effect.file {
                Some(path) => format!("{} : {error}", path.display()),
                None => error.to_string(),
            });
    }
    find(&effect.kind)
        .or_else(|| find_generator(&effect.kind))
        .ok_or_else(|| {
            format!(
                "« {} » vient d'une autre version de Prism : il est gardé dans le projet mais pas rendu.",
                effect.kind
            )
        })
}

/// Turns `generator` into a new generator of kind `info`. Between two
/// generators of the procedural bank, the shared settings (space, time and
/// colour) are kept, with their animations and links; the others go back to
/// their defaults.
pub(crate) fn switch_generator(generator: &mut Effect, info: &EffectInfo) {
    let mut next = info.create();
    let shared = describe(generator).is_ok_and(|old| old.common.is_some()) && info.common.is_some();
    if shared {
        for param in &COMMON_PARAMS {
            let id = param.id;
            if let Some(value) = generator.params.get(id) {
                next.params.insert(id.to_owned(), *value);
            }
            if let Some(animation) = generator.animations.remove(id) {
                next.animations.insert(id.to_owned(), animation);
            }
            if let Some(link) = generator.links.get(id) {
                next.links.insert(id.to_owned(), *link);
            }
            if let Some(band) = generator.audio.get(id) {
                next.audio.insert(id.to_owned(), *band);
            }
        }
    }
    next.bypass = generator.bypass;
    *generator = next;
}

/// `place` is the chain and index of the effect, for mappings.
pub(crate) fn settings(
    ui: &mut egui::Ui,
    info: &EffectInfo,
    effect: &mut Effect,
    dashboard: bool,
    learn: &mut Learn,
    place: (EffectOwner, usize),
) {
    // Generators of the procedural bank: their own settings, then the
    // shared ones, folded.
    let (own, shared) = info
        .params
        .split_at(info.common.unwrap_or(info.params.len()));
    param_grid(ui, "settings", own, effect, dashboard, learn, &place);
    if !shared.is_empty() {
        egui::CollapsingHeader::new("Espace, temps et couleur")
            .id_salt("shared settings")
            .show(ui, |ui| {
                param_grid(ui, "shared", shared, effect, dashboard, learn, &place);
            });
    }
}

/// One row per setting of `params`: value, animation, link.
fn param_grid(
    ui: &mut egui::Ui,
    id: &str,
    params: &[ParamInfo],
    effect: &mut Effect,
    dashboard: bool,
    learn: &mut Learn,
    place: &(EffectOwner, usize),
) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for param in params {
                let driven = effect.animations.contains_key(param.id)
                    || effect.audio.contains_key(param.id)
                    || (dashboard && effect.links.contains_key(param.id));
                ui.label(param.label);
                ui.horizontal(|ui| {
                    // While animated or following a slider, the set value
                    // waits.
                    let rect = ui
                        .add_enabled_ui(!driven, |ui| setting(ui, param, effect))
                        .inner;
                    learn.cover(
                        ui,
                        rect,
                        ControlTarget::EffectParam {
                            owner: place.0,
                            index: place.1,
                            param: param.id.to_owned(),
                        },
                    );
                    animation_toggle(ui, param, effect);
                    ui.push_id(param.id, |ui| link_menu(ui, param, effect, dashboard));
                });
                ui.end_row();
                if let Some(animation) = effect.animations.get_mut(param.id) {
                    ui.label("");
                    ui.push_id(param.id, |ui| animation_settings(ui, param, animation));
                    ui.end_row();
                }
            }
        });
}

/// Links a setting to a macro (with `dashboard`) or to a
/// band of the sound, or unlinks it.
fn link_menu(ui: &mut egui::Ui, param: &ParamInfo, effect: &mut Effect, dashboard: bool) {
    let before = match (effect.audio.get(param.id), effect.links.get(param.id)) {
        (Some(band), _) => Link::Band(*band),
        (None, Some(index)) if dashboard => Link::Slider(*index),
        _ => Link::None,
    };
    let mut link = before;
    let text = match link {
        Link::None => "—".to_owned(),
        Link::Slider(index) => format!("M{}", index + 1),
        Link::Band(band) => band_short_label(band).to_owned(),
    };
    let hover = if dashboard {
        "Suivre une macro de la scène ou une bande du son (menu Audio), sur toute la plage du réglage"
    } else {
        "Suivre une bande du son (menu Audio), sur toute la plage du réglage"
    };
    egui::ComboBox::from_id_salt("link")
        .width(48.0)
        .selected_text(text)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut link, Link::None, "Aucun lien");
            if dashboard {
                ui.separator();
                for index in 0..DASHBOARD_SIZE {
                    ui.selectable_value(
                        &mut link,
                        Link::Slider(index),
                        crate::macros::macro_label(index),
                    );
                }
            }
            ui.separator();
            for band in Band::ALL {
                ui.selectable_value(
                    &mut link,
                    Link::Band(band),
                    format!("Son : {}", band_label(band)),
                );
            }
        })
        .response
        .on_hover_text(hover);
    if link != before {
        effect.audio.remove(param.id);
        if dashboard {
            effect.links.remove(param.id);
        }
        match link {
            Link::None => {}
            Link::Slider(index) => {
                effect.links.insert(param.id.to_owned(), index);
            }
            Link::Band(band) => {
                effect.audio.insert(param.id.to_owned(), band);
            }
        }
    }
}

/// What a setting follows besides its own value.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Link {
    None,
    Slider(usize),
    Band(Band),
}

/// Name of a band of the sound.
pub(crate) fn band_label(band: Band) -> &'static str {
    match band {
        Band::Level => "niveau",
        Band::Bass => "graves",
        Band::Mid => "médiums",
        Band::High => "aigus",
    }
}

fn band_short_label(band: Band) -> &'static str {
    match band {
        Band::Level => "Niv.",
        Band::Bass => "Grav.",
        Band::Mid => "Méd.",
        Band::High => "Aigus",
    }
}

/// Name of an animation shape in the interface.
fn shape_label(shape: Shape) -> &'static str {
    match shape {
        Shape::Sine => "Sinus",
        Shape::Triangle => "Triangle",
        Shape::Ramp => "Rampe",
        Shape::Square => "Carré",
        Shape::Random => "Aléatoire",
        Shape::Keyframes => "Points clés",
    }
}

/// Starts or stops the animation of a setting.
fn animation_toggle(ui: &mut egui::Ui, param: &ParamInfo, effect: &mut Effect) {
    let animated = effect.animations.contains_key(param.id);
    let hint = if animated {
        "Arrêter l'animation de ce réglage"
    } else {
        "Animer ce réglage : une onde entre deux valeurs, au tempo ou en secondes"
    };
    if ui
        .selectable_label(animated, "~")
        .on_hover_text(hint)
        .clicked()
    {
        if animated {
            effect.animations.remove(param.id);
        } else {
            effect
                .animations
                .insert(param.id.to_owned(), Animation::new(param.min, param.max));
        }
    }
}

/// Shape, period and range of an animation.
pub(crate) fn animation_settings(ui: &mut egui::Ui, param: &ParamInfo, animation: &mut Animation) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("shape")
                .selected_text(shape_label(animation.shape))
                .show_ui(ui, |ui| {
                    for shape in Shape::ALL {
                        ui.selectable_value(&mut animation.shape, shape, shape_label(shape));
                    }
                });
            let (mut length, on_beats) = match animation.period {
                Period::Beats(length) => (length, true),
                Period::Seconds(length) => (length, false),
            };
            ui.add(
                egui::DragValue::new(&mut length)
                    .range(MIN_PERIOD..=64.0)
                    .speed(0.05)
                    .suffix(if on_beats { " temps" } else { " s" }),
            )
            .on_hover_text("Durée d'un cycle");
            let beats = ui
                .selectable_label(on_beats, "au tempo")
                .on_hover_text("Compter le cycle en temps, au tempo de la composition")
                .clicked()
                != on_beats;
            animation.period = if beats {
                Period::Beats(length)
            } else {
                Period::Seconds(length)
            };
            if ui
                .selectable_label(animation.once, "une fois")
                .on_hover_text(
                    "Enveloppe : un seul cycle à chaque lancement du clip, \
                     puis la dernière valeur est gardée",
                )
                .clicked()
            {
                animation.once = !animation.once;
            }
        });
        if animation.shape == Shape::Keyframes {
            // Starting from the wave's two ends.
            if animation.keys.is_empty() {
                animation.keys.insert(prism_core::Keyframe {
                    time: 0.0,
                    value: animation.from,
                    ease: prism_core::Ease::Linear,
                });
                animation.keys.insert(prism_core::Keyframe {
                    time: 1.0,
                    value: animation.to,
                    ease: prism_core::Ease::Linear,
                });
            }
            ui.label(
                RichText::new(format!(
                    "{} points clés : à placer dans la timeline",
                    animation.keys.len()
                ))
                .weak(),
            );
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = 70.0;
            ui.label("de");
            ui.add(
                Slider::new(&mut animation.from, param.min..=param.max)
                    .snaps([f64::from(param.default)]),
            );
            ui.label("à");
            ui.add(
                Slider::new(&mut animation.to, param.min..=param.max)
                    .snaps([f64::from(param.default)]),
            );
        });
    });
}

/// Returns where the control is drawn.
fn setting(ui: &mut egui::Ui, param: &ParamInfo, effect: &mut Effect) -> egui::Rect {
    let mut value = param.clamp(effect.param(param.id).unwrap_or(param.default));
    let response = if param.choices.is_empty() {
        ui.add(
            Slider::new(&mut value, param.min..=param.max)
                .snaps([f64::from(param.default)])
                .default_value(f64::from(param.default)),
        )
    } else {
        let selected = param.choices.get(value as usize).copied().unwrap_or("");
        egui::ComboBox::from_id_salt(param.id)
            .selected_text(selected)
            .show_ui(ui, |ui| {
                for (index, choice) in param.choices.iter().enumerate() {
                    ui.selectable_value(&mut value, index as f32, *choice);
                }
            })
            .response
    };
    let rect = response.rect;
    // Right click: the menu of the slider (random, default value). A list of
    // choices has the default value only.
    if param.choices.is_empty() {
        if crate::random::take_drawn(ui.ctx(), response.id) {
            crate::random::ask_param(
                ui.ctx(),
                crate::random::ParamAsk {
                    key: param.id.to_owned(),
                    min: param.min,
                    max: param.max,
                },
            );
        }
        response.on_hover_text("Clic droit : valeur aléatoire ou par défaut");
    } else {
        let mut reset = false;
        response
            .on_hover_text("Clic droit : valeur par défaut")
            .context_menu(|ui| {
                if ui.button("Valeur par défaut").clicked() {
                    reset = true;
                    ui.close();
                }
            });
        if reset {
            value = param.default;
        }
    }
    // Untouched settings stay out of the project file.
    let stored = effect.param(param.id);
    if stored != Some(value) && (stored.is_some() || value != param.default) {
        effect.set_param(param.id, value);
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_generator_keeps_the_shared_settings() {
        let mut generator = Effect::new("fractal_noise");
        generator.set_param("palette", 3.0);
        generator.set_param("octaves", 7.0);
        generator.links.insert("zoom".into(), 2);
        let spiral = find_generator("spiral").unwrap();
        switch_generator(&mut generator, spiral);
        assert_eq!(generator.kind, "spiral");
        assert_eq!(generator.param("palette"), Some(3.0));
        assert_eq!(generator.param("octaves"), None);
        assert_eq!(generator.links.get("zoom"), Some(&2));

        // Out of the bank: nothing kept.
        switch_generator(&mut generator, find_generator("gradient").unwrap());
        assert_eq!(generator.kind, "gradient");
        assert!(generator.params.is_empty() && generator.links.is_empty());
    }
}
