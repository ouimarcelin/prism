//! Menus of the menu bar, clicked through the accessibility tree.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use prism_core::Composition;
use prism_engine::EngineStatus;
use prism_ui::{AudioStatus, ControlPanel, Document, FrameInfo, MidiStatus};

#[test]
fn settings_menus_stay_open_on_options() {
    let status = EngineStatus::default();
    let mut panel = ControlPanel::new(Document::new(Composition::default()), Vec::new());
    let mut themed = false;
    let mut harness = Harness::new_ui(|ui| {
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
            audio: AudioStatus::default(),
            midi: MidiStatus::default(),
        };
        panel.ui(ui, &frame);
    });
    harness.run_steps(2);

    harness.get_by_label("Contrôle").click();
    harness.run_steps(2);
    harness.get_by_label("Art-Net").click();
    harness.run_steps(2);
    assert!(
        harness.query_by_label("Correspondances…").is_some(),
        "the menu is still open"
    );

    harness.get_by_label("Correspondances…").click();
    harness.run_steps(2);
    assert!(
        harness.query_by_label("Art-Net").is_none(),
        "an action closes the menu"
    );
}

fn panel_harness<'a>(status: &'a EngineStatus, panel: &'a mut ControlPanel) -> Harness<'a> {
    let mut themed = false;
    let mut harness = Harness::new_ui(move |ui| {
        if !themed {
            prism_ui::apply_theme(ui.ctx());
            themed = true;
            return;
        }
        let frame = FrameInfo {
            status,
            preview: None,
            screens: &[],
            output_screens: &[],
            audio: AudioStatus::default(),
            midi: MidiStatus::default(),
        };
        panel.ui(ui, &frame);
    });
    harness.run_steps(2);
    harness
}

#[test]
fn the_shortcut_window_is_grouped_and_lists_paste() {
    let status = EngineStatus::default();
    let mut panel = ControlPanel::new(Document::new(Composition::default()), Vec::new());
    let mut harness = panel_harness(&status, &mut panel);
    harness.get_by_label("Aide").click();
    harness.run_steps(2);
    harness.get_by_label("Raccourcis clavier").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Outils").is_some());
    assert!(harness.query_by_label("Projet").is_some());
    assert!(
        harness
            .query_by_label_contains("Coller : éléments copiés")
            .is_some()
    );
}

#[test]
fn the_mappings_window_clears_every_mapping_at_once() {
    let status = EngineStatus::default();
    let mut composition = Composition::default();
    composition.mappings.push(prism_core::Mapping {
        source: prism_core::ControlSource::MidiNote {
            channel: 0,
            note: 36,
        },
        target: prism_core::ControlTarget::Tap,
    });
    let mut panel = ControlPanel::new(Document::new(composition), Vec::new());
    {
        let mut harness = panel_harness(&status, &mut panel);
        harness.get_by_label("Contrôle").click();
        harness.run_steps(2);
        harness.get_by_label("Correspondances…").click();
        harness.run_steps(3);
        assert!(harness.query_by_label("1 correspondance").is_some());
        harness.get_by_label("Tout retirer").click();
        harness.run_steps(3);
    }
    assert!(panel.document().composition().mappings.is_empty());
}
