//! The splash image in motion: `assets/splash.svg`, drawn once by the
//! processor, grows into place over [`DURATION`] seconds.

use resvg::{tiny_skia, usvg};

/// The image, drawn by the author of Prism.
const SVG: &str = include_str!("../../../assets/splash.svg");

/// Length of the animation, in seconds.
pub const DURATION: f32 = 2.0;

/// Size of the image when it appears, as a part of its final size.
const FIRST_SCALE: f32 = 0.94;

/// Time the image takes to reach its size, in seconds.
const GROW: f32 = 0.7;

/// The image, ready to draw.
pub struct Art {
    tree: usvg::Tree,
}

impl Art {
    pub fn new() -> Result<Self, String> {
        let tree = usvg::Tree::from_str(SVG, &usvg::Options::default())
            .map_err(|error| format!("image de démarrage : {error}"))?;
        Ok(Self { tree })
    }

    /// The image `seconds` after the start, `opacity` from 0 to 1, as
    /// premultiplied RGBA pixels fitted in a square of `side` pixels.
    pub fn render(&self, seconds: f32, opacity: f32, side: u32) -> Option<tiny_skia::Pixmap> {
        let mut pixmap = tiny_skia::Pixmap::new(side, side)?;
        let size = self.tree.size();
        let scale = side as f32 / size.width().max(size.height()) * scale_at(seconds);
        let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(
            (side as f32 - size.width() * scale) / 2.0,
            (side as f32 - size.height() * scale) / 2.0,
        );
        resvg::render(&self.tree, transform, &mut pixmap.as_mut());
        if opacity < 1.0 {
            // Premultiplied pixels: every channel fades alike.
            let opacity = opacity.max(0.0);
            for byte in pixmap.data_mut() {
                *byte = (f32::from(*byte) * opacity).round() as u8;
            }
        }
        Some(pixmap)
    }
}

/// How large the image is at `seconds`: quick at first, then settling.
fn scale_at(seconds: f32) -> f32 {
    let left = 1.0 - (seconds / GROW).clamp(0.0, 1.0);
    1.0 - (1.0 - FIRST_SCALE) * left * left * left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_grows_into_place_and_stays() {
        let art = Art::new().unwrap();
        let first = art.render(0.0, 1.0, 128).unwrap();
        let settled = art.render(GROW, 1.0, 128).unwrap();
        let later = art.render(DURATION, 1.0, 128).unwrap();
        assert_ne!(first.data(), settled.data());
        assert_eq!(settled.data(), later.data());
        assert!((scale_at(0.0) - FIRST_SCALE).abs() < 1e-6);
        assert!((scale_at(GROW) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_faded_image_keeps_its_pixels_premultiplied() {
        let art = Art::new().unwrap();
        let none = art.render(GROW, 0.0, 64).unwrap();
        assert!(none.data().iter().all(|b| *b == 0));
        let half = art.render(GROW, 0.5, 64).unwrap();
        assert!(half.pixels().iter().all(|p| p.red() <= p.alpha()));
        assert!(half.pixels().iter().any(|p| p.alpha() > 0));
    }

    /// Writes the settled image to the file named by `PRISM_SPLASH_PNG`, to
    /// look at it.
    #[test]
    fn the_image_can_be_written_out() {
        if let Some(path) = std::env::var_os("PRISM_SPLASH_PNG") {
            let art = Art::new().unwrap();
            art.render(GROW, 1.0, 1024).unwrap().save_png(path).unwrap();
        }
    }
}
