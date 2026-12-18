//! Collapsible section of a side panel: a full-width header strip with a
//! chevron and a title, then the content, padded. The open state is kept
//! between frames and between sessions of the window.

use egui::{Align2, FontFamily, FontId, Sense, Stroke, StrokeKind, vec2};

use crate::theme::{self, SPACE_2};

/// Height of the header strip.
const HEADER_HEIGHT: f32 = 24.0;

/// Draws the section `title`; when open, runs `content` under it with the
/// padding of the panel. Returns what `content` returned, if it ran.
pub(crate) fn section<R>(
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    default_open: bool,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    section_with(ui, id, title, "", default_open, content)
}

/// Like [`section`], with a short `meta` text at the right of the header
/// (a count, a name): it tells what is inside while the section is shut.
pub(crate) fn section_with<R>(
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    meta: &str,
    default_open: bool,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let key = ui.make_persistent_id(("section", id));
    let mut open = ui
        .data_mut(|d| d.get_persisted::<bool>(key))
        .unwrap_or(default_open);

    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, open, title.to_owned())
    });
    if response.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(key, open));
    }
    let palette = theme::palette(ui);
    let fill = if response.hovered() {
        palette.bg_tertiary
    } else {
        palette.bg_secondary
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    painter.hline(
        rect.x_range(),
        rect.bottom(),
        Stroke::new(1.0, palette.border),
    );
    chevron(
        painter,
        rect.left_center() + vec2(SPACE_2 + 4.0, 0.0),
        open,
        palette.text_secondary,
    );
    painter.text(
        rect.left_center() + vec2(SPACE_2 + 16.0, 0.0),
        Align2::LEFT_CENTER,
        title,
        FontId::new(theme::SIZE_BODY, theme::semibold()),
        palette.text,
    );
    if !meta.is_empty() {
        painter.text(
            rect.right_center() - vec2(SPACE_2, 0.0),
            Align2::RIGHT_CENTER,
            meta,
            FontId::new(theme::SIZE_BODY, FontFamily::Proportional),
            palette.text_tertiary,
        );
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(1.0),
            2.0,
            Stroke::new(1.5, palette.brand_text),
            StrokeKind::Inside,
        );
    }
    if !open {
        return None;
    }
    let inner = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(SPACE_2 as i8, SPACE_2 as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        });
    Some(inner.inner)
}

/// A small triangle: pointing down when open, right when closed.
fn chevron(painter: &egui::Painter, c: egui::Pos2, open: bool, color: egui::Color32) {
    let points = if open {
        vec![
            egui::pos2(c.x - 4.0, c.y - 2.0),
            egui::pos2(c.x + 4.0, c.y - 2.0),
            egui::pos2(c.x, c.y + 3.0),
        ]
    } else {
        vec![
            egui::pos2(c.x - 2.0, c.y - 4.0),
            egui::pos2(c.x - 2.0, c.y + 4.0),
            egui::pos2(c.x + 3.0, c.y),
        ]
    };
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

/// Width of the label column of a property row.
const LABEL_WIDTH: f32 = 64.0;

/// A label in a column of fixed width, so that the controls of the rows of
/// a panel line up.
pub(crate) fn property_label(ui: &mut egui::Ui, text: &str) {
    let color = theme::palette(ui).text_secondary;
    ui.add_sized(
        [LABEL_WIDTH, theme::CONTROL_HEIGHT],
        egui::Label::new(egui::RichText::new(text).color(color)).truncate(),
    );
}

/// A row of exclusive choices side by side, like the cap and corner
/// choices of an outline. Returns the index clicked, if any.
pub(crate) fn segmented(
    ui: &mut egui::Ui,
    id: &str,
    options: &[&str],
    selected: usize,
) -> Option<usize> {
    let palette = theme::palette(ui);
    let count = options.len().max(1) as f32;
    let gap = 2.0;
    let width = (ui.available_width() - gap * (count - 1.0)) / count;
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (index, label) in options.iter().enumerate() {
            let (rect, response) = ui
                .allocate_exact_size(vec2(width.max(24.0), theme::CONTROL_HEIGHT), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::RadioButton,
                    true,
                    index == selected,
                    format!("{id}: {label}"),
                )
            });
            let on = index == selected;
            let fill = if on {
                palette.brand
            } else if response.hovered() {
                palette.bg_tertiary
            } else {
                palette.bg_secondary
            };
            let painter = ui.painter();
            painter.rect_filled(rect, theme::RADIUS, fill);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::new(theme::SIZE_BODY, FontFamily::Proportional),
                if on {
                    egui::Color32::WHITE
                } else {
                    palette.text
                },
            );
            if response.has_focus() {
                painter.rect_stroke(
                    rect,
                    theme::RADIUS,
                    Stroke::new(1.5, palette.brand_text),
                    StrokeKind::Outside,
                );
            }
            if response.clicked() && !on {
                clicked = Some(index);
            }
        }
    });
    clicked
}
