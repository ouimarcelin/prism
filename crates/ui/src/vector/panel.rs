//! The window in vector mode: toolbox, canvas and panels around it.

use egui::{Key, Modifiers};
use prism_core::vector::Scene;
use prism_engine::Command;

use crate::panel::{Action, ControlPanel, FrameInfo};
use crate::theme;

use super::editor::Mods;

impl ControlPanel {
    /// Makes sure there is a scene to edit.
    pub(crate) fn ensure_scene(&mut self) {
        if self.document.scenes().is_empty() {
            self.document.set_first_scenes(vec![Scene::new("Scène 1")]);
        }
        let last = self.document.scenes().len().saturating_sub(1);
        self.scene_index = self.scene_index.min(last);
    }

    /// Tells the engine which scene to draw when that changed: the one being
    /// edited.
    pub(crate) fn follow_scene_shown(&mut self) {
        let wanted = Some(self.scene_index);
        if self.shown_asked != Some(wanted) {
            self.shown_asked = Some(wanted);
            self.actions
                .push(Action::Engine(Command::ShowScene(wanted)));
        }
        let mut also: Vec<usize> = self
            .also_on
            .iter()
            .copied()
            .filter(|&i| i != self.scene_index && i < self.document.scenes().len())
            .collect();
        also.sort_unstable();
        also.dedup();
        if self.also_asked.as_ref() != Some(&also) {
            self.also_asked = Some(also.clone());
            self.actions.push(Action::Engine(Command::ShowAlso(also)));
        }
    }

    /// Draws the vector editor in the space left by the bars.
    pub(crate) fn vector_panes(&mut self, ui: &mut egui::Ui, frame: &FrameInfo<'_>) {
        self.ensure_scene();
        let style = ui.style().clone();
        let before = self.document.scenes().to_vec();
        let index = self.scene_index;

        egui::Panel::left("toolbox")
            .frame(theme::side_frame(&style).inner_margin(egui::Margin::symmetric(6, 8)))
            .resizable(false)
            .exact_size(48.0)
            .show(ui, |ui| super::workspace::toolbox(ui, &mut self.workspace));
        egui::Panel::right("appearance")
            .frame(theme::side_frame(&style).inner_margin(egui::Margin::ZERO))
            .default_size(300.0)
            .size_range(260.0..=480.0)
            .show(ui, |ui| {
                let Some(scene) = self.document.scenes_mut().get_mut(index) else {
                    return;
                };
                egui::ScrollArea::vertical()
                    .id_salt("right-panel-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        let count = scene.all_ids().len();
                        let meta = if count == 0 {
                            String::new()
                        } else {
                            count.to_string()
                        };
                        super::section::section_with(ui, "layers", "Calques", &meta, true, |ui| {
                            super::layers::layers_panel(ui, &mut self.workspace, scene);
                        });
                        super::section::section(ui, "appearance", "Apparence", true, |ui| {
                            super::appearance::appearance_panel(ui, &mut self.workspace, scene);
                        });
                        let ids: Vec<_> = self.workspace.editor.selection.clone();
                        if !ids.is_empty() {
                            super::section::section(ui, "states", "États", true, |ui| {
                                super::states::states_strip(ui, scene, &ids);
                            });
                        }
                        let fx = scene.effects.len();
                        let meta = if fx == 0 {
                            String::new()
                        } else {
                            fx.to_string()
                        };
                        super::section::section_with(
                            ui,
                            "scene-fx",
                            "Effets de la scène",
                            &meta,
                            true,
                            |ui| {
                                super::effects::effects_panel(
                                    ui,
                                    "scene-effects",
                                    &mut scene.effects,
                                    &mut self.plugins,
                                );
                            },
                        );
                    });
            });
        let mut recall = None;
        let mut index = index;
        let mut scenes_edited = false;
        let mut fresh = false;
        egui::Panel::bottom("scene-bar")
            .frame(theme::bar_frame(&style))
            .exact_size(44.0)
            .show(ui, |ui| {
                let picked = super::scenes::scenes_bar(
                    ui,
                    self.document.scenes_mut(),
                    &mut index,
                    &self.also_on,
                );
                if let Some(at) = picked.toggle
                    && at != index
                {
                    // Shown with the scene being edited, or not any more.
                    if self.also_on.contains(&at) {
                        self.also_on.retain(|&i| i != at);
                    } else {
                        self.also_on.push(at);
                    }
                }
                recall = picked.recall;
                scenes_edited = picked.edited;
                fresh = picked.fresh;
                for (at, rect) in picked.buttons {
                    self.learn
                        .cover(ui, rect, prism_core::ControlTarget::Scene { index: at });
                }
            });
        if !ui.ctx().egui_wants_keyboard_input() {
            let count = self.document.scenes().len();
            let key = ui.ctx().input(|input| {
                input.events.iter().find_map(|event| match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if !modifiers.command && !modifiers.alt && !modifiers.shift => {
                        super::scenes::scene_of_key(*key, count)
                    }
                    _ => None,
                })
            });
            recall = key.or(recall);
        }
        if scenes_edited && recall.is_none() {
            // A scene moved in the list: the one shown goes with it, and
            // the places of the others changed.
            self.scene_index = index;
            self.also_on.clear();
        }
        if let Some(at) = recall {
            if fresh {
                self.scene_index = usize::MAX;
                self.also_on.clear();
            }
            self.recall_scene(at);
            index = self.scene_index;
        }
        let mut knobs = false;
        egui::Panel::bottom("scene-macros")
            .frame(theme::bar_frame(&style))
            .exact_size(72.0)
            .show(ui, |ui| {
                if let Some(scene) = self.document.scenes_mut().get_mut(index) {
                    knobs = super::macros::macros_bar(ui, scene);
                }
            });
        let mut canvas = egui::Rect::NOTHING;
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                if let Some(scene) = self.document.scenes_mut().get_mut(index) {
                    canvas =
                        super::workspace::canvas(ui, &mut self.workspace, scene, frame.preview);
                }
            });
        if let Some(scene) = self.document.scenes_mut().get_mut(index) {
            let from_menus = std::mem::take(&mut self.menu_keys);
            Self::vector_keys(ui.ctx(), &mut self.workspace, scene, canvas, from_menus);
        }
        self.document
            .commit_scenes(&before, self.workspace.editor.gesture_open() || knobs);
    }

    /// A controller or a cue asks for the scene at `index`: it is shown
    /// when it exists.
    pub(crate) fn recall_scene_by_control(&mut self, index: usize) {
        if index < self.document.scenes().len() {
            self.recall_scene(index);
        }
    }

    /// Shows and edits the scene at `index`, forgetting what was selected
    /// in the one before.
    pub(crate) fn recall_scene(&mut self, index: usize) {
        let last = self.document.scenes().len().saturating_sub(1);
        let index = index.min(last);
        if index != self.scene_index {
            // A scene of the stack becomes the one edited, the stack stays;
            // any other scene shown alone dissolves it.
            if self.also_on.contains(&index) {
                self.also_on.retain(|&i| i != index);
                self.also_on.push(self.scene_index);
            } else {
                self.also_on.clear();
            }
            self.scene_index = index;
            self.workspace.editor.selection.clear();
            self.workspace.editor.anchors.clear();
            self.workspace.editor.context = None;
        }
    }

    fn vector_keys(
        ctx: &egui::Context,
        workspace: &mut super::workspace::Workspace,
        scene: &mut Scene,
        canvas: egui::Rect,
        from_menus: Vec<(Key, Modifiers)>,
    ) {
        // A menu entry acts even while a text field has the keyboard.
        let typing = ctx.egui_wants_keyboard_input();
        let from_menu = from_menus.clone();
        let mut events: Vec<(Key, Modifiers)> = from_menus;
        if typing && events.is_empty() {
            return;
        }
        if !typing {
            events.extend(ctx.input(|input| {
                input
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        egui::Event::Key {
                            key,
                            pressed: true,
                            modifiers,
                            ..
                        } => Some((*key, *modifiers)),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            }));
        }
        // The system clipboard: the keys Copy, Cut and Paste reach the
        // window as events of their own, not as keys.
        let mut clips = Vec::new();
        if !typing {
            ctx.input(|input| {
                for event in &input.events {
                    match event {
                        egui::Event::Copy => clips.push(Clip::Copy),
                        egui::Event::Cut => clips.push(Clip::Cut),
                        egui::Event::Paste(text) => clips.push(Clip::Paste(text.clone())),
                        _ => {}
                    }
                }
            });
        }
        let command = Mods {
            shift: false,
            alt: false,
            command: true,
        };
        for clip in clips {
            match clip {
                Clip::Copy => {
                    workspace.key(scene, Key::C, command, canvas);
                }
                Clip::Cut => {
                    workspace.key(scene, Key::X, command, canvas);
                }
                Clip::Paste(text) => {
                    workspace.paste_text(scene, &text);
                }
            }
        }
        for (key, modifiers) in events {
            // Undo and redo, and the keys of the file menu, are handled by
            // the panel.
            if modifiers.command && matches!(key, Key::Z | Key::N | Key::O | Key::S | Key::Q) {
                continue;
            }
            // Edit > Paste: the clipboard of the system may hold a drawing.
            if from_menu.contains(&(key, modifiers))
                && modifiers.command
                && !modifiers.shift
                && key == Key::V
            {
                let text = system_clipboard().unwrap_or_default();
                workspace.paste_text(scene, &text);
                continue;
            }
            workspace.key(
                scene,
                key,
                Mods {
                    shift: modifiers.shift,
                    alt: modifiers.alt,
                    command: modifiers.command,
                },
                canvas,
            );
        }
        workspace.publish_copy(ctx, scene);
    }

    /// Undo and redo of the scene edits, from the keyboard.
    pub(crate) fn vector_undo_keys(&mut self, ctx: &egui::Context) {
        let (undo, redo) = ctx.input_mut(|input| {
            let redo = input.consume_shortcut(&egui::KeyboardShortcut::new(
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::Z,
            ));
            let undo =
                input.consume_shortcut(&egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::Z));
            (undo, redo)
        });
        if redo {
            self.document.redo_scenes();
        } else if undo {
            self.document.undo_scenes();
        }
    }
}

/// What the keyboard gave to the clipboard, in the order it came.
enum Clip {
    Copy,
    Cut,
    Paste(String),
}

/// The text on the clipboard of the system, when there is some.
fn system_clipboard() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}
