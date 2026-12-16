//! How a shape looks: fill and stroke paints, grouped in switchable states.

use serde::{Deserialize, Serialize};

use super::VectorError;
use crate::clip::MediaSource;

/// An RGBA color, each channel from 0 to 1.
pub type Rgba = [f32; 4];

/// A color ramp across the shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    /// Color stops as `(position from 0 to 1, color)`, in position order.
    pub stops: Vec<(f32, Rgba)>,
    /// Direction of the ramp, in degrees, clockwise from left to right.
    pub angle: f32,
}

/// What fills a shape or its outline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Paint {
    /// One color.
    Solid {
        /// The color.
        color: Rgba,
    },
    /// A color ramp.
    Gradient(Gradient),
    /// An animated source: media file, generator, patch, camera…
    Source {
        /// The source.
        source: MediaSource,
    },
}

/// End of an open line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cap {
    /// Cut square at the end point.
    #[default]
    Butt,
    /// Half circle past the end point.
    Round,
    /// Half square past the end point.
    Square,
}

/// Corner where two segments of an outline meet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Join {
    /// Sharp corner.
    #[default]
    Miter,
    /// Rounded corner.
    Round,
    /// Cut corner.
    Bevel,
}

/// Shape of an outline, shared by every state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrokeStyle {
    /// Width in scene pixels.
    pub width: f32,
    /// End of open lines.
    #[serde(default)]
    pub cap: Cap,
    /// Corners.
    #[serde(default)]
    pub join: Join,
    /// Dash lengths, alternately drawn and skipped; empty is a plain line.
    #[serde(default)]
    pub dash: Vec<f32>,
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self {
            width: 2.0,
            cap: Cap::default(),
            join: Join::default(),
            dash: Vec::new(),
        }
    }
}

/// One look of a shape: what fills it and what draws its outline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// Name shown in the interface.
    pub name: String,
    /// Fill; `None` leaves the inside empty.
    pub fill: Option<Paint>,
    /// Outline paint; `None` draws no outline.
    pub stroke: Option<Paint>,
}

/// The looks of a shape and which one shows. Never empty; the active index
/// is always valid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "AppearanceRepr")]
pub struct Appearance {
    states: Vec<State>,
    active: usize,
    /// Shape of the outline, whatever the state.
    pub stroke_style: StrokeStyle,
}

#[derive(Deserialize)]
struct AppearanceRepr {
    states: Vec<State>,
    active: usize,
    #[serde(default)]
    stroke_style: StrokeStyle,
}

fn rgba_finite(color: &Rgba) -> bool {
    color.iter().all(|c| c.is_finite())
}

fn paint_finite(paint: &Paint) -> bool {
    match paint {
        Paint::Solid { color } => rgba_finite(color),
        Paint::Gradient(g) => {
            g.angle.is_finite()
                && g.stops
                    .iter()
                    .all(|(at, c)| at.is_finite() && rgba_finite(c))
        }
        Paint::Source { .. } => true,
    }
}

impl TryFrom<AppearanceRepr> for Appearance {
    type Error = VectorError;

    fn try_from(repr: AppearanceRepr) -> Result<Self, VectorError> {
        if repr.states.is_empty() {
            return Err(VectorError::NoState);
        }
        if repr.active >= repr.states.len() {
            return Err(VectorError::StateOutOfRange {
                index: repr.active,
                len: repr.states.len(),
            });
        }
        let style = &repr.stroke_style;
        let finite = style.width.is_finite()
            && style.dash.iter().all(|d| d.is_finite())
            && repr
                .states
                .iter()
                .flat_map(|s| s.fill.iter().chain(s.stroke.iter()))
                .all(paint_finite);
        if !finite {
            return Err(VectorError::NotFinite);
        }
        Ok(Self {
            states: repr.states,
            active: repr.active,
            stroke_style: repr.stroke_style,
        })
    }
}

impl Appearance {
    /// An appearance with one state, named "État 1", active.
    pub fn new(fill: Option<Paint>, stroke: Option<Paint>) -> Self {
        Self {
            states: vec![State {
                name: "État 1".to_owned(),
                fill,
                stroke,
            }],
            active: 0,
            stroke_style: StrokeStyle::default(),
        }
    }

    /// Every state, in order.
    pub fn states(&self) -> &[State] {
        &self.states
    }

    /// Index of the state showing.
    pub fn active(&self) -> usize {
        self.active
    }

    /// Every state, for editing names and paints.
    pub fn states_mut(&mut self) -> &mut [State] {
        &mut self.states
    }

    /// The state showing.
    pub fn active_state(&self) -> &State {
        &self.states[self.active]
    }

    /// The state showing, for editing.
    pub fn active_state_mut(&mut self) -> &mut State {
        &mut self.states[self.active]
    }

    /// Shows the state at `index`.
    ///
    /// # Errors
    ///
    /// [`VectorError::StateOutOfRange`] when there is no such state.
    pub fn set_active(&mut self, index: usize) -> Result<(), VectorError> {
        if index >= self.states.len() {
            return Err(VectorError::StateOutOfRange {
                index,
                len: self.states.len(),
            });
        }
        self.active = index;
        Ok(())
    }

    /// Adds a state at the end and returns its index.
    pub fn add_state(&mut self, state: State) -> usize {
        self.states.push(state);
        self.states.len() - 1
    }

    /// Removes the state at `index`. The state showing stays the same, unless
    /// it is the one removed: its neighbour shows then.
    ///
    /// # Errors
    ///
    /// [`VectorError::NoState`] for the last state,
    /// [`VectorError::StateOutOfRange`] when there is no such state.
    pub fn remove_state(&mut self, index: usize) -> Result<(), VectorError> {
        if index >= self.states.len() {
            return Err(VectorError::StateOutOfRange {
                index,
                len: self.states.len(),
            });
        }
        if self.states.len() == 1 {
            return Err(VectorError::NoState);
        }
        self.states.remove(index);
        if index < self.active {
            self.active -= 1;
        }
        self.active = self.active.min(self.states.len() - 1);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::MediaSource;

    fn named(name: &str) -> State {
        State {
            name: name.into(),
            fill: Some(Paint::Solid {
                color: [1.0, 0.0, 0.0, 1.0],
            }),
            stroke: None,
        }
    }

    fn three() -> Appearance {
        let mut a = Appearance::new(None, None);
        a.add_state(named("B"));
        a.add_state(named("C"));
        a
    }

    #[test]
    fn new_appearance_has_one_state_and_it_is_active() {
        let a = Appearance::new(Some(Paint::Solid { color: [0.0; 4] }), None);
        assert_eq!((a.states().len(), a.active()), (1, 0));
        assert_eq!(
            a.active_state().fill,
            Some(Paint::Solid { color: [0.0; 4] })
        );
    }

    #[test]
    fn set_active_out_of_range_is_an_error() {
        let mut a = Appearance::new(None, None);
        assert_eq!(
            a.set_active(3),
            Err(VectorError::StateOutOfRange { index: 3, len: 1 })
        );
        assert_eq!(a.active(), 0);
    }

    #[test]
    fn removing_the_last_state_is_refused() {
        let mut a = Appearance::new(None, None);
        assert_eq!(a.remove_state(0), Err(VectorError::NoState));
        assert_eq!(a.states().len(), 1);
    }

    #[test]
    fn removing_a_state_before_the_active_one_keeps_the_same_state_active() {
        let mut a = three();
        a.set_active(2).unwrap();
        a.remove_state(0).unwrap();
        assert_eq!((a.active(), a.active_state().name.as_str()), (1, "C"));
    }

    #[test]
    fn removing_the_active_state_selects_a_neighbour() {
        let mut a = three();
        a.set_active(1).unwrap();
        a.remove_state(1).unwrap();
        assert_eq!((a.active(), a.active_state().name.as_str()), (1, "C"));
        a.remove_state(1).unwrap();
        assert_eq!(a.active(), 0);
    }

    #[test]
    fn paint_round_trips_through_json() {
        let paints = [
            Paint::Solid {
                color: [0.1, 0.2, 0.3, 1.0],
            },
            Paint::Gradient(Gradient {
                stops: vec![(0.0, [0.0, 0.0, 0.0, 1.0]), (1.0, [1.0; 4])],
                angle: 45.0,
            }),
            Paint::Source {
                source: MediaSource::File {
                    path: "movie.mov".into(),
                },
            },
        ];
        for paint in paints {
            let json = serde_json::to_string(&paint).unwrap();
            assert_eq!(serde_json::from_str::<Paint>(&json).unwrap(), paint);
        }
    }

    #[test]
    fn loading_rejects_an_active_state_out_of_range() {
        let a = three();
        let json = serde_json::to_string(&a)
            .unwrap()
            .replace("\"active\":0", "\"active\":9");
        assert!(serde_json::from_str::<Appearance>(&json).is_err());
    }

    #[test]
    fn loading_rejects_a_non_finite_stroke_width() {
        let mut a = Appearance::new(None, None);
        a.stroke_style.width = f32::NAN;
        let json = serde_json::to_string(&a).unwrap();
        assert!(serde_json::from_str::<Appearance>(&json).is_err());
    }
}
