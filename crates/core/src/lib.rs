//! Data model of a Prism project.
//!
//! A [`Project`] holds vector [`vector::Scene`]s (paths and groups painted with
//! colours, gradients and animated sources) and one [`Composition`]: the
//! output format, tempo, mappings, stage, lighting and timeline.
//!
//! This crate has no GPU, media or user interface dependency: it only holds
//! state, enforces its invariants and reads and writes project files.

#![forbid(unsafe_code)]

mod blend;
mod clip;
mod composition;
mod control;
mod cues;
mod effect;
mod lighting;
mod patch;
mod project;
mod stage;
mod value;
pub mod vector;
mod warp;

pub use blend::BlendMode;
pub use clip::{
    CUE_POINT_COUNT, DASHBOARD_SIZE, DEFAULT_SEQUENCE_RATE, Direction, LoopMode, MAX_SPEED,
    MediaSource, Playback,
};
pub use composition::{Composition, FrameRate, MAX_DIMENSION, ModelError, Resolution};
pub use control::{ControlSource, ControlTarget, EffectOwner, Mapping};
pub use cues::{Cue, CueTarget, MAX_TIMECODE_STEP, TimecodeSource, Timeline};
pub use effect::{
    Animation, BAND_COUNT, Band, Ease, Effect, Keyframe, Keys, MAX_KEYS, MIN_PERIOD, Moment,
    Period, Shape,
};
pub use lighting::{ColorOrder, DmxProtocol, Fixture, FixtureId, Lighting, MAX_FIXTURE_PIXELS};
pub use patch::{Link, Node, NodeId, NodeKind, Patch};
pub use project::{
    FILE_EXTENSION, FORMAT_VERSION, MissingMedia, Project, ProjectError, STAGE_EXTENSION,
    load_stage, save_stage,
};
pub use stage::{
    Area, EdgeBlend, Flip, MAX_MASK_POINTS, MAX_SCREEN_SIZE, Mask, MeshSource, Object3d, Point,
    Projector, Quad, Screen, ScreenId, Simulation, Slice, SliceId, Stage,
};
pub use value::{Bpm, MAX_BPM, MIN_BPM, Unit};
pub use warp::{Handles, MAX_WARP_CELLS, Warp, WarpCurve};
