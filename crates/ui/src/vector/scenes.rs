//! The scene bar: the drawings of the project, one button each. Recalling
//! one shows it (the engine fades it in over the one before) and edits it.

use egui::{
    Align, Align2, Color32, FontFamily, FontId, Key, Layout, Rect, Sense, Stroke, pos2, vec2,
};
use prism_core::vector::Scene;

use super::icons::{Glyph, icon_button};
use crate::theme;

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
    /// The eye of the scene at this index was clicked: it is shown with the
    /// scene being edited, or not any more.
    pub(crate) toggle: Option<usize>,
}

/// Height of a scene chip, in points.
const CHIP_HEIGHT: f32 = 28.0;

/// The scene being renamed: its index and the text so far.
type Renaming = (usize, String);

/// How a chip stands among the scenes shown together.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// The scene being edited: always shown.
    Edited,
    /// Shown with it.
    Stacked,
    /// Not shown.
    Off,
}

/// What a chip answered.
struct ChipOutcome {
    response: egui::Response,
    /// The new name, when the name was being edited and the edit ended.
    renamed: Option<String>,
    /// The eye was clicked.
    eye: bool,
}

/// One scene as a chip: its key, its name, and an eye that shows it with
/// the scene being edited.
fn chip(
    ui: &mut egui::Ui,
    index: usize,
    name: &str,
    standing: Standing,
    renaming: &mut Option<Renaming>,
) -> ChipOutcome {
    let active = standing == Standing::Edited;
    let palette = theme::palette(ui);
    let key = (index < KEYED).then(|| (index + 1).to_string());
    let text_color = if active { Color32::WHITE } else { palette.text };
    let font = FontId::new(theme::SIZE_BODY + 1.0, FontFamily::Proportional);
    let editing = renaming.as_ref().is_some_and(|(at, _)| *at == index);
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font.clone(), text_color);
    let badge = if key.is_some() { 22.0 } else { 0.0 };
    let name_width = if editing { 110.0 } else { galley.size().x };
    let eye_width = if active { 0.0 } else { 20.0 };
    let width = 8.0 + badge + name_width + 12.0 + eye_width;
    let (rect, response) = ui.allocate_exact_size(vec2(width, CHIP_HEIGHT), Sense::click());
    let fill = if active {
        palette.brand
    } else if response.hovered() {
        palette.bg_tertiary
    } else {
        palette.bg_secondary
    };
    ui.painter().rect_filled(rect, theme::RADIUS, fill);
    if standing == Standing::Stacked {
        ui.painter().rect_stroke(
            rect,
            theme::RADIUS,
            Stroke::new(1.5, palette.brand_text),
            egui::StrokeKind::Inside,
        );
    }
    let mut eye = false;
    if !active {
        let eye_rect = Rect::from_center_size(
            pos2(rect.right() - 14.0, rect.center().y),
            vec2(20.0, CHIP_HEIGHT - 4.0),
        );
        let eye_response = ui.interact(
            eye_rect,
            ui.make_persistent_id(("scene-eye", index)),
            Sense::click(),
        );
        let on = standing == Standing::Stacked;
        let tip = if on {
            "Retirer cette scène de l'affichage"
        } else {
            "Afficher cette scène avec la scène modifiée"
        };
        eye_response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{tip} : {name}"))
        });
        super::icons::draw_glyph(
            ui.painter(),
            Rect::from_center_size(eye_rect.center(), vec2(14.0, 14.0)),
            if on { Glyph::Eye } else { Glyph::EyeOff },
            if on {
                palette.brand_text
            } else if eye_response.hovered() {
                palette.text
            } else {
                palette.text_tertiary
            },
            1.0,
        );
        eye = eye_response.clicked();
        eye_response.on_hover_text(tip);
    }
    let mut renamed = None;
    if let Some(key) = key {
        let badge_rect = Rect::from_center_size(
            pos2(rect.left() + 8.0 + 8.0, rect.center().y),
            vec2(16.0, 16.0),
        );
        ui.painter().rect_filled(
            badge_rect,
            3.0,
            if active {
                Color32::from_white_alpha(46)
            } else {
                palette.bg_strong
            },
        );
        ui.painter().text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            key,
            FontId::new(theme::SIZE_BODY - 1.0, FontFamily::Proportional),
            if active {
                Color32::WHITE
            } else {
                palette.text_secondary
            },
        );
    }
    let name_left = rect.left() + 8.0 + badge;
    if editing {
        if let Some((_, text)) = renaming.as_mut() {
            let edit = ui.put(
                Rect::from_min_size(
                    pos2(name_left - 4.0, rect.top() + 2.0),
                    vec2(name_width + 8.0, CHIP_HEIGHT - 4.0),
                ),
                egui::TextEdit::singleline(text),
            );
            edit.request_focus();
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if enter || escape || edit.lost_focus() {
                let done = renaming.take();
                if let (Some((_, text)), false) = (done, escape)
                    && !text.trim().is_empty()
                {
                    renamed = Some(text);
                }
            }
        }
    } else {
        ui.painter().galley(
            pos2(name_left, rect.center().y - galley.size().y / 2.0),
            galley,
            text_color,
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            theme::RADIUS,
            Stroke::new(1.5, palette.brand_text),
            egui::StrokeKind::Outside,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            true,
            active,
            name.to_owned(),
        )
    });
    ChipOutcome {
        response,
        renamed,
        eye,
    }
}

/// The button of the layer settings of `scene` and its menu: opacity, blend
/// mode, clipping and place. Returns whether something changed.
fn layer_button(ui: &mut egui::Ui, scene: &mut Scene) -> bool {
    let before = scene.layer;
    let button = icon_button(
        ui,
        Glyph::Sliders,
        "Réglages du calque de la scène : opacité, fusion, écrêtage, position",
        true,
    );
    egui::Popup::menu(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(250.0)
        .show(|ui| {
            ui.label(egui::RichText::new("Calque de la scène").family(theme::semibold()));
            ui.label(
                egui::RichText::new(
                    "Les scènes affichées ensemble s'empilent dans l'ordre de la barre, la première au fond.",
                )
                .color(theme::palette(ui).text_tertiary),
            );
            ui.add_space(theme::SPACE_2);
            let layer = &mut scene.layer;
            ui.horizontal(|ui| {
                super::section::property_label(ui, "Opacité");
                let mut percent = layer.opacity.get() * 100.0;
                if ui
                    .add(
                        egui::DragValue::new(&mut percent)
                            .range(0.0..=100.0)
                            .speed(0.5)
                            .max_decimals(0)
                            .suffix(" %"),
                    )
                    .changed()
                {
                    layer.opacity = prism_core::Unit::new(percent / 100.0);
                }
            });
            ui.horizontal(|ui| {
                super::section::property_label(ui, "Fusion");
                egui::ComboBox::from_id_salt("scene-blend")
                    .selected_text(crate::labels::blend(layer.blend_mode))
                    .show_ui(ui, |ui| {
                        for mode in prism_core::BlendMode::ALL {
                            ui.selectable_value(
                                &mut layer.blend_mode,
                                mode,
                                crate::labels::blend(mode),
                            );
                        }
                    });
            });
            ui.horizontal(|ui| {
                super::section::property_label(ui, "Écrêtage");
                crate::scene_settings::toggle(ui, "Sur la scène du dessous", &mut layer.clip)
                    .on_hover_text(
                        "La scène ne se montre que là où la scène sous elle a un dessin",
                    );
            });
            ui.horizontal(|ui| {
                super::section::property_label(ui, "Position");
                ui.add(egui::DragValue::new(&mut layer.x).speed(1.0).prefix("x "));
                ui.add(egui::DragValue::new(&mut layer.y).speed(1.0).prefix("y "));
            })
            .response
            .on_hover_text(
                "Des scènes à des positions différentes se placent côte à côte sur une même image",
            );
            if ui.button("Remettre à zéro").clicked() {
                *layer = prism_core::vector::LayerSettings::default();
            }
        });
    scene.layer != before
}

/// The bar. `current` is the scene shown; it follows the clicks. The
/// scenes are chips with their key; a double click renames one. At the
/// right: the fade of the scene shown, its place in the list, and the
/// actions on it.
pub(crate) fn scenes_bar(
    ui: &mut egui::Ui,
    scenes: &mut Vec<Scene>,
    current: &mut usize,
    stacked: &[usize],
) -> Picked {
    let mut picked = Picked::default();
    let rename_id = ui.make_persistent_id("scene-rename");
    let mut renaming: Option<Renaming> = ui.data_mut(|d| d.get_temp(rename_id));
    let names: Vec<String> = scenes.iter().map(|s| s.name.clone()).collect();
    let mut renamed: Option<(usize, String)> = None;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        // The right side first: what is left is for the chips.
        ui.spacing_mut().item_spacing.x = 2.0;
        if icon_button(ui, Glyph::Minus, "Supprimer la scène", scenes.len() > 1).clicked()
            && let Some(at) = delete_scene(scenes, *current)
        {
            *current = at;
            picked.edited = true;
            picked.recall = Some(at);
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
        if icon_button(ui, Glyph::Plus, "Nouvelle scène", true).clicked() {
            *current = add_scene(scenes, *current);
            picked.edited = true;
            picked.recall = Some(*current);
            picked.fresh = true;
        }
        ui.add_space(theme::SPACE_2);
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
        ui.add_space(theme::SPACE_2);
        if let Some(scene) = scenes.get_mut(*current) {
            ui.spacing_mut().item_spacing.x = theme::SPACE_1;
            if layer_button(ui, scene) {
                picked.edited = true;
            }
            ui.add_space(theme::SPACE_1);
            ui.add(
                egui::DragValue::new(&mut scene.transition_ms)
                    .range(0..=10_000)
                    .suffix(" ms")
                    .speed(10),
            )
            .on_hover_text("Durée du fondu quand on rappelle cette scène");
            ui.label(egui::RichText::new("Fondu").color(theme::palette(ui).text_secondary));
        }
        ui.separator();
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_1;
            egui::ScrollArea::horizontal()
                .id_salt("scenes-scroll")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (index, name) in names.iter().enumerate() {
                            let standing = if index == *current {
                                Standing::Edited
                            } else if stacked.contains(&index) {
                                Standing::Stacked
                            } else {
                                Standing::Off
                            };
                            let ChipOutcome {
                                response,
                                renamed: new_name,
                                eye,
                            } = chip(ui, index, name, standing, &mut renaming);
                            if eye {
                                picked.toggle = Some(index);
                            }
                            let response = response.on_hover_text(match index < KEYED {
                                true => format!(
                                    "Rappeler la scène (touche {}) · Maj + clic : l'afficher avec la scène modifiée · double-clic : renommer",
                                    index + 1
                                ),
                                false => "Rappeler la scène · double-clic : renommer".to_owned(),
                            });
                            picked.buttons.push((index, response.rect));
                            if response.double_clicked() {
                                renaming = Some((index, name.clone()));
                                picked.recall = Some(index);
                            } else if response.clicked() {
                                // Shift or Command: shown with the scene
                                // being edited, like the eye.
                                if ui.input(|i| i.modifiers.shift || i.modifiers.command) {
                                    picked.toggle = Some(index);
                                } else {
                                    picked.recall = Some(index);
                                }
                            }
                            if let Some(new_name) = new_name {
                                renamed = Some((index, new_name));
                            }
                        }
                    });
                });
        });
    });
    if let Some((index, name)) = renamed
        && let Some(scene) = scenes.get_mut(index)
        && scene.name != name
    {
        scene.name = name;
        picked.edited = true;
    }
    ui.data_mut(|d| {
        match renaming {
            Some(state) => {
                d.insert_temp(rename_id, state);
            }
            None => {
                d.remove_temp::<Renaming>(rename_id);
            }
        };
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
