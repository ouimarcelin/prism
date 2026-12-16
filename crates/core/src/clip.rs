//! Media sources and the playback settings of the streams that play them.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Effect, Unit};

/// Number of cue points available on each clip.
pub const CUE_POINT_COUNT: usize = 8;

/// Highest playback speed multiplier.
pub const MAX_SPEED: f32 = 10.0;

/// Sliders on the dashboard of a clip.
pub const DASHBOARD_SIZE: usize = 8;

/// Frame rate given to a new image sequence.
pub const DEFAULT_SEQUENCE_RATE: f64 = 30.0;

/// Where the frames of a stream come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MediaSource {
    /// A video or image file. Absolute in memory; stored relative to the
    /// project file when it sits in the project folder.
    File {
        /// Location of the file.
        path: PathBuf,
    },
    /// A folder of PNG images, played in name order.
    ImageSequence {
        /// Location of the folder.
        path: PathBuf,
        /// Images shown per second.
        frame_rate: f64,
    },
    /// An image drawn by the GPU, frame after frame, with no media file:
    /// a solid color, a gradient, lines… Its kind, settings and animations
    /// are those of an effect without input.
    Generator {
        /// What to draw and how.
        generator: Effect,
    },
    /// An image drawn by a graph of generators, effects and mixes.
    Patch {
        /// The graph.
        patch: crate::patch::Patch,
    },
    /// A camera of the computer (or a capture device seen as one), live.
    Camera {
        /// Identifier of the device, stable across restarts.
        id: String,
        /// Name of the device when it was chosen.
        name: String,
    },
    /// The image another application publishes over Syphon (macOS), live.
    Syphon {
        /// Application publishing.
        app: String,
        /// Name of its server.
        name: String,
    },
    /// An NDI® source of the network, live.
    Ndi {
        /// Full name of the source: `MACHINE (SOURCE)`.
        name: String,
    },
    /// The image another application publishes over Spout (Windows), live.
    Spout {
        /// Name of the sender.
        name: String,
    },
}

impl MediaSource {
    /// Path of the file or folder behind this source.
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::File { path } | Self::ImageSequence { path, .. } => Some(path),
            Self::Generator { .. }
            | Self::Patch { .. }
            | Self::Camera { .. }
            | Self::Syphon { .. }
            | Self::Ndi { .. }
            | Self::Spout { .. } => None,
        }
    }

    /// Mutable path of the file or folder behind this source.
    pub fn path_mut(&mut self) -> Option<&mut PathBuf> {
        match self {
            Self::File { path } | Self::ImageSequence { path, .. } => Some(path),
            Self::Generator { .. }
            | Self::Patch { .. }
            | Self::Camera { .. }
            | Self::Syphon { .. }
            | Self::Ndi { .. }
            | Self::Spout { .. } => None,
        }
    }

    /// Whether the frames come live from a device, without position or
    /// duration.
    pub fn is_live(&self) -> bool {
        matches!(
            self,
            Self::Camera { .. } | Self::Syphon { .. } | Self::Ndi { .. } | Self::Spout { .. }
        )
    }

    /// The generator, for a clip drawn by the GPU.
    pub fn generator(&self) -> Option<&Effect> {
        match self {
            Self::Generator { generator } => Some(generator),
            _ => None,
        }
    }

    /// The patch, for a clip drawn by a graph of nodes.
    pub fn patch(&self) -> Option<&crate::patch::Patch> {
        match self {
            Self::Patch { patch } => Some(patch),
            _ => None,
        }
    }

    /// The patch, mutable.
    pub fn patch_mut(&mut self) -> Option<&mut crate::patch::Patch> {
        match self {
            Self::Patch { patch } => Some(patch),
            _ => None,
        }
    }

    /// The generator, mutable.
    pub fn generator_mut(&mut self) -> Option<&mut Effect> {
        match self {
            Self::Generator { generator } => Some(generator),
            _ => None,
        }
    }

    /// Whether both sources play the same thing: the same file or folder,
    /// or generators of the same kind, whatever their settings.
    pub fn same_media(&self, other: &Self) -> bool {
        // A patch stays the same clip while its graph is edited.
        if self.patch().is_some() && other.patch().is_some() {
            return true;
        }
        match (self.generator(), other.generator()) {
            (Some(a), Some(b)) => a.kind == b.kind,
            (None, None) => self == other,
            _ => false,
        }
    }
}

/// Playback direction of a clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Plays forward.
    #[default]
    Forward,
    /// Plays backward.
    Backward,
    /// Jumps to a random frame on each step.
    Random,
    /// Holds the current frame.
    Paused,
}

/// What happens when playback reaches the in or out point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopMode {
    /// Jumps back to the other end and continues.
    #[default]
    Loop,
    /// Reverses direction.
    PingPong,
    /// Stops on the last frame.
    Once,
}

/// Playback settings of a clip. Times are in seconds from the media start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Playback {
    /// Playback direction.
    pub direction: Direction,
    /// Speed multiplier; see [`Playback::effective_speed`].
    pub speed: f32,
    /// Behavior at the in and out points.
    pub loop_mode: LoopMode,
    /// Start of the played range.
    pub in_point: f64,
    /// End of the played range; `None` means the end of the media.
    pub out_point: Option<f64>,
    /// Cue points, each one set or empty.
    pub cue_points: [Option<f64>; CUE_POINT_COUNT],
    /// Volume of the clip's sound; the opacity of its layer scales it too.
    pub volume: Unit,
    /// Seconds of timecode at which the start of the media plays: while a
    /// timecode is followed, the playhead stands where the timecode says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timecode_start: Option<f64>,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            direction: Direction::default(),
            speed: 1.0,
            loop_mode: LoopMode::default(),
            in_point: 0.0,
            out_point: None,
            cue_points: [None; CUE_POINT_COUNT],
            volume: Unit::ONE,
            timecode_start: None,
        }
    }
}

impl Playback {
    /// Speed clamped to `0.0..=MAX_SPEED`. NaN gives the normal speed `1.0`.
    pub fn effective_speed(&self) -> f32 {
        if self.speed.is_nan() {
            1.0
        } else {
            self.speed.clamp(0.0, MAX_SPEED)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generator(kind: &str) -> MediaSource {
        MediaSource::Generator {
            generator: Effect::new(kind),
        }
    }

    #[test]
    fn ndi_sources_are_live_and_saved_by_name() {
        let source = MediaSource::Ndi {
            name: "REGIE (Caméra 1)".into(),
        };
        assert!(source.is_live());
        assert_eq!(source.path(), None);
        let json = serde_json::to_value(&source).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "ndi", "name": "REGIE (Caméra 1)"})
        );
        assert_eq!(serde_json::from_value::<MediaSource>(json).unwrap(), source);
    }

    #[test]
    fn generators_have_no_file_and_keep_their_settings() {
        let mut source = generator("gradient");
        assert_eq!(source.path(), None);
        source.generator_mut().unwrap().set_param("angle", 45.0);
        let json = serde_json::to_string(&source).unwrap();
        let read: MediaSource = serde_json::from_str(&json).unwrap();
        assert_eq!(read, source);

        // Settings changed, same generator; another kind, another one.
        assert!(source.same_media(&generator("gradient")));
        assert!(!source.same_media(&generator("lines")));
        assert!(!source.same_media(&MediaSource::File {
            path: "/a.mov".into()
        }));
    }

    #[test]
    fn files_have_a_path() {
        let source = MediaSource::File {
            path: "/media/loops/tunnel_blue.mov".into(),
        };
        assert_eq!(
            source.path(),
            Some(Path::new("/media/loops/tunnel_blue.mov"))
        );
    }

    #[test]
    fn image_sequences_are_saved_with_their_rate() {
        let source = MediaSource::ImageSequence {
            path: "/media/smoke".into(),
            frame_rate: 24.0,
        };
        let json = serde_json::to_value(&source).unwrap();
        assert_eq!(json["kind"], "image_sequence");
        assert_eq!(json["frame_rate"], 24.0);
        let back: MediaSource = serde_json::from_value(json).unwrap();
        assert_eq!(back, source);
        assert_eq!(back.path(), Some(Path::new("/media/smoke")));
    }

    #[test]
    fn effective_speed_is_bounded() {
        let mut playback = Playback::default();
        assert_eq!(playback.effective_speed(), 1.0);
        playback.speed = -2.0;
        assert_eq!(playback.effective_speed(), 0.0);
        playback.speed = 100.0;
        assert_eq!(playback.effective_speed(), MAX_SPEED);
        playback.speed = f32::NAN;
        assert_eq!(playback.effective_speed(), 1.0);
    }

    #[test]
    fn missing_playback_fields_take_defaults() {
        let playback: Playback = serde_json::from_str(r#"{"speed":2.0}"#).unwrap();
        assert_eq!(playback.speed, 2.0);
        assert_eq!(playback.loop_mode, LoopMode::Loop);
        assert_eq!(playback.cue_points, [None; CUE_POINT_COUNT]);
    }
}
