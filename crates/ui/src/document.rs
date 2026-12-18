//! The project being edited: composition, file, unsaved changes, media
//! import and relinking.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use prism_core::vector::Scene;
use prism_core::{Composition, FILE_EXTENSION, MediaSource, MissingMedia, Project, ProjectError};

/// File extensions accepted as video clips.
pub const VIDEO_EXTENSIONS: [&str; 3] = ["mov", "mp4", "m4v"];

/// File extensions accepted as still images.
pub const IMAGE_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];

/// How deep [`Document::relink_missing`] searches inside the chosen folder.
const RELINK_DEPTH: usize = 8;

/// The project being edited.
#[derive(Clone, Debug)]
pub struct Document {
    composition: Composition,
    /// Vector scenes of the project.
    scenes: Vec<Scene>,
    /// Scenes as last saved or opened.
    saved_scenes: Vec<Scene>,
    scene_history: SceneHistory,
    path: Option<PathBuf>,
    /// Content as last saved or opened, to tell unsaved changes.
    saved: Composition,
    /// Increases on every change, playback included, to tell when the
    /// engine needs the new composition.
    revision: u64,
    history: History,
}

/// Most steps kept to undo.
const UNDO_LIMIT: usize = 200;
/// Edits closer than this in time form one step: a drag, a slider.
const MERGE_WITHIN: Duration = Duration::from_millis(400);

/// Undo steps of the vector scenes: one per gesture or command.
#[derive(Clone, Debug, Default)]
struct SceneHistory {
    undo: Vec<Vec<Scene>>,
    redo: Vec<Vec<Scene>>,
    /// Whether a gesture is going on: its changes join the step that its
    /// first change made.
    open: bool,
}

/// Edits that can be undone and redone. Playback (which clip plays) is
/// never part of them, and neither are the moves of controllers.
#[derive(Clone, Debug)]
struct History {
    undo: Vec<Composition>,
    redo: Vec<Composition>,
    /// Content after the last change seen.
    current: Composition,
    last_edit: Option<Instant>,
}

impl History {
    fn new(composition: &Composition) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            current: composition.clone(),
            last_edit: None,
        }
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new(Composition::default())
    }
}

impl Document {
    /// A new, unsaved project.
    pub fn new(composition: Composition) -> Self {
        Self {
            saved: composition.clone(),
            history: History::new(&composition),
            composition,
            scenes: Vec::new(),
            saved_scenes: Vec::new(),
            scene_history: SceneHistory::default(),
            path: None,
            revision: 0,
        }
    }

    /// Opens a project file. Also returns the clips whose media is missing.
    pub fn open(path: &Path) -> Result<(Self, Vec<MissingMedia>), ProjectError> {
        let project = Project::load(path)?;
        let missing = project.missing_media();
        let mut document = Self::new(project.composition);
        document.saved_scenes.clone_from(&project.scenes);
        document.scenes = project.scenes;
        document.path = Some(path.to_path_buf());
        Ok((document, missing))
    }

    /// Saves to the current file. Without one, nothing happens and `false`
    /// is returned: ask for a path and use [`Document::save_as`].
    pub fn save(&mut self) -> Result<bool, ProjectError> {
        let Some(path) = self.path.clone() else {
            return Ok(false);
        };
        self.save_as(&path)?;
        Ok(true)
    }

    /// Saves to `path`, adding the project extension if missing, and makes
    /// it the current file.
    pub fn save_as(&mut self, path: &Path) -> Result<(), ProjectError> {
        let path = if path.extension().is_some_and(|ext| ext == FILE_EXTENSION) {
            path.to_path_buf()
        } else {
            path.with_extension(FILE_EXTENSION)
        };
        let mut project = Project::new(self.composition.clone());
        project.scenes = self.scenes.clone();
        project.save(&path)?;
        self.saved = self.composition.clone();
        self.saved_scenes.clone_from(&self.scenes);
        self.path = Some(path);
        Ok(())
    }

    /// The vector scenes of the project.
    pub fn scenes(&self) -> &[Scene] {
        &self.scenes
    }

    /// Replaces the vector scenes and counts it as a change for the engine.
    /// Not an undo step: it is for creating and loading.
    pub fn set_scenes(&mut self, scenes: Vec<Scene>) {
        self.scenes = scenes;
        self.revision += 1;
    }

    /// Sets the scenes of a document that has none, as part of what is
    /// saved: a new project is not "modified" for having its first scene.
    pub fn set_first_scenes(&mut self, scenes: Vec<Scene>) {
        self.saved_scenes.clone_from(&scenes);
        self.scenes = scenes;
        self.revision += 1;
    }

    /// The vector scenes, for editing. Call [`Document::commit_scenes`]
    /// with a copy taken before the edits.
    pub fn scenes_mut(&mut self) -> &mut Vec<Scene> {
        &mut self.scenes
    }

    /// Records the edits made to the scenes since `before`. While
    /// `continuing` (a gesture is going on), the changes of the next frames
    /// join the same undo step.
    pub fn commit_scenes(&mut self, before: &[Scene], continuing: bool) {
        if self.scenes != before {
            self.revision += 1;
            let history = &mut self.scene_history;
            if !history.open {
                history.undo.push(before.to_vec());
                history.redo.clear();
                if history.undo.len() > UNDO_LIMIT {
                    history.undo.remove(0);
                }
            }
            history.open = continuing;
        } else if !continuing {
            self.scene_history.open = false;
        }
    }

    /// Whether a scene edit can be undone.
    pub fn can_undo_scenes(&self) -> bool {
        !self.scene_history.undo.is_empty()
    }

    /// Whether an undone scene edit can be redone.
    pub fn can_redo_scenes(&self) -> bool {
        !self.scene_history.redo.is_empty()
    }

    /// Goes back to before the last scene edit.
    pub fn undo_scenes(&mut self) -> bool {
        let Some(previous) = self.scene_history.undo.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.scenes, previous);
        self.scene_history.redo.push(current);
        self.scene_history.open = false;
        self.revision += 1;
        true
    }

    /// Makes again the last scene edit undone.
    pub fn redo_scenes(&mut self) -> bool {
        let Some(next) = self.scene_history.redo.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.scenes, next);
        self.scene_history.undo.push(current);
        self.scene_history.open = false;
        self.revision += 1;
        true
    }

    /// The composition.
    pub fn composition(&self) -> &Composition {
        &self.composition
    }

    /// The composition, for editing. Call [`Document::commit`] after the
    /// edits of a frame.
    pub fn composition_mut(&mut self) -> &mut Composition {
        &mut self.composition
    }

    /// Records the edits made since `before`, a copy taken earlier; they
    /// can be undone.
    pub fn commit(&mut self, before: &Composition) {
        if &self.composition != before {
            self.revision += 1;
            self.record(true);
        }
    }

    /// Records changes made since `before` by controllers while playing:
    /// they are not undone.
    pub fn commit_live(&mut self, before: &Composition) {
        if &self.composition != before {
            self.revision += 1;
            self.record(false);
        }
    }

    fn record(&mut self, undoable: bool) {
        let content = self.composition.clone();
        let history = &mut self.history;
        if content == history.current {
            return;
        }
        if undoable {
            let merged = history
                .last_edit
                .is_some_and(|last| last.elapsed() < MERGE_WITHIN);
            if !merged {
                history.undo.push(history.current.clone());
                if history.undo.len() > UNDO_LIMIT {
                    history.undo.remove(0);
                }
            }
            history.redo.clear();
            history.last_edit = Some(Instant::now());
        }
        history.current = content;
    }

    /// Whether an edit can be undone.
    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }

    /// Whether an undone edit can be redone.
    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }

    /// Goes back to before the last edit; what plays keeps playing.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.history.undo.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.history.current, previous.clone());
        self.history.redo.push(current);
        self.restore(previous);
        true
    }

    /// Makes again the last edit undone.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.history.redo.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.history.current, next.clone());
        self.history.undo.push(current);
        self.restore(next);
        true
    }

    fn restore(&mut self, content: Composition) {
        self.composition = content;
        self.history.last_edit = None;
        self.revision += 1;
    }

    /// Increases on every change, playback included.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Makes the revision greater than `revision`, so a replaced document is
    /// always seen as new.
    pub fn bump_revision_past(&mut self, revision: u64) {
        self.revision = self.revision.max(revision + 1);
    }

    /// Whether the content differs from the saved file.
    pub fn is_dirty(&self) -> bool {
        !self.composition.same_content(&self.saved) || self.scenes != self.saved_scenes
    }

    /// Current file, if the project was saved or opened.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// File name for window titles.
    pub fn display_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|path| path.file_name())
            .map_or_else(
                || "Sans titre".to_owned(),
                |name| name.to_string_lossy().into_owned(),
            )
    }

    /// Points every use of `from` in the scenes to `to`, a file or a
    /// sequence folder.
    pub fn relink(&mut self, from: &Path, to: &Path) {
        let before = self.scenes.clone();
        for scene in &mut self.scenes {
            scene.map_paths(&|path| {
                if path == from {
                    to.to_path_buf()
                } else {
                    path.to_path_buf()
                }
            });
        }
        self.commit_scenes(&before, false);
    }

    /// Whether the missing media at `path` is a folder of an image sequence.
    pub fn is_sequence(&self, path: &Path) -> bool {
        self.scenes.iter().any(|scene| {
            scene.sources().iter().any(|source| {
                matches!(source, MediaSource::ImageSequence { path: folder, .. } if folder == path)
            })
        })
    }

    /// Looks in `folder` and its subfolders for files with the names of the
    /// missing media, and relinks the sources found. Returns how many.
    pub fn relink_missing(&mut self, folder: &Path) -> usize {
        let missing = self.missing_media();
        if missing.is_empty() {
            return 0;
        }
        let mut found = Vec::new();
        collect_files(folder, RELINK_DEPTH, &mut found);
        let mut relinked = 0;
        for media in missing {
            let Some(name) = media.path.file_name() else {
                continue;
            };
            if let Some(path) = found.iter().find(|path| path.file_name() == Some(name)) {
                self.relink(&media.path, path);
                relinked += 1;
            }
        }
        relinked
    }

    /// Media files that cannot be found, by scene.
    pub fn missing_media(&self) -> Vec<MissingMedia> {
        let mut project = Project::new(self.composition.clone());
        project.scenes = self.scenes.clone();
        project.missing_media()
    }
}

/// Whether a path names a supported video file.
pub fn is_video(path: &Path) -> bool {
    has_extension(path, &VIDEO_EXTENSIONS)
}

/// Whether a path names a supported still image.
pub fn is_image(path: &Path) -> bool {
    has_extension(path, &IMAGE_EXTENSIONS)
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| extensions.contains(&ext.to_ascii_lowercase().as_str()))
}

/// Files and folders under `folder`, visible ones only, down to `depth`
/// levels.
fn collect_files(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => {
                found.push(path.clone());
                if depth > 0 {
                    collect_files(&path, depth - 1, found);
                }
            }
            Ok(kind) if kind.is_file() => found.push(path),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_core::Bpm;
    use prism_core::vector::{Anchor, Appearance, Paint, Pos};

    /// A scene with one square painted with `source`.
    fn scene_with(source: MediaSource) -> Scene {
        let mut scene = Scene::new("test");
        let corners = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
            .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
            .to_vec();
        let id = scene.add_shape(None, "carré", corners, true).unwrap();
        scene.find_mut(id).unwrap().appearance =
            Appearance::new(Some(Paint::Source { source }), None);
        scene
    }

    fn file(path: &str) -> MediaSource {
        MediaSource::File { path: path.into() }
    }

    #[test]
    fn saving_clears_the_unsaved_changes() {
        let mut document = Document::default();
        document.set_scenes(vec![scene_with(file("/m/a.mov"))]);
        assert!(document.is_dirty());
        let dir = tempfile::tempdir().unwrap();
        document.save_as(&dir.path().join("show")).unwrap();
        assert!(!document.is_dirty());
        assert_eq!(document.path().unwrap().extension().unwrap(), "prism");
        assert_eq!(document.display_name(), "show.prism");
    }

    #[test]
    fn missing_media_is_found_by_name_in_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("shows").join("tour");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("a.mov"), b"").unwrap();
        std::fs::create_dir_all(dir.path().join(".cache")).unwrap();
        std::fs::write(dir.path().join(".cache").join("b.mov"), b"").unwrap();

        let mut document = Document::default();
        document.set_scenes(vec![scene_with(file("/gone/a.mov")), {
            scene_with(file("/gone/b.mov"))
        }]);
        assert_eq!(document.missing_media().len(), 2);
        assert_eq!(document.relink_missing(dir.path()), 1);
        let remaining = document.missing_media();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].path, PathBuf::from("/gone/b.mov"));
        assert_eq!(remaining[0].scene, 1);
        assert_eq!(
            document.scenes()[0].sources()[0].path(),
            Some(nested.join("a.mov").as_path())
        );
        // The relink is one undoable step.
        assert!(document.undo_scenes());
        assert_eq!(document.missing_media().len(), 2);
    }

    #[test]
    fn missing_sequence_folders_are_found_by_name() {
        let dir = tempfile::tempdir().unwrap();
        let moved = dir.path().join("archive").join("smoke");
        std::fs::create_dir_all(&moved).unwrap();
        let mut document = Document::default();
        document.set_scenes(vec![scene_with(MediaSource::ImageSequence {
            path: "/gone/smoke".into(),
            frame_rate: 12.0,
        })]);
        assert!(document.is_sequence(Path::new("/gone/smoke")));
        assert_eq!(document.relink_missing(dir.path()), 1);
        assert_eq!(
            document.scenes()[0].sources()[0],
            MediaSource::ImageSequence {
                path: moved,
                frame_rate: 12.0
            }
        );
    }

    #[test]
    fn edits_are_undone_and_controller_moves_are_not() {
        let mut document = Document::default();
        assert!(!document.can_undo());
        let before = document.composition().clone();
        document.composition_mut().tempo = Bpm::new(90.0);
        document.commit(&before);
        // A controller move is not undone.
        let before = document.composition().clone();
        document.composition_mut().tempo = Bpm::new(100.0);
        document.commit_live(&before);
        assert!(document.can_undo());

        assert!(document.undo());
        assert!(!document.can_undo());
        assert!(document.redo());
    }

    #[test]
    fn close_edits_form_one_step() {
        let mut document = Document::default();
        for bpm in [91.0, 92.0, 93.0] {
            let before = document.composition().clone();
            document.composition_mut().tempo = Bpm::new(bpm);
            document.commit(&before);
        }
        assert!(document.undo());
        assert!(!document.can_undo());
        assert_eq!(document.composition().tempo, Composition::default().tempo);
    }

    #[test]
    fn save_without_a_file_asks_for_one() {
        let mut document = Document::default();
        assert!(!document.save().unwrap());
        assert_eq!(document.display_name(), "Sans titre");
    }

    #[test]
    fn a_project_keeps_its_scenes_through_save_and_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("spectacle.prism");
        let mut document = Document::default();
        document.set_scenes(vec![prism_core::vector::Scene::new("Façade")]);
        document.save_as(&path).unwrap();
        let (reopened, _) = Document::open(&path).unwrap();
        assert_eq!(reopened.scenes().len(), 1);
        assert_eq!(reopened.scenes()[0].name, "Façade");
    }

    fn scene_named(name: &str) -> Scene {
        Scene::new(name)
    }

    #[test]
    fn one_gesture_is_one_undo_step() {
        let mut document = Document::default();
        document.set_scenes(vec![scene_named("a")]);
        let start = document.scenes().to_vec();
        for name in ["b", "c", "d"] {
            let before = document.scenes().to_vec();
            document.scenes_mut()[0].name = name.into();
            document.commit_scenes(&before, true);
        }
        let now = document.scenes().to_vec();
        document.commit_scenes(&now, false);
        assert_eq!(document.scenes()[0].name, "d");
        assert!(document.undo_scenes());
        assert_eq!(
            document.scenes(),
            start.as_slice(),
            "the whole drag is undone at once"
        );
        assert!(!document.undo_scenes());
        assert!(document.redo_scenes());
        assert_eq!(document.scenes()[0].name, "d");
    }

    #[test]
    fn separate_commands_are_separate_steps_and_a_new_edit_clears_redo() {
        let mut document = Document::default();
        document.set_scenes(vec![scene_named("a")]);
        for name in ["b", "c"] {
            let before = document.scenes().to_vec();
            document.scenes_mut()[0].name = name.into();
            document.commit_scenes(&before, false);
        }
        assert!(document.undo_scenes());
        assert_eq!(document.scenes()[0].name, "b");
        assert!(document.can_redo_scenes());
        let before = document.scenes().to_vec();
        document.scenes_mut()[0].name = "e".into();
        document.commit_scenes(&before, false);
        assert!(!document.can_redo_scenes());
        assert!(document.undo_scenes() && document.undo_scenes());
        assert_eq!(document.scenes()[0].name, "a");
    }

    #[test]
    fn scene_edits_make_the_document_dirty_until_saved() {
        let dir = tempfile::tempdir().unwrap();
        let mut document = Document::default();
        document.set_scenes(vec![scene_named("a")]);
        assert!(document.is_dirty());
        document.save_as(&dir.path().join("p.prism")).unwrap();
        assert!(!document.is_dirty());
        let before = document.scenes().to_vec();
        document.scenes_mut()[0].name = "b".into();
        document.commit_scenes(&before, false);
        assert!(document.is_dirty());
    }
}
