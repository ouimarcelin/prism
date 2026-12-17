//! The settings of a scene: name, format, rate and fade, with the common
//! formats one click away.

use egui::{Color32, FontFamily, FontId, Sense, Stroke, vec2};
use prism_core::vector::Scene;
use prism_core::{FrameRate, MAX_DIMENSION, Resolution};

use crate::theme::{self, Emphasis};

/// Common formats, by name.
const FORMATS: [(&str, u32, u32); 6] = [
    ("HD 720p", 1280, 720),
    ("Full HD", 1920, 1080),
    ("QHD", 2560, 1440),
    ("4K", 3840, 2160),
    ("Vertical", 1080, 1920),
    ("Carré", 1080, 1080),
];
const FRAME_RATES: [u32; 5] = [24, 25, 30, 50, 60];
const MIN_DIMENSION: u32 = 16;

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The shape of a format: `16:9` when the reduced terms are small, a
/// decimal otherwise (`1.78:1`).
pub(crate) fn ratio_label(size: Resolution) -> String {
    let divisor = gcd(size.width, size.height).max(1);
    let (w, h) = (size.width / divisor, size.height / divisor);
    if w <= 32 && h <= 32 {
        format!("{w}:{h}")
    } else {
        format!("{:.2}:1", size.width as f32 / size.height.max(1) as f32)
    }
}

/// Which side the user changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Width,
    Height,
}

/// `from` with one side set to `value` and the other following to keep the
/// shape, inside the limits.
pub(crate) fn keep_ratio(from: Resolution, side: Side, value: u32) -> Resolution {
    let value = value.clamp(MIN_DIMENSION, MAX_DIMENSION);
    let other = |from_side: u32, to_side: u32| {
        let scaled = (u64::from(value) * u64::from(to_side) + u64::from(from_side) / 2)
            / u64::from(from_side.max(1));
        (scaled as u32).clamp(MIN_DIMENSION, MAX_DIMENSION)
    };
    match side {
        Side::Width => Resolution {
            width: value,
            height: other(from.width, from.height),
        },
        Side::Height => Resolution {
            width: other(from.height, from.width),
            height: value,
        },
    }
}

/// Gives every scene the format and rate of the scene at `index`. Returns
/// whether anything changed.
pub(crate) fn apply_to_all(scenes: &mut [Scene], index: usize) -> bool {
    let Some((resolution, frame_rate)) = scenes.get(index).map(|s| (s.resolution, s.frame_rate))
    else {
        return false;
    };
    let mut changed = false;
    for scene in scenes.iter_mut() {
        if scene.resolution != resolution || scene.frame_rate != frame_rate {
            scene.resolution = resolution;
            scene.frame_rate = frame_rate;
            changed = true;
        }
    }
    changed
}

/// A title for a group of settings.
fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(theme::SPACE_2);
    ui.label(egui::RichText::new(text).semibold());
    ui.add_space(2.0);
}

/// A choice among several, as a chip: lit when it is the current one.
pub(crate) fn choice(ui: &mut egui::Ui, label: &str, on: bool) -> egui::Response {
    let palette = theme::palette(ui);
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::new(theme::SIZE_BODY, FontFamily::Proportional),
        if on { Color32::WHITE } else { palette.text },
    );
    let (rect, response) = ui.allocate_exact_size(
        vec2(galley.size().x + 20.0, theme::CONTROL_HEIGHT),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, label.to_owned())
    });
    let fill = if on {
        palette.brand
    } else if response.hovered() {
        palette.bg_tertiary
    } else {
        palette.bg_secondary
    };
    let painter = ui.painter();
    painter.rect_filled(rect, theme::RADIUS, fill);
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        if on { Color32::WHITE } else { palette.text },
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            theme::RADIUS,
            Stroke::new(1.5, palette.brand_text),
            egui::StrokeKind::Outside,
        );
    }
    response
}

/// A chip that switches `value`, lit while it is on.
pub(crate) fn toggle(ui: &mut egui::Ui, label: &str, value: &mut bool) -> egui::Response {
    let mut response = choice(ui, label, *value);
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response
}

/// The settings of `scenes[index]`; edits go straight to the scene.
pub(crate) fn scene_settings(ui: &mut egui::Ui, scenes: &mut [Scene], index: usize) {
    let palette = theme::palette(ui);
    let lock_id = ui.make_persistent_id("scene-ratio-lock");
    let mut keep = ui
        .data_mut(|d| d.get_persisted::<bool>(lock_id))
        .unwrap_or(true);
    let count = scenes.len();
    let Some(scene) = scenes.get_mut(index) else {
        ui.label("Aucune scène.");
        return;
    };

    heading(ui, "Nom");
    ui.add_sized(
        [ui.available_width(), theme::CONTROL_HEIGHT],
        egui::TextEdit::singleline(&mut scene.name),
    );

    heading(ui, "Format");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (name, w, h) in FORMATS {
            let size = Resolution {
                width: w,
                height: h,
            };
            if choice(ui, name, scene.resolution == size)
                .on_hover_text(format!("{w} × {h}"))
                .clicked()
            {
                scene.resolution = size;
            }
        }
    });
    ui.add_space(theme::SPACE_1);
    ui.horizontal(|ui| {
        let from = scene.resolution;
        let (mut width, mut height) = (from.width, from.height);
        let w = ui.add(
            egui::DragValue::new(&mut width)
                .range(MIN_DIMENSION..=MAX_DIMENSION)
                .suffix(" px"),
        );
        ui.label("×");
        let h = ui.add(
            egui::DragValue::new(&mut height)
                .range(MIN_DIMENSION..=MAX_DIMENSION)
                .suffix(" px"),
        );
        if w.changed() {
            scene.resolution = if keep {
                keep_ratio(from, Side::Width, width)
            } else {
                Resolution {
                    width,
                    height: from.height,
                }
            };
        } else if h.changed() {
            scene.resolution = if keep {
                keep_ratio(from, Side::Height, height)
            } else {
                Resolution {
                    width: from.width,
                    height,
                }
            };
        }
        ui.label(egui::RichText::new(ratio_label(scene.resolution)).color(palette.text_tertiary));
    });
    if ui
        .checkbox(&mut keep, "Garder les proportions")
        .on_hover_text("Changer la largeur règle la hauteur, et inversement")
        .changed()
    {
        ui.data_mut(|d| d.insert_persisted(lock_id, keep));
    }

    heading(ui, "Cadence");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        let current = scene.frame_rate;
        for fps in FRAME_RATES {
            let rate = FrameRate {
                numerator: fps,
                denominator: 1,
            };
            if choice(ui, &format!("{fps} i/s"), current == rate).clicked() {
                scene.frame_rate = rate;
            }
        }
        if !FRAME_RATES
            .iter()
            .any(|f| current.numerator == *f && current.denominator == 1)
        {
            // A rate set elsewhere (29,97 for example): shown, kept.
            choice(ui, &format!("{:.2} i/s", current.as_f64()), true);
        }
    });

    heading(ui, "Fondu");
    ui.horizontal(|ui| {
        ui.add(
            egui::DragValue::new(&mut scene.transition_ms)
                .range(0..=10_000)
                .suffix(" ms")
                .speed(10),
        );
        ui.label(egui::RichText::new("quand on rappelle cette scène").color(palette.text_tertiary));
    });

    if count > 1 {
        ui.add_space(theme::SPACE_3);
        ui.separator();
        ui.add_space(theme::SPACE_1);
        if ui
            .button("Appliquer le format et la cadence à toutes les scènes")
            .clicked()
        {
            apply_to_all(scenes, index);
        }
    }
}

#[cfg(test)]
mod tests {
    use prism_core::vector::Scene;
    use prism_core::{FrameRate, Resolution};

    use super::{Side, apply_to_all, keep_ratio, ratio_label};

    fn size(width: u32, height: u32) -> Resolution {
        Resolution { width, height }
    }

    #[test]
    fn the_ratio_is_reduced_or_given_as_a_decimal() {
        assert_eq!(ratio_label(size(1920, 1080)), "16:9");
        assert_eq!(ratio_label(size(1080, 1920)), "9:16");
        assert_eq!(ratio_label(size(1000, 1000)), "1:1");
        assert_eq!(ratio_label(size(1366, 768)), "1.78:1");
    }

    #[test]
    fn one_side_drags_the_other_along_inside_the_limits() {
        let hd = size(1920, 1080);
        assert_eq!(keep_ratio(hd, Side::Width, 1280), size(1280, 720));
        assert_eq!(keep_ratio(hd, Side::Height, 540), size(960, 540));
        let small = keep_ratio(hd, Side::Width, 1);
        assert_eq!(small.width, 16);
        assert!(small.height >= 16);
        let huge = keep_ratio(size(100, 400), Side::Width, 16_384);
        assert_eq!(huge.height, 16_384, "the other side stops at the limit");
    }

    #[test]
    fn the_format_of_one_scene_goes_to_all() {
        let mut scenes = vec![Scene::new("a"), Scene::new("b"), Scene::new("c")];
        scenes[1].resolution = size(1280, 720);
        scenes[1].frame_rate = FrameRate {
            numerator: 30,
            denominator: 1,
        };
        assert!(apply_to_all(&mut scenes, 1));
        assert!(scenes.iter().all(|s| s.resolution == size(1280, 720)));
        assert!(scenes.iter().all(|s| s.frame_rate.numerator == 30));
        assert!(!apply_to_all(&mut scenes, 1), "nothing left to change");
        assert!(!apply_to_all(&mut scenes, 9), "no such scene");
    }
}
