//! The panel of the look: what fills and outlines the selection, the shape
//! of the outline, and the colours of the next shapes when nothing is
//! selected. Opacity and blend mode are in the layers panel, with the
//! other settings of the item as a whole.

use egui::{Color32, Sense, vec2};
use prism_core::vector::{Cap, Item, ItemId, ItemKind, Join, Paint, Scene, StrokeStyle};

use super::icons::{Glyph, icon_button};
use super::layers::thumbnail;
use super::section::{property_label, segmented};
use super::workspace::Workspace;
use crate::theme;

const CAPS: [(Cap, &str); 3] = [
    (Cap::Butt, "Plat"),
    (Cap::Round, "Rond"),
    (Cap::Square, "Carré"),
];
const JOINS: [(Join, &str); 3] = [
    (Join::Miter, "Pointu"),
    (Join::Round, "Rond"),
    (Join::Bevel, "Biseau"),
];
/// Length of the marks and gaps of a dashed line when it is switched on.
const DEFAULT_DASH: f32 = 8.0;

/// The panel of the look: fill and outline of the selection, or the
/// colours of the next shapes when nothing is selected.
pub(crate) fn appearance_panel(ui: &mut egui::Ui, workspace: &mut Workspace, scene: &mut Scene) {
    let editor = &mut workspace.editor;
    let ids: Vec<ItemId> = editor
        .selection
        .iter()
        .copied()
        .filter(|id| scene.find(*id).is_some())
        .collect();
    let Some(first) = ids.first().copied() else {
        summary_empty(ui);
        style_editor(
            ui,
            &mut editor.style.fill,
            &mut editor.style.stroke,
            &mut editor.style.width,
        );
        return;
    };
    let Some(item) = scene.find(first) else {
        return;
    };
    let group = matches!(item.kind, ItemKind::Group { .. });
    let state = item.appearance.active_state();
    let (mut fill, mut stroke) = (state.fill.clone(), state.stroke.clone());
    let (before_fill, before_stroke) = (fill.clone(), stroke.clone());
    let mut style = item.appearance.stroke_style.clone();
    let before_style = style.clone();

    if summary(ui, item, ids.len()) {
        std::mem::swap(&mut fill, &mut stroke);
    }
    ui.add_space(theme::SPACE_1);
    if group {
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "Le fond et le contour d'un groupe remplacent ceux de ses membres.",
                )
                .color(theme::palette(ui).text_tertiary),
            )
            .wrap(),
        );
    }
    super::paint::paint_editor(ui, "fill", "Fond", &mut fill);
    super::paint::paint_editor(ui, "stroke", "Contour", &mut stroke);
    if stroke.is_some() {
        stroke_style_editor(ui, &mut style);
    }

    for id in ids {
        let Some(item) = scene.find_mut(id) else {
            continue;
        };
        if fill != before_fill {
            item.appearance.active_state_mut().fill = fill.clone();
        }
        if stroke != before_stroke {
            item.appearance.active_state_mut().stroke = stroke.clone();
        }
        if style != before_style {
            item.appearance.stroke_style = style.clone();
        }
    }
    // The next shapes look like the one just edited, when it is a colour.
    if let Some(Paint::Solid { color }) = &fill {
        editor.style.fill = Some(*color);
    }
    if let Some(Paint::Solid { color }) = &stroke {
        editor.style.stroke = Some(*color);
    }
}

/// Head of the panel for a selection: a thumbnail, the name, how many items
/// and the button that swaps fill and outline. Returns whether swapping was
/// asked.
fn summary(ui: &mut egui::Ui, item: &Item, count: usize) -> bool {
    let palette = theme::palette(ui);
    let mut swap = false;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
        thumbnail(ui.painter(), rect, item, palette, 1.0);
        let kind = if matches!(item.kind, ItemKind::Group { .. }) {
            "Groupe"
        } else {
            "Tracé"
        };
        let name = if item.name.is_empty() {
            kind
        } else {
            &item.name
        };
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(
                egui::Label::new(
                    egui::RichText::new(name)
                        .family(theme::semibold())
                        .size(theme::SIZE_BODY + 1.0),
                )
                .truncate(),
            );
            let sub = if count > 1 {
                format!("{count} éléments sélectionnés")
            } else {
                kind.to_owned()
            };
            ui.label(egui::RichText::new(sub).color(palette.text_tertiary));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            swap = icon_button(ui, Glyph::Swap, "Échanger le fond et le contour", true).clicked();
        });
    });
    swap
}

/// Head of the panel with nothing selected.
fn summary_empty(ui: &mut egui::Ui) {
    let palette = theme::palette(ui);
    ui.label(egui::RichText::new("Prochaines formes").family(theme::semibold()));
    ui.add(
        egui::Label::new(
            egui::RichText::new("Ces réglages s'appliquent aux formes que vous dessinerez.")
                .color(palette.text_tertiary),
        )
        .wrap(),
    );
    ui.add_space(theme::SPACE_1);
}

/// Weight, ends, corners and dashes of the outline.
fn stroke_style_editor(ui: &mut egui::Ui, style: &mut StrokeStyle) {
    ui.horizontal(|ui| {
        property_label(ui, "Épaisseur");
        ui.add(
            egui::DragValue::new(&mut style.width)
                .range(0.0..=400.0)
                .speed(0.5)
                .suffix(" px"),
        );
    });
    ui.horizontal(|ui| {
        property_label(ui, "Bouts");
        let at = CAPS.iter().position(|(c, _)| *c == style.cap).unwrap_or(0);
        let names = CAPS.map(|(_, name)| name);
        if let Some(index) = segmented(ui, "Bouts", &names, at) {
            style.cap = CAPS[index].0;
        }
    });
    ui.horizontal(|ui| {
        property_label(ui, "Coins");
        let at = JOINS
            .iter()
            .position(|(j, _)| *j == style.join)
            .unwrap_or(0);
        let names = JOINS.map(|(_, name)| name);
        if let Some(index) = segmented(ui, "Coins", &names, at) {
            style.join = JOINS[index].0;
        }
    });
    ui.horizontal(|ui| {
        property_label(ui, "Tirets");
        let mut on = !style.dash.is_empty();
        if theme::switch_row(ui, &mut on, "").changed() {
            style.dash = if on {
                vec![DEFAULT_DASH, DEFAULT_DASH]
            } else {
                Vec::new()
            };
        }
        if let Some(length) = style.dash.first().copied() {
            let mut length = length;
            if ui
                .add(
                    egui::DragValue::new(&mut length)
                        .range(0.5..=400.0)
                        .speed(0.5)
                        .suffix(" px"),
                )
                .changed()
            {
                style.dash = vec![length, length];
            }
        }
    });
}

/// Colours of the next shapes: a switch per paint and its colour.
fn style_editor(
    ui: &mut egui::Ui,
    fill: &mut Option<[f32; 4]>,
    stroke: &mut Option<[f32; 4]>,
    width: &mut f32,
) {
    for (label, paint) in [("Fond", &mut *fill), ("Contour", &mut *stroke)] {
        ui.horizontal(|ui| {
            property_label(ui, label);
            let mut on = paint.is_some();
            let word = if on { "Oui" } else { "Non" };
            if theme::switch_row(ui, &mut on, word).changed() {
                *paint = on.then_some([1.0, 1.0, 1.0, 1.0]);
            }
            if let Some(color) = paint {
                let [r, g, b, a] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                let mut shown = Color32::from_rgba_unmultiplied(r, g, b, a);
                if egui::color_picker::color_edit_button_srgba(
                    ui,
                    &mut shown,
                    egui::color_picker::Alpha::OnlyBlend,
                )
                .changed()
                {
                    *color = shown.to_srgba_unmultiplied().map(|c| f32::from(c) / 255.0);
                }
            }
        });
    }
    ui.horizontal(|ui| {
        property_label(ui, "Épaisseur");
        ui.add(
            egui::DragValue::new(width)
                .range(0.0..=400.0)
                .speed(0.5)
                .suffix(" px"),
        );
    });
}
