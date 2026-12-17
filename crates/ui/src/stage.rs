//! The stage editor, shown in its own window: the screens of the output,
//! and the slices of the composition each one shows.
//!
//! On the left, the composition with the area of each slice; on the right,
//! the selected screen with the corners of each slice. Dragging inside a
//! shape moves it, dragging a corner reshapes it.

use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use prism_core::{
    Area, MAX_MASK_POINTS, MAX_WARP_CELLS, Mask, Point, Quad, Resolution, ScreenId, Slice, SliceId,
    Warp, WarpCurve,
};

use crate::panel::{Action, ControlPanel, Screen as Display};
use crate::slider::Slider;
use crate::theme::{self, Emphasis};

/// Radius of a corner handle, in points.
const HANDLE: f32 = 6.0;
/// Smallest width or height of a slice's area, as a fraction.
const MIN_SIZE: f32 = 0.01;

const SELECTED: Color32 = theme::DARK.brand;
const OTHER: Color32 = theme::DARK.text_secondary;
const MASK: Color32 = theme::DARK.assistive;
/// Tangent handles of a Bézier warp.
const TANGENT: Color32 = theme::DARK.warning;

/// What the stage window shows besides the document.
pub struct StageFrame<'a> {
    /// Composition image registered with the renderer, and its size.
    pub composition: Option<(egui::TextureId, Resolution)>,
    /// Image of each screen of the stage, registered with the renderer.
    pub screens: &'a [(ScreenId, egui::TextureId)],
    /// Simulation of overlapping projectors, while drawn, and its size.
    pub simulation: Option<(egui::TextureId, Resolution)>,
    /// Why the DMX of the fixtures is not sent, and the universes sent.
    pub dmx: (Option<String>, u64),
    /// Displays of the computer.
    pub displays: &'a [Display],
}

/// Selection and drag of the stage editor.
#[derive(Debug, Default)]
pub(crate) struct StageEditor {
    pub(crate) screen: Option<ScreenId>,
    slice: Option<SliceId>,
    /// Point of the selected slice last touched, moved by the arrow keys.
    point: Option<Picked>,
    /// Tab shown: screens, or lighting.
    pub(crate) lighting: bool,
    /// Fixture selected in the lighting tab.
    pub(crate) fixture: Option<prism_core::FixtureId>,
}

/// A point of a slice on its screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picked {
    Corner(usize),
    Warp(usize),
    Mask(usize),
}

/// Movement asked by the arrow keys, in pixels: 1, or 10 with Shift.
fn arrow_nudge(ui: &egui::Ui) -> Option<Vec2> {
    ui.input(|input| {
        let mut delta = Vec2::ZERO;
        for event in &input.events {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            let direction = match key {
                egui::Key::ArrowLeft => Vec2::new(-1.0, 0.0),
                egui::Key::ArrowRight => Vec2::new(1.0, 0.0),
                egui::Key::ArrowUp => Vec2::new(0.0, -1.0),
                egui::Key::ArrowDown => Vec2::new(0.0, 1.0),
                _ => continue,
            };
            delta += direction * if modifiers.shift { 10.0 } else { 1.0 };
        }
        (delta != Vec2::ZERO).then_some(delta)
    })
}

/// The largest rectangle of `aspect` (width over height) centered in
/// `space`.
fn fit(space: Rect, aspect: f32) -> Rect {
    if aspect <= 0.0 || space.width() <= 0.0 || space.height() <= 0.0 {
        return space;
    }
    let size = if space.width() / space.height() > aspect {
        Vec2::new(space.height() * aspect, space.height())
    } else {
        Vec2::new(space.width(), space.width() / aspect)
    };
    Rect::from_center_size(space.center(), size)
}

fn to_screen(rect: Rect, point: Point) -> Pos2 {
    rect.min + Vec2::new(point.x * rect.width(), point.y * rect.height())
}

fn to_fraction(rect: Rect, position: Pos2) -> Point {
    Point::new(
        (position.x - rect.min.x) / rect.width().max(1.0),
        (position.y - rect.min.y) / rect.height().max(1.0),
    )
}

/// `area` with its corner `corner` (top left, top right, bottom right,
/// bottom left) moved to `point`, the opposite corner fixed, kept inside
/// the image.
pub(crate) fn drag_corner(area: Area, corner: usize, point: Point) -> Area {
    let corners = area.corners();
    let fixed = corners[(corner + 2) % 4];
    let x = point.x.clamp(0.0, 1.0);
    let y = point.y.clamp(0.0, 1.0);
    let (left, right) = if corner == 0 || corner == 3 {
        (x.min(fixed.x - MIN_SIZE), fixed.x)
    } else {
        (fixed.x, x.max(fixed.x + MIN_SIZE))
    };
    let (top, bottom) = if corner < 2 {
        (y.min(fixed.y - MIN_SIZE), fixed.y)
    } else {
        (fixed.y, y.max(fixed.y + MIN_SIZE))
    };
    Area {
        x: left.max(0.0),
        y: top.max(0.0),
        width: (right - left.max(0.0)).min(1.0),
        height: (bottom - top.max(0.0)).min(1.0),
    }
}

/// `area` moved by `delta`, kept inside the image.
pub(crate) fn move_area(area: Area, delta: Point) -> Area {
    Area {
        x: (area.x + delta.x).clamp(0.0, 1.0 - area.width),
        y: (area.y + delta.y).clamp(0.0, 1.0 - area.height),
        ..area
    }
}

/// Whether `point` lies inside the convex or concave quad `quad`.
pub(crate) fn quad_contains(quad: &Quad, point: Point) -> bool {
    // Crossings of a ray to the right with the edges.
    let mut inside = false;
    for index in 0..4 {
        let a = quad.0[index];
        let b = quad.0[(index + 1) % 4];
        if (a.y > point.y) != (b.y > point.y) {
            let x = a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if point.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// The outline of `slice` on its screen: the corners of its warp grid, or
/// its four corners.
pub(crate) fn outline(slice: &Slice) -> Quad {
    match &slice.warp {
        Some(warp) if warp.is_valid() => Quad([
            warp.evaluate(0.0, 0.0),
            warp.evaluate(1.0, 0.0),
            warp.evaluate(1.0, 1.0),
            warp.evaluate(0.0, 1.0),
        ]),
        _ => slice.output,
    }
}

/// Lines of the warp grid of `slice`, as drawn on the screen, in fractions.
fn warp_lines(warp: &Warp) -> Vec<Vec<Point>> {
    const SAMPLES: usize = 24;
    let (columns, rows) = warp.cells();
    let samples = |fixed: f32, across: bool| -> Vec<Point> {
        (0..=SAMPLES)
            .map(|index| {
                let t = index as f32 / SAMPLES as f32;
                if across {
                    warp.evaluate(t, fixed)
                } else {
                    warp.evaluate(fixed, t)
                }
            })
            .collect()
    };
    (0..=rows)
        .map(|row| samples(f32::from(row) / f32::from(rows), true))
        .chain((0..=columns).map(|column| samples(f32::from(column) / f32::from(columns), false)))
        .collect()
}

/// Draws a corner handle and returns its drag response.
/// End of a tangent handle of a Bézier warp: a small square.
fn tangent_handle(ui: &egui::Ui, id: egui::Id, center: Pos2) -> egui::Response {
    let rect = Rect::from_center_size(center, Vec2::splat(HANDLE * 2.5));
    let response = ui.interact(rect, id, Sense::drag());
    let side = if response.hovered() || response.dragged() {
        HANDLE * 1.6
    } else {
        HANDLE * 1.2
    };
    ui.painter().rect(
        Rect::from_center_size(center, Vec2::splat(side)),
        1.0,
        TANGENT.gamma_multiply(0.6),
        Stroke::new(1.5, TANGENT),
        egui::StrokeKind::Middle,
    );
    response.on_hover_text("Poignée : glisser pour courber l'image de part et d'autre du point")
}

fn handle(ui: &egui::Ui, id: egui::Id, center: Pos2, color: Color32) -> egui::Response {
    let rect = Rect::from_center_size(center, Vec2::splat(HANDLE * 2.5));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let radius = if response.hovered() || response.dragged() {
        HANDLE * 1.3
    } else {
        HANDLE
    };
    ui.painter().circle(
        center,
        radius,
        color.gamma_multiply(0.6),
        Stroke::new(1.5, color),
    );
    response
}

fn image(ui: &egui::Ui, rect: Rect, texture: Option<egui::TextureId>) {
    ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
    if let Some(texture) = texture {
        ui.painter().image(
            texture,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    ui.painter().rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, theme::palette(ui).border),
        egui::StrokeKind::Outside,
    );
}

impl ControlPanel {
    /// Draws the stage editor; returns what the application must do.
    pub fn stage_ui(&mut self, ui: &mut egui::Ui, frame: &StageFrame<'_>) -> Vec<Action> {
        let before = self.document.composition().clone();
        theme::set_light(ui.ctx(), self.preferences.light_theme);
        if !ui.ctx().egui_wants_keyboard_input() {
            self.undo_keys(ui.ctx());
        }
        let stage = &self.document.composition().stage;
        // A screen or slice removed elsewhere is no longer selected.
        if self
            .stage
            .screen
            .is_none_or(|id| stage.screen(id).is_none())
        {
            self.stage.screen = stage.screens().first().map(prism_core::Screen::id);
        }
        let screen = self.stage.screen.and_then(|id| stage.screen(id));
        if self
            .stage
            .slice
            .is_none_or(|id| screen.is_none_or(|screen| screen.slice(id).is_none()))
        {
            self.stage.slice =
                screen.and_then(|screen| screen.slices.last().map(|slice| slice.id()));
        }

        let style = ui.style().clone();
        egui::Panel::top("stage tabs")
            .frame(theme::bar_frame(&style))
            .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.stage.lighting, false, RichText::new("Écrans").semibold());
                ui.selectable_value(&mut self.stage.lighting, true, RichText::new("Lumière (DMX)").semibold())
                    .on_hover_text("Bandes de LED et luminaires posés sur la composition, leurs couleurs envoyées en Art-Net ou sACN");
            });
        });
        if self.stage.lighting {
            self.lighting_ui(ui, frame);
            self.document.commit(&before);
            return std::mem::take(&mut self.actions);
        }
        egui::Panel::top("stage screens")
            .frame(theme::bar_frame(&style))
            .show(ui, |ui| self.stage_screens(ui, frame));
        if self.stage.screen.is_some() {
            egui::Panel::left("stage slices")
                .frame(theme::side_frame(&style))
                .resizable(true)
                .default_size(260.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.stage_slices(ui);
                        ui.separator();
                        self.stage_objects(ui);
                    });
                });
        }
        egui::CentralPanel::default()
            .frame(theme::canvas_frame(&style))
            .show(ui, |ui| self.stage_views(ui, frame));

        self.document.commit(&before);
        std::mem::take(&mut self.actions)
    }

    fn stage_screens(&mut self, ui: &mut egui::Ui, frame: &StageFrame<'_>) {
        use crate::scene_settings::{choice, toggle};
        use crate::vector::icons::{Glyph, icon_button};
        let palette = theme::palette(ui);
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        // Row 1: the screens, as chips, and the stage file.
        ui.horizontal_wrapped(|ui| {
            let stage = &self.document.composition().stage;
            let ids: Vec<(ScreenId, String)> = stage
                .screens()
                .iter()
                .map(|screen| (screen.id(), screen.name.clone()))
                .collect();
            if ids.is_empty() {
                ui.label(RichText::new("Aucun écran").color(palette.text_tertiary));
            }
            for (id, name) in ids {
                if choice(ui, &name, self.stage.screen == Some(id)).clicked() {
                    self.stage.screen = Some(id);
                    self.stage.slice = None;
                }
            }
            let display = frame
                .displays
                .iter()
                .find(|display| !display.primary)
                .or(frame.displays.first());
            if icon_button(
                ui,
                Glyph::Plus,
                "Ajouter un écran de la taille d'un écran du système, montrant toute la composition",
                true,
            )
            .clicked()
            {
                let count = self.document.composition().stage.screens().len();
                let (width, height) = display.map_or((1920, 1080), |display| {
                    (display.width, display.height)
                });
                let stage = &mut self.document.composition_mut().stage;
                if let Ok(id) = stage.add_screen(format!("Écran {}", count + 1), width, height) {
                    self.stage.screen = Some(id);
                    self.stage.slice = None;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(
                        !self.document.composition().stage.is_empty(),
                        egui::Button::new("Exporter…"),
                    )
                    .on_hover_text("Les écrans et découpes dans un fichier, pour les reprendre dans un autre projet (même salle)")
                    .clicked()
                {
                    self.export_stage();
                }
                if ui
                    .button("Importer…")
                    .on_hover_text("Remplace les écrans et découpes par ceux d'un fichier de scène (Cmd+Z pour revenir)")
                    .clicked()
                {
                    self.import_stage();
                }
            });
        });
        let Some(id) = self.stage.screen else {
            return;
        };
        let stage = &mut self.document.composition_mut().stage;
        let Some(screen) = stage.screen_mut(id) else {
            return;
        };
        ui.add_space(2.0);
        // Row 2: the selected screen.
        let mut remove = false;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut screen.name)
                    .desired_width(120.0)
                    .hint_text("Nom"),
            );
            let (mut width, mut height) = screen.size();
            let mut resized = ui
                .add(
                    egui::DragValue::new(&mut width)
                        .range(1..=prism_core::MAX_SCREEN_SIZE)
                        .suffix(" px"),
                )
                .changed();
            ui.label("×");
            resized |= ui
                .add(
                    egui::DragValue::new(&mut height)
                        .range(1..=prism_core::MAX_SCREEN_SIZE)
                        .suffix(" px"),
                )
                .changed();
            if resized {
                let _ = screen.set_size(width, height);
            }
            ui.label(RichText::new("sur").color(palette.text_tertiary));
            let shown = screen
                .display
                .clone()
                .unwrap_or_else(|| "aucun écran".to_owned());
            egui::ComboBox::from_id_salt("stage display")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut screen.display, None, "aucun écran");
                    for display in frame.displays {
                        let label = format!(
                            "{} ({} × {})",
                            display.name, display.width, display.height
                        );
                        if ui
                            .selectable_label(
                                screen.display.as_deref() == Some(display.name.as_str()),
                                label,
                            )
                            .clicked()
                        {
                            screen.display = Some(display.name.clone());
                            // The screen takes the size of its display.
                            let _ = screen.set_size(display.width, display.height);
                        }
                    }
                })
                .response
                .on_hover_text("La sortie plein écran ouverte sur cet écran du système montre cet écran de la scène");
            ui.separator();
            toggle(ui, "Miroir H", &mut screen.flip.horizontal)
                .on_hover_text("Tout l'écran retourné de gauche à droite : projection par l'arrière");
            toggle(ui, "Miroir V", &mut screen.flip.vertical)
                .on_hover_text("Tout l'écran retourné de haut en bas ; avec « Miroir H » : projecteur accroché à l'envers");
            if cfg!(target_os = "macos") {
                toggle(ui, "Syphon", &mut screen.syphon)
                    .on_hover_text("L'image de cet écran publiée sur Syphon sous « Prism – » et son nom, pour un autre logiciel du Mac");
            } else if cfg!(target_os = "windows") {
                toggle(ui, "Spout", &mut screen.syphon)
                    .on_hover_text("L'image de cet écran publiée sur Spout sous « Prism – » et son nom, pour un autre logiciel du PC");
            }
            toggle(ui, "Mire", &mut screen.test_pattern)
                .on_hover_text("Les découpes montrent une grille au lieu de la composition, pour aligner les projecteurs");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Glyph::Trash, "Supprimer l'écran", true).clicked() {
                    remove = true;
                }
            });
        });
        if remove {
            stage.remove_screen(id);
            self.stage.screen = None;
            return;
        }
        ui.add_space(2.0);
        // Row 3: several screens side by side, as projectors on a wall.
        ui.horizontal_wrapped(|ui| {
            let simulation = &mut stage.simulation;
            toggle(ui, "Simulation", &mut simulation.enabled)
                .on_hover_text("Les écrans côte à côte, leur lumière additionnée là où ils se recouvrent, comme des projecteurs sur un mur : pour régler le fondu des bords sans projecteur");
            ui.label(RichText::new("recouvrement").color(palette.text_tertiary))
                .on_hover_text("Largeur commune à deux écrans voisins, pour la simulation et « Répartir »");
            ui.add(
                egui::DragValue::new(&mut simulation.overlap)
                    .range(0..=prism_core::MAX_SCREEN_SIZE)
                    .suffix(" px"),
            );
            if simulation.enabled {
                ui.label(RichText::new("gamma").color(palette.text_tertiary));
                ui.add(egui::DragValue::new(&mut simulation.gamma).range(1.0..=3.0).speed(0.01));
            }
            if stage.screens().len() > 1
                && ui
                    .button("Répartir")
                    .on_hover_text("La composition étalée sur tous les écrans de gauche à droite, chacun recouvrant le précédent du recouvrement choisi, avec le fondu des bords réglé ; remplace les découpes (Cmd+Z pour revenir)")
                    .clicked()
            {
                stage.spread();
                self.stage.slice = None;
            }
        });
    }

    fn export_stage(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Scène Prism", &[prism_core::STAGE_EXTENSION])
            .set_file_name(format!("Scène.{}", prism_core::STAGE_EXTENSION))
            .save_file()
        else {
            return;
        };
        let path = if path
            .extension()
            .is_some_and(|ext| ext == prism_core::STAGE_EXTENSION)
        {
            path
        } else {
            path.with_extension(prism_core::STAGE_EXTENSION)
        };
        if let Err(error) = prism_core::save_stage(&self.document.composition().stage, &path) {
            self.dialogs.message = Some(format!(
                "Impossible d'enregistrer {} : {}",
                path.display(),
                crate::describe(&error)
            ));
        }
    }

    fn import_stage(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Scène Prism", &[prism_core::STAGE_EXTENSION])
            .pick_file()
        else {
            return;
        };
        match prism_core::load_stage(&path) {
            Ok(stage) => {
                self.document.composition_mut().stage = stage;
                self.stage.screen = None;
                self.stage.slice = None;
                self.stage.point = None;
            }
            Err(error) => {
                self.dialogs.message = Some(format!(
                    "Impossible d'ouvrir {} : {}",
                    path.display(),
                    crate::describe(&error)
                ));
            }
        }
    }

    fn stage_slices(&mut self, ui: &mut egui::Ui) {
        let Some(screen_id) = self.stage.screen else {
            return;
        };
        let resolution = self.document.composition().resolution();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Découpes").semibold());
            if crate::vector::icons::icon_button(
                ui,
                crate::vector::icons::Glyph::Plus,
                "Ajouter une découpe",
                true,
            )
            .clicked()
            {
                let stage = &mut self.document.composition_mut().stage;
                let count = stage
                    .screen(screen_id)
                    .map_or(0, |screen| screen.slices.len());
                self.stage.slice = stage.add_slice(screen_id, format!("Découpe {}", count + 1));
            }
        });
        let stage = &mut self.document.composition_mut().stage;
        let Some(screen) = stage.screen_mut(screen_id) else {
            return;
        };
        let screen_size = screen.size();
        let mut remove = None;
        let mut swap = None;
        let count = screen.slices.len();
        for (index, slice) in screen.slices.iter_mut().enumerate().rev() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut slice.enabled, "")
                    .on_hover_text("Dessiner la découpe");
                let selected = self.stage.slice == Some(slice.id());
                if ui.selectable_label(selected, &slice.name).clicked() {
                    self.stage.slice = Some(slice.id());
                    self.stage.point = None;
                }
                if crate::vector::icons::icon_button(
                    ui,
                    crate::vector::icons::Glyph::Up,
                    "Au-dessus",
                    index + 1 < count,
                )
                .clicked()
                {
                    swap = Some((index, index + 1));
                }
                if crate::vector::icons::icon_button(
                    ui,
                    crate::vector::icons::Glyph::Down,
                    "En dessous",
                    index > 0,
                )
                .clicked()
                {
                    swap = Some((index, index - 1));
                }
                if crate::vector::icons::icon_button(
                    ui,
                    crate::vector::icons::Glyph::Trash,
                    "Supprimer la découpe",
                    true,
                )
                .clicked()
                {
                    remove = Some(slice.id());
                }
            });
        }
        if let Some((a, b)) = swap {
            screen.slices.swap(a, b);
        }
        if let Some(id) = remove {
            stage.remove_slice(id);
            return;
        }
        let Some(slice) = self
            .stage
            .slice
            .and_then(|id| stage.screen_mut(screen_id)?.slice_mut(id))
        else {
            return;
        };
        ui.add_space(theme::SPACE_2);
        ui.add_sized(
            [ui.available_width(), theme::CONTROL_HEIGHT],
            egui::TextEdit::singleline(&mut slice.name).hint_text("Nom"),
        );
        use crate::vector::section::section;
        ui.add_space(theme::SPACE_2);
        section(ui, "slice-input", "Entrée", true, |ui| {
            ui.label(RichText::new("En pixels de la composition").weak());
            let (comp_width, comp_height) = (resolution.width as f32, resolution.height as f32);
            let mut area = [
                slice.input.x * comp_width,
                slice.input.y * comp_height,
                slice.input.width * comp_width,
                slice.input.height * comp_height,
            ];
            let mut changed = false;
            egui::Grid::new("slice input")
                .num_columns(4)
                .show(ui, |ui| {
                    for (label, value, limit) in [
                        ("x", 0, comp_width),
                        ("y", 1, comp_height),
                        ("l", 2, comp_width),
                        ("h", 3, comp_height),
                    ] {
                        ui.label(label);
                        changed |= ui
                            .add(
                                egui::DragValue::new(&mut area[value])
                                    .range(0.0..=limit)
                                    .max_decimals(0),
                            )
                            .changed();
                        if value == 1 {
                            ui.end_row();
                        }
                    }
                });
            if changed {
                let width = (area[2] / comp_width).max(MIN_SIZE);
                let height = (area[3] / comp_height).max(MIN_SIZE);
                slice.input = Area {
                    x: (area[0] / comp_width).clamp(0.0, 1.0 - width),
                    y: (area[1] / comp_height).clamp(0.0, 1.0 - height),
                    width: width.min(1.0),
                    height: height.min(1.0),
                };
            }
            ui.horizontal(|ui| {
                ui.label("Rotation");
                ui.add(
                    Slider::new(&mut slice.rotation, -180.0..=180.0)
                        .suffix("°")
                        .max_decimals(1)
                        .snaps([-90.0, 90.0]),
                );
            });
            ui.horizontal(|ui| {
                crate::scene_settings::toggle(ui, "Miroir H", &mut slice.flip.horizontal);
                crate::scene_settings::toggle(ui, "Miroir V", &mut slice.flip.vertical);
            });
        });
        section(ui, "slice-output", "Sortie", true, |ui| {
            ui.label(RichText::new("En pixels de l'écran").weak())
            .on_hover_text("Flèches : déplacer d'un pixel le dernier point touché sur l'écran (Maj : 10 pixels)");
            let (width, height) = (screen_size.0 as f32, screen_size.1 as f32);
            egui::Grid::new("slice output")
                .num_columns(3)
                .show(ui, |ui| {
                    for (corner, name) in ["haut gauche", "haut droite", "bas droite", "bas gauche"]
                        .iter()
                        .enumerate()
                    {
                        let point = &mut slice.output.0[corner];
                        let (mut x, mut y) = (point.x * width, point.y * height);
                        ui.label(*name);
                        if ui
                            .add(egui::DragValue::new(&mut x).max_decimals(0))
                            .changed()
                        {
                            point.x = x / width;
                        }
                        if ui
                            .add(egui::DragValue::new(&mut y).max_decimals(0))
                            .changed()
                        {
                            point.y = y / height;
                        }
                        ui.end_row();
                    }
                });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Plein écran")
                    .on_hover_text("La découpe couvre tout l'écran")
                    .clicked()
                {
                    slice.output = Quad::FULL;
                }
                if ui
                    .button("Comme l'entrée")
                    .on_hover_text("La découpe garde sa place et sa taille dans l'image")
                    .clicked()
                {
                    slice.output = Quad::from_area(slice.input);
                }
            });
            if slice.warp.is_some() {
                ui.label(
                    RichText::new("La grille de déformation remplace ces coins.")
                        .weak()
                        .italics(),
                );
            }
        });
        section(ui, "slice-warp", "Déformation", true, |ui| {
            let mode = match &slice.warp {
                None => 0,
                Some(warp) if warp.curve == WarpCurve::Linear => 1,
                Some(warp) if warp.curve == WarpCurve::Smooth => 2,
                Some(_) => 3,
            };
            let names = ["Aucune", "Grille droite", "Grille lissée", "Bézier"];
            let mut chosen = mode;
            egui::ComboBox::from_id_salt("slice warp")
            .selected_text(names[mode])
            .show_ui(ui, |ui| {
                for (index, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut chosen, index, *name);
                }
            })
            .response
            .on_hover_text("Une grille de points posée sur la découpe : déplacer un point déforme l'image autour de lui ; « lissée » fait passer des courbes par les points ; « Bézier » ajoute à chaque point des poignées qui courbent l'image à la main");
            if chosen != mode {
                slice.warp = match chosen {
                    0 => None,
                    _ => {
                        let mut warp = slice
                            .warp
                            .take()
                            .unwrap_or_else(|| Warp::from_quad(&slice.output, 4, 4));
                        warp.curve = match chosen {
                            1 => WarpCurve::Linear,
                            2 => WarpCurve::Smooth,
                            _ => {
                                // Handles on the shape as drawn so far.
                                warp.ensure_handles();
                                WarpCurve::Bezier
                            }
                        };
                        Some(warp)
                    }
                };
            }
            if let Some(warp) = &mut slice.warp {
                let (mut columns, mut rows) = warp.cells();
                let mut resized = false;
                ui.horizontal(|ui| {
                    ui.label("Cellules");
                    resized |= ui
                        .add(egui::DragValue::new(&mut columns).range(1..=MAX_WARP_CELLS))
                        .changed();
                    ui.label("×");
                    resized |= ui
                        .add(egui::DragValue::new(&mut rows).range(1..=MAX_WARP_CELLS))
                        .changed();
                });
                if resized {
                    *warp = warp.resized(columns, rows);
                }
                if ui
                    .button("Réinitialiser la grille")
                    .on_hover_text(
                        "Les points reprennent leur place sur les quatre coins de la découpe",
                    )
                    .clicked()
                {
                    let curve = warp.curve;
                    *warp = Warp::from_quad(&slice.output, columns, rows);
                    warp.curve = curve;
                    if curve == WarpCurve::Bezier {
                        warp.ensure_handles();
                    }
                }
            }
        });
        section(ui, "slice-blend", "Fondu des bords", true, |ui| {
            ui.label(RichText::new("Là où deux projecteurs se recouvrent").weak())
            .on_hover_text("Là où l'image de deux projecteurs se recouvre, chacun s'assombrit vers son bord pour que la somme reste égale");
            let blend = &mut slice.blend;
            egui::Grid::new("slice blend").num_columns(2).show(ui, |ui| {
            for (name, value) in [
                ("Gauche", &mut blend.left),
                ("Droite", &mut blend.right),
                ("Haut", &mut blend.top),
                ("Bas", &mut blend.bottom),
            ] {
                ui.label(name);
                let mut percent = *value * 100.0;
                if ui
                    .add(Slider::new(&mut percent, 0.0..=50.0).suffix(" %"))
                    .changed()
                {
                    *value = percent / 100.0;
                }
                ui.end_row();
            }
            ui.label("Courbe");
            ui.add(Slider::new(&mut blend.power, 1.0..=4.0).snaps([2.0]))
                .on_hover_text("1 : rampe droite ; plus haut : plus de lumière au milieu du recouvrement");
            ui.end_row();
            ui.label("Gamma");
            ui.add(Slider::new(&mut blend.gamma, 1.0..=3.0).snaps([2.2]))
                .on_hover_text("Gamma des projecteurs (2,2 en général) : corrige la zone de recouvrement trop sombre ou trop claire");
            ui.end_row();
            ui.label("Noir");
            ui.add(Slider::new(&mut blend.black, 0.0..=0.2).max_decimals(3))
                .on_hover_text("Relève le noir hors des zones de fondu, pour qu'il égale le noir plus clair du recouvrement (deux projecteurs) ; régler sur une image noire");
            ui.end_row();
        });
        });
        section(ui, "slice-mask", "Masque", false, |ui| {
            let mut masked = slice.mask.is_some();
            if crate::scene_settings::toggle(ui, "Activer le masque", &mut masked)
                .on_hover_text("Un polygone sur l'écran : la découpe ne se montre qu'à l'intérieur")
                .changed()
            {
                slice.mask = masked.then(|| Mask::inside(&outline(slice)));
            }
            if let Some(mask) = &mut slice.mask {
                crate::scene_settings::toggle(ui, "Inversé", &mut mask.inverted)
                    .on_hover_text("La découpe se montre à l'extérieur du polygone");
                ui.horizontal(|ui| {
                    ui.label("Bord adouci");
                    ui.add(Slider::new(&mut mask.feather, 0.0..=200.0).suffix(" px"));
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            mask.points.len() < MAX_MASK_POINTS,
                            egui::Button::new("+ Point"),
                        )
                        .on_hover_text("Un point au milieu du plus long côté")
                        .clicked()
                    {
                        mask.split_longest_edge();
                    }
                    ui.label(RichText::new("clic droit sur un point : le retirer").weak());
                });
            }
        });
    }

    fn stage_views(&mut self, ui: &mut egui::Ui, frame: &StageFrame<'_>) {
        let Some(screen_id) = self.stage.screen else {
            ui.centered_and_justified(|ui| {
                ui.label(
                    "Aucun écran : chaque sortie montre toute la composition.\n« + Écran » en crée un, montrant toute la composition ; ajoutez-y des découpes.",
                );
            });
            return;
        };
        let mut space = ui.available_rect_before_wrap();
        // The simulation, below the two views.
        if let Some((texture, size)) = frame.simulation {
            let height = space.height() * 0.4;
            let area = Rect::from_min_max(
                Pos2::new(space.min.x, space.max.y - height + 20.0),
                space.max,
            );
            ui.painter().text(
                Pos2::new(space.min.x, space.max.y - height),
                egui::Align2::LEFT_TOP,
                "Simulation : les écrans côte à côte, lumière additionnée",
                egui::TextStyle::Body.resolve(ui.style()),
                ui.visuals().text_color(),
            );
            let rect = fit(area, size.width as f32 / size.height.max(1) as f32);
            image(ui, rect, Some(texture));
            space.max.y -= height + 8.0;
        }
        let gap = 16.0;
        let half = (space.width() - gap) / 2.0;
        let title = 20.0;
        let left = Rect::from_min_size(
            space.min + Vec2::new(0.0, title),
            Vec2::new(half, space.height() - title),
        );
        let right = Rect::from_min_size(
            space.min + Vec2::new(half + gap, title),
            Vec2::new(half, space.height() - title),
        );
        ui.painter().text(
            space.min,
            egui::Align2::LEFT_TOP,
            "Entrée : la composition",
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().text_color(),
        );
        ui.painter().text(
            space.min + Vec2::new(half + gap, 0.0),
            egui::Align2::LEFT_TOP,
            "Sortie : l'écran",
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().text_color(),
        );

        let resolution = self.document.composition().resolution();
        let input = fit(
            left,
            resolution.width as f32 / resolution.height.max(1) as f32,
        );
        image(ui, input, frame.composition.map(|(texture, _)| texture));
        let Some(screen) = self.document.composition().stage.screen(screen_id) else {
            return;
        };
        let (width, height) = screen.size();
        let output = fit(right, width as f32 / height.max(1) as f32);
        let texture = frame
            .screens
            .iter()
            .find(|(id, _)| *id == screen_id)
            .map(|(_, texture)| *texture);
        image(ui, output, texture);
        ui.allocate_rect(space, Sense::hover());

        // Outlines of every slice; the selected one on top, with handles.
        for slice in &screen.slices {
            let color = if Some(slice.id()) == self.stage.slice {
                SELECTED
            } else {
                OTHER.gamma_multiply(if slice.enabled { 1.0 } else { 0.4 })
            };
            // The area as the slice reads it: turned and mirrored.
            let aspect = resolution.width as f32 / resolution.height.max(1) as f32;
            let corners = Area::FULL
                .corners()
                .map(|local| to_screen(input, slice.source(local.x, local.y, aspect)));
            ui.painter().add(egui::Shape::closed_line(
                corners.to_vec(),
                Stroke::new(1.5, color),
            ));
            match &slice.warp {
                Some(warp) if warp.is_valid() => {
                    for line in warp_lines(warp) {
                        let line = line.into_iter().map(|point| to_screen(output, point));
                        ui.painter()
                            .add(egui::Shape::line(line.collect(), Stroke::new(1.0, color)));
                    }
                }
                _ => {
                    let quad = slice.output.0.map(|point| to_screen(output, point));
                    ui.painter().add(egui::Shape::closed_line(
                        quad.to_vec(),
                        Stroke::new(1.5, color),
                    ));
                }
            }
        }

        // Clicks pick the slice under the pointer, topmost first.
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let clicked = ui.input(|input| input.pointer.primary_pressed());
        if clicked && let Some(position) = pointer {
            let picked = screen.slices.iter().rev().find(|slice| {
                (input.contains(position) && {
                    let point = to_fraction(input, position);
                    let area = slice.input;
                    (area.x..=area.x + area.width).contains(&point.x)
                        && (area.y..=area.y + area.height).contains(&point.y)
                }) || (output.contains(position)
                    && quad_contains(&outline(slice), to_fraction(output, position)))
            });
            if let Some(slice) = picked
                && self.stage.slice != Some(slice.id())
            {
                self.stage.slice = Some(slice.id());
                self.stage.point = None;
                return;
            }
        }

        let Some(slice_id) = self.stage.slice else {
            return;
        };
        let Some(slice) = self
            .document
            .composition_mut()
            .stage
            .screen_mut(screen_id)
            .and_then(|screen| screen.slice_mut(slice_id))
        else {
            return;
        };
        let base = ui.id().with(("slice", slice_id.0));

        // Inside the shapes: drag to move.
        let input_rect = Rect::from_two_pos(
            to_screen(input, slice.input.corners()[0]),
            to_screen(input, slice.input.corners()[2]),
        );
        let moving = ui.interact(input_rect, base.with("input move"), Sense::drag());
        if moving.dragged() {
            let delta = moving.drag_delta();
            slice.input = move_area(
                slice.input,
                Point::new(delta.x / input.width(), delta.y / input.height()),
            );
        }
        let shape = outline(slice);
        let bounds = Rect::from_points(&shape.0.map(|point| to_screen(output, point)));
        let moving = ui.interact(bounds, base.with("output move"), Sense::drag());
        if moving.dragged()
            && moving.interact_pointer_pos().is_some_and(|position| {
                quad_contains(&shape, to_fraction(output, position - moving.drag_delta()))
            })
        {
            let delta = moving.drag_delta();
            let warp_points = slice
                .warp
                .as_mut()
                .map(|warp| warp.points_mut())
                .unwrap_or_default();
            for point in slice.output.0.iter_mut().chain(warp_points) {
                point.x += delta.x / output.width();
                point.y += delta.y / output.height();
            }
        }

        // Points of the mask: drag to move, right click to remove.
        if let Some(mask) = &mut slice.mask {
            let outline_points: Vec<Pos2> = mask
                .points
                .iter()
                .map(|point| to_screen(output, *point))
                .collect();
            ui.painter().add(egui::Shape::closed_line(
                outline_points,
                Stroke::new(1.5, MASK),
            ));
            let mut removed = None;
            let count = mask.points.len();
            for (index, point) in mask.points.iter_mut().enumerate() {
                let center = to_screen(output, *point);
                let response = handle(ui, base.with(("mask", index)), center, MASK);
                if response.drag_started() || response.clicked() {
                    self.stage.point = Some(Picked::Mask(index));
                }
                if response.dragged()
                    && let Some(position) = response.interact_pointer_pos()
                {
                    *point = to_fraction(output, position);
                }
                if response.secondary_clicked() && count > 3 {
                    removed = Some(index);
                }
            }
            if let Some(index) = removed {
                mask.points.remove(index);
            }
        }

        // Points of the warp grid: drag to bend the image.
        if let Some(warp) = &mut slice.warp {
            for (index, point) in warp.points_mut().iter_mut().enumerate() {
                let center = to_screen(output, *point);
                let response = handle(ui, base.with(("warp", index)), center, SELECTED);
                if response.drag_started() || response.clicked() {
                    self.stage.point = Some(Picked::Warp(index));
                }
                if response.dragged()
                    && let Some(position) = response.interact_pointer_pos()
                {
                    *point = to_fraction(output, position);
                }
            }
            // Bézier: the handles of the point last touched, in opposite
            // pairs; dragging one end turns and stretches both.
            if warp.curve == WarpCurve::Bezier
                && let Some(Picked::Warp(index)) = self.stage.point
                && let Some(&point) = warp.points().get(index)
                && let Some(handles) = warp.handles_mut().get_mut(index)
            {
                let center = to_screen(output, point);
                for (axis, offset) in [(0, &mut handles.across), (1, &mut handles.down)] {
                    for (end, sign) in [(0, 1.0), (1, -1.0)] {
                        let tip = Point::new(point.x + sign * offset.x, point.y + sign * offset.y);
                        let tip_screen = to_screen(output, tip);
                        ui.painter()
                            .line_segment([center, tip_screen], Stroke::new(1.0, TANGENT));
                        let response = tangent_handle(
                            ui,
                            base.with(("tangent", index, axis, end)),
                            tip_screen,
                        );
                        if response.dragged()
                            && let Some(position) = response.interact_pointer_pos()
                        {
                            let at = to_fraction(output, position);
                            *offset = Point::new(sign * (at.x - point.x), sign * (at.y - point.y));
                        }
                    }
                }
            }
        }

        // Corners: drag to reshape.
        for corner in 0..4 {
            let center = to_screen(input, slice.input.corners()[corner]);
            let response = handle(ui, base.with(("input", corner)), center, SELECTED);
            if response.dragged()
                && let Some(position) = response.interact_pointer_pos()
            {
                slice.input = drag_corner(slice.input, corner, to_fraction(input, position));
            }
            if slice.warp.is_some() {
                continue;
            }
            let center = to_screen(output, slice.output.0[corner]);
            let response = handle(ui, base.with(("output", corner)), center, SELECTED);
            if response.drag_started() || response.clicked() {
                self.stage.point = Some(Picked::Corner(corner));
            }
            if response.dragged()
                && let Some(position) = response.interact_pointer_pos()
            {
                slice.output.0[corner] = to_fraction(output, position);
            }
        }

        // The point last touched: ringed, and moved by the arrow keys by
        // pixels of the screen.
        let point = match self.stage.point {
            Some(Picked::Corner(index)) if slice.warp.is_none() => slice.output.0.get_mut(index),
            Some(Picked::Warp(index)) => slice
                .warp
                .as_mut()
                .and_then(|warp| warp.points_mut().get_mut(index)),
            Some(Picked::Mask(index)) => slice
                .mask
                .as_mut()
                .and_then(|mask| mask.points.get_mut(index)),
            _ => None,
        };
        if let Some(point) = point {
            if let Some(delta) = arrow_nudge(ui) {
                point.x += delta.x / width as f32;
                point.y += delta.y / height as f32;
            }
            ui.painter().circle_stroke(
                to_screen(output, *point),
                HANDLE * 2.0,
                Stroke::new(2.0, Color32::WHITE),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_reshape_with_the_opposite_one_fixed() {
        let area = Area {
            x: 0.2,
            y: 0.2,
            width: 0.4,
            height: 0.4,
        };
        // Bottom right corner dragged further out.
        let grown = drag_corner(area, 2, Point::new(0.8, 0.9));
        assert!((grown.x - 0.2).abs() < 1e-6 && (grown.width - 0.6).abs() < 1e-6);
        assert!((grown.height - 0.7).abs() < 1e-6);
        // Top left corner dragged past the bottom right one: a thin area
        // stays.
        let thin = drag_corner(area, 0, Point::new(0.9, 0.9));
        assert!(thin.width >= MIN_SIZE * 0.99 && thin.height >= MIN_SIZE * 0.99);
        assert!((thin.x + thin.width - 0.6).abs() < 1e-6);
        // Outside the image: clamped.
        let clamped = drag_corner(area, 0, Point::new(-1.0, -1.0));
        assert_eq!((clamped.x, clamped.y), (0.0, 0.0));
        assert!((clamped.width - 0.6).abs() < 1e-6);
    }

    #[test]
    fn areas_move_inside_the_image() {
        let area = Area {
            x: 0.5,
            y: 0.5,
            width: 0.4,
            height: 0.4,
        };
        let moved = move_area(area, Point::new(0.3, -0.7));
        assert!((moved.x - 0.6).abs() < 1e-6);
        assert_eq!(moved.y, 0.0);
    }

    #[test]
    fn points_inside_quads() {
        let trapezoid = Quad([
            Point::new(0.25, 0.0),
            Point::new(0.75, 0.0),
            Point::new(1.0, 1.0),
            Point::new(0.0, 1.0),
        ]);
        assert!(quad_contains(&trapezoid, Point::new(0.5, 0.5)));
        assert!(!quad_contains(&trapezoid, Point::new(0.1, 0.1)));
        assert!(quad_contains(&Quad::FULL, Point::new(0.99, 0.01)));
    }

    #[test]
    fn arrows_nudge_by_one_pixel_or_ten_with_shift() {
        let ctx = egui::Context::default();
        let press = |key, shift| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                shift,
                ..Default::default()
            },
        };
        let mut nudges = Vec::new();
        for events in [
            vec![press(egui::Key::ArrowLeft, false)],
            vec![press(egui::Key::ArrowDown, true)],
            vec![],
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| nudges.push(arrow_nudge(ui)));
            output.textures_delta.clear();
        }
        assert_eq!(
            nudges,
            [Some(Vec2::new(-1.0, 0.0)), Some(Vec2::new(0.0, 10.0)), None]
        );
    }

    #[test]
    fn images_fit_inside_their_space() {
        let space = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 100.0));
        let fitted = fit(space, 2.0);
        assert_eq!(fitted.size(), Vec2::new(200.0, 100.0));
        assert_eq!(fitted.center(), space.center());
    }
}
