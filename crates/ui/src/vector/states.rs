//! The states of an item: several fills, one showing. Switching live is
//! what the strip under the appearance does.

use egui::{Color32, FontFamily, FontId, Sense, Stroke, pos2, vec2};
use prism_core::vector::{Item, ItemId, Scene, State};

use super::icons::{Glyph, icon_button};
use super::layers::swatch;
use super::section::property_label;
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

/// Removes the showing state; the last one cannot be removed. Returns
/// whether a state was removed.
pub(crate) fn remove_active(item: &mut Item) -> bool {
    let index = item.appearance.active();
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

/// The strip: one chip per state of the first selected item, with a dot of
/// its fill, then `+` and `−`, and the name of the one showing.
pub(crate) fn states_strip(ui: &mut egui::Ui, scene: &mut Scene, ids: &[ItemId]) {
    let Some(first) = ids.first().copied() else {
        return;
    };
    let Some(item) = scene.find(first) else {
        return;
    };
    let palette = theme::palette(ui);
    let chips: Vec<(String, Option<Color32>)> = item
        .appearance
        .states()
        .iter()
        .map(|s| (s.name.clone(), swatch(s.fill.as_ref(), palette)))
        .collect();
    let active = item.appearance.active();
    let count = chips.len();
    let mut shown = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for (index, (name, dot)) in chips.iter().enumerate() {
            if chip(ui, name, *dot, index == active).clicked() {
                shown = Some(index);
            }
        }
        if icon_button(
            ui,
            Glyph::Plus,
            "Ajouter un état, copie de celui qui s'affiche",
            true,
        )
        .clicked()
            && let Some(item) = scene.find_mut(first)
        {
            add_state(item);
        }
        if icon_button(ui, Glyph::Minus, "Retirer l'état qui s'affiche", count > 1).clicked()
            && let Some(item) = scene.find_mut(first)
        {
            remove_active(item);
        }
    });
    if let Some(index) = shown {
        show_state(scene, ids, index);
    }
    if let Some(item) = scene.find_mut(first) {
        let index = item.appearance.active();
        if let Some(state) = item.appearance.states_mut().get_mut(index) {
            ui.horizontal(|ui| {
                property_label(ui, "Nom");
                ui.add_sized(
                    [ui.available_width(), theme::CONTROL_HEIGHT],
                    egui::TextEdit::singleline(&mut state.name),
                );
            });
        }
    }
}

/// One state as a chip: the colour of its fill, then its name.
fn chip(ui: &mut egui::Ui, name: &str, dot: Option<Color32>, on: bool) -> egui::Response {
    let palette = theme::palette(ui);
    let galley = ui.painter().layout_no_wrap(
        name.to_owned(),
        FontId::new(theme::SIZE_BODY, FontFamily::Proportional),
        if on { Color32::WHITE } else { palette.text },
    );
    let width = 8.0 + 10.0 + 6.0 + galley.size().x + 10.0;
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, theme::CONTROL_HEIGHT), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, name.to_owned())
    });
    let fill = if on {
        palette.brand
    } else if response.hovered() {
        palette.bg_tertiary
    } else {
        palette.bg_secondary
    };
    let painter = ui.painter();
    painter.rect_filled(rect, theme::RADIUS, fill);
    let centre = pos2(rect.left() + 8.0 + 5.0, rect.center().y);
    match dot {
        Some(color) => {
            painter.circle_filled(centre, 5.0, color);
            painter.circle_stroke(centre, 5.0, Stroke::new(1.0, Color32::from_white_alpha(70)));
        }
        None => {
            painter.circle_stroke(centre, 4.5, Stroke::new(1.0, palette.text_tertiary));
        }
    }
    let text_color = if on { Color32::WHITE } else { palette.text };
    painter.galley(
        pos2(centre.x + 11.0, rect.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            theme::RADIUS,
            Stroke::new(1.5, palette.brand_text),
            egui::StrokeKind::Outside,
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use prism_core::vector::{Anchor, Pos, Scene};

    use super::{add_state, remove_active, show_state};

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
        assert!(!remove_active(item));
        add_state(item);
        assert!(remove_active(item));
        assert_eq!(item.appearance.states().len(), 1);
        assert_eq!(item.appearance.active(), 0);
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
