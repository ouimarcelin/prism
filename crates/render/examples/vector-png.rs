//! Draws the first vector scene of a project to a PNG, over a dark grey.
//!
//! `cargo run -p prism-render --example vector-png -- project.prism out.png`

use prism_core::Project;
use prism_render::{Gpu, VectorRenderer, WORKING_FORMAT, read_texture};

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: vector-png project.prism out.png");
        return;
    };
    let project = match Project::load(&input) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("cannot read {input}: {error}");
            return;
        }
    };
    let Some(scene) = project.scenes.first() else {
        eprintln!("{input} holds no scene");
        return;
    };
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(error) => {
            eprintln!("no GPU: {error}");
            return;
        }
    };
    let size = scene.resolution;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("vector png"),
        size: wgpu::Extent3d {
            width: size.width,
            height: size.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: WORKING_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut renderer = VectorRenderer::new(&gpu);
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    renderer.encode(
        &gpu.device,
        &gpu.queue,
        &mut encoder,
        scene,
        &[],
        &[],
        &view,
        size,
    );
    gpu.queue.submit([encoder.finish()]);
    let Ok(pixels) = read_texture(&gpu.device, &gpu.queue, &texture) else {
        eprintln!("cannot read the image back");
        return;
    };
    let background = 0.12;
    let bytes: Vec<u8> = pixels
        .iter()
        .flat_map(|[r, g, b, a]| {
            [r, g, b].map(|c| ((c + background * (1.0 - a)).clamp(0.0, 1.0) * 255.0).round() as u8)
        })
        .collect();
    let file = match std::fs::File::create(&output) {
        Ok(file) => file,
        Err(error) => {
            eprintln!("cannot create {output}: {error}");
            return;
        }
    };
    let mut encoder = png::Encoder::new(file, size.width, size.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let written = encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&bytes));
    match written {
        Ok(()) => println!("written {output}"),
        Err(error) => eprintln!("cannot write {output}: {error}"),
    }
}
