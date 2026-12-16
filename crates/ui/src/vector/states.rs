//! The states of an item: several fills, one showing. Switching live is
//! what the strip under the appearance does.

use prism_core::vector::{Item, ItemId, Scene, State};

use crate::theme::Emphasis;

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

/// The strip: one button per state of the first selected item, `+` and `−`.
pub(crate) fn states_strip(ui: &mut egui::Ui, scene: &mut Scene, ids: &[ItemId]) {
    let Some(first) = ids.first().copied() else {
        return;
    };
    let Some(item) = scene.find(first) else {
        return;
    };
    let names: Vec<String> = item
        .appearance
        .states()
        .iter()
        .map(|s| s.name.clone())
        .collect();
    let active = item.appearance.active();
    ui.label(egui::RichText::new("États").semibold());
    ui.horizontal_wrapped(|ui| {
        for (index, name) in names.iter().enumerate() {
            let label = format!("{} {}", index + 1, name);
            if ui.selectable_label(index == active, label).clicked() {
                show_state(scene, ids, index);
            }
        }
        if ui
            .button("+")
            .on_hover_text("Ajouter un état, copie de celui qui s'affiche")
            .clicked()
            && let Some(item) = scene.find_mut(first)
        {
            add_state(item);
        }
        if names.len() > 1
            && ui
                .button("−")
                .on_hover_text("Retirer l'état qui s'affiche")
                .clicked()
            && let Some(item) = scene.find_mut(first)
        {
            remove_active(item);
        }
    });
    if let Some(item) = scene.find_mut(first) {
        let index = item.appearance.active();
        if let Some(state) = item.appearance.states_mut().get_mut(index) {
            ui.horizontal(|ui| {
                ui.label("Nom");
                ui.text_edit_singleline(&mut state.name);
            });
        }
    }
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
