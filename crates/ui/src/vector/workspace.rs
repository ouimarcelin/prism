//! The work plane: the toolbox, the canvas where the scene is edited with
//! the pointer, and the panel of the look of the selection.

use egui::{Color32, CursorIcon, Key, Pos2, Rect, Sense, Stroke, Vec2, pos2};
use prism_core::vector::{Bounds, Item, ItemId, ItemKind, Paint, Placement, Pos, Scene, flatten};
use prism_core::{Resolution, Unit};

use super::editor::{EditKey, Editor, Mods};
use super::tool::Tool;
use crate::theme::Emphasis;

const ACCENT: Color32 = Color32::from_rgb(52, 140, 255);

/// What the pointer did over the canvas this frame, in screen points.
#[derive(Clone, Debug, Default)]
pub(crate) struct PointerInput {
    /// Whether the pointer is over the canvas.
    pub(crate) hover: bool,
    pub(crate) pos: Option<Pos2>,
    pub(crate) pressed: bool,
    pub(crate) down: bool,
    pub(crate) released: bool,
    pub(crate) mods: Mods,
    /// Space bar held: the hand, whatever the tool.
    pub(crate) space: bool,
    pub(crate) middle_down: bool,
    pub(crate) delta: Vec2,
    /// Zoom factor of this frame (1.0 for none).
    pub(crate) zoom: f32,
    /// Scroll of this frame, in points.
    pub(crate) scroll: Vec2,
    pub(crate) double_clicked: bool,
}

/// The editor and the parts of the interface state around it.
#[derive(Debug, Default)]
pub(crate) struct Workspace {
    pub(crate) editor: Editor,
    /// Whether the press that started the current gesture was on the canvas.
    active: bool,
    panning: bool,
    /// Where the pointer was last seen over the canvas, in scene pixels.
    pub(crate) hover: Option<Pos>,
    /// Size of the scene the view was last fitted to.
    fitted: Option<Resolution>,
    /// What was last copied.
    pub(crate) clipboard: Vec<Item>,
    pub(crate) layers: super::layers::LayersState,
}

fn mods_of(modifiers: egui::Modifiers) -> Mods {
    Mods {
        shift: modifiers.shift,
        alt: modifiers.alt,
        command: modifiers.command,
    }
}

impl Workspace {
    /// Starts in the selection tool.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Fits the view to the scene the first time and when its size changes.
    pub(crate) fn fit_if_new(&mut self, canvas: Rect, scene: &Scene) {
        if self.fitted != Some(scene.resolution) {
            self.fit(canvas, scene);
        }
    }

    pub(crate) fn fit(&mut self, canvas: Rect, scene: &Scene) {
        self.editor.view.fit(
            canvas,
            (
                scene.resolution.width as f32,
                scene.resolution.height as f32,
            ),
        );
        self.fitted = Some(scene.resolution);
    }

    /// Applies one frame of pointer input over the canvas whose top left
    /// corner is `origin`.
    pub(crate) fn pointer(&mut self, scene: &mut Scene, origin: Pos2, input: &PointerInput) {
        self.hover = input
            .pos
            .filter(|_| input.hover)
            .map(|at| self.editor.view.to_scene(origin, at));
        let editor = &mut self.editor;
        if input.hover {
            if input.zoom.is_finite()
                && (input.zoom - 1.0).abs() > 1e-4
                && let Some(at) = input.pos
            {
                editor.view.zoom_at(origin, at, input.zoom);
            }
            editor.view.pan(input.scroll);
        }
        let tool = if input.space || input.middle_down {
            Tool::Hand
        } else {
            editor.effective_tool(input.mods)
        };
        if input.pressed && input.hover {
            self.active = true;
            self.panning = tool == Tool::Hand;
            if tool == Tool::Zoom
                && let Some(at) = input.pos
            {
                let factor = if input.mods.alt { 0.5 } else { 2.0 };
                self.editor.view.zoom_at(origin, at, factor);
            }
        }
        if !self.active {
            return;
        }
        if self.panning || tool == Tool::Zoom {
            if input.down {
                self.editor.view.pan(if self.panning {
                    input.delta
                } else {
                    Vec2::ZERO
                });
            }
            if input.released || !input.down {
                self.active = false;
            }
            return;
        }
        let Some(at) = input.pos else { return };
        let point = self.editor.view.to_scene(origin, at);
        if input.double_clicked && self.editor.effective_tool(input.mods) == Tool::Selection {
            self.editor.enter_group(scene, point);
            self.active = false;
            return;
        }
        if input.pressed {
            self.editor.press(scene, point, input.mods);
        } else if input.down {
            self.editor.drag(scene, point, input.mods);
        }
        if input.released {
            self.editor.release(scene, point, input.mods);
            self.active = false;
        }
        self.editor.prune(scene);
    }

    fn command_key(&mut self, scene: &mut Scene, key: Key, mods: Mods, canvas: Rect) -> bool {
        let editor = &mut self.editor;
        let changed = match (key, mods.shift, mods.alt) {
            (Key::A, false, false) => editor.key(scene, EditKey::SelectAll, mods),
            (Key::G, false, false) => editor.group_selection(scene),
            (Key::G, true, false) => editor.ungroup_selection(scene),
            (Key::CloseBracket, shift, false) => editor.order_selection(
                scene,
                if shift {
                    Placement::Front
                } else {
                    Placement::Forward
                },
            ),
            (Key::OpenBracket, shift, false) => editor.order_selection(
                scene,
                if shift {
                    Placement::Back
                } else {
                    Placement::Backward
                },
            ),
            (Key::Num2, false, false) => editor.lock_selection(scene),
            (Key::Num2, false, true) => editor.unlock_all(scene),
            (Key::Num3, false, false) => editor.hide_selection(scene),
            (Key::Num3, false, true) => editor.show_all(scene),
            (Key::C, false, false) => {
                self.clipboard = editor.copy_selection(scene);
                false
            }
            (Key::X, false, false) => {
                self.clipboard = editor.copy_selection(scene);
                editor.delete_items(scene)
            }
            (Key::V | Key::F, false, false) => editor.paste(scene, &self.clipboard, false),
            (Key::B, false, false) => editor.paste(scene, &self.clipboard, true),
            (Key::Num0, false, false) => {
                self.fit(canvas, scene);
                false
            }
            (Key::Num1, false, false) => {
                let zoom = self.editor.view.zoom;
                self.editor
                    .view
                    .zoom_at(canvas.min, canvas.center(), 1.0 / zoom);
                false
            }
            (Key::Plus | Key::Equals, _, false) => {
                self.editor.view.zoom_at(canvas.min, canvas.center(), 1.25);
                false
            }
            (Key::Minus, _, false) => {
                self.editor.view.zoom_at(canvas.min, canvas.center(), 0.8);
                false
            }
            _ => false,
        };
        self.editor.prune(scene);
        changed
    }

    /// Handles a key. Returns whether the scene changed.
    pub(crate) fn key(&mut self, scene: &mut Scene, key: Key, mods: Mods, canvas: Rect) -> bool {
        if mods.command {
            return self.command_key(scene, key, mods, canvas);
        }
        if !mods.alt
            && let Some(tool) = Tool::from_key(key, mods.shift)
        {
            self.editor.finish_pen();
            self.editor.tool = tool;
            return false;
        }
        let edit = match key {
            Key::ArrowLeft => EditKey::Left,
            Key::ArrowRight => EditKey::Right,
            Key::ArrowUp => EditKey::Up,
            Key::ArrowDown => EditKey::Down,
            Key::Delete | Key::Backspace => EditKey::Delete,
            Key::Enter => EditKey::Enter,
            Key::Escape => EditKey::Escape,
            _ => return false,
        };
        let changed = self.editor.key(scene, edit, mods);
        self.editor.prune(scene);
        changed
    }
}

/// Groups of the toolbox, split by a thin line.
const TOOL_GROUPS: [&[Tool]; 4] = [
    &[Tool::Selection, Tool::Direct],
    &[
        Tool::Pen,
        Tool::AddAnchor,
        Tool::DeleteAnchor,
        Tool::ConvertAnchor,
    ],
    &[Tool::Rectangle, Tool::Ellipse],
    &[Tool::Hand, Tool::Zoom],
];

/// The toolbox: one icon button per tool, in groups.
pub(crate) fn toolbox(ui: &mut egui::Ui, workspace: &mut Workspace) {
    let palette = crate::theme::palette(ui);
    ui.spacing_mut().item_spacing = Vec2::splat(crate::theme::SPACE_1);
    for (index, group) in TOOL_GROUPS.iter().enumerate() {
        if index > 0 {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(32.0, 9.0), Sense::hover());
            ui.painter().hline(
                rect.x_range().shrink(6.0),
                rect.center().y,
                egui::Stroke::new(1.0, palette.border),
            );
        }
        for tool in *group {
            let selected = workspace.editor.tool == *tool;
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::RadioButton,
                    ui.is_enabled(),
                    selected,
                    tool.name(),
                )
            });
            if ui.is_rect_visible(rect) {
                let fill = if selected {
                    palette.brand
                } else if response.is_pointer_button_down_on() {
                    palette.bg_strong
                } else if response.hovered() {
                    palette.bg_tertiary
                } else {
                    egui::Color32::TRANSPARENT
                };
                ui.painter().rect_filled(rect, crate::theme::RADIUS, fill);
                let color = if selected || response.hovered() {
                    palette.text
                } else {
                    palette.text_secondary
                };
                super::icons::paint(
                    ui.painter(),
                    *tool,
                    rect.shrink(6.0),
                    color,
                    if selected { palette.brand } else { palette.bg },
                );
                if response.has_focus() {
                    ui.painter().rect_stroke(
                        rect,
                        crate::theme::RADIUS,
                        egui::Stroke::new(1.5, palette.brand_text),
                        egui::StrokeKind::Outside,
                    );
                }
            }
            if response.on_hover_text(tool.name()).clicked() {
                workspace.editor.tool = *tool;
            }
        }
    }
}

fn shapes_of(scene: &Scene, ids: &[ItemId], out: &mut Vec<ItemId>) {
    for id in ids {
        let Some(item) = scene.find(*id) else {
            continue;
        };
        match &item.kind {
            ItemKind::Shape { .. } => out.push(*id),
            ItemKind::Group { children, .. } => {
                let members: Vec<ItemId> = children.iter().map(|c| c.id).collect();
                shapes_of(scene, &members, out);
            }
        }
    }
}

/// The canvas: the rendered scene with the outlines, points and handles of
/// the selection over it. Returns the rectangle it took.
pub(crate) fn canvas(
    ui: &mut egui::Ui,
    workspace: &mut Workspace,
    scene: &mut Scene,
    preview: Option<(egui::TextureId, Resolution)>,
) -> Rect {
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let rect = response.rect;
    let origin = rect.min;
    workspace.fit_if_new(rect, scene);

    let double_clicked = response.double_clicked();
    let hovered = response.hovered();
    let input = ui.input(|i| PointerInput {
        hover: hovered,
        pos: i.pointer.interact_pos(),
        pressed: i.pointer.primary_pressed(),
        down: i.pointer.primary_down(),
        released: i.pointer.primary_released(),
        mods: mods_of(i.modifiers),
        space: i.key_down(Key::Space),
        middle_down: i.pointer.middle_down(),
        double_clicked,
        delta: i.pointer.delta(),
        zoom: if hovered { i.zoom_delta() } else { 1.0 },
        scroll: if response.hovered() && !i.modifiers.command {
            i.smooth_scroll_delta
        } else {
            Vec2::ZERO
        },
    });
    workspace.pointer(scene, origin, &input);

    let view = workspace.editor.view;
    let board = Rect::from_two_pos(
        view.to_screen(origin, Pos::new(0.0, 0.0)),
        view.to_screen(
            origin,
            Pos::new(
                scene.resolution.width as f32,
                scene.resolution.height as f32,
            ),
        ),
    );
    painter.rect_filled(rect, 0.0, Color32::from_gray(38));
    painter.rect_filled(board, 0.0, Color32::from_gray(10));
    if let Some((texture, _)) = preview {
        painter.image(
            texture,
            board,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    painter.rect_stroke(
        board,
        0.0,
        Stroke::new(1.0, Color32::from_gray(90)),
        egui::StrokeKind::Outside,
    );
    paint_overlay(&painter.with_clip_rect(rect), origin, workspace, scene);
    let palette = crate::theme::palette(ui);
    if scene.items().is_empty() {
        let lines = [
            ("Scène vide", true),
            (
                "Dessinez avec la plume (P), un rectangle (M) ou une ellipse (L),",
                false,
            ),
            ("ou déposez une vidéo ou une image ici.", false),
        ];
        for (index, (line, title)) in lines.iter().enumerate() {
            painter.text(
                board.center() + egui::vec2(0.0, (index as f32 - 1.0) * 18.0),
                egui::Align2::CENTER_CENTER,
                *line,
                egui::FontId::proportional(if *title { 14.0 } else { 12.0 }),
                if *title {
                    palette.text
                } else {
                    palette.text_secondary
                },
            );
        }
    }
    // Size, rate and zoom of the drawing, in a corner of the work plane.
    painter.text(
        rect.left_bottom() + egui::vec2(8.0, -6.0),
        egui::Align2::LEFT_BOTTOM,
        format!(
            "{} × {} · {} i/s · {:.0} %",
            scene.resolution.width,
            scene.resolution.height,
            scene.frame_rate.numerator / scene.frame_rate.denominator.max(1),
            workspace.editor.view.zoom * 100.0
        ),
        egui::FontId::proportional(10.0),
        palette.text_tertiary,
    );

    if response.hovered() {
        ui.ctx().set_cursor_icon(match workspace.editor.tool {
            Tool::Hand => CursorIcon::Grab,
            Tool::Zoom => CursorIcon::ZoomIn,
            Tool::Selection | Tool::Direct => CursorIcon::Default,
            _ => CursorIcon::Crosshair,
        });
    }
    rect
}

fn paint_overlay(painter: &egui::Painter, origin: Pos2, workspace: &Workspace, scene: &Scene) {
    let editor = &workspace.editor;
    let view = editor.view;
    let screen = |p: Pos| view.to_screen(origin, p);
    let line = Stroke::new(1.5, ACCENT);

    let mut shapes = Vec::new();
    shapes_of(scene, &editor.selection, &mut shapes);
    for id in &shapes {
        let Some(item) = scene.find(*id) else {
            continue;
        };
        let ItemKind::Shape { anchors, closed } = &item.kind else {
            continue;
        };
        let points: Vec<Pos2> = flatten(anchors, *closed, 16)
            .into_iter()
            .map(screen)
            .collect();
        painter.add(egui::Shape::line(points, line));
    }

    let tool = editor.tool;
    if matches!(
        tool,
        Tool::Direct | Tool::Pen | Tool::AddAnchor | Tool::DeleteAnchor | Tool::ConvertAnchor
    ) {
        for id in &shapes {
            let Some(item) = scene.find(*id) else {
                continue;
            };
            let ItemKind::Shape { anchors, .. } = &item.kind else {
                continue;
            };
            for (index, anchor) in anchors.iter().enumerate() {
                let selected = editor.anchors.contains(&(*id, index));
                if selected {
                    for handle in [anchor.handle_in, anchor.handle_out] {
                        if (handle.x - anchor.position.x).hypot(handle.y - anchor.position.y) > 1e-3
                        {
                            painter.line_segment(
                                [screen(anchor.position), screen(handle)],
                                Stroke::new(1.0, ACCENT),
                            );
                            painter.circle(
                                screen(handle),
                                3.5,
                                Color32::WHITE,
                                Stroke::new(1.0, ACCENT),
                            );
                        }
                    }
                }
                let square = Rect::from_center_size(screen(anchor.position), Vec2::splat(7.0));
                painter.rect(
                    square,
                    0.0,
                    if selected { ACCENT } else { Color32::WHITE },
                    Stroke::new(1.0, ACCENT),
                    egui::StrokeKind::Middle,
                );
            }
        }
    } else if let Some(bounds) = editor.selection_bounds(scene) {
        paint_bounds(painter, origin, &view, &bounds);
    }

    if let (Some(last), Some(hover)) = (editor.pen_last(), workspace.hover) {
        let ghost = [last, prism_core::vector::Anchor::corner(hover)];
        let points: Vec<Pos2> = flatten(&ghost, false, 16).into_iter().map(screen).collect();
        painter.add(egui::Shape::line(
            points,
            Stroke::new(1.0, ACCENT.gamma_multiply(0.7)),
        ));
        painter.circle_filled(screen(last.position), 3.5, ACCENT);
    }
    if let Some((a, b)) = editor.marquee() {
        let rect = Rect::from_two_pos(screen(a), screen(b));
        painter.rect(
            rect,
            0.0,
            Color32::from_rgba_unmultiplied(52, 140, 255, 30),
            Stroke::new(1.0, ACCENT),
            egui::StrokeKind::Middle,
        );
    }
}

fn paint_bounds(painter: &egui::Painter, origin: Pos2, view: &super::view::View, bounds: &Bounds) {
    let a = view.to_screen(origin, bounds.min);
    let b = view.to_screen(origin, bounds.max);
    let rect = Rect::from_two_pos(a, b);
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, ACCENT),
        egui::StrokeKind::Middle,
    );
    let (cx, cy) = (rect.center().x, rect.center().y);
    for p in [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        pos2(cx, rect.top()),
        pos2(rect.right(), cy),
        pos2(cx, rect.bottom()),
        pos2(rect.left(), cy),
    ] {
        painter.rect(
            Rect::from_center_size(p, Vec2::splat(7.0)),
            0.0,
            Color32::WHITE,
            Stroke::new(1.0, ACCENT),
            egui::StrokeKind::Middle,
        );
    }
}

/// The panel of the look: fill, outline and opacity of the selection, or
/// the colours of the next shapes when nothing is selected.
pub(crate) fn appearance_panel(ui: &mut egui::Ui, workspace: &mut Workspace, scene: &mut Scene) {
    ui.label(egui::RichText::new("Apparence").semibold());
    ui.add_space(4.0);
    let editor = &mut workspace.editor;
    let ids: Vec<ItemId> = editor
        .selection
        .iter()
        .copied()
        .filter(|id| scene.find(*id).is_some())
        .collect();
    let Some(first) = ids.first().copied() else {
        ui.label(egui::RichText::new("Prochaines formes").weak());
        style_editor(
            ui,
            &mut editor.style.fill,
            &mut editor.style.stroke,
            &mut editor.style.width,
        );
        return;
    };
    let Some(item) = scene.find(first) else {
        return;
    };
    let group = matches!(item.kind, ItemKind::Group { .. });
    let state = item.appearance.active_state();
    let (mut fill, mut stroke) = (state.fill.clone(), state.stroke.clone());
    let (before_fill, before_stroke) = (fill.clone(), stroke.clone());
    let mut width = item.appearance.stroke_style.width;
    let before_width = width;
    if group {
        ui.label(
            egui::RichText::new("Le fond et le contour d'un groupe remplacent ceux de ses membres")
                .weak(),
        );
    }
    super::paint::paint_editor(ui, "fill", "Fond", &mut fill);
    super::paint::paint_editor(ui, "stroke", "Contour", &mut stroke);
    ui.horizontal(|ui| {
        ui.label("Épaisseur");
        ui.add(
            egui::DragValue::new(&mut width)
                .range(0.0..=400.0)
                .speed(0.5),
        );
    });
    let mut opacity = item.opacity.get();
    let before_opacity = opacity;
    ui.horizontal(|ui| {
        ui.label("Opacité");
        ui.add(egui::Slider::new(&mut opacity, 0.0..=1.0));
    });
    for id in ids {
        let Some(item) = scene.find_mut(id) else {
            continue;
        };
        if fill != before_fill {
            item.appearance.active_state_mut().fill = fill.clone();
        }
        if stroke != before_stroke {
            item.appearance.active_state_mut().stroke = stroke.clone();
        }
        if width != before_width {
            item.appearance.stroke_style.width = width;
        }
        if opacity != before_opacity {
            item.opacity = Unit::new(opacity);
        }
    }
    // The next shapes look like the one just edited, when it is a colour.
    if let Some(Paint::Solid { color }) = &fill {
        editor.style.fill = Some(*color);
    }
    if let Some(Paint::Solid { color }) = &stroke {
        editor.style.stroke = Some(*color);
    }
}

fn style_editor(
    ui: &mut egui::Ui,
    fill: &mut Option<[f32; 4]>,
    stroke: &mut Option<[f32; 4]>,
    width: &mut f32,
) {
    for (label, paint) in [("Fond", &mut *fill), ("Contour", &mut *stroke)] {
        ui.horizontal(|ui| {
            let mut on = paint.is_some();
            if ui.checkbox(&mut on, label).changed() {
                *paint = on.then_some([1.0, 1.0, 1.0, 1.0]);
            }
            if let Some(color) = paint {
                let [r, g, b, a] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                let mut shown = Color32::from_rgba_unmultiplied(r, g, b, a);
                if egui::color_picker::color_edit_button_srgba(
                    ui,
                    &mut shown,
                    egui::color_picker::Alpha::OnlyBlend,
                )
                .changed()
                {
                    *color = shown.to_srgba_unmultiplied().map(|c| f32::from(c) / 255.0);
                }
            }
        });
    }
    ui.horizontal(|ui| {
        ui.label("Épaisseur");
        ui.add(egui::DragValue::new(width).range(0.0..=400.0).speed(0.5));
    });
}
