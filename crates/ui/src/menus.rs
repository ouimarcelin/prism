//! The menus that act on the drawing: Édition, Objet and Affichage. Their
//! commands are the keys of the work plane, sent from the menu: one
//! behaviour, whether it comes from a key or from a click.

use egui::{Key, Modifiers};

use crate::panel::{ControlPanel, FrameInfo};
use crate::theme;

/// A key with the command key held.
const fn cmd(shift: bool, alt: bool) -> Modifiers {
    Modifiers {
        alt,
        ctrl: false,
        shift,
        mac_cmd: false,
        command: true,
    }
}

/// Which commands make sense now, from the selection and the clipboard.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Context {
    pub(crate) selected: usize,
    pub(crate) has_group: bool,
    pub(crate) can_paste: bool,
}

impl ControlPanel {
    /// What the menus enable, from the work plane.
    fn menu_context(&self) -> Context {
        let editor = &self.workspace.editor;
        let scene = self.document.scenes().get(self.scene_index);
        Context {
            selected: editor.selection.len(),
            has_group: scene.is_some_and(|scene| {
                editor
                    .selection
                    .iter()
                    .any(|id| scene.find(*id).is_some_and(|i| !i.children().is_empty()))
            }),
            can_paste: !self.workspace.clipboard.is_empty(),
        }
    }

    /// One menu entry that sends `key` to the work plane.
    fn command_item(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        shortcut: &str,
        enabled: bool,
        key: Key,
        modifiers: Modifiers,
    ) {
        let button = egui::Button::new(label).shortcut_text(shortcut);
        if ui.add_enabled(enabled, button).clicked() {
            self.menu_keys.push((key, modifiers));
            ui.close();
        }
    }

    /// Undo, redo, clipboard and selection.
    pub(crate) fn edit_menu(&mut self, ui: &mut egui::Ui) {
        let now = self.menu_context();
        if ui
            .add_enabled(
                self.document.can_undo(),
                egui::Button::new("Annuler").shortcut_text("Cmd+Z"),
            )
            .clicked()
        {
            self.document.undo();
            ui.close();
        }
        if ui
            .add_enabled(
                self.document.can_redo(),
                egui::Button::new("Rétablir").shortcut_text("Cmd+Maj+Z"),
            )
            .clicked()
        {
            self.document.redo();
            ui.close();
        }
        ui.separator();
        let any = now.selected > 0;
        self.command_item(ui, "Couper", "Cmd+X", any, Key::X, cmd(false, false));
        self.command_item(ui, "Copier", "Cmd+C", any, Key::C, cmd(false, false));
        self.command_item(
            ui,
            "Coller",
            "Cmd+V",
            now.can_paste,
            Key::V,
            cmd(false, false),
        );
        self.command_item(
            ui,
            "Coller devant",
            "Cmd+F",
            now.can_paste,
            Key::F,
            cmd(false, false),
        );
        self.command_item(
            ui,
            "Coller derrière",
            "Cmd+B",
            now.can_paste,
            Key::B,
            cmd(false, false),
        );
        ui.separator();
        self.command_item(ui, "Supprimer", "Suppr", any, Key::Delete, Modifiers::NONE);
        self.command_item(
            ui,
            "Tout sélectionner",
            "Cmd+A",
            true,
            Key::A,
            cmd(false, false),
        );
    }

    /// Grouping, lock, visibility and order of the selection.
    pub(crate) fn object_menu(&mut self, ui: &mut egui::Ui) {
        let now = self.menu_context();
        let any = now.selected > 0;
        self.command_item(
            ui,
            "Grouper",
            "Cmd+G",
            now.selected > 1,
            Key::G,
            cmd(false, false),
        );
        self.command_item(
            ui,
            "Dégrouper",
            "Cmd+Maj+G",
            now.has_group,
            Key::G,
            cmd(true, false),
        );
        ui.separator();
        self.command_item(
            ui,
            "Verrouiller",
            "Cmd+2",
            any,
            Key::Num2,
            cmd(false, false),
        );
        self.command_item(
            ui,
            "Tout déverrouiller",
            "Alt+Cmd+2",
            true,
            Key::Num2,
            cmd(false, true),
        );
        self.command_item(ui, "Masquer", "Cmd+3", any, Key::Num3, cmd(false, false));
        self.command_item(
            ui,
            "Tout afficher",
            "Alt+Cmd+3",
            true,
            Key::Num3,
            cmd(false, true),
        );
        ui.separator();
        self.command_item(
            ui,
            "Mettre au premier plan",
            "Cmd+Maj+]",
            any,
            Key::CloseBracket,
            cmd(true, false),
        );
        self.command_item(
            ui,
            "Avancer",
            "Cmd+]",
            any,
            Key::CloseBracket,
            cmd(false, false),
        );
        self.command_item(
            ui,
            "Reculer",
            "Cmd+[",
            any,
            Key::OpenBracket,
            cmd(false, false),
        );
        self.command_item(
            ui,
            "Mettre à l'arrière-plan",
            "Cmd+Maj+[",
            any,
            Key::OpenBracket,
            cmd(true, false),
        );
    }

    /// Zoom of the work plane and the look of the interface.
    pub(crate) fn view_menu(&mut self, ui: &mut egui::Ui) {
        self.command_item(
            ui,
            "Zoom avant",
            "Cmd++",
            true,
            Key::Plus,
            cmd(false, false),
        );
        self.command_item(
            ui,
            "Zoom arrière",
            "Cmd+-",
            true,
            Key::Minus,
            cmd(false, false),
        );
        self.command_item(
            ui,
            "Ajuster à la fenêtre",
            "Cmd+0",
            true,
            Key::Num0,
            cmd(false, false),
        );
        self.command_item(
            ui,
            "Taille réelle",
            "Cmd+1",
            true,
            Key::Num1,
            cmd(false, false),
        );
        ui.separator();
        let mut light = self.preferences.light_theme;
        if theme::switch_row(ui, &mut light, "Mode clair")
            .on_hover_text(
                "Interface claire, pour le jour et la préparation ; le mode sombre convient mieux en salle",
            )
            .changed()
        {
            self.preferences.light_theme = light;
            self.save_preferences();
        }
    }

    /// The right of the menu bar: whether an output is open, and the name
    /// of the project with a dot while it holds changes not saved.
    pub(crate) fn menu_status(&self, ui: &mut egui::Ui, frame: &FrameInfo<'_>) {
        let palette = theme::palette(ui);
        let screens = frame.output_screens.len();
        let shared = self.preferences.ndi_output || self.preferences.syphon_output;
        let (color, text, tip) = if screens > 0 {
            (
                palette.success_text,
                "Sortie ouverte",
                format!(
                    "{screens} écran{} en plein écran",
                    if screens > 1 { "s" } else { "" }
                ),
            )
        } else if shared {
            (
                palette.success_text,
                "Sortie publiée",
                "L'image programme est publiée (NDI, Syphon ou Spout)".to_owned(),
            )
        } else {
            (
                palette.text_tertiary,
                "Sortie fermée",
                "Aucune sortie : menu Sortie, plein écran".to_owned(),
            )
        };
        ui.label(egui::RichText::new(text).small().color(color))
            .on_hover_text(tip);
        let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
        ui.painter().circle_filled(dot.center(), 3.5, color);
        ui.add_space(theme::SPACE_3);
        let dirty = self.document.is_dirty();
        let name = egui::RichText::new(self.document.display_name()).color(palette.text_secondary);
        ui.label(name);
        if dirty {
            ui.label(egui::RichText::new("●").small().color(palette.warning))
                .on_hover_text("Modifications non enregistrées");
        }
    }
}
