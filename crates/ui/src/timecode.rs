//! Timecode: cues launched when the MIDI timecode received passes their
//! time, and the window listing them.

use egui::RichText;
use prism_clock::{Timecode, TimecodeRate};
use prism_core::{Cue, CueTarget, TimecodeSource};

use crate::panel::{Action, ControlPanel};

impl ControlPanel {
    /// Follows the timecode received (`None` while none runs): the cues it
    /// passes show their scenes.
    pub fn follow_timecode(&mut self, timecode: Option<Timecode>) -> Vec<Action> {
        let previous = self.timecode_seconds;
        self.timecode_seconds = timecode.map(|timecode| timecode.seconds());
        if let Some(timecode) = timecode {
            self.timecode_seen = Some(timecode);
        }
        let (Some(from), Some(to)) = (previous, self.timecode_seconds) else {
            return std::mem::take(&mut self.actions);
        };
        let timeline = &self.document.composition().timeline;
        if !timeline.enabled {
            return std::mem::take(&mut self.actions);
        }
        let passed = timeline.passed(from, to);
        if passed.is_empty() {
            return std::mem::take(&mut self.actions);
        }
        for cue in passed {
            let CueTarget::Scene { index } = cue.target;
            self.recall_scene_by_control(index);
        }
        std::mem::take(&mut self.actions)
    }

    /// Rate of the timecode received last, or 25 frames per second.
    pub(crate) fn timecode_rate(&self) -> TimecodeRate {
        self.timecode_seen
            .map_or(TimecodeRate::Fps25, |timecode| timecode.rate)
    }

    /// The cues, with the timecode received.
    pub(crate) fn timecode_window(&mut self, ctx: &egui::Context) {
        let mut open = self.dialogs.timecode;
        let rate = self.timecode_rate();
        let now = self.timecode_seconds;
        let scene_names: Vec<String> = self
            .document
            .scenes()
            .iter()
            .map(|scene| scene.name.clone())
            .collect();
        egui::Window::new("Timecode")
            .open(&mut open)
            .resizable(true)
            .default_width(420.0)
            .show(ctx, |ui| {
                let timeline = &mut self.document.composition_mut().timeline;
                ui.checkbox(&mut timeline.enabled, "Suivre le timecode")
                    .on_hover_text("Les repères se déclenchent quand le timecode reçu passe leur heure ; un saut ne déclenche rien");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut timeline.source, TimecodeSource::Midi, "MIDI (MTC)")
                        .on_hover_text("Le timecode des entrées MIDI écoutées (menu Contrôle)");
                    ui.radio_value(&mut timeline.source, TimecodeSource::Audio, "Audio (LTC)")
                        .on_hover_text("Le timecode audio sur le premier canal de l'entrée audio (menu Audio, « Écouter une entrée » coché)");
                });
                let reading = match now {
                    Some(seconds) => RichText::new(Timecode::from_seconds(seconds, rate).to_string())
                        .monospace()
                        .size(20.0),
                    None => RichText::new("Aucun timecode reçu").weak(),
                };
                ui.label(reading);
                ui.separator();
                let mut removed = None;
                let mut order: Vec<usize> = (0..timeline.cues.len()).collect();
                order.sort_by(|a, b| timeline.cues[*a].at.total_cmp(&timeline.cues[*b].at));
                egui::Grid::new("cues").num_columns(3).show(ui, |ui| {
                    for index in order {
                        let cue = &mut timeline.cues[index];
                        let id = ui.id().with(("cue", index));
                        let mut text = ui
                            .data_mut(|data| data.get_temp::<String>(id))
                            .unwrap_or_else(|| Timecode::from_seconds(cue.at, rate).to_string());
                        let response =
                            ui.add(egui::TextEdit::singleline(&mut text).desired_width(110.0).font(egui::TextStyle::Monospace));
                        if response.changed() {
                            if let Some(timecode) = Timecode::parse(&text, rate) {
                                cue.at = timecode.seconds();
                            }
                            ui.data_mut(|data| data.insert_temp(id, text));
                        } else if !response.has_focus() {
                            ui.data_mut(|data| data.remove::<String>(id));
                        }
                        let CueTarget::Scene { index: shown } = cue.target;
                        let label = scene_names.get(shown).map_or_else(
                            || format!("Scène {} (absente)", shown + 1),
                            |name| format!("Scène {} : {name}", shown + 1),
                        );
                        egui::ComboBox::from_id_salt(("cue target", index))
                            .selected_text(label)
                            .show_ui(ui, |ui| {
                                for (at, name) in scene_names.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut cue.target,
                                        CueTarget::Scene { index: at },
                                        format!("Scène {} : {name}", at + 1),
                                    );
                                }
                            });
                        if ui.small_button("×").on_hover_text("Retirer").clicked() {
                            removed = Some(index);
                        }
                        ui.end_row();
                    }
                });
                if let Some(index) = removed {
                    timeline.cues.remove(index);
                }
                if ui
                    .button("+ Repère")
                    .on_hover_text("Au timecode reçu, ou à 00:00:00:00 ; rappelle la première scène, à changer")
                    .clicked()
                {
                    let target = CueTarget::Scene { index: 0 };
                    timeline.cues.push(Cue {
                        at: now.unwrap_or(0.0),
                        target,
                    });
                }
                ui.label(
                    RichText::new(format!(
                        "Heures en hh:mm:ss:ff à {} images/s.",
                        match rate {
                            TimecodeRate::Fps24 => "24",
                            TimecodeRate::Fps25 => "25",
                            TimecodeRate::Fps2997Drop => "29,97",
                            TimecodeRate::Fps30 => "30",
                        }
                    ))
                    .weak(),
                );
            });
        self.dialogs.timecode = open;
    }
}
