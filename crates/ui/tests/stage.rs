//! The screens bar of the stage editor, clicked through the accessibility tree.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use prism_core::Composition;
use prism_ui::{ControlPanel, Document, StageFrame};

#[test]
fn a_screen_chip_selects_it_and_the_mirror_chip_flips_that_screen() {
    let mut comp = Composition::default();
    comp.stage
        .add_screen("Gauche".to_owned(), 1920, 1080)
        .unwrap();
    comp.stage
        .add_screen("Droite".to_owned(), 1920, 1080)
        .unwrap();
    let mut panel = ControlPanel::new(Document::new(comp), Vec::new());
    let mut themed = false;
    let mut harness = Harness::new_ui(|ui| {
        if !themed {
            prism_ui::apply_theme(ui.ctx());
            themed = true;
            return;
        }
        let frame = StageFrame {
            composition: None,
            screens: &[],
            simulation: None,
            dmx: (None, 0),
            displays: &[],
        };
        panel.stage_ui(ui, &frame);
    });
    harness.run_steps(3);
    harness.get_all_by_label("Droite").next().unwrap().click();
    harness.run_steps(2);
    harness.get_all_by_label("Miroir H").next().unwrap().click();
    harness.run_steps(2);
    drop(harness);
    let screens = panel.document().composition().stage.screens();
    assert!(!screens[0].flip.horizontal, "the first screen is untouched");
    assert!(screens[1].flip.horizontal, "the selected one is flipped");
}
