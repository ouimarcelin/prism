//! The layers panel, in three parts like the layers panels of the drawing
//! tools it is used next to: blend mode and opacity of the selection on
//! top, the scene as a tree below (eye and lock columns, a thumbnail of
//! each item, drag and drop), and a bar of actions at the bottom.

use std::collections::HashSet;

use egui::epaint::PathShape;
use egui::text::LayoutJob;
use egui::{
    Align, Color32, FontFamily, FontId, Layout, Painter, Rect, Sense, Stroke, StrokeKind,
    TextFormat, pos2, vec2,
};
use prism_core::vector::{Item, ItemId, ItemKind, Paint, Scene, flatten};
use prism_core::{BlendMode, Unit};

use super::editor::organize::{Drop, drop_item, solo_visibility};
use super::icons::{Glyph, draw_glyph, icon_button};
use super::workspace::Workspace;
use crate::theme::{self, Palette};

const ROW_HEIGHT: f32 = 28.0;
const INDENT: f32 = 16.0;
const COLUMN: f32 = 22.0;
const THUMB: f32 = 20.0;
const DEFAULT_LIST_HEIGHT: f32 = 220.0;
const MIN_LIST_HEIGHT: f32 = 84.0;
const MAX_LIST_HEIGHT: f32 = 640.0;
/// Past this many items the filter field shows without being asked.
const FILTER_FROM: usize = 8;

/// What the panel remembers between frames.
#[derive(Debug, Default)]
pub(crate) struct LayersState {
    expanded: HashSet<ItemId>,
    renaming: Option<(ItemId, String)>,
    /// Text the list is filtered by.
    filter: String,
    /// Height of the list; 0 until the user resizes it.
    height: f32,
}

impl LayersState {
    fn list_height(&self) -> f32 {
        if self.height <= 0.0 {
            DEFAULT_LIST_HEIGHT
        } else {
            self.height.clamp(MIN_LIST_HEIGHT, MAX_LIST_HEIGHT)
        }
    }
}

struct Row {
    id: ItemId,
    depth: usize,
    group: bool,
}

/// The rows to show, front-most first; the members of a group follow it
/// when it is open.
fn rows(scene: &Scene, expanded: &HashSet<ItemId>) -> Vec<Row> {
    fn walk(items: &[Item], depth: usize, expanded: &HashSet<ItemId>, out: &mut Vec<Row>) {
        for item in items.iter().rev() {
            let group = matches!(item.kind, ItemKind::Group { .. });
            out.push(Row {
                id: item.id,
                depth,
                group,
            });
            if group && expanded.contains(&item.id) {
                walk(item.children(), depth + 1, expanded, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(scene.items(), 0, expanded, &mut out);
    out
}

/// The items whose name holds `filter` (case aside), at any depth, as a
/// flat list, front-most first.
fn filtered_rows(scene: &Scene, filter: &str) -> Vec<Row> {
    fn walk(items: &[Item], needle: &str, out: &mut Vec<Row>) {
        for item in items.iter().rev() {
            let group = matches!(item.kind, ItemKind::Group { .. });
            if item.name.to_lowercase().contains(needle) {
                out.push(Row {
                    id: item.id,
                    depth: 0,
                    group,
                });
            }
            walk(item.children(), needle, out);
        }
    }
    let needle = filter.trim().to_lowercase();
    let mut out = Vec::new();
    walk(scene.items(), &needle, &mut out);
    out
}

/// Where in a row the pointer is, as a drop place.
fn place(y: f32, rect: Rect, group: bool) -> Drop {
    let t = (y - rect.top()) / rect.height();
    if group && (0.3..0.7).contains(&t) {
        Drop::Into
    } else if t < 0.5 {
        Drop::Above
    } else {
        Drop::Below
    }
}

fn chevron(painter: &Painter, rect: Rect, open: bool, color: Color32) {
    let c = rect.center();
    let points = if open {
        vec![
            pos2(c.x - 3.5, c.y - 2.0),
            pos2(c.x + 3.5, c.y - 2.0),
            pos2(c.x, c.y + 2.5),
        ]
    } else {
        vec![
            pos2(c.x - 2.0, c.y - 3.5),
            pos2(c.x - 2.0, c.y + 3.5),
            pos2(c.x + 2.5, c.y),
        ]
    };
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

fn colour_of(color: [f32; 4]) -> Color32 {
    let [r, g, b, a] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// One colour standing for a paint: the colour itself, the first stop of a
/// gradient, the accent for a live source.
pub(super) fn swatch(paint: Option<&Paint>, palette: &Palette) -> Option<Color32> {
    match paint? {
        Paint::Solid { color } => Some(colour_of(*color)),
        Paint::Gradient(gradient) => gradient.stops.first().map(|stop| colour_of(stop.1)),
        Paint::Source { .. } => Some(palette.brand_text),
    }
}

/// A miniature of `item` in `rect`: its outline and colours for a shape,
/// a folder for a group.
pub(super) fn thumbnail(painter: &Painter, rect: Rect, item: &Item, palette: &Palette, fade: f32) {
    painter.rect_filled(rect, 3.0, palette.canvas);
    painter.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0, palette.border.gamma_multiply(fade)),
        StrokeKind::Inside,
    );
    let ItemKind::Shape { anchors, closed } = &item.kind else {
        draw_glyph(
            painter,
            rect,
            Glyph::Group,
            palette.text_secondary.gamma_multiply(fade),
            0.8,
        );
        return;
    };
    let line = flatten(anchors, *closed, 6);
    if line.len() < 2 {
        return;
    }
    let (mut low, mut high) = (line[0], line[0]);
    for point in &line {
        low.x = low.x.min(point.x);
        low.y = low.y.min(point.y);
        high.x = high.x.max(point.x);
        high.y = high.y.max(point.y);
    }
    let inner = rect.shrink(4.0);
    let width = (high.x - low.x).max(1e-3);
    let height = (high.y - low.y).max(1e-3);
    let k = (inner.width() / width).min(inner.height() / height);
    let center = pos2((low.x + high.x) / 2.0, (low.y + high.y) / 2.0);
    let points: Vec<egui::Pos2> = line
        .iter()
        .map(|p| inner.center() + vec2((p.x - center.x) * k, (p.y - center.y) * k))
        .collect();
    let state = item.appearance.active_state();
    let fill = swatch(state.fill(), palette);
    let outline = swatch(state.stroke(), palette);
    // A shape with neither paint would vanish: draw it in the label colour.
    let outline = outline.or_else(|| fill.is_none().then_some(palette.text_secondary));
    let stroke = Stroke::new(
        1.2,
        outline.unwrap_or(Color32::TRANSPARENT).gamma_multiply(fade),
    );
    let mut path = if *closed {
        PathShape::closed_line(points, stroke)
    } else {
        PathShape::line(points, stroke)
    };
    if *closed && let Some(fill) = fill {
        path.fill = fill.gamma_multiply(fade);
    } else if let (false, Some(fill)) = (*closed, fill) {
        // An open path has no inside: its fill colour draws the line.
        path.stroke = Stroke::new(1.2, fill.gamma_multiply(fade)).into();
    }
    painter.add(path);
}

/// A name that stops with an ellipsis instead of running over what follows.
fn name_galley(
    painter: &Painter,
    text: &str,
    family: FontFamily,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(
        text.to_owned(),
        FontId::new(theme::SIZE_BODY + 1.0, family),
        color,
    );
    job.wrap = egui::text::TextWrapping {
        max_width: width.max(8.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    job.sections[0].format = TextFormat {
        font_id: FontId::new(
            theme::SIZE_BODY + 1.0,
            job.sections[0].format.font_id.family.clone(),
        ),
        color,
        ..TextFormat::default()
    };
    painter.layout_job(job)
}

/// What a click on the bar of actions asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Group,
    Ungroup,
    Duplicate,
    Forward,
    Backward,
    Delete,
}

/// Shows the panel and applies what the user did to `scene`.
pub(crate) fn layers_panel(ui: &mut egui::Ui, workspace: &mut Workspace, scene: &mut Scene) {
    selection_controls(ui, workspace, scene);
    ui.add_space(theme::SPACE_1);
    filter_field(ui, workspace, scene);
    ui.add_space(theme::SPACE_1);
    let picked = list(ui, workspace, scene);
    ui.add_space(theme::SPACE_1);
    let act = actions_bar(ui, workspace, scene);
    apply(workspace, scene, picked, act);
}

/// Blend mode and opacity of the selected items.
fn selection_controls(ui: &mut egui::Ui, workspace: &mut Workspace, scene: &mut Scene) {
    let ids: Vec<ItemId> = workspace.editor.selection.clone();
    let first = ids.first().and_then(|id| scene.find(*id));
    let enabled = first.is_some();
    let mut opacity = first.map_or(100.0, |item| item.opacity.get() * 100.0);
    let mut blend = first.map_or(BlendMode::Normal, |item| item.blend_mode);
    let (before_opacity, before_blend) = (opacity, blend);
    let mut randomise = false;
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal(|ui| {
            super::blend_picker::blend_picker(ui, "layer-blend", &mut blend, 104.0, false)
                .on_hover_text("Mode de fusion de la sélection");
            ui.spacing_mut().slider_width = (ui.available_width() - 60.0).max(48.0);
            let slider = ui.add(
                egui::Slider::new(&mut opacity, 0.0..=100.0)
                    .fixed_decimals(0)
                    .suffix(" %"),
            );
            // A right click opens the menu: it does not move the slider.
            if super::random::right_gesture(ui, slider.rect) {
                opacity = before_opacity;
            }
            slider.clone().on_hover_text("Opacité de la sélection");
            randomise = super::random::random_menu(&slider);
        });
    });
    if randomise {
        // Each item gets an opacity of its own.
        let dice = super::random::Dice::new();
        for id in &ids {
            if let Some(item) = scene.find_mut(*id) {
                item.opacity = Unit::new((dice.unit() * 100.0).round() / 100.0);
            }
        }
        return;
    }
    // The slider rounds to whole percents: only a real move counts, or the
    // value of the first item would flatten the others.
    let moved = (opacity - before_opacity).abs() > 0.25;
    if moved || blend != before_blend {
        for id in &ids {
            if let Some(item) = scene.find_mut(*id) {
                if moved {
                    item.opacity = Unit::new(opacity / 100.0);
                }
                if blend != before_blend {
                    item.blend_mode = blend;
                }
            }
        }
    }
}

/// The search field, shown once the scene has enough items to need it.
fn filter_field(ui: &mut egui::Ui, workspace: &mut Workspace, scene: &Scene) {
    let state = &mut workspace.layers;
    if state.filter.is_empty() && scene.all_ids().len() < FILTER_FROM {
        return;
    }
    ui.horizontal(|ui| {
        let palette = theme::palette(ui);
        let (glyph, _) = ui.allocate_exact_size(vec2(16.0, theme::CONTROL_HEIGHT), Sense::hover());
        draw_glyph(
            ui.painter(),
            glyph,
            Glyph::Search,
            palette.text_tertiary,
            0.9,
        );
        let clear = !state.filter.is_empty();
        let width = ui.available_width()
            - if clear {
                theme::CONTROL_HEIGHT + 4.0
            } else {
                0.0
            };
        ui.add_sized(
            [width, theme::CONTROL_HEIGHT],
            egui::TextEdit::singleline(&mut state.filter).hint_text("Filtrer par nom"),
        );
        if clear && icon_button(ui, Glyph::Close, "Effacer le filtre", true).clicked() {
            state.filter.clear();
        }
    });
}

/// What the list reports to the caller.
#[derive(Default)]
struct Picked {
    toggle_open: Option<ItemId>,
    pick: Option<(ItemId, bool)>,
    start_rename: Option<ItemId>,
    dropped: Option<(ItemId, ItemId, Drop)>,
}

/// The tree. Returns what was clicked or dropped, for [`apply`].
fn list(ui: &mut egui::Ui, workspace: &mut Workspace, scene: &mut Scene) -> Picked {
    let palette = theme::palette(ui);
    let filtering = !workspace.layers.filter.trim().is_empty();
    let rows = if filtering {
        filtered_rows(scene, &workspace.layers.filter)
    } else {
        rows(scene, &workspace.layers.expanded)
    };
    let mut out = Picked::default();
    let height = workspace.layers.list_height();
    let wanted = (rows.len().max(1) as f32 * ROW_HEIGHT + 8.0).min(height);

    egui::Frame::new()
        .fill(palette.canvas)
        .corner_radius(theme::RADIUS)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .id_salt("layers")
                .max_height(wanted)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if rows.is_empty() {
                        empty_state(ui, filtering, &workspace.layers.filter);
                    }
                    for row in &rows {
                        draw_row(ui, workspace, scene, row, filtering, &mut out);
                    }
                });
        });
    resize_grip(ui, workspace);
    out
}

fn empty_state(ui: &mut egui::Ui, filtering: bool, filter: &str) {
    let palette = theme::palette(ui);
    ui.add_space(theme::SPACE_2);
    ui.vertical_centered(|ui| {
        if filtering {
            ui.label(
                egui::RichText::new(format!("Aucun résultat pour « {} »", filter.trim()))
                    .color(palette.text_secondary),
            );
        } else {
            ui.label(egui::RichText::new("Aucun tracé").color(palette.text_secondary));
            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        "Dessinez avec le rectangle (M), l'ellipse (L) ou la plume (P).",
                    )
                    .color(palette.text_tertiary),
                )
                .wrap(),
            );
        }
    });
    ui.add_space(theme::SPACE_2);
}

fn draw_row(
    ui: &mut egui::Ui,
    workspace: &mut Workspace,
    scene: &mut Scene,
    row: &Row,
    filtering: bool,
    out: &mut Picked,
) {
    let palette = theme::palette(ui);
    let Some(item) = scene.find(row.id) else {
        return;
    };
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), ROW_HEIGHT),
        Sense::click_and_drag(),
    );
    let selected = workspace.editor.selection.contains(&row.id);
    let hovered = response.hovered() || response.dnd_hover_payload::<ItemId>().is_some();
    let visible = item.visible;
    let fade = if visible { 1.0 } else { 0.4 };
    let painter = ui.painter_at(rect);
    if selected {
        painter.rect_filled(rect, 4.0, palette.brand.gamma_multiply(0.38));
        painter.rect_filled(
            Rect::from_min_size(rect.min + vec2(0.0, 5.0), vec2(2.5, ROW_HEIGHT - 10.0)),
            1.0,
            palette.brand_text,
        );
    } else if hovered {
        painter.rect_filled(rect, 4.0, palette.bg_secondary);
    }

    // Columns: eye, lock, then the tree.
    let eye_rect = Rect::from_min_size(rect.min + vec2(4.0, 0.0), vec2(COLUMN, ROW_HEIGHT));
    let lock_rect = Rect::from_min_size(eye_rect.right_top(), vec2(COLUMN, ROW_HEIGHT));
    let tree_left = lock_rect.right() + 4.0;
    let depth = row.depth as f32;
    for level in 0..row.depth {
        let x = tree_left + level as f32 * INDENT + INDENT / 2.0;
        painter.vline(x, rect.y_range(), Stroke::new(1.0, palette.border_subtle));
    }
    let chevron_rect = Rect::from_min_size(
        pos2(tree_left + depth * INDENT, rect.top()),
        vec2(INDENT, ROW_HEIGHT),
    );
    let thumb_rect = Rect::from_center_size(
        pos2(chevron_rect.right() + 2.0 + THUMB / 2.0, rect.center().y),
        vec2(THUMB, THUMB),
    );

    let icon_color = if selected {
        palette.text
    } else {
        palette.text_secondary
    };
    if item.visible {
        draw_glyph(&painter, eye_rect, Glyph::Eye, icon_color, 0.85);
    } else if hovered {
        draw_glyph(
            &painter,
            eye_rect,
            Glyph::Eye,
            icon_color.gamma_multiply(0.4),
            0.85,
        );
    }
    if item.locked {
        draw_glyph(&painter, lock_rect, Glyph::Lock, icon_color, 0.85);
    } else if hovered {
        draw_glyph(
            &painter,
            lock_rect,
            Glyph::Unlock,
            icon_color.gamma_multiply(0.4),
            0.85,
        );
    }
    if row.group && !filtering {
        chevron(
            &painter,
            chevron_rect,
            workspace.layers.expanded.contains(&row.id),
            icon_color,
        );
    }
    thumbnail(&painter, thumb_rect, item, palette, fade);

    // Tags on the right, then the name in what is left.
    let mut tag = String::new();
    if matches!(item.kind, ItemKind::Group { clip: true, .. }) {
        tag.push_str("masque");
    }
    if !item.effects.is_empty() {
        if !tag.is_empty() {
            tag.push(' ');
        }
        tag.push_str("fx");
    }
    let mut name_right = rect.right() - 6.0;
    if !tag.is_empty() {
        let galley = painter.layout_no_wrap(
            tag,
            FontId::new(theme::SIZE_BODY - 1.0, FontFamily::Proportional),
            palette.text_tertiary,
        );
        name_right -= galley.size().x;
        painter.galley(
            pos2(name_right, rect.center().y - galley.size().y / 2.0),
            galley,
            palette.text_tertiary,
        );
        name_right -= 6.0;
    }
    let name_left = thumb_rect.right() + 7.0;
    let name_rect = Rect::from_min_max(
        pos2(name_left, rect.top()),
        pos2(name_right.max(name_left + 8.0), rect.bottom()),
    );

    let renaming = workspace
        .layers
        .renaming
        .as_ref()
        .is_some_and(|(id, _)| *id == row.id);
    if renaming {
        if let Some((_, name)) = workspace.layers.renaming.as_mut() {
            let edit = ui.put(
                name_rect.shrink2(vec2(0.0, 2.0)),
                egui::TextEdit::singleline(name),
            );
            edit.request_focus();
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if enter || edit.lost_focus() {
                let done = workspace.layers.renaming.take();
                if let (Some((id, name)), false) = (done, escape)
                    && !name.trim().is_empty()
                    && let Some(item) = scene.find_mut(id)
                {
                    item.name = name;
                }
            } else if escape {
                workspace.layers.renaming = None;
            }
        }
    } else {
        let kind = if row.group { "Groupe" } else { "Tracé" };
        let label = if item.name.is_empty() {
            kind
        } else {
            item.name.as_str()
        };
        let family = if row.group {
            theme::semibold()
        } else {
            FontFamily::Proportional
        };
        let color = palette.text.gamma_multiply(fade);
        let galley = name_galley(&painter, label, family, color, name_rect.width());
        painter.galley(
            pos2(name_rect.left(), rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
    }

    // The small controls sit over the row and take their clicks.
    let eye_click = ui.interact(eye_rect, response.id.with("eye"), Sense::click());
    let lock_click = ui.interact(lock_rect, response.id.with("lock"), Sense::click());
    let chevron_click = (row.group && !filtering)
        .then(|| ui.interact(chevron_rect, response.id.with("open"), Sense::click()));
    eye_click.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, visible, "Visible")
    });
    let eye_click = eye_click.on_hover_text("Afficher ou masquer · Alt : seul visible");
    let lock_click = lock_click.on_hover_text("Verrouiller ou déverrouiller");
    let alt = ui.input(|i| i.modifiers.alt);
    if eye_click.clicked() {
        if alt {
            solo_visibility(scene, row.id);
        } else if let Some(item) = scene.find_mut(row.id) {
            item.visible = !item.visible;
        }
        if scene.find(row.id).is_some_and(|i| !i.visible) {
            workspace.editor.selection.retain(|id| *id != row.id);
        }
    } else if lock_click.clicked() {
        if let Some(item) = scene.find_mut(row.id) {
            item.locked = !item.locked;
            if item.locked {
                workspace.editor.selection.retain(|id| *id != row.id);
            }
        }
    } else if chevron_click.is_some_and(|c| c.clicked()) {
        out.toggle_open = Some(row.id);
    } else if response.double_clicked() && !renaming {
        out.start_rename = Some(row.id);
    } else if response.clicked() {
        let extend = ui.input(|i| i.modifiers.command || i.modifiers.shift);
        out.pick = Some((row.id, extend));
    }

    // Drag and drop: not while the list is filtered, its order is not the
    // scene's.
    if filtering {
        return;
    }
    if response.drag_started() {
        response.dnd_set_drag_payload(row.id);
    }
    if let (Some(dragged), Some(pointer)) = (
        response.dnd_hover_payload::<ItemId>(),
        ui.input(|i| i.pointer.interact_pos()),
    ) {
        let spot = place(pointer.y, rect, row.group);
        let stroke = Stroke::new(2.0, palette.brand_text);
        match spot {
            Drop::Above => {
                ui.painter().hline(rect.x_range(), rect.top() + 1.0, stroke);
            }
            Drop::Below => {
                ui.painter()
                    .hline(rect.x_range(), rect.bottom() - 1.0, stroke);
            }
            Drop::Into => {
                ui.painter()
                    .rect_stroke(rect, 4.0, stroke, StrokeKind::Inside);
            }
        }
        if response.dnd_release_payload::<ItemId>().is_some() {
            out.dropped = Some((*dragged, row.id, spot));
        }
    }
}

/// A strip under the list: dragging it makes the list taller or shorter.
fn resize_grip(ui: &mut egui::Ui, workspace: &mut Workspace) {
    let palette = theme::palette(ui);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::click_and_drag());
    let response = response
        .on_hover_cursor(egui::CursorIcon::ResizeVertical)
        .on_hover_text(
            "Tirer pour changer la hauteur de la liste · double-clic : hauteur d'origine",
        );
    if response.dragged() {
        let height = workspace.layers.list_height() + response.drag_delta().y;
        workspace.layers.height = height.clamp(MIN_LIST_HEIGHT, MAX_LIST_HEIGHT);
    }
    if response.double_clicked() {
        workspace.layers.height = 0.0;
    }
    let color = if response.hovered() || response.dragged() {
        palette.text_secondary
    } else {
        palette.border
    };
    ui.painter().hline(
        Rect::from_center_size(rect.center(), vec2(28.0, 0.0)).x_range(),
        rect.center().y,
        Stroke::new(2.0, color),
    );
}

/// The bar of actions on the selection.
fn actions_bar(ui: &mut egui::Ui, workspace: &Workspace, scene: &Scene) -> Option<Act> {
    let selection = &workspace.editor.selection;
    let any = !selection.is_empty();
    let many = selection.len() > 1;
    let has_group = selection
        .iter()
        .any(|id| scene.find(*id).is_some_and(|i| !i.children().is_empty()));
    let mut act = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let buttons = [
            (
                Glyph::Group,
                "Grouper la sélection (Cmd+G)",
                many,
                Act::Group,
            ),
            (
                Glyph::Ungroup,
                "Dégrouper (Maj+Cmd+G)",
                has_group,
                Act::Ungroup,
            ),
            (
                Glyph::Duplicate,
                "Dupliquer (Cmd+C puis Cmd+V)",
                any,
                Act::Duplicate,
            ),
            (Glyph::Up, "Avancer d'un cran (Cmd+])", any, Act::Forward),
            (Glyph::Down, "Reculer d'un cran (Cmd+[)", any, Act::Backward),
        ];
        for (glyph, tip, enabled, what) in buttons {
            if icon_button(ui, glyph, tip, enabled).clicked() {
                act = Some(what);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, Glyph::Trash, "Supprimer la sélection", any).clicked() {
                act = Some(Act::Delete);
            }
        });
    });
    act
}

/// Applies what the list and the bar reported.
fn apply(workspace: &mut Workspace, scene: &mut Scene, picked: Picked, act: Option<Act>) {
    if let Some(id) = picked.toggle_open
        && !workspace.layers.expanded.remove(&id)
    {
        workspace.layers.expanded.insert(id);
    }
    if let Some(id) = picked.start_rename {
        let name = scene.find(id).map(|i| i.name.clone()).unwrap_or_default();
        workspace.layers.renaming = Some((id, name));
    }
    if let Some((id, extend)) = picked.pick {
        let editor = &mut workspace.editor;
        if scene.find(id).is_some_and(|i| !i.locked) {
            if extend {
                if let Some(at) = editor.selection.iter().position(|s| *s == id) {
                    editor.selection.remove(at);
                } else {
                    editor.selection.push(id);
                }
            } else {
                editor.selection = vec![id];
            }
            editor.show_in_context(scene, id);
        }
    }
    if let Some((id, target, spot)) = picked.dropped {
        drop_item(scene, id, target, spot);
        if let Some(group) = scene.parent_of(id).flatten() {
            workspace.layers.expanded.insert(group);
        }
    }
    let Some(act) = act else { return };
    let editor = &mut workspace.editor;
    match act {
        Act::Group => {
            if editor.group_selection(scene)
                && let Some(group) = editor.selection.first()
            {
                workspace.layers.expanded.insert(*group);
            }
        }
        Act::Ungroup => {
            editor.ungroup_selection(scene);
        }
        Act::Duplicate => {
            let copies = editor.copy_selection(scene);
            editor.paste(scene, &copies, false);
        }
        Act::Forward => {
            editor.order_selection(scene, prism_core::vector::Placement::Forward);
        }
        Act::Backward => {
            editor.order_selection(scene, prism_core::vector::Placement::Backward);
        }
        Act::Delete => {
            editor.delete_items(scene);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use egui::{Rect, pos2};
    use prism_core::vector::{Pos, Scene, rectangle};

    use super::{Act, Drop, LayersState, Picked, apply, filtered_rows, place, rows};
    use crate::vector::workspace::Workspace;

    #[test]
    fn rows_list_the_front_first_and_open_groups_show_their_members() {
        let mut scene = Scene::new("t");
        let ids: Vec<_> = (0..3)
            .map(|i| {
                scene
                    .add_shape(
                        None,
                        "s",
                        rectangle(Pos::new(i as f32, 0.0), Pos::new(i as f32 + 1.0, 1.0)),
                        true,
                    )
                    .unwrap()
            })
            .collect();
        let g = scene.group(&[ids[0], ids[1]]).unwrap();
        let mut open = HashSet::new();
        let closed: Vec<_> = rows(&scene, &open)
            .iter()
            .map(|r| (r.id, r.depth))
            .collect();
        assert_eq!(closed, vec![(ids[2], 0), (g, 0)]);
        open.insert(g);
        let shown: Vec<_> = rows(&scene, &open)
            .iter()
            .map(|r| (r.id, r.depth))
            .collect();
        assert_eq!(shown, vec![(ids[2], 0), (g, 0), (ids[1], 1), (ids[0], 1)]);
    }

    #[test]
    fn the_drop_place_depends_on_where_the_pointer_is_in_the_row() {
        let row = Rect::from_min_max(pos2(0.0, 100.0), pos2(100.0, 120.0));
        assert_eq!(place(102.0, row, true), Drop::Above);
        assert_eq!(place(110.0, row, true), Drop::Into);
        assert_eq!(place(118.0, row, true), Drop::Below);
        assert_eq!(
            place(110.0, row, false),
            Drop::Below,
            "a shape cannot be entered"
        );
        assert_eq!(place(105.0, row, false), Drop::Above);
    }

    fn scene_of(names: &[&str]) -> (Scene, Vec<prism_core::vector::ItemId>) {
        let mut scene = Scene::new("t");
        let ids = names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                scene
                    .add_shape(
                        None,
                        name,
                        rectangle(Pos::new(i as f32, 0.0), Pos::new(i as f32 + 1.0, 1.0)),
                        true,
                    )
                    .unwrap()
            })
            .collect();
        (scene, ids)
    }

    #[test]
    fn the_filter_finds_names_at_any_depth_without_regard_to_case() {
        let (mut scene, ids) = scene_of(&["Soleil", "Vague", "soleil couchant"]);
        scene.group(&[ids[0], ids[1]]).unwrap();
        let found: Vec<_> = filtered_rows(&scene, " SOLEIL ")
            .iter()
            .map(|r| (r.id, r.depth))
            .collect();
        assert_eq!(found, vec![(ids[2], 0), (ids[0], 0)]);
        assert!(filtered_rows(&scene, "nuage").is_empty());
    }

    #[test]
    fn the_height_of_the_list_stays_within_its_bounds() {
        let mut state = LayersState::default();
        assert_eq!(state.list_height(), super::DEFAULT_LIST_HEIGHT);
        state.height = 1.0;
        assert_eq!(state.list_height(), super::MIN_LIST_HEIGHT);
        state.height = 5000.0;
        assert_eq!(state.list_height(), super::MAX_LIST_HEIGHT);
    }

    #[test]
    fn the_bar_groups_duplicates_orders_and_deletes_the_selection() {
        let (mut scene, ids) = scene_of(&["a", "b", "c"]);
        let mut workspace = Workspace::new();
        workspace.editor.selection = vec![ids[0], ids[1]];
        apply(
            &mut workspace,
            &mut scene,
            Picked::default(),
            Some(Act::Group),
        );
        assert_eq!(scene.items().len(), 2);
        let group = workspace.editor.selection[0];
        assert!(
            workspace.layers.expanded.contains(&group),
            "the new group opens"
        );

        apply(
            &mut workspace,
            &mut scene,
            Picked::default(),
            Some(Act::Duplicate),
        );
        assert_eq!(scene.items().len(), 3);

        apply(
            &mut workspace,
            &mut scene,
            Picked::default(),
            Some(Act::Ungroup),
        );
        // The copy was the selection: it opens, the original stays.
        assert!(scene.find(group).is_some());
        assert_eq!(scene.items().len(), 4);
        assert_eq!(workspace.editor.selection.len(), 2);

        apply(
            &mut workspace,
            &mut scene,
            Picked::default(),
            Some(Act::Delete),
        );
        assert!(workspace.editor.selection.is_empty());
    }

    #[test]
    fn forward_and_backward_move_the_selection_among_its_siblings() {
        let (mut scene, ids) = scene_of(&["a", "b", "c"]);
        let mut workspace = Workspace::new();
        workspace.editor.selection = vec![ids[0]];
        apply(
            &mut workspace,
            &mut scene,
            Picked::default(),
            Some(Act::Forward),
        );
        let order: Vec<_> = scene.items().iter().map(|i| i.id).collect();
        assert_eq!(order, vec![ids[1], ids[0], ids[2]]);
        apply(
            &mut workspace,
            &mut scene,
            Picked::default(),
            Some(Act::Backward),
        );
        let order: Vec<_> = scene.items().iter().map(|i| i.id).collect();
        assert_eq!(order, vec![ids[0], ids[1], ids[2]]);
    }
}
