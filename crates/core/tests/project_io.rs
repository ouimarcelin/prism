//! Save and load of project files on disk.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;

use prism_core::vector::{Anchor, Appearance, Paint, Pos, Scene};
use prism_core::{Composition, Effect, FORMAT_VERSION, MediaSource, Project, ProjectError, Unit};

/// A file outside the project folder: an absolute path of this system.
const OUTSIDE: &str = if cfg!(windows) {
    r"C:\Volumes\Show\strobe.mov"
} else {
    "/Volumes/Show/strobe.mov"
};

/// A shader outside the project folder.
const OUTSIDE_SHADER: &str = if cfg!(windows) {
    r"C:\Shaders\glow.fs"
} else {
    "/Shaders/glow.fs"
};

fn square() -> Vec<Anchor> {
    vec![
        Anchor::corner(Pos::new(0.0, 0.0)),
        Anchor::corner(Pos::new(10.0, 0.0)),
        Anchor::corner(Pos::new(10.0, 10.0)),
    ]
}

fn filled_with(scene: &mut Scene, name: &str, source: MediaSource) {
    let id = scene.add_shape(None, name, square(), true).unwrap();
    scene.find_mut(id).unwrap().appearance = Appearance::new(Some(Paint::Source { source }), None);
}

/// A project with media inside and outside `dir`, and non-default settings.
fn sample_project(dir: &Path) -> Project {
    let mut comp = Composition::default();
    comp.tempo = prism_core::Bpm::new(128.0);
    let mut scene = Scene::new("Façade");
    filled_with(
        &mut scene,
        "Tunnel",
        MediaSource::File {
            path: dir.join("media").join("tunnel.mov"),
        },
    );
    filled_with(
        &mut scene,
        "Stroboscope",
        MediaSource::File {
            path: OUTSIDE.into(),
        },
    );
    scene.macros[1] = Unit::new(0.75);
    let mut project = Project::new(comp);
    project.scenes.push(scene);
    project
}

#[test]
fn save_then_load_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("show.prism");
    let project = sample_project(dir.path());

    project.save(&file).unwrap();
    let loaded = Project::load(&file).unwrap();

    assert_eq!(loaded, project);
}

#[test]
fn media_inside_project_folder_is_stored_relative() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("show.prism");
    sample_project(dir.path()).save(&file).unwrap();

    let json = fs::read_to_string(&file).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["format_version"], FORMAT_VERSION);
    assert!(json.contains(r#""path": "media/tunnel.mov""#), "{json}");
    let quoted = serde_json::to_string(OUTSIDE).unwrap();
    assert!(json.contains(&format!(r#""path": {quoted}"#)), "{json}");
    assert!(value["composition"].get("layers").is_none(), "no grid");
}

#[test]
fn moved_project_folder_still_finds_its_media() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("original");
    let moved = dir.path().join("moved");
    fs::create_dir_all(original.join("media")).unwrap();
    fs::write(original.join("media").join("tunnel.mov"), b"").unwrap();

    let mut project = sample_project(&original);
    let outside = project.scenes[0].items()[1].id;
    project.scenes[0].remove(outside).unwrap();
    project.save(original.join("show.prism")).unwrap();

    fs::rename(&original, &moved).unwrap();
    let loaded = Project::load(moved.join("show.prism")).unwrap();

    assert!(loaded.missing_media().is_empty());
    assert_eq!(
        loaded.scenes[0].sources(),
        [MediaSource::File {
            path: moved.join("media").join("tunnel.mov")
        }]
    );
}

#[test]
fn missing_media_is_reported_with_its_scene() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("media")).unwrap();
    fs::write(dir.path().join("media").join("tunnel.mov"), b"").unwrap();
    let project = sample_project(dir.path());

    let missing = project.missing_media();

    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].scene, 0);
    assert_eq!(missing[0].path, Path::new(OUTSIDE));
}

#[test]
fn a_version_2_file_keeps_its_scenes_and_loses_its_grid() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("show.prism");
    sample_project(dir.path()).save(&file).unwrap();
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    value["format_version"] = 2.into();
    value["composition"]["columns"] = serde_json::json!([{"id": 0, "name": "Colonne 1"}]);
    value["composition"]["layers"] = serde_json::json!([]);
    value["composition"]["crossfader"] = serde_json::json!({"position": 0.5});
    let loaded = Project::from_json(&value.to_string(), Some(dir.path())).unwrap();
    assert_eq!(loaded, sample_project(dir.path()));
}

#[test]
fn newer_format_version_is_rejected() {
    let json = format!(
        r#"{{"format_version": {}, "composition": {{}}}}"#,
        FORMAT_VERSION + 1
    );
    match Project::from_json(&json, None) {
        Err(ProjectError::UnsupportedVersion { found, supported }) => {
            assert_eq!(found, u64::from(FORMAT_VERSION + 1));
            assert_eq!(supported, FORMAT_VERSION);
        }
        other => panic!("expected UnsupportedVersion, got {other:?}"),
    }
}

#[test]
fn a_project_from_before_the_vector_mode_is_refused_with_a_clear_message() {
    let json = r#"{"format_version": 1, "composition": {}}"#;
    let error = Project::from_json(json, None).unwrap_err();
    assert!(matches!(error, ProjectError::BeforeVectors { found: 1 }));
    let text = error.to_string();
    assert!(text.contains("avant le mode vectoriel"), "{text}");
    assert!(text.contains("format 1"), "{text}");
}

#[test]
fn stage_files_of_the_first_format_still_read() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("salle.prism-scene");
    let stage = prism_core::Stage::default();
    prism_core::save_stage(&stage, &file).unwrap();
    let json = fs::read_to_string(&file)
        .unwrap()
        .replace("\"format_version\": 2", "\"format_version\": 1");
    fs::write(&file, json).unwrap();
    assert!(prism_core::load_stage(&file).is_ok());
}

#[test]
fn missing_format_version_is_rejected() {
    assert!(matches!(
        Project::from_json(r#"{"composition": {}}"#, None),
        Err(ProjectError::MissingVersion)
    ));
}

#[test]
fn failed_save_keeps_the_previous_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("show.prism");
    let project = sample_project(dir.path());
    project.save(&file).unwrap();
    let before = fs::read_to_string(&file).unwrap();

    // Saving into a folder that does not exist fails before touching anything.
    let error = project.save(dir.path().join("absent").join("show.prism"));
    assert!(matches!(error, Err(ProjectError::Io { .. })));

    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    let leftovers: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .filter(|name| name.to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "temporary files left: {leftovers:?}");
}

#[test]
fn effect_files_inside_project_folder_are_stored_relative() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("show.prism");
    let mut project = sample_project(dir.path());
    let mut shader = Effect::new("isf");
    shader.file = Some(dir.path().join("shaders").join("waves.fs"));
    project.composition.effects.push(shader.clone());
    filled_with(
        &mut project.scenes[0],
        "Shader",
        MediaSource::Generator { generator: shader },
    );
    let mut outside = Effect::new("isf");
    outside.file = Some(OUTSIDE_SHADER.into());
    project.scenes[0].effects.push(outside);
    project.save(&file).unwrap();

    let json = fs::read_to_string(&file).unwrap();
    assert_eq!(
        json.matches(r#""file": "shaders/waves.fs""#).count(),
        2,
        "{json}"
    );
    let quoted = serde_json::to_string(OUTSIDE_SHADER).unwrap();
    assert!(json.contains(&format!(r#""file": {quoted}"#)), "{json}");
    assert_eq!(Project::load(&file).unwrap(), project);
}

#[test]
fn stages_are_saved_alone_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("salle.prism-scene");
    let mut stage = prism_core::Stage::default();
    let screen = stage.add_screen("Projecteur 1", 1920, 1080).unwrap();
    stage.screen_mut(screen).unwrap().slices[0].blend.right = 0.1;
    prism_core::save_stage(&stage, &path).unwrap();
    assert_eq!(prism_core::load_stage(&path).unwrap(), stage);
    std::fs::write(&path, r#"{"format_version": 999, "stage": {}}"#).unwrap();
    assert!(prism_core::load_stage(&path).is_err());
}
