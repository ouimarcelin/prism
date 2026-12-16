//! Editing what fills a shape or draws its outline: a colour, a gradient,
//! or an animated source (generator, camera, file).

use egui::Color32;
use prism_core::vector::{Gradient, Paint};
use prism_core::{Effect, MediaSource};
use prism_fx::{GENERATORS, find_generator};

use crate::document::{IMAGE_EXTENSIONS, VIDEO_EXTENSIONS};

/// The kinds of paint the panel offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    None,
    Colour,
    Gradient,
    Generator,
    Camera,
    File,
}

impl Kind {
    pub(crate) const ALL: [Self; 6] = [
        Self::None,
        Self::Colour,
        Self::Gradient,
        Self::Generator,
        Self::Camera,
        Self::File,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::None => "Aucun",
            Self::Colour => "Couleur",
            Self::Gradient => "Dégradé",
            Self::Generator => "Générateur",
            Self::Camera => "Caméra",
            Self::File => "Fichier",
        }
    }
}

/// The kind of `paint`. Sources that have no entry of their own (patch,
/// Syphon, NDI…) count as generators: they keep their own settings.
pub(crate) fn kind_of(paint: Option<&Paint>) -> Kind {
    match paint {
        None => Kind::None,
        Some(Paint::Solid { .. }) => Kind::Colour,
        Some(Paint::Gradient(_)) => Kind::Gradient,
        Some(Paint::Source { source }) => match source {
            MediaSource::Camera { .. } => Kind::Camera,
            MediaSource::File { .. } | MediaSource::ImageSequence { .. } => Kind::File,
            _ => Kind::Generator,
        },
    }
}

const FIRST_COLOUR: [f32; 4] = [1.0, 0.3, 0.6, 1.0];
const SECOND_COLOUR: [f32; 4] = [0.2, 0.7, 1.0, 1.0];

/// The paint to start from when the user picks `kind`, given what the
/// shape has now: colours carry over where they make sense.
pub(crate) fn start_paint(kind: Kind, current: Option<&Paint>) -> Option<Paint> {
    let colour = match current {
        Some(Paint::Solid { color }) => Some(*color),
        Some(Paint::Gradient(g)) => g.stops.first().map(|s| s.1),
        _ => None,
    };
    match kind {
        Kind::None => None,
        Kind::Colour => Some(Paint::Solid {
            color: colour.unwrap_or([1.0; 4]),
        }),
        Kind::Gradient => {
            let from = colour.unwrap_or(FIRST_COLOUR);
            Some(Paint::Gradient(Gradient {
                stops: vec![(0.0, from), (1.0, SECOND_COLOUR)],
                angle: 0.0,
            }))
        }
        Kind::Generator => {
            let mut generator = Effect::new("gradient");
            generator.set_param("speed", 0.3);
            Some(Paint::Source {
                source: MediaSource::Generator { generator },
            })
        }
        // A camera or a file is chosen in the next step: until then the
        // shape keeps what it had.
        Kind::Camera | Kind::File => current.cloned(),
    }
}

fn to_colour32(color: [f32; 4]) -> Color32 {
    let [r, g, b, a] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

fn colour_button(ui: &mut egui::Ui, color: &mut [f32; 4]) -> bool {
    let mut shown = to_colour32(*color);
    let changed = egui::color_picker::color_edit_button_srgba(
        ui,
        &mut shown,
        egui::color_picker::Alpha::OnlyBlend,
    )
    .changed();
    if changed {
        *color = shown.to_srgba_unmultiplied().map(|c| f32::from(c) / 255.0);
    }
    changed
}

/// Settings of a generator: its kind, then one control per setting.
fn generator_editor(ui: &mut egui::Ui, id: &str, generator: &mut Effect) -> bool {
    let mut changed = false;
    let Some(info) = find_generator(&generator.kind) else {
        ui.label(egui::RichText::new("Générateur inconnu").weak());
        return false;
    };
    egui::ComboBox::from_id_salt((id, "generator"))
        .selected_text(info.label)
        .show_ui(ui, |ui| {
            for known in GENERATORS {
                if ui
                    .selectable_label(known.kind == info.kind, known.label)
                    .clicked()
                    && known.kind != info.kind
                {
                    crate::effects::switch_generator(generator, known);
                    changed = true;
                }
            }
        });
    // Settings follow the kind that may just have changed.
    let Some(info) = find_generator(&generator.kind) else {
        return changed;
    };
    let own = info.common.unwrap_or(info.params.len());
    for param in &info.params[..own] {
        let mut value = generator.param(param.id).unwrap_or(param.default);
        let before = value;
        ui.horizontal(|ui| {
            ui.label(param.label);
            if param.choices.is_empty() {
                ui.add(egui::Slider::new(&mut value, param.min..=param.max));
            } else {
                let at = (value.round().max(0.0) as usize).min(param.choices.len() - 1);
                egui::ComboBox::from_id_salt((id, param.id))
                    .selected_text(param.choices[at])
                    .show_ui(ui, |ui| {
                        for (index, name) in param.choices.iter().enumerate() {
                            ui.selectable_value(&mut value, index as f32, *name);
                        }
                    });
            }
        });
        if value != before {
            generator.set_param(param.id, value);
            changed = true;
        }
    }
    changed
}

/// Shows the editor of one paint, under `label`. Returns whether it
/// changed.
pub(crate) fn paint_editor(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    paint: &mut Option<Paint>,
) -> bool {
    let mut changed = false;
    let kind = kind_of(paint.as_ref());
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt((id, "kind"))
            .selected_text(kind.label())
            .show_ui(ui, |ui| {
                for option in Kind::ALL {
                    if ui
                        .selectable_label(option == kind, option.label())
                        .clicked()
                        && option != kind
                    {
                        changed |= choose(option, paint);
                    }
                }
            });
        match paint {
            Some(Paint::Solid { color }) => changed |= colour_button(ui, color),
            Some(Paint::Gradient(gradient)) => {
                for stop in &mut gradient.stops {
                    changed |= colour_button(ui, &mut stop.1);
                }
            }
            _ => {}
        }
    });
    match paint {
        Some(Paint::Gradient(gradient)) => {
            ui.horizontal(|ui| {
                ui.label("Angle");
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut gradient.angle)
                            .suffix("°")
                            .speed(1.0),
                    )
                    .changed();
            });
        }
        Some(Paint::Source { source }) => match source {
            MediaSource::Generator { generator } => {
                changed |= generator_editor(ui, id, generator);
            }
            MediaSource::Camera { name, .. } => {
                let current = name.clone();
                egui::ComboBox::from_id_salt((id, "camera"))
                    .selected_text(if current.is_empty() {
                        "Choisir…"
                    } else {
                        &current
                    })
                    .show_ui(ui, |ui| {
                        let cameras = prism_engine::cameras();
                        if cameras.is_empty() {
                            ui.label(egui::RichText::new("Aucune caméra").weak());
                        }
                        for (camera_id, camera_name) in cameras {
                            if ui
                                .selectable_label(camera_name == current, &camera_name)
                                .clicked()
                            {
                                *source = MediaSource::Camera {
                                    id: camera_id,
                                    name: camera_name,
                                };
                                changed = true;
                            }
                        }
                    });
            }
            MediaSource::File { path } => {
                let name = path
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                if ui.button(format!("{name}…")).clicked() {
                    changed |= pick_file(source);
                }
            }
            _ => {
                ui.label(egui::RichText::new("Source gardée telle quelle").weak());
            }
        },
        _ => {}
    }
    changed
}

/// Applies the kind picked in the menu. A file is asked for at once, a
/// camera is the first one found; when there is none the paint stays as it
/// was.
fn choose(kind: Kind, paint: &mut Option<Paint>) -> bool {
    match kind {
        Kind::File => {
            let mut source = MediaSource::File {
                path: std::path::PathBuf::new(),
            };
            if !pick_file(&mut source) {
                return false;
            }
            *paint = Some(Paint::Source { source });
            true
        }
        Kind::Camera => {
            let Some((id, name)) = prism_engine::cameras().into_iter().next() else {
                return false;
            };
            *paint = Some(Paint::Source {
                source: MediaSource::Camera { id, name },
            });
            true
        }
        _ => {
            *paint = start_paint(kind, paint.as_ref());
            true
        }
    }
}

fn pick_file(source: &mut MediaSource) -> bool {
    let extensions: Vec<&str> = VIDEO_EXTENSIONS
        .iter()
        .chain(&IMAGE_EXTENSIONS)
        .copied()
        .collect();
    match rfd::FileDialog::new()
        .add_filter("Vidéos et images", &extensions)
        .pick_file()
    {
        Some(path) => {
            *source = MediaSource::File { path };
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use prism_core::MediaSource;
    use prism_core::vector::Paint;

    use super::{Kind, kind_of, start_paint};

    fn solid(color: [f32; 4]) -> Option<Paint> {
        Some(Paint::Solid { color })
    }

    #[test]
    fn every_paint_has_the_kind_it_was_made_for() {
        for kind in [Kind::None, Kind::Colour, Kind::Gradient, Kind::Generator] {
            assert_eq!(kind_of(start_paint(kind, None).as_ref()), kind);
        }
        let camera = Some(Paint::Source {
            source: MediaSource::Camera {
                id: "x".into(),
                name: "x".into(),
            },
        });
        assert_eq!(kind_of(camera.as_ref()), Kind::Camera);
        let file = Some(Paint::Source {
            source: MediaSource::File {
                path: "a.mov".into(),
            },
        });
        assert_eq!(kind_of(file.as_ref()), Kind::File);
    }

    #[test]
    fn colours_carry_over_between_a_colour_and_a_gradient() {
        let red = [1.0, 0.0, 0.0, 1.0];
        let gradient = start_paint(Kind::Gradient, solid(red).as_ref());
        let Some(Paint::Gradient(g)) = &gradient else {
            panic!("a gradient")
        };
        assert_eq!(g.stops[0].1, red);
        assert_eq!(g.stops.len(), 2);
        assert_eq!(
            start_paint(Kind::Colour, gradient.as_ref()),
            solid(red),
            "the first stop comes back"
        );
    }

    #[test]
    fn picking_a_file_or_a_camera_keeps_what_the_shape_had_until_one_is_chosen() {
        let red = solid([1.0, 0.0, 0.0, 1.0]);
        assert_eq!(start_paint(Kind::File, red.as_ref()), red);
        assert_eq!(start_paint(Kind::Camera, None), None);
    }

    #[test]
    fn no_paint_removes_the_paint() {
        assert_eq!(start_paint(Kind::None, solid([1.0; 4]).as_ref()), None);
    }
}
