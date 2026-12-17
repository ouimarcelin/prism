//! A paint of the selection as a block with a header and one row: the
//! title with its menu of kinds and its add button, then a pill holding
//! the swatch, the hex code and the opacity, the eye and the remove
//! button. The block of the outline adds its weight and dashes.

use egui::{Color32, Sense, Stroke, StrokeKind, vec2};
use prism_core::vector::{Paint, StrokeStyle};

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

/// Where the paint put aside by the eye waits, per item and paint.
fn stash_id(ui: &egui::Ui, salt: &str, owner: u64) -> egui::Id {
    ui.make_persistent_id(("paint-stash", salt, owner))
}

/// One paint of the selection: `paint`, or what the eye put aside for
/// `owner`. `start` is the paint the add button creates. `extra` draws the
/// rows under the colour row. Returns whether the paint changed.
pub(crate) fn paint_block(
    ui: &mut egui::Ui,
    salt: &str,
    owner: u64,
    title: &str,
    paint: &mut Option<Paint>,
    start: Paint,
    extra: impl FnOnce(&mut egui::Ui, bool),
) -> bool {
    let palette = theme::palette(ui);
    let stash = stash_id(ui, salt, owner);
    let mut hidden: Option<Paint> = ui.data(|d| d.get_temp(stash));
    if paint.is_some() {
        hidden = None;
    }
    let before = (paint.clone(), hidden.clone());
    let kind = kind_of(paint.as_ref().or(hidden.as_ref()));
    let has_row = paint.is_some() || hidden.is_some();

    // Header: title, then the kinds and the add button at the right.
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(title)
                .family(theme::semibold())
                .size(theme::SIZE_BODY + 1.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if bare_icon_button(ui, Glyph::Plus, "Ajouter", !has_row).clicked() {
                *paint = Some(start.clone());
            }
            let kinds =
                bare_icon_button(ui, Glyph::Grid, "Type : couleur, dégradé, source…", has_row);
            egui::Popup::menu(&kinds).show(|ui| {
                for option in Kind::ALL {
                    if option == Kind::None {
                        continue;
                    }
                    if ui
                        .selectable_label(option == kind, option.label())
                        .clicked()
                        && option != kind
                    {
                        let mut now = paint.clone().or_else(|| hidden.take());
                        choose(option, &mut now);
                        *paint = now;
                        ui.close();
                    }
                }
            });
        });
    });

    if has_row {
        let shown = paint.clone().or_else(|| hidden.clone());
        let off = paint.is_none();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_2;
            // The pill.
            let width = ui.available_width() - 2.0 * theme::CONTROL_HEIGHT - 2.0 * theme::SPACE_2;
            egui::Frame::new()
                .fill(palette.bg_secondary)
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin::symmetric(6, 0))
                .show(ui, |ui| {
                    ui.set_width(width.max(120.0) - 12.0);
                    ui.set_height(theme::CONTROL_HEIGHT);
                    ui.add_enabled_ui(!off, |ui| {
                        pill(ui, salt, owner, paint, shown.as_ref(), kind)
                    });
                });
            let (glyph, tip) = if off {
                (Glyph::EyeOff, "Afficher")
            } else {
                (Glyph::Eye, "Masquer")
            };
            if bare_icon_button(ui, glyph, tip, true).clicked() {
                if off {
                    *paint = hidden.take();
                } else {
                    hidden = paint.take();
                }
            }
            if bare_icon_button(ui, Glyph::Minus, "Retirer", true).clicked() {
                *paint = None;
                hidden = None;
            }
        });
        if !off {
            paint_details(ui, &format!("{salt}-{owner}"), paint);
        }
        extra(ui, off);
    }

    match &hidden {
        Some(paint) => ui.data_mut(|d| {
            d.insert_temp(stash, paint.clone());
        }),
        None => ui.data_mut(|d| d.remove::<Paint>(stash)),
    }
    (paint.clone(), hidden) != before
}

/// Swatch, code and opacity of a paint.
fn pill(
    ui: &mut egui::Ui,
    salt: &str,
    owner: u64,
    paint: &mut Option<Paint>,
    shown: Option<&Paint>,
    kind: Kind,
) {
    let palette = theme::palette(ui);
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = theme::SPACE_2;
        ui.spacing_mut().interact_size.x = 28.0;
        match (paint.as_mut(), shown) {
            (Some(Paint::Solid { color }), _) => {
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
                let key = ui.make_persistent_id(("hex", salt, owner));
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
                if ui
                    .add(
                        egui::DragValue::new(&mut percent)
                            .range(0.0..=100.0)
                            .speed(0.5)
                            .max_decimals(0)
                            .suffix(" %"),
                    )
                    .changed()
                {
                    color[3] = percent / 100.0;
                }
            }
            (_, Some(Paint::Solid { color })) => {
                // Put aside by the eye: shown, not editable.
                let [r, g, b, a] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect, 3.0, Color32::from_rgba_unmultiplied(r, g, b, a));
                ui.label(hex_of(*color));
            }
            _ => {
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                ui.painter().rect_filled(rect, 3.0, palette.bg_strong);
                ui.painter().rect_stroke(
                    rect,
                    3.0,
                    Stroke::new(1.0, palette.border),
                    StrokeKind::Inside,
                );
                ui.label(kind.label());
            }
        }
    });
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
                        ui.add(
                            egui::DragValue::new(&mut style.width)
                                .range(0.0..=400.0)
                                .speed(0.5)
                                .max_decimals(1)
                                .suffix(" px"),
                        );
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
