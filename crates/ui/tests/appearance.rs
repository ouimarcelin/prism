//! The fill and outline blocks of the look panel, clicked through the
//! accessibility tree.

#![allow(clippy::unwrap_used)]

use egui::{Event, Key, Modifiers, PointerButton, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use prism_core::vector::Paint;
use prism_engine::EngineStatus;
use prism_ui::{ControlPanel, Document, FrameInfo};

fn pointer(harness: &mut Harness<'_>, x: f32, y: f32, pressed: Option<bool>) {
    harness.event(Event::PointerMoved(pos2(x, y)));
    if let Some(pressed) = pressed {
        harness.event(Event::PointerButton {
            pos: pos2(x, y),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run_steps(1);
}

#[test]
fn the_eye_puts_a_paint_aside_and_brings_it_back_and_minus_removes_it() {
    let status = EngineStatus::default();
    let mut panel = ControlPanel::new(Document::default(), Vec::new());
    let mut themed = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 760.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            panel.ui(ui, &frame);
        });
    harness.run_steps(3);
    // Draw a rectangle: it is selected afterwards.
    harness.event(Event::Key {
        key: Key::M,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(1);
    pointer(&mut harness, 150.0, 150.0, None);
    pointer(&mut harness, 150.0, 150.0, Some(true));
    pointer(&mut harness, 250.0, 220.0, None);
    pointer(&mut harness, 350.0, 300.0, None);
    pointer(&mut harness, 350.0, 300.0, Some(false));
    harness.run_steps(3);

    harness.get_all_by_label("Masquer").next().unwrap().click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Afficher").is_some(),
        "the fill is put aside, its row stays"
    );
    harness.get_by_label("Afficher").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Afficher").is_none());
    harness.get_all_by_label("Retirer").next().unwrap().click();
    harness.run_steps(3);
    drop(harness);
    let scene = &panel.document().scenes()[0];
    let state = scene.items()[0].appearance.active_state();
    assert!(state.fills.is_empty(), "removed");
    assert!(
        state
            .strokes
            .iter()
            .all(|p| matches!(p, Paint::Solid { .. }))
    );
}

#[test]
fn the_effects_block_adds_pauses_and_removes_an_effect() {
    let status = EngineStatus::default();
    let mut panel = ControlPanel::new(Document::default(), Vec::new());
    let mut themed = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 760.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            panel.ui(ui, &frame);
        });
    harness.run_steps(3);
    harness.get_by_label("Ajouter un effet").click();
    harness.run_steps(3);
    let first = prism_fx::CATALOG[0].label;
    harness.get_by_label(first).click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Retirer l'effet").is_some());
    harness
        .get_by_label("Effet actif : cliquer pour le mettre en pause")
        .click();
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("Effet en pause : cliquer pour l'activer")
            .is_some()
    );
    harness.get_by_label("Retirer l'effet").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Retirer l'effet").is_none());
}

#[test]
fn the_states_list_adds_a_state_and_a_click_shows_another() {
    let status = EngineStatus::default();
    let mut panel = ControlPanel::new(Document::default(), Vec::new());
    let mut themed = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 900.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            panel.ui(ui, &frame);
        });
    harness.run_steps(3);
    harness.event(Event::Key {
        key: Key::M,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(1);
    pointer(&mut harness, 150.0, 150.0, None);
    pointer(&mut harness, 150.0, 150.0, Some(true));
    pointer(&mut harness, 250.0, 220.0, None);
    pointer(&mut harness, 350.0, 300.0, None);
    pointer(&mut harness, 350.0, 300.0, Some(false));
    harness.run_steps(3);
    harness
        .get_by_label("Ajouter un état, copie de celui qui s'affiche")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Afficher État 1").click();
    harness.run_steps(3);
    drop(harness);
    let item = &panel.document().scenes()[0].items()[0];
    assert_eq!(item.appearance.states().len(), 2);
    assert_eq!(item.appearance.active(), 0, "the click showed the first");
}

#[test]
fn several_fills_stack_move_and_hide_like_layers() {
    let status = EngineStatus::default();
    let mut panel = ControlPanel::new(Document::default(), Vec::new());
    let mut themed = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 900.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            panel.ui(ui, &frame);
        });
    harness.run_steps(3);
    harness.event(Event::Key {
        key: Key::M,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(1);
    pointer(&mut harness, 150.0, 150.0, None);
    pointer(&mut harness, 150.0, 150.0, Some(true));
    pointer(&mut harness, 250.0, 220.0, None);
    pointer(&mut harness, 350.0, 300.0, None);
    pointer(&mut harness, 350.0, 300.0, Some(false));
    harness.run_steps(3);

    // A gradient goes in front of the colour.
    harness.get_by_label("Ajouter un remplissage").click();
    harness.run_steps(3);
    harness.get_by_label("Dégradé").click();
    harness.run_steps(3);
    // A second outline.
    harness.get_by_label("Ajouter un tracé").click();
    harness.run_steps(3);
    harness.get_by_label("Couleur").click();
    harness.run_steps(3);
    harness.get_by_label("Ajouter un tracé").click();
    harness.run_steps(3);
    harness.get_by_label("Couleur").click();
    harness.run_steps(3);
    // The gradient is sent back behind the colour.
    harness
        .get_all_by_label("Reculer d'un rang")
        .next()
        .unwrap()
        .click();
    harness.run_steps(3);
    // The front paint (now the colour) is switched off.
    harness.get_all_by_label("Masquer").next().unwrap().click();
    harness.run_steps(3);
    drop(harness);
    let state = panel.document().scenes()[0].items()[0]
        .appearance
        .active_state();
    assert_eq!(state.fills.len(), 2);
    assert!(state.strokes.len() >= 2, "outlines stack too");
    assert!(matches!(state.fills[0], Paint::Gradient(_)), "at the back");
    assert!(matches!(state.fills[1], Paint::Solid { .. }));
    assert!(state.is_hidden(prism_core::vector::Stack::Fills, 1));
    assert!(
        matches!(state.fill(), Some(Paint::Gradient(_))),
        "the front paint drawn is the gradient"
    );
}

#[test]
fn a_generator_is_picked_from_a_window_of_all_of_them() {
    let status = EngineStatus::default();
    let mut panel = ControlPanel::new(Document::default(), Vec::new());
    let mut themed = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            panel.ui(ui, &frame);
        });
    harness.run_steps(3);
    harness.event(Event::Key {
        key: Key::M,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(1);
    pointer(&mut harness, 150.0, 150.0, None);
    pointer(&mut harness, 150.0, 150.0, Some(true));
    pointer(&mut harness, 250.0, 220.0, None);
    pointer(&mut harness, 350.0, 300.0, None);
    pointer(&mut harness, 350.0, 300.0, Some(false));
    harness.run_steps(3);

    harness.get_by_label("Ajouter un remplissage").click();
    harness.run_steps(3);
    harness.get_by_label("Générateur").click();
    harness.run_steps(3);
    harness
        .get_all_by_label_contains("Générateur : ")
        .next()
        .unwrap()
        .click();
    harness.run_steps(4);
    // Every generator of the catalog is on offer.
    for info in prism_fx::GENERATORS.iter().take(6) {
        assert!(
            harness.get_all_by_label(info.label).next().is_some(),
            "{} is shown",
            info.label
        );
    }
    harness.get_by_label("Lignes").click();
    harness.run_steps(3);
    drop(harness);
    let state = panel.document().scenes()[0].items()[0]
        .appearance
        .active_state();
    let Some(Paint::Source {
        source: prism_core::MediaSource::Generator { generator },
    }) = state.fills.last()
    else {
        panic!("a generator fill in front");
    };
    assert_eq!(generator.kind, "lines");
}

#[test]
fn the_eye_of_a_scene_stacks_it_and_a_click_on_it_swaps_places_in_the_stack() {
    use prism_engine::Command;
    use prism_ui::Action;
    let status = EngineStatus::default();
    let mut document = Document::default();
    document.set_scenes(vec![
        prism_core::vector::Scene::new("Un"),
        prism_core::vector::Scene::new("Deux"),
    ]);
    let mut panel = ControlPanel::new(document, Vec::new());
    let mut themed = false;
    let mut actions: Vec<Action> = Vec::new();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            actions.extend(panel.ui(ui, &frame));
        });
    harness.run_steps(3);
    harness
        .get_by_label("Afficher cette scène avec la scène modifiée : Deux")
        .click();
    harness.run_steps(3);
    // A click on the scene of the stack edits it; the stack stays whole.
    harness.get_by_label("Deux").click();
    harness.run_steps(3);
    drop(harness);
    let also: Vec<Vec<usize>> = actions
        .iter()
        .filter_map(|a| match a {
            Action::Engine(Command::ShowAlso(indices)) => Some(indices.clone()),
            _ => None,
        })
        .collect();
    assert!(
        also.contains(&vec![1]),
        "the eye stacks the second: {also:?}"
    );
    assert_eq!(
        also.last(),
        Some(&vec![0]),
        "now the first is the extra one"
    );
    let shown: Vec<Option<usize>> = actions
        .iter()
        .filter_map(|a| match a {
            Action::Engine(Command::ShowScene(index)) => Some(*index),
            _ => None,
        })
        .collect();
    assert_eq!(shown.last(), Some(&Some(1)));
}

#[test]
fn the_blend_list_of_a_scene_stays_open_and_applies_the_mode_under_the_pointer() {
    let status = EngineStatus::default();
    let mut document = Document::default();
    document.set_scenes(vec![prism_core::vector::Scene::new("Fond")]);
    let mut panel = ControlPanel::new(document, Vec::new());
    let mut themed = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            panel.ui(ui, &frame);
        });
    harness.run_steps(3);
    harness
        .get_by_label_contains("Réglages du calque de la scène")
        .click();
    harness.run_steps(4);
    harness
        .get_all_by_label_contains("Normal")
        .next()
        .unwrap()
        .click();
    harness.run_steps(4);
    // Pointing at a mode applies it, without a click.
    harness.get_by_label("Produit").hover();
    harness.run_steps(4);
    let open = harness.query_by_label("Écrêtage").is_some();
    // The title keeps the mode in place; the preview shows in the views.
    let title_kept = harness.get_all_by_label_contains("Normal").next().is_some();
    drop(harness);
    assert!(title_kept, "the title does not follow the pointer");
    assert!(open, "the menu stays open while the list is shown");
    assert_eq!(
        panel.document().scenes()[0].layer.blend_mode,
        prism_core::BlendMode::Multiply
    );
}

#[test]
fn changing_the_layer_settings_of_a_scene_keeps_the_scenes_stacked_with_it() {
    use prism_engine::Command;
    use prism_ui::Action;
    let status = EngineStatus::default();
    let mut document = Document::default();
    document.set_scenes(vec![
        prism_core::vector::Scene::new("Un"),
        prism_core::vector::Scene::new("Deux"),
    ]);
    let mut panel = ControlPanel::new(document, Vec::new());
    let mut themed = false;
    let mut actions: Vec<Action> = Vec::new();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            actions.extend(panel.ui(ui, &frame));
        });
    harness.run_steps(3);
    harness
        .get_by_label("Afficher cette scène avec la scène modifiée : Deux")
        .click();
    harness.run_steps(3);
    harness
        .get_by_label_contains("Réglages du calque de la scène")
        .click();
    harness.run_steps(4);
    harness
        .get_all_by_label_contains("Normal")
        .next()
        .unwrap()
        .click();
    harness.run_steps(4);
    harness.get_by_label("Produit").click();
    harness.run_steps(4);
    drop(harness);
    let also: Vec<Vec<usize>> = actions
        .iter()
        .filter_map(|a| match a {
            Action::Engine(Command::ShowAlso(indices)) => Some(indices.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(also.last(), Some(&vec![1]), "the stack stays: {also:?}");
    assert_eq!(
        panel.document().scenes()[0].layer.blend_mode,
        prism_core::BlendMode::Multiply
    );
}

#[test]
fn random_on_the_opacity_of_a_selection_gives_each_item_its_own_value() {
    use prism_core::vector::{Anchor, Pos, Scene};
    let status = EngineStatus::default();
    let mut scene = Scene::new("Un");
    for k in 0..4 {
        let x = 10.0 + 60.0 * k as f32;
        let corners = [(x, 10.0), (x + 40.0, 10.0), (x + 40.0, 50.0), (x, 50.0)]
            .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
            .to_vec();
        scene.add_shape(None, "s", corners, true).unwrap();
    }
    let mut document = Document::default();
    document.set_scenes(vec![scene]);
    let mut panel = ControlPanel::new(document, Vec::new());
    let mut themed = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            panel.ui(ui, &frame);
        });
    harness.run_steps(3);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(4);
    harness
        .get_all_by_role(egui::accesskit::Role::Slider)
        .next()
        .unwrap()
        .click_secondary();
    harness.run_steps(4);
    harness
        .render()
        .unwrap()
        .save("/private/tmp/claude-501/s/792086774293/scratchpad/rand.png")
        .unwrap();
    harness.get_by_label("Aléatoire").click();
    harness.run_steps(4);
    drop(harness);
    let opacities: Vec<f32> = panel.document().scenes()[0]
        .items()
        .iter()
        .map(|item| item.opacity.get())
        .collect();
    assert_eq!(opacities.len(), 4);
    let first = opacities[0];
    assert!(
        opacities.iter().any(|o| (o - first).abs() > 1e-3),
        "each item has its own opacity: {opacities:?}"
    );
}

#[test]
fn random_on_a_macro_knob_sets_a_value_without_the_drag_of_the_right_button() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::By;
    let status = EngineStatus::default();
    let mut document = Document::default();
    document.set_scenes(vec![prism_core::vector::Scene::new("Un")]);
    let mut panel = ControlPanel::new(document, Vec::new());
    let mut themed = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            panel.ui(ui, &frame);
        });
    harness.run_steps(3);
    let knob = harness
        .query_all(By::new().role(Role::Slider).label("2"))
        .next()
        .expect("the knob of the second macro");
    knob.click_secondary();
    harness.run_steps(4);
    harness.get_by_label("Aléatoire").click();
    harness.run_steps(4);
    drop(harness);
    let macros = panel.document().scenes()[0].macros;
    assert_eq!(macros[0].get(), 0.0, "the others are untouched");
    assert!(macros[1].get() > 0.0, "the knob got a value: {macros:?}");
}

#[test]
fn random_on_a_generator_setting_of_a_selection_gives_each_shape_its_own_value() {
    use prism_core::vector::{Anchor, Appearance, Paint, Pos, Scene};
    use prism_core::{Effect, MediaSource};
    let status = EngineStatus::default();
    let mut scene = Scene::new("Un");
    for k in 0..4 {
        let x = 10.0 + 60.0 * k as f32;
        let corners = [(x, 10.0), (x + 40.0, 10.0), (x + 40.0, 50.0), (x, 50.0)]
            .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
            .to_vec();
        let id = scene.add_shape(None, "s", corners, true).unwrap();
        let fill = Paint::Source {
            source: MediaSource::Generator {
                generator: Effect::new("fractal_noise"),
            },
        };
        scene.find_mut(id).unwrap().appearance = Appearance::new(Some(fill), None);
    }
    let mut document = Document::default();
    document.set_scenes(vec![scene]);
    let mut panel = ControlPanel::new(document, Vec::new());
    let mut themed = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1300.0, 1400.0))
        .build_ui(|ui| {
            if !themed {
                prism_ui::apply_theme(ui.ctx());
                themed = true;
                return;
            }
            let frame = FrameInfo {
                status: &status,
                preview: None,
                screens: &[],
                output_screens: &[],
                audio: Default::default(),
                midi: Default::default(),
            };
            panel.ui(ui, &frame);
        });
    harness.run_steps(3);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run_steps(4);
    // The first slider is the opacity of the layers panel; the next ones
    // are the settings of the generator.
    harness
        .get_all_by_role(egui::accesskit::Role::Slider)
        .nth(1)
        .expect("a generator setting")
        .click_secondary();
    harness.run_steps(4);
    harness.get_by_label("Aléatoire").click();
    harness.run_steps(4);
    drop(harness);
    let values: Vec<Vec<(String, f32)>> = panel.document().scenes()[0]
        .items()
        .iter()
        .map(|item| match item.appearance.active_state().fill() {
            Some(Paint::Source {
                source: MediaSource::Generator { generator },
            }) => {
                let mut params: Vec<_> = generator
                    .params
                    .iter()
                    .map(|(k, v)| (k.clone(), *v))
                    .collect();
                params.sort_by(|a, b| a.0.cmp(&b.0));
                params
            }
            _ => panic!("a generator"),
        })
        .collect();
    assert!(values.iter().all(|p| p.len() == 1), "{values:?}");
    let first = values[0][0].1;
    assert!(
        values.iter().any(|p| (p[0].1 - first).abs() > 1e-4),
        "each shape has its own value: {values:?}"
    );
}
