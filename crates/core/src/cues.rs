//! Cues on a timecode: what to launch when the timecode received passes
//! a given time.

use serde::{Deserialize, Serialize};

/// What a cue launches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CueTarget {
    /// Shows a vector scene, by its place in the scene bar (from 0).
    Scene {
        /// Index of the scene.
        index: usize,
    },
}

/// A time of the timecode and what to launch then.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    /// Seconds of timecode.
    pub at: f64,
    /// What to launch.
    pub target: CueTarget,
}

/// Longest step of the timecode between two looks still taken as playing
/// on: a longer step, or a step back, is a jump, which launches nothing.
pub const MAX_TIMECODE_STEP: f64 = 1.0;

/// Where the timecode comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimecodeSource {
    /// MIDI timecode (MTC) on the MIDI inputs listened to.
    #[default]
    Midi,
    /// Linear timecode (LTC) on the first channel of the audio input.
    Audio,
}

/// Cues launched by the timecode.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timeline {
    /// Whether the cues follow the timecode received.
    pub enabled: bool,
    /// Where the timecode comes from.
    pub source: TimecodeSource,
    /// The cues, in any order. A cue of an older file that aims at the
    /// clip grid is dropped when reading.
    #[serde(deserialize_with = "lenient_cues")]
    pub cues: Vec<Cue>,
}

fn lenient_cues<'de, D>(deserializer: D) -> Result<Vec<Cue>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let values = Vec::<serde_json::Value>::deserialize(deserializer)?;
    Ok(values
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
        .collect())
}

impl Timeline {
    /// Whether there is nothing to keep.
    pub fn is_unused(&self) -> bool {
        !self.enabled && self.cues.is_empty()
    }

    /// The cues passed when the timecode moves from `from` to `to`, in
    /// time order: those after `from` up to `to` included, when the
    /// timecode plays on; none on a jump.
    pub fn passed(&self, from: f64, to: f64) -> Vec<Cue> {
        if to <= from || to - from > MAX_TIMECODE_STEP {
            return Vec::new();
        }
        let mut passed: Vec<Cue> = self
            .cues
            .iter()
            .filter(|cue| cue.at > from && cue.at <= to)
            .copied()
            .collect();
        passed.sort_by(|a, b| a.at.total_cmp(&b.at));
        passed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_fire_once_when_passed_and_not_on_jumps() {
        let timeline = Timeline {
            enabled: true,
            source: TimecodeSource::Midi,
            cues: vec![
                Cue {
                    at: 10.0,
                    target: CueTarget::Scene { index: 0 },
                },
                Cue {
                    at: 9.5,
                    target: CueTarget::Scene { index: 1 },
                },
            ],
        };
        assert!(timeline.passed(9.0, 9.4).is_empty());
        let passed = timeline.passed(9.4, 10.0);
        assert_eq!(passed.len(), 2);
        assert_eq!(passed[0].at, 9.5);
        assert!(timeline.passed(10.0, 10.04).is_empty());
        // Jumps: back, or far ahead.
        assert!(timeline.passed(11.0, 9.6).is_empty());
        assert!(timeline.passed(0.0, 60.0).is_empty());
    }
}

#[cfg(test)]
mod legacy_tests {
    use super::*;

    #[test]
    fn cues_aimed_at_the_grid_are_dropped_when_reading() {
        let json = r#"{"enabled": true, "cues": [
            {"at": 1.0, "target": {"kind": "stop_all"}},
            {"at": 2.0, "target": {"kind": "scene", "index": 3}},
            {"at": 3.0, "target": {"kind": "column", "column": 0}}
        ]}"#;
        let timeline: Timeline = serde_json::from_str(json).unwrap();
        assert_eq!(timeline.cues.len(), 1);
        assert_eq!(timeline.cues[0].target, CueTarget::Scene { index: 3 });
    }
}
