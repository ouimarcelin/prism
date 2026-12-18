//! The engine driven frame by frame, with media playing inside vector
//! shapes.
//!
//! Needs a GPU with BC texture support; otherwise the tests print a notice
//! and pass.

#![allow(clippy::unwrap_used)]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use prism_core::vector::{Anchor, Appearance, Paint, Pos, Scene};
use prism_core::{Bpm, Composition, Effect, FrameRate, MediaSource, Resolution};
use prism_engine::{Command, Engine, EngineState, Output, ProgramOutput};
use prism_media::BlockFormat;
use prism_media::test_support::{
    Compression, Image, MovOptions, encode_image, solid_plane, write_mov,
};
use prism_render::{Gpu, read_texture};

const FPS: f64 = 60.0;
const SIZE: (u16, u16) = (32, 16);

fn gpu() -> Option<Arc<Gpu>> {
    match Gpu::headless() {
        Ok(gpu) if gpu.supports_block_compression() => Some(Arc::new(gpu)),
        Ok(_) => {
            eprintln!("skipping engine test: no BC texture support");
            None
        }
        Err(error) => {
            eprintln!("skipping engine test: {error}");
            None
        }
    }
}

/// A one-second HAP clip at 60 fps where frame `i` has green level `4 i`,
/// which RGB565 stores exactly: the green channel names the frame.
fn numbered_clip(dir: &Path) -> PathBuf {
    let frames: Vec<_> = (0..60u8)
        .map(|i| {
            let texture = solid_plane(
                BlockFormat::Bc1,
                SIZE.0.into(),
                SIZE.1.into(),
                [0, i * 4, 0, 255],
            );
            encode_image(Image::Rgb, &texture, Compression::Snappy)
        })
        .collect();
    let path = dir.join("numbered.mov");
    write_mov(
        &mut File::create(&path).unwrap(),
        &MovOptions::hap(*b"Hap1", SIZE.0, SIZE.1, 60),
        &frames,
    )
    .unwrap();
    path
}

/// A one-second HAP clip of a single color.
fn resolution() -> Resolution {
    Resolution {
        width: SIZE.0.into(),
        height: SIZE.1.into(),
    }
}

fn composition() -> Composition {
    Composition::new(
        "test",
        resolution(),
        FrameRate {
            numerator: 60,
            denominator: 1,
        },
    )
    .unwrap()
}

/// A scene of the size of the composition with one shape covering all of
/// it, filled with `source`.
fn filled(source: MediaSource) -> Scene {
    let mut scene = Scene::new("test");
    scene.resolution = resolution();
    let corners = [(0.0, 0.0), (32.0, 0.0), (32.0, 16.0), (0.0, 16.0)]
        .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
        .to_vec();
    let id = scene.add_shape(None, "plein", corners, true).unwrap();
    scene.find_mut(id).unwrap().appearance = Appearance::new(Some(Paint::Source { source }), None);
    scene
}

fn file(path: impl Into<PathBuf>) -> MediaSource {
    MediaSource::File { path: path.into() }
}

fn generator(kind: &str, params: &[(&str, f32)]) -> MediaSource {
    let mut generator = Effect::new(kind);
    for (name, value) in params {
        generator.set_param(*name, *value);
    }
    MediaSource::Generator { generator }
}

/// Drives the engine with simulated time, one frame period per tick.
struct Driver {
    state: EngineState,
    gpu: Arc<Gpu>,
    now: Instant,
}

impl Driver {
    fn new(gpu: Arc<Gpu>, composition: Composition) -> Self {
        Self {
            state: EngineState::new(Arc::clone(&gpu), composition),
            gpu,
            now: Instant::now(),
        }
    }

    /// A driver showing `scene`.
    fn showing(gpu: Arc<Gpu>, composition: Composition, scene: Scene) -> Self {
        let mut driver = Self::new(gpu, composition);
        driver.state.set_scenes(vec![scene]);
        driver.state.show_scene(Some(0));
        driver
    }

    fn tick(&mut self) {
        self.tick_and_wait();
        self.now += Duration::from_secs_f64(1.0 / FPS);
    }

    /// Renders a frame and waits for the GPU, as a real frame period would:
    /// back-to-back ticks would otherwise outrun the GPU and skip frames.
    fn tick_and_wait(&mut self) {
        self.state.tick(self.now);
        let _ = self
            .gpu
            .device
            .poll(prism_render::wgpu::PollType::wait_indefinitely());
    }

    /// Ticks without advancing time until `done`, giving decoding threads
    /// real time to work. Fails after ten seconds: the first use of a system
    /// decoder, with the other tests running, can take a while.
    fn settle(&mut self, done: impl Fn(&mut Self) -> bool) {
        let limit = Instant::now() + Duration::from_secs(10);
        loop {
            self.tick_and_wait();
            if done(self) {
                return;
            }
            assert!(
                Instant::now() < limit,
                "engine did not settle: {:?}",
                self.state.status()
            );
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// A pixel of the program image.
    fn pixel(&self, x: usize, y: usize) -> [f32; 4] {
        let program = self.state.program();
        let width = program.resolution().width as usize;
        read_texture(&self.gpu.device, &self.gpu.queue, program.texture()).unwrap()[y * width + x]
    }

    /// Green level of the program image, as a frame number of the numbered clip.
    fn program_frame(&self) -> usize {
        (self.pixel(0, 0)[1] * 63.0).round() as usize
    }

    /// Ticks until the program is not black.
    fn wait_for_picture(&mut self) {
        self.settle(|driver| driver.pixel(8, 8)[3] > 0.5);
    }
}

#[test]
fn a_movie_plays_inside_a_shape() {
    let Some(gpu) = gpu() else { return };
    let dir = tempfile::tempdir().unwrap();
    let scene = filled(file(numbered_clip(dir.path())));
    let mut driver = Driver::showing(gpu, composition(), scene);
    driver.wait_for_picture();
    let first = driver.program_frame();
    // Half a second later, the movie went on.
    for _ in 0..30 {
        driver.tick();
    }
    driver.settle(|driver| driver.program_frame() > first + 10);
    assert!(driver.program_frame() <= 59);
}

#[test]
fn missing_media_is_reported_and_leaves_the_shape_empty() {
    let Some(gpu) = gpu() else { return };
    let scene = filled(file("/does/not/exist.mov"));
    let mut driver = Driver::showing(gpu, composition(), scene);
    driver.settle(|driver| !driver.state.status().source_problems.is_empty());
    let problems = driver.state.status().source_problems;
    assert!(problems[0].contains("cannot open"), "{problems:?}");
    assert_eq!(driver.pixel(8, 8)[3], 0.0);
}

#[test]
fn render_thread_runs_at_the_composition_rate() {
    let Some(gpu) = gpu() else { return };
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::start(gpu, composition()).unwrap();
    engine.set_scenes(vec![filled(file(numbered_clip(dir.path())))]);
    engine.show_scene(Some(0));

    // Shared CI machines can be slow: wait for frames rather than assume a
    // minimum speed.
    let limit = Instant::now() + Duration::from_secs(10);
    while engine.status().frames < 30 {
        assert!(
            Instant::now() < limit,
            "engine stalled: {:?}",
            engine.status()
        );
        thread::sleep(Duration::from_millis(20));
    }

    // The thread renders continuously, never faster than the composition.
    let start = (Instant::now(), engine.status().frames);
    thread::sleep(Duration::from_millis(1000));
    let rendered = engine.status().frames - start.1;
    let rate = rendered as f64 / start.0.elapsed().as_secs_f64();
    assert!(rendered > 0, "no frame rendered in a second");
    assert!(
        rate < 66.0,
        "{rate} frames per second for a 60 fps composition"
    );
    assert_eq!(engine.program().resolution().width, 32);
    drop(engine);
}

/// Counts the frames presented to it.
struct CountingOutput(Arc<AtomicUsize>);

impl Output for CountingOutput {
    fn present(&mut self, _gpu: &Gpu, program: &ProgramOutput) {
        assert_eq!(program.resolution().width, 32);
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn outputs_receive_every_frame_until_removed() {
    let Some(gpu) = gpu() else { return };
    let mut driver = Driver::new(gpu, composition());
    let first = Arc::new(AtomicUsize::new(0));
    let second = Arc::new(AtomicUsize::new(0));
    driver.state.apply(Command::AddOutput {
        id: 1,
        output: Box::new(CountingOutput(Arc::clone(&first))),
    });
    driver.state.apply(Command::AddOutput {
        id: 2,
        output: Box::new(CountingOutput(Arc::clone(&second))),
    });
    for _ in 0..3 {
        driver.tick();
    }
    driver.state.apply(Command::RemoveOutput { id: 1 });
    for _ in 0..2 {
        driver.tick();
    }
    assert_eq!(first.load(Ordering::SeqCst), 3);
    assert_eq!(second.load(Ordering::SeqCst), 5);
    assert_eq!(driver.state.output_count(), 1);
}

/// Writes a `SIZE` PNG of one opaque color.
fn solid_png(path: &Path, rgb: [u8; 3]) {
    let (width, height) = (u32::from(SIZE.0), u32::from(SIZE.1));
    let data: Vec<u8> = (0..width * height).flat_map(|_| rgb).collect();
    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(File::create(path).unwrap()),
        width,
        height,
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&data)
        .unwrap();
}

#[test]
fn image_sequences_and_stills_play_like_movies() {
    let Some(gpu) = gpu() else { return };
    let dir = tempfile::tempdir().unwrap();
    let frames = dir.path().join("frames");
    std::fs::create_dir(&frames).unwrap();
    // Three frames at 10 per second, green level naming the frame.
    for index in 0..3u8 {
        solid_png(
            &frames.join(format!("f{}.png", index + 1)),
            [0, index * 4, 0],
        );
    }
    let sequence = MediaSource::ImageSequence {
        path: frames,
        frame_rate: 10.0,
    };
    let mut driver = Driver::showing(Arc::clone(&gpu), composition(), filled(sequence));
    driver.wait_for_picture();
    // 0.15 s later: second frame.
    for _ in 0..9 {
        driver.tick();
    }
    driver.settle(|driver| driver.program_frame() == 1);

    // A still image: one frame, shown as long as the scene is on.
    let still = dir.path().join("still.png");
    solid_png(&still, [0, 8, 0]);
    let mut driver = Driver::showing(gpu, composition(), filled(file(&still)));
    driver.settle(|driver| driver.program_frame() == 2);
    for _ in 0..30 {
        driver.tick();
    }
    assert_eq!(driver.program_frame(), 2);
}

#[cfg(target_os = "macos")]
#[test]
fn h264_movies_play_through_avfoundation() {
    let Some(gpu) = gpu() else { return };
    // 30 frames at 30 per second: ten red, ten green, ten blue.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../media/tests/fixtures/rgb-thirds-h264.mp4");
    let mut driver = Driver::showing(gpu, composition(), filled(file(path)));
    driver.wait_for_picture();
    // Half a second later, a green frame.
    for _ in 0..30 {
        driver.tick();
    }
    driver.settle(|driver| {
        let pixel = driver.pixel(16, 8);
        pixel[1] > pixel[0] && pixel[1] > pixel[2]
    });
}

#[test]
fn stutters_are_counted_after_the_start() {
    let Some(gpu) = gpu() else { return };
    let mut driver = Driver::new(gpu, composition());
    // A slow start is not a stutter.
    driver.tick_and_wait();
    driver.now += Duration::from_millis(200);
    for _ in 0..130 {
        driver.tick();
    }
    let status = driver.state.status();
    assert_eq!(status.hitches, 0);
    assert_eq!(status.last_hitch, None);
    assert_eq!(status.gpu_skips, 0);
    assert!(status.worst_gpu_latency_ms > 0.0);
    assert!(
        (status.worst_interval_ms - 1000.0 / 60.0).abs() < 0.5,
        "{}",
        status.worst_interval_ms
    );
    assert!(status.worst_steps.total_ms() > 0.0);

    // One frame shown 50 ms after the previous one.
    driver.now += Duration::from_millis(33);
    driver.tick();
    let status = driver.state.status();
    assert_eq!(status.hitches, 1);
    assert!(
        (status.worst_interval_ms - 50.0).abs() < 0.5,
        "{}",
        status.worst_interval_ms
    );
    let hitch = status.last_hitch.unwrap();
    assert_eq!(hitch.frame, status.frames);
    assert!((hitch.interval_ms - 50.0).abs() < 0.5, "{hitch:?}");
    // The delay came from the clock, not from the previous frame.
    assert!(hitch.previous.total_ms() < 25.0, "{hitch:?}");
}

#[test]
fn beats_follow_the_tempo_taps_and_resync() {
    let Some(gpu) = gpu() else { return };
    let mut comp = composition();
    comp.tempo = Bpm::new(120.0);
    let mut driver = Driver::new(gpu, comp.clone());

    // A bar starts now: one second later, two beats have passed.
    driver.state.apply(Command::Resync { at: driver.now });
    for _ in 0..=60 {
        driver.tick();
    }
    let status = driver.state.status();
    assert_eq!(status.bpm, 120.0);
    assert!((status.beat - 2.0).abs() < 1e-6, "{}", status.beat);

    // A tap at 90 BPM sets the tempo and puts a beat on the tap.
    driver.state.apply(Command::Tap {
        at: driver.now,
        bpm: 90.0,
    });
    driver.tick();
    let status = driver.state.status();
    assert_eq!(status.bpm, 90.0);
    assert!(
        (status.beat - status.beat.round()).abs() < 1e-9,
        "{}",
        status.beat
    );

    // A tempo change in the composition starts from the last frame: one
    // frame at 60 BPM later, the position moved by 1/60 of a beat.
    let before = status.beat;
    comp.tempo = Bpm::new(60.0);
    driver.state.set_composition(comp);
    driver.tick();
    let status = driver.state.status();
    assert_eq!(status.bpm, 60.0);
    assert!(
        (status.beat - before - 1.0 / 60.0).abs() < 1e-6,
        "{}",
        status.beat
    );
}

#[test]
fn settings_follow_the_bands_of_the_sound() {
    let Some(gpu) = gpu() else { return };
    // White solid color whose brightness follows the bass.
    let mut source = generator("solid", &[]);
    source
        .generator_mut()
        .unwrap()
        .audio
        .insert("brightness".into(), prism_core::Band::Bass);
    let mut driver = Driver::showing(Arc::clone(&gpu), composition(), filled(source));
    let levels = driver.state.audio_levels();
    let brightness = |driver: &mut Driver| {
        driver.tick();
        driver.pixel(8, 8)[0]
    };
    assert!(brightness(&mut driver) < 0.01);
    levels.set([0.0, 0.75, 0.0, 0.0]);
    let loud = brightness(&mut driver);
    assert!((loud - 0.75).abs() < 0.01, "{loud}");
}

#[test]
fn a_missing_camera_is_reported() {
    let Some(gpu) = gpu() else { return };
    let camera = MediaSource::Camera {
        id: "absent".into(),
        name: "Caméra absente".into(),
    };
    let mut driver = Driver::showing(gpu, composition(), filled(camera));
    driver.settle(|driver| !driver.state.status().source_problems.is_empty());
}

#[cfg(target_os = "macos")]
#[test]
fn an_absent_syphon_server_is_waited_for() {
    let Some(gpu) = gpu() else { return };
    let syphon = MediaSource::Syphon {
        app: "Nulle part".into(),
        name: "Rien".into(),
    };
    let mut driver = Driver::showing(gpu, composition(), filled(syphon));
    driver.settle(|driver| !driver.state.status().source_problems.is_empty());
}

#[test]
fn an_ndi_source_is_waited_for_or_explained() {
    let Some(gpu) = gpu() else { return };
    let ndi = MediaSource::Ndi {
        name: "NULLE PART (Rien)".into(),
    };
    let mut driver = Driver::showing(gpu, composition(), filled(ndi));
    driver.settle(|driver| !driver.state.status().source_problems.is_empty());
    let message = driver.state.status().source_problems.remove(0);
    // Without the NDI library or the `ndi` feature, the source says why.
    let expected = match prism_engine::ndi_status() {
        Ok(_) => "en attente",
        Err(_) => "NDI",
    };
    assert!(message.contains(expected), "{message}");
}

/// Records the size of the image of one screen at each frame.
struct ScreenOutput(prism_core::ScreenId, Arc<Mutex<Vec<Option<u32>>>>);

impl Output for ScreenOutput {
    fn present(&mut self, _gpu: &Gpu, _program: &ProgramOutput) {
        unreachable!("screens are presented through present_images");
    }

    fn present_images(&mut self, _gpu: &Gpu, images: &prism_engine::OutputImages<'_>) {
        let width = images.screen(self.0).map(|image| image.resolution().width);
        self.1.lock().unwrap().push(width);
    }
}

#[test]
fn screens_of_the_stage_are_drawn_for_the_outputs() {
    let Some(gpu) = gpu() else { return };
    let mut comp = composition();
    let screen = comp.stage.add_screen("Projecteur", 24, 12).unwrap();
    let mut driver = Driver::new(gpu, comp.clone());
    let seen = Arc::new(Mutex::new(Vec::new()));
    driver.state.apply(Command::AddOutput {
        id: 1,
        output: Box::new(ScreenOutput(screen, Arc::clone(&seen))),
    });
    driver.tick();
    assert_eq!(driver.state.screen_count(), 1);
    // A new size makes a new image; a removed screen is no longer drawn.
    comp.stage
        .screen_mut(screen)
        .unwrap()
        .set_size(40, 20)
        .unwrap();
    driver.state.set_composition(comp.clone());
    driver.tick();
    comp.stage.remove_screen(screen);
    driver.state.set_composition(comp);
    driver.tick();
    assert_eq!(driver.state.screen_count(), 0);
    assert_eq!(*seen.lock().unwrap(), [Some(24), Some(40), None]);
}

#[test]
fn the_simulation_is_drawn_while_the_stage_asks_for_it() {
    let Some(gpu) = gpu() else { return };
    let mut comp = composition();
    comp.stage.add_screen("A", 40, 20).unwrap();
    comp.stage.add_screen("B", 40, 20).unwrap();
    comp.stage.simulation.overlap = 10;
    let mut driver = Driver::new(gpu, comp.clone());
    driver.tick();
    assert!(driver.state.simulation_image().is_none());
    comp.stage.simulation.enabled = true;
    driver.state.set_composition(comp);
    driver.tick();
    let image = driver.state.simulation_image().unwrap();
    assert_eq!(image.resolution().width, 70);
}

/// The criterion of phase 4, rehearsed: two projectors overlapping on a
/// strip, each fading its edge there, give an even image.
#[test]
fn two_blended_projectors_show_no_seam_in_the_simulation() {
    let Some(gpu) = gpu() else { return };
    let source = generator("solid", &[("brightness", 0.6)]);
    let mut comp = composition();
    // Composition 32 pixels wide, spread over two projectors of 40 pixels
    // sharing 16: each shows 20 composition pixels, 8 of them shared.
    comp.stage.add_screen("Gauche", 40, 16).unwrap();
    comp.stage.add_screen("Droite", 40, 16).unwrap();
    comp.stage.simulation.overlap = 16;
    comp.stage.spread();
    comp.stage.simulation.enabled = true;
    comp.stage.simulation.overlap = 16;
    let mut driver = Driver::showing(Arc::clone(&gpu), comp, filled(source));
    driver.tick();
    driver.tick();
    let image = driver.state.simulation_image().unwrap();
    assert_eq!(image.resolution().width, 64);
    let pixels = read_texture(&gpu.device, &gpu.queue, image.texture()).unwrap();
    for x in 0..64 {
        let value = pixels[8 * 64 + x][0];
        assert!((value - 0.6).abs() < 0.02, "pixel {x}: {value}");
    }
    // Without the fades, the strip is plainly brighter.
    let mut comp = driver.state.composition().clone();
    for screen in comp
        .stage
        .screens()
        .iter()
        .map(prism_core::Screen::id)
        .collect::<Vec<_>>()
    {
        comp.stage.screen_mut(screen).unwrap().slices[0].blend = Default::default();
    }
    driver.state.set_composition(comp);
    driver.tick();
    let pixels = read_texture(&gpu.device, &gpu.queue, image.texture()).unwrap();
    assert!(pixels[8 * 64 + 32][0] > 0.75, "{}", pixels[8 * 64 + 32][0]);
}

/// The criterion of phase 5, first half: an Art-Net LED strip follows the
/// image.
#[test]
fn an_art_net_strip_follows_the_image() {
    let Some(gpu) = gpu() else { return };
    let receiver = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    receiver
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let port = receiver.local_addr().unwrap().port();

    let mut comp = composition();
    comp.lighting.enabled = true;
    comp.lighting.target = format!("127.0.0.1:{port}");
    comp.lighting.rate = 60.0;
    let strip = comp.lighting.add_strip("Bande", 10);
    comp.lighting.fixture_mut(strip).unwrap().universe = 3;
    let source = generator("solid", &[("saturation", 1.0)]);
    let mut driver = Driver::showing(Arc::clone(&gpu), comp, filled(source));

    // Ticks until a universe arrives whose first pixel is `color`.
    let wait_for = |driver: &mut Driver, color: [u8; 3]| {
        let limit = Instant::now() + Duration::from_secs(5);
        let mut buffer = [0u8; 1024];
        loop {
            driver.tick();
            if let Ok(length) = receiver.recv(&mut buffer)
                && let Some((universe, channels)) = prism_dmx::artnet::parse_dmx(&buffer[..length])
                && channels[..3] == color
            {
                assert_eq!(universe, 3);
                assert_eq!(channels[27..30], color, "tenth pixel");
                assert_eq!(channels[30..33], [0, 0, 0], "past the strip");
                return;
            }
            assert!(Instant::now() < limit, "no universe with {color:?}");
        }
    };
    wait_for(&mut driver, [255, 0, 0]);
    let green = generator("solid", &[("saturation", 1.0), ("hue", 120.0)]);
    driver.state.set_scenes(vec![filled(green)]);
    wait_for(&mut driver, [0, 255, 0]);
    assert!(driver.state.status().dmx_sent > 0);
    assert_eq!(driver.state.status().dmx_error, None);
}

#[test]
fn a_patch_mixes_its_nodes_into_the_shape() {
    use prism_core::{BlendMode, NodeKind, Patch, Unit};
    let Some(gpu) = gpu() else { return };
    let solid = |hue: f32| {
        let mut generator = Effect::new("solid");
        generator.set_param("hue", hue);
        generator.set_param("saturation", 1.0);
        NodeKind::Generator { generator }
    };
    let mut patch = Patch::default();
    let output = patch.output().unwrap();
    let plasma = patch.source_of(output, 0).unwrap();
    patch.remove(plasma);
    let red = patch.add(solid(0.0), [0.0, 0.0]);
    let blue = patch.add(solid(240.0), [0.0, 0.0]);
    let mix = patch.add(
        NodeKind::Mix {
            blend: BlendMode::Add,
            amount: Unit::new(1.0),
        },
        [0.0, 0.0],
    );
    assert!(patch.connect(red, mix, 0));
    assert!(patch.connect(blue, mix, 1));
    assert!(patch.connect(mix, output, 0));
    let mut driver = Driver::showing(
        Arc::clone(&gpu),
        composition(),
        filled(MediaSource::Patch { patch }),
    );
    for _ in 0..3 {
        driver.tick();
    }
    let pixel = driver.pixel(8, 8);
    // Red plus blue: magenta.
    assert!(
        pixel[0] > 0.9 && pixel[2] > 0.9 && pixel[1] < 0.1,
        "{pixel:?}"
    );
}

#[test]
fn a_3d_object_shows_the_program_as_its_projector_sees_it() {
    use prism_core::{MeshSource, Object3d};
    let Some(gpu) = gpu() else { return };
    let source = generator("solid", &[("saturation", 1.0)]);
    let mut comp = composition();
    let screen = comp.stage.add_screen("Objet", 64, 36).unwrap();
    let screen = comp.stage.screen_mut(screen).unwrap();
    // No slice: only the cube, in the middle of the projector's image.
    screen.slices.clear();
    screen.objects.push(Object3d::new("Cube", MeshSource::Cube));
    let mut driver = Driver::showing(Arc::clone(&gpu), comp, filled(source));
    for _ in 0..3 {
        driver.tick();
    }
    let images = driver.state.screen_images();
    let (_, image) = images.first().unwrap();
    let pixels = read_texture(&gpu.device, &gpu.queue, image.texture()).unwrap();
    let centre = pixels[18 * 64 + 32];
    let corner = pixels[0];
    assert!(centre[0] > 0.9 && centre[1] < 0.1, "centre {centre:?}");
    assert!(corner[0] < 0.01, "corner {corner:?}");
}
