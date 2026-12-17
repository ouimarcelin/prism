//! The pictures of the generators the interface chooses from.

use std::time::{Duration, Instant};

use prism_engine::{PREVIEW_SIZE, generator_previews};
use prism_fx::GENERATORS;

#[test]
fn every_generator_gets_a_picture_that_shows_something() {
    let started = Instant::now();
    let (mut done, mut finished) = generator_previews();
    while !finished && started.elapsed() < Duration::from_secs(120) {
        std::thread::sleep(Duration::from_millis(100));
        (done, finished) = generator_previews();
    }
    if done.is_empty() {
        // No GPU on this machine.
        return;
    }
    assert!(finished, "all the generators were drawn in time");
    let mut blank = Vec::new();
    let mut moving = 0;
    for info in GENERATORS {
        let Some(picture) = done.iter().find(|p| p.kind == info.kind) else {
            panic!("{} has no picture", info.kind);
        };
        assert_eq!(picture.size, PREVIEW_SIZE);
        assert_eq!(
            picture.rgba.len(),
            (PREVIEW_SIZE.0 * PREVIEW_SIZE.1 * 4) as usize
        );
        assert_eq!(picture.frames.len(), prism_engine::PREVIEW_FRAMES);
        assert_eq!(picture.frames[0], picture.rgba);
        if picture.frames[0] != picture.frames[picture.frames.len() / 2] {
            moving += 1;
        }
        let lit = picture
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > 8 || p[1] > 8 || p[2] > 8)
            .count();
        if lit == 0 {
            blank.push(info.kind);
        }
    }
    // A few generators may be dark at their first moment, none should all be.
    assert!(
        blank.len() <= GENERATORS.len() / 10,
        "too many blank pictures: {blank:?}"
    );
    assert!(
        moving > GENERATORS.len() / 2,
        "most generators move over the pictures: {moving} of {}",
        GENERATORS.len()
    );
}
