//! Windows and confirmations over the control window.

use egui::RichText;

use crate::panel::ControlPanel;
use crate::shortcuts::SHORTCUT_GROUPS;
use crate::theme::Emphasis;

impl ControlPanel {
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        self.about(ctx);
        self.shortcut_help(ctx);
        self.composition_settings(ctx);
        self.missing_media(ctx);
        self.unsaved_changes(ctx);
        self.message(ctx);
        self.mappings_window(ctx);
        self.timecode_window(ctx);
    }

    /// Every mapping of the composition, to read and remove; controls
    /// without a widget to click are learned from here.
    fn mappings_window(&mut self, ctx: &egui::Context) {
        use crate::scene_settings::choice;
        use crate::vector::icons::{Glyph, bare_icon_button};
        let mut open = self.dialogs.mappings;
        let mut remove = None;
        let mut clear = false;
        egui::Window::new("Correspondances MIDI")
            .open(&mut open)
            .collapsible(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                let palette = crate::theme::palette(ui);
                let composition = self.document.composition();
                ui.horizontal(|ui| {
                    let count = composition.mappings.len();
                    ui.label(
                        RichText::new(match count {
                            0 => "Aucune correspondance".to_owned(),
                            1 => "1 correspondance".to_owned(),
                            n => format!("{n} correspondances"),
                        })
                        .semibold(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(count > 0, egui::Button::new("Tout retirer"))
                            .clicked()
                        {
                            clear = true;
                        }
                    });
                });
                ui.add_space(4.0);
                if composition.mappings.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Activez Contrôle > Apprentissage MIDI, cliquez une commande, puis bougez le bouton ou le fader du contrôleur.",
                            )
                            .color(palette.text_tertiary),
                        )
                        .wrap(),
                    );
                }
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for (index, mapping) in composition.mappings.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = crate::theme::SPACE_2;
                            let width = ui.available_width()
                                - crate::theme::CONTROL_HEIGHT
                                - crate::theme::SPACE_2;
                            egui::Frame::new()
                                .fill(palette.bg_secondary)
                                .corner_radius(crate::theme::RADIUS)
                                .inner_margin(egui::Margin::symmetric(8, 0))
                                .show(ui, |ui| {
                                    ui.set_width(width.max(120.0) - 16.0);
                                    ui.set_height(crate::theme::CONTROL_HEIGHT);
                                    ui.horizontal_centered(|ui| {
                                        ui.label(
                                            RichText::new(prism_control::describe_source(
                                                &mapping.source,
                                            ))
                                            .monospace()
                                            .color(palette.text_secondary),
                                        );
                                        ui.label(RichText::new("→").color(palette.text_tertiary));
                                        ui.add(
                                            egui::Label::new(crate::labels::target(
                                                composition,
                                                &mapping.target,
                                            ))
                                            .truncate(),
                                        );
                                    });
                                });
                            if bare_icon_button(ui, Glyph::Minus, "Retirer la correspondance", true)
                                .clicked()
                            {
                                remove = Some(index);
                            }
                        });
                    }
                });
                ui.add_space(crate::theme::SPACE_2);
                ui.separator();
                ui.label(RichText::new("Apprendre").semibold());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    for target in [
                        prism_core::ControlTarget::Tap,
                        prism_core::ControlTarget::Resync,
                    ] {
                        let waiting = self.learn.active && self.learn.selected == Some(target.clone());
                        let label = crate::labels::target(composition, &target);
                        if choice(ui, &label, waiting).clicked() {
                            self.learn.active = true;
                            self.learn.selected = Some(target);
                        }
                    }
                });
                if self.learn.active {
                    let text = match &self.learn.selected {
                        Some(target) => format!(
                            "En attente d'une commande MIDI pour : {}",
                            crate::labels::target(self.document.composition(), target)
                        ),
                        None => "Apprentissage actif : cliquez une commande de la fenêtre.".to_owned(),
                    };
                    ui.label(RichText::new(text).color(palette.brand_text));
                }
            });
        if clear {
            self.document.composition_mut().mappings.clear();
        } else if let Some(index) = remove {
            self.document.composition_mut().mappings.remove(index);
        }
        self.dialogs.mappings = open;
    }

    fn about(&mut self, ctx: &egui::Context) {
        egui::Window::new("À propos de Prism")
            .open(&mut self.dialogs.about)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let palette = crate::theme::palette(ui);
                ui.set_width(320.0);
                ui.label(
                    RichText::new("Prism")
                        .size(22.0)
                        .family(crate::theme::semibold()),
                );
                ui.label(
                    RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION")))
                        .color(palette.text_tertiary),
                );
                ui.add_space(8.0);
                ui.label("Logiciel libre de VJing et de projection mapping.");
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Licence MIT ou Apache 2.0, au choix.")
                        .color(palette.text_secondary),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new("Projet indépendant, non affilié à Resolume. Développé en « clean room », à partir de descriptions de comportement uniquement.") // clean-room-allow
                            .color(palette.text_tertiary),
                    )
                    .wrap(),
                );
            });
    }

    fn shortcut_help(&mut self, ctx: &egui::Context) {
        let palette_filter =
            ctx.data_mut(|d| d.get_temp::<String>(egui::Id::new("shortcut filter")));
        let mut filter = palette_filter.unwrap_or_default();
        egui::Window::new("Raccourcis clavier")
            .open(&mut self.dialogs.shortcuts)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let palette = crate::theme::palette(ui);
                ui.set_width(460.0);
                ui.add_sized(
                    [ui.available_width(), crate::theme::CONTROL_HEIGHT],
                    egui::TextEdit::singleline(&mut filter).hint_text("Chercher un raccourci"),
                );
                let needle = filter.trim().to_lowercase();
                egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                    let mut shown = 0;
                    for (title, rows) in SHORTCUT_GROUPS {
                        let rows: Vec<_> = rows
                            .iter()
                            .filter(|(key, action)| {
                                needle.is_empty()
                                    || key.to_lowercase().contains(&needle)
                                    || action.to_lowercase().contains(&needle)
                            })
                            .collect();
                        if rows.is_empty() {
                            continue;
                        }
                        shown += rows.len();
                        ui.add_space(crate::theme::SPACE_2);
                        ui.label(RichText::new(*title).semibold());
                        for (key, action) in rows {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                let (width, _) = (150.0, 0);
                                let start = ui.cursor().left();
                                for (index, part) in key.split(" + ").enumerate() {
                                    if index > 0 {
                                        ui.label(RichText::new("+").color(palette.text_tertiary));
                                    }
                                    egui::Frame::new()
                                        .fill(palette.bg_secondary)
                                        .stroke(egui::Stroke::new(1.0, palette.border))
                                        .corner_radius(4.0)
                                        .inner_margin(egui::Margin::symmetric(5, 1))
                                        .show(ui, |ui| {
                                            ui.label(RichText::new(part).monospace());
                                        });
                                }
                                let used = ui.cursor().left() - start;
                                ui.add_space((width - used).max(8.0));
                                ui.add(egui::Label::new(*action).wrap());
                            });
                        }
                    }
                    if shown == 0 {
                        ui.label(RichText::new("Aucun raccourci ne correspond.").color(palette.text_tertiary));
                    }
                });
                ui.add_space(crate::theme::SPACE_2);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Toute touche sans Cmd peut aussi s'apprendre (Contrôle > Apprentissage MIDI).",
                        )
                        .color(palette.text_tertiary),
                    )
                    .wrap(),
                );
            });
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("shortcut filter"), filter));
    }

    fn composition_settings(&mut self, ctx: &egui::Context) {
        if !self.dialogs.composition {
            return;
        }
        let mut open = self.dialogs.composition;
        let index = self.scene_index;
        let before = self.document.scenes().to_vec();
        egui::Window::new("Réglages de la scène")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(400.0)
            .show(ctx, |ui| {
                ui.set_width(380.0);
                crate::scene_settings::scene_settings(ui, self.document.scenes_mut(), index);
            });
        if self.document.scenes() != before {
            self.document.commit_scenes(&before, false);
        }
        self.dialogs.composition = open;
    }

    fn missing_media(&mut self, ctx: &egui::Context) {
        if self.dialogs.missing.is_empty() {
            return;
        }
        let mut open = true;
        let mut search = false;
        let mut relocate = None;
        egui::Window::new("Médias manquants")
            .open(&mut open)
            .collapsible(false)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(format!(
                    "{} média(s) pointent vers des fichiers introuvables.",
                    self.dialogs.missing.len()
                ));
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for media in &self.dialogs.missing {
                            let place = self
                                .document
                                .scenes()
                                .get(media.scene)
                                .map_or_else(|| "?".to_owned(), |scene| scene.name.clone());
                            ui.horizontal(|ui| {
                                if ui.button("Localiser…").clicked() {
                                    relocate = Some(media.path.clone());
                                }
                                ui.label(RichText::new(place).semibold());
                                ui.label(
                                    RichText::new(media.path.display().to_string())
                                        .small()
                                        .monospace(),
                                );
                            });
                        }
                    });
                ui.add_space(6.0);
                search = ui
                    .button("Chercher dans un dossier…")
                    .on_hover_text(
                        "Retrouve les fichiers par leur nom dans un dossier et ses sous-dossiers",
                    )
                    .clicked();
            });
        if let Some(path) = relocate {
            self.relocate_dialog(&path);
            self.dialogs.missing = self.document.missing_media();
        }
        if search && let Some(folder) = rfd::FileDialog::new().pick_folder() {
            let found = self.document.relink_missing(&folder);
            self.dialogs.missing = self.document.missing_media();
            self.dialogs.message = Some(format!(
                "{found} fichier(s) retrouvé(s), {} toujours introuvable(s).",
                self.dialogs.missing.len()
            ));
        }
        if !open {
            self.dialogs.missing.clear();
        }
    }

    fn unsaved_changes(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.dialogs.unsaved.clone() else {
            return;
        };
        let mut choice = None;
        let response = egui::Modal::new(egui::Id::new("unsaved changes")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(
                RichText::new("Modifications non enregistrées")
                    .heading()
                    .semibold(),
            );
            ui.label(format!(
                "Enregistrer les modifications de « {} » ?",
                self.document.display_name()
            ));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Enregistrer").clicked() {
                    choice = Some(true);
                }
                if ui.button("Ne pas enregistrer").clicked() {
                    choice = Some(false);
                }
                if ui.button("Annuler").clicked() {
                    self.dialogs.unsaved = None;
                }
            });
        });
        if response.should_close() && choice.is_none() {
            self.dialogs.unsaved = None;
        }
        if let Some(save) = choice {
            self.dialogs.unsaved = None;
            if !save || self.save_project() {
                self.resume(pending);
            }
        }
    }

    fn message(&mut self, ctx: &egui::Context) {
        let Some(message) = self.dialogs.message.clone() else {
            return;
        };
        let response = egui::Modal::new(egui::Id::new("message")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(message);
            ui.add_space(8.0);
            ui.button("OK").clicked()
        });
        if response.inner || response.should_close() {
            self.dialogs.message = None;
        }
    }
}
