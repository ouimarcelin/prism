//! GPU drawing of vector scenes.
//!
//! These tests need a GPU. Without one they print a notice and pass.

#![allow(clippy::unwrap_used)]

use prism_core::vector::{Anchor, Appearance, Gradient, ItemId, Paint, Pos, Scene};
use prism_core::{MediaSource, Resolution, Unit};
use prism_render::{Gpu, SceneLayer, VectorRenderer, WORKING_FORMAT, pixels_texture, read_texture};

const TOLERANCE: f32 = 2e-3;

fn gpu() -> Option<Gpu> {
    match Gpu::headless() {
        Ok(gpu) => Some(gpu),
        Err(error) => {
            eprintln!("skipping GPU test: {error}");
            None
        }
    }
}

fn target(gpu: &Gpu, size: Resolution) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("vector test"),
        size: wgpu::Extent3d {
            width: size.width,
            height: size.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: WORKING_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn draw(
    gpu: &Gpu,
    renderer: &mut VectorRenderer,
    scene: &Scene,
    size: Resolution,
) -> Vec<[f32; 4]> {
    draw_with(gpu, renderer, scene, &[], size)
}

fn draw_with(
    gpu: &Gpu,
    renderer: &mut VectorRenderer,
    scene: &Scene,
    images: &[(MediaSource, &wgpu::TextureView)],
    size: Resolution,
) -> Vec<[f32; 4]> {
    let texture = target(gpu, size);
    let view = texture.create_view(&Default::default());
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    renderer.encode(
        &gpu.device,
        &gpu.queue,
        &mut encoder,
        scene,
        images,
        &[],
        &view,
        size,
    );
    gpu.queue.submit([encoder.finish()]);
    read_texture(&gpu.device, &gpu.queue, &texture).unwrap()
}

const SIZE: Resolution = Resolution {
    width: 64,
    height: 64,
};

fn pixel(image: &[[f32; 4]], x: usize, y: usize) -> [f32; 4] {
    image[y * SIZE.width as usize + x]
}

fn close(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(p, q)| (p - q).abs() < TOLERANCE)
}

fn square(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Anchor> {
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
        .to_vec()
}

fn solid(color: [f32; 4]) -> Option<Paint> {
    Some(Paint::Solid { color })
}

fn add(
    scene: &mut Scene,
    anchors: Vec<Anchor>,
    fill: Option<Paint>,
    stroke: Option<Paint>,
) -> ItemId {
    let id = scene.add_shape(None, "s", anchors, true).unwrap();
    scene.find_mut(id).unwrap().appearance = Appearance::new(fill, stroke);
    id
}

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const WHITE: [f32; 4] = [1.0; 4];
const NOTHING: [f32; 4] = [0.0; 4];

#[test]
fn a_filled_square_shows_its_color_inside_and_nothing_outside() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Scene::new("s");
    add(&mut scene, square(10.0, 10.0, 30.0, 30.0), solid(RED), None);
    let image = draw(&gpu, &mut VectorRenderer::new(&gpu), &scene, SIZE);
    assert!(
        close(pixel(&image, 20, 20), RED),
        "{:?}",
        pixel(&image, 20, 20)
    );
    assert!(close(pixel(&image, 50, 50), NOTHING));
}

#[test]
fn half_opacity_gives_half_alpha() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Scene::new("s");
    let id = add(&mut scene, square(10.0, 10.0, 30.0, 30.0), solid(RED), None);
    scene.find_mut(id).unwrap().opacity = Unit::new(0.5);
    let image = draw(&gpu, &mut VectorRenderer::new(&gpu), &scene, SIZE);
    assert!(close(pixel(&image, 20, 20), [0.5, 0.0, 0.0, 0.5]));
}

#[test]
fn a_curve_covers_the_expected_points() {
    let Some(gpu) = gpu() else { return };
    let (cx, cy, r) = (32.0, 32.0, 20.0);
    let k = 0.552_284_8 * r;
    let circle = vec![
        Anchor::smooth(Pos::new(cx + r, cy), Pos::new(cx + r, cy + k)),
        Anchor::smooth(Pos::new(cx, cy + r), Pos::new(cx - k, cy + r)),
        Anchor::smooth(Pos::new(cx - r, cy), Pos::new(cx - r, cy - k)),
        Anchor::smooth(Pos::new(cx, cy - r), Pos::new(cx + k, cy - r)),
    ];
    let mut scene = Scene::new("s");
    add(&mut scene, circle, solid(RED), None);
    let image = draw(&gpu, &mut VectorRenderer::new(&gpu), &scene, SIZE);
    assert!(close(pixel(&image, 32, 32), RED));
    assert!(close(pixel(&image, 1, 1), NOTHING));
}

#[test]
fn stroke_is_drawn_over_the_fill() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Scene::new("s");
    let id = add(
        &mut scene,
        square(10.0, 10.0, 50.0, 50.0),
        solid(RED),
        solid(WHITE),
    );
    scene.find_mut(id).unwrap().appearance.stroke_style.width = 4.0;
    let image = draw(&gpu, &mut VectorRenderer::new(&gpu), &scene, SIZE);
    assert!(close(pixel(&image, 30, 30), RED));
    assert!(
        close(pixel(&image, 10, 30), WHITE),
        "{:?}",
        pixel(&image, 10, 30)
    );
}

#[test]
fn front_item_covers_back_item() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Scene::new("s");
    add(&mut scene, square(10.0, 10.0, 40.0, 40.0), solid(RED), None);
    add(
        &mut scene,
        square(25.0, 25.0, 55.0, 55.0),
        solid(GREEN),
        None,
    );
    let image = draw(&gpu, &mut VectorRenderer::new(&gpu), &scene, SIZE);
    assert!(close(pixel(&image, 32, 32), GREEN));
    assert!(close(pixel(&image, 15, 15), RED));
}

#[test]
fn empty_scene_clears_the_target() {
    let Some(gpu) = gpu() else { return };
    let mut renderer = VectorRenderer::new(&gpu);
    let mut full = Scene::new("s");
    add(&mut full, square(0.0, 0.0, 64.0, 64.0), solid(RED), None);
    let first = draw(&gpu, &mut renderer, &full, SIZE);
    assert!(close(pixel(&first, 32, 32), RED));
    let second = draw(&gpu, &mut renderer, &Scene::new("vide"), SIZE);
    assert!(second.iter().all(|p| close(*p, NOTHING)));
}

#[test]
fn one_by_one_resolution_does_not_panic() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Scene::new("s");
    add(
        &mut scene,
        square(-10.0, -10.0, 10.0, 10.0),
        solid(RED),
        None,
    );
    let size = Resolution {
        width: 1,
        height: 1,
    };
    let image = draw(&gpu, &mut VectorRenderer::new(&gpu), &scene, size);
    assert!(close(image[0], RED), "{:?}", image[0]);
}

#[test]
fn gradient_changes_across_the_shape() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Scene::new("s");
    let gradient = Paint::Gradient(Gradient {
        stops: vec![(0.0, [0.0, 0.0, 0.0, 1.0]), (1.0, WHITE)],
        angle: 0.0,
    });
    add(
        &mut scene,
        square(0.0, 0.0, 64.0, 64.0),
        Some(gradient),
        None,
    );
    let image = draw(&gpu, &mut VectorRenderer::new(&gpu), &scene, SIZE);
    let left = pixel(&image, 4, 32)[0];
    let right = pixel(&image, 60, 32)[0];
    assert!(left < 0.15 && right > 0.85, "{left} {right}");
}

fn camera(name: &str) -> MediaSource {
    MediaSource::Camera {
        id: name.to_owned(),
        name: name.to_owned(),
    }
}

#[test]
fn an_image_fill_is_stretched_over_the_shape_and_other_shapes_keep_their_colour() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Scene::new("s");
    let source = camera("a");
    let paint = Some(Paint::Source {
        source: source.clone(),
    });
    add(&mut scene, square(8.0, 8.0, 40.0, 40.0), paint, None);
    add(
        &mut scene,
        square(44.0, 44.0, 60.0, 60.0),
        solid(GREEN),
        None,
    );
    // Left half red, right half blue, premultiplied.
    let blue = [0.0, 0.0, 1.0, 1.0];
    let texture = pixels_texture(&gpu.device, &gpu.queue, 2, 1, &[RED, blue]);
    let view = texture.create_view(&Default::default());
    let image = draw_with(
        &gpu,
        &mut VectorRenderer::new(&gpu),
        &scene,
        &[(source, &view)],
        SIZE,
    );
    assert!(
        close(pixel(&image, 12, 24), RED),
        "{:?}",
        pixel(&image, 12, 24)
    );
    assert!(
        close(pixel(&image, 36, 24), blue),
        "{:?}",
        pixel(&image, 36, 24)
    );
    assert!(
        close(pixel(&image, 52, 52), GREEN),
        "plain colours still draw"
    );
}

#[test]
fn an_image_fill_follows_the_opacity_of_the_shape() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Scene::new("s");
    let source = camera("a");
    let id = add(
        &mut scene,
        square(0.0, 0.0, 64.0, 64.0),
        Some(Paint::Source {
            source: source.clone(),
        }),
        None,
    );
    scene.find_mut(id).unwrap().opacity = Unit::new(0.5);
    let texture = pixels_texture(&gpu.device, &gpu.queue, 1, 1, &[RED]);
    let view = texture.create_view(&Default::default());
    let image = draw_with(
        &gpu,
        &mut VectorRenderer::new(&gpu),
        &scene,
        &[(source, &view)],
        SIZE,
    );
    assert!(
        close(pixel(&image, 32, 32), [0.5, 0.0, 0.0, 0.5]),
        "{:?}",
        pixel(&image, 32, 32)
    );
}

#[test]
fn a_source_with_no_image_yet_draws_nothing_but_the_rest_goes_on() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Scene::new("s");
    let paint = Some(Paint::Source {
        source: camera("missing"),
    });
    add(&mut scene, square(0.0, 0.0, 30.0, 30.0), paint, None);
    add(&mut scene, square(34.0, 34.0, 60.0, 60.0), solid(RED), None);
    let image = draw(&gpu, &mut VectorRenderer::new(&gpu), &scene, SIZE);
    assert!(close(pixel(&image, 10, 10), NOTHING));
    assert!(close(pixel(&image, 50, 50), RED));
}

#[test]
fn a_group_image_is_spread_over_the_whole_group() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Scene::new("s");
    let source = camera("g");
    let a = add(&mut scene, square(0.0, 0.0, 20.0, 20.0), solid(GREEN), None);
    let b = add(
        &mut scene,
        square(40.0, 0.0, 60.0, 20.0),
        solid(GREEN),
        None,
    );
    let group = scene.group(&[a, b]).unwrap();
    scene.find_mut(group).unwrap().appearance = Appearance::new(
        Some(Paint::Source {
            source: source.clone(),
        }),
        None,
    );
    let blue = [0.0, 0.0, 1.0, 1.0];
    let texture = pixels_texture(&gpu.device, &gpu.queue, 2, 1, &[RED, blue]);
    let view = texture.create_view(&Default::default());
    let image = draw_with(
        &gpu,
        &mut VectorRenderer::new(&gpu),
        &scene,
        &[(source, &view)],
        SIZE,
    );
    assert!(
        close(pixel(&image, 10, 10), RED),
        "{:?}",
        pixel(&image, 10, 10)
    );
    assert!(
        close(pixel(&image, 50, 10), blue),
        "{:?}",
        pixel(&image, 50, 10)
    );
}

#[test]
fn two_layers_blend_the_front_scene_over_the_back_one_by_its_opacity() {
    let Some(gpu) = gpu() else { return };
    let mut back = Scene::new("back");
    add(&mut back, square(0.0, 0.0, 64.0, 64.0), solid(RED), None);
    let mut front = Scene::new("front");
    add(&mut front, square(0.0, 0.0, 32.0, 64.0), solid(GREEN), None);
    let mut renderer = VectorRenderer::new(&gpu);
    let texture = target(&gpu, SIZE);
    let view = texture.create_view(&Default::default());
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    let layers = [
        SceneLayer {
            scene: &back,
            fades: &[],
            opacity: 1.0,
        },
        SceneLayer {
            scene: &front,
            fades: &[],
            opacity: 0.25,
        },
    ];
    renderer.encode_layers(
        &gpu.device,
        &gpu.queue,
        &mut encoder,
        &layers,
        &[],
        &view,
        SIZE,
    );
    gpu.queue.submit([encoder.finish()]);
    let image = read_texture(&gpu.device, &gpu.queue, &texture).unwrap();
    // Left half: a quarter of green over red. Right half: red alone.
    assert!(
        close(pixel(&image, 10, 32), [0.75, 0.25, 0.0, 1.0]),
        "{:?}",
        pixel(&image, 10, 32)
    );
    assert!(close(pixel(&image, 50, 32), RED));
}

#[test]
fn a_blended_shape_mixes_with_what_is_below_and_shows_as_it_is_over_nothing() {
    use prism_core::BlendMode;
    let Some(gpu) = gpu() else { return };
    let below = [0.2, 0.4, 0.6];
    let top = [0.1, 0.3, 0.4];
    let channels = |f: fn(f32, f32) -> f32| {
        [
            f(below[0], top[0]),
            f(below[1], top[1]),
            f(below[2], top[2]),
        ]
    };
    let cases: [(BlendMode, [f32; 3]); 7] = [
        (BlendMode::Add, channels(|b, s| b + s)),
        (BlendMode::Multiply, channels(|b, s| b * s)),
        (BlendMode::Screen, channels(|b, s| b + s - b * s)),
        (BlendMode::Lighten, channels(f32::max)),
        (BlendMode::Darken, channels(f32::min)),
        (BlendMode::Subtract, channels(|b, s| (b - s).max(0.0))),
        (BlendMode::Exclusion, channels(|b, s| b + s - 2.0 * b * s)),
    ];
    let mut renderer = VectorRenderer::new(&gpu);
    for (mode, expected) in cases {
        let mut scene = Scene::new("s");
        add(
            &mut scene,
            square(0.0, 0.0, 30.0, 30.0),
            solid([below[0], below[1], below[2], 1.0]),
            None,
        );
        let id = add(
            &mut scene,
            square(20.0, 0.0, 50.0, 30.0),
            solid([top[0], top[1], top[2], 1.0]),
            None,
        );
        scene.find_mut(id).unwrap().blend_mode = mode;
        let image = draw(&gpu, &mut renderer, &scene, SIZE);
        let over = pixel(&image, 25, 10);
        assert!(
            close(over, [expected[0], expected[1], expected[2], 1.0]),
            "{mode:?} over the shape: {over:?}, expected {expected:?}"
        );
        let alone = pixel(&image, 40, 10);
        assert!(
            close(alone, [top[0], top[1], top[2], 1.0]),
            "{mode:?} over nothing shows as it is: {alone:?}"
        );
        assert!(close(
            pixel(&image, 10, 10),
            [below[0], below[1], below[2], 1.0]
        ));
    }
}
