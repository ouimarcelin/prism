//! Choosing a generator by looking at all of them: a button showing the
//! current one, and under it a window with a small picture of every
//! generator of the catalog, searchable by name.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use egui::{Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, vec2};
use prism_core::Effect;
use prism_engine::{GeneratorPreview, generator_previews};
use prism_fx::{GENERATORS, find_generator};

use crate::theme;

/// Width of a picture in the grid.
const CARD_WIDTH: f32 = 104.0;
/// Pictures per row.
const COLUMNS: usize = 4;

/// The pictures uploaded to the interface so far, by generator kind and
/// moment. A moment is uploaded when first shown.
#[derive(Clone, Default)]
struct Textures(Arc<Mutex<HashMap<(&'static str, usize), TextureHandle>>>);

impl Textures {
    fn of(ctx: &egui::Context) -> Self {
        let id = egui::Id::new("generator textures");
        if let Some(found) = ctx.data(|d| d.get_temp::<Self>(id)) {
            return found;
        }
        let made = Self::default();
        ctx.data_mut(|d| d.insert_temp(id, made.clone()));
        made
    }
}

/// The still picture of generator `kind`, once drawn. Asks for another frame
/// while pictures are missing and `wanted`.
pub(crate) fn picture(ctx: &egui::Context, kind: &str, wanted: bool) -> Option<TextureHandle> {
    picture_at(ctx, kind, 0, wanted)
}

/// Moment `frame` of generator `kind` (0 is the still), once drawn.
pub(crate) fn picture_at(
    ctx: &egui::Context,
    kind: &str,
    frame: usize,
    wanted: bool,
) -> Option<TextureHandle> {
    let (ready, finished): (Vec<Arc<GeneratorPreview>>, bool) = generator_previews();
    if wanted && !finished {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    let preview = ready.iter().find(|p| p.kind == kind)?;
    let frame = frame.min(preview.frames.len().saturating_sub(1));
    let pixels = preview.frames.get(frame)?;
    let textures = Textures::of(ctx);
    let mut map = textures.0.lock().ok()?;
    Some(
        map.entry((preview.kind, frame))
            .or_insert_with(|| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [preview.size.0 as usize, preview.size.1 as usize],
                    pixels,
                );
                ctx.load_texture(
                    format!("generator {} {frame}", preview.kind),
                    image,
                    TextureOptions::LINEAR,
                )
            })
            .clone(),
    )
}

/// Which moment to show at `seconds`: forward then backward, so the loop has
/// no jump.
fn ping_pong(seconds: f64) -> usize {
    let frames = prism_engine::PREVIEW_FRAMES;
    let period = (2 * frames).saturating_sub(2).max(1);
    let at = (seconds / prism_engine::PREVIEW_STEP) as usize % period;
    if at < frames { at } else { period - at }
}

/// Draws `texture`, or an empty frame while it is not there, in `rect`.
pub(crate) fn draw_picture(
    ui: &egui::Ui,
    rect: egui::Rect,
    texture: Option<&TextureHandle>,
    rounding: f32,
) {
    let palette = theme::palette(ui);
    match texture {
        Some(texture) => {
            egui::Image::new(texture)
                .corner_radius(rounding)
                .fit_to_exact_size(rect.size())
                .paint_at(ui, rect);
        }
        None => {
            ui.painter()
                .rect_filled(rect, rounding, palette.bg_tertiary);
        }
    }
}

/// The button of the current generator and its window of choices. Returns
/// whether the generator changed.
pub(crate) fn generator_picker(ui: &mut egui::Ui, id: &str, generator: &mut Effect) -> bool {
    let palette = theme::palette(ui);
    let current = find_generator(&generator.kind);
    let label = current.map_or("Générateur inconnu", |info| info.label);
    let thumb = picture(ui.ctx(), &generator.kind, false);

    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::CONTROL_HEIGHT + 8.0),
        Sense::hover(),
    );
    let response = ui.interact(
        rect,
        ui.make_persistent_id(("generator button", id)),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("Générateur : {label}"),
        )
    });
    let fill = if response.hovered() {
        palette.bg_tertiary
    } else {
        palette.bg_secondary
    };
    ui.painter().rect_filled(rect, theme::RADIUS, fill);
    let picture_rect = egui::Rect::from_min_size(
        rect.min + vec2(4.0, 4.0),
        vec2((rect.height() - 8.0) * 16.0 / 9.0, rect.height() - 8.0),
    );
    draw_picture(ui, picture_rect, thumb.as_ref(), 3.0);
    ui.painter().text(
        egui::pos2(picture_rect.right() + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(theme::SIZE_BODY),
        palette.text,
    );
    ui.painter().text(
        egui::pos2(rect.right() - 8.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "Changer",
        egui::FontId::proportional(theme::SIZE_BODY),
        palette.text_tertiary,
    );

    let mut changed = false;
    egui::Popup::from_toggle_button_response(&response)
        .id(egui::Id::new(("generator window", id)))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(COLUMNS as f32 * (CARD_WIDTH + 8.0) + 24.0)
        .show(|ui| {
            changed = choices(ui, id, generator);
        });
    changed
}

/// The grid of pictures under a search field.
fn choices(ui: &mut egui::Ui, id: &str, generator: &mut Effect) -> bool {
    let palette = theme::palette(ui);
    let filter_id = egui::Id::new(("generator filter", id));
    let mut filter: String = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
    let field = ui.add(
        egui::TextEdit::singleline(&mut filter)
            .hint_text("Chercher un générateur")
            .desired_width(f32::INFINITY),
    );
    if !field.has_focus() && filter.is_empty() {
        field.request_focus();
    }
    ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
    ui.add_space(theme::SPACE_2);

    let needle = filter.trim().to_lowercase();
    let shown: Vec<_> = GENERATORS
        .iter()
        .filter(|info| {
            needle.is_empty()
                || info.label.to_lowercase().contains(&needle)
                || info.kind.contains(&needle)
        })
        .collect();
    let mut chosen = None;
    egui::ScrollArea::vertical()
        .max_height(380.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if shown.is_empty() {
                ui.label(egui::RichText::new("Aucun générateur ne porte ce nom.").weak());
            }
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for row in shown.chunks(COLUMNS) {
                ui.horizontal(|ui| {
                    for info in row {
                        let height = CARD_WIDTH * 9.0 / 16.0;
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(CARD_WIDTH, height + 18.0), Sense::click());
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                info.label.to_owned(),
                            )
                        });
                        // Under the pointer, the generator moves.
                        let texture = if response.hovered() {
                            ui.ctx().request_repaint();
                            let frame = ping_pong(ui.input(|i| i.time));
                            picture_at(ui.ctx(), info.kind, frame, true)
                        } else {
                            picture(ui.ctx(), info.kind, true)
                        };
                        let art = egui::Rect::from_min_size(rect.min, vec2(CARD_WIDTH, height));
                        draw_picture(ui, art, texture.as_ref(), 4.0);
                        let selected = info.kind == generator.kind;
                        if selected {
                            ui.painter().rect_stroke(
                                art.expand(1.0),
                                5.0,
                                Stroke::new(2.0, palette.brand),
                                StrokeKind::Outside,
                            );
                        } else if response.hovered() {
                            ui.painter().rect_stroke(
                                art.expand(1.0),
                                5.0,
                                Stroke::new(1.5, palette.text_secondary),
                                StrokeKind::Outside,
                            );
                        }
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            info.label.to_owned(),
                            egui::FontId::proportional(theme::SIZE_SMALL),
                            if selected {
                                palette.brand_text
                            } else {
                                palette.text_secondary
                            },
                        );
                        job.wrap = egui::text::TextWrapping::truncate_at_width(CARD_WIDTH - 2.0);
                        let galley = ui.painter().layout_job(job);
                        ui.painter().galley(
                            egui::pos2(rect.left() + 2.0, art.bottom() + 3.0),
                            galley,
                            palette.text_secondary,
                        );
                        if response.clicked() {
                            chosen = Some(*info);
                        }
                    }
                });
            }
        });
    let Some(info) = chosen else {
        return false;
    };
    ui.data_mut(|d| d.remove::<String>(filter_id));
    ui.close();
    if info.kind == generator.kind {
        return false;
    }
    crate::effects::switch_generator(generator, info);
    true
}
