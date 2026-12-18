//! The view of the work plane: how scene pixels map to screen points.

use egui::{Pos2, Rect, Vec2, pos2};
use prism_core::vector::Pos;

/// Smallest zoom: 1 %.
pub(crate) const MIN_ZOOM: f32 = 0.01;
/// Largest zoom: 6400 %.
pub(crate) const MAX_ZOOM: f32 = 64.0;

/// Zoom and offset of the work plane. A scene point `p` shows at
/// `origin + offset + p · zoom`, where `origin` is the top left corner of
/// the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View {
    pub(crate) zoom: f32,
    pub(crate) offset: Vec2,
}

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            offset: Vec2::ZERO,
        }
    }
}

impl View {
    pub(crate) fn to_screen(self, origin: Pos2, p: Pos) -> Pos2 {
        pos2(
            origin.x + self.offset.x + p.x * self.zoom,
            origin.y + self.offset.y + p.y * self.zoom,
        )
    }

    pub(crate) fn to_scene(self, origin: Pos2, s: Pos2) -> Pos {
        Pos::new(
            (s.x - origin.x - self.offset.x) / self.zoom,
            (s.y - origin.y - self.offset.y) / self.zoom,
        )
    }

    /// Shows the whole scene, centred, with a margin.
    pub(crate) fn fit(&mut self, canvas: Rect, size: (f32, f32)) {
        let margin = 0.92;
        let zoom = (canvas.width() / size.0.max(1.0)).min(canvas.height() / size.1.max(1.0));
        self.zoom = if zoom.is_finite() {
            (zoom * margin).clamp(MIN_ZOOM, MAX_ZOOM)
        } else {
            1.0
        };
        self.offset = Vec2::new(
            (canvas.width() - size.0 * self.zoom) / 2.0,
            (canvas.height() - size.1 * self.zoom) / 2.0,
        );
    }

    /// Multiplies the zoom by `factor`, keeping the scene point under `at`
    /// where it is.
    pub(crate) fn zoom_at(&mut self, origin: Pos2, at: Pos2, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let point = self.to_scene(origin, at);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.offset = Vec2::new(
            at.x - origin.x - point.x * self.zoom,
            at.y - origin.y - point.y * self.zoom,
        );
    }

    pub(crate) fn pan(&mut self, delta: Vec2) {
        if delta.x.is_finite() && delta.y.is_finite() {
            self.offset += delta;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: Pos2 = pos2(100.0, 50.0);

    #[test]
    fn screen_and_scene_are_inverse() {
        let view = View {
            zoom: 2.5,
            offset: Vec2::new(30.0, -10.0),
        };
        let p = Pos::new(12.0, 7.0);
        let back = view.to_scene(ORIGIN, view.to_screen(ORIGIN, p));
        assert!((back.x - p.x).abs() < 1e-4 && (back.y - p.y).abs() < 1e-4);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_cursor() {
        let mut view = View::default();
        let at = pos2(400.0, 300.0);
        let before = view.to_scene(ORIGIN, at);
        view.zoom_at(ORIGIN, at, 4.0);
        let after = view.to_scene(ORIGIN, at);
        assert!((before.x - after.x).abs() < 1e-3 && (before.y - after.y).abs() < 1e-3);
        assert_eq!(view.zoom, 4.0);
    }

    #[test]
    fn zoom_stays_in_range_and_finite() {
        let mut view = View::default();
        for _ in 0..40 {
            view.zoom_at(ORIGIN, pos2(0.0, 0.0), 2.0);
        }
        assert_eq!(view.zoom, MAX_ZOOM);
        for _ in 0..80 {
            view.zoom_at(ORIGIN, pos2(0.0, 0.0), 0.5);
        }
        assert_eq!(view.zoom, MIN_ZOOM);
        let saved = view;
        view.zoom_at(ORIGIN, pos2(0.0, 0.0), f32::NAN);
        view.zoom_at(ORIGIN, pos2(0.0, 0.0), -1.0);
        view.pan(Vec2::new(f32::INFINITY, 0.0));
        assert_eq!(view, saved);
    }

    #[test]
    fn fit_centres_the_scene_with_a_margin() {
        let canvas = Rect::from_min_size(ORIGIN, Vec2::new(1000.0, 500.0));
        let mut view = View::default();
        view.fit(canvas, (1920.0, 1080.0));
        assert!(view.zoom < 500.0 / 1080.0, "a margin is left");
        let left = view.offset.x;
        let right = canvas.width() - (view.offset.x + 1920.0 * view.zoom);
        assert!((left - right).abs() < 1e-2);
        view.fit(canvas, (0.0, 0.0));
        assert!(view.zoom.is_finite());
    }
}
