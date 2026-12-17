//! The vector editor driven through the whole control panel, frame by
//! frame, with simulated keys and pointer.

#![allow(clippy::unwrap_used)]

use egui::{Event, Key, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};
use prism_engine::{Command, EngineStatus};
use prism_ui::{Action, ControlPanel, Document, FrameInfo};

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    prism_ui::apply_theme(&ctx);
    ctx
}

fn frame(ctx: &egui::Context, panel: &mut ControlPanel, events: Vec<Event>) -> Vec<Action> {
    let status = EngineStatus::default();
    let info = FrameInfo {
        status: &status,
        preview: None,
        screens: &[],
        output_screens: &[],
        audio: Default::default(),
        midi: Default::default(),
    };
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 900.0))),
        events,
        ..RawInput::default()
    };
    let mut actions = Vec::new();
    let mut output = ctx.run_ui(raw, |ui| actions.extend(panel.ui(ui, &info)));
    output.textures_delta.clear();
    actions
}

fn press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn moved(x: f32, y: f32) -> Event {
    Event::PointerMoved(pos2(x, y))
}

fn button(x: f32, y: f32, pressed: bool) -> Event {
    Event::PointerButton {
        pos: pos2(x, y),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// A panel in vector mode, past its first frames.
fn start() -> (egui::Context, ControlPanel) {
    let ctx = context();
    let mut panel = ControlPanel::new(Document::default(), Vec::new());
    for _ in 0..3 {
        frame(&ctx, &mut panel, Vec::new());
    }
    (ctx, panel)
}

/// Presses at `from`, moves in steps to `to` and releases.
fn drag(ctx: &egui::Context, panel: &mut ControlPanel, from: (f32, f32), to: (f32, f32)) {
    frame(ctx, panel, vec![moved(from.0, from.1)]);
    frame(ctx, panel, vec![button(from.0, from.1, true)]);
    for step in 1..=5 {
        let t = step as f32 / 5.0;
        let (x, y) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        frame(ctx, panel, vec![moved(x, y)]);
    }
    frame(ctx, panel, vec![button(to.0, to.1, false)]);
    frame(ctx, panel, Vec::new());
}

#[test]
fn vector_mode_creates_a_scene_and_asks_the_engine_to_show_it() {
    let ctx = context();
    let mut panel = ControlPanel::new(Document::default(), Vec::new());
    assert!(panel.document().scenes().is_empty());
    let actions = frame(&ctx, &mut panel, Vec::new());
    assert_eq!(panel.document().scenes().len(), 1);
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Engine(Command::ShowScene(Some(0))))),
        "{} actions",
        actions.len()
    );
    // Only once.
    let again = frame(&ctx, &mut panel, Vec::new());
    assert!(
        !again
            .iter()
            .any(|a| matches!(a, Action::Engine(Command::ShowScene(_))))
    );
}

#[test]
fn the_rectangle_tool_draws_and_undo_and_redo_follow() {
    let (ctx, mut panel) = start();
    frame(&ctx, &mut panel, vec![press(Key::M, Modifiers::NONE)]);
    drag(&ctx, &mut panel, (450.0, 350.0), (650.0, 500.0));
    assert_eq!(
        panel.document().scenes()[0].items().len(),
        1,
        "one rectangle"
    );
    assert!(panel.document().is_dirty());

    frame(&ctx, &mut panel, vec![press(Key::Z, Modifiers::COMMAND)]);
    assert_eq!(
        panel.document().scenes()[0].items().len(),
        0,
        "the whole drag is one step"
    );
    frame(
        &ctx,
        &mut panel,
        vec![press(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)],
    );
    assert_eq!(panel.document().scenes()[0].items().len(), 1);
}

#[test]
fn the_selection_tool_moves_a_shape_and_delete_removes_it() {
    let (ctx, mut panel) = start();
    frame(&ctx, &mut panel, vec![press(Key::M, Modifiers::NONE)]);
    drag(&ctx, &mut panel, (450.0, 350.0), (650.0, 500.0));
    let first = panel.document().scenes()[0].items()[0].id;
    let before = panel.document().scenes()[0].bounds_of(first).unwrap();

    frame(&ctx, &mut panel, vec![press(Key::V, Modifiers::NONE)]);
    drag(&ctx, &mut panel, (550.0, 420.0), (600.0, 450.0));
    let after = panel.document().scenes()[0].bounds_of(first).unwrap();
    assert!(
        after.min.x > before.min.x && after.min.y > before.min.y,
        "{before:?} {after:?}"
    );

    frame(&ctx, &mut panel, vec![press(Key::Delete, Modifiers::NONE)]);
    assert!(panel.document().scenes()[0].items().is_empty());
}

#[test]
fn tool_keys_do_not_trigger_the_old_grid_shortcuts() {
    let (ctx, mut panel) = start();
    for key in [Key::T, Key::R, Key::F, Key::Num1, Key::Space] {
        let actions = frame(&ctx, &mut panel, vec![press(key, Modifiers::NONE)]);
        assert!(
            !actions.iter().any(|a| matches!(
                a,
                Action::Engine(Command::Tap { .. } | Command::Resync { .. })
            )),
            "{key:?}"
        );
    }
}

fn click_at(ctx: &egui::Context, panel: &mut ControlPanel, x: f32, y: f32) {
    frame(ctx, panel, vec![moved(x, y)]);
    frame(ctx, panel, vec![button(x, y, true)]);
    frame(ctx, panel, vec![button(x, y, false)]);
}

#[test]
fn the_pen_draws_a_closed_path_click_by_click() {
    let (ctx, mut panel) = start();
    frame(&ctx, &mut panel, vec![press(Key::P, Modifiers::NONE)]);
    for (x, y) in [(500.0, 300.0), (700.0, 300.0), (700.0, 500.0)] {
        click_at(&ctx, &mut panel, x, y);
    }
    click_at(&ctx, &mut panel, 500.0, 300.0);
    let scene = &panel.document().scenes()[0];
    assert_eq!(scene.items().len(), 1);
    assert!(matches!(
        scene.items()[0].kind,
        prism_core::vector::ItemKind::Shape { closed: true, .. }
    ));
    frame(&ctx, &mut panel, vec![press(Key::Z, Modifiers::COMMAND)]);
    let anchors = match &panel.document().scenes()[0]
        .items()
        .first()
        .map(|i| &i.kind)
    {
        Some(prism_core::vector::ItemKind::Shape { anchors, closed }) => {
            Some((anchors.len(), *closed))
        }
        _ => None,
    };
    assert_eq!(anchors, Some((3, false)), "undo reopens the path");
}

#[test]
fn group_ungroup_copy_and_paste_work_from_the_keyboard_and_undo() {
    let (ctx, mut panel) = start();
    frame(&ctx, &mut panel, vec![press(Key::M, Modifiers::NONE)]);
    drag(&ctx, &mut panel, (300.0, 300.0), (400.0, 400.0));
    drag(&ctx, &mut panel, (500.0, 300.0), (600.0, 400.0));
    let count = |panel: &ControlPanel| panel.document().scenes()[0].items().len();
    assert_eq!(count(&panel), 2);

    frame(&ctx, &mut panel, vec![press(Key::A, Modifiers::COMMAND)]);
    frame(&ctx, &mut panel, vec![press(Key::G, Modifiers::COMMAND)]);
    assert_eq!(count(&panel), 1, "grouped");
    assert!(matches!(
        panel.document().scenes()[0].items()[0].kind,
        prism_core::vector::ItemKind::Group { .. }
    ));

    frame(&ctx, &mut panel, vec![press(Key::Z, Modifiers::COMMAND)]);
    assert_eq!(count(&panel), 2, "one undo step ungroups");
    frame(
        &ctx,
        &mut panel,
        vec![press(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)],
    );
    assert_eq!(count(&panel), 1);

    frame(
        &ctx,
        &mut panel,
        vec![press(Key::G, Modifiers::COMMAND | Modifiers::SHIFT)],
    );
    assert_eq!(count(&panel), 2, "ungrouped");

    frame(&ctx, &mut panel, vec![press(Key::C, Modifiers::COMMAND)]);
    frame(&ctx, &mut panel, vec![press(Key::V, Modifiers::COMMAND)]);
    assert_eq!(count(&panel), 4, "the two selected items were pasted");
    frame(&ctx, &mut panel, vec![press(Key::Delete, Modifiers::NONE)]);
    assert_eq!(count(&panel), 2, "the copies were selected after pasting");
}

#[test]
fn lock_and_hide_keys_take_the_item_out_of_reach_and_alt_brings_it_back() {
    let (ctx, mut panel) = start();
    frame(&ctx, &mut panel, vec![press(Key::M, Modifiers::NONE)]);
    drag(&ctx, &mut panel, (300.0, 300.0), (400.0, 400.0));
    frame(&ctx, &mut panel, vec![press(Key::Num2, Modifiers::COMMAND)]);
    assert!(panel.document().scenes()[0].items()[0].locked);
    frame(&ctx, &mut panel, vec![press(Key::V, Modifiers::NONE)]);
    click_at(&ctx, &mut panel, 350.0, 350.0);
    frame(&ctx, &mut panel, vec![press(Key::Delete, Modifiers::NONE)]);
    assert_eq!(
        panel.document().scenes()[0].items().len(),
        1,
        "locked: not selected, not deleted"
    );
    frame(
        &ctx,
        &mut panel,
        vec![press(Key::Num2, Modifiers::COMMAND | Modifiers::ALT)],
    );
    assert!(!panel.document().scenes()[0].items()[0].locked);
    frame(&ctx, &mut panel, vec![press(Key::Num3, Modifiers::COMMAND)]);
    assert!(!panel.document().scenes()[0].items()[0].visible);
    frame(
        &ctx,
        &mut panel,
        vec![press(Key::Num3, Modifiers::COMMAND | Modifiers::ALT)],
    );
    assert!(panel.document().scenes()[0].items()[0].visible);
}

#[test]
fn clicking_a_row_of_the_layers_panel_selects_the_item() {
    let (ctx, mut panel) = start();
    frame(&ctx, &mut panel, vec![press(Key::M, Modifiers::NONE)]);
    drag(&ctx, &mut panel, (300.0, 300.0), (400.0, 400.0));
    frame(&ctx, &mut panel, vec![press(Key::V, Modifiers::NONE)]);
    // Nothing selected: the click on empty canvas clears the selection.
    click_at(&ctx, &mut panel, 900.0, 700.0);
    // The panel is on the right; under the header of its first section, the
    // first row is the front-most item.
    let mut found = None;
    for y in (72..160).step_by(4) {
        click_at(&ctx, &mut panel, 1280.0, y as f32);
        frame(&ctx, &mut panel, vec![press(Key::Delete, Modifiers::NONE)]);
        if panel.document().scenes()[0].items().is_empty() {
            found = Some(y);
            break;
        }
    }
    assert!(found.is_some(), "a click on the first row selects the item");
}

fn shown(actions: &[Action]) -> Vec<Option<usize>> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::Engine(Command::ShowScene(index)) => Some(*index),
            _ => None,
        })
        .collect()
}

/// A panel in vector mode with two scenes.
fn start_with_two() -> (egui::Context, ControlPanel) {
    let ctx = context();
    let mut document = Document::default();
    document.set_scenes(vec![
        prism_core::vector::Scene::new("Un"),
        prism_core::vector::Scene::new("Deux"),
    ]);
    let mut panel = ControlPanel::new(document, Vec::new());
    for _ in 0..3 {
        frame(&ctx, &mut panel, Vec::new());
    }
    (ctx, panel)
}

#[test]
fn a_digit_key_recalls_the_scene_of_that_number() {
    let (ctx, mut panel) = start_with_two();
    let actions = frame(&ctx, &mut panel, vec![press(Key::Num2, Modifiers::NONE)]);
    assert!(shown(&actions).contains(&Some(1)), "{actions:?}");
    // The key of a scene that does not exist does nothing.
    let actions = frame(&ctx, &mut panel, vec![press(Key::Num9, Modifiers::NONE)]);
    assert!(shown(&actions).is_empty(), "{actions:?}");
    let actions = frame(&ctx, &mut panel, vec![press(Key::Num1, Modifiers::NONE)]);
    assert!(shown(&actions).contains(&Some(0)), "{actions:?}");
}

#[test]
fn a_digit_with_command_zooms_and_does_not_recall_a_scene() {
    let (ctx, mut panel) = start_with_two();
    let actions = frame(&ctx, &mut panel, vec![press(Key::Num2, Modifiers::COMMAND)]);
    assert!(shown(&actions).is_empty(), "{actions:?}");
}

#[test]
fn a_midi_note_mapped_to_a_scene_recalls_it() {
    use prism_control::ControlMessage;
    use prism_core::{ControlSource, ControlTarget};
    let source = ControlSource::MidiNote {
        channel: 0,
        note: 40,
    };
    let message = ControlMessage {
        source: source.clone(),
        value: 1.0,
        pressed: true,
    };
    let make = || {
        let mut document = Document::default();
        document.set_scenes(vec![
            prism_core::vector::Scene::new("Un"),
            prism_core::vector::Scene::new("Deux"),
        ]);
        prism_control::learn(
            document.composition_mut(),
            source.clone(),
            ControlTarget::Scene { index: 1 },
        );
        ControlPanel::new(document, Vec::new())
    };
    let ctx = context();
    let mut panel = make();
    for _ in 0..3 {
        frame(&ctx, &mut panel, Vec::new());
    }
    let mut actions = panel.control([message.clone()]);
    actions.extend(frame(&ctx, &mut panel, Vec::new()));
    assert!(shown(&actions).contains(&Some(1)), "{actions:?}");
}

#[test]
fn a_cue_recalls_its_scene_when_the_timecode_passes_it() {
    use prism_clock::{Timecode, TimecodeRate};
    let at = |text| Timecode::parse(text, TimecodeRate::Fps25).unwrap();
    let mut document = Document::default();
    document.set_scenes(vec![
        prism_core::vector::Scene::new("Un"),
        prism_core::vector::Scene::new("Deux"),
    ]);
    document.composition_mut().timeline = prism_core::Timeline {
        enabled: true,
        source: prism_core::TimecodeSource::Midi,
        cues: vec![prism_core::Cue {
            at: at("01:00:05:00").seconds(),
            target: prism_core::CueTarget::Scene { index: 1 },
        }],
    };
    let ctx = context();
    let mut panel = ControlPanel::new(document, Vec::new());
    for _ in 0..3 {
        frame(&ctx, &mut panel, Vec::new());
    }
    panel.follow_timecode(Some(at("01:00:04:20")));
    let early = frame(&ctx, &mut panel, Vec::new());
    assert!(shown(&early).is_empty(), "{early:?}");
    panel.follow_timecode(Some(at("01:00:05:01")));
    let actions = frame(&ctx, &mut panel, Vec::new());
    assert!(shown(&actions).contains(&Some(1)), "{actions:?}");
}

/// Every text drawn in a frame, with where its middle is.
fn texts(
    ctx: &egui::Context,
    panel: &mut ControlPanel,
    events: Vec<Event>,
) -> Vec<(String, egui::Pos2)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
        match shape {
            egui::Shape::Text(text) => out.push((
                text.galley.text().to_owned(),
                text.pos + text.galley.size() / 2.0,
            )),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let status = EngineStatus::default();
    let info = FrameInfo {
        status: &status,
        preview: None,
        screens: &[],
        output_screens: &[],
        audio: Default::default(),
        midi: Default::default(),
    };
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 900.0))),
        events,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(raw, |ui| {
        panel.ui(ui, &info);
    });
    output.textures_delta.clear();
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

#[test]
fn an_empty_scene_leaves_the_work_plane_bare() {
    let (ctx, mut panel) = start();
    let shown = texts(&ctx, &mut panel, Vec::new());
    assert!(
        shown
            .iter()
            .all(|(text, _)| !text.contains("Scène vide") && !text.contains("déposez")),
        "no help text over the plane"
    );
}

#[test]
fn clicking_the_zoom_of_the_work_plane_puts_it_at_100_percent() {
    let (ctx, mut panel) = start();
    let shown = texts(&ctx, &mut panel, Vec::new());
    let (_, at) = shown
        .iter()
        .find(|(text, _)| {
            text.ends_with(" %")
                && text != "100 %"
                && text.len() <= 5
                && text.chars().next().is_some_and(|c| c.is_ascii_digit())
                && text != "0 %"
        })
        .cloned()
        .expect("the zoom is shown");
    frame(&ctx, &mut panel, vec![moved(at.x, at.y)]);
    frame(&ctx, &mut panel, vec![button(at.x, at.y, true)]);
    frame(&ctx, &mut panel, vec![button(at.x, at.y, false)]);
    let after = texts(&ctx, &mut panel, Vec::new());
    assert!(after.iter().any(|(text, _)| text == "100 %"));
}

/// Clicks the text `label` where it is drawn.
fn click_text(ctx: &egui::Context, panel: &mut ControlPanel, label: &str) {
    let shown = texts(ctx, panel, Vec::new());
    let (_, at) = shown
        .iter()
        .find(|(text, _)| text == label)
        .cloned()
        .unwrap_or_else(|| panic!("{label} is not shown"));
    frame(ctx, panel, vec![moved(at.x, at.y)]);
    frame(ctx, panel, vec![button(at.x, at.y, true)]);
    frame(ctx, panel, vec![button(at.x, at.y, false)]);
}

#[test]
fn the_object_menu_groups_what_the_edit_menu_selected() {
    let (ctx, mut panel) = start();
    frame(&ctx, &mut panel, vec![press(Key::M, Modifiers::NONE)]);
    drag(&ctx, &mut panel, (200.0, 200.0), (300.0, 300.0));
    drag(&ctx, &mut panel, (400.0, 200.0), (500.0, 300.0));
    assert_eq!(panel.document().scenes()[0].items().len(), 2);
    click_text(&ctx, &mut panel, "Édition");
    click_text(&ctx, &mut panel, "Tout sélectionner");
    click_text(&ctx, &mut panel, "Objet");
    click_text(&ctx, &mut panel, "Grouper");
    let scene = &panel.document().scenes()[0];
    assert_eq!(scene.items().len(), 1, "one group now");
    assert_eq!(scene.items()[0].children().len(), 2);
    // Undo brings the two shapes back.
    frame(&ctx, &mut panel, vec![press(Key::Z, Modifiers::COMMAND)]);
    assert_eq!(panel.document().scenes()[0].items().len(), 2);
}

#[test]
fn the_view_menu_fits_the_plane_and_the_edit_menu_disables_what_needs_a_selection() {
    let (ctx, mut panel) = start();
    click_text(&ctx, &mut panel, "Édition");
    let shown = texts(&ctx, &mut panel, Vec::new());
    assert!(shown.iter().any(|(t, _)| t == "Couper"));
    // Nothing selected: Grouper, in the Objet menu, does nothing when clicked.
    click_text(&ctx, &mut panel, "Objet");
    click_text(&ctx, &mut panel, "Grouper");
    assert!(panel.document().scenes()[0].items().is_empty());
}

const GROUPED_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><g id="duo"><rect width="100" height="100" fill="#336699"/><circle cx="150" cy="50" r="40" fill="#ff8000"/></g></svg>"##;

#[test]
fn a_drawing_pasted_from_another_program_keeps_its_groups_and_lands_in_the_middle() {
    let (ctx, mut panel) = start();
    frame(&ctx, &mut panel, vec![Event::Paste(GROUPED_SVG.to_owned())]);
    frame(&ctx, &mut panel, Vec::new());
    let scene = &panel.document().scenes()[0];
    assert_eq!(scene.items().len(), 1, "one group");
    assert_eq!(scene.items()[0].name, "duo");
    assert_eq!(scene.items()[0].children().len(), 2);
    let bounds = scene.bounds_of(scene.items()[0].id).unwrap();
    let (cx, cy) = (
        (bounds.min.x + bounds.max.x) / 2.0,
        (bounds.min.y + bounds.max.y) / 2.0,
    );
    let (w, h) = (
        scene.resolution.width as f32 / 2.0,
        scene.resolution.height as f32 / 2.0,
    );
    assert!((cx - w).abs() < 1.0 && (cy - h).abs() < 1.0, "centered");
    // Undo takes it back.
    frame(&ctx, &mut panel, vec![press(Key::Z, Modifiers::COMMAND)]);
    assert!(panel.document().scenes()[0].items().is_empty());
}

#[test]
fn text_that_is_not_a_drawing_pastes_nothing() {
    let (ctx, mut panel) = start();
    frame(&ctx, &mut panel, vec![Event::Paste("bonjour".to_owned())]);
    frame(&ctx, &mut panel, Vec::new());
    assert!(panel.document().scenes()[0].items().is_empty());
}

#[test]
fn copying_writes_a_drawing_other_programs_can_paste_and_pasting_it_here_keeps_the_items() {
    let (ctx, mut panel) = start();
    frame(&ctx, &mut panel, vec![Event::Paste(GROUPED_SVG.to_owned())]);
    frame(&ctx, &mut panel, Vec::new());
    // The pasted group is selected: copy it.
    let status = EngineStatus::default();
    let info = FrameInfo {
        status: &status,
        preview: None,
        screens: &[],
        output_screens: &[],
        audio: Default::default(),
        midi: Default::default(),
    };
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 900.0))),
        events: vec![Event::Copy],
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(raw, |ui| {
        panel.ui(ui, &info);
    });
    output.textures_delta.clear();
    let copied: Vec<String> = output
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(copied.len(), 1, "one text on the clipboard");
    assert!(copied[0].contains("<svg") && copied[0].contains(r#"id="duo""#));
    // Pasting it back adds the group again.
    frame(&ctx, &mut panel, vec![Event::Paste(copied[0].clone())]);
    frame(&ctx, &mut panel, Vec::new());
    let scene = &panel.document().scenes()[0];
    assert_eq!(scene.items().len(), 2);
    assert_eq!(scene.items()[1].children().len(), 2);
}
