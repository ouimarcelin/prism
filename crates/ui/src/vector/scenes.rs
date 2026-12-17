//! The scene bar: the drawings of the project, one button each. Recalling
//! one shows it (the engine fades it in over the one before) and edits it.

use egui::Key;
use prism_core::vector::Scene;

use crate::theme::Emphasis;

/// Most scenes a key can recall.
const KEYED: usize = 9;

/// Name for a new scene: the first "Scène N" no scene has.
fn free_name(scenes: &[Scene]) -> String {
    (1..)
        .map(|n| format!("Scène {n}"))
        .find(|name| scenes.iter().all(|s| &s.name != name))
        .unwrap_or_default()
}

/// Inserts an empty scene after `after`, of the same size and rate and with
/// the same transition time. Returns its index.
pub(crate) fn add_scene(scenes: &mut Vec<Scene>, after: usize) -> usize {
    let name = free_name(scenes);
    let mut scene = Scene::new(name);
    if let Some(model) = scenes.get(after) {
        scene.resolution = model.resolution;
        scene.frame_rate = model.frame_rate;
        scene.transition_ms = model.transition_ms;
    }
    let at = (after + 1).min(scenes.len());
    scenes.insert(at, scene);
    at
}

/// Inserts a copy of the scene at `index` after it. Returns its index.
pub(crate) fn duplicate_scene(scenes: &mut Vec<Scene>, index: usize) -> Option<usize> {
    let mut copy = scenes.get(index)?.clone();
    copy.name = format!("{} copie", copy.name);
    scenes.insert(index + 1, copy);
    Some(index + 1)
}

/// Removes the scene at `index`; the last one stays. Returns the index to
/// show then.
pub(crate) fn delete_scene(scenes: &mut Vec<Scene>, index: usize) -> Option<usize> {
    if scenes.len() <= 1 || index >= scenes.len() {
        return None;
    }
    scenes.remove(index);
    Some(index.min(scenes.len() - 1))
}

/// Moves the scene at `index` to `to`, past the end counting as the end.
/// Returns where it is now.
pub(crate) fn move_scene(scenes: &mut Vec<Scene>, index: usize, to: usize) -> usize {
    if index >= scenes.len() {
        return index;
    }
    let to = to.min(scenes.len() - 1);
    let scene = scenes.remove(index);
    scenes.insert(to, scene);
    to
}

/// The scene a digit key recalls, if there is one: `1` is the first.
pub(crate) fn scene_of_key(key: Key, count: usize) -> Option<usize> {
    let number = match key {
        Key::Num1 => 1,
        Key::Num2 => 2,
        Key::Num3 => 3,
        Key::Num4 => 4,
        Key::Num5 => 5,
        Key::Num6 => 6,
        Key::Num7 => 7,
        Key::Num8 => 8,
        Key::Num9 => 9,
        _ => return None,
    };
    (number <= KEYED.min(count)).then_some(number - 1)
}

/// What the bar asks for.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Picked {
    /// The scene at this index was clicked.
    pub(crate) recall: Option<usize>,
    /// The scenes changed.
    pub(crate) edited: bool,
    /// Where each scene button was drawn, for the learn mode.
    pub(crate) buttons: Vec<(usize, egui::Rect)>,
    /// A different scene now sits at the current index: what was selected
    /// belongs to the old one.
    pub(crate) fresh: bool,
}

/// The bar. `current` is the scene shown; it follows the clicks.
pub(crate) fn scenes_bar(
    ui: &mut egui::Ui,
    scenes: &mut Vec<Scene>,
    current: &mut usize,
) -> Picked {
    let mut picked = Picked::default();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Scènes").semibold());
        ui.add_space(8.0);
        egui::ScrollArea::horizontal()
            .id_salt("scenes-scroll")
            .max_width((ui.available_width() - 330.0).max(120.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (index, scene) in scenes.iter().enumerate() {
                        let key = if index < KEYED {
                            format!("{} ", index + 1)
                        } else {
                            String::new()
                        };
                        let response = ui
                            .selectable_label(index == *current, format!("{key}{}", scene.name))
                            .on_hover_text("Rappeler la scène");
                        picked.buttons.push((index, response.rect));
                        if response.clicked() {
                            picked.recall = Some(index);
                        }
                    }
                });
            });
        ui.separator();
        use super::icons::{Glyph, icon_button};
        if icon_button(ui, Glyph::Plus, "Nouvelle scène", true).clicked() {
            *current = add_scene(scenes, *current);
            picked.edited = true;
            picked.recall = Some(*current);
            picked.fresh = true;
        }
        if icon_button(ui, Glyph::Duplicate, "Dupliquer la scène", true).clicked()
            && let Some(at) = duplicate_scene(scenes, *current)
        {
            *current = at;
            picked.edited = true;
            picked.recall = Some(at);
            picked.fresh = true;
        }
        if icon_button(ui, Glyph::Minus, "Supprimer la scène", scenes.len() > 1).clicked()
            && let Some(at) = delete_scene(scenes, *current)
        {
            *current = at;
            picked.edited = true;
            picked.recall = Some(at);
            picked.fresh = true;
        }
        if icon_button(
            ui,
            Glyph::Left,
            "Avancer la scène dans la liste",
            *current > 0,
        )
        .clicked()
        {
            *current = move_scene(scenes, *current, *current - 1);
            picked.edited = true;
        }
        if icon_button(
            ui,
            Glyph::Right,
            "Reculer la scène dans la liste",
            *current + 1 < scenes.len(),
        )
        .clicked()
        {
            *current = move_scene(scenes, *current, *current + 1);
            picked.edited = true;
        }
        if let Some(scene) = scenes.get_mut(*current) {
            ui.separator();
            let before = scene.name.clone();
            ui.add(egui::TextEdit::singleline(&mut scene.name).desired_width(110.0));
            ui.label("Fondu");
            ui.add(
                egui::DragValue::new(&mut scene.transition_ms)
                    .range(0..=10_000)
                    .suffix(" ms")
                    .speed(10),
            )
            .on_hover_text("Durée du fondu quand on rappelle cette scène");
            picked.edited |= scene.name != before;
        }
    });
    picked
}

#[cfg(test)]
mod tests {
    use egui::Key;
    use prism_core::Resolution;
    use prism_core::vector::Scene;

    use super::{add_scene, delete_scene, duplicate_scene, move_scene, scene_of_key};

    fn names(scenes: &[Scene]) -> Vec<&str> {
        scenes.iter().map(|s| s.name.as_str()).collect()
    }

    fn three() -> Vec<Scene> {
        ["a", "b", "c"].iter().map(|n| Scene::new(*n)).collect()
    }

    #[test]
    fn a_new_scene_goes_after_the_current_one_with_its_size_and_fade() {
        let mut scenes = three();
        scenes[1].resolution = Resolution {
            width: 640,
            height: 360,
        };
        scenes[1].transition_ms = 1234;
        let at = add_scene(&mut scenes, 1);
        assert_eq!(at, 2);
        assert_eq!(scenes.len(), 4);
        assert_eq!(scenes[2].resolution, scenes[1].resolution);
        assert_eq!(scenes[2].transition_ms, 1234);
        assert!(scenes[2].items().is_empty());
    }

    #[test]
    fn new_scenes_get_names_no_other_scene_has() {
        let mut scenes = vec![Scene::new("Scène 1"), Scene::new("Scène 3")];
        add_scene(&mut scenes, 0);
        assert_eq!(scenes[1].name, "Scène 2");
        add_scene(&mut scenes, 1);
        assert_eq!(scenes[2].name, "Scène 4");
    }

    #[test]
    fn a_duplicate_is_an_independent_copy_right_after_the_original() {
        let mut scenes = three();
        let at = duplicate_scene(&mut scenes, 0).unwrap();
        assert_eq!(at, 1);
        assert_eq!(names(&scenes), ["a", "a copie", "b", "c"]);
        assert!(duplicate_scene(&mut scenes, 9).is_none());
    }

    #[test]
    fn the_last_scene_cannot_be_deleted_and_the_index_stays_inside() {
        let mut scenes = three();
        assert_eq!(delete_scene(&mut scenes, 2), Some(1));
        assert_eq!(names(&scenes), ["a", "b"]);
        assert_eq!(delete_scene(&mut scenes, 0), Some(0));
        assert_eq!(delete_scene(&mut scenes, 0), None);
        assert_eq!(names(&scenes), ["b"]);
    }

    #[test]
    fn moving_a_scene_reorders_and_clamps() {
        let mut scenes = three();
        assert_eq!(move_scene(&mut scenes, 0, 2), 2);
        assert_eq!(names(&scenes), ["b", "c", "a"]);
        assert_eq!(move_scene(&mut scenes, 2, 99), 2);
        assert_eq!(move_scene(&mut scenes, 1, 0), 0);
        assert_eq!(names(&scenes), ["c", "b", "a"]);
        assert_eq!(
            move_scene(&mut scenes, 7, 0),
            7,
            "no such scene: nothing moves"
        );
    }

    #[test]
    fn digit_keys_recall_the_scene_of_that_number_when_it_exists() {
        assert_eq!(scene_of_key(Key::Num1, 3), Some(0));
        assert_eq!(scene_of_key(Key::Num3, 3), Some(2));
        assert_eq!(scene_of_key(Key::Num4, 3), None);
        assert_eq!(scene_of_key(Key::Num9, 12), Some(8));
        assert_eq!(scene_of_key(Key::A, 3), None);
        assert_eq!(scene_of_key(Key::Num0, 3), None);
    }
}
