//! The bank of effects and generators: families, a search, a moving
//! preview of each; dragged onto the grid or onto a chain of effects, or
//! double-clicked to go to the selection.

use egui::{Rect, Sense, Stroke, StrokeKind, Vec2};
use prism_core::EffectOwner;
use prism_engine::{effect_preview_rect, preview_rect};
use prism_fx::{CATALOG, EFFECT_CATEGORIES, EffectInfo, GENERATOR_CATEGORIES, GENERATORS};

use crate::panel::ControlPanel;
use crate::theme::{self, Emphasis};

/// Narrowest preview in the bank, in points; wider panes get more columns
/// or wider previews.
const TILE_MIN: f32 = 112.0;
/// Space between previews, in points.
const TILE_GAP: f32 = 8.0;

/// Size of a preview in a pane `width` wide: as many columns as fit
/// [`TILE_MIN`], sharing the width, in 16:9.
fn tile_size(width: f32) -> Vec2 {
    // Room for the scroll bar, and for rounding.
    let width = (width - 8.0).max(TILE_MIN);
    let columns = ((width + TILE_GAP) / (TILE_MIN + TILE_GAP))
        .floor()
        .max(1.0);
    let tile = (width - TILE_GAP * (columns - 1.0)) / columns;
    Vec2::new(tile, (tile * 9.0 / 16.0).round())
}

/// An effect or a generator of the bank, while dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BankItem {
    pub(crate) info: &'static EffectInfo,
    pub(crate) generator: bool,
}

/// What a pane of the bank lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BankKind {
    Effects,
    Generators,
}

impl BankKind {
    /// Families of the kind, with the kinds each holds.
    fn families(self) -> &'static [(&'static str, &'static [&'static str])] {
        match self {
            Self::Effects => EFFECT_CATEGORIES,
            Self::Generators => GENERATOR_CATEGORIES,
        }
    }

    /// Everything of the kind.
    fn list(self) -> &'static [EffectInfo] {
        match self {
            Self::Effects => CATALOG,
            Self::Generators => GENERATORS,
        }
    }

    /// Title of the pane.
    fn title(self) -> &'static str {
        match self {
            Self::Effects => "Effet",
            Self::Generators => "Générateur",
        }
    }
}

/// What a pane of the bank shows: a family, a search.
#[derive(Default)]
pub(crate) struct BankState {
    family: Option<usize>,
    search: String,
}

/// The items of `kind` that match the family and the search of `state`.
fn filtered(kind: BankKind, state: &BankState) -> Vec<BankItem> {
    let search = state.search.trim().to_lowercase();
    kind.list()
        .iter()
        .filter(|info| {
            state.family.is_none_or(|family| {
                kind.families()
                    .get(family)
                    .is_some_and(|(_, kinds)| kinds.contains(&info.kind))
            })
        })
        .filter(|info| search.is_empty() || info.label.to_lowercase().contains(&search))
        .map(|info| BankItem {
            info,
            generator: kind == BankKind::Generators,
        })
        .collect()
}

/// The kind of effect of the bank dropped on `rect` this frame, if any;
/// outlines `rect` while one is held over it.
pub(crate) fn effect_dropped(ui: &egui::Ui, rect: Rect) -> Option<&'static str> {
    dropped(ui, rect, false)
}

/// The kind of generator of the bank dropped on `rect` this frame, if any.
pub(crate) fn generator_dropped(ui: &egui::Ui, rect: Rect) -> Option<&'static str> {
    dropped(ui, rect, true)
}

fn dropped(ui: &egui::Ui, rect: Rect, generator: bool) -> Option<&'static str> {
    let item = egui::DragAndDrop::payload::<BankItem>(ui.ctx())?;
    if item.generator != generator {
        return None;
    }
    let pointer = ui.ctx().pointer_interact_pos()?;
    if !rect.contains(pointer) || !ui.clip_rect().contains(pointer) {
        return None;
    }
    let palette = theme::palette(ui);
    ui.painter().rect(
        rect,
        theme::RADIUS,
        palette.brand.gamma_multiply(0.12),
        Stroke::new(1.5, palette.brand),
        StrokeKind::Inside,
    );
    if ui.input(|input| input.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        return Some(item.info.kind);
    }
    None
}

/// Draws the preview of `item` in `rect`, or a plain card without previews.
fn paint_preview(ui: &egui::Ui, previews: Option<egui::TextureId>, item: BankItem, rect: Rect) {
    let index = if item.generator {
        GENERATORS
            .iter()
            .position(|known| known.kind == item.info.kind)
    } else {
        CATALOG
            .iter()
            .position(|known| known.kind == item.info.kind)
    };
    match (previews, index) {
        (Some(texture), Some(index)) => {
            let [left, top, right, bottom] = if item.generator {
                preview_rect(index)
            } else {
                effect_preview_rect(index)
            };
            ui.painter().image(
                texture,
                rect,
                Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom)),
                egui::Color32::WHITE,
            );
        }
        _ => {
            ui.painter()
                .rect_filled(rect, theme::RADIUS, theme::palette(ui).card);
        }
    }
}

impl ControlPanel {
    /// The pane of generators: families, a search, a moving preview of each.
    pub(crate) fn generator_bank(&mut self, ui: &mut egui::Ui, previews: Option<egui::TextureId>) {
        self.bank_pane(ui, BankKind::Generators, previews);
    }

    /// The pane of effects: families, a search, a moving preview of each.
    pub(crate) fn effect_bank(&mut self, ui: &mut egui::Ui, previews: Option<egui::TextureId>) {
        self.bank_pane(ui, BankKind::Effects, previews);
    }

    fn bank_pane(&mut self, ui: &mut egui::Ui, kind: BankKind, previews: Option<egui::TextureId>) {
        let palette = theme::palette(ui);
        let mut picked = None;
        let state = &mut self.bank[kind as usize];
        ui.label(egui::RichText::new(kind.title()).semibold());
        let families = kind.families();
        let family_name = state
            .family
            .and_then(|family| families.get(family))
            .map_or("Toutes les familles", |(name, _)| *name);
        // The search and the families share one line, half each.
        ui.horizontal(|ui| {
            let half = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(60.0);
            ui.add(
                egui::TextEdit::singleline(&mut state.search)
                    .hint_text("Rechercher…")
                    .desired_width(half),
            );
            egui::ComboBox::from_id_salt(("bank family", kind as usize))
                .selected_text(family_name)
                .width(half - 24.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.family, None, "Toutes les familles");
                    for (index, (name, kinds)) in families.iter().enumerate() {
                        ui.selectable_value(
                            &mut state.family,
                            Some(index),
                            format!("{name} ({})", kinds.len()),
                        );
                    }
                });
        });
        let shown = filtered(kind, state);
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .id_salt(("bank", kind as usize))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let tile = tile_size(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(TILE_GAP, TILE_GAP);
                    for item in shown {
                        let (rect, response) =
                            ui.allocate_exact_size(tile + Vec2::new(0.0, 18.0), Sense::click_and_drag());
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, item.info.label)
                        });
                        let image = Rect::from_min_size(rect.min, tile);
                        paint_preview(ui, previews, item, image);
                        ui.painter().text(
                            egui::pos2(rect.left() + 2.0, image.bottom() + 3.0),
                            egui::Align2::LEFT_TOP,
                            item.info.label,
                            egui::FontId::proportional(11.5),
                            palette.text,
                        );
                        if response.hovered() {
                            ui.painter().rect_stroke(
                                image,
                                theme::RADIUS,
                                Stroke::new(1.0, palette.brand),
                                StrokeKind::Outside,
                            );
                        }
                        let response = response.on_hover_text(if item.generator {
                            "Glisser sur une case, ou double-cliquer pour la case sélectionnée"
                        } else {
                            "Glisser sur une case, une couche ou une chaîne d'effets, ou double-cliquer pour la sélection"
                        });
                        if response.dragged() {
                            egui::DragAndDrop::set_payload(ui.ctx(), item);
                            drag_label(ui, item);
                        }
                        if response.double_clicked() {
                            picked = Some(item);
                        }
                    }
                });
            });
        if let Some(item) = picked {
            self.bank_to_selection(item);
        }
    }

    /// Puts `item` on the selection: a generator in the selected cell, an
    /// effect on its clip, or on its layer when the cell is empty.
    fn bank_to_selection(&mut self, item: BankItem) {
        let Some(slot) = self.selected else {
            return;
        };
        if item.generator {
            self.use_generator(slot, item.info);
            return;
        }
        let owner = if self.document.composition().clip(slot).is_some() {
            EffectOwner::Clip { slot }
        } else {
            EffectOwner::Layer { layer: slot.layer }
        };
        if let Some(effects) = self.effects_of(owner) {
            effects.push(item.info.create());
        }
    }
}

/// The name of what is dragged, next to the pointer.
fn drag_label(ui: &egui::Ui, item: BankItem) {
    let Some(pointer) = ui.ctx().pointer_interact_pos() else {
        return;
    };
    let palette = theme::palette(ui);
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("bank drag label"),
    ));
    let text = painter.layout_no_wrap(
        item.info.label.to_owned(),
        egui::FontId::proportional(13.0),
        palette.text,
    );
    let rect = Rect::from_min_size(
        pointer + Vec2::new(14.0, 6.0),
        text.size() + Vec2::new(12.0, 6.0),
    );
    painter.rect_filled(rect, theme::RADIUS, palette.menu);
    painter.galley(rect.min + Vec2::new(6.0, 3.0), text, palette.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(family: Option<usize>, search: &str) -> BankState {
        BankState {
            family,
            search: search.to_owned(),
        }
    }

    #[test]
    fn empty_search_and_family_returns_everything() {
        assert_eq!(
            filtered(BankKind::Effects, &state(None, "")).len(),
            CATALOG.len()
        );
        assert_eq!(
            filtered(BankKind::Generators, &state(None, "  ")).len(),
            GENERATORS.len()
        );
    }

    #[test]
    fn generator_items_are_flagged() {
        assert!(
            filtered(BankKind::Generators, &state(None, ""))
                .iter()
                .all(|item| item.generator)
        );
        assert!(
            filtered(BankKind::Effects, &state(None, ""))
                .iter()
                .all(|item| !item.generator)
        );
    }

    #[test]
    fn search_is_case_insensitive() {
        let label = CATALOG[0].label;
        let upper = filtered(BankKind::Effects, &state(None, &label.to_uppercase()));
        let lower = filtered(BankKind::Effects, &state(None, &label.to_lowercase()));
        assert!(!upper.is_empty());
        assert_eq!(upper, lower);
        assert!(upper.iter().any(|item| item.info.label == label));
    }

    #[test]
    fn family_filters_by_kind() {
        let (_, kinds) = EFFECT_CATEGORIES[0];
        let shown = filtered(BankKind::Effects, &state(Some(0), ""));
        assert!(!shown.is_empty());
        assert!(shown.iter().all(|item| kinds.contains(&item.info.kind)));
        assert_eq!(
            shown.len(),
            CATALOG
                .iter()
                .filter(|info| kinds.contains(&info.kind))
                .count()
        );
    }

    #[test]
    fn previews_fill_the_width_of_the_pane() {
        // A narrow pane: one column, as wide as the pane.
        let narrow = tile_size(TILE_MIN + 8.0);
        assert!((narrow.x - TILE_MIN).abs() < 1e-3, "{narrow:?}");
        // Wide enough for three: three columns share the width.
        let wide = tile_size(3.0 * TILE_MIN + 2.0 * TILE_GAP + 8.0 + 30.0);
        let columns = ((wide.x * 3.0 + 2.0 * TILE_GAP + 8.0)
            / (3.0 * TILE_MIN + 2.0 * TILE_GAP + 8.0 + 30.0)
            * 3.0)
            .round();
        assert_eq!(columns, 3.0);
        assert!(wide.x > TILE_MIN, "{wide:?}");
        // Always 16:9, rounded to a point.
        assert!((wide.y - wide.x * 9.0 / 16.0).abs() <= 0.5);
        // Never under the narrowest, whatever the pane.
        assert!(tile_size(10.0).x >= TILE_MIN);
    }

    #[test]
    fn unknown_family_shows_nothing() {
        assert!(filtered(BankKind::Effects, &state(Some(usize::MAX), "")).is_empty());
    }
}
