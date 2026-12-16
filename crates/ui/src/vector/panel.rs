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
            self.document.set_scenes(vec![Scene::new("Scène 1")]);
        }
        let last = self.document.scenes().len().saturating_sub(1);
        self.scene_index = self.scene_index.min(last);
    }

    /// Whether the window shows the vector editor in place of the grid.
    pub fn vector_mode(&self) -> bool {
        self.vector_mode
    }

    /// Shows the vector editor (`true`) or the clip grid.
    #[must_use]
    pub fn with_vector_mode(mut self, on: bool) -> Self {
        self.vector_mode = on;
        self
    }

    /// Switches between the vector editor and the clip grid.
    pub fn set_vector_mode(&mut self, on: bool) {
        self.vector_mode = on;
    }

    /// Tells the engine which scene to draw when that changed: the one being
    /// edited in vector mode, none in grid mode.
    pub(crate) fn follow_scene_shown(&mut self) {
        let wanted = self.vector_mode.then_some(self.scene_index);
        if self.shown_asked != Some(wanted) {
            self.shown_asked = Some(wanted);
            self.actions
                .push(Action::Engine(Command::ShowScene(wanted)));
        }
    }

    /// Draws the vector editor in the space left by the bars.
    pub(crate) fn vector_panes(&mut self, ui: &mut egui::Ui, frame: &FrameInfo<'_>) {
        self.ensure_scene();
        let style = ui.style().clone();
        let before = self.document.scenes().to_vec();
        let index = self.scene_index;

        egui::Panel::left("toolbox")
            .frame(theme::side_frame(&style))
            .resizable(false)
            .exact_size(48.0)
            .show(ui, |ui| super::workspace::toolbox(ui, &mut self.workspace));
        egui::Panel::right("appearance")
            .frame(theme::side_frame(&style))
            .default_size(300.0)
            .show(ui, |ui| {
                if let Some(scene) = self.document.scenes_mut().get_mut(index) {
                    super::layers::layers_panel(ui, &mut self.workspace, scene);
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("appearance-scroll")
                        .show(ui, |ui| {
                            super::workspace::appearance_panel(ui, &mut self.workspace, scene);
                            let ids: Vec<_> = self.workspace.editor.selection.clone();
                            if !ids.is_empty() {
                                ui.add_space(8.0);
                                super::states::states_strip(ui, scene, &ids);
                            }
                            ui.add_space(8.0);
                            ui.separator();
                            ui.label(egui::RichText::new("Effets de la scène").strong());
                            super::effects::effects_panel(ui, "scene-effects", &mut scene.effects);
                        });
                }
            });
        let mut recall = None;
        let mut index = index;
        let mut scenes_edited = false;
        let mut fresh = false;
        egui::Panel::bottom("scene-bar")
            .frame(theme::bar_frame(&style))
            .exact_size(36.0)
            .show(ui, |ui| {
                let picked = super::scenes::scenes_bar(ui, self.document.scenes_mut(), &mut index);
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
            // A scene moved in the list: the one shown goes with it.
            self.scene_index = index;
        }
        if let Some(at) = recall {
            if fresh {
                self.scene_index = usize::MAX;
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
            Self::vector_keys(ui.ctx(), &mut self.workspace, scene, canvas);
        }
        self.document
            .commit_scenes(&before, self.workspace.editor.gesture_open() || knobs);
    }

    /// A controller or a cue asks for the scene at `index`: it is shown
    /// when the window is in vector mode and the scene exists.
    pub(crate) fn recall_scene_by_control(&mut self, index: usize) {
        if self.vector_mode && index < self.document.scenes().len() {
            self.recall_scene(index);
        }
    }

    /// Shows and edits the scene at `index`, forgetting what was selected
    /// in the one before.
    pub(crate) fn recall_scene(&mut self, index: usize) {
        let last = self.document.scenes().len().saturating_sub(1);
        let index = index.min(last);
        if index != self.scene_index {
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
    ) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let events: Vec<(Key, Modifiers)> = ctx.input(|input| {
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
                .collect()
        });
        for (key, modifiers) in events {
            // Undo and redo, and the keys of the file menu, are handled by
            // the panel.
            if modifiers.command && matches!(key, Key::Z | Key::N | Key::O | Key::S | Key::Q) {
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
