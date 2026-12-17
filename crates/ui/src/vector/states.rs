//! The states of an item: several fills, one showing. Switching live is
//! what the strip under the appearance does.

use egui::{Color32, FontFamily, FontId, Sense, Stroke, pos2, vec2};
use prism_core::vector::{Item, ItemId, Scene, State};

use super::icons::{Glyph, bare_icon_button};
use super::layers::swatch;
use crate::theme;

/// Adds a copy of the showing state at the end, named after its number,
/// and shows it. Returns its index.
pub(crate) fn add_state(item: &mut Item) -> usize {
    let mut state: State = item.appearance.active_state().clone();
    state.name = format!("État {}", item.appearance.states().len() + 1);
    let index = item.appearance.add_state(state);
    // The index just returned exists.
    let _ = item.appearance.set_active(index);
    index
}

/// Removes state `index`; the last one cannot be removed. The one showing
/// stays the same state, or the nearest when it was the one removed.
/// Returns whether a state was removed.
pub(crate) fn remove_at(item: &mut Item, index: usize) -> bool {
    item.appearance.remove_state(index).is_ok()
}

/// Shows state `index` on every item of `ids` that has it. Returns whether
/// anything changed.
pub(crate) fn show_state(scene: &mut Scene, ids: &[ItemId], index: usize) -> bool {
    let mut changed = false;
    for id in ids {
        if let Some(item) = scene.find_mut(*id)
            && item.appearance.active() != index
            && item.appearance.set_active(index).is_ok()
        {
            changed = true;
        }
    }
    changed
}

/// The list of states of the first selected item: a "+" at the right of a
/// first row, then one row per state with the colour of its fill and its
/// name, and a "−" to remove it. Clicking a row shows that state on the
/// whole selection; the name of the one showing is edited in place.
pub(crate) fn states_strip(ui: &mut egui::Ui, scene: &mut Scene, ids: &[ItemId]) {
    let Some(first) = ids.first().copied() else {
        return;
    };
    let Some(item) = scene.find(first) else {
        return;
    };
    let palette = theme::palette(ui);
    let rows: Vec<Option<Color32>> = item
        .appearance
        .states()
        .iter()
        .map(|s| swatch(s.fill.as_ref(), palette))
        .collect();
    let active = item.appearance.active();
    let count = rows.len();
    let mut shown = None;
    let mut remove = None;
    let mut add = false;

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Un clic affiche un état").color(palette.text_tertiary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            add = bare_icon_button(
                ui,
                Glyph::Plus,
                "Ajouter un état, copie de celui qui s'affiche",
                true,
            )
            .clicked();
        });
    });
    for (index, dot) in rows.iter().enumerate() {
        let on = index == active;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_2;
            let width = ui.available_width() - theme::CONTROL_HEIGHT - theme::SPACE_2;
            let (rect, response) =
                ui.allocate_exact_size(vec2(width, theme::CONTROL_HEIGHT), Sense::click());
            let name = scene
                .find(first)
                .and_then(|i| i.appearance.states().get(index).map(|s| s.name.clone()))
                .unwrap_or_default();
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    true,
                    on,
                    format!("Afficher {name}"),
                )
            });
            if response.clicked() && !on {
                shown = Some(index);
            }
            let fill = if on || response.hovered() {
                palette.bg_tertiary
            } else {
                palette.bg_secondary
            };
            let painter = ui.painter();
            painter.rect_filled(rect, theme::RADIUS, fill);
            if on {
                painter.rect_stroke(
                    rect,
                    theme::RADIUS,
                    Stroke::new(1.0, palette.brand),
                    egui::StrokeKind::Inside,
                );
            }
            let centre = pos2(rect.left() + 14.0, rect.center().y);
            match dot {
                Some(color) => {
                    painter.circle_filled(centre, 5.0, *color);
                    painter.circle_stroke(
                        centre,
                        5.0,
                        Stroke::new(1.0, Color32::from_white_alpha(70)),
                    );
                }
                None => {
                    painter.circle_stroke(centre, 4.5, Stroke::new(1.0, palette.text_tertiary));
                }
            }
            let text_rect = egui::Rect::from_min_max(
                pos2(rect.left() + 26.0, rect.top()),
                pos2(rect.right() - 6.0, rect.bottom()),
            );
            if on {
                if let Some(state) = scene
                    .find_mut(first)
                    .and_then(|i| i.appearance.states_mut().get_mut(index))
                {
                    let mut inner = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(text_rect)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    inner.add(
                        egui::TextEdit::singleline(&mut state.name)
                            .frame(egui::Frame::new())
                            .desired_width(text_rect.width()),
                    );
                }
            } else {
                painter.text(
                    pos2(text_rect.left(), rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &name,
                    FontId::new(theme::SIZE_BODY, FontFamily::Proportional),
                    palette.text,
                );
            }
            if bare_icon_button(ui, Glyph::Minus, "Retirer l'état", count > 1).clicked() {
                remove = Some(index);
            }
        });
    }
    if add && let Some(item) = scene.find_mut(first) {
        add_state(item);
    }
    if let Some(index) = remove
        && let Some(item) = scene.find_mut(first)
    {
        remove_at(item, index);
    }
    if let Some(index) = shown {
        show_state(scene, ids, index);
    }
}

#[cfg(test)]
mod tests {
    use prism_core::vector::{Anchor, Pos, Scene};

    use super::{add_state, remove_at, show_state};

    fn scene_of(n: usize) -> (Scene, Vec<prism_core::vector::ItemId>) {
        let mut scene = Scene::new("t");
        let ids = (0..n)
            .map(|i| {
                let a = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]
                    .map(|(x, y)| Anchor::corner(Pos::new(x + i as f32, y)))
                    .to_vec();
                scene.add_shape(None, "s", a, true).unwrap()
            })
            .collect();
        (scene, ids)
    }

    #[test]
    fn adding_a_state_copies_the_showing_one_and_shows_the_copy() {
        let (mut scene, ids) = scene_of(1);
        let item = scene.find_mut(ids[0]).unwrap();
        let index = add_state(item);
        assert_eq!(index, 1);
        assert_eq!(item.appearance.active(), 1);
        assert_eq!(item.appearance.states()[1].name, "État 2");
        assert_eq!(
            item.appearance.states()[1].fill,
            item.appearance.states()[0].fill
        );
    }

    #[test]
    fn the_last_state_cannot_be_removed() {
        let (mut scene, ids) = scene_of(1);
        let item = scene.find_mut(ids[0]).unwrap();
        assert!(!remove_at(item, 0));
        add_state(item);
        assert!(remove_at(item, 1));
        assert_eq!(item.appearance.states().len(), 1);
        assert_eq!(item.appearance.active(), 0);
    }

    #[test]
    fn removing_a_state_before_the_showing_one_keeps_the_same_state_showing() {
        let (mut scene, ids) = scene_of(1);
        let item = scene.find_mut(ids[0]).unwrap();
        add_state(item);
        add_state(item);
        item.appearance.states_mut()[2].name = "Le bon".to_owned();
        assert_eq!(item.appearance.active(), 2);
        assert!(remove_at(item, 0));
        assert_eq!(item.appearance.active_state().name, "Le bon");
    }

    #[test]
    fn showing_a_state_skips_the_items_that_do_not_have_it() {
        let (mut scene, ids) = scene_of(2);
        add_state(scene.find_mut(ids[0]).unwrap());
        scene
            .find_mut(ids[0])
            .unwrap()
            .appearance
            .set_active(0)
            .unwrap();
        assert!(show_state(&mut scene, &ids, 1));
        assert_eq!(scene.find(ids[0]).unwrap().appearance.active(), 1);
        assert_eq!(scene.find(ids[1]).unwrap().appearance.active(), 0);
        assert!(!show_state(&mut scene, &ids, 1), "already showing");
    }
}
