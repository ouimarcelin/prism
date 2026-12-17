//! Gesture tests: the pointer is simulated with positions in scene pixels.

use prism_core::vector::{Anchor, ItemId, ItemKind, Pos, Scene, rectangle};

use super::editor::{EditKey, Editor, Mods};
use super::tool::Tool;

const NONE: Mods = Mods {
    shift: false,
    alt: false,
    command: false,
};
const SHIFT: Mods = Mods {
    shift: true,
    ..NONE
};
const ALT: Mods = Mods { alt: true, ..NONE };
const COMMAND: Mods = Mods {
    command: true,
    ..NONE
};

fn p(x: f32, y: f32) -> Pos {
    Pos::new(x, y)
}

fn editor(tool: Tool) -> Editor {
    let mut editor = Editor::default();
    editor.tool = tool;
    editor
}

/// Press at `from`, drag in steps to `to`, release there.
fn gesture(editor: &mut Editor, scene: &mut Scene, from: Pos, to: Pos, mods: Mods) {
    editor.press(scene, from, mods);
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        editor.drag(
            scene,
            p(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t),
            mods,
        );
    }
    editor.release(scene, to, mods);
}

/// Like [`gesture`], with Alt held only for the press, as the pen needs it
/// to convert a point.
fn alt_gesture(editor: &mut Editor, scene: &mut Scene, from: Pos, to: Pos) {
    editor.press(scene, from, ALT);
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        editor.drag(
            scene,
            p(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t),
            NONE,
        );
    }
    editor.release(scene, to, NONE);
}

fn click(editor: &mut Editor, scene: &mut Scene, at: Pos, mods: Mods) {
    editor.press(scene, at, mods);
    editor.release(scene, at, mods);
}

fn anchors_of(scene: &Scene, id: ItemId) -> Vec<Anchor> {
    match &scene.find(id).unwrap().kind {
        ItemKind::Shape { anchors, .. } => anchors.clone(),
        ItemKind::Group { .. } => panic!("a group"),
    }
}

fn first(scene: &Scene) -> ItemId {
    scene.items()[0].id
}

/// A scene with a 100 × 100 square at the origin, filled, and its id.
fn with_square() -> (Scene, ItemId) {
    let mut scene = Scene::new("t");
    let id = scene
        .add_shape(None, "carré", rectangle(p(0.0, 0.0), p(100.0, 100.0)), true)
        .unwrap();
    scene.find_mut(id).unwrap().appearance = super::editor::Style::default().appearance(true);
    (scene, id)
}

fn bounds(scene: &Scene, id: ItemId) -> (Pos, Pos) {
    let b = scene.bounds_of(id).unwrap();
    (b.min, b.max)
}

// ---------------------------------------------------------------- shapes

#[test]
fn the_rectangle_tool_draws_from_corner_to_corner_and_selects_it() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Rectangle);
    gesture(&mut e, &mut scene, p(10.0, 20.0), p(110.0, 70.0), NONE);
    assert_eq!(scene.items().len(), 1);
    let id = first(&scene);
    assert_eq!(bounds(&scene, id), (p(10.0, 20.0), p(110.0, 70.0)));
    assert_eq!(e.selection, vec![id]);
    assert!(
        scene
            .find(id)
            .unwrap()
            .appearance
            .active_state()
            .fill()
            .is_some()
    );
}

#[test]
fn a_click_with_a_shape_tool_draws_nothing() {
    let mut scene = Scene::new("t");
    for tool in [Tool::Rectangle, Tool::Ellipse] {
        let mut e = editor(tool);
        click(&mut e, &mut scene, p(10.0, 10.0), NONE);
    }
    assert!(scene.items().is_empty());
}

#[test]
fn shift_makes_a_square_and_alt_draws_from_the_centre() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Rectangle);
    gesture(&mut e, &mut scene, p(0.0, 0.0), p(100.0, 40.0), SHIFT);
    assert_eq!(
        bounds(&scene, first(&scene)),
        (p(0.0, 0.0), p(100.0, 100.0))
    );
    let mut scene = Scene::new("t");
    gesture(&mut e, &mut scene, p(50.0, 50.0), p(80.0, 70.0), ALT);
    assert_eq!(
        bounds(&scene, first(&scene)),
        (p(20.0, 30.0), p(80.0, 70.0))
    );
}

#[test]
fn the_ellipse_tool_draws_a_smooth_closed_shape() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Ellipse);
    gesture(&mut e, &mut scene, p(0.0, 0.0), p(80.0, 40.0), NONE);
    let anchors = anchors_of(&scene, first(&scene));
    assert_eq!(anchors.len(), 4);
    assert!(anchors.iter().all(|a| a.smooth));
}

// ------------------------------------------------------------- selection

#[test]
fn a_click_selects_the_item_under_the_pointer_and_empty_space_clears() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    assert_eq!(e.selection, vec![id]);
    click(&mut e, &mut scene, p(500.0, 500.0), NONE);
    assert!(e.selection.is_empty());
}

#[test]
fn shift_click_adds_and_removes_from_the_selection() {
    let (mut scene, a) = with_square();
    let b = scene
        .add_shape(None, "b", rectangle(p(200.0, 0.0), p(300.0, 100.0)), true)
        .unwrap();
    scene.find_mut(b).unwrap().appearance = super::editor::Style::default().appearance(true);
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    click(&mut e, &mut scene, p(250.0, 50.0), SHIFT);
    assert_eq!(e.selection, vec![a, b]);
    click(&mut e, &mut scene, p(50.0, 50.0), SHIFT);
    assert_eq!(e.selection, vec![b]);
}

#[test]
fn a_marquee_selects_what_it_touches() {
    let (mut scene, a) = with_square();
    let b = scene
        .add_shape(None, "b", rectangle(p(200.0, 0.0), p(300.0, 100.0)), true)
        .unwrap();
    let mut e = editor(Tool::Selection);
    gesture(&mut e, &mut scene, p(-10.0, -10.0), p(150.0, 150.0), NONE);
    assert_eq!(e.selection, vec![a]);
    gesture(&mut e, &mut scene, p(-80.0, -80.0), p(400.0, 150.0), NONE);
    assert_eq!(e.selection, vec![a, b]);
    assert!(!e.gesture_open());
}

#[test]
fn locked_items_are_not_selected() {
    let (mut scene, a) = with_square();
    scene.find_mut(a).unwrap().locked = true;
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    gesture(&mut e, &mut scene, p(-10.0, -10.0), p(150.0, 150.0), NONE);
    assert!(e.selection.is_empty());
}

// ------------------------------------------------------------- move/scale

#[test]
fn dragging_an_item_moves_it() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Selection);
    gesture(&mut e, &mut scene, p(50.0, 50.0), p(80.0, 70.0), NONE);
    assert_eq!(bounds(&scene, id), (p(30.0, 20.0), p(130.0, 120.0)));
    assert_eq!(e.selection, vec![id]);
}

#[test]
fn a_click_without_travel_moves_nothing() {
    let (mut scene, id) = with_square();
    let before = scene.clone();
    let mut e = editor(Tool::Selection);
    e.press(&mut scene, p(50.0, 50.0), NONE);
    e.drag(&mut scene, p(50.5, 50.5), NONE);
    e.release(&mut scene, p(50.5, 50.5), NONE);
    assert_eq!(scene, before);
    assert_eq!(e.selection, vec![id]);
}

#[test]
fn shift_keeps_a_move_on_a_multiple_of_45_degrees() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Selection);
    gesture(&mut e, &mut scene, p(50.0, 50.0), p(90.0, 58.0), SHIFT);
    let (min, _) = bounds(&scene, id);
    assert!((min.y - 0.0).abs() < 1e-3, "horizontal: {min:?}");
    assert!(min.x > 30.0);
}

#[test]
fn alt_drag_moves_a_copy_and_leaves_the_original() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Selection);
    gesture(&mut e, &mut scene, p(50.0, 50.0), p(250.0, 50.0), ALT);
    assert_eq!(scene.items().len(), 2);
    assert_eq!(bounds(&scene, id), (p(0.0, 0.0), p(100.0, 100.0)));
    let copy = e.selection[0];
    assert_ne!(copy, id);
    assert_eq!(bounds(&scene, copy), (p(200.0, 0.0), p(300.0, 100.0)));
}

#[test]
fn dragging_a_corner_handle_resizes_from_the_opposite_corner() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    gesture(&mut e, &mut scene, p(100.0, 100.0), p(200.0, 150.0), NONE);
    assert_eq!(bounds(&scene, id), (p(0.0, 0.0), p(200.0, 150.0)));
}

#[test]
fn shift_resize_keeps_proportions_and_alt_scales_from_the_centre() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    gesture(&mut e, &mut scene, p(100.0, 100.0), p(200.0, 150.0), SHIFT);
    let (min, max) = bounds(&scene, id);
    assert!(
        ((max.x - min.x) - (max.y - min.y)).abs() < 1e-3,
        "{min:?} {max:?}"
    );
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    gesture(&mut e, &mut scene, p(100.0, 100.0), p(150.0, 150.0), ALT);
    assert_eq!(bounds(&scene, id), (p(-50.0, -50.0), p(150.0, 150.0)));
}

#[test]
fn a_side_handle_resizes_one_axis_only() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    gesture(&mut e, &mut scene, p(100.0, 50.0), p(180.0, 90.0), NONE);
    assert_eq!(bounds(&scene, id), (p(0.0, 0.0), p(180.0, 100.0)));
}

#[test]
fn dragging_outside_a_corner_rotates_around_the_centre() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    // Just outside the bottom right corner, a quarter turn clockwise on screen.
    gesture(&mut e, &mut scene, p(112.0, 112.0), p(-12.0, 112.0), NONE);
    let (min, max) = bounds(&scene, id);
    assert!(
        (max.x - min.x - 100.0).abs() < 0.5,
        "a square stays 100 wide: {min:?} {max:?}"
    );
    let anchors = anchors_of(&scene, id);
    assert!(
        (anchors[0].position.x - 100.0).abs() < 0.5 || (anchors[0].position.x - 0.0).abs() < 0.5
    );
    assert!(anchors[0].position != p(0.0, 0.0), "the first corner moved");
}

#[test]
fn moving_a_selected_group_moves_its_members() {
    let (mut scene, a) = with_square();
    let b = scene
        .add_shape(None, "b", rectangle(p(200.0, 0.0), p(300.0, 100.0)), true)
        .unwrap();
    scene.find_mut(b).unwrap().appearance = super::editor::Style::default().appearance(true);
    let g = scene.group(&[a, b]).unwrap();
    let mut e = editor(Tool::Selection);
    gesture(&mut e, &mut scene, p(50.0, 50.0), p(60.0, 50.0), NONE);
    assert_eq!(e.selection, vec![g]);
    assert_eq!(bounds(&scene, a).0, p(10.0, 0.0));
    assert_eq!(bounds(&scene, b).0, p(210.0, 0.0));
}

// ------------------------------------------------------------------ keys

#[test]
fn arrow_keys_nudge_by_one_pixel_and_shift_by_ten() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    assert!(e.key(&mut scene, EditKey::Right, NONE));
    assert!(e.key(&mut scene, EditKey::Down, SHIFT));
    assert_eq!(bounds(&scene, id).0, p(1.0, 10.0));
    let mut empty = editor(Tool::Selection);
    assert!(
        !empty.key(&mut scene, EditKey::Left, NONE),
        "nothing selected"
    );
}

#[test]
fn delete_removes_the_selection_and_forgets_it() {
    let (mut scene, _) = with_square();
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    assert!(e.key(&mut scene, EditKey::Delete, NONE));
    assert!(scene.items().is_empty());
    assert!(e.selection.is_empty());
    assert!(!e.key(&mut scene, EditKey::Delete, NONE));
}

#[test]
fn select_all_takes_every_visible_unlocked_item() {
    let (mut scene, a) = with_square();
    let b = scene
        .add_shape(None, "b", rectangle(p(200.0, 0.0), p(300.0, 100.0)), true)
        .unwrap();
    let c = scene
        .add_shape(None, "c", rectangle(p(400.0, 0.0), p(500.0, 100.0)), true)
        .unwrap();
    scene.find_mut(c).unwrap().locked = true;
    let mut e = editor(Tool::Selection);
    assert!(e.key(&mut scene, EditKey::SelectAll, NONE));
    assert_eq!(e.selection, vec![a, b]);
}

#[test]
fn prune_forgets_items_and_anchors_that_are_gone() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Direct);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    assert!(!e.anchors.is_empty());
    scene.remove(id).unwrap();
    e.prune(&scene);
    assert!(e.selection.is_empty() && e.anchors.is_empty());
}

#[test]
fn the_command_key_swaps_between_the_two_selection_tools() {
    assert_eq!(
        editor(Tool::Selection).effective_tool(COMMAND),
        Tool::Direct
    );
    assert_eq!(
        editor(Tool::Direct).effective_tool(COMMAND),
        Tool::Selection
    );
    assert_eq!(editor(Tool::Pen).effective_tool(COMMAND), Tool::Direct);
    assert_eq!(
        editor(Tool::Rectangle).effective_tool(COMMAND),
        Tool::Rectangle
    );
}

// -------------------------------------------------------- direct selection

#[test]
fn a_click_on_the_fill_selects_every_anchor_and_a_drag_moves_the_shape() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Direct);
    gesture(&mut e, &mut scene, p(50.0, 50.0), p(70.0, 60.0), NONE);
    assert_eq!(e.anchors.len(), 4);
    assert_eq!(bounds(&scene, id), (p(20.0, 10.0), p(120.0, 110.0)));
}

#[test]
fn dragging_one_anchor_moves_only_that_anchor() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Direct);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    click(&mut e, &mut scene, p(100.0, 100.0), NONE);
    assert_eq!(e.anchors.len(), 1, "a click on a point selects that point");
    gesture(&mut e, &mut scene, p(100.0, 100.0), p(140.0, 130.0), NONE);
    let anchors = anchors_of(&scene, id);
    assert_eq!(anchors[2].position, p(140.0, 130.0));
    assert_eq!(anchors[0].position, p(0.0, 0.0));
    assert_eq!(anchors[1].position, p(100.0, 0.0));
}

#[test]
fn shift_click_adds_anchors_and_a_marquee_selects_the_ones_inside() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Direct);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    click(&mut e, &mut scene, p(100.0, 0.0), SHIFT);
    assert_eq!(e.anchors.len(), 2);
    gesture(&mut e, &mut scene, p(-20.0, -20.0), p(120.0, 20.0), NONE);
    assert_eq!(
        e.anchors.iter().map(|(_, i)| *i).collect::<Vec<_>>(),
        vec![0, 1],
        "the top two corners"
    );
    assert_eq!(e.selection, vec![id]);
}

#[test]
fn dragging_a_straight_segment_moves_both_of_its_anchors() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Direct);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    click(&mut e, &mut scene, p(500.0, 500.0), NONE);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    gesture(&mut e, &mut scene, p(50.0, 0.0), p(50.0, -30.0), NONE);
    let anchors = anchors_of(&scene, id);
    assert_eq!(anchors[0].position, p(0.0, -30.0));
    assert_eq!(anchors[1].position, p(100.0, -30.0));
    assert_eq!(anchors[2].position, p(100.0, 100.0));
}

#[test]
fn dragging_a_curved_segment_bends_it_through_the_pointer() {
    let mut scene = Scene::new("t");
    let id = scene
        .add_shape(
            None,
            "e",
            prism_core::vector::ellipse(p(0.0, 0.0), p(100.0, 100.0)),
            true,
        )
        .unwrap();
    let mut e = editor(Tool::Direct);
    e.selection = vec![id];
    // The arc from the right point to the bottom one passes near (85.4, 85.4).
    let (segment, t) = super::hit::hit_segment(&scene, id, p(85.35, 85.35), 3.0).unwrap();
    assert_eq!(segment, 0);
    assert!((t - 0.5).abs() < 0.1);
    gesture(&mut e, &mut scene, p(85.35, 85.35), p(110.0, 110.0), NONE);
    let (_, d) =
        prism_core::vector::nearest_on_path(&anchors_of(&scene, id), true, p(110.0, 110.0))
            .map(|(s, t, d)| (s, d + t * 0.0))
            .unwrap();
    assert!(d < 8.0, "the curve now passes near the pointer: {d}");
}

#[test]
fn dragging_a_handle_of_a_smooth_point_mirrors_the_other_one() {
    let mut scene = Scene::new("t");
    let id = scene
        .add_shape(
            None,
            "e",
            prism_core::vector::ellipse(p(0.0, 0.0), p(100.0, 100.0)),
            true,
        )
        .unwrap();
    let mut e = editor(Tool::Direct);
    e.selection = vec![id];
    e.anchors.insert((id, 0));
    let before = anchors_of(&scene, id)[0];
    gesture(&mut e, &mut scene, before.handle_out, p(100.0, 90.0), NONE);
    let after = anchors_of(&scene, id)[0];
    assert_eq!(after.handle_out, p(100.0, 90.0));
    assert!((after.handle_in.x - 100.0).abs() < 1e-3);
    assert!(
        after.handle_in.y < 50.0,
        "the other handle swung to the opposite side: {after:?}"
    );
    assert!(after.smooth);
}

#[test]
fn alt_on_a_handle_breaks_the_symmetry() {
    let mut scene = Scene::new("t");
    let id = scene
        .add_shape(
            None,
            "e",
            prism_core::vector::ellipse(p(0.0, 0.0), p(100.0, 100.0)),
            true,
        )
        .unwrap();
    let mut e = editor(Tool::Direct);
    e.selection = vec![id];
    e.anchors.insert((id, 0));
    let before = anchors_of(&scene, id)[0];
    gesture(&mut e, &mut scene, before.handle_out, p(130.0, 90.0), ALT);
    let after = anchors_of(&scene, id)[0];
    assert_eq!(after.handle_in, before.handle_in, "the other handle stays");
    assert!(!after.smooth);
}

#[test]
fn delete_in_direct_selection_removes_anchors_but_keeps_a_valid_shape() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Direct);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    assert!(e.key(&mut scene, EditKey::Delete, NONE));
    assert_eq!(anchors_of(&scene, id).len(), 3);
    // Selecting every anchor removes the shape itself.
    click(&mut e, &mut scene, p(80.0, 80.0), NONE);
    assert_eq!(e.anchors.len(), 3);
    assert!(e.key(&mut scene, EditKey::Delete, NONE));
    assert!(scene.items().is_empty());
}

#[test]
fn nudging_in_direct_selection_moves_the_selected_anchors() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Direct);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    click(&mut e, &mut scene, p(100.0, 100.0), NONE);
    assert!(e.key(&mut scene, EditKey::Up, SHIFT));
    let anchors = anchors_of(&scene, id);
    assert_eq!(anchors[2].position, p(100.0, 90.0));
    assert_eq!(anchors[1].position, p(100.0, 0.0));
}

// ------------------------------------------------------------------- pen

fn is_open(scene: &Scene, id: ItemId) -> bool {
    matches!(
        scene.find(id).unwrap().kind,
        ItemKind::Shape { closed: false, .. }
    )
}

#[test]
fn pen_clicks_make_an_open_path_of_corner_points() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    assert!(scene.items().is_empty(), "one point is not a shape yet");
    click(&mut e, &mut scene, p(100.0, 0.0), NONE);
    click(&mut e, &mut scene, p(100.0, 100.0), NONE);
    let id = first(&scene);
    let anchors = anchors_of(&scene, id);
    assert_eq!(anchors.len(), 3);
    assert!(
        anchors
            .iter()
            .all(|a| !a.smooth && a.handle_in == a.position)
    );
    assert!(is_open(&scene, id));
    assert!(
        scene
            .find(id)
            .unwrap()
            .appearance
            .active_state()
            .stroke()
            .is_some()
    );
    assert!(e.key(&mut scene, EditKey::Enter, NONE));
    assert_eq!(e.selection, vec![id]);
}

#[test]
fn a_single_pen_click_then_escape_draws_nothing() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(5.0, 5.0), NONE);
    e.key(&mut scene, EditKey::Escape, NONE);
    assert!(scene.items().is_empty());
    // Drawing starts afresh.
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    click(&mut e, &mut scene, p(50.0, 0.0), NONE);
    assert_eq!(scene.items().len(), 1);
}

#[test]
fn dragging_with_the_pen_pulls_symmetric_handles_out_of_the_point() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    gesture(&mut e, &mut scene, p(100.0, 0.0), p(140.0, 30.0), NONE);
    let a = anchors_of(&scene, first(&scene))[1];
    assert!(a.smooth);
    assert_eq!(a.position, p(100.0, 0.0));
    assert_eq!(a.handle_out, p(140.0, 30.0));
    assert_eq!(a.handle_in, p(60.0, -30.0));
}

#[test]
fn alt_while_dragging_breaks_the_handle() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    gesture(&mut e, &mut scene, p(100.0, 0.0), p(140.0, 30.0), ALT);
    let a = anchors_of(&scene, first(&scene))[1];
    assert_eq!(a.handle_out, p(140.0, 30.0));
    assert_eq!(a.handle_in, p(100.0, 0.0), "no incoming handle");
    assert!(!a.smooth);
}

#[test]
fn shift_constrains_the_new_point_and_its_handles_to_45_degrees() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    click(&mut e, &mut scene, p(100.0, 8.0), SHIFT);
    let anchors = anchors_of(&scene, first(&scene));
    assert!(
        (anchors[1].position.y - 0.0).abs() < 1e-3,
        "{:?}",
        anchors[1].position
    );
    gesture(&mut e, &mut scene, p(200.0, 0.0), p(240.0, 9.0), SHIFT);
    let a = anchors_of(&scene, first(&scene))[2];
    assert!(
        (a.handle_out.y - 0.0).abs() < 1e-3,
        "handle on the horizontal: {a:?}"
    );
}

#[test]
fn clicking_the_first_point_closes_the_path_and_fills_it() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    for at in [p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0)] {
        click(&mut e, &mut scene, at, NONE);
    }
    click(&mut e, &mut scene, p(1.0, 1.0), NONE);
    let id = first(&scene);
    assert!(!is_open(&scene, id));
    assert_eq!(anchors_of(&scene, id).len(), 3, "closing adds no point");
    assert!(
        scene
            .find(id)
            .unwrap()
            .appearance
            .active_state()
            .fill()
            .is_some()
    );
    // The path is done: the next click starts another one.
    click(&mut e, &mut scene, p(300.0, 300.0), NONE);
    click(&mut e, &mut scene, p(400.0, 300.0), NONE);
    assert_eq!(scene.items().len(), 2);
}

#[test]
fn dragging_on_the_first_point_curves_the_closing_segment() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    for at in [p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0)] {
        click(&mut e, &mut scene, at, NONE);
    }
    gesture(&mut e, &mut scene, p(0.0, 0.0), p(-30.0, 30.0), NONE);
    let a = anchors_of(&scene, first(&scene))[0];
    assert!(
        a.smooth && a.handle_in != a.position && a.handle_out != a.position,
        "{a:?}"
    );
    assert!(!is_open(&scene, first(&scene)));
}

#[test]
fn the_first_point_does_not_close_a_path_of_two_points() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    click(&mut e, &mut scene, p(100.0, 0.0), NONE);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    let id = first(&scene);
    assert_eq!(anchors_of(&scene, id).len(), 3);
    assert!(is_open(&scene, id));
}

#[test]
fn the_pen_goes_on_from_the_end_of_a_selected_open_path() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    click(&mut e, &mut scene, p(100.0, 0.0), NONE);
    e.key(&mut scene, EditKey::Enter, NONE);
    let id = first(&scene);
    click(&mut e, &mut scene, p(100.0, 0.0), NONE);
    click(&mut e, &mut scene, p(100.0, 80.0), NONE);
    assert_eq!(scene.items().len(), 1, "same path");
    assert_eq!(anchors_of(&scene, id).len(), 3);
    assert_eq!(anchors_of(&scene, id)[2].position, p(100.0, 80.0));
    // From the first end, the list turns around.
    e.key(&mut scene, EditKey::Enter, NONE);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    click(&mut e, &mut scene, p(-50.0, 0.0), NONE);
    let anchors = anchors_of(&scene, id);
    assert_eq!(anchors.len(), 4);
    assert_eq!(anchors[3].position, p(-50.0, 0.0));
    assert_eq!(anchors[0].position, p(100.0, 80.0));
}

#[test]
fn command_turns_the_pen_into_the_direct_selection() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(50.0, 50.0), COMMAND);
    assert_eq!(e.selection, vec![id]);
    assert_eq!(scene.items().len(), 1, "nothing was drawn");
}

#[test]
fn alt_click_on_a_point_with_the_pen_converts_it() {
    let mut scene = Scene::new("t");
    let id = scene
        .add_shape(
            None,
            "e",
            prism_core::vector::ellipse(p(0.0, 0.0), p(100.0, 100.0)),
            true,
        )
        .unwrap();
    let mut e = editor(Tool::Pen);
    e.selection = vec![id];
    click(&mut e, &mut scene, p(100.0, 50.0), ALT);
    let a = anchors_of(&scene, id)[0];
    assert_eq!(
        (a.handle_in, a.handle_out),
        (a.position, a.position),
        "a corner now"
    );
    assert!(!a.smooth);
}

#[test]
fn the_pen_adds_a_point_on_a_segment_of_the_selected_shape() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Pen);
    e.selection = vec![id];
    click(&mut e, &mut scene, p(50.0, 0.0), NONE);
    let anchors = anchors_of(&scene, id);
    assert_eq!(anchors.len(), 5);
    assert_eq!(anchors[1].position, p(50.0, 0.0));
    assert_eq!(
        e.anchors.iter().map(|(_, i)| *i).collect::<Vec<_>>(),
        vec![1]
    );
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    assert_eq!(
        anchors_of(&scene, id).len(),
        5,
        "inside the shape, not on a segment"
    );
}

#[test]
fn the_pen_over_a_shape_that_is_not_selected_starts_a_new_path() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(50.0, 0.0), NONE);
    click(&mut e, &mut scene, p(80.0, -40.0), NONE);
    assert_eq!(anchors_of(&scene, id).len(), 4, "the square is untouched");
    assert_eq!(scene.items().len(), 2, "a path of its own");
}

#[test]
fn the_pen_tells_what_a_click_would_do() {
    use super::editor::PenHint;
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Pen);
    assert_eq!(e.pen_hint(&scene, p(50.0, 0.0), false), Some(PenHint::New));
    e.selection = vec![id];
    assert_eq!(e.pen_hint(&scene, p(50.0, 0.0), false), Some(PenHint::Add));
    assert_eq!(
        e.pen_hint(&scene, p(100.0, 100.0), false),
        Some(PenHint::Delete)
    );
    assert_eq!(
        e.pen_hint(&scene, p(100.0, 100.0), true),
        Some(PenHint::Convert)
    );
    assert_eq!(e.pen_hint(&scene, p(50.0, 50.0), false), Some(PenHint::New));
    // Drawing: a click only adds a point.
    e.selection.clear();
    click(&mut e, &mut scene, p(300.0, 300.0), NONE);
    assert_eq!(e.pen_hint(&scene, p(50.0, 0.0), false), None);
}

#[test]
fn the_pen_goes_on_from_the_end_of_a_selected_open_path_and_does_not_delete_it() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    click(&mut e, &mut scene, p(100.0, 0.0), NONE);
    click(&mut e, &mut scene, p(100.0, 100.0), NONE);
    let id = first(&scene);
    e.finish_pen();
    e.selection = vec![id];
    assert_eq!(
        e.pen_hint(&scene, p(100.0, 100.0), false),
        Some(super::editor::PenHint::Continue)
    );
    assert_eq!(
        e.pen_hint(&scene, p(100.0, 0.0), false),
        Some(super::editor::PenHint::Delete)
    );
    click(&mut e, &mut scene, p(100.0, 0.0), NONE);
    assert_eq!(anchors_of(&scene, id).len(), 2, "the middle point went");
}

#[test]
fn the_pen_removes_a_point_but_keeps_a_valid_shape() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Pen);
    e.selection = vec![id];
    click(&mut e, &mut scene, p(100.0, 100.0), NONE);
    assert_eq!(anchors_of(&scene, id).len(), 3);
    click(&mut e, &mut scene, p(100.0, 0.0), NONE);
    assert_eq!(
        anchors_of(&scene, id).len(),
        3,
        "a closed shape keeps three points"
    );
}

#[test]
fn alt_pen_pulls_handles_out_and_takes_them_back_on_a_click() {
    let (mut scene, id) = with_square();
    let mut e = editor(Tool::Pen);
    e.selection = vec![id];
    alt_gesture(&mut e, &mut scene, p(100.0, 100.0), p(140.0, 100.0));
    let a = anchors_of(&scene, id)[2];
    assert!(a.smooth);
    assert_eq!(a.handle_out, p(140.0, 100.0));
    assert_eq!(a.handle_in, p(60.0, 100.0));
    click(&mut e, &mut scene, p(100.0, 100.0), ALT);
    let a = anchors_of(&scene, id)[2];
    assert!(!a.smooth);
    assert_eq!(a.handle_out, a.position);
}

#[test]
fn alt_pen_breaks_one_handle_apart() {
    let mut scene = Scene::new("t");
    let id = scene
        .add_shape(
            None,
            "e",
            prism_core::vector::ellipse(p(0.0, 0.0), p(100.0, 100.0)),
            true,
        )
        .unwrap();
    let mut e = editor(Tool::Pen);
    e.selection = vec![id];
    click(&mut e, &mut scene, p(100.0, 50.0), ALT);
    e.press(&mut scene, p(100.0, 50.0), ALT);
    e.release(&mut scene, p(100.0, 50.0), ALT);
    let before = anchors_of(&scene, id)[0];
    assert_eq!(before.handle_in, before.position, "the click made a corner");
    // Pull handles out, then drag one of them alone.
    alt_gesture(&mut e, &mut scene, p(100.0, 50.0), p(100.0, 80.0));
    let pulled = anchors_of(&scene, id)[0];
    alt_gesture(&mut e, &mut scene, pulled.handle_out, p(130.0, 90.0));
    let after = anchors_of(&scene, id)[0];
    assert_eq!(after.handle_out, p(130.0, 90.0));
    assert_eq!(
        after.handle_in, pulled.handle_in,
        "the other handle did not follow"
    );
}

#[test]
fn undoing_the_path_being_drawn_forgets_it() {
    let mut scene = Scene::new("t");
    let mut e = editor(Tool::Pen);
    click(&mut e, &mut scene, p(0.0, 0.0), NONE);
    click(&mut e, &mut scene, p(100.0, 0.0), NONE);
    let id = first(&scene);
    scene.remove(id).unwrap();
    e.prune(&scene);
    click(&mut e, &mut scene, p(10.0, 10.0), NONE);
    click(&mut e, &mut scene, p(60.0, 10.0), NONE);
    assert_eq!(
        scene.items().len(),
        1,
        "a new path, not a write to the old one"
    );
}

// ------------------------------------------------------------- organize

use prism_core::vector::Placement;

/// Three squares side by side, from back to front, and their ids.
fn three() -> (Scene, [ItemId; 3]) {
    let mut scene = Scene::new("t");
    let ids: Vec<ItemId> = (0..3)
        .map(|i| {
            let x = i as f32 * 200.0;
            let id = scene
                .add_shape(None, "s", rectangle(p(x, 0.0), p(x + 100.0, 100.0)), true)
                .unwrap();
            scene.find_mut(id).unwrap().appearance =
                super::editor::Style::default().appearance(true);
            id
        })
        .collect();
    (scene, [ids[0], ids[1], ids[2]])
}

fn order(scene: &Scene) -> Vec<ItemId> {
    scene.items().iter().map(|i| i.id).collect()
}

#[test]
fn group_and_ungroup_keep_the_selection_on_the_right_items() {
    let (mut scene, [a, b, c]) = three();
    let mut e = editor(Tool::Selection);
    e.selection = vec![a, b];
    assert!(e.group_selection(&mut scene));
    assert_eq!(scene.items().len(), 2);
    let group = e.selection[0];
    assert_eq!(e.selection.len(), 1);
    assert_eq!(scene.find(group).unwrap().children().len(), 2);
    assert!(!e.group_selection(&mut scene), "one item is not a group");
    assert!(e.ungroup_selection(&mut scene));
    assert_eq!(e.selection.len(), 2);
    assert!(e.selection.contains(&a) && e.selection.contains(&b));
    assert_eq!(order(&scene), vec![a, b, c], "same stacking as before");
}

#[test]
fn ungrouping_a_shape_changes_nothing() {
    let (mut scene, [a, _, _]) = three();
    let mut e = editor(Tool::Selection);
    e.selection = vec![a];
    assert!(!e.ungroup_selection(&mut scene));
    assert_eq!(e.selection, vec![a]);
}

#[test]
fn items_of_different_groups_cannot_be_grouped_together() {
    let (mut scene, [a, b, c]) = three();
    let g = scene.group(&[a, b]).unwrap();
    let mut e = editor(Tool::Selection);
    e.selection = vec![a, c];
    let before = scene.clone();
    assert!(!e.group_selection(&mut scene));
    assert_eq!(scene, before);
    assert!(scene.find(g).is_some());
}

#[test]
fn order_keys_move_one_step_or_to_the_end() {
    let (mut scene, [a, b, c]) = three();
    let mut e = editor(Tool::Selection);
    e.selection = vec![a];
    assert!(e.order_selection(&mut scene, Placement::Forward));
    assert_eq!(order(&scene), vec![b, a, c]);
    assert!(e.order_selection(&mut scene, Placement::Front));
    assert_eq!(order(&scene), vec![b, c, a]);
    assert!(
        !e.order_selection(&mut scene, Placement::Front),
        "already there"
    );
    assert!(e.order_selection(&mut scene, Placement::Backward));
    assert_eq!(order(&scene), vec![b, a, c]);
    assert!(e.order_selection(&mut scene, Placement::Back));
    assert_eq!(order(&scene), vec![a, b, c]);
}

#[test]
fn ordering_several_items_keeps_their_relative_order() {
    let (mut scene, [a, b, c]) = three();
    let mut e = editor(Tool::Selection);
    e.selection = vec![b, a];
    e.order_selection(&mut scene, Placement::Front);
    assert_eq!(order(&scene), vec![c, a, b]);
    e.order_selection(&mut scene, Placement::Back);
    assert_eq!(order(&scene), vec![a, b, c]);
    e.selection = vec![a, b];
    e.order_selection(&mut scene, Placement::Forward);
    assert_eq!(order(&scene), vec![c, a, b]);
    e.order_selection(&mut scene, Placement::Backward);
    assert_eq!(order(&scene), vec![a, b, c]);
}

#[test]
fn lock_and_hide_deselect_and_the_unlock_all_selects_what_was_locked() {
    let (mut scene, [a, b, c]) = three();
    let mut e = editor(Tool::Selection);
    e.selection = vec![a];
    assert!(e.lock_selection(&mut scene));
    assert!(e.selection.is_empty());
    assert!(scene.find(a).unwrap().locked);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    assert!(e.selection.is_empty(), "a locked item cannot be picked");
    e.selection = vec![b];
    assert!(e.hide_selection(&mut scene));
    assert!(!scene.find(b).unwrap().visible);
    click(&mut e, &mut scene, p(250.0, 50.0), NONE);
    assert!(e.selection.is_empty(), "a hidden item cannot be picked");
    assert!(e.unlock_all(&mut scene));
    assert_eq!(e.selection, vec![a]);
    assert!(!e.unlock_all(&mut scene), "nothing left to unlock");
    assert!(e.show_all(&mut scene));
    assert!(scene.find(b).unwrap().visible);
    assert!(!e.show_all(&mut scene));
    assert!(scene.find(c).unwrap().visible);
}

#[test]
fn copy_paste_makes_independent_copies_in_front_and_selects_them() {
    let (mut scene, [a, b, c]) = three();
    let mut e = editor(Tool::Selection);
    e.selection = vec![a, b];
    let clip = e.copy_selection(&scene);
    assert_eq!(clip.len(), 2);
    assert!(e.paste(&mut scene, &clip, false));
    assert_eq!(scene.items().len(), 5);
    assert_eq!(e.selection.len(), 2);
    assert!(e.selection.iter().all(|id| ![a, b, c].contains(id)));
    assert_eq!(order(&scene)[3..], e.selection[..], "in front");
    // The copies are not linked to the originals.
    let copy = e.selection[0];
    e.selection = vec![copy];
    e.delete_items(&mut scene);
    assert!(scene.find(a).is_some());
    // Paste in back goes behind everything.
    assert!(e.paste(&mut scene, &clip, true));
    assert_eq!(order(&scene)[..2], e.selection[..]);
    assert!(
        !e.paste(&mut scene, &[], false),
        "an empty clipboard pastes nothing"
    );
}

#[test]
fn pasting_a_group_gives_new_identifiers_to_its_members() {
    let (mut scene, [a, b, _]) = three();
    let g = scene.group(&[a, b]).unwrap();
    let mut e = editor(Tool::Selection);
    e.selection = vec![g];
    let clip = e.copy_selection(&scene);
    e.paste(&mut scene, &clip, false);
    let ids = scene.all_ids();
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "no identifier appears twice");
    assert_eq!(ids.len(), 7);
}

#[test]
fn double_click_enters_a_group_and_escape_leaves_it() {
    let (mut scene, [a, b, _]) = three();
    let g = scene.group(&[a, b]).unwrap();
    let mut e = editor(Tool::Selection);
    click(&mut e, &mut scene, p(50.0, 50.0), NONE);
    assert_eq!(e.selection, vec![g], "a click takes the whole group");
    assert!(e.enter_group(&scene, p(50.0, 50.0)));
    assert_eq!(e.selection, vec![a], "the member under the pointer");
    click(&mut e, &mut scene, p(250.0, 50.0), NONE);
    assert_eq!(
        e.selection,
        vec![b],
        "inside, members are picked one by one"
    );
    click(&mut e, &mut scene, p(450.0, 50.0), NONE);
    assert!(
        e.selection.is_empty(),
        "items outside the group are out of reach"
    );
    assert!(
        !e.enter_group(&scene, p(450.0, 50.0)),
        "a shape is not entered"
    );
}

#[test]
fn escape_leaves_the_group_and_selects_it() {
    let (mut scene, [a, b, _]) = three();
    let g = scene.group(&[a, b]).unwrap();
    let mut e = editor(Tool::Selection);
    assert!(e.enter_group(&scene, p(50.0, 50.0)));
    e.key(&mut scene, EditKey::Escape, NONE);
    assert_eq!(e.selection, vec![g]);
    click(&mut e, &mut scene, p(450.0, 50.0), NONE);
    assert_eq!(e.selection.len(), 1, "top level again");
    assert!(!e.exit_group(&scene), "already at the top");
}

#[test]
fn a_nested_group_goes_back_one_level_at_a_time() {
    let (mut scene, [a, b, c]) = three();
    let inner = scene.group(&[a, b]).unwrap();
    let outer = scene.group(&[inner, c]).unwrap();
    let mut e = editor(Tool::Selection);
    assert!(e.enter_group(&scene, p(50.0, 50.0)));
    assert_eq!(e.selection, vec![inner]);
    assert!(e.enter_group(&scene, p(50.0, 50.0)));
    assert_eq!(e.selection, vec![a]);
    assert!(e.exit_group(&scene));
    assert_eq!(e.selection, vec![inner]);
    assert!(e.exit_group(&scene));
    assert_eq!(e.selection, vec![outer]);
}
