//! The panel of the look: what fills and outlines the selection, the shape
//! of the outline, and the colours of the next shapes when nothing is
//! selected. Opacity and blend mode are in the layers panel, with the
//! other settings of the item as a whole.

use egui::{Color32, Sense, vec2};
use prism_core::vector::{Item, ItemId, ItemKind, Paint, Scene, Stack};

use super::icons::{Glyph, icon_button};
use super::layers::thumbnail;
use super::section::property_label;
use super::workspace::Workspace;
use crate::theme;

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
    let before = item.appearance.active_state().clone();
    let mut edited = before.clone();
    let mut style = item.appearance.stroke_style.clone();
    let before_style = style.clone();

    if summary(ui, item, ids.len()) {
        std::mem::swap(&mut edited.fills, &mut edited.strokes);
        std::mem::swap(&mut edited.hidden_fills, &mut edited.hidden_strokes);
    }
    ui.add_space(theme::SPACE_1);
    if group {
        ui.add(
            egui::Label::new(
                egui::RichText::new(
                    "Les fonds et les contours d'un groupe remplacent ceux de ses membres.",
                )
                .color(theme::palette(ui).text_tertiary),
            )
            .wrap(),
        );
    }
    let owner = egui::Id::new(first).value();
    ui.add_space(theme::SPACE_2);
    super::paint_block::paint_stack(
        ui,
        Stack::Fills,
        owner,
        "Remplissage",
        &mut edited,
        Paint::Solid {
            color: [0.94, 0.94, 0.94, 1.0],
        },
        |_, _| {},
    );
    ui.add_space(theme::SPACE_3);
    super::paint_block::paint_stack(
        ui,
        Stack::Strokes,
        owner,
        "Tracé",
        &mut edited,
        Paint::Solid {
            color: [0.0, 0.0, 0.0, 1.0],
        },
        |ui, off| super::paint_block::stroke_rows(ui, &mut style, off),
    );

    // Only what changed is written, to every selected item.
    let fills_changed = edited.fills != before.fills || edited.hidden_fills != before.hidden_fills;
    let strokes_changed =
        edited.strokes != before.strokes || edited.hidden_strokes != before.hidden_strokes;
    for id in ids {
        let Some(item) = scene.find_mut(id) else {
            continue;
        };
        if fills_changed {
            let state = item.appearance.active_state_mut();
            state.fills = edited.fills.clone();
            state.hidden_fills = edited.hidden_fills.clone();
        }
        if strokes_changed {
            let state = item.appearance.active_state_mut();
            state.strokes = edited.strokes.clone();
            state.hidden_strokes = edited.hidden_strokes.clone();
        }
        if style != before_style {
            item.appearance.stroke_style = style.clone();
        }
    }
    // The next shapes look like the one just edited, when it is a colour.
    if let Some(Paint::Solid { color }) = edited.fill() {
        editor.style.fill = Some(*color);
    }
    if let Some(Paint::Solid { color }) = edited.stroke() {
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
