//! Scenes shown together: side by side on a canvas and stacked as layers,
//! with opacity, blend mode and clipping.
//!
//! Needs a GPU; without one the tests print a notice and pass.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Instant;

use prism_core::vector::{Anchor, Appearance, Paint, Pos, Scene};
use prism_core::{BlendMode, Composition, FrameRate, Resolution, Unit};
use prism_engine::EngineState;
use prism_render::{Gpu, read_texture};

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const NOTHING: [f32; 4] = [0.0; 4];

fn gpu() -> Option<Arc<Gpu>> {
    match Gpu::headless() {
        Ok(gpu) => Some(Arc::new(gpu)),
        Err(error) => {
            eprintln!("skipping engine test: {error}");
            None
        }
    }
}

fn state(gpu: Arc<Gpu>) -> EngineState {
    let composition = Composition::new(
        "c",
        Resolution {
            width: 32,
            height: 16,
        },
        FrameRate::FPS_60,
    )
    .unwrap();
    EngineState::new(gpu, composition)
}

/// A scene of 64 × 32 pixels with a square of `color` from `from` to `to`
/// across.
fn scene(color: [f32; 4], from: f32, to: f32) -> Scene {
    let mut scene = Scene::new("couleur");
    scene.resolution = Resolution {
        width: 64,
        height: 32,
    };
    let square = [(from, 0.0), (to, 0.0), (to, 32.0), (from, 32.0)]
        .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
        .to_vec();
    let id = scene.add_shape(None, "carré", square, true).unwrap();
    scene.find_mut(id).unwrap().appearance = Appearance::new(Some(Paint::Solid { color }), None);
    scene
}

fn pixel_at(gpu: &Gpu, state: &EngineState, x: usize, y: usize) -> [f32; 4] {
    let image = read_texture(&gpu.device, &gpu.queue, state.program().texture()).unwrap();
    image[y * state.program().resolution().width as usize + x]
}

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(p, q)| (p - q).abs() < 5e-3)
}

fn show(state: &mut EngineState, scenes: Vec<Scene>, main: usize, also: Vec<usize>) {
    state.set_scenes(scenes);
    state.show_scene(Some(main));
    state.show_also(also);
    state.tick(Instant::now());
}

#[test]
fn scenes_with_different_places_lie_side_by_side_on_one_canvas() {
    let Some(gpu) = gpu() else { return };
    let mut state = state(Arc::clone(&gpu));
    let left = scene(RED, 0.0, 32.0);
    let mut right = scene(GREEN, 0.0, 32.0);
    right.layer.x = 64;
    show(&mut state, vec![left, right], 0, vec![1]);
    assert_eq!(
        state.program().resolution(),
        Resolution {
            width: 128,
            height: 32
        }
    );
    assert!(near(pixel_at(&gpu, &state, 16, 16), RED));
    assert!(near(pixel_at(&gpu, &state, 48, 16), NOTHING));
    assert!(near(pixel_at(&gpu, &state, 64 + 16, 16), GREEN));
}

#[test]
fn a_scene_over_another_mixes_by_its_opacity() {
    let Some(gpu) = gpu() else { return };
    let mut state = state(Arc::clone(&gpu));
    let below = scene(RED, 0.0, 64.0);
    let mut above = scene(BLUE, 0.0, 64.0);
    above.layer.opacity = Unit::new(0.5);
    show(&mut state, vec![below, above], 1, vec![0]);
    assert_eq!(state.shown_scenes(), vec![0, 1], "the first is at the back");
    let got = pixel_at(&gpu, &state, 8, 8);
    assert!(near(got, [0.5, 0.0, 0.5, 1.0]), "{got:?}");
}

#[test]
fn the_blend_mode_of_a_scene_mixes_it_with_the_ones_below() {
    let Some(gpu) = gpu() else { return };
    let mut state = state(Arc::clone(&gpu));
    let below = scene(RED, 0.0, 64.0);
    let mut above = scene(GREEN, 0.0, 64.0);
    above.layer.blend_mode = BlendMode::Add;
    show(&mut state, vec![below, above], 0, vec![1]);
    let got = pixel_at(&gpu, &state, 8, 8);
    assert!(near(got, [1.0, 1.0, 0.0, 1.0]), "red plus green: {got:?}");
}

#[test]
fn a_clipped_scene_shows_only_where_the_scene_below_has_something() {
    let Some(gpu) = gpu() else { return };
    let mut state = state(Arc::clone(&gpu));
    let below = scene(RED, 0.0, 32.0);
    let mut above = scene(GREEN, 0.0, 64.0);
    above.layer.clip = true;
    show(&mut state, vec![below.clone(), above.clone()], 0, vec![1]);
    assert!(near(pixel_at(&gpu, &state, 16, 16), GREEN), "over the red");
    assert!(
        near(pixel_at(&gpu, &state, 48, 16), NOTHING),
        "nothing below, nothing shown"
    );
    // Not clipped, the green shows everywhere.
    above.layer.clip = false;
    show(&mut state, vec![below, above], 0, vec![1]);
    assert!(near(pixel_at(&gpu, &state, 48, 16), GREEN));
}

#[test]
fn a_single_scene_with_layer_settings_is_composited_too() {
    let Some(gpu) = gpu() else { return };
    let mut state = state(Arc::clone(&gpu));
    let mut only = scene(RED, 0.0, 64.0);
    only.layer.opacity = Unit::new(0.5);
    show(&mut state, vec![only], 0, vec![]);
    let got = pixel_at(&gpu, &state, 8, 8);
    assert!(near(got, [0.5, 0.0, 0.0, 0.5]), "half red: {got:?}");
}

#[test]
fn indices_past_the_last_scene_are_ignored_and_a_scene_counts_once() {
    let Some(gpu) = gpu() else { return };
    let mut state = state(gpu);
    show(
        &mut state,
        vec![scene(RED, 0.0, 64.0), scene(GREEN, 0.0, 64.0)],
        1,
        vec![1, 7, 0, 0],
    );
    assert_eq!(state.shown_scenes(), vec![0, 1]);
}

#[test]
fn changing_the_blend_mode_between_frames_keeps_the_scene_below_visible() {
    let Some(gpu) = gpu() else { return };
    let mut state = state(Arc::clone(&gpu));
    let below = scene(RED, 0.0, 32.0);
    let mut above = scene(GREEN, 32.0, 64.0);
    state.set_scenes(vec![below, above.clone()]);
    state.show_scene(Some(1));
    state.show_also(vec![0]);
    for mode in BlendMode::ALL {
        above.layer.blend_mode = mode;
        let below = scene(RED, 0.0, 32.0);
        state.set_scenes(vec![below, above.clone()]);
        state.show_scene(Some(1));
        state.show_also(vec![0]);
        state.tick(Instant::now());
        let got = pixel_at(&gpu, &state, 16, 16);
        assert!(near(got, RED), "{mode:?}: the red below stays: {got:?}");
        let got = pixel_at(&gpu, &state, 48, 16);
        assert!(near(got, GREEN), "{mode:?}: the green above shows: {got:?}");
    }
}
