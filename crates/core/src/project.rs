//! Project files: JSON persistence and missing media detection.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::vector::Scene;
use crate::{Clip, Composition, Slot, Stage};

/// Version of the project file format written by this build.
///
/// Increase it on every incompatible change, and keep reading older versions.
pub const FORMAT_VERSION: u32 = 2;

/// Oldest version of a *project* this build opens. Version 1 projects were
/// made of a grid of clips and have no vector scenes: they are refused with
/// a clear message rather than opened half-way. Stage files did not change
/// and keep reading every version.
pub const OLDEST_PROJECT_VERSION: u32 = 2;

/// File extension of project files.
pub const FILE_EXTENSION: &str = "prism";

/// File extension of stage files: screens and slices alone, to use the
/// setup of a venue in any project.
pub const STAGE_EXTENSION: &str = "prism-scene";

const GENERATOR: &str = concat!("Prism ", env!("CARGO_PKG_VERSION"));

/// Error raised while reading or writing a project file.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// The file could not be read or written.
    #[error("cannot access {}", path.display())]
    Io {
        /// File concerned.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: io::Error,
    },
    /// The content is not a valid project.
    #[error("invalid project file")]
    Format(#[from] serde_json::Error),
    /// The file has no `format_version` field.
    #[error("project file has no format version")]
    MissingVersion,
    /// The file is a project from before the vector mode.
    #[error(
        "ce projet date d'avant le mode vectoriel (format {found}) : Prism ne sait plus l'ouvrir. \
         Recréez-le dans l'éditeur vectoriel ; vos fichiers vidéo, eux, ne sont pas touchés"
    )]
    BeforeVectors {
        /// Version found in the file.
        found: u64,
    },
    /// The file was written by a newer version of Prism.
    #[error("project format version {found} is newer than supported version {supported}")]
    UnsupportedVersion {
        /// Version found in the file.
        found: u64,
        /// Highest version this build reads.
        supported: u32,
    },
}

/// A clip whose media file cannot be found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingMedia {
    /// Slot of the clip.
    pub slot: Slot,
    /// Path that does not exist.
    pub path: PathBuf,
}

/// A Prism project: the unit saved to and loaded from a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project {
    /// The composition of the project.
    pub composition: Composition,
    /// Vector scenes of the project, in the order of the scene bar.
    pub scenes: Vec<Scene>,
}

#[derive(Serialize)]
struct DocumentOut<'a> {
    format_version: u32,
    generator: &'a str,
    composition: &'a Composition,
    #[serde(skip_serializing_if = "<[Scene]>::is_empty")]
    scenes: &'a [Scene],
}

#[derive(Deserialize)]
struct DocumentIn {
    composition: Composition,
    #[serde(default)]
    scenes: Vec<Scene>,
}

impl Project {
    /// Creates a project around a composition.
    pub fn new(composition: Composition) -> Self {
        Self {
            composition,
            scenes: Vec::new(),
        }
    }

    /// Serializes the project to pretty-printed JSON. Media and effect file
    /// paths located inside `base_dir` are stored relative to it, with `/`
    /// separators.
    pub fn to_json(&self, base_dir: Option<&Path>) -> Result<String, ProjectError> {
        let mut composition = self.composition.clone();
        if let Some(base) = base_dir {
            for clip in composition.clips_mut() {
                map_media_path(clip, |path| relativize(path, base));
            }
            for effect in composition.all_effects_mut() {
                if let Some(file) = &mut effect.file {
                    *file = relativize(file, base);
                }
            }
            for object in composition.stage.objects_mut() {
                if let crate::MeshSource::File { path } = &mut object.mesh {
                    *path = relativize(path, base);
                }
            }
        }
        let mut scenes = self.scenes.clone();
        if let Some(base) = base_dir {
            for scene in &mut scenes {
                scene.map_paths(&|path| relativize(path, base));
            }
        }
        let document = DocumentOut {
            format_version: FORMAT_VERSION,
            generator: GENERATOR,
            composition: &composition,
            scenes: &scenes,
        };
        Ok(serde_json::to_string_pretty(&document)?)
    }

    /// Parses a project from JSON. Relative media and effect file paths are
    /// resolved against `base_dir`.
    pub fn from_json(json: &str, base_dir: Option<&Path>) -> Result<Self, ProjectError> {
        let value: serde_json::Value = serde_json::from_str(json)?;
        let version = value
            .get("format_version")
            .and_then(serde_json::Value::as_u64)
            .ok_or(ProjectError::MissingVersion)?;
        if version > u64::from(FORMAT_VERSION) {
            return Err(ProjectError::UnsupportedVersion {
                found: version,
                supported: FORMAT_VERSION,
            });
        }
        if version < u64::from(OLDEST_PROJECT_VERSION) {
            return Err(ProjectError::BeforeVectors { found: version });
        }
        let DocumentIn {
            mut composition,
            mut scenes,
        } = serde_json::from_value::<DocumentIn>(value)?;
        if let Some(base) = base_dir {
            for clip in composition.clips_mut() {
                map_media_path(clip, |path| resolve(path, base));
            }
            for effect in composition.all_effects_mut() {
                if let Some(file) = &mut effect.file {
                    *file = resolve(file, base);
                }
            }
            for object in composition.stage.objects_mut() {
                if let crate::MeshSource::File { path } = &mut object.mesh {
                    *path = resolve(path, base);
                }
            }
        }
        if let Some(base) = base_dir {
            for scene in &mut scenes {
                scene.map_paths(&|path| resolve(path, base));
            }
        }
        Ok(Self {
            composition,
            scenes,
        })
    }

    /// Writes the project to a file. The write is atomic: on failure, an
    /// existing file at `path` is left intact.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), ProjectError> {
        let path = absolute(path.as_ref())?;
        let json = self.to_json(path.parent())?;
        write_atomic(&path, json.as_bytes()).map_err(|source| ProjectError::Io { path, source })
    }

    /// Reads a project from a file.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ProjectError> {
        let path = absolute(path.as_ref())?;
        let json = fs::read_to_string(&path).map_err(|source| ProjectError::Io {
            path: path.clone(),
            source,
        })?;
        Self::from_json(&json, path.parent())
    }

    /// The scene at `index` of the scene bar.
    pub fn scene(&self, index: usize) -> Option<&Scene> {
        self.scenes.get(index)
    }

    /// Clips whose media file does not exist, in grid order.
    pub fn missing_media(&self) -> Vec<MissingMedia> {
        self.composition
            .clips()
            .filter_map(|(slot, clip)| {
                let path = clip.source.path()?;
                let exists = path.try_exists().unwrap_or(false);
                (!exists).then(|| MissingMedia {
                    slot,
                    path: path.to_path_buf(),
                })
            })
            .collect()
    }
}

#[derive(Serialize)]
struct StageOut<'a> {
    format_version: u32,
    generator: &'a str,
    stage: &'a Stage,
}

#[derive(Deserialize)]
struct StageIn {
    stage: Stage,
}

/// Reads the format version of a file, refusing newer ones.
fn check_version(value: &serde_json::Value) -> Result<(), ProjectError> {
    let version = value
        .get("format_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or(ProjectError::MissingVersion)?;
    if version > u64::from(FORMAT_VERSION) {
        return Err(ProjectError::UnsupportedVersion {
            found: version,
            supported: FORMAT_VERSION,
        });
    }
    Ok(())
}

/// Writes `stage` alone to a stage file, atomically.
pub fn save_stage(stage: &Stage, path: impl AsRef<Path>) -> Result<(), ProjectError> {
    let path = absolute(path.as_ref())?;
    let json = serde_json::to_string_pretty(&StageOut {
        format_version: FORMAT_VERSION,
        generator: GENERATOR,
        stage,
    })?;
    write_atomic(&path, json.as_bytes()).map_err(|source| ProjectError::Io { path, source })
}

/// Reads a stage file.
pub fn load_stage(path: impl AsRef<Path>) -> Result<Stage, ProjectError> {
    let path = absolute(path.as_ref())?;
    let json = fs::read_to_string(&path).map_err(|source| ProjectError::Io {
        path: path.clone(),
        source,
    })?;
    let value: serde_json::Value = serde_json::from_str(&json)?;
    check_version(&value)?;
    Ok(serde_json::from_value::<StageIn>(value)?.stage)
}

fn map_media_path(clip: &mut Clip, f: impl Fn(&Path) -> PathBuf) {
    if let Some(path) = clip.source.path_mut() {
        *path = f(path);
    }
}

/// Path relative to `base` when `path` is absolute and inside `base`,
/// otherwise `path` unchanged.
fn relativize(path: &Path, base: &Path) -> PathBuf {
    match path.strip_prefix(base) {
        Ok(relative) if path.is_absolute() => relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/")
            .into(),
        _ => path.to_path_buf(),
    }
}

fn resolve(path: &Path, base: &Path) -> PathBuf {
    if path.is_relative() && !path.has_root() {
        // Stored with `/` whatever the system: joined part by part, so the
        // path gets this system's separators.
        let mut resolved = base.to_path_buf();
        for part in path.to_string_lossy().split('/') {
            resolved.push(part);
        }
        resolved
    } else if path.is_relative() {
        // Rooted without a drive (Windows): on the drive of the base.
        base.join(path)
    } else {
        path.to_path_buf()
    }
}

fn absolute(path: &Path) -> Result<PathBuf, ProjectError> {
    std::path::absolute(path).map_err(|source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Writes to a temporary file in the same folder, then renames it over `path`.
pub(crate) fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
    let temporary = path.with_file_name(format!(".{}.tmp", file_name.to_string_lossy()));
    let result = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(contents)?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relativize_only_inside_base() {
        // Absolute paths need a drive on Windows.
        let root = if cfg!(windows) { "C:/" } else { "/" };
        let absolute = |path: &str| PathBuf::from(format!("{root}{path}"));
        let base = absolute("shows/tour");
        assert_eq!(
            relativize(&absolute("shows/tour/media/a.mov"), &base),
            PathBuf::from("media/a.mov")
        );
        assert_eq!(
            relativize(&absolute("Volumes/Media/b.mov"), &base),
            absolute("Volumes/Media/b.mov")
        );
        assert_eq!(
            relativize(Path::new("c.mov"), &base),
            PathBuf::from("c.mov")
        );
    }

    #[test]
    fn resolve_keeps_absolute_paths() {
        let root = if cfg!(windows) { "C:/" } else { "/" };
        let absolute = |path: &str| PathBuf::from(format!("{root}{path}"));
        let base = absolute("shows/tour");
        assert_eq!(
            resolve(Path::new("media/a.mov"), &base),
            base.join("media").join("a.mov")
        );
        assert_eq!(
            resolve(&absolute("Volumes/Media/b.mov"), &base),
            absolute("Volumes/Media/b.mov")
        );
    }
}
