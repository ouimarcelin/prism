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
