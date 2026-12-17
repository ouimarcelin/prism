//! The effects of a scene: add from the catalog, from a file or from the
//! plugin folder; bypass, remove, and every setting with its animation and
//! what drives it (a macro of the scene, a band of the sound).

use prism_core::{Effect, EffectOwner};
use prism_fx::CATALOG;

use crate::effects::{describe, isf_effect, pick_isf_file, settings};
use crate::learn::Learn;
use crate::plugins::PluginShelf;
use crate::theme;

use super::icons::{Glyph, draw_glyph, icon_button};

/// The eye of an effect: lit when the effect runs, faint when it is paused.
fn bypass_toggle(ui: &mut egui::Ui, running: bool, tip: &str) -> egui::Response {
    let palette = theme::palette(ui);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(theme::CONTROL_HEIGHT, theme::CONTROL_HEIGHT),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, running, tip.to_owned())
    });
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, theme::RADIUS, palette.bg_secondary);
    }
    let color = if running {
        palette.text
    } else {
        palette.text_tertiary.gamma_multiply(0.6)
    };
    draw_glyph(ui.painter(), rect, Glyph::Eye, color, 0.95);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            theme::RADIUS,
            egui::Stroke::new(1.5, palette.brand_text),
            egui::StrokeKind::Outside,
        );
    }
    response.on_hover_text(tip)
}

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
/// Each effect is a row with its switch, its name and a remove button; the
/// settings fold under it. Returns whether anything changed.
pub(crate) fn effects_panel(
    ui: &mut egui::Ui,
    id: &str,
    effects: &mut Vec<Effect>,
    plugins: &mut PluginShelf,
) -> bool {
    let palette = theme::palette(ui);
    let mut changed = false;
    let mut remove = None;
    if effects.is_empty() {
        ui.add(
            egui::Label::new(
                egui::RichText::new("Aucun effet. Ajoutez-en un : il s'applique à toute la scène.")
                    .color(palette.text_tertiary),
            )
            .wrap(),
        );
    }
    for (index, effect) in effects.iter_mut().enumerate() {
        let info = match describe(effect) {
            Ok(info) => info,
            Err(message) => {
                ui.label(egui::RichText::new(message).weak());
                continue;
            }
        };
        let row_id = format!("{id}-{index}");
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.make_persistent_id(&row_id),
            true,
        );
        let bypassed = effect.bypass;
        let header = state.show_header(ui, |ui| {
            let tip = if bypassed {
                "Effet en pause : cliquer pour l'activer"
            } else {
                "Effet actif : cliquer pour le mettre en pause"
            };
            if bypass_toggle(ui, !bypassed, tip).clicked() {
                effect.bypass = !effect.bypass;
                changed = true;
            }
            let color = if bypassed {
                palette.text_tertiary
            } else {
                palette.text
            };
            ui.label(egui::RichText::new(info.label).color(color));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Glyph::Trash, "Retirer l'effet", true).clicked() {
                    remove = Some(index);
                }
            });
        });
        header.body(|ui| {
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
