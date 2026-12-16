//! Media dropped or imported into a scene: each file becomes a shape the
//! size of the drawing, painted with the video, still image or image
//! sequence. The shape can then be resized, masked by a group or moved like
//! any other.

use std::path::PathBuf;

use prism_core::vector::{Appearance, Paint, Pos, Scene, rectangle};
use prism_core::{DEFAULT_SEQUENCE_RATE, MediaSource};

use crate::document::{is_image, is_video};

/// The source a file stands for: a video or a still, or a folder as an
/// image sequence. Other files give nothing.
fn source_of(path: &std::path::Path) -> Option<MediaSource> {
    if path.is_dir() {
        Some(MediaSource::ImageSequence {
            path: path.to_path_buf(),
            frame_rate: DEFAULT_SEQUENCE_RATE,
        })
    } else if is_video(path) || is_image(path) {
        Some(MediaSource::File {
            path: path.to_path_buf(),
        })
    } else {
        None
    }
}

/// Adds to the top of `scene` one shape per recognised file of `files`, the
/// size of the drawing, painted with the media. Returns how many.
pub fn import_into(scene: &mut Scene, files: &[PathBuf]) -> usize {
    let size = Pos::new(
        scene.resolution.width as f32,
        scene.resolution.height as f32,
    );
    let mut added = 0;
    for file in files {
        let Some(source) = source_of(file) else {
            continue;
        };
        let name = file
            .file_stem()
            .map_or_else(|| "Média".to_owned(), |n| n.to_string_lossy().into_owned());
        let Ok(id) = scene.add_shape(None, &name, rectangle(Pos::new(0.0, 0.0), size), true) else {
            continue;
        };
        if let Some(item) = scene.find_mut(id) {
            item.appearance = Appearance::new(Some(Paint::Source { source }), None);
            added += 1;
        }
    }
    added
}

#[cfg(test)]
mod tests {
    use std::fs;

    use prism_core::Resolution;
    use prism_core::vector::{Paint, Scene};

    use super::import_into;

    #[test]
    fn each_media_file_becomes_a_shape_the_size_of_the_drawing() {
        let dir = tempfile::tempdir().unwrap();
        let video = dir.path().join("boucle.mp4");
        let text = dir.path().join("notes.txt");
        let frames = dir.path().join("images");
        fs::write(&video, b"").unwrap();
        fs::write(&text, b"").unwrap();
        fs::create_dir(&frames).unwrap();
        let mut scene = Scene::new("s");
        scene.resolution = Resolution {
            width: 640,
            height: 360,
        };
        let added = import_into(&mut scene, &[video, text, frames]);
        assert_eq!(added, 2, "the text file is ignored");
        assert_eq!(scene.items().len(), 2);
        assert_eq!(scene.items()[0].name, "boucle");
        let state = scene.items()[0].appearance.active_state();
        assert!(matches!(state.fill, Some(Paint::Source { .. })));
        assert!(state.stroke.is_none());
        assert_eq!(scene.sources().len(), 2, "both play");
    }

    #[test]
    fn nothing_recognised_adds_nothing() {
        let mut scene = Scene::new("s");
        assert_eq!(import_into(&mut scene, &["/absent/fichier.txt".into()]), 0);
        assert!(scene.items().is_empty());
    }
}
