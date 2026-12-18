//! Save and load of vector scenes inside project files.

#![allow(clippy::unwrap_used)]

use prism_core::vector::{Anchor, Appearance, Paint, Pos, Scene, State};
use prism_core::{Effect, MediaSource, Project, Unit};

fn tri(x: f32) -> Vec<Anchor> {
    vec![
        Anchor::corner(Pos::new(x, 0.0)),
        Anchor::smooth(Pos::new(x + 10.0, 0.0), Pos::new(x + 14.0, 3.0)),
        Anchor::corner(Pos::new(x, 10.0)),
    ]
}

/// A scene with two levels of groups, three states, a generator fill and
/// non-zero macros.
fn sample_scene() -> Scene {
    let mut scene = Scene::new("Façade");
    let a = scene.add_shape(None, "Mur", tri(0.0), true).unwrap();
    let b = scene.add_shape(None, "Fenêtre", tri(30.0), true).unwrap();
    let inner = scene.group(&[a, b]).unwrap();
    let c = scene.add_shape(None, "Toit", tri(60.0), false).unwrap();
    scene.group(&[inner, c]).unwrap();
    let item = scene.find_mut(a).unwrap();
    item.appearance = Appearance::new(
        Some(Paint::Source {
            source: MediaSource::File {
                path: "media/tunnel.mov".into(),
            },
        }),
        Some(Paint::Solid {
            color: [1.0, 1.0, 1.0, 1.0],
        }),
    );
    item.appearance.add_state(State::new(
        "Feu",
        Some(Paint::Source {
            source: MediaSource::Generator {
                generator: Effect::new("plasma"),
            },
        }),
        None,
    ));
    item.appearance.add_state(State::new("Nuit", None, None));
    item.appearance.set_active(1).unwrap();
    scene.macros[2] = Unit::new(0.75);
    scene
}

fn project_with(scene: Scene) -> Project {
    let mut project = Project::default();
    project.scenes.push(scene);
    project
}

#[test]
fn a_scene_with_nested_groups_and_states_round_trips() {
    let project = project_with(sample_scene());
    let json = project.to_json(None).unwrap();
    assert_eq!(Project::from_json(&json, None).unwrap(), project);
}

#[test]
fn an_empty_scene_round_trips() {
    let project = project_with(Scene::new("Vide"));
    let json = project.to_json(None).unwrap();
    assert_eq!(Project::from_json(&json, None).unwrap(), project);
}

#[test]
fn a_project_without_scenes_still_loads() {
    let json = Project::default().to_json(None).unwrap();
    assert!(!json.contains("\"scenes\""));
    assert!(Project::from_json(&json, None).unwrap().scenes.is_empty());
}

#[test]
fn macros_are_stored_per_scene() {
    let mut other = Scene::new("Autre");
    other.macros[0] = Unit::new(0.25);
    let mut project = project_with(sample_scene());
    project.scenes.push(other);
    let back = Project::from_json(&project.to_json(None).unwrap(), None).unwrap();
    assert_eq!(back.scenes[0].macros[2], Unit::new(0.75));
    assert_eq!(back.scenes[0].macros[0], Unit::ZERO);
    assert_eq!(back.scenes[1].macros[0], Unit::new(0.25));
}

fn edited(from: &str, to: &str) -> Result<Project, prism_core::ProjectError> {
    let json = project_with(sample_scene()).to_json(None).unwrap();
    assert!(json.contains(from), "{from} missing from {json}");
    Project::from_json(&json.replacen(from, to, 1), None)
}

#[test]
fn loading_rejects_duplicate_item_ids() {
    let mut value: serde_json::Value =
        serde_json::from_str(&project_with(sample_scene()).to_json(None).unwrap()).unwrap();
    let outer = &mut value["scenes"][0]["items"][0];
    let id = outer["id"].clone();
    outer["kind"]["children"][0]["id"] = id;
    assert!(Project::from_json(&value.to_string(), None).is_err());
}

#[test]
fn loading_rejects_a_shape_with_one_anchor() {
    let mut value: serde_json::Value =
        serde_json::from_str(&project_with(sample_scene()).to_json(None).unwrap()).unwrap();
    let items = value["scenes"][0]["items"].as_array_mut().unwrap();
    let toit = items
        .iter_mut()
        .find(|i| i["kind"]["kind"] == "group")
        .unwrap();
    let children = toit["kind"]["children"].as_array_mut().unwrap();
    let shape = children
        .iter_mut()
        .find(|c| c["kind"]["kind"] == "shape")
        .unwrap();
    shape["kind"]["anchors"].as_array_mut().unwrap().truncate(1);
    assert!(Project::from_json(&value.to_string(), None).is_err());
}

#[test]
fn loading_rejects_non_finite_coordinates() {
    // 1e999 overflows an f32: the file is refused, nothing panics.
    assert!(edited("14.0", "1e999").is_err());
}

#[test]
fn loading_rejects_an_active_state_out_of_range() {
    assert!(edited("\"active\": 1", "\"active\": 9").is_err());
}

#[test]
fn scene_media_paths_are_stored_relative_to_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut scene = Scene::new("Média");
    let id = scene.add_shape(None, "Mur", tri(0.0), true).unwrap();
    scene.find_mut(id).unwrap().appearance = Appearance::new(
        Some(Paint::Source {
            source: MediaSource::File {
                path: dir.path().join("media").join("tunnel.mov"),
            },
        }),
        None,
    );
    let project = project_with(scene);
    let json = project.to_json(Some(dir.path())).unwrap();
    assert!(json.contains("media/tunnel.mov"));
    assert!(!json.contains(dir.path().to_str().unwrap()));
    assert_eq!(
        Project::from_json(&json, Some(dir.path())).unwrap(),
        project
    );
}

#[test]
fn a_state_written_with_one_fill_and_stroke_reads_as_stacks_and_stacks_round_trip() {
    use prism_core::vector::Appearance;
    let old = r#"{"states":[{"name":"A","fill":{"kind":"solid","color":[1,0,0,1]},"stroke":null}],"active":0}"#;
    let appearance: Appearance = serde_json::from_str(old).unwrap();
    assert_eq!(appearance.active_state().fills.len(), 1);
    assert!(appearance.active_state().strokes.is_empty());

    let mut stacked = appearance;
    let blue = Paint::Solid {
        color: [0.0, 0.0, 1.0, 1.0],
    };
    stacked.active_state_mut().fills.push(blue.clone());
    stacked.active_state_mut().strokes.push(blue.clone());
    stacked.active_state_mut().strokes.push(blue);
    let text = serde_json::to_string(&stacked).unwrap();
    assert!(!text.contains("\"fill\":"), "only the stacks are written");
    let back: Appearance = serde_json::from_str(&text).unwrap();
    assert_eq!(back, stacked);
    assert_eq!(back.active_state().fills.len(), 2);
    assert_eq!(back.active_state().strokes.len(), 2);
}

#[test]
fn the_layer_settings_of_a_scene_round_trip_and_old_files_have_a_plain_layer() {
    use prism_core::BlendMode;
    use prism_core::vector::LayerSettings;
    let mut scene = Scene::new("calque");
    assert!(scene.layer.is_plain());
    scene.layer = LayerSettings {
        opacity: Unit::new(0.4),
        blend_mode: BlendMode::Multiply,
        clip: true,
        x: 1920,
        y: -10,
    };
    let text = serde_json::to_string(&scene).unwrap();
    let back: Scene = serde_json::from_str(&text).unwrap();
    assert_eq!(back.layer, scene.layer);
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value.as_object_mut().unwrap().remove("layer");
    let old: Scene = serde_json::from_value(value).unwrap();
    assert!(old.layer.is_plain());
}
