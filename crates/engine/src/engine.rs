//! The render thread: plays the clips of a composition, mixes them and keeps
//! the program image up to date, at the composition frame rate.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use prism_audio::{AudioLevels, VoiceCommand};
use prism_clock::BeatClock;
use prism_core::vector::{ItemId, Scene};
use prism_core::{Composition, Effect, GroupId, LayerId, Resolution, ScreenId, Slot, Unit};
use prism_fx::{EffectChain, EffectRenderer, FrameTime};

use crate::fills::SceneFills;
use crate::previews::GeneratorPreviews;
use crate::slot_preview::SlotPreview;
use prism_render::{
    Compositor, FrameUploader, Gpu, LayerInput, SceneLayer, ScreenTarget, SimulatedScreen,
    SimulationRenderer, StageRenderer, StateFade, Transition, VectorRenderer, WORKING_FORMAT,
    solid_color_texture, wgpu,
};

use crate::lighting::LightingOutput;
use crate::random::Random;
use crate::status::{EngineStatus, FrameSteps, Hitch, LayerStatus};
use crate::stream::ClipStream;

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
    /// Plays this composition from now on. Clips keep playing when they are
    /// still triggered; [`prism_core::Layer::trigger_count`] tells the engine
    /// to restart a clip triggered again.
    SetComposition(Box<Composition>),
    /// Replaces the vector scenes of the project. A scene shown stays shown
    /// when it still exists.
    SetScenes(Vec<Scene>),
    /// Shows the scene at this index in place of the composition, or the
    /// composition again for `None`. An index past the last scene counts as
    /// `None`.
    ShowScene(Option<usize>),
    /// Moves the playhead of a layer; `hold` keeps it there (scratching)
    /// until [`Command::Release`].
    Seek {
        /// Layer concerned.
        layer: LayerId,
        /// Position in seconds from the start of the media.
        position: f64,
        /// Whether to hold the playhead at that position.
        hold: bool,
    },
    /// Lets a held playhead move again.
    Release {
        /// Layer concerned.
        layer: LayerId,
    },
    /// Jumps to a cue point of the clip playing on a layer.
    JumpToCue {
        /// Layer concerned.
        layer: LayerId,
        /// Cue point index.
        index: usize,
    },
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
    /// Plays the sound of the clips through this mixer, or stops it.
    SetSound(Option<Sender<VoiceCommand>>),
    /// The timecode followed: its seconds at an instant, or `None` when it
    /// stops. Clips with a timecode start follow it.
    Timecode(Option<(f64, Instant)>),
    /// Draws moving previews of every generator, or stops; see
    /// [`Engine::generator_previews`].
    ShowGeneratorPreviews(bool),
    /// Draws the cell selected in the interface apart from the program, or
    /// stops; see [`Engine::slot_preview`].
    PreviewSlot(Option<Slot>),
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SetComposition(_) => f.write_str("SetComposition"),
            Self::SetScenes(scenes) => write!(f, "SetScenes({})", scenes.len()),
            Self::ShowScene(index) => write!(f, "ShowScene({index:?})"),
            Self::Seek {
                layer,
                position,
                hold,
            } => write!(f, "Seek({layer}, {position}, hold: {hold})"),
            Self::Release { layer } => write!(f, "Release({layer})"),
            Self::JumpToCue { layer, index } => write!(f, "JumpToCue({layer}, {index})"),
            Self::AddOutput { id, .. } => write!(f, "AddOutput({id})"),
            Self::RemoveOutput { id } => write!(f, "RemoveOutput({id})"),
            Self::Tap { bpm, .. } => write!(f, "Tap({bpm} BPM)"),
            Self::Resync { .. } => f.write_str("Resync"),
            Self::SetSound(sound) => write!(f, "SetSound({})", sound.is_some()),
            Self::Timecode(timecode) => {
                write!(f, "Timecode({:?})", timecode.map(|(seconds, _)| seconds))
            }
            Self::ShowGeneratorPreviews(show) => write!(f, "ShowGeneratorPreviews({show})"),
            Self::PreviewSlot(slot) => write!(f, "PreviewSlot({slot:?})"),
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

/// Runtime state of one layer: the clip playing and the clip fading out.
struct LayerRuntime {
    id: LayerId,
    current: Option<ClipStream>,
    previous: Option<ClipStream>,
    transition_elapsed: f64,
    transition_duration: f64,
    seen_triggers: u64,
}

impl LayerRuntime {
    fn new(id: LayerId, seen_triggers: u64) -> Self {
        Self {
            id,
            current: None,
            previous: None,
            transition_elapsed: 0.0,
            transition_duration: 0.0,
            seen_triggers,
        }
    }

    /// Replaces the clip playing, fading from the old one when a transition
    /// time is set and the old clip has a frame on screen.
    fn switch(&mut self, next: Option<ClipStream>, transition_ms: u32) {
        let old = std::mem::replace(&mut self.current, next);
        if transition_ms > 0 && old.as_ref().is_some_and(ClipStream::has_frame) {
            self.previous = old;
            self.transition_elapsed = 0.0;
            self.transition_duration = f64::from(transition_ms) / 1000.0;
        } else {
            self.previous = None;
        }
    }

    /// Progress of the running fade.
    fn transition_progress(&self) -> Option<f32> {
        self.previous.as_ref().map(|_| {
            if self.transition_duration > 0.0 {
                (self.transition_elapsed / self.transition_duration).clamp(0.0, 1.0) as f32
            } else {
                1.0
            }
        })
    }

    /// Advances the fade. It waits for the first frame of the new clip.
    fn advance_transition(&mut self, elapsed: f64) {
        if self.previous.is_none() {
            return;
        }
        let incoming_ready = self
            .current
            .as_ref()
            .is_none_or(|stream| stream.has_frame() || stream.has_failed());
        if incoming_ready {
            self.transition_elapsed += elapsed;
        }
        if self.transition_elapsed >= self.transition_duration {
            self.previous = None;
        }
    }

    fn streams_mut(&mut self) -> impl Iterator<Item = &mut ClipStream> {
        self.current.iter_mut().chain(self.previous.iter_mut())
    }

    fn status(&self) -> LayerStatus {
        let mut status = LayerStatus {
            layer: Some(self.id),
            transition: self.transition_progress(),
            ..LayerStatus::default()
        };
        if let Some(stream) = &self.current {
            status.slot = Some(stream.slot());
            status.state = stream.state();
            if let Some((position, duration, frame_count)) = stream.timing() {
                status.position = position;
                status.duration = duration;
                status.frame_count = frame_count;
            }
            status.frame = stream.shown_frame();
            status.held = stream.is_held();
            status.late_frames = stream.late_frames();
            status.frame_errors = stream.frame_errors();
        }
        status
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
    vector: VectorRenderer,
    /// Animated sources the scene on show paints with.
    fills: SceneFills,
    /// Items of the scenes changing state, fading from the old one.
    fades: Vec<RunningFade>,
    /// The scene being left, while the one now shown fades in.
    leaving: Option<Leaving>,
    layers: Vec<LayerRuntime>,
    compositor: Compositor,
    uploader: FrameUploader,
    transparent: wgpu::TextureView,
    program: Arc<ProgramOutput>,
    /// Images of the screens of the stage, drawn after the program.
    screens: Vec<(ScreenId, Arc<ProgramOutput>)>,
    stage_renderer: StageRenderer,
    /// Rehearsal of overlapping projectors, while the stage asks for it.
    simulation: Option<Arc<ProgramOutput>>,
    simulation_renderer: SimulationRenderer,
    /// Previews of the generators, while the interface asks for them.
    previews: Option<GeneratorPreviews>,
    /// The selected cell, drawn apart, while the interface asks for it.
    slot_preview: Option<SlotPreview>,
    /// Colours of the fixtures, sent over DMX.
    lighting: LightingOutput,
    outputs: Vec<(u64, Box<dyn Output>)>,
    random: Random,
    fx: EffectRenderer,
    composition_effects: EffectChain,
    /// Image the layers are mixed into when the composition has effects.
    mix: Option<(Resolution, wgpu::TextureView)>,
    /// Images the layers of each group are mixed into.
    groups: HashMap<GroupId, GroupMix>,
    started: Instant,
    clock: BeatClock,
    beat: f64,
    last_tick: Option<Instant>,
    submitted: u64,
    gpu_progress: Arc<GpuProgress>,
    stats: Stats,
    audio: Arc<AudioLevels>,
    /// Mixer of the sound of the clips, if sound is on.
    sound: Option<Sender<VoiceCommand>>,
    /// Timecode followed: its seconds at an instant.
    timecode: Option<(f64, Instant)>,
    next_voice: u64,
}

impl EngineState {
    /// Prepares the GPU resources to play `composition`.
    pub fn new(gpu: Arc<Gpu>, composition: Composition) -> Self {
        let gpu_for_vector = Arc::clone(&gpu);
        let resolution = composition.resolution();
        let compositor = Compositor::new(&gpu.device, resolution);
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
            vector: VectorRenderer::new(&gpu_for_vector),
            fills: SceneFills::default(),
            fades: Vec::new(),
            leaving: None,
            layers: Vec::new(),
            compositor,
            uploader,
            transparent,
            stage_renderer,
            simulation: None,
            simulation_renderer,
            previews: None,
            slot_preview: None,
            lighting,
            program,
            screens: Vec::new(),
            outputs: Vec::new(),
            random: Random::new(seed),
            fx,
            composition_effects: EffectChain::default(),
            mix: None,
            groups: HashMap::new(),
            started: Instant::now(),
            clock: BeatClock::new(composition.tempo.get(), Instant::now()),
            beat: 0.0,
            last_tick: None,
            submitted: 0,
            gpu_progress: Arc::default(),
            audio: Arc::default(),
            sound: None,
            timecode: None,
            next_voice: 0,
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
                        && old.resolution == self.scenes[new].resolution =>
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

    /// Size of the program image: the scene's when one is shown, else the
    /// composition's.
    fn follow_resolution(&mut self) {
        let resolution = self
            .shown
            .and_then(|index| self.scenes.get(index))
            .map_or_else(|| self.composition.resolution(), |scene| scene.resolution);
        if resolution != self.program.resolution() {
            self.compositor.resize(resolution);
            self.program = Arc::new(ProgramOutput::new(&self.gpu.device, resolution));
        }
    }

    /// Plays `composition` from the next frame.
    pub fn set_composition(&mut self, composition: Composition) {
        let resolution = composition.resolution();
        if self.shown.is_none() && resolution != self.program.resolution() {
            self.compositor.resize(resolution);
            self.program = Arc::new(ProgramOutput::new(&self.gpu.device, resolution));
        }
        let bpm = composition.tempo.get();
        if bpm != self.clock.bpm() {
            // From the last frame on, so the beat position does not jump.
            let time = self.last_tick.unwrap_or_else(Instant::now);
            self.clock.set_bpm(bpm, time);
        }
        self.composition = composition;
        self.sync_layers();
        self.enable_sounds();
    }

    /// Applies a command.
    pub fn apply(&mut self, command: Command) {
        match command {
            Command::SetComposition(composition) => self.set_composition(*composition),
            Command::SetScenes(scenes) => self.set_scenes(scenes),
            Command::ShowScene(index) => self.show_scene(index),
            Command::Seek {
                layer,
                position,
                hold,
            } => {
                if let Some(stream) = self.current_stream(layer) {
                    stream.seek(position, hold);
                }
            }
            Command::Release { layer } => {
                if let Some(stream) = self.current_stream(layer) {
                    stream.release();
                }
            }
            Command::JumpToCue { layer, index } => {
                let cue = self
                    .composition
                    .active_clip(layer)
                    .and_then(|(_, clip)| clip.playback.cue_points.get(index).copied().flatten());
                if let (Some(position), Some(stream)) = (cue, self.current_stream(layer)) {
                    stream.seek(position, false);
                }
            }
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
            Command::Timecode(timecode) => self.timecode = timecode,
            Command::PreviewSlot(slot) => match slot {
                None => self.slot_preview = None,
                Some(slot) => {
                    if self.slot_preview.as_ref().map(SlotPreview::slot) != Some(slot) {
                        self.slot_preview = Some(SlotPreview::new(
                            &self.gpu.device,
                            slot,
                            self.composition.resolution(),
                        ));
                    }
                }
            },
            Command::ShowGeneratorPreviews(show) => {
                if !show {
                    self.previews = None;
                } else if self.previews.is_none() {
                    let seconds = Instant::now()
                        .saturating_duration_since(self.started)
                        .as_secs_f64();
                    self.previews = Some(GeneratorPreviews::new(
                        &self.gpu.device,
                        (self.beat, seconds),
                    ));
                }
            }
            Command::SetSound(sound) => {
                self.sound = sound;
                if self.sound.is_none() {
                    // Dropping their sound stops the voices.
                    for runtime in &mut self.layers {
                        for stream in runtime.streams_mut() {
                            stream.disable_sound();
                        }
                    }
                }
                self.enable_sounds();
            }
        }
    }

    /// Tells the mixer where each clip with sound is. A clip sounds at its
    /// volume times the opacity of its layer (crossfader, solo and bypass
    /// included); during a transition, the two clips fade into each other.
    fn update_sounds(&mut self, elapsed: f64, time: FrameTime) {
        if self.sound.is_none() {
            return;
        }
        for runtime in &mut self.layers {
            let progress = runtime.transition_progress();
            let (beat, seconds) = runtime
                .current
                .as_ref()
                .map_or((0.0, 0.0), ClipStream::launched);
            let moment = time.moment().launched_at(beat, seconds);
            let layer = self
                .composition
                .effective_opacity_at(runtime.id, moment, time.audio)
                .unwrap_or(0.0);
            let composition = &self.composition;
            let volume = |stream: &ClipStream| {
                composition
                    .clip(stream.slot())
                    .map_or(0.0, |clip| clip.playback.volume.get())
            };
            if let Some(stream) = &mut runtime.current {
                let gain = volume(stream) * layer * progress.unwrap_or(1.0);
                stream.update_sound(elapsed, gain);
            }
            if let Some(stream) = &mut runtime.previous {
                let gain = volume(stream) * layer * (1.0 - progress.unwrap_or(1.0));
                stream.update_sound(elapsed, gain);
            }
        }
    }

    /// Gives every clip playing its sound, when there is a mixer.
    fn enable_sounds(&mut self) {
        let Some(mixer) = &self.sound else {
            return;
        };
        for runtime in &mut self.layers {
            for stream in runtime.streams_mut() {
                self.next_voice += 1;
                stream.enable_sound(self.next_voice, mixer);
            }
        }
    }

    /// Number of outputs presented after every frame.
    pub fn output_count(&self) -> usize {
        self.outputs.len()
    }

    fn current_stream(&mut self, layer: LayerId) -> Option<&mut ClipStream> {
        self.layers
            .iter_mut()
            .find(|runtime| runtime.id == layer)
            .and_then(|runtime| runtime.current.as_mut())
    }

    /// Starts, restarts or stops clips to match the composition.
    fn sync_layers(&mut self) {
        // Clips launched now start their envelopes at the last frame, on the
        // clock frames are rendered with.
        let now = self.last_tick.unwrap_or_else(Instant::now);
        let launch = (
            self.clock.beat_at(now),
            now.saturating_duration_since(self.started).as_secs_f64(),
        );
        let composition = &self.composition;
        self.layers
            .retain(|runtime| composition.layer(runtime.id).is_some());

        for layer in composition.layers() {
            let id = layer.id();
            let index = match self.layers.iter().position(|runtime| runtime.id == id) {
                Some(index) => index,
                None => {
                    // A new layer starts nothing that was triggered before.
                    self.layers.push(LayerRuntime::new(id, 0));
                    self.layers.len() - 1
                }
            };
            let runtime = &mut self.layers[index];
            let retriggered = layer.trigger_count() != runtime.seen_triggers;
            runtime.seen_triggers = layer.trigger_count();

            let wanted = composition
                .active_clip(id)
                .map(|(column, clip)| (Slot::new(id, column), &clip.source, &clip.playback));
            match wanted {
                Some((slot, source, playback)) => match runtime.current.as_mut() {
                    Some(stream) if stream.plays(slot, source) => {
                        stream.set_playback(playback);
                        if retriggered {
                            stream.restart(launch);
                        }
                    }
                    _ => {
                        let stream =
                            ClipStream::open(slot, source.clone(), playback.clone(), launch);
                        runtime.switch(Some(stream), layer.transition_ms);
                    }
                },
                None => {
                    if runtime.current.is_some() {
                        runtime.switch(None, layer.transition_ms);
                    }
                }
            }
        }
        // Keep the runtime list in composition order.
        let order: Vec<LayerId> = composition
            .layers()
            .iter()
            .map(|layer| layer.id())
            .collect();
        self.layers.sort_by_key(|runtime| {
            order
                .iter()
                .position(|id| *id == runtime.id)
                .unwrap_or(usize::MAX)
        });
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

        // The selected cell, drawn apart.
        if let Some(preview) = &mut self.slot_preview {
            let launch = (
                self.beat,
                now.saturating_duration_since(self.started).as_secs_f64(),
            );
            preview.sync(&self.gpu.device, &self.composition, launch);
            preview.advance(elapsed, tick, &mut self.random);
        }

        // Playback.
        for runtime in &mut self.layers {
            runtime.advance_transition(elapsed);
            for stream in runtime.streams_mut() {
                if let Some(clip) = self.composition.clip(stream.slot()) {
                    stream.set_playback(&clip.playback);
                }
                stream.receive();
                stream.advance(elapsed, tick, &mut self.random);
                // Clips set on the timecode stand where it says; they hold
                // still while it stops.
                let start = self
                    .composition
                    .clip(stream.slot())
                    .and_then(|clip| clip.playback.timecode_start);
                match (start, self.timecode) {
                    (Some(start), Some((seconds, at))) => {
                        let now_seconds = seconds + now.saturating_duration_since(at).as_secs_f64();
                        stream.chase(now_seconds - start);
                    }
                    (Some(_), None) => {}
                    (None, _) => stream.stop_chasing(),
                }
            }
        }
        // Fades that have run their time are over.
        let scenes = &self.scenes;
        self.fades.retain(|fade| {
            scenes.get(fade.scene).is_some_and(|scene| {
                fade.started.elapsed().as_millis() < u128::from(scene.transition_ms)
            })
        });
        // The sources of the vector scene on show play at its size.
        match self.shown.and_then(|index| self.scenes.get(index)) {
            Some(scene) => {
                let launched = (
                    self.beat,
                    now.saturating_duration_since(self.started).as_secs_f64(),
                );
                if self.leaving.as_ref().is_some_and(|l| l.progress() >= 1.0) {
                    self.leaving = None;
                }
                // The scene being left keeps playing until it is gone.
                let mut sources = scene.sources();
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
            None => self.fills.clear(),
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
        for runtime in &mut self.layers {
            for stream in runtime.streams_mut() {
                stream.upload(&gpu, &mut self.uploader, &mut encoder);
            }
        }
        self.fills.upload(&gpu, &mut self.uploader, &mut encoder);
        if let Some(preview) = &mut self.slot_preview {
            preview.upload(&gpu, &mut self.uploader, &mut encoder);
        }
        self.uploader.finish(&encoder);

        // Effects of each clip, then of its layer; generated clips drawn.
        let time = FrameTime {
            seconds: now.saturating_duration_since(self.started).as_secs_f64(),
            beat: self.beat,
            audio: self.audio.get(),
            ..FrameTime::default()
        };
        for runtime in &mut self.layers {
            let layer_effects = self
                .composition
                .layer(runtime.id)
                .map_or(&[][..], |layer| &layer.effects[..]);
            for stream in runtime.streams_mut() {
                let clip = self.composition.clip(stream.slot());
                let clip_effects = clip.map_or(&[][..], |clip| &clip.effects[..]);
                // Settings follow the dashboard of the clip, envelopes its
                // launch.
                let mut time = time;
                if let Some(clip) = clip {
                    time.dashboard = clip.dashboard.map(Unit::get);
                }
                (time.launch_beat, time.launch_seconds) = stream.launched();
                let generator = clip.and_then(|clip| clip.source.generator());
                if let Some(patch) = clip.and_then(|clip| clip.source.patch()) {
                    let effects: Vec<&Effect> = clip_effects.iter().chain(layer_effects).collect();
                    let size = self.composition.resolution();
                    stream.draw_patch(
                        &self.fx,
                        &gpu,
                        &mut encoder,
                        patch,
                        &effects,
                        time,
                        &self.transparent,
                        (size.width, size.height),
                    );
                    continue;
                }
                match generator {
                    // A generated clip is drawn at the composition size.
                    Some(generator) if stream.is_generator() => {
                        let effects: Vec<&Effect> = std::iter::once(generator)
                            .chain(clip_effects)
                            .chain(layer_effects)
                            .collect();
                        let size = self.composition.resolution();
                        stream.generate(
                            &self.fx,
                            &gpu,
                            &mut encoder,
                            &effects,
                            time,
                            &self.transparent,
                            (size.width, size.height),
                        );
                    }
                    _ => {
                        let effects: Vec<&Effect> =
                            clip_effects.iter().chain(layer_effects).collect();
                        stream.apply_effects(&self.fx, &gpu, &mut encoder, &effects, time);
                    }
                }
            }
        }
        {
            let size = self.program.resolution();
            let mut time = time;
            if let Some(scene) = self.shown.and_then(|index| self.scenes.get(index)) {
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
        let uploaded = Instant::now();

        // Layers to mix, bottom first, with their group.
        let mut layers = Vec::with_capacity(self.layers.len());
        for runtime in &self.layers {
            // An opacity envelope starts with the clip playing on the layer.
            let (beat, seconds) = runtime
                .current
                .as_ref()
                .map_or((0.0, 0.0), ClipStream::launched);
            let moment = time.moment().launched_at(beat, seconds);
            let Some(opacity) = self
                .composition
                .effective_opacity_at(runtime.id, moment, time.audio)
            else {
                continue;
            };
            let Some(layer) = self.composition.layer(runtime.id) else {
                continue;
            };
            if opacity <= 0.0 {
                continue;
            }
            let current = runtime.current.as_ref().and_then(ClipStream::view);
            let previous = runtime.previous.as_ref().and_then(ClipStream::view);
            let input = match (current, previous) {
                (texture, Some(previous)) => LayerInput {
                    transition: Some(Transition {
                        previous,
                        progress: runtime.transition_progress().unwrap_or(1.0),
                    }),
                    ..LayerInput::new(
                        texture.unwrap_or(&self.transparent),
                        opacity,
                        layer.blend_mode,
                    )
                },
                (Some(texture), None) => LayerInput::new(texture, opacity, layer.blend_mode),
                (None, None) => continue,
            };
            layers.push((layer.group(), input));
        }
        // The layers of each group are mixed into an image of their own,
        // which goes through the group's effects; their runs stay in one
        // piece once the hidden layers are left out.
        let composition = &self.composition;
        self.groups
            .retain(|id, mix| composition.group(*id).is_some() && mix.resolution == resolution);
        let runs: Vec<(Option<GroupId>, std::ops::Range<usize>)> = runs(&layers);
        for (group, range) in &runs {
            let Some(settings) = group.and_then(|group| composition.group(group)) else {
                continue;
            };
            let mix = self
                .groups
                .entry(settings.id())
                .or_insert_with(|| GroupMix::new(&gpu.device, resolution));
            let inputs: Vec<LayerInput<'_>> = layers[range.clone()]
                .iter()
                .map(|(_, input)| *input)
                .collect();
            mix.compositor
                .encode(&gpu.device, &gpu.queue, &mut encoder, &inputs, &mix.view);
            let effects: Vec<&Effect> = settings.effects.iter().collect();
            mix.effects.apply(
                &self.fx,
                &gpu.device,
                &gpu.queue,
                &mut encoder,
                &effects,
                &mix.view,
                (resolution.width, resolution.height),
                time,
            );
        }
        let mut inputs = Vec::with_capacity(layers.len());
        for (group, range) in runs {
            let settings = group.and_then(|group| composition.group(group));
            match settings.zip(group.and_then(|group| self.groups.get(&group))) {
                Some((settings, mix)) => {
                    let opacity = settings.opacity.get();
                    if opacity > 0.0 {
                        let image = mix.effects.output().unwrap_or(&mix.view);
                        inputs.push(LayerInput::new(image, opacity, settings.blend_mode));
                    }
                }
                None => inputs.extend(layers[range].iter().map(|(_, input)| *input)),
            }
        }
        if let Some(scene) = shown {
            // A vector scene replaces the mix of the grid.
            drop(inputs);
            let fades: Vec<StateFade> = self
                .fades
                .iter()
                .filter(|fade| Some(fade.scene) == self.shown)
                .map(|fade| StateFade {
                    item: fade.item,
                    from: fade.from,
                    progress: if scene.transition_ms == 0 {
                        1.0
                    } else {
                        fade.started.elapsed().as_secs_f32() * 1000.0 / scene.transition_ms as f32
                    },
                })
                .collect();
            let destination = mix.as_ref().map_or(&self.program.view, |(_, view)| view);
            let mut layers = Vec::with_capacity(2);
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
            self.vector.encode_layers(
                &gpu.device,
                &gpu.queue,
                &mut encoder,
                &layers,
                &self.fills.images(),
                destination,
                resolution,
            );
        } else {
            let destination = mix.as_ref().map_or(&self.program.view, |(_, view)| view);
            self.compositor
                .encode(&gpu.device, &gpu.queue, &mut encoder, &inputs, destination);
            drop(inputs);
        }
        if let (Some((_, view)), Some(scene)) = (&mix, shown) {
            // The effects of a scene follow its macros.
            let mut time = time;
            time.dashboard = scene.macros.map(Unit::get);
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
        if let (Some((_, view)), None) = (&mix, shown) {
            // Envelopes of the composition start at the last launch.
            let mut time = time;
            if let Some((beat, seconds)) = self
                .layers
                .iter()
                .filter_map(|runtime| runtime.current.as_ref().map(ClipStream::launched))
                .max_by(|a, b| a.1.total_cmp(&b.1))
            {
                (time.launch_beat, time.launch_seconds) = (beat, seconds);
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
        self.draw_screens(&gpu, &mut encoder);
        self.lighting.sample(
            &gpu,
            &mut encoder,
            &self.program.view,
            &self.composition.lighting,
        );
        if let Some(previews) = &mut self.previews {
            previews.encode(&self.fx, &gpu, &mut encoder, time, &self.transparent);
        }
        if let Some(preview) = &mut self.slot_preview {
            preview.draw(
                &self.fx,
                &gpu,
                &mut encoder,
                &self.composition,
                time,
                &self.transparent,
            );
        }
        self.update_sounds(elapsed, time);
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

    /// The selected cell drawn apart, while asked for.
    pub fn slot_preview(&self) -> Option<Arc<ProgramOutput>> {
        self.slot_preview.as_ref().map(SlotPreview::image)
    }

    /// Previews of the generators, while drawn: see [`crate::preview_rect`].
    pub fn generator_previews(&self) -> Option<Arc<ProgramOutput>> {
        self.previews.as_ref().map(GeneratorPreviews::image)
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

/// Image and tools to mix the layers of one group.
struct GroupMix {
    compositor: Compositor,
    view: wgpu::TextureView,
    effects: EffectChain,
    resolution: Resolution,
}

impl GroupMix {
    fn new(device: &wgpu::Device, resolution: Resolution) -> Self {
        Self {
            compositor: Compositor::new(device, resolution).over_transparent(),
            view: mix_texture(device, resolution),
            effects: EffectChain::default(),
            resolution,
        }
    }
}

/// Runs of neighbouring entries with the same group, as ranges of indices.
fn runs<T>(entries: &[(Option<GroupId>, T)]) -> Vec<(Option<GroupId>, std::ops::Range<usize>)> {
    let mut runs: Vec<(Option<GroupId>, std::ops::Range<usize>)> = Vec::new();
    for (index, (group, _)) in entries.iter().enumerate() {
        match runs.last_mut() {
            Some((last, range)) if group.is_some() && last == group => range.end = index + 1,
            _ => runs.push((*group, index..index + 1)),
        }
    }
    runs
}

/// Image the layers are mixed into before the effects of the composition.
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
            layers: self.layers.iter().map(LayerRuntime::status).collect(),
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
    previews: Mutex<Option<Arc<ProgramOutput>>>,
    slot_preview: Mutex<Option<Arc<ProgramOutput>>>,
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
            previews: Mutex::new(None),
            slot_preview: Mutex::new(None),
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

    /// The cell selected in the interface, drawn apart from the program
    /// with its own effects, while [`Command::PreviewSlot`] asks for it.
    pub fn slot_preview(&self) -> Option<Arc<ProgramOutput>> {
        self.shared
            .slot_preview
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Moving previews of every generator, side by side, while
    /// [`Command::ShowGeneratorPreviews`] asks for them; see
    /// [`crate::preview_rect`].
    pub fn generator_previews(&self) -> Option<Arc<ProgramOutput>> {
        self.shared
            .previews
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
        if let Ok(mut preview) = shared.slot_preview.try_lock() {
            let latest = state.slot_preview();
            if preview.as_ref().map(Arc::as_ptr) != latest.as_ref().map(Arc::as_ptr) {
                *preview = latest;
            }
        }
        if let Ok(mut previews) = shared.previews.try_lock() {
            let latest = state.generator_previews();
            if previews.as_ref().map(Arc::as_ptr) != latest.as_ref().map(Arc::as_ptr) {
                *previews = latest;
            }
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
