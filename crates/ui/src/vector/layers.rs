//! The layers panel: the scene as a tree, front to back, with the eye, the
//! lock, renaming, drag and drop, opacity and blend mode.

use std::collections::HashSet;

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use prism_core::BlendMode;
use prism_core::Unit;
use prism_core::vector::{Item, ItemId, ItemKind, Scene};

use super::editor::organize::{Drop, drop_item, solo_visibility};
use super::workspace::Workspace;
use crate::labels;
use crate::theme::{self, Emphasis};

const ROW_HEIGHT: f32 = 22.0;
const INDENT: f32 = 14.0;

/// What the panel remembers between frames.
#[derive(Debug, Default)]
pub(crate) struct LayersState {
    expanded: HashSet<ItemId>,
    renaming: Option<(ItemId, String)>,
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

fn eye(painter: &egui::Painter, rect: Rect, on: bool, color: Color32) {
    let c = rect.center();
    if on {
        painter.circle_filled(c, 3.5, color);
        painter.circle_stroke(c, 5.5, Stroke::new(1.0, color));
    } else {
        painter.circle_stroke(c, 4.0, Stroke::new(1.0, color.gamma_multiply(0.5)));
    }
}

fn lock(painter: &egui::Painter, rect: Rect, on: bool, color: Color32) {
    let r = Rect::from_center_size(rect.center(), vec2(8.0, 8.0));
    if on {
        painter.rect_filled(r, 1.0, color);
    } else {
        painter.rect_stroke(
            r,
            1.0,
            Stroke::new(1.0, color.gamma_multiply(0.5)),
            StrokeKind::Inside,
        );
    }
}

fn chevron(painter: &egui::Painter, rect: Rect, open: bool, color: Color32) {
    let c = rect.center();
    let points = if open {
        vec![
            pos2(c.x - 4.0, c.y - 2.0),
            pos2(c.x + 4.0, c.y - 2.0),
            pos2(c.x, c.y + 3.0),
        ]
    } else {
        vec![
            pos2(c.x - 2.0, c.y - 4.0),
            pos2(c.x - 2.0, c.y + 4.0),
            pos2(c.x + 3.0, c.y),
        ]
    };
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

/// Shows the panel and applies what the user did to `scene`.
pub(crate) fn layers_panel(ui: &mut egui::Ui, workspace: &mut Workspace, scene: &mut Scene) {
    ui.label(egui::RichText::new("Calques").semibold());
    ui.add_space(4.0);
    let palette = theme::palette(ui);
    let text = palette.text;
    let list = rows(scene, &workspace.layers.expanded);
    let mut dropped: Option<(ItemId, ItemId, Drop)> = None;
    let mut toggle_open: Option<ItemId> = None;
    let mut pick: Option<(ItemId, bool)> = None;
    let mut start_rename: Option<ItemId> = None;

    egui::ScrollArea::vertical()
        .id_salt("layers")
        .max_height(260.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for row in &list {
                let Some(item) = scene.find(row.id) else {
                    continue;
                };
                let (rect, response) = ui.allocate_exact_size(
                    vec2(ui.available_width(), ROW_HEIGHT),
                    Sense::click_and_drag(),
                );
                let selected = workspace.editor.selection.contains(&row.id);
                let painter = ui.painter_at(rect);
                if selected {
                    painter.rect_filled(rect, 3.0, ui.visuals().selection.bg_fill);
                } else if response.hovered() {
                    painter.rect_filled(rect, 3.0, ui.visuals().widgets.hovered.bg_fill);
                }
                let indent = row.depth as f32 * INDENT;
                let eye_rect =
                    Rect::from_min_size(rect.min + vec2(2.0, 0.0), vec2(20.0, ROW_HEIGHT));
                let lock_rect = Rect::from_min_size(eye_rect.right_top(), vec2(20.0, ROW_HEIGHT));
                let chevron_rect = Rect::from_min_size(
                    lock_rect.right_top() + vec2(indent, 0.0),
                    vec2(16.0, ROW_HEIGHT),
                );
                eye(&painter, eye_rect, item.visible, text);
                lock(&painter, lock_rect, item.locked, text);
                if row.group {
                    chevron(
                        &painter,
                        chevron_rect,
                        workspace.layers.expanded.contains(&row.id),
                        text,
                    );
                }
                let name_rect = Rect::from_min_max(
                    pos2(chevron_rect.right() + 2.0, rect.top()),
                    rect.right_bottom(),
                );
                let renaming = workspace
                    .layers
                    .renaming
                    .as_ref()
                    .is_some_and(|(id, _)| *id == row.id);
                if renaming {
                    if let Some((_, name)) = workspace.layers.renaming.as_mut() {
                        let edit = ui.put(
                            name_rect.shrink2(vec2(0.0, 1.0)),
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
                    let color = if item.visible {
                        text
                    } else {
                        text.gamma_multiply(0.5)
                    };
                    let kind = if row.group { "Groupe" } else { "Tracé" };
                    let label = if item.name.is_empty() {
                        kind
                    } else {
                        item.name.as_str()
                    };
                    painter.text(
                        pos2(name_rect.left(), rect.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(13.0),
                        color,
                    );
                }

                // The small controls sit over the row and take their clicks.
                let eye_click = ui.interact(eye_rect, response.id.with("eye"), Sense::click());
                let lock_click = ui.interact(lock_rect, response.id.with("lock"), Sense::click());
                let chevron_click = row
                    .group
                    .then(|| ui.interact(chevron_rect, response.id.with("open"), Sense::click()));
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
                    toggle_open = Some(row.id);
                } else if response.double_clicked() && !renaming {
                    start_rename = Some(row.id);
                } else if response.clicked() {
                    let extend = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                    pick = Some((row.id, extend));
                }

                // Drag and drop.
                if response.drag_started() {
                    response.dnd_set_drag_payload(row.id);
                }
                if let (Some(dragged), Some(pointer)) = (
                    response.dnd_hover_payload::<ItemId>(),
                    ui.input(|i| i.pointer.interact_pos()),
                ) {
                    let spot = place(pointer.y, rect, row.group);
                    let stroke = Stroke::new(2.0, ui.visuals().selection.stroke.color);
                    match spot {
                        Drop::Above => {
                            ui.painter().hline(rect.x_range(), rect.top(), stroke);
                        }
                        Drop::Below => {
                            ui.painter().hline(rect.x_range(), rect.bottom(), stroke);
                        }
                        Drop::Into => {
                            ui.painter()
                                .rect_stroke(rect, 3.0, stroke, StrokeKind::Inside);
                        }
                    }
                    if response.dnd_release_payload::<ItemId>().is_some() {
                        dropped = Some((*dragged, row.id, spot));
                    }
                }
            }
            if list.is_empty() {
                ui.label(egui::RichText::new("Aucun tracé").weak());
            }
        });

    if let Some(id) = toggle_open
        && !workspace.layers.expanded.remove(&id)
    {
        workspace.layers.expanded.insert(id);
    }
    if let Some(id) = start_rename {
        let name = scene.find(id).map(|i| i.name.clone()).unwrap_or_default();
        workspace.layers.renaming = Some((id, name));
    }
    if let Some((id, extend)) = pick {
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
    if let Some((id, target, spot)) = dropped {
        drop_item(scene, id, target, spot);
        if let Some(group) = scene.parent_of(id).flatten() {
            workspace.layers.expanded.insert(group);
        }
    }

    selection_controls(ui, workspace, scene);
}

/// Opacity and blend mode of the selected items.
fn selection_controls(ui: &mut egui::Ui, workspace: &mut Workspace, scene: &mut Scene) {
    let ids: Vec<ItemId> = workspace.editor.selection.clone();
    let Some(first) = ids.first().and_then(|id| scene.find(*id)) else {
        return;
    };
    let mut opacity = first.opacity.get() * 100.0;
    let mut blend = first.blend_mode;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("Opacité");
        let changed = ui
            .add(egui::Slider::new(&mut opacity, 0.0..=100.0).suffix(" %"))
            .changed();
        if changed {
            for id in &ids {
                if let Some(item) = scene.find_mut(*id) {
                    item.opacity = Unit::new(opacity / 100.0);
                }
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Mode");
        egui::ComboBox::from_id_salt("layer-blend")
            .selected_text(labels::blend(blend))
            .show_ui(ui, |ui| {
                for mode in BlendMode::ALL {
                    if ui
                        .selectable_value(&mut blend, mode, labels::blend(mode))
                        .changed()
                    {
                        for id in &ids {
                            if let Some(item) = scene.find_mut(*id) {
                                item.blend_mode = mode;
                            }
                        }
                    }
                }
            });
    });
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use egui::{Rect, pos2};
    use prism_core::vector::{Pos, Scene, rectangle};

    use super::{Drop, place, rows};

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
}
