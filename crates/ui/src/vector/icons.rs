//! Tool icons, drawn with the painter on a 16 × 16 grid so they stay sharp
//! at any scale and take the colour of the theme.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};

use super::tool::Tool;

/// Side of the icon grid.
const GRID: f32 = 16.0;

/// Maps grid coordinates into `rect`.
struct Frame {
    origin: Pos2,
    scale: f32,
}

impl Frame {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.scale
    }

    fn points(&self, points: &[(f32, f32)]) -> Vec<Pos2> {
        points.iter().map(|(x, y)| self.at(*x, *y)).collect()
    }
}

/// The arrow of the selection tools.
const ARROW: [(f32, f32); 7] = [
    (3.5, 2.0),
    (3.5, 13.0),
    (6.2, 10.4),
    (8.2, 14.6),
    (10.2, 13.6),
    (8.2, 9.6),
    (11.8, 9.6),
];

/// The nib of the pen tools.
const NIB: [(f32, f32); 4] = [(7.0, 14.0), (3.0, 6.5), (7.0, 1.5), (11.0, 6.5)];

/// Draws the icon of `tool` inside `rect`, in `color` (`hole` is the colour
/// of what is behind, for the small holes of some icons).
pub(crate) fn paint(painter: &Painter, tool: Tool, rect: Rect, color: Color32, hole: Color32) {
    let side = rect.width().min(rect.height());
    let scale = side / GRID;
    let frame = Frame {
        origin: rect.center() - vec2(side, side) / 2.0,
        scale,
    };
    let line = Stroke::new((1.4 * scale).max(1.2), color);
    match tool {
        Tool::Selection => {
            painter.add(Shape::convex_polygon(
                frame.points(&ARROW),
                color,
                Stroke::NONE,
            ));
        }
        Tool::Direct => {
            painter.add(Shape::closed_line(frame.points(&ARROW), line));
        }
        Tool::Pen => nib(painter, &frame, 0.0, 0.0, 1.0, color, hole),
        Tool::AddAnchor => {
            nib(painter, &frame, -1.5, -1.5, 0.85, color, hole);
            badge_plus(painter, &frame, line, true);
        }
        Tool::DeleteAnchor => {
            nib(painter, &frame, -1.5, -1.5, 0.85, color, hole);
            badge_plus(painter, &frame, line, false);
        }
        Tool::ConvertAnchor => {
            nib(painter, &frame, -1.5, -1.5, 0.85, color, hole);
            painter.add(Shape::line(
                frame.points(&[(10.0, 14.0), (12.5, 11.0), (15.0, 14.0)]),
                line,
            ));
        }
        Tool::Rectangle => {
            painter.rect_stroke(
                Rect::from_min_max(frame.at(2.5, 4.0), frame.at(13.5, 12.0)),
                1.0,
                line,
                egui::StrokeKind::Inside,
            );
        }
        Tool::Ellipse => {
            let points: Vec<Pos2> = (0..48)
                .map(|step| {
                    let angle = step as f32 / 48.0 * std::f32::consts::TAU;
                    frame.at(8.0 + 6.0 * angle.cos(), 8.0 + 4.4 * angle.sin())
                })
                .collect();
            painter.add(Shape::closed_line(points, line));
        }
        Tool::Hand => {
            for x in [5.5, 7.5, 9.5, 11.5] {
                let top = if x == 5.5 || x == 11.5 { 4.5 } else { 2.5 };
                painter.line_segment(
                    [frame.at(x, 8.0), frame.at(x, top)],
                    Stroke::new(1.6 * scale, color),
                );
            }
            painter.rect_filled(
                Rect::from_min_max(frame.at(4.6, 7.5), frame.at(12.4, 14.0)),
                2.0 * scale,
                color,
            );
            painter.line_segment(
                [frame.at(4.8, 10.5), frame.at(2.6, 8.2)],
                Stroke::new(1.6 * scale, color),
            );
        }
        Tool::Zoom => {
            painter.circle_stroke(frame.at(6.8, 6.8), 4.4 * scale, line);
            painter.line_segment(
                [frame.at(10.2, 10.2), frame.at(14.0, 14.0)],
                Stroke::new(2.0 * scale, color),
            );
        }
    }
}

fn nib(painter: &Painter, frame: &Frame, dx: f32, dy: f32, k: f32, color: Color32, hole: Color32) {
    let moved: Vec<(f32, f32)> = NIB
        .iter()
        .map(|(x, y)| (dx + 7.0 + (x - 7.0) * k + 1.0, dy + (y - 7.0) * k + 8.0))
        .collect();
    painter.add(Shape::convex_polygon(
        frame.points(&moved),
        color,
        Stroke::NONE,
    ));
    painter.circle_filled(
        frame.at(dx + 8.0, dy + 7.0 + (6.5 - 7.0) * k + 1.0),
        1.1 * frame.scale,
        hole,
    );
}

fn badge_plus(painter: &Painter, frame: &Frame, line: Stroke, plus: bool) {
    let center = (12.8, 12.6);
    painter.line_segment(
        [
            frame.at(center.0 - 2.2, center.1),
            frame.at(center.0 + 2.2, center.1),
        ],
        line,
    );
    if plus {
        painter.line_segment(
            [
                frame.at(center.0, center.1 - 2.2),
                frame.at(center.0, center.1 + 2.2),
            ],
            line,
        );
    }
}

/// Small actions of the bars, drawn like the tool icons.
#[derive(Clone, Copy)]
pub(crate) enum Glyph {
    Plus,
    Minus,
    Duplicate,
    Left,
    Right,
}

/// A square icon button of the theme, with its tooltip as the accessible
/// name. Greyed out and inert when `enabled` is false.
pub(crate) fn icon_button(
    ui: &mut egui::Ui,
    glyph: Glyph,
    tip: &str,
    enabled: bool,
) -> egui::Response {
    let palette = crate::theme::palette(ui);
    let size = crate::theme::CONTROL_HEIGHT;
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), sense);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tip.to_owned())
    });
    if ui.is_rect_visible(rect) {
        let fill = if enabled && response.is_pointer_button_down_on() {
            palette.bg_strong
        } else if enabled && response.hovered() {
            palette.bg_tertiary
        } else {
            palette.bg_secondary
        };
        ui.painter().rect_filled(rect, crate::theme::RADIUS, fill);
        let color = if enabled {
            palette.text
        } else {
            palette.text_tertiary
        };
        let frame = Frame {
            origin: rect.center() - vec2(8.0, 8.0),
            scale: 1.0,
        };
        let line = Stroke::new(1.5, color);
        let painter = ui.painter();
        match glyph {
            Glyph::Plus => {
                painter.line_segment([frame.at(3.0, 8.0), frame.at(13.0, 8.0)], line);
                painter.line_segment([frame.at(8.0, 3.0), frame.at(8.0, 13.0)], line);
            }
            Glyph::Minus => {
                painter.line_segment([frame.at(3.0, 8.0), frame.at(13.0, 8.0)], line);
            }
            Glyph::Duplicate => {
                painter.rect_stroke(
                    Rect::from_min_max(frame.at(2.5, 5.5), frame.at(10.5, 13.5)),
                    1.0,
                    line,
                    egui::StrokeKind::Inside,
                );
                painter.add(Shape::line(
                    frame.points(&[
                        (5.5, 3.5),
                        (5.5, 2.5),
                        (13.5, 2.5),
                        (13.5, 10.5),
                        (12.5, 10.5),
                    ]),
                    line,
                ));
            }
            Glyph::Left => {
                painter.add(Shape::line(
                    frame.points(&[(10.0, 3.0), (5.0, 8.0), (10.0, 13.0)]),
                    line,
                ));
            }
            Glyph::Right => {
                painter.add(Shape::line(
                    frame.points(&[(6.0, 3.0), (11.0, 8.0), (6.0, 13.0)]),
                    line,
                ));
            }
        }
        if enabled && response.has_focus() {
            painter.rect_stroke(
                rect,
                crate::theme::RADIUS,
                Stroke::new(1.5, palette.brand_text),
                egui::StrokeKind::Outside,
            );
        }
    }
    if enabled {
        response.on_hover_text(tip)
    } else {
        response
    }
}
