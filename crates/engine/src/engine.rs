//! The render thread: plays the clips of a composition, mixes them and keeps
//! the program image up to date, at the composition frame rate.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use prism_audio::AudioLevels;
use prism_clock::BeatClock;
use prism_core::vector::{ItemId, Scene};
use prism_core::{Composition, Effect, Resolution, ScreenId, Unit};
use prism_fx::{EffectChain, EffectRenderer, FrameTime};

use crate::fills::SceneFills;
use prism_render::{
    ClipRenderer, Compositor, FrameUploader, Gpu, LayerInput, LayerTarget, SceneLayer,
    ScreenTarget, SimulatedScreen, SimulationRenderer, StageRenderer, StateFade, VectorRenderer,
    WORKING_FORMAT, solid_color_texture, wgpu,
};

use crate::lighting::LightingOutput;
use crate::random::Random;
use crate::status::{EngineStatus, FrameSteps, Hitch};

/// A destination of the program image: a window, later a network stream.
///
/// The render thread calls [`Output::present`] after every frame, so it must
/// not wait long: skip the frame rather than block when the destination is
/// not ready.
pub trait Output: Send {
    /// Shows `program`.
    fn present(&mut self, gpu: &Gpu, program: &ProgramOutput);

    /// Shows one of `images`: the program, unless the output shows a screen
    /// of the stage.
    fn present_images(&mut self, gpu: &Gpu, images: &OutputImages<'_>) {
        self.present(gpu, images.program());
    }
}

/// The images of a frame an output may show: the program and the screens
/// of the stage.
pub struct OutputImages<'a> {
    program: &'a ProgramOutput,
    screens: &'a [(ScreenId, Arc<ProgramOutput>)],
}

impl<'a> OutputImages<'a> {
    /// The program image.
    pub fn program(&self) -> &'a ProgramOutput {
        self.program
    }

    /// The image of the screen `id`, drawn from the program this frame.
    pub fn screen(&self, id: ScreenId) -> Option<&'a ProgramOutput> {
        self.screens
            .iter()
            .find(|(screen, _)| *screen == id)
            .map(|(_, image)| &**image)
    }
}

/// Instruction sent to the render thread.
pub enum Command {
    /// Plays this composition's format, tempo, stage and lighting from now
    /// on.
    SetComposition(Box<Composition>),
    /// Replaces the vector scenes of the project. A scene shown stays shown
    /// when it still exists.
    SetScenes(Vec<Scene>),
    /// Shows the scene at this index, or an empty image for `None`. An
    /// index past the last scene counts as `None`.
    ShowScene(Option<usize>),
    /// Shows these scenes too, with the one of [`Command::ShowScene`]: the
    /// scenes shown together are stacked in the order of the project, the
    /// first at the back, each as its layer settings say. Indices past the
    /// last scene are ignored.
    ShowAlso(Vec<usize>),
    /// Presents the program to `output` after every frame, from now on.
    AddOutput {
        /// Identifier chosen by the caller, to remove the output later.
        id: u64,
        /// The destination.
        output: Box<dyn Output>,
    },
    /// Stops presenting to an output and drops it.
    RemoveOutput {
        /// Identifier given to [`Command::AddOutput`].
        id: u64,
    },
    /// A tap of the tap tempo: from `at` on, the tempo is `bpm` and a beat
    /// falls at `at`. Set the same tempo in the composition.
    Tap {
        /// Instant of the tap.
        at: Instant,
        /// Tempo measured from the taps, in beats per minute.
        bpm: f64,
    },
    /// Starts a bar at `at`.
    Resync {
        /// Instant of the first beat of the bar.
        at: Instant,
    },
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SetComposition(_) => f.write_str("SetComposition"),
            Self::SetScenes(scenes) => write!(f, "SetScenes({})", scenes.len()),
            Self::ShowScene(index) => write!(f, "ShowScene({index:?})"),
            Self::ShowAlso(indices) => write!(f, "ShowAlso({indices:?})"),
            Self::AddOutput { id, .. } => write!(f, "AddOutput({id})"),
            Self::RemoveOutput { id } => write!(f, "RemoveOutput({id})"),
            Self::Tap { bpm, .. } => write!(f, "Tap({bpm} BPM)"),
            Self::Resync { .. } => f.write_str("Resync"),
        }
    }
}

/// The mixed image of the composition, refreshed after every frame.
///
/// Readers sample it at any time: the GPU runs work in submission order,
/// so a reader sees a complete frame, never one being mixed.
#[derive(Debug)]
pub struct ProgramOutput {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    resolution: Resolution,
}

impl ProgramOutput {
    pub(crate) fn new(device: &wgpu::Device, resolution: Resolution) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("program"),
            size: wgpu::Extent3d {
                width: resolution.width,
                height: resolution.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: WORKING_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            texture,
            view,
            resolution,
        }
    }

    /// Program texture ([`WORKING_FORMAT`], premultiplied, display space).
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    /// View of the program texture.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// Size of the program image.
    pub fn resolution(&self) -> Resolution {
        self.resolution
    }
}

/// Frames rendered before intervals count, to leave out the start.
const WARMUP_FRAMES: u64 = 120;

/// Frames whose GPU work may be pending at once. When the GPU falls this
/// far behind, the render thread leaves it alone for a tick instead of
/// piling up frames, and the upload buffers they hold.
const MAX_FRAMES_IN_FLIGHT: u64 = 3;

/// Progress of the GPU, updated by completion callbacks on whichever thread
/// polls the device.
#[derive(Default)]
struct GpuProgress {
    /// Frames whose GPU work is finished.
    completed: AtomicU64,
    /// Longest time between the submission of a frame and the moment its
    /// work was seen finished, in microseconds, after the start.
    worst_latency_us: AtomicU64,
}

/// Frame-rate statistics over a sliding second.
struct Stats {
    frames: u64,
    late_ticks: u64,
    window_start: Option<Instant>,
    window_frames: u32,
    fps: f64,
    frame_time_ms: f64,
    previous: Option<Instant>,
    worst_interval_ms: f64,
    hitches: u64,
    worst_work_ms: f64,
    last_steps: FrameSteps,
    worst_steps: FrameSteps,
    last_hitch: Option<Hitch>,
    real_time: bool,
    gpu_skips: u64,
}

/// A scene fading out while the next one fades in over it.
struct Leaving {
    scene: Scene,
    started: Instant,
    /// How long the change takes, in milliseconds.
    millis: u32,
}

impl Leaving {
    /// How far the change has gone, from 0 to 1.
    fn progress(&self) -> f32 {
        (self.started.elapsed().as_secs_f32() * 1000.0 / self.millis.max(1) as f32).min(1.0)
    }
}

/// An item of a scene changing state.
struct RunningFade {
    scene: usize,
    item: ItemId,
    /// Index of the state being left.
    from: usize,
    started: Instant,
}

/// Everything the render thread owns. Driven by [`EngineState::tick`], so
/// tests can run it frame by frame without a thread.
pub struct EngineState {
    gpu: Arc<Gpu>,
    composition: Composition,
    /// Vector scenes of the project.
    scenes: Vec<Scene>,
    /// Scene the interface asked for, which may not exist (yet).
    wanted: Option<usize>,
    /// Scene drawn in place of the composition: the wanted one when it
    /// exists.
    shown: Option<usize>,
    /// Scenes shown with the one in place, stacked with it.
    also: Vec<usize>,
    /// Images of the scenes drawn one by one, while several are shown or
    /// one is placed as a layer.
    stack: StackImages,
    compositor: Option<Compositor>,
    clip: Option<ClipRenderer>,
    vector: VectorRenderer,
    /// Animated sources the scene on show paints with.
    fills: SceneFills,
    /// Items of the scenes changing state, fading from the old one.
    fades: Vec<RunningFade>,
    /// The scene being left, while the one now shown fades in.
    leaving: Option<Leaving>,
    uploader: FrameUploader,
    transparent: wgpu::TextureView,
    program: Arc<ProgramOutput>,
    /// Images of the screens of the stage, drawn after the program.
    screens: Vec<(ScreenId, Arc<ProgramOutput>)>,
    stage_renderer: StageRenderer,
    /// Rehearsal of overlapping projectors, while the stage asks for it.
    simulation: Option<Arc<ProgramOutput>>,
    simulation_renderer: SimulationRenderer,
    /// Colours of the fixtures, sent over DMX.
    lighting: LightingOutput,
    outputs: Vec<(u64, Box<dyn Output>)>,
    random: Random,
    fx: EffectRenderer,
    composition_effects: EffectChain,
    /// Image the scene is drawn into when it has effects.
    mix: Option<(Resolution, wgpu::TextureView)>,
    started: Instant,
    clock: BeatClock,
    beat: f64,
    last_tick: Option<Instant>,
    submitted: u64,
    gpu_progress: Arc<GpuProgress>,
    stats: Stats,
    audio: Arc<AudioLevels>,
}

impl EngineState {
    /// Prepares the GPU resources to play `composition`.
    pub fn new(gpu: Arc<Gpu>, composition: Composition) -> Self {
        let gpu_for_vector = Arc::clone(&gpu);
        let resolution = composition.resolution();
        let uploader = FrameUploader::new(&gpu.device, &gpu.queue);
        let transparent = solid_color_texture(&gpu.device, &gpu.queue, [0.0; 4])
            .create_view(&wgpu::TextureViewDescriptor::default());
        let program = Arc::new(ProgramOutput::new(&gpu.device, resolution));
        let fx = EffectRenderer::new(&gpu.device);
        let stage_renderer = StageRenderer::new(&gpu.device);
        let simulation_renderer = SimulationRenderer::new(&gpu.device);
        let lighting = LightingOutput::new(&gpu.device);
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |time| time.as_nanos() as u64);
        let mut state = Self {
            gpu,
            composition: Composition::default(),
            scenes: Vec::new(),
            wanted: None,
            shown: None,
            also: Vec::new(),
            stack: StackImages::default(),
            compositor: None,
            clip: None,
            vector: VectorRenderer::new(&gpu_for_vector),
            fills: SceneFills::default(),
            fades: Vec::new(),
            leaving: None,
            uploader,
            transparent,
            stage_renderer,
            simulation: None,
            simulation_renderer,
            lighting,
            program,
            screens: Vec::new(),
            outputs: Vec::new(),
            random: Random::new(seed),
            fx,
            composition_effects: EffectChain::default(),
            mix: None,
            started: Instant::now(),
            clock: BeatClock::new(composition.tempo.get(), Instant::now()),
            beat: 0.0,
            last_tick: None,
            submitted: 0,
            gpu_progress: Arc::default(),
            audio: Arc::default(),
            stats: Stats {
                frames: 0,
                late_ticks: 0,
                window_start: None,
                window_frames: 0,
                fps: 0.0,
                frame_time_ms: 0.0,
                previous: None,
                worst_interval_ms: 0.0,
                hitches: 0,
                worst_work_ms: 0.0,
                last_steps: FrameSteps::default(),
                worst_steps: FrameSteps::default(),
                last_hitch: None,
                real_time: false,
                gpu_skips: 0,
            },
        };
        state.set_composition(composition);
        state
    }

    /// Composition played.
    pub fn composition(&self) -> &Composition {
        &self.composition
    }

    /// Program image. Replaced when the composition resolution changes.
    pub fn program(&self) -> Arc<ProgramOutput> {
        Arc::clone(&self.program)
    }

    /// Levels of the sound that settings follow: whoever measures the
    /// sound writes them here.
    pub fn audio_levels(&self) -> Arc<AudioLevels> {
        Arc::clone(&self.audio)
    }

    /// Replaces the vector scenes. The scene shown stays shown while it
    /// exists.
    pub fn set_scenes(&mut self, scenes: Vec<Scene>) {
        let now = Instant::now();
        // An item whose state changed fades from the old one over the
        // transition time of its scene.
        for (index, scene) in scenes.iter().enumerate() {
            let Some(before) = self.scenes.get(index) else {
                continue;
            };
            if scene.transition_ms == 0 {
                continue;
            }
            for id in scene.all_ids() {
                let (Some(old), Some(new)) = (before.find(id), scene.find(id)) else {
                    continue;
                };
                let (from, to) = (old.appearance.active(), new.appearance.active());
                if from != to && old.appearance.states().len() == new.appearance.states().len() {
                    self.fades.retain(|f| !(f.scene == index && f.item == id));
                    self.fades.push(RunningFade {
                        scene: index,
                        item: id,
                        from,
                        started: now,
                    });
                }
            }
        }
        self.scenes = scenes;
        let scenes = &self.scenes;
        self.fades.retain(|f| f.scene < scenes.len());
        self.show_scene(self.wanted);
    }

    /// Shows the scene at `index` from the next frame, or the composition
    /// again for `None`. An index past the last scene counts as `None`.
    pub fn show_scene(&mut self, index: Option<usize>) {
        self.wanted = index;
        let next = index.filter(|&i| i < self.scenes.len());
        if next != self.shown {
            // Scene to scene, at the same size: the old one fades out
            // over the transition time of the new one. Anything else is
            // a cut.
            self.leaving = match (self.shown.and_then(|i| self.scenes.get(i)), next) {
                (Some(old), Some(new))
                    if self.scenes[new].transition_ms > 0
                        && old.resolution == self.scenes[new].resolution
                        && old.layer.is_plain()
                        && self.scenes[new].layer.is_plain() =>
                {
                    Some(Leaving {
                        scene: old.clone(),
                        started: Instant::now(),
                        millis: self.scenes[new].transition_ms,
                    })
                }
                _ => None,
            };
        }
        self.shown = next;
        self.follow_resolution();
    }

    /// Index of the scene shown in place of the composition.
    pub fn shown_scene(&self) -> Option<usize> {
        self.shown
    }

    /// Shows `indices` too, stacked with the scene shown.
    pub fn show_also(&mut self, indices: Vec<usize>) {
        self.also = indices;
        self.follow_resolution();
    }

    /// The scenes drawn, from the back to the front: the one shown and
    /// those shown with it, once each, in the order of the project.
    pub fn shown_scenes(&self) -> Vec<usize> {
        let mut all: Vec<usize> = self
            .shown
            .into_iter()
            .chain(self.also.iter().copied())
            .filter(|&i| i < self.scenes.len())
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Whether the scenes shown are drawn one by one and composited: more
    /// than one, or one with the settings of a layer.
    fn is_stacked(&self, shown: &[usize]) -> bool {
        shown.len() > 1
            || shown
                .first()
                .is_some_and(|&i| !self.scenes[i].layer.is_plain())
    }

    /// Size of the program image: the scenes' when some are shown, else the
    /// composition's. Scenes shown together share a canvas: the image holds
    /// all their places.
    fn follow_resolution(&mut self) {
        let shown = self.shown_scenes();
        let resolution = canvas(&self.scenes, &shown)
            .map_or_else(|| self.composition.resolution(), |(_, size)| size);
        if resolution != self.program.resolution() {
            self.program = Arc::new(ProgramOutput::new(&self.gpu.device, resolution));
        }
    }

    /// Plays `composition` from the next frame.
    pub fn set_composition(&mut self, composition: Composition) {
        let resolution = composition.resolution();
        if self.shown.is_none() && resolution != self.program.resolution() {
            self.program = Arc::new(ProgramOutput::new(&self.gpu.device, resolution));
        }
        let bpm = composition.tempo.get();
        if bpm != self.clock.bpm() {
            // From the last frame on, so the beat position does not jump.
            let time = self.last_tick.unwrap_or_else(Instant::now);
            self.clock.set_bpm(bpm, time);
        }
        self.composition = composition;
    }

    /// Applies a command.
    pub fn apply(&mut self, command: Command) {
        match command {
            Command::SetComposition(composition) => self.set_composition(*composition),
            Command::SetScenes(scenes) => self.set_scenes(scenes),
            Command::ShowScene(index) => self.show_scene(index),
            Command::ShowAlso(indices) => self.show_also(indices),
            Command::AddOutput { id, output } => {
                self.outputs.retain(|(existing, _)| *existing != id);
                self.outputs.push((id, output));
            }
            Command::RemoveOutput { id } => self.outputs.retain(|(existing, _)| *existing != id),
            Command::Tap { at, bpm } => {
                self.clock.set_bpm(bpm, at);
                self.clock.align_beat(at);
            }
            Command::Resync { at } => self.clock.restart_bar(at),
        }
    }

    /// Number of outputs presented after every frame.
    pub fn output_count(&self) -> usize {
        self.outputs.len()
    }

    /// Renders one frame at time `now`.
    pub fn tick(&mut self, now: Instant) {
        let started = Instant::now();
        let elapsed = self.last_tick.map_or(0.0, |last| {
            now.saturating_duration_since(last).as_secs_f64()
        });
        self.last_tick = Some(now);
        self.beat = self.clock.beat_at(now);
        let tick = 1.0 / self.composition.frame_rate().as_f64();

        // Fades that have run their time are over.
        let scenes = &self.scenes;
        self.fades.retain(|fade| {
            scenes.get(fade.scene).is_some_and(|scene| {
                fade.started.elapsed().as_millis() < u128::from(scene.transition_ms)
            })
        });
        // The sources of the vector scene on show play at its size.
        let active = self.shown_scenes();
        let stacked = self.is_stacked(&active);
        if stacked {
            self.leaving = None;
        }
        match active.is_empty() {
            false => {
                let launched = (
                    self.beat,
                    now.saturating_duration_since(self.started).as_secs_f64(),
                );
                if self.leaving.as_ref().is_some_and(|l| l.progress() >= 1.0) {
                    self.leaving = None;
                }
                // Every scene shown plays its sources, each once.
                let mut sources = Vec::new();
                for &index in &active {
                    for source in self.scenes[index].sources() {
                        if !sources.contains(&source) {
                            sources.push(source);
                        }
                    }
                }
                // The scene being left keeps playing until it is gone.
                if let Some(leaving) = &self.leaving {
                    for source in leaving.scene.sources() {
                        if !sources.contains(&source) {
                            sources.push(source);
                        }
                    }
                }
                self.fills.sync(&sources, launched);
                self.fills.advance(elapsed, tick, &mut self.random);
            }
            true => self.fills.clear(),
        }
        let played = Instant::now();

        // GPU: frame uploads and mixing into the program image, in one
        // submission. Finished frames, and the upload buffers they held, are
        // collected first, without waiting.
        let gpu = Arc::clone(&self.gpu);
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        let finished = self.gpu_progress.completed.load(Ordering::Acquire);
        if self.submitted.saturating_sub(finished) >= MAX_FRAMES_IN_FLIGHT {
            // No new image: the previous one stays on screen, and the next
            // image counts as a stutter.
            self.stats.gpu_skips += 1;
            return;
        }
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("engine frame"),
            });
        self.fills.upload(&gpu, &mut self.uploader, &mut encoder);
        self.uploader.finish(&encoder);

        let time = FrameTime {
            seconds: now.saturating_duration_since(self.started).as_secs_f64(),
            beat: self.beat,
            audio: self.audio.get(),
            ..FrameTime::default()
        };
        {
            let size = self.program.resolution();
            let mut time = time;
            // The settings that follow the macros read those of the scene
            // in front.
            if let Some(scene) = active.last().and_then(|&index| self.scenes.get(index)) {
                time.dashboard = scene.macros.map(Unit::get);
            }
            self.fills.draw(
                &self.fx,
                &gpu,
                &mut encoder,
                time,
                &self.transparent,
                (size.width, size.height),
            );
        }
        let uploaded = Instant::now();
        if stacked {
            self.draw_stack(&gpu, &mut encoder, time, &active);
        } else {
            // With effects on the composition, the layers are mixed into an
            // image of their own first.
            let shown = self.shown.and_then(|index| self.scenes.get(index));
            let composition_effects: Vec<&Effect> = match shown {
                Some(scene) => scene.effects.iter().collect(),
                None => self.composition.effects.iter().collect(),
            };
            let resolution = self.program.resolution();
            let mix = prism_fx::is_active(&composition_effects).then(|| {
                self.mix
                    .take()
                    .filter(|(size, _)| *size == resolution)
                    .unwrap_or_else(|| (resolution, mix_texture(&gpu.device, resolution)))
            });
            // The scene on show, or an empty image.
            let destination = mix.as_ref().map_or(&self.program.view, |(_, view)| view);
            let mut layers = Vec::with_capacity(2);
            let mut fades: Vec<StateFade> = Vec::new();
            if let Some(scene) = shown {
                fades = self
                    .fades
                    .iter()
                    .filter(|fade| Some(fade.scene) == self.shown)
                    .map(|fade| StateFade {
                        item: fade.item,
                        from: fade.from,
                        progress: if scene.transition_ms == 0 {
                            1.0
                        } else {
                            fade.started.elapsed().as_secs_f32() * 1000.0
                                / scene.transition_ms as f32
                        },
                    })
                    .collect();
            }
            if let Some(scene) = shown {
                let mut opacity = 1.0;
                if let Some(leaving) = &self.leaving {
                    layers.push(SceneLayer {
                        scene: &leaving.scene,
                        fades: &[],
                        opacity: 1.0,
                    });
                    opacity = leaving.progress();
                }
                layers.push(SceneLayer {
                    scene,
                    fades: &fades,
                    opacity,
                });
            }
            self.vector.encode_layers(
                &gpu.device,
                &gpu.queue,
                &mut encoder,
                &layers,
                &self.fills.images(),
                destination,
                resolution,
            );
            drop(layers);
            if let Some((_, view)) = &mix {
                // The effects of a scene follow its macros.
                let mut time = time;
                if let Some(scene) = shown {
                    time.dashboard = scene.macros.map(Unit::get);
                }
                self.composition_effects.apply_into(
                    &self.fx,
                    &gpu.device,
                    &gpu.queue,
                    &mut encoder,
                    &composition_effects,
                    view,
                    (resolution.width, resolution.height),
                    time,
                    &self.program.view,
                );
            }
            self.mix = mix;
        }
        self.draw_screens(&gpu, &mut encoder);
        self.lighting.sample(
            &gpu,
            &mut encoder,
            &self.program.view,
            &self.composition.lighting,
        );
        gpu.queue.submit([encoder.finish()]);
        self.lighting.send(&gpu, &self.composition.lighting);
        self.watch_gpu(&gpu);
        let submitted = Instant::now();

        let images = OutputImages {
            program: &self.program,
            screens: &self.screens,
        };
        for (_, output) in &mut self.outputs {
            output.present_images(&gpu, &images);
        }
        let steps = FrameSteps {
            playback_ms: milliseconds(played - started),
            upload_ms: milliseconds(uploaded - played),
            mix_ms: milliseconds(submitted - uploaded),
            present_ms: milliseconds(submitted.elapsed()),
        };
        self.update_stats(now, submitted - started, steps);
    }
}

impl EngineState {
    /// Records the drawing of the scenes `active`, back to front, as layers:
    /// each is drawn into an image of its own, at its place on the canvas,
    /// given its effects and clipped to the scene below if it says so, then
    /// the images are composited into the program with their opacity and
    /// blend mode.
    fn draw_stack(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        time: FrameTime,
        active: &[usize],
    ) {
        let resolution = self.program.resolution();
        let Some(((left, top), _)) = canvas(&self.scenes, active) else {
            return;
        };
        let size = (resolution.width, resolution.height);
        self.stack.prepare(&gpu.device, resolution, active.len());

        // Each scene into its own image.
        let fades: Vec<Vec<StateFade>> = active
            .iter()
            .map(|&index| {
                let scene = &self.scenes[index];
                self.fades
                    .iter()
                    .filter(|fade| fade.scene == index)
                    .map(|fade| StateFade {
                        item: fade.item,
                        from: fade.from,
                        progress: if scene.transition_ms == 0 {
                            1.0
                        } else {
                            fade.started.elapsed().as_secs_f32() * 1000.0
                                / scene.transition_ms as f32
                        },
                    })
                    .collect()
            })
            .collect();
        let layer_sets: Vec<[SceneLayer<'_>; 1]> = active
            .iter()
            .zip(&fades)
            .map(|(&index, fades)| {
                [SceneLayer {
                    scene: &self.scenes[index],
                    fades,
                    opacity: 1.0,
                }]
            })
            .collect();
        let targets: Vec<LayerTarget<'_>> = layer_sets
            .iter()
            .zip(active)
            .zip(&self.stack.slots)
            .map(|((layers, &index), slot)| {
                let layer = &self.scenes[index].layer;
                LayerTarget {
                    layers,
                    shift: [(layer.x - left) as f32, (layer.y - top) as f32],
                    view: &slot.drawn,
                }
            })
            .collect();
        self.vector.encode_targets(
            &gpu.device,
            &gpu.queue,
            encoder,
            &targets,
            &self.fills.images(),
            resolution,
        );
        drop(targets);
        drop(layer_sets);

        // The effects of each scene, on its own image, and the images the
        // clipping will need.
        let mut has_effects = Vec::with_capacity(active.len());
        for (slot, &index) in self.stack.slots.iter_mut().zip(active) {
            let scene = &self.scenes[index];
            let effects: Vec<&Effect> = scene.effects.iter().collect();
            let any = prism_fx::is_active(&effects);
            has_effects.push(any);
            if any {
                let StackSlot {
                    drawn,
                    with_effects,
                    chain,
                    ..
                } = slot;
                let target =
                    with_effects.get_or_insert_with(|| mix_texture(&gpu.device, resolution));
                // The effects of a scene follow its macros.
                let mut time = time;
                time.dashboard = scene.macros.map(Unit::get);
                chain.apply_into(
                    &self.fx,
                    &gpu.device,
                    &gpu.queue,
                    encoder,
                    &effects,
                    drawn,
                    size,
                    time,
                    target,
                );
            }
            if scene.layer.clip {
                slot.clipped
                    .get_or_insert_with(|| mix_texture(&gpu.device, resolution));
            }
        }
        let after_effects = |k: usize| -> &wgpu::TextureView {
            let slot = &self.stack.slots[k];
            match (&slot.with_effects, has_effects[k]) {
                (Some(view), true) => view,
                _ => &slot.drawn,
            }
        };

        // Clipping: a scene shows only where the scene below it, the first
        // one that is not clipped itself, has something drawn.
        let clip = &*self
            .clip
            .get_or_insert_with(|| ClipRenderer::new(&gpu.device));
        let mut base: Option<usize> = None;
        let mut finals: Vec<&wgpu::TextureView> = Vec::with_capacity(active.len());
        for (k, &index) in active.iter().enumerate() {
            let layer = &self.scenes[index].layer;
            match (layer.clip, base, &self.stack.slots[k].clipped) {
                (true, Some(below), Some(target)) => {
                    clip.encode(
                        &gpu.device,
                        encoder,
                        after_effects(k),
                        finals[below],
                        target,
                    );
                    finals.push(target);
                }
                _ => {
                    finals.push(after_effects(k));
                    base = Some(k);
                }
            }
        }

        let inputs: Vec<LayerInput<'_>> = active
            .iter()
            .zip(&finals)
            .map(|(&index, view)| {
                let layer = &self.scenes[index].layer;
                LayerInput::new(view, layer.opacity.get(), layer.blend_mode)
            })
            .collect();
        let compositor = self
            .compositor
            .get_or_insert_with(|| Compositor::new(&gpu.device, resolution).over_transparent());
        compositor.resize(resolution);
        compositor.encode(
            &gpu.device,
            &gpu.queue,
            encoder,
            &inputs,
            &self.program.view,
        );
    }

    /// Records the drawing of the screens of the stage from the program,
    /// after creating, resizing or dropping their images to match it.
    fn draw_screens(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder) {
        let stage = &self.composition.stage;
        self.screens.retain(|(id, image)| {
            stage.screen(*id).is_some_and(|screen| {
                let (width, height) = screen.size();
                image.resolution() == Resolution { width, height }
            })
        });
        for screen in stage.screens() {
            if !self.screens.iter().any(|(id, _)| *id == screen.id()) {
                let (width, height) = screen.size();
                self.screens.push((
                    screen.id(),
                    Arc::new(ProgramOutput::new(
                        &gpu.device,
                        Resolution { width, height },
                    )),
                ));
            }
        }
        if self.screens.is_empty() {
            self.simulation = None;
            return;
        }
        let targets: Vec<ScreenTarget<'_>> = self
            .screens
            .iter()
            .filter_map(|(id, image)| {
                Some(ScreenTarget {
                    screen: stage.screen(*id)?,
                    view: image.view(),
                })
            })
            .collect();
        self.stage_renderer.encode(
            &gpu.device,
            &gpu.queue,
            encoder,
            &self.program.view,
            (
                self.program.resolution.width,
                self.program.resolution.height,
            ),
            &targets,
        );
        self.draw_simulation(gpu, encoder);
    }

    /// Records the simulation of the screens side by side, when the stage
    /// asks for it.
    fn draw_simulation(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder) {
        let stage = &self.composition.stage;
        if !stage.simulation.enabled {
            self.simulation = None;
            return;
        }
        let (placed, (width, height)) = stage.simulation_layout();
        if width == 0 || height == 0 {
            self.simulation = None;
            return;
        }
        let resolution = Resolution { width, height };
        if self
            .simulation
            .as_ref()
            .is_none_or(|image| image.resolution() != resolution)
        {
            self.simulation = Some(Arc::new(ProgramOutput::new(&gpu.device, resolution)));
        }
        let Some(image) = &self.simulation else {
            return;
        };
        let screens: Vec<SimulatedScreen<'_>> = placed
            .iter()
            .filter_map(|(id, left)| {
                let (_, view) = self.screens.iter().find(|(screen, _)| screen == id)?;
                let size = view.resolution();
                Some(SimulatedScreen {
                    view: view.view(),
                    left: *left,
                    size: (size.width, size.height),
                })
            })
            .collect();
        self.simulation_renderer.encode(
            &gpu.device,
            &gpu.queue,
            encoder,
            &screens,
            stage.simulation.gamma,
            image.view(),
            (width, height),
        );
    }

    /// The simulation of overlapping projectors, while drawn.
    pub fn simulation_image(&self) -> Option<Arc<ProgramOutput>> {
        self.simulation.clone()
    }

    /// Number of screen images drawn after each frame.
    pub fn screen_count(&self) -> usize {
        self.screens.len()
    }

    /// Images of the screens of the stage, drawn after each frame.
    pub fn screen_images(&self) -> Vec<(ScreenId, Arc<ProgramOutput>)> {
        self.screens.clone()
    }
}

/// An image to draw the scene into before its effects.
fn mix_texture(device: &wgpu::Device, resolution: Resolution) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("mix"),
            size: wgpu::Extent3d {
                width: resolution.width,
                height: resolution.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: WORKING_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// Where the scenes `shown` lie on their shared canvas: the top left corner
/// of the whole and its size in pixels. `None` when there are none.
fn canvas(scenes: &[Scene], shown: &[usize]) -> Option<((i32, i32), Resolution)> {
    let mut rects = shown.iter().filter_map(|&i| scenes.get(i)).map(|scene| {
        let (x, y) = (i64::from(scene.layer.x), i64::from(scene.layer.y));
        (
            x,
            y,
            x + i64::from(scene.resolution.width),
            y + i64::from(scene.resolution.height),
        )
    });
    let first = rects.next()?;
    let (left, top, right, bottom) = rects.fold(first, |a, b| {
        (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
    });
    let size = Resolution {
        width: u32::try_from((right - left).clamp(1, 16_384)).unwrap_or(1),
        height: u32::try_from((bottom - top).clamp(1, 16_384)).unwrap_or(1),
    };
    Some(((left as i32, top as i32), size))
}

/// The images of the scenes drawn one by one, per scene shown.
#[derive(Default)]
struct StackImages {
    resolution: Option<Resolution>,
    slots: Vec<StackSlot>,
}

/// The images of one scene shown among others.
struct StackSlot {
    /// The scene as drawn.
    drawn: wgpu::TextureView,
    /// After the effects of the scene, made when it has some.
    with_effects: Option<wgpu::TextureView>,
    /// After clipping, made when the scene is clipped.
    clipped: Option<wgpu::TextureView>,
    chain: EffectChain,
}

impl StackImages {
    /// Makes sure there are `count` slots of `resolution`.
    fn prepare(&mut self, device: &wgpu::Device, resolution: Resolution, count: usize) {
        if self.resolution != Some(resolution) {
            self.slots.clear();
            self.resolution = Some(resolution);
        }
        while self.slots.len() < count {
            self.slots.push(StackSlot {
                drawn: mix_texture(device, resolution),
                with_effects: None,
                clipped: None,
                chain: EffectChain::default(),
            });
        }
    }
}

impl EngineState {
    /// Counts the frame just submitted as finished once the GPU has run it.
    fn watch_gpu(&mut self, gpu: &Gpu) {
        self.submitted += 1;
        let progress = Arc::clone(&self.gpu_progress);
        let submitted_at = Instant::now();
        let measured = self.stats.frames >= WARMUP_FRAMES;
        gpu.queue.on_submitted_work_done(move || {
            progress.completed.fetch_add(1, Ordering::Release);
            if measured {
                let latency = u64::try_from(submitted_at.elapsed().as_micros()).unwrap_or(u64::MAX);
                progress
                    .worst_latency_us
                    .fetch_max(latency, Ordering::Relaxed);
            }
        });
    }

    fn update_stats(&mut self, now: Instant, work: Duration, steps: FrameSteps) {
        let period_ms = 1000.0 / self.composition.frame_rate().as_f64();
        let stats = &mut self.stats;
        stats.frames += 1;
        if let Some(previous) = stats.previous.replace(now)
            && stats.frames > WARMUP_FRAMES
        {
            let interval_ms = now.saturating_duration_since(previous).as_secs_f64() * 1000.0;
            stats.worst_interval_ms = stats.worst_interval_ms.max(interval_ms);
            if interval_ms > period_ms * 1.5 {
                stats.hitches += 1;
                stats.last_hitch = Some(Hitch {
                    frame: stats.frames,
                    interval_ms,
                    previous: stats.last_steps,
                });
            }
        }
        stats.last_steps = steps;
        let work_ms = milliseconds(work);
        if stats.frames > WARMUP_FRAMES {
            stats.worst_work_ms = stats.worst_work_ms.max(work_ms);
            stats.worst_steps = stats.worst_steps.max(steps);
        }
        stats.frame_time_ms = if stats.frames == 1 {
            work_ms
        } else {
            stats.frame_time_ms * 0.95 + work_ms * 0.05
        };
        let window_start = *stats.window_start.get_or_insert(now);
        stats.window_frames += 1;
        let window = now.saturating_duration_since(window_start).as_secs_f64();
        if window >= 1.0 {
            stats.fps = f64::from(stats.window_frames - 1) / window;
            stats.window_start = Some(now);
            stats.window_frames = 1;
        }
    }

    fn note_late_tick(&mut self) {
        self.stats.late_ticks += 1;
    }

    fn note_real_time(&mut self, real_time: bool) {
        self.stats.real_time = real_time;
    }

    /// State of the engine after the last frame.
    pub fn status(&self) -> EngineStatus {
        EngineStatus {
            frames: self.stats.frames,
            fps: self.stats.fps,
            frame_time_ms: self.stats.frame_time_ms,
            late_ticks: self.stats.late_ticks,
            worst_interval_ms: self.stats.worst_interval_ms,
            hitches: self.stats.hitches,
            worst_frame_time_ms: self.stats.worst_work_ms,
            worst_steps: self.stats.worst_steps,
            last_hitch: self.stats.last_hitch,
            real_time: self.stats.real_time,
            gpu_skips: self.stats.gpu_skips,
            dmx_error: self.lighting.error.clone(),
            dmx_sent: self.lighting.sent,
            bpm: self.clock.bpm(),
            beat: self.beat,
            worst_gpu_latency_ms: self.gpu_progress.worst_latency_us.load(Ordering::Relaxed) as f64
                / 1000.0,
            late_frames: self.fills.late_frames(),
            source_problems: self.fills.problems(),
        }
    }

    /// Frame rate of the composition, in frames per second.
    fn frame_rate(&self) -> f64 {
        self.composition.frame_rate().as_f64()
    }
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

struct Shared {
    status: Mutex<EngineStatus>,
    program: Mutex<Arc<ProgramOutput>>,
    screens: Mutex<Vec<(ScreenId, Arc<ProgramOutput>)>>,
    simulation: Mutex<Option<Arc<ProgramOutput>>>,
}

/// Handle on the render thread.
///
/// The interface sends commands and reads the published status and program
/// image; it never waits for the render thread, and the render thread never
/// waits for it.
pub struct Engine {
    commands: Sender<Command>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    audio: Arc<AudioLevels>,
}

impl Engine {
    /// Starts the render thread on `composition`.
    pub fn start(gpu: Arc<Gpu>, composition: Composition) -> std::io::Result<Self> {
        let state = EngineState::new(gpu, composition);
        let audio = state.audio_levels();
        let shared = Arc::new(Shared {
            status: Mutex::new(state.status()),
            program: Mutex::new(state.program()),
            screens: Mutex::new(Vec::new()),
            simulation: Mutex::new(None),
        });
        let (commands, receiver) = mpsc::channel();
        let thread_shared = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("prism-render".into())
            .spawn(move || run(state, receiver, thread_shared))?;
        Ok(Self {
            commands,
            shared,
            thread: Some(thread),
            audio,
        })
    }

    /// Levels of the sound that settings follow, see
    /// [`EngineState::audio_levels`].
    pub fn audio_levels(&self) -> Arc<AudioLevels> {
        Arc::clone(&self.audio)
    }

    /// Sends a command to the render thread.
    pub fn send(&self, command: Command) {
        // The render thread only stops when the engine is dropped.
        let _ = self.commands.send(command);
    }

    /// Plays `composition` from the next frame.
    pub fn set_composition(&self, composition: Composition) {
        self.send(Command::SetComposition(Box::new(composition)));
    }

    /// Replaces the vector scenes of the project.
    pub fn set_scenes(&self, scenes: Vec<Scene>) {
        self.send(Command::SetScenes(scenes));
    }

    /// Shows a vector scene in place of the composition, or the composition
    /// again for `None`.
    pub fn show_scene(&self, index: Option<usize>) {
        self.send(Command::ShowScene(index));
    }

    /// Shows these scenes too, stacked with the one shown, see
    /// [`Command::ShowAlso`].
    pub fn show_also(&self, indices: Vec<usize>) {
        self.send(Command::ShowAlso(indices));
    }

    /// State after the last frame.
    pub fn status(&self) -> EngineStatus {
        self.shared
            .status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Images of the screens of the stage, for previews. Replaced when a
    /// screen is added, removed or resized.
    pub fn screen_images(&self) -> Vec<(ScreenId, Arc<ProgramOutput>)> {
        self.shared
            .screens
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The simulation of overlapping projectors, while the stage asks for
    /// it.
    pub fn simulation_image(&self) -> Option<Arc<ProgramOutput>> {
        self.shared
            .simulation
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Program image. Replaced when the composition resolution changes.
    pub fn program(&self) -> Arc<ProgramOutput> {
        Arc::clone(
            &self
                .shared
                .program
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // Closing the channel stops the thread after its current frame.
        let (closed, _) = mpsc::channel();
        drop(std::mem::replace(&mut self.commands, closed));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Render loop: one frame per period of the composition frame rate.
/// Commands are applied as soon as they arrive, between frames.
fn run(mut state: EngineState, commands: Receiver<Command>, shared: Arc<Shared>) {
    let mut deadline = Instant::now();
    let mut scheduled_period = Duration::ZERO;
    loop {
        // Wait for the next frame, applying commands meanwhile.
        loop {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            match commands.recv_timeout(deadline - now) {
                Ok(command) => state.apply(command),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        loop {
            match commands.try_recv() {
                Ok(command) => state.apply(command),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        let period = Duration::from_secs_f64(1.0 / state.frame_rate().max(1.0));
        if period != scheduled_period {
            scheduled_period = period;
            state.note_real_time(crate::priority::render_thread(period));
        }
        let now = Instant::now();
        if now > deadline + period {
            // Too far behind to catch up: start again from now.
            state.note_late_tick();
            deadline = now;
        }
        state.tick(now);
        deadline += period;

        if let Ok(mut status) = shared.status.try_lock() {
            *status = state.status();
        }
        if let Ok(mut program) = shared.program.try_lock()
            && !Arc::ptr_eq(&program, &state.program)
        {
            *program = state.program();
        }
        if let Ok(mut screens) = shared.screens.try_lock()
            && !same_images(&screens, &state.screens)
        {
            *screens = state.screen_images();
        }
        if let Ok(mut simulation) = shared.simulation.try_lock()
            && simulation.as_ref().map(Arc::as_ptr) != state.simulation.as_ref().map(Arc::as_ptr)
        {
            *simulation = state.simulation_image();
        }
    }
}

/// Whether two lists hold the same images.
fn same_images(a: &[(ScreenId, Arc<ProgramOutput>)], b: &[(ScreenId, Arc<ProgramOutput>)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|((a_id, a), (b_id, b))| a_id == b_id && Arc::ptr_eq(a, b))
}
