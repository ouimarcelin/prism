//! Writes a project holding one vector scene: a red rectangle, a gradient
//! circle and a star with a white outline, and a strip filled with a moving
//! generator.
//!
//! `cargo run -p prism-core --example demo-scene -- [output.prism]`

use std::f32::consts::TAU;

use prism_core::vector::{Anchor, Appearance, Gradient, Paint, Pos, Scene};
use prism_core::{Effect, MediaSource};
use prism_core::{Project, Resolution};

fn rectangle(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Anchor> {
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        .map(|(x, y)| Anchor::corner(Pos::new(x, y)))
        .to_vec()
}

fn circle(cx: f32, cy: f32, r: f32) -> Vec<Anchor> {
    let k = 0.552_284_8 * r;
    vec![
        Anchor::smooth(Pos::new(cx + r, cy), Pos::new(cx + r, cy + k)),
        Anchor::smooth(Pos::new(cx, cy + r), Pos::new(cx - k, cy + r)),
        Anchor::smooth(Pos::new(cx - r, cy), Pos::new(cx - r, cy - k)),
        Anchor::smooth(Pos::new(cx, cy - r), Pos::new(cx + k, cy - r)),
    ]
}

fn star(cx: f32, cy: f32, outer: f32, inner: f32) -> Vec<Anchor> {
    (0..10)
        .map(|i| {
            let radius = if i % 2 == 0 { outer } else { inner };
            let angle = TAU * i as f32 / 10.0 - TAU / 4.0;
            Anchor::corner(Pos::new(
                cx + radius * angle.cos(),
                cy + radius * angle.sin(),
            ))
        })
        .collect()
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "demo-vectoriel.prism".into());
    let mut scene = Scene::new("Démonstration");
    scene.resolution = Resolution::HD_1080;
    let paint = |color: [f32; 4]| Some(Paint::Solid { color });

    let wall = scene.add_shape(None, "Mur", rectangle(120.0, 200.0, 760.0, 900.0), true);
    let orb = scene.add_shape(None, "Sphère", circle(1100.0, 460.0, 260.0), true);
    let sun = scene.add_shape(None, "Étoile", star(1560.0, 700.0, 240.0, 100.0), true);
    let (Ok(wall), Ok(orb), Ok(sun)) = (wall, orb, sun) else {
        eprintln!("the demo shapes are valid by construction");
        return;
    };
    let gradient = Paint::Gradient(Gradient {
        stops: vec![(0.0, [1.0, 0.24, 0.5, 1.0]), (1.0, [0.1, 0.8, 1.0, 1.0])],
        angle: 45.0,
    });
    let appearances = [
        (wall, paint([0.9, 0.1, 0.1, 1.0]), None),
        (orb, Some(gradient), None),
        (
            sun,
            paint([1.0, 0.8, 0.1, 1.0]),
            paint([1.0, 1.0, 1.0, 1.0]),
        ),
    ];
    for (id, fill, stroke) in appearances {
        if let Some(item) = scene.find_mut(id) {
            item.appearance = Appearance::new(fill, stroke);
            item.appearance.stroke_style.width = 8.0;
        }
    }
    // A strip painted with a generator that moves on its own.
    if let Ok(strip) = scene.add_shape(None, "Bande", rectangle(120.0, 940.0, 1800.0, 1040.0), true)
        && let Some(item) = scene.find_mut(strip)
    {
        let mut generator = Effect::new("gradient");
        generator.set_param("speed", 0.6);
        item.appearance = Appearance::new(
            Some(Paint::Source {
                source: MediaSource::Generator { generator },
            }),
            None,
        );
    }
    let mut project = Project::default();
    project.scenes.push(scene);
    match project.save(&path) {
        Ok(()) => println!("written {path}"),
        Err(error) => eprintln!("cannot write {path}: {error}"),
    }
}
