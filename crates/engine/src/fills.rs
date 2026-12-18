//! The animated sources that vector shapes are painted with.
//!
//! A scene can fill or outline a shape with a generator, a patch, a media
//! file or a camera. Each distinct source of the scene on show plays in a
//! stream of its own, at the size of the scene, and the vector renderer
//! reads the image of each stream as the colour of the shapes that use it.

use prism_core::{Effect, MediaSource, Playback};
use prism_fx::{EffectRenderer, FrameTime};
use prism_render::wgpu;
use prism_render::{FrameUploader, Gpu};

use crate::random::Random;
use crate::stream::ClipStream;

/// The streams of the sources of the scene on show.
#[derive(Default)]
pub(crate) struct SceneFills {
    /// The source as the scene holds it now, with the stream playing it.
    streams: Vec<(MediaSource, ClipStream)>,
}

impl SceneFills {
    /// Makes the streams match `wanted`: new sources start playing at
    /// `launched` (beat position and seconds of the engine), sources no
    /// longer wanted stop. A generator whose settings changed keeps its
    /// stream, since its settings are read at every frame.
    pub(crate) fn sync(&mut self, wanted: &[MediaSource], launched: (f64, f64)) {
        let mut old: Vec<Option<(MediaSource, ClipStream)>> = std::mem::take(&mut self.streams)
            .into_iter()
            .map(Some)
            .collect();
        let mut next: Vec<Option<(MediaSource, ClipStream)>> = Vec::with_capacity(wanted.len());
        // Exactly the same source first, so that two generators of one
        // kind keep their own streams while neither changes.
        for source in wanted {
            let found = old
                .iter_mut()
                .find(|slot| slot.as_ref().is_some_and(|(current, _)| current == source));
            next.push(found.and_then(Option::take));
        }
        for (source, slot) in wanted.iter().zip(next.iter_mut()) {
            if slot.is_some() {
                continue;
            }
            let found = old.iter_mut().find(|candidate| {
                candidate
                    .as_ref()
                    .is_some_and(|(current, _)| current.same_media(source))
            });
            *slot = found
                .and_then(Option::take)
                .map(|(_, stream)| (source.clone(), stream));
        }
        self.streams = wanted
            .iter()
            .zip(next)
            .map(|(source, slot)| {
                slot.unwrap_or_else(|| {
                    (
                        source.clone(),
                        ClipStream::open(source.clone(), Playback::default(), launched),
                    )
                })
            })
            .collect();
    }

    /// Stops every stream.
    pub(crate) fn clear(&mut self) {
        self.streams.clear();
    }

    /// Frames the streams showed late.
    pub(crate) fn late_frames(&self) -> u64 {
        self.streams
            .iter()
            .map(|(_, stream)| stream.late_frames())
            .sum()
    }

    /// What stops sources from playing: a file that does not open, a
    /// camera that is gone.
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut problems: Vec<String> = Vec::new();
        for (_, stream) in &self.streams {
            if let Some(problem) = stream.problem()
                && !problems.contains(&problem)
            {
                problems.push(problem);
            }
        }
        problems
    }

    /// How many streams play.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.streams.len()
    }

    pub(crate) fn advance(&mut self, elapsed: f64, tick: f64, random: &mut Random) {
        for (_, stream) in &mut self.streams {
            stream.receive();
            stream.advance(elapsed, tick, random);
        }
    }

    pub(crate) fn upload(
        &mut self,
        gpu: &Gpu,
        uploader: &mut FrameUploader,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        for (_, stream) in &mut self.streams {
            stream.upload(gpu, uploader, encoder);
        }
    }

    /// Records the image of each generated source, at `size` pixels;
    /// `blank` stands for the image a generator does not read.
    pub(crate) fn draw(
        &mut self,
        renderer: &EffectRenderer,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        time: FrameTime,
        blank: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        for (source, stream) in &mut self.streams {
            let mut time = time;
            (time.launch_beat, time.launch_seconds) = stream.launched();
            if let Some(patch) = source.patch() {
                stream.draw_patch(renderer, gpu, encoder, patch, &[], time, blank, size);
            } else if let Some(generator) = source.generator()
                && stream.is_generator()
            {
                let effects: [&Effect; 1] = [generator];
                stream.generate(renderer, gpu, encoder, &effects, time, blank, size);
            }
        }
    }

    /// The image each source shows now; a source with no frame yet is left
    /// out.
    pub(crate) fn images(&self) -> Vec<(MediaSource, &wgpu::TextureView)> {
        self.streams
            .iter()
            .filter_map(|(source, stream)| Some((source.clone(), stream.view()?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use prism_core::MediaSource;

    use super::SceneFills;

    fn camera(name: &str) -> MediaSource {
        MediaSource::Camera {
            id: name.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn streams_follow_the_sources_of_the_scene() {
        let mut fills = SceneFills::default();
        fills.sync(&[camera("a"), camera("b")], (0.0, 0.0));
        assert_eq!(fills.len(), 2);
        fills.sync(&[camera("b")], (0.0, 0.0));
        assert_eq!(fills.len(), 1);
        fills.sync(&[], (0.0, 0.0));
        assert_eq!(fills.len(), 0);
    }
}
