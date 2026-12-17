//! Prism control interface, drawn with egui.
//!
//! The [`ControlPanel`] owns the [`Document`] being edited: the vector
//! scenes (a drawing each, with its layers, effects and macros), the
//! scene bar, the tempo, the stage and outputs, project files and media
//! import. Each frame it returns [`Action`]s the application carries out:
//! commands for the engine, opening or closing the output, quitting. The
//! application sends the composition and the scenes to the engine whenever
//! [`Document::revision`] changes.
//!
//! Every egui context that draws the interface must first receive
//! [`apply_theme`]: it loads the fonts the interface uses.

mod dialogs;
mod document;
mod effects;
mod knob;
mod labels;
mod learn;
mod lighting;
mod macros;
mod menus;
mod objects3d;
mod panel;
mod plugins;
mod preferences;
mod random;
mod scene_settings;
mod shortcuts;
mod slider;
mod stage;
mod theme;
mod timecode;
mod vector;

pub use document::{Document, IMAGE_EXTENSIONS, VIDEO_EXTENSIONS, is_image, is_video};
pub use panel::{Action, AudioStatus, ControlPanel, FrameInfo, MidiStatus, Screen};
pub use preferences::{Layout, MAX_RECENT, Preferences};
pub use shortcuts::{SHORTCUT_GROUPS, Shortcut, ShortcutGroup};
pub use stage::StageFrame;
pub use theme::apply_theme;
/// Adds media files to a scene, one shape each: see the scene import.
pub use vector::import::import_into as import_media_into;

/// Message of an error and of all its causes.
pub(crate) fn describe(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(" : ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    message
}
