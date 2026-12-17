//! Small pictures of every generator, for the interface to choose from.
//!
//! The first call to [`generator_previews`] starts a thread of its own: it
//! opens a GPU, draws each generator of the catalog once, at its default
//! settings, and keeps the pictures as they come. The interface reads them
//! at each frame and shows the ones that are ready.

use std::sync::{Arc, Mutex, OnceLock};

use prism_core::Effect;
use prism_fx::{EffectChain, EffectRenderer, FrameTime, GENERATORS};
use prism_render::wgpu;
use prism_render::{Gpu, WORKING_FORMAT, pixels_texture, read_texture};

/// Width and height of a picture, in pixels.
pub const PREVIEW_SIZE: (u32, u32) = (128, 72);

/// Where in its animation a generator is drawn, in seconds: far enough in
/// for the ones that grow from nothing to show something.
const PREVIEW_TIME: f64 = 3.0;

/// Pictures per generator: the still, then the moments after it.
pub const PREVIEW_FRAMES: usize = 16;

/// Seconds of the animation between two pictures.
pub const PREVIEW_STEP: f64 = 0.125;

/// The picture of one generator.
#[derive(Clone, Debug)]
pub struct GeneratorPreview {
    /// Kind of the generator, as in the catalog.
    pub kind: &'static str,
    /// Width and height in pixels.
    pub size: (u32, u32),
    /// The still picture: pixels row by row from the top, 8-bit RGBA, over
    /// black. The first of `frames`.
    pub rgba: Vec<u8>,
    /// The picture then the moments that follow it, [`PREVIEW_STEP`]
    /// seconds apart, for showing the generator move.
    pub frames: Vec<Vec<u8>>,
}

#[derive(Default)]
struct Shared {
    done: Mutex<Vec<Arc<GeneratorPreview>>>,
    finished: Mutex<bool>,
}

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

/// The pictures drawn so far, in the order of the catalog, and whether the
/// last one is in. Starts drawing them on the first call. When no GPU can be
/// opened, the list stays empty and the answer is "finished".
pub fn generator_previews() -> (Vec<Arc<GeneratorPreview>>, bool) {
    let shared = SHARED.get_or_init(|| {
        let shared = Arc::new(Shared::default());
        let worker = Arc::clone(&shared);
        let started = std::thread::Builder::new()
            .name("generator previews".into())
            .spawn(move || {
                draw_all(&worker);
                if let Ok(mut finished) = worker.finished.lock() {
                    *finished = true;
                }
            });
        if started.is_err()
            && let Ok(mut finished) = shared.finished.lock()
        {
            *finished = true;
        }
        shared
    });
    let done = shared.done.lock().map(|d| d.clone()).unwrap_or_default();
    let finished = shared.finished.lock().map(|f| *f).unwrap_or(true);
    (done, finished)
}

fn draw_all(shared: &Shared) {
    let Ok(gpu) = Gpu::headless() else {
        return;
    };
    let renderer = EffectRenderer::new(&gpu.device);
    for info in GENERATORS {
        let Some(frames) = draw_one(&gpu, &renderer, info.kind) else {
            continue;
        };
        let Some(rgba) = frames.first().cloned() else {
            continue;
        };
        if let Ok(mut done) = shared.done.lock() {
            done.push(Arc::new(GeneratorPreview {
                kind: info.kind,
                size: PREVIEW_SIZE,
                rgba,
                frames,
            }));
        }
    }
}

fn draw_one(gpu: &Gpu, renderer: &EffectRenderer, kind: &str) -> Option<Vec<Vec<u8>>> {
    let (width, height) = PREVIEW_SIZE;
    let input = pixels_texture(&gpu.device, &gpu.queue, 1, 1, &[[0.0; 4]]);
    let input_view = input.create_view(&wgpu::TextureViewDescriptor::default());
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("generator preview"),
        size: wgpu::Extent3d {
            width,
            height,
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
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut effect = Effect::new(kind);
    if kind == prism_fx::TEXT_KIND {
        "Prism".clone_into(&mut effect.text);
    }
    let mut chain = EffectChain::default();
    // A generator with memory needs a few frames to fill its picture, then
    // the pictures follow one another in time.
    let warm_up = 8;
    let mut frames = Vec::with_capacity(PREVIEW_FRAMES);
    for step in 0..warm_up + PREVIEW_FRAMES {
        let seconds = if step < warm_up {
            PREVIEW_TIME + f64::from(step as u32) / 30.0
        } else {
            PREVIEW_TIME + (step - warm_up) as f64 * PREVIEW_STEP
        };
        let time = FrameTime {
            seconds,
            beat: seconds * 2.0,
            ..FrameTime::default()
        };
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("generator preview"),
            });
        let written = chain.apply_into(
            renderer,
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &[&effect],
            &input_view,
            PREVIEW_SIZE,
            time,
            &view,
        );
        gpu.queue.submit([encoder.finish()]);
        if !written {
            return None;
        }
        if step < warm_up {
            continue;
        }
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let pixels = read_texture(&gpu.device, &gpu.queue, &target).ok()?;
        frames.push(
            pixels
                .iter()
                .flat_map(|p| {
                    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
                    [byte(p[0]), byte(p[1]), byte(p[2]), 255]
                })
                .collect(),
        );
    }
    Some(frames)
}
