//! The engine drawing a vector scene in place of the composition, frame by
//! frame.
//!
//! Needs a GPU; without one the tests print a notice and pass.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Instant;

use prism_core::vector::{Anchor, Appearance, Paint, Pos, Scene};
use prism_core::{Composition, FrameRate, Resolution};
use prism_engine::EngineState;
use prism_render::{Gpu, read_texture};

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

fn gpu() -> Option<Arc<Gpu>> {
    match Gpu::headless() {
        Ok(gpu) => Some(Arc::new(gpu)),
        Err(error) => {
            eprintln!("skipping engine test: {error}");
            None
        }
    }
}

fn composition() -> Composition {
    Composition::new(
        "c",
        Resolution {
            width: 32,
            height: 16,
        },
        FrameRate::FPS_60,
    )
    .unwrap()
}

/// A scene of 64 × 32 pixels with a red square over its left half.
fn scene() -> Scene {
    let mut scene = Scene::new("rouge");
    scene.resolution = Resolution {
        width: 64,
        height: 32,
    };
    let square = [(0.0, 0.0), (32.0, 0.0), (32.0, 32.0), (0.0, 32.0)]
        .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
        .to_vec();
    let id = scene.add_shape(None, "carré", square, true).unwrap();
    scene.find_mut(id).unwrap().appearance =
        Appearance::new(Some(Paint::Solid { color: RED }), None);
    scene
}

fn pixels(gpu: &Gpu, state: &EngineState) -> Vec<[f32; 4]> {
    read_texture(&gpu.device, &gpu.queue, state.program().texture()).unwrap()
}

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(p, q)| (p - q).abs() < 2e-3)
}

#[test]
fn a_scene_replaces_the_composition_image() {
    let Some(gpu) = gpu() else { return };
    let mut state = EngineState::new(Arc::clone(&gpu), composition());
    state.set_scenes(vec![scene()]);
    state.show_scene(Some(0));
    assert_eq!(state.shown_scene(), Some(0));
    state.tick(Instant::now());
    let image = pixels(&gpu, &state);
    let width = state.program().resolution().width as usize;
    assert!(
        near(image[8 * width + 8], RED),
        "{:?}",
        image[8 * width + 8]
    );
    assert!(near(image[8 * width + 56], [0.0; 4]));
}

#[test]
fn the_program_follows_the_scene_resolution() {
    let Some(gpu) = gpu() else { return };
    let mut state = EngineState::new(gpu, composition());
    state.set_scenes(vec![scene()]);
    state.show_scene(Some(0));
    assert_eq!(
        state.program().resolution(),
        Resolution {
            width: 64,
            height: 32
        }
    );
    state.show_scene(None);
    assert_eq!(
        state.program().resolution(),
        Resolution {
            width: 32,
            height: 16
        }
    );
}

#[test]
fn showing_no_scene_goes_back_to_the_composition() {
    let Some(gpu) = gpu() else { return };
    let mut state = EngineState::new(Arc::clone(&gpu), composition());
    state.set_scenes(vec![scene()]);
    state.show_scene(Some(0));
    state.tick(Instant::now());
    state.show_scene(None);
    state.tick(Instant::now());
    // An empty composition mixes to black, not to the red square.
    assert!(pixels(&gpu, &state).iter().all(|p| !near(*p, RED)));
}

#[test]
fn an_out_of_range_scene_index_shows_nothing_vector() {
    let Some(gpu) = gpu() else { return };
    let mut state = EngineState::new(gpu, composition());
    state.set_scenes(vec![scene()]);
    state.show_scene(Some(7));
    assert_eq!(state.shown_scene(), None);
    state.tick(Instant::now());
}

#[test]
fn removing_the_scenes_stops_showing_them() {
    let Some(gpu) = gpu() else { return };
    let mut state = EngineState::new(gpu, composition());
    state.set_scenes(vec![scene()]);
    state.show_scene(Some(0));
    state.set_scenes(Vec::new());
    assert_eq!(state.shown_scene(), None);
    state.tick(Instant::now());
}

#[test]
fn asking_for_a_scene_before_it_exists_shows_it_once_it_does() {
    let Some(gpu) = gpu() else { return };
    let mut state = EngineState::new(gpu, composition());
    state.show_scene(Some(0));
    assert_eq!(state.shown_scene(), None);
    state.set_scenes(vec![scene()]);
    assert_eq!(state.shown_scene(), Some(0));
}
