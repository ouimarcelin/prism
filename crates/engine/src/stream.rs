//! A clip playing on a layer: its decoding worker, frame cache, playhead and
//! layer texture.

use prism_core::{Effect, MediaSource, Playback};
use prism_fx::{EffectChain, EffectRenderer, FrameTime};
use prism_media::{Frame, MediaInfo};
use prism_render::{FrameUploader, Gpu, VideoTexture, wgpu};

use crate::live::Live;
use crate::playhead::{MediaTiming, Playhead};
use crate::random::Random;
use crate::worker::{Event, Worker, error_chain};

/// Ticks of playback decoded ahead of the playhead.
const LOOKAHEAD_TICKS: usize = 6;

/// Largest number of decoded frames kept waiting for upload.
const CACHE_CAPACITY: usize = 8;

enum Phase {
    Opening,
    Ready {
        track: MediaInfo,
        timing: MediaTiming,
        playhead: Playhead,
    },
    Failed(String),
    /// Drawn by a generator on the render thread, frame after frame.
    Generating,
    /// Read live from a camera.
    Live(Live),
    /// Read live from another application over Syphon.
    #[cfg(target_os = "macos")]
    Syphon(SyphonInput),
    /// Read live from another application over Spout.
    #[cfg(target_os = "windows")]
    Spout {
        name: String,
        receiver: prism_io_video::SpoutReceiver,
    },
    /// Read live from a source of the network over NDI.
    #[cfg(feature = "ndi")]
    Ndi {
        name: String,
        receiver: prism_io_video::NdiReceiver,
    },
}

/// A Syphon server to read, connected when it is published.
#[cfg(target_os = "macos")]
struct SyphonInput {
    app: String,
    name: String,
    client: Option<prism_io_video::SyphonClient>,
    /// Last attempt to connect: retried every second.
    tried: Option<std::time::Instant>,
}

pub(crate) struct ClipStream {
    playback: Playback,
    worker: Option<Worker>,
    phase: Phase,
    /// Decoded frames waiting for upload.
    cache: Vec<(usize, Frame)>,
    /// Frames last asked of the worker.
    requested: Vec<usize>,
    /// Frame wanted on screen now.
    wanted: Option<usize>,
    /// Frame currently in the texture.
    shown: Option<usize>,
    texture: Option<VideoTexture>,
    effects: EffectChain,
    /// For a patch: the images of its nodes.
    patch: Option<crate::patch::PatchRender>,
    late_frames: u64,
    frame_errors: u64,
    pending_seek: Option<(f64, bool)>,
    /// Beat position and seconds of the engine when the clip was launched.
    launched: (f64, f64),
}

impl ClipStream {
    /// Starts decoding `source`, launched at `launched` (beat position and
    /// seconds of the engine).
    pub(crate) fn open(source: MediaSource, playback: Playback, launched: (f64, f64)) -> Self {
        let (worker, phase) = if source.generator().is_some() || source.patch().is_some() {
            (None, Phase::Generating)
        } else if let MediaSource::Camera { id, .. } = &source {
            (None, Phase::Live(Live::open(id.clone())))
        } else if let MediaSource::Syphon { app, name } = &source {
            #[cfg(target_os = "macos")]
            let phase = Phase::Syphon(SyphonInput {
                app: app.clone(),
                name: name.clone(),
                client: None,
                tried: None,
            });
            #[cfg(not(target_os = "macos"))]
            let phase = Phase::Failed(format!("Syphon ({app} – {name}) : macOS seulement"));
            (None, phase)
        } else if let MediaSource::Spout { name } = &source {
            #[cfg(target_os = "windows")]
            let phase = Phase::Spout {
                name: name.clone(),
                receiver: prism_io_video::SpoutReceiver::connect(name),
            };
            #[cfg(not(target_os = "windows"))]
            let phase = Phase::Failed(format!("Spout ({name}) : Windows seulement"));
            (None, phase)
        } else if let MediaSource::Ndi { name } = &source {
            #[cfg(feature = "ndi")]
            let phase = match prism_io_video::NdiReceiver::connect(name) {
                Ok(receiver) => Phase::Ndi {
                    name: name.clone(),
                    receiver,
                },
                Err(error) => Phase::Failed(format!("NDI ({name}) : {error}")),
            };
            #[cfg(not(feature = "ndi"))]
            let phase = Phase::Failed(format!(
                "NDI ({name}) : Prism compilé sans NDI (option « ndi »)"
            ));
            (None, phase)
        } else {
            match Worker::spawn(source.clone()) {
                Ok(worker) => (Some(worker), Phase::Opening),
                Err(error) => (None, Phase::Failed(error_chain(&error))),
            }
        };
        Self {
            playback,
            worker,
            phase,
            cache: Vec::new(),
            requested: Vec::new(),
            wanted: None,
            shown: None,
            texture: None,
            effects: EffectChain::default(),
            patch: None,
            late_frames: 0,
            frame_errors: 0,
            pending_seek: None,
            launched,
        }
    }

    /// Beat position and seconds of the engine at the last launch.
    pub(crate) fn launched(&self) -> (f64, f64) {
        self.launched
    }

    /// Whether the clip is drawn by a generator.
    pub(crate) fn is_generator(&self) -> bool {
        matches!(self.phase, Phase::Generating)
    }

    /// Image of the clip, once a frame is uploaded: the layer texture after
    /// the effects of the clip and of its layer.
    pub(crate) fn view(&self) -> Option<&wgpu::TextureView> {
        if self.is_generator() {
            let patch = self
                .patch
                .as_ref()
                .and_then(crate::patch::PatchRender::output);
            return self.effects.output().or(patch);
        }
        let (view, _) = self.source_image()?;
        Some(self.effects.output().unwrap_or(view))
    }

    /// The image of the clip before its effects, and its size.
    fn source_image(&self) -> Option<(&wgpu::TextureView, (u32, u32))> {
        self.shown?;
        #[cfg(target_os = "macos")]
        if let Phase::Syphon(input) = &self.phase {
            let client = input.client.as_ref()?;
            let texture = client.texture()?;
            return Some((client.view()?, (texture.width(), texture.height())));
        }
        let texture = self.texture.as_ref()?;
        Some((texture.view(), (texture.width(), texture.height())))
    }

    /// Records the image of a generated clip: `effects`, the generator first,
    /// drawn at `size` pixels. `blank` stands for the image the generator
    /// does not read.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn generate(
        &mut self,
        renderer: &EffectRenderer,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        effects: &[&Effect],
        time: FrameTime,
        blank: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        self.effects.apply(
            renderer,
            &gpu.device,
            &gpu.queue,
            encoder,
            effects,
            blank,
            size,
            time,
        );
    }

    /// Records the image of a patch clip: the graph, then `effects` (those of
    /// the clip and its layer) over its output, at `size` pixels.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_patch(
        &mut self,
        renderer: &EffectRenderer,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        patch: &prism_core::Patch,
        effects: &[&Effect],
        time: FrameTime,
        blank: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let render = self.patch.get_or_insert_with(Default::default);
        render.render(renderer, gpu, encoder, patch, time, blank, size);
        let Some(image) = render.output().cloned() else {
            self.effects.apply(
                renderer,
                &gpu.device,
                &gpu.queue,
                encoder,
                &[],
                blank,
                size,
                time,
            );
            return;
        };
        self.effects.apply(
            renderer,
            &gpu.device,
            &gpu.queue,
            encoder,
            effects,
            &image,
            size,
            time,
        );
    }

    /// Takes the events sent by the worker.
    pub(crate) fn receive(&mut self) {
        if let Phase::Live(live) = &mut self.phase {
            live.poll();
            if let Some(message) = live.error() {
                self.phase = Phase::Failed(message.to_owned());
            }
            return;
        }
        let Some(worker) = &self.worker else {
            return;
        };
        while let Some(event) = worker.try_event() {
            match event {
                Event::Opened(track) => {
                    let timing = MediaTiming::from_info(&track);
                    let mut playhead = Playhead::new(&self.playback, timing);
                    if let Some((position, hold)) = self.pending_seek.take() {
                        playhead.seek(position, &self.playback, timing);
                        playhead.set_held(hold);
                    }
                    self.phase = Phase::Ready {
                        track,
                        timing,
                        playhead,
                    };
                }
                Event::OpenFailed(message) => self.phase = Phase::Failed(message),
                Event::Frame(index, frame) => {
                    if self.requested.contains(&index) && self.cache.len() < CACHE_CAPACITY {
                        self.cache.push((index, frame));
                    } else {
                        worker.recycle(index, frame);
                    }
                }
                Event::FrameFailed(index, message) => {
                    self.frame_errors += 1;
                    if self.shown.is_none() {
                        self.phase = Phase::Failed(format!("frame {index}: {message}"));
                    }
                }
            }
        }
    }

    /// Advances the playhead by `elapsed` seconds and asks the worker for the
    /// frames needed over the next ticks of `tick` seconds.
    pub(crate) fn advance(&mut self, elapsed: f64, tick: f64, random: &mut Random) {
        let Phase::Ready {
            track,
            timing,
            playhead,
        } = &mut self.phase
        else {
            return;
        };
        playhead.advance(&self.playback, *timing, elapsed, random);

        let current = track.frame_at(playhead.position());
        let mut frames = vec![current];
        for position in playhead.predict(&self.playback, *timing, tick, LOOKAHEAD_TICKS) {
            let frame = track.frame_at(position);
            if !frames.contains(&frame) {
                frames.push(frame);
            }
        }
        self.wanted = Some(current);

        // Free cached frames that are no longer on the way.
        let Some(worker) = &self.worker else {
            return;
        };
        let mut index = 0;
        while index < self.cache.len() {
            if frames.contains(&self.cache[index].0) {
                index += 1;
            } else {
                let (frame_index, frame) = self.cache.swap_remove(index);
                worker.recycle(frame_index, frame);
            }
        }

        // Ask for what is neither shown nor cached, again while something is
        // missing: the worker skips frames already on their way.
        let missing: Vec<usize> = frames
            .into_iter()
            .filter(|frame| {
                Some(*frame) != self.shown && !self.cache.iter().any(|(i, _)| i == frame)
            })
            .collect();
        if missing != self.requested || !missing.is_empty() {
            worker.want(missing.clone());
            self.requested = missing;
        }
    }

    /// Records the upload of the wanted frame when it is decoded. Keeps the
    /// previous frame on screen, and counts a late frame, when it is not.
    pub(crate) fn upload(
        &mut self,
        gpu: &Gpu,
        uploader: &mut FrameUploader,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        #[cfg(target_os = "macos")]
        if let Phase::Syphon(input) = &mut self.phase {
            if input
                .client
                .as_ref()
                .is_some_and(|client| !client.is_valid())
            {
                input.client = None;
                self.shown = None;
            }
            if input.client.is_none()
                && input
                    .tried
                    .is_none_or(|tried| tried.elapsed() >= std::time::Duration::from_secs(1))
            {
                input.tried = Some(std::time::Instant::now());
                input.client = prism_io_video::SyphonClient::connect(gpu, &input.app, &input.name);
            }
            if let Some(client) = &mut input.client
                && client.update(gpu)
            {
                self.shown = Some(self.shown.map_or(0, |count| count.wrapping_add(1)));
            }
            return;
        }
        #[cfg(feature = "ndi")]
        if let Phase::Ndi { receiver, .. } = &self.phase {
            let Some(received) = receiver.take_frame() else {
                return;
            };
            let (width, height) = (received.width, received.height);
            if width == 0 || height == 0 {
                receiver.recycle(received);
                return;
            }
            let frame = Frame::Rgba(prism_media::RgbaImage {
                width,
                height,
                order: prism_media::ChannelOrder::Bgra,
                pixels: received.pixels,
            });
            if self
                .texture
                .as_ref()
                .is_none_or(|texture| (texture.width(), texture.height()) != (width, height))
            {
                self.texture = Some(VideoTexture::new(&gpu.device, width, height));
            }
            if let Some(texture) = &mut self.texture
                && uploader
                    .upload(&gpu.device, &gpu.queue, encoder, texture, &frame)
                    .is_ok()
            {
                self.shown = Some(self.shown.map_or(0, |count| count.wrapping_add(1)));
            }
            if let Frame::Rgba(image) = frame {
                receiver.recycle(prism_io_video::NdiFrame {
                    width,
                    height,
                    pixels: image.pixels,
                });
            }
            return;
        }
        #[cfg(target_os = "windows")]
        if let Phase::Spout { receiver, .. } = &self.phase {
            let Some(received) = receiver.take_frame() else {
                return;
            };
            let (width, height) = (received.width, received.height);
            if width == 0 || height == 0 {
                return;
            }
            let frame = Frame::Rgba(prism_media::RgbaImage {
                width,
                height,
                order: prism_media::ChannelOrder::Bgra,
                pixels: received.pixels,
            });
            if self
                .texture
                .as_ref()
                .is_none_or(|texture| (texture.width(), texture.height()) != (width, height))
            {
                self.texture = Some(VideoTexture::new(&gpu.device, width, height));
            }
            if let Some(texture) = &mut self.texture
                && uploader
                    .upload(&gpu.device, &gpu.queue, encoder, texture, &frame)
                    .is_ok()
            {
                self.shown = Some(self.shown.map_or(0, |count| count.wrapping_add(1)));
            }
            return;
        }
        if let Phase::Live(live) = &self.phase {
            let Some(frame) = live.take_frame() else {
                return;
            };
            let (width, height) = frame_size(&frame);
            if width == 0 || height == 0 {
                live.recycle(frame);
                return;
            }
            if self
                .texture
                .as_ref()
                .is_none_or(|texture| (texture.width(), texture.height()) != (width, height))
            {
                self.texture = Some(VideoTexture::new(&gpu.device, width, height));
            }
            if let Some(texture) = &mut self.texture
                && uploader
                    .upload(&gpu.device, &gpu.queue, encoder, texture, &frame)
                    .is_ok()
            {
                self.shown = Some(self.shown.map_or(0, |count| count.wrapping_add(1)));
            }
            live.recycle(frame);
            return;
        }
        let (Some(wanted), Phase::Ready { track, .. }) = (self.wanted, &self.phase) else {
            return;
        };
        if self.shown == Some(wanted) {
            return;
        }
        let Some(position) = self.cache.iter().position(|(index, _)| *index == wanted) else {
            if self.shown.is_some() {
                self.late_frames += 1;
            }
            return;
        };
        let (index, frame) = self.cache.swap_remove(position);
        let texture = self
            .texture
            .get_or_insert_with(|| VideoTexture::new(&gpu.device, track.width, track.height));
        match uploader.upload(&gpu.device, &gpu.queue, encoder, texture, &frame) {
            Ok(()) => self.shown = Some(index),
            Err(error) => self.phase = Phase::Failed(error_chain(&error)),
        }
        if let Some(worker) = &self.worker {
            worker.recycle(index, frame);
        }
    }

    /// Why the source cannot play, if it cannot.
    pub(crate) fn problem(&self) -> Option<String> {
        match &self.phase {
            Phase::Failed(message) => Some(message.clone()),
            #[cfg(target_os = "macos")]
            Phase::Syphon(input) if input.client.is_none() => Some(format!(
                "serveur Syphon « {} » de {} absent : en attente",
                input.name, input.app
            )),
            #[cfg(feature = "ndi")]
            Phase::Ndi { receiver, name } if !(self.shown.is_some() && receiver.is_connected()) => {
                Some(format!("source NDI « {name} » absente : en attente"))
            }
            #[cfg(target_os = "windows")]
            Phase::Spout { receiver, name }
                if !(self.shown.is_some() && receiver.is_connected()) =>
            {
                Some(format!("émetteur Spout « {name} » absent : en attente"))
            }
            _ => None,
        }
    }

    pub(crate) fn late_frames(&self) -> u64 {
        self.late_frames
    }
}

/// Size of a live frame in pixels (cameras deliver pixels, not HAP).
fn frame_size(frame: &Frame) -> (u32, u32) {
    match frame {
        Frame::Hap(_) => (0, 0),
        Frame::Rgba(image) => (image.width, image.height),
        Frame::Yuv(image) => (image.width, image.height),
    }
}
