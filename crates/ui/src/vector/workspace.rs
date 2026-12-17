//! The work plane: the toolbox, the canvas where the scene is edited with
//! the pointer, and the panel of the look of the selection.

use egui::{Color32, CursorIcon, Key, Pos2, Rect, Sense, Stroke, Vec2, pos2};
use prism_core::Resolution;
use prism_core::vector::{Bounds, Item, ItemId, ItemKind, Placement, Pos, Scene, flatten};

use super::editor::{EditKey, Editor, Mods, PenHint};
use super::tool::Tool;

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
    /// The text put on the system clipboard for `clipboard`, to know it
    /// again when it comes back.
    clipboard_text: String,
    /// Items were copied since the system clipboard was written.
    copied: bool,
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

    /// Pastes what the clipboard of the system holds: the items copied
    /// here, with everything they carry, or a drawing from another program
    /// (SVG), groups kept, in the middle of the scene. Returns whether
    /// anything was pasted.
    pub(crate) fn paste_text(&mut self, scene: &mut Scene, text: &str) -> bool {
        if !self.clipboard.is_empty() && text == self.clipboard_text {
            let items = self.clipboard.clone();
            return self.editor.paste(scene, &items, false);
        }
        let size = Pos::new(
            scene.resolution.width as f32,
            scene.resolution.height as f32,
        );
        let Some(items) = super::svg::find_svg(text).and_then(|svg| super::svg::read(svg, size))
        else {
            return false;
        };
        self.editor.paste(scene, &items, false)
    }

    /// Writes the items copied since the last call to the clipboard of the
    /// system, as SVG, so that other programs can paste them and so that a
    /// paste here knows them again.
    pub(crate) fn publish_copy(&mut self, ctx: &egui::Context, scene: &Scene) {
        if !std::mem::take(&mut self.copied) || self.clipboard.is_empty() {
            return;
        }
        let size = Pos::new(
            scene.resolution.width as f32,
            scene.resolution.height as f32,
        );
        self.clipboard_text = super::svg::write(&self.clipboard, size);
        ctx.copy_text(self.clipboard_text.clone());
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
                self.copied = true;
                false
            }
            (Key::X, false, false) => {
                self.clipboard = editor.copy_selection(scene);
                self.copied = true;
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

/// Groups of the toolbox, split by a thin line: selecting, creating,
/// moving the view.
const TOOL_GROUPS: [&[Tool]; 3] = [
    &[Tool::Selection, Tool::Direct],
    &[Tool::Pen, Tool::Rectangle, Tool::Ellipse],
    &[Tool::Hand, Tool::Zoom],
];

/// Side of a tool button, in points.
const TOOL_BUTTON: f32 = 36.0;

/// The toolbox: one icon button per tool, in groups, and under them the
/// colours of the next shapes.
pub(crate) fn toolbox(ui: &mut egui::Ui, workspace: &mut Workspace) {
    let palette = crate::theme::palette(ui);
    ui.spacing_mut().item_spacing = Vec2::splat(crate::theme::SPACE_1);
    ui.vertical_centered(|ui| {
        for (index, group) in TOOL_GROUPS.iter().enumerate() {
            if index > 0 {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(TOOL_BUTTON, 9.0), Sense::hover());
                ui.painter().hline(
                    rect.x_range().shrink(6.0),
                    rect.center().y,
                    egui::Stroke::new(1.0, palette.border),
                );
            }
            for tool in *group {
                tool_button(ui, workspace, *tool);
            }
        }
    });
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
        style_swatches(ui, &mut workspace.editor.style)
    });
}

fn tool_button(ui: &mut egui::Ui, workspace: &mut Workspace, tool: Tool) {
    let palette = crate::theme::palette(ui);
    let selected = workspace.editor.tool == tool;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(TOOL_BUTTON), Sense::click());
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
        let color = if selected {
            egui::Color32::WHITE
        } else if response.hovered() {
            palette.text
        } else {
            palette.text_secondary
        };
        super::icons::paint(
            ui.painter(),
            tool,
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
    let response = response.on_hover_ui(|ui| {
        ui.set_max_width(220.0);
        ui.label(egui::RichText::new(tool.name()).family(crate::theme::semibold()));
        ui.label(egui::RichText::new(tool.hint()).color(palette.text_secondary));
    });
    if response.clicked() {
        workspace.editor.finish_pen();
        workspace.editor.tool = tool;
    }
}

/// Fill and outline of the next shapes. Click to pick a colour, right-click
/// for none.
fn style_swatches(ui: &mut egui::Ui, style: &mut super::editor::Style) {
    ui.spacing_mut().item_spacing.y = crate::theme::SPACE_1;
    // Bottom up: the outline first, so that the fill ends above it.
    swatch_button(ui, "Contour des prochaines formes", &mut style.stroke);
    swatch_button(ui, "Fond des prochaines formes", &mut style.fill);
}

fn swatch_button(ui: &mut egui::Ui, tip: &str, paint: &mut Option<[f32; 4]>) {
    let palette = crate::theme::palette(ui);
    let size = Vec2::new(28.0, 20.0);
    let response = match paint {
        Some(color) => {
            let [r, g, b, a] = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
            let mut shown = Color32::from_rgba_unmultiplied(r, g, b, a);
            let response = ui
                .scope(|ui| {
                    ui.spacing_mut().interact_size = size;
                    egui::color_picker::color_edit_button_srgba(
                        ui,
                        &mut shown,
                        egui::color_picker::Alpha::OnlyBlend,
                    )
                })
                .inner;
            if response.changed() {
                *color = shown.to_srgba_unmultiplied().map(|c| f32::from(c) / 255.0);
            }
            response
        }
        None => {
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            let painter = ui.painter();
            painter.rect_stroke(
                rect.shrink(1.0),
                3.0,
                egui::Stroke::new(1.0, palette.text_tertiary),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    rect.left_bottom() + Vec2::new(3.0, -3.0),
                    rect.right_top() + Vec2::new(-3.0, 3.0),
                ],
                egui::Stroke::new(1.5, palette.danger_text),
            );
            if response.clicked() {
                *paint = Some([1.0, 1.0, 1.0, 1.0]);
            }
            response
        }
    };
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip.to_owned()));
    if response.secondary_clicked() {
        *paint = None;
    }
    response.on_hover_text(format!("{tip} · clic droit : aucun"));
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
    let palette = crate::theme::palette(ui);
    painter.rect_filled(rect, 0.0, palette.canvas);
    // A soft shadow under the board lifts it off the plane.
    for (grow, alpha) in [(10.0, 10), (6.0, 14), (3.0, 20)] {
        painter.rect_filled(
            board.expand(grow).translate(Vec2::new(0.0, 2.0)),
            4.0 + grow,
            Color32::from_black_alpha(alpha),
        );
    }
    painter.rect_filled(board, 0.0, Color32::BLACK);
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
        Stroke::new(1.0, palette.border),
        egui::StrokeKind::Outside,
    );
    let alt = ui.input(|i| i.modifiers.alt);
    paint_overlay(&painter.with_clip_rect(rect), origin, workspace, scene, alt);
    // Size and rate of the drawing, in a corner of the work plane.
    painter.text(
        rect.left_bottom() + egui::vec2(10.0, -8.0),
        egui::Align2::LEFT_BOTTOM,
        format!(
            "{} × {} · {} i/s",
            scene.resolution.width,
            scene.resolution.height,
            scene.frame_rate.numerator / scene.frame_rate.denominator.max(1),
        ),
        egui::FontId::proportional(crate::theme::SIZE_BODY),
        palette.text_tertiary,
    );
    zoom_bar(ui, workspace, scene, rect);

    if response.hovered() {
        let pen_edit = workspace.hover.is_some_and(|at| {
            workspace.editor.tool == Tool::Pen
                && workspace
                    .editor
                    .pen_hint(scene, at, ui.input(|i| i.modifiers.alt))
                    .is_some_and(|hint| hint != PenHint::New)
        });
        ui.ctx().set_cursor_icon(match workspace.editor.tool {
            Tool::Pen if pen_edit => CursorIcon::PointingHand,
            Tool::Hand => CursorIcon::Grab,
            Tool::Zoom => CursorIcon::ZoomIn,
            Tool::Selection | Tool::Direct => CursorIcon::Default,
            _ => CursorIcon::Crosshair,
        });
    }
    rect
}

/// The zoom of the work plane, in the bottom right corner: less, the zoom
/// (a click puts it at 100 %), more, and fit to the window.
fn zoom_bar(ui: &mut egui::Ui, workspace: &mut Workspace, scene: &Scene, canvas: Rect) {
    use egui::{Align2, FontId, StrokeKind};
    let palette = crate::theme::palette(ui);
    let font = FontId::proportional(crate::theme::SIZE_BODY);
    let height = 24.0;
    let cells = [("−", 24.0), ("", 52.0), ("+", 24.0), ("Ajuster", 58.0)];
    let width: f32 = cells.iter().map(|(_, w)| w).sum();
    let bar = Rect::from_min_size(
        pos2(
            canvas.right() - width - 10.0,
            canvas.bottom() - height - 8.0,
        ),
        Vec2::new(width, height),
    );
    ui.painter()
        .rect_filled(bar, crate::theme::RADIUS, palette.bg.gamma_multiply(0.92));
    ui.painter().rect_stroke(
        bar,
        crate::theme::RADIUS,
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    let zoom = workspace.editor.view.zoom;
    let mut left = bar.left();
    for (index, (label, cell_width)) in cells.iter().enumerate() {
        let rect = Rect::from_min_size(pos2(left, bar.top()), Vec2::new(*cell_width, height));
        left += cell_width;
        let name = match index {
            0 => "Réduire".to_owned(),
            1 => "Zoom à 100 %".to_owned(),
            2 => "Agrandir".to_owned(),
            _ => "Ajuster à la fenêtre (0)".to_owned(),
        };
        let response = ui.interact(rect, ui.id().with(("zoom-bar", index)), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name.clone())
        });
        if response.hovered() {
            ui.painter()
                .rect_filled(rect.shrink(2.0), 3.0, palette.bg_tertiary);
        }
        let text = if index == 1 {
            format!("{:.0} %", zoom * 100.0)
        } else {
            (*label).to_owned()
        };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            font.clone(),
            if index == 1 {
                palette.text_secondary
            } else {
                palette.text
            },
        );
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                3.0,
                Stroke::new(1.5, palette.brand_text),
                StrokeKind::Inside,
            );
        }
        let response = response.on_hover_text(name);
        if response.clicked() {
            let view = &mut workspace.editor.view;
            match index {
                0 => view.zoom_at(canvas.min, canvas.center(), 0.8),
                1 => view.zoom_at(canvas.min, canvas.center(), 1.0 / zoom),
                2 => view.zoom_at(canvas.min, canvas.center(), 1.25),
                _ => workspace.fit(canvas, scene),
            }
        }
    }
}

fn paint_overlay(
    painter: &egui::Painter,
    origin: Pos2,
    workspace: &Workspace,
    scene: &Scene,
    alt: bool,
) {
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
    if matches!(tool, Tool::Direct | Tool::Pen) {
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
    if tool == Tool::Pen
        && let Some(at) = workspace.hover
        && let Some(hint) = editor.pen_hint(scene, at, alt)
    {
        pen_badge(painter, screen(at) + egui::vec2(13.0, 13.0), hint);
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

/// A small mark next to the pointer saying what a click of the pen does:
/// add a point, delete it, convert it, or go on from the end of a path.
fn pen_badge(painter: &egui::Painter, at: Pos2, hint: PenHint) {
    let (fill, glyph) = match hint {
        PenHint::New => return,
        PenHint::Add => (ACCENT, "+"),
        PenHint::Delete => (Color32::from_rgb(222, 74, 74), "−"),
        PenHint::Convert => (Color32::from_rgb(120, 120, 128), "^"),
        PenHint::Continue => (ACCENT, "…"),
    };
    painter.circle_filled(at, 7.5, fill);
    painter.circle_stroke(at, 7.5, Stroke::new(1.0, Color32::WHITE));
    painter.text(
        at,
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::proportional(12.0),
        Color32::WHITE,
    );
}
