//! The composition: what the project keeps apart from its vector scenes
//! (output format, tempo, mappings, stage, lighting and timeline).

use serde::{Deserialize, Serialize};

use crate::{Bpm, Effect, Lighting, Mapping, Stage, Timeline};

/// Largest width or height accepted for a composition, in pixels.
pub const MAX_DIMENSION: u32 = 16_384;

/// Size of the composition output, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Resolution {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

impl Resolution {
    /// 1920 × 1080.
    pub const HD_1080: Self = Self {
        width: 1920,
        height: 1080,
    };

    /// Whether both dimensions are within `1..=MAX_DIMENSION`.
    pub fn is_valid(self) -> bool {
        (1..=MAX_DIMENSION).contains(&self.width) && (1..=MAX_DIMENSION).contains(&self.height)
    }
}

/// Frame rate of the composition, as a fraction (for example 30000/1001).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FrameRate {
    /// Frames per `denominator` seconds.
    pub numerator: u32,
    /// Seconds per `numerator` frames.
    pub denominator: u32,
}

impl FrameRate {
    /// 60 frames per second.
    pub const FPS_60: Self = Self {
        numerator: 60,
        denominator: 1,
    };

    /// Whether both terms are positive.
    pub fn is_valid(self) -> bool {
        self.numerator > 0 && self.denominator > 0
    }

    /// Frames per second.
    pub fn as_f64(self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }
}

/// Error raised by an invalid edit of the composition.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    /// A dimension is zero or larger than [`MAX_DIMENSION`].
    #[error("resolution {}x{} is outside 1..={}", .0.width, .0.height, MAX_DIMENSION)]
    InvalidResolution(Resolution),
    /// A term of the frame rate is zero.
    #[error("frame rate {}/{} is not positive", .0.numerator, .0.denominator)]
    InvalidFrameRate(FrameRate),
    /// Loaded data breaks an invariant of the model.
    #[error("{0}")]
    Inconsistent(String),
}

/// What the project keeps apart from its scenes. Written to the project
/// file as `composition`; the layers, columns and crossfader that older
/// files hold there are ignored when reading.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "CompositionRepr")]
pub struct Composition {
    /// Name shown in the interface.
    pub name: String,
    resolution: Resolution,
    frame_rate: FrameRate,
    /// Tempo, for everything that follows the beat.
    pub tempo: Bpm,
    /// Effects applied to the image when no scene is shown.
    pub effects: Vec<Effect>,
    /// Controller messages and what they drive.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mappings: Vec<Mapping>,
    /// Screens and slices of the output.
    #[serde(skip_serializing_if = "Stage::is_empty")]
    pub stage: Stage,
    /// Fixtures fed from the image, over DMX.
    #[serde(skip_serializing_if = "Lighting::is_unused")]
    pub lighting: Lighting,
    /// Cues launched by the timecode.
    #[serde(skip_serializing_if = "Timeline::is_unused")]
    pub timeline: Timeline,
}

/// Unchecked form read from a file, validated by `TryFrom`.
#[derive(Deserialize)]
struct CompositionRepr {
    name: String,
    resolution: Resolution,
    frame_rate: FrameRate,
    #[serde(default)]
    tempo: Bpm,
    #[serde(default)]
    effects: Vec<Effect>,
    #[serde(default, deserialize_with = "crate::control::lenient_mappings")]
    mappings: Vec<Mapping>,
    #[serde(default)]
    stage: Stage,
    #[serde(default)]
    lighting: Lighting,
    #[serde(default)]
    timeline: Timeline,
}

impl TryFrom<CompositionRepr> for Composition {
    type Error = ModelError;

    fn try_from(repr: CompositionRepr) -> Result<Self, ModelError> {
        check_resolution(repr.resolution)?;
        check_frame_rate(repr.frame_rate)?;
        Ok(Self {
            name: repr.name,
            resolution: repr.resolution,
            frame_rate: repr.frame_rate,
            tempo: repr.tempo,
            effects: repr.effects,
            mappings: repr.mappings,
            stage: repr.stage,
            lighting: repr.lighting,
            timeline: repr.timeline,
        })
    }
}

impl Default for Composition {
    /// 1920 × 1080 at 60 fps.
    fn default() -> Self {
        Self::empty("Composition".into(), Resolution::HD_1080, FrameRate::FPS_60)
    }
}

impl Composition {
    /// Creates a composition of this format.
    pub fn new(
        name: impl Into<String>,
        resolution: Resolution,
        frame_rate: FrameRate,
    ) -> Result<Self, ModelError> {
        check_resolution(resolution)?;
        check_frame_rate(frame_rate)?;
        Ok(Self::empty(name.into(), resolution, frame_rate))
    }

    fn empty(name: String, resolution: Resolution, frame_rate: FrameRate) -> Self {
        Self {
            name,
            resolution,
            frame_rate,
            tempo: Bpm::DEFAULT,
            effects: Vec::new(),
            mappings: Vec::new(),
            stage: Stage::default(),
            lighting: Lighting::default(),
            timeline: Timeline::default(),
        }
    }

    /// Output size.
    pub fn resolution(&self) -> Resolution {
        self.resolution
    }

    /// Changes the output size.
    pub fn set_resolution(&mut self, resolution: Resolution) -> Result<(), ModelError> {
        check_resolution(resolution)?;
        self.resolution = resolution;
        Ok(())
    }

    /// Output frame rate.
    pub fn frame_rate(&self) -> FrameRate {
        self.frame_rate
    }

    /// Changes the output frame rate.
    pub fn set_frame_rate(&mut self, frame_rate: FrameRate) -> Result<(), ModelError> {
        check_frame_rate(frame_rate)?;
        self.frame_rate = frame_rate;
        Ok(())
    }

    /// Whether both compositions hold the same saved content.
    pub fn same_content(&self, other: &Self) -> bool {
        self.name == other.name
            && self.resolution == other.resolution
            && self.frame_rate == other.frame_rate
            && self.tempo == other.tempo
            && self.effects == other.effects
            && self.mappings == other.mappings
    }

    /// Every effect of the composition, mutable.
    pub fn all_effects_mut(&mut self) -> impl Iterator<Item = &mut Effect> {
        self.effects.iter_mut()
    }
}

fn check_resolution(resolution: Resolution) -> Result<(), ModelError> {
    if resolution.is_valid() {
        Ok(())
    } else {
        Err(ModelError::InvalidResolution(resolution))
    }
}

fn check_frame_rate(frame_rate: FrameRate) -> Result<(), ModelError> {
    if frame_rate.is_valid() {
        Ok(())
    } else {
        Err(ModelError::InvalidFrameRate(frame_rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_composition_is_1080p60() {
        let comp = Composition::default();
        assert_eq!(comp.resolution(), Resolution::HD_1080);
        assert_eq!(comp.frame_rate(), FrameRate::FPS_60);
    }

    #[test]
    fn rejects_invalid_format() {
        let zero = Resolution {
            width: 0,
            height: 1080,
        };
        assert_eq!(
            Composition::new("x", zero, FrameRate::FPS_60),
            Err(ModelError::InvalidResolution(zero))
        );
        let mut comp = Composition::default();
        let bad_rate = FrameRate {
            numerator: 60,
            denominator: 0,
        };
        assert_eq!(
            comp.set_frame_rate(bad_rate),
            Err(ModelError::InvalidFrameRate(bad_rate))
        );
        assert_eq!(comp.frame_rate(), FrameRate::FPS_60);
    }

    #[test]
    fn a_file_from_the_grid_era_still_reads_without_its_grid() {
        let json = r#"{
            "name": "old", "resolution": {"width": 1280, "height": 720},
            "frame_rate": {"numerator": 30, "denominator": 1},
            "columns": [{"id": 0, "name": "c"}], "layers": [], "next_id": 4,
            "crossfader": {"position": 0.5}, "tempo": 128.0,
            "mappings": [
                {"source": {"kind": "midi_note", "channel": 0, "note": 36},
                 "target": {"kind": "scene", "index": 2}},
                {"source": {"kind": "midi_note", "channel": 0, "note": 37},
                 "target": {"kind": "stop_all"}}
            ]
        }"#;
        let comp: Composition = serde_json::from_str(json).unwrap();
        assert_eq!(comp.resolution().width, 1280);
        assert_eq!(comp.tempo.get(), 128.0);
        assert_eq!(comp.mappings.len(), 1, "the grid mapping is dropped");
    }
}
