//! The paints of the selection as stacks, like layers: a header with the
//! title and its add menu, then a row per paint, front first. A row holds
//! a pill with the swatch, the hex code and the opacity, the button that
//! folds its settings, the buttons that move it in the stack, the eye and
//! the remove button. The stack of the outline adds its weight and dashes.

use egui::{Color32, Sense, Stroke, StrokeKind, vec2};
use prism_core::MediaSource;
use prism_core::vector::{Gradient, Paint, Stack, State, StrokeStyle};
use prism_fx::find_generator;

use super::icons::{Glyph, bare_icon_button, draw_glyph};
use super::paint::{Kind, choose, kind_of, paint_details};
use crate::theme;

/// Dash lengths of the dashed line choices, drawn then skipped.
const DASHES: [(&str, &[f32]); 3] = [
    ("Aucun", &[]),
    ("Tirets", &[8.0, 8.0]),
    ("Pointillés", &[2.0, 6.0]),
];

/// `rrggbb` of a colour, in capitals.
pub(crate) fn hex_of(color: [f32; 4]) -> String {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "{:02X}{:02X}{:02X}",
        byte(color[0]),
        byte(color[1]),
        byte(color[2])
    )
}

/// The colour of a typed `rrggbb` (or `rgb`, with or without `#`), keeping
/// the opacity of `from`.
pub(crate) fn parse_hex(text: &str, from: [f32; 4]) -> Option<[f32; 4]> {
    let digits = text.trim().trim_start_matches('#');
    let full = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => digits.to_owned(),
        _ => return None,
    };
    let value = u32::from_str_radix(&full, 16).ok()?;
    let channel = |shift: u32| ((value >> shift) & 0xff) as f32 / 255.0;
    Some([channel(16), channel(8), channel(0), from[3]])
}

/// One stack of paints of the selection (the fills or the outlines): a
/// header with the title and the add menu, then a row per paint, the
/// front-most first like the layers. A row holds the pill (swatch, code and
/// opacity), the button that unfolds the details of the paint, the buttons
/// that bring it forward or send it back, the eye and the remove button.
/// `start` is the colour the add menu creates. `extra` draws what is under
/// the rows (the weight and dashes of an outline); it is told whether no
/// paint is drawn.
pub(crate) fn paint_stack(
    ui: &mut egui::Ui,
    stack: Stack,
    owner: u64,
    title: &str,
    state: &mut State,
    start: Paint,
    extra: impl FnOnce(&mut egui::Ui, bool),
) {
    let (noun, tag) = match stack {
        Stack::Fills => ("un remplissage", "fills"),
        Stack::Strokes => ("un tracé", "strokes"),
    };
    let fold_key = ui.make_persistent_id(("paint-fold", tag, owner));
    let count = state.stack(stack).len();
    let mut folds: Vec<Option<bool>> = ui.data(|d| d.get_temp(fold_key)).unwrap_or_default();
    folds.resize(count, None);

    // Header: the title, and the add menu at the right.
    let mut added: Option<Paint> = None;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(title)
                .family(theme::semibold())
                .size(theme::SIZE_BODY + 1.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let plus = bare_icon_button(ui, Glyph::Plus, &format!("Ajouter {noun}"), true);
            egui::Popup::menu(&plus).show(|ui| {
                // The pictures of the generators start drawing now, so that
                // they are there when one is picked.
                let _ = prism_engine::generator_previews();
                for option in Kind::ALL {
                    if option == Kind::None || !ui.button(option.label()).clicked() {
                        continue;
                    }
                    if option == Kind::Colour {
                        added = Some(start.clone());
                    } else {
                        let mut made = None;
                        choose(option, &mut made);
                        added = made;
                    }
                    ui.close();
                }
            });
        });
    });
    if let Some(paint) = added {
        state.add_paint(stack, paint);
        folds.push(None);
    }

    enum Action {
        Forward(usize),
        Back(usize),
        Eye(usize),
        Remove(usize),
        Fold(usize, bool),
    }
    let mut action = None;
    let count = state.stack(stack).len();
    let palette = theme::palette(ui);
    for index in (0..count).rev() {
        if index + 1 < count {
            ui.add_space(theme::SPACE_1);
        }
        let off = state.is_hidden(stack, index);
        let kind = kind_of(state.stack(stack).get(index));
        let folded = folds[index].unwrap_or(kind == Kind::Colour);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_2;
            let buttons = if count > 1 { 5.0 } else { 3.0 };
            let width =
                ui.available_width() - buttons * theme::CONTROL_HEIGHT - buttons * theme::SPACE_2;
            egui::Frame::new()
                .fill(palette.bg_secondary)
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin::symmetric(6, 0))
                .show(ui, |ui| {
                    ui.set_width(width.max(96.0) - 12.0);
                    ui.set_height(theme::CONTROL_HEIGHT);
                    ui.add_enabled_ui(!off, |ui| {
                        if let Some(paint) = state.paint_mut(stack, index) {
                            pill(ui, (tag, owner, index), paint);
                        }
                    });
                });
            if bare_icon_button(
                ui,
                Glyph::Sliders,
                if folded {
                    "Déplier les réglages"
                } else {
                    "Replier les réglages"
                },
                true,
            )
            .clicked()
            {
                action = Some(Action::Fold(index, !folded));
            }
            if count > 1 {
                if bare_icon_button(ui, Glyph::Up, "Avancer d'un rang", index + 1 < count).clicked()
                {
                    action = Some(Action::Forward(index));
                }
                if bare_icon_button(ui, Glyph::Down, "Reculer d'un rang", index > 0).clicked() {
                    action = Some(Action::Back(index));
                }
            }
            let (glyph, tip) = if off {
                (Glyph::EyeOff, "Afficher")
            } else {
                (Glyph::Eye, "Masquer")
            };
            if bare_icon_button(ui, glyph, tip, true).clicked() {
                action = Some(Action::Eye(index));
            }
            if bare_icon_button(ui, Glyph::Minus, "Retirer", true).clicked() {
                action = Some(Action::Remove(index));
            }
        });
        if !folded && !off {
            let salt = format!("{tag}-{owner}-{index}");
            if let Some(paint) = state.paint_mut(stack, index) {
                ui.add_space(theme::SPACE_1);
                kind_row(ui, &salt, paint);
                paint_details(ui, &salt, paint);
                ui.add_space(theme::SPACE_1);
            }
        }
    }

    match action {
        Some(Action::Fold(index, folded)) => folds[index] = Some(folded),
        Some(Action::Eye(index)) => {
            let hidden = state.is_hidden(stack, index);
            state.set_hidden(stack, index, !hidden);
        }
        Some(Action::Remove(index)) => {
            state.remove_paint(stack, index);
            folds.remove(index);
        }
        Some(Action::Forward(index)) => {
            state.move_paint(stack, index, index + 1);
            folds.swap(index, index + 1);
        }
        Some(Action::Back(index)) => {
            state.move_paint(stack, index, index - 1);
            folds.swap(index, index - 1);
        }
        None => {}
    }
    ui.data_mut(|d| d.insert_temp(fold_key, folds));

    if count > 0 {
        extra(ui, state.visible(stack).next().is_none());
    }
}

/// The kind of a paint, changeable.
fn kind_row(ui: &mut egui::Ui, salt: &str, paint: &mut Paint) {
    let kind = kind_of(Some(paint));
    ui.horizontal(|ui| {
        super::section::property_label(ui, "Type");
        egui::ComboBox::from_id_salt(("paint kind", salt))
            .selected_text(kind.label())
            .show_ui(ui, |ui| {
                for option in Kind::ALL {
                    if option == Kind::None {
                        continue;
                    }
                    if ui
                        .selectable_label(option == kind, option.label())
                        .clicked()
                        && option != kind
                    {
                        let mut now = Some(paint.clone());
                        if choose(option, &mut now)
                            && let Some(made) = now
                        {
                            *paint = made;
                        }
                    }
                }
            });
    });
}

/// What a paint looks like in its row: a swatch and, for a colour, its code
/// and opacity; for the others, a picture and a name.
fn pill(ui: &mut egui::Ui, at: (&str, u64, usize), paint: &mut Paint) {
    let palette = theme::palette(ui);
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = theme::SPACE_2;
        ui.spacing_mut().interact_size.x = 28.0;
        match paint {
            Paint::Solid { color } => {
                let [r, g, b, a] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                let mut swatch = Color32::from_rgba_unmultiplied(r, g, b, a);
                if egui::color_picker::color_edit_button_srgba(
                    ui,
                    &mut swatch,
                    egui::color_picker::Alpha::OnlyBlend,
                )
                .changed()
                {
                    *color = swatch.to_srgba_unmultiplied().map(|c| f32::from(c) / 255.0);
                }
                // The code, kept as typed while the field has the keyboard.
                let key = ui.make_persistent_id(("hex", at));
                let mut text = ui
                    .data(|d| d.get_temp::<String>(key))
                    .unwrap_or_else(|| hex_of(*color));
                let field = ui.add(
                    egui::TextEdit::singleline(&mut text)
                        .frame(egui::Frame::new())
                        .desired_width(64.0)
                        .char_limit(7),
                );
                if field.changed()
                    && let Some(parsed) = parse_hex(&text, *color)
                {
                    *color = parsed;
                }
                if field.has_focus() {
                    ui.data_mut(|d| d.insert_temp(key, text));
                } else {
                    ui.data_mut(|d| d.remove::<String>(key));
                }
                divider(ui, palette.border);
                let mut percent = color[3] * 100.0;
                let opacity = ui.add(
                    egui::DragValue::new(&mut percent)
                        .range(0.0..=100.0)
                        .speed(0.5)
                        .max_decimals(0)
                        .suffix(" %"),
                );
                if opacity.changed() {
                    color[3] = percent / 100.0;
                }
                if super::random::random_menu(&opacity) {
                    let stack = if at.0 == "fills" {
                        Stack::Fills
                    } else {
                        Stack::Strokes
                    };
                    super::random::ask(ui.ctx(), super::random::Ask::PaintOpacity(stack, at.2));
                }
            }
            other => {
                let (rect, _) = ui.allocate_exact_size(vec2(26.0, 16.0), Sense::hover());
                let name = match other {
                    Paint::Gradient(gradient) => {
                        gradient_swatch(ui.painter(), rect, gradient);
                        "Dégradé".to_owned()
                    }
                    Paint::Source { source } => source_swatch(ui, rect, source),
                    Paint::Solid { .. } => String::new(),
                };
                ui.add(egui::Label::new(name).truncate());
            }
        }
    });
}

/// A gradient across `rect`, stop by stop.
fn gradient_swatch(painter: &egui::Painter, rect: egui::Rect, gradient: &Gradient) {
    let colour = |c: [f32; 4]| {
        let [r, g, b, a] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        Color32::from_rgba_unmultiplied(r, g, b, a)
    };
    let mut mesh = egui::Mesh::default();
    for (position, color) in &gradient.stops {
        let x = rect.left() + rect.width() * position.clamp(0.0, 1.0);
        let at = mesh.vertices.len() as u32;
        mesh.colored_vertex(egui::pos2(x, rect.top()), colour(*color));
        mesh.colored_vertex(egui::pos2(x, rect.bottom()), colour(*color));
        if at >= 2 {
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The picture of a source: the generator's own, or a plain frame. Returns
/// the name shown beside it.
fn source_swatch(ui: &egui::Ui, rect: egui::Rect, source: &MediaSource) -> String {
    let palette = theme::palette(ui);
    match source {
        MediaSource::Generator { generator } => {
            let texture = super::generator_picker::picture(ui.ctx(), &generator.kind, true);
            super::generator_picker::draw_picture(ui, rect, texture.as_ref(), 3.0);
            find_generator(&generator.kind)
                .map_or("Générateur".to_owned(), |i| i.label.to_owned())
        }
        other => {
            ui.painter().rect_filled(rect, 3.0, palette.bg_strong);
            ui.painter().rect_stroke(
                rect,
                3.0,
                Stroke::new(1.0, palette.border),
                StrokeKind::Inside,
            );
            match other {
                MediaSource::Camera { name, .. } if !name.is_empty() => name.clone(),
                MediaSource::Camera { .. } => "Caméra".to_owned(),
                MediaSource::File { path } => path
                    .file_name()
                    .map_or("Fichier".to_owned(), |n| n.to_string_lossy().into_owned()),
                _ => "Source".to_owned(),
            }
        }
    }
}

fn divider(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, theme::CONTROL_HEIGHT - 8.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color);
}

/// Weight, dashes and, behind the sliders, ends and corners of the outline.
pub(crate) fn stroke_rows(ui: &mut egui::Ui, style: &mut StrokeStyle, off: bool) {
    let palette = theme::palette(ui);
    let more_key = ui.make_persistent_id("stroke-more");
    let mut more = ui
        .data_mut(|d| d.get_persisted::<bool>(more_key))
        .unwrap_or(false);
    ui.add_enabled_ui(!off, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_2;
            let half = (ui.available_width() - theme::CONTROL_HEIGHT - 2.0 * theme::SPACE_2) / 2.0;
            // Weight.
            egui::Frame::new()
                .fill(palette.bg_secondary)
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin::symmetric(6, 0))
                .show(ui, |ui| {
                    ui.set_width(half - 12.0);
                    ui.set_height(theme::CONTROL_HEIGHT);
                    ui.horizontal_centered(|ui| {
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        draw_glyph(
                            ui.painter(),
                            rect,
                            Glyph::Weight,
                            palette.text_secondary,
                            1.0,
                        );
                        response.on_hover_text("Épaisseur");
                        let width = ui.add(
                            egui::DragValue::new(&mut style.width)
                                .range(0.0..=400.0)
                                .speed(0.5)
                                .max_decimals(1)
                                .suffix(" px"),
                        );
                        if super::random::random_menu(&width) {
                            super::random::ask(ui.ctx(), super::random::Ask::StrokeWidth);
                        }
                    });
                });
            // Dashes.
            let current = DASHES
                .iter()
                .find(|(_, dash)| *dash == style.dash.as_slice())
                .map_or("Personnalisé", |(name, _)| name);
            ui.scope(|ui| {
                ui.spacing_mut().interact_size.x = half;
                egui::ComboBox::from_id_salt("stroke dashes")
                    .selected_text(current)
                    .width(half - 24.0)
                    .show_ui(ui, |ui| {
                        for (name, dash) in DASHES {
                            if ui.selectable_label(current == name, name).clicked() {
                                style.dash = dash.to_vec();
                            }
                        }
                    });
            });
            if bare_icon_button(ui, Glyph::Sliders, "Bouts et coins", true).clicked() {
                more = !more;
            }
        });
        if more {
            ends(ui, style);
        }
    });
    ui.data_mut(|d| d.insert_persisted(more_key, more));
}

fn ends(ui: &mut egui::Ui, style: &mut StrokeStyle) {
    use prism_core::vector::{Cap, Join};
    const CAPS: [(Cap, &str); 3] = [
        (Cap::Butt, "Plat"),
        (Cap::Round, "Rond"),
        (Cap::Square, "Carré"),
    ];
    const JOINS: [(Join, &str); 3] = [
        (Join::Miter, "Pointu"),
        (Join::Round, "Rond"),
        (Join::Bevel, "Biseau"),
    ];
    ui.horizontal(|ui| {
        super::section::property_label(ui, "Bouts");
        let at = CAPS.iter().position(|(c, _)| *c == style.cap).unwrap_or(0);
        if let Some(index) = super::section::segmented(ui, "Bouts", &CAPS.map(|(_, n)| n), at) {
            style.cap = CAPS[index].0;
        }
    });
    ui.horizontal(|ui| {
        super::section::property_label(ui, "Coins");
        let at = JOINS
            .iter()
            .position(|(j, _)| *j == style.join)
            .unwrap_or(0);
        if let Some(index) = super::section::segmented(ui, "Coins", &JOINS.map(|(_, n)| n), at) {
            style.join = JOINS[index].0;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{hex_of, parse_hex};

    #[test]
    fn codes_round_trip_and_keep_the_opacity() {
        let color = [1.0, 0.5, 0.0, 0.4];
        assert_eq!(hex_of(color), "FF8000");
        let back = parse_hex("ff8000", color).unwrap();
        assert!((back[1] - 128.0 / 255.0).abs() < 1e-3);
        assert_eq!(back[3], 0.4);
        assert_eq!(parse_hex("#fff", color).unwrap()[..3], [1.0, 1.0, 1.0]);
        assert!(parse_hex("12", color).is_none());
        assert!(parse_hex("gggggg", color).is_none());
    }
}
