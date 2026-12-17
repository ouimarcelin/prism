//! The control window: menus, the vector editor, the tempo and the status.

use std::path::PathBuf;
use std::time::Instant;

use egui::{Key, KeyboardShortcut, Modifiers};
use prism_clock::{BEATS_PER_BAR, TapTempo, beat_in_bar};
use prism_control::{ControlMessage, Controls, Outcome};
use prism_core::{BAND_COUNT, Band, Bpm, MAX_BPM, MIN_BPM, MissingMedia, Resolution};
use prism_engine::{Command, EngineStatus};

use crate::document::{Document, IMAGE_EXTENSIONS, VIDEO_EXTENSIONS};
use crate::learn::Learn;
use crate::preferences::Preferences;
use crate::shortcuts::Shortcut;
use crate::slider::Slider;
use crate::theme::{self, Emphasis};

/// A screen that can show the full-screen output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    /// Name given by the system.
    pub name: String,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Whether it is the main screen.
    pub primary: bool,
}

/// Something the application must do after a frame of the interface.
#[derive(Debug)]
pub enum Action {
    /// Opens a full-screen output on the screen of this index, or closes it
    /// if one is open there.
    ToggleScreen(usize),
    /// Opens the outputs if none is open, closes them otherwise.
    ToggleOutput,
    /// Closes every full-screen output.
    CloseOutput,
    /// Opens the stage editor window, or brings it forward.
    OpenStage,
    /// Sends a command to the engine.
    Engine(Command),
    /// Quits the application.
    Quit,
}

/// What the interface shows besides the document.
pub struct FrameInfo<'a> {
    /// Engine state after its last frame.
    pub status: &'a EngineStatus,
    /// Program image registered with the renderer, and its size.
    pub preview: Option<(egui::TextureId, Resolution)>,
    /// Screens available for the output.
    pub screens: &'a [Screen],
    /// Screens showing a full-screen output.
    pub output_screens: &'a [usize],
    /// Audio input in use.
    pub audio: AudioStatus,
    /// MIDI inputs.
    pub midi: MidiStatus,
}

/// MIDI inputs, for the interface.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MidiStatus {
    /// Inputs present on the computer.
    pub ports: Vec<String>,
    /// Inputs listened to.
    pub connected: Vec<String>,
    /// Inputs that could not be opened, with why.
    pub errors: Vec<String>,
    /// Port listened on for OSC, if listening.
    pub osc_port: Option<u16>,
    /// Why OSC cannot be listened to or sent.
    pub osc_errors: Vec<String>,
    /// Tempo of the MIDI clock received, while one is.
    pub clock_bpm: Option<f64>,
    /// Whether DMX is listened to, and why it cannot be.
    pub dmx_listening: bool,
    /// Why DMX cannot be listened to.
    pub dmx_error: Option<String>,
    /// Port the network API listens on, while it does.
    pub api_port: Option<u16>,
    /// Why the network API cannot listen.
    pub api_error: Option<String>,
}

/// State of the audio input, for the interface.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioStatus {
    /// Name of the input measured, if one is.
    pub device: Option<String>,
    /// Why the input asked for could not start.
    pub error: Option<String>,
    /// Levels of the bands, from 0 to 1, in the order of [`Band::ALL`].
    pub levels: [f32; BAND_COUNT],
    /// Output playing the sound of the clips, if one is.
    pub output: Option<String>,
    /// Why the sound of the clips cannot be played.
    pub output_error: Option<String>,
}

/// What waits for an answer about unsaved changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Pending {
    New,
    Open,
    OpenPath(PathBuf),
    Quit,
}

#[derive(Default)]
pub(crate) struct Dialogs {
    pub(crate) about: bool,
    pub(crate) shortcuts: bool,
    pub(crate) composition: bool,
    pub(crate) missing: Vec<MissingMedia>,
    pub(crate) message: Option<String>,
    pub(crate) unsaved: Option<Pending>,
    pub(crate) mappings: bool,
    pub(crate) timecode: bool,
}

/// While `response` is dragged: `value` as it was when the button went
/// down. The pointer's way since then is [`drag_offset`].
///
/// Kept per press, not taken again on later passes: egui may lay out a
/// frame twice, and the second pass would start from the value the first
/// one has already moved.
pub(crate) fn follow_drag(ui: &egui::Ui, response: &egui::Response, value: f32) -> Option<f32> {
    if !response.dragged() {
        ui.data_mut(|data| data.remove::<(egui::Pos2, f32)>(response.id));
        return None;
    }
    let origin = ui.input(|input| input.pointer.press_origin())?;
    let start = ui.data_mut(|data| {
        let kept = data.get_temp_mut_or(response.id, (origin, value));
        if kept.0 != origin {
            *kept = (origin, value);
        }
        kept.1
    });
    Some(start)
}

/// The pointer's way since its button went down.
pub(crate) fn drag_offset(ui: &egui::Ui) -> egui::Vec2 {
    ui.input(
        |input| match (input.pointer.press_origin(), input.pointer.interact_pos()) {
            (Some(origin), Some(pointer)) => pointer - origin,
            _ => egui::Vec2::ZERO,
        },
    )
}

/// State of the control window around the document being edited.
pub struct ControlPanel {
    pub(crate) document: Document,
    pub(crate) dialogs: Dialogs,
    pub(crate) actions: Vec<Action>,
    pub(crate) preferences: Preferences,
    preferences_path: Option<PathBuf>,
    tap: TapTempo,
    /// Input devices, read when the audio menu opens.
    audio_devices: Option<Vec<String>>,
    pub(crate) plugins: crate::plugins::PluginShelf,
    pub(crate) learn: Learn,
    controls: Controls,
    pub(crate) stage: crate::stage::StageEditor,
    /// The vector editor: tool, view and selection.
    pub(crate) workspace: crate::vector::workspace::Workspace,
    /// Scene being edited.
    pub(crate) scene_index: usize,
    /// Keys the menus send to the work plane, taken at its next frame.
    pub(crate) menu_keys: Vec<(Key, Modifiers)>,
    /// What the engine was last asked to show.
    pub(crate) shown_asked: Option<Option<usize>>,
    /// Scenes shown with the one being edited, stacked with it.
    pub(crate) also_on: Vec<usize>,
    /// The scenes the engine was last asked to show with it.
    pub(crate) also_asked: Option<Vec<usize>>,
    /// Starts of the MIDI clock already seen.
    clock_starts: u64,
    /// Timecode received at the last look, in seconds, while it runs.
    pub(crate) timecode_seconds: Option<f64>,
    /// Last timecode received, for its rate.
    pub(crate) timecode_seen: Option<prism_clock::Timecode>,
}

impl ControlPanel {
    /// Shows `document`; `missing` lists the media that was not found
    /// when it was opened.
    pub fn new(document: Document, missing: Vec<MissingMedia>) -> Self {
        Self {
            document,
            dialogs: Dialogs {
                missing,
                ..Dialogs::default()
            },
            actions: Vec::new(),
            preferences: Preferences::default(),
            preferences_path: None,
            tap: TapTempo::default(),
            audio_devices: None,
            plugins: crate::plugins::PluginShelf::default(),
            learn: Learn::default(),
            controls: Controls::default(),
            stage: crate::stage::StageEditor::default(),
            workspace: crate::vector::workspace::Workspace::new(),
            scene_index: 0,
            menu_keys: Vec::new(),
            shown_asked: Some(None),
            also_on: Vec::new(),
            also_asked: None,
            clock_starts: 0,
            timecode_seconds: None,
            timecode_seen: None,
        }
    }

    /// Uses `preferences`, saved to `path` whenever they change.
    pub fn with_preferences(mut self, preferences: Preferences, path: Option<PathBuf>) -> Self {
        self.preferences = preferences;
        self.plugins = crate::plugins::PluginShelf::new(
            path.as_ref()
                .and_then(|path| path.parent())
                .map(|folder| folder.join("Plugins")),
        );
        self.preferences_path = path;
        self
    }

    /// Turns the MIDI learn mode on or off.
    pub fn set_midi_learn(&mut self, on: bool) {
        self.learn.active = on;
        self.learn.selected = None;
    }

    /// Preferences in use.
    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    pub(crate) fn save_preferences(&mut self) {
        if let Some(path) = &self.preferences_path
            && let Err(error) = self.preferences.save(path)
        {
            self.dialogs.message = Some(format!(
                "Préférences non enregistrées : {}",
                crate::describe(&error)
            ));
        }
    }

    /// Remembers the screens showing the output, for next time.
    pub fn remember_output_screens(&mut self, names: &[String]) {
        if self.preferences.output_screens != names {
            self.preferences.output_screens = names.to_vec();
            self.save_preferences();
        }
    }

    pub(crate) fn remember_project(&mut self) {
        if let Some(path) = self.document.path().map(std::path::Path::to_path_buf) {
            self.preferences.add_recent(&path);
            self.save_preferences();
        }
    }

    /// The project being edited.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Window title.
    pub fn title(&self) -> String {
        let changed = if self.document.is_dirty() {
            " (modifié)"
        } else {
            ""
        };
        format!("Prism – {}{changed}", self.document.display_name())
    }

    /// Places files dropped on the window, as shapes of the scene shown.
    pub fn drop_files(&mut self, files: &[PathBuf]) {
        if self.import_media(files) == 0 {
            self.dialogs.message = Some(format!(
                "Aucun média reconnu. Formats acceptés : {}, {}, svg, ou un dossier d'images PNG.",
                VIDEO_EXTENSIONS.join(", "),
                IMAGE_EXTENSIONS.join(", ")
            ));
        }
    }

    /// Puts the media of `files` in the scene being edited, one shape each.
    /// Returns how many were recognised.
    pub(crate) fn import_media(&mut self, files: &[PathBuf]) -> usize {
        self.ensure_scene();
        let before = self.document.scenes().to_vec();
        let index = self.scene_index;
        let added = self
            .document
            .scenes_mut()
            .get_mut(index)
            .map_or(0, |scene| crate::vector::import::import_into(scene, files));
        self.document.commit_scenes(&before, false);
        added
    }

    /// Applies a shortcut typed in a window without interface, such as the
    /// output window.
    pub fn shortcut(&mut self, shortcut: Shortcut) {
        let before = self.document.composition().clone();
        match shortcut {
            Shortcut::RecallScene(index) => self.recall_scene_by_control(index),
            Shortcut::ToggleOutput => self.actions.push(Action::ToggleOutput),
            Shortcut::CloseOutput => self.actions.push(Action::CloseOutput),
            Shortcut::Quit => {
                if self.request_quit() {
                    self.actions.push(Action::Quit);
                }
            }
            Shortcut::TapTempo => self.tap_tempo(),
            Shortcut::Resync => self.resync(),
        }
        self.document.commit(&before);
    }

    /// One tap of the tap tempo. From the second tap of a series on, the
    /// tempo follows the taps; every tap puts a beat on itself.
    pub(crate) fn tap_tempo(&mut self) {
        let now = Instant::now();
        let bpm = self
            .tap
            .tap(now)
            .map_or(self.document.composition().tempo, Bpm::new);
        self.document.composition_mut().tempo = bpm;
        self.actions.push(Action::Engine(Command::Tap {
            at: now,
            bpm: bpm.get(),
        }));
    }

    /// Follows the MIDI clock, when the preferences ask for it: its tempo
    /// becomes the composition's (to a tenth of a beat per minute), and its
    /// start begins a bar.
    pub fn follow_clock(&mut self, reading: prism_control::ClockReading) -> Vec<Action> {
        let new_starts = reading.starts > self.clock_starts;
        self.clock_starts = reading.starts;
        if !self.preferences.midi_clock {
            return Vec::new();
        }
        let before = self.document.composition().clone();
        if let Some(bpm) = reading.bpm {
            let bpm = Bpm::new((bpm * 10.0).round() / 10.0);
            if bpm != self.document.composition().tempo {
                self.document.composition_mut().tempo = bpm;
            }
        }
        if new_starts {
            self.resync();
        }
        self.document.commit_live(&before);
        std::mem::take(&mut self.actions)
    }

    /// Starts a bar now.
    pub(crate) fn resync(&mut self) {
        self.actions
            .push(Action::Engine(Command::Resync { at: Instant::now() }));
    }

    /// Asks to quit. Returns `true` when the application may quit now;
    /// otherwise the interface asks about unsaved changes and sends
    /// [`Action::Quit`] once answered.
    pub fn request_quit(&mut self) -> bool {
        if self.document.is_dirty() {
            self.dialogs.unsaved = Some(Pending::Quit);
            false
        } else {
            true
        }
    }

    /// Actions requested outside a frame, by [`ControlPanel::shortcut`].
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    /// Applies messages of controllers: through the mappings, or, in learn
    /// mode with a control picked, to map the first control moved.
    pub fn control(&mut self, messages: impl IntoIterator<Item = ControlMessage>) -> Vec<Action> {
        let before = self.document.composition().clone();
        for message in messages {
            self.apply_control(message);
        }
        self.document.commit_live(&before);
        std::mem::take(&mut self.actions)
    }

    /// Applies one message; returns whether it was learned or mapped.
    fn apply_control(&mut self, message: ControlMessage) -> bool {
        // A released note or key does not learn; a fader or an OSC message
        // does, whatever its value.
        let moved = message.pressed
            || !matches!(
                message.source,
                prism_core::ControlSource::MidiNote { .. } | prism_core::ControlSource::Key { .. }
            );
        if self.learn.active
            && moved
            && let Some(target) = self.learn.selected.take()
        {
            prism_control::learn(self.document.composition_mut(), message.source, target);
            return true;
        }
        let mapped = self
            .document
            .composition()
            .mappings
            .iter()
            .any(|mapping| mapping.source == message.source);
        let outcomes = self
            .controls
            .apply(self.document.composition_mut(), &message);
        for outcome in outcomes {
            match outcome {
                Outcome::Changed => {}
                Outcome::Tap => self.tap_tempo(),
                Outcome::Resync => self.resync(),
                Outcome::ShowScene(index) => self.recall_scene_by_control(index),
            }
        }
        mapped
    }

    /// A key pressed over another window (the output): when it is learned
    /// or mapped, it acts and the actions to do are returned.
    pub fn press_key(&mut self, key: &str) -> Option<Vec<Action>> {
        let before = self.document.composition().clone();
        let acted = self.key(key, true);
        self.document.commit_live(&before);
        acted.then(|| std::mem::take(&mut self.actions))
    }

    /// A key went down or up: learned or mapped keys act; returns whether
    /// the key did.
    fn key(&mut self, key: &str, pressed: bool) -> bool {
        self.apply_control(ControlMessage {
            source: prism_core::ControlSource::Key {
                key: key.to_owned(),
            },
            value: f32::from(u8::from(pressed)),
            pressed,
        })
    }

    /// Draws one frame of the interface in `ui`, the whole window.
    pub fn ui(&mut self, ui: &mut egui::Ui, frame: &FrameInfo<'_>) -> Vec<Action> {
        let before = self.document.composition().clone();
        theme::set_light(ui.ctx(), self.preferences.light_theme);
        self.learn.refresh(&self.document.composition().mappings);
        self.keyboard(ui.ctx());

        let style = ui.style().clone();
        egui::Panel::top("menu")
            .frame(theme::bar_frame(&style))
            .show(ui, |ui| self.menu_bar(ui, frame));
        egui::Panel::bottom("transport")
            .frame(theme::bar_frame(&style))
            .resizable(false)
            .show(ui, |ui| self.transport(ui, frame.status, &frame.audio));
        self.vector_panes(ui, frame);
        self.follow_scene_shown();
        self.dialogs(ui.ctx());

        self.document.commit(&before);
        std::mem::take(&mut self.actions)
    }

    /// Cmd+Z undoes the last edit, Cmd+Shift+Z redoes it; text fields keep
    /// these keys for their own text.
    pub(crate) fn undo_keys(&mut self, ctx: &egui::Context) {
        let (undo, redo) = ctx.input_mut(|input| {
            let redo = input.consume_shortcut(&KeyboardShortcut::new(
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::Z,
            ));
            let undo = input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Z));
            (undo, redo)
        });
        if redo {
            self.document.redo();
        } else if undo {
            self.document.undo();
        }
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
        let command = |key| KeyboardShortcut::new(Modifiers::COMMAND, key);
        let command_shift = |key| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, key);
        let (new, open, save_as, save, quit) = ctx.input_mut(|input| {
            (
                input.consume_shortcut(&command(Key::N)),
                input.consume_shortcut(&command(Key::O)),
                input.consume_shortcut(&command_shift(Key::S)),
                input.consume_shortcut(&command(Key::S)),
                input.consume_shortcut(&command(Key::Q)),
            )
        });
        if quit {
            self.shortcut(Shortcut::Quit);
        }
        if new {
            self.new_project();
        }
        if open {
            self.open_project();
        }
        if save_as {
            self.save_project_as();
        } else if save {
            self.save_project();
        }

        if ctx.egui_wants_keyboard_input() {
            return;
        }
        self.vector_undo_keys(ctx);
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui, frame: &FrameInfo<'_>) {
        egui::MenuBar::new().ui(ui, |ui| {
            settings_menu("Fichier").ui(ui, |ui| {
                if ui
                    .add(egui::Button::new("Nouveau").shortcut_text("Cmd+N"))
                    .clicked()
                {
                    self.new_project();
                    ui.close();
                }
                if ui
                    .add(egui::Button::new("Ouvrir…").shortcut_text("Cmd+O"))
                    .clicked()
                {
                    self.open_project();
                    ui.close();
                }
                ui.menu_button("Projets récents", |ui| {
                    if self.preferences.recent_projects.is_empty() {
                        ui.label("Aucun");
                    }
                    for path in self.preferences.recent_projects.clone() {
                        let name = path.file_name().map_or_else(
                            || path.display().to_string(),
                            |name| name.to_string_lossy().into_owned(),
                        );
                        if ui
                            .button(name)
                            .on_hover_text(path.display().to_string())
                            .clicked()
                        {
                            self.open_recent(path);
                            ui.close();
                        }
                    }
                });
                ui.separator();
                if ui
                    .add(egui::Button::new("Enregistrer").shortcut_text("Cmd+S"))
                    .clicked()
                {
                    self.save_project();
                    ui.close();
                }
                if ui
                    .add(egui::Button::new("Enregistrer sous…").shortcut_text("Cmd+Maj+S"))
                    .clicked()
                {
                    self.save_project_as();
                    ui.close();
                }
                ui.separator();
                if ui.button("Importer des médias…").clicked() {
                    self.import_dialog();
                    ui.close();
                }
                if ui
                    .button("Importer un dessin vectoriel…")
                    .on_hover_text("Un fichier SVG : ses groupes et ses tracés deviennent des formes, au milieu de la scène")
                    .clicked()
                {
                    self.import_vector_dialog();
                    ui.close();
                }
                if ui.button("Importer une séquence d'images…").clicked() {
                    self.import_sequence_dialog();
                    ui.close();
                }
                ui.separator();
                if ui
                    .add(egui::Button::new("Quitter").shortcut_text("Cmd+Q"))
                    .clicked()
                {
                    self.shortcut(Shortcut::Quit);
                    ui.close();
                }
            });
            ui.menu_button("Édition", |ui| self.edit_menu(ui));
            ui.menu_button("Objet", |ui| self.object_menu(ui));
            ui.menu_button("Affichage", |ui| self.view_menu(ui));
            ui.menu_button("Scène", |ui| {
                if ui.button("Réglages…").clicked() {
                    self.dialogs.composition = true;
                    ui.close();
                }
                if ui
                    .button("Timecode…")
                    .on_hover_text("Repères qui rappellent des scènes au timecode MIDI reçu")
                    .clicked()
                {
                    self.dialogs.timecode = true;
                    ui.close();
                }
            });
            settings_menu("Sortie").ui(ui, |ui| {
                if frame.screens.is_empty() {
                    ui.label("Aucun écran détecté");
                }
                for (index, screen) in frame.screens.iter().enumerate() {
                    let label = format!(
                        "Plein écran sur {}. {} ({} × {}){}",
                        index + 1,
                        screen.name,
                        screen.width,
                        screen.height,
                        if screen.primary { ", principal" } else { "" }
                    );
                    let mut open = frame.output_screens.contains(&index);
                    if ui.checkbox(&mut open, label).clicked() {
                        self.actions.push(Action::ToggleScreen(index));
                    }
                }
                ui.separator();
                let label = if frame.output_screens.len() > 1 {
                    "Fermer les sorties"
                } else {
                    "Fermer la sortie"
                };
                if ui
                    .add_enabled(
                        !frame.output_screens.is_empty(),
                        egui::Button::new(label).shortcut_text("Échap"),
                    )
                    .clicked()
                {
                    self.actions.push(Action::CloseOutput);
                    ui.close();
                }
                ui.separator();
                if ui
                    .button("Sortie avancée…")
                    .on_hover_text("Écrans et découpes de la composition, dans une fenêtre à part")
                    .clicked()
                {
                    self.actions.push(Action::OpenStage);
                    ui.close();
                }
                if cfg!(any(target_os = "macos", target_os = "windows")) {
                    ui.separator();
                    let mut syphon = self.preferences.syphon_output;
                    let (label, hover) = if cfg!(target_os = "windows") {
                        ("Publier sur Spout", "L'image programme, sous le nom « Prism », pour les autres applications du PC")
                    } else {
                        ("Publier sur Syphon", "L'image programme, sous le nom « Prism », pour les autres applications du Mac")
                    };
                    if ui
                        .checkbox(&mut syphon, label)
                        .on_hover_text(hover)
                        .changed()
                    {
                        self.preferences.syphon_output = syphon;
                        self.save_preferences();
                    }
                }
                ui.separator();
                let status = prism_engine::ndi_status();
                let mut ndi = self.preferences.ndi_output && status.is_ok();
                let hover = match &status {
                    Ok(version) => format!(
                        "L'image programme, sous le nom « Prism », pour les machines du réseau\nBibliothèque : {version}\nNDI® est une marque déposée de Vizrt NDI AB."
                    ),
                    Err(reason) => format!("Indisponible : {reason}"),
                };
                if ui
                    .add_enabled(status.is_ok(), egui::Checkbox::new(&mut ndi, "Publier en NDI®"))
                    .on_hover_text(&hover)
                    .on_disabled_hover_text(&hover)
                    .changed()
                {
                    self.preferences.ndi_output = ndi;
                    self.save_preferences();
                }
            });
            settings_menu("Contrôle").ui(ui, |ui| self.control_menu(ui, &frame.midi));
            let (_, audio) = settings_menu("Audio").ui(ui, |ui| self.audio_menu(ui, &frame.audio));
            if audio.is_none() {
                // Read the devices again next time the menu opens.
                self.audio_devices = None;
            }
            ui.menu_button("Aide", |ui| {
                if ui.button("Raccourcis clavier").clicked() {
                    self.dialogs.shortcuts = true;
                    ui.close();
                }
                if ui.button("À propos de Prism").clicked() {
                    self.dialogs.about = true;
                    ui.close();
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.menu_status(ui, frame);
            });
        });
    }

    /// MIDI learn, mappings, MIDI inputs.
    fn control_menu(&mut self, ui: &mut egui::Ui, midi: &MidiStatus) {
        if ui
            .checkbox(&mut self.learn.active, "Apprentissage MIDI")
            .on_hover_text("Cliquer une commande, puis bouger un bouton ou un fader du contrôleur")
            .changed()
        {
            self.learn.selected = None;
        }
        if ui.button("Correspondances…").clicked() {
            self.dialogs.mappings = true;
            ui.close();
        }
        ui.separator();
        ui.label(egui::RichText::new("Entrées MIDI").semibold());
        if midi.ports.is_empty() {
            ui.label(egui::RichText::new("Aucune entrée MIDI").weak());
        }
        let mut preferences = self.preferences.clone();
        for port in &midi.ports {
            let mut on = !preferences.midi_disabled.contains(port);
            if ui.checkbox(&mut on, port).changed() {
                if on {
                    preferences.midi_disabled.retain(|name| name != port);
                } else {
                    preferences.midi_disabled.push(port.clone());
                }
            }
        }
        for error in &midi.errors {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.checkbox(&mut preferences.midi_clock, "Suivre l'horloge MIDI")
            .on_hover_text("Le tempo suit l'horloge MIDI (MIDI Clock) envoyée par un logiciel de musique ou de DJ ; son « Start » commence une mesure");
        if preferences.midi_clock {
            let text = match midi.clock_bpm {
                Some(bpm) => format!("Horloge : {bpm:.1} BPM"),
                None => "Aucune horloge reçue".to_owned(),
            };
            ui.label(egui::RichText::new(text).weak());
        }
        ui.checkbox(
            &mut preferences.midi_feedback,
            "Renvoyer l'état au contrôleur",
        )
        .on_hover_text("Allume les pads des clips qui jouent, place les faders motorisés");
        ui.separator();
        ui.label(egui::RichText::new("DMX (console lumière)").semibold());
        ui.horizontal(|ui| {
            ui.checkbox(&mut preferences.dmx_input, "Écouter")
                .on_hover_text("Chaque canal DMX reçu d'une console s'apprend comme un fader MIDI (Apprentissage MIDI, cliquer une commande, bouger le canal)");
            ui.selectable_value(
                &mut preferences.dmx_input_protocol,
                prism_core::DmxProtocol::ArtNet,
                "Art-Net",
            );
            ui.selectable_value(
                &mut preferences.dmx_input_protocol,
                prism_core::DmxProtocol::Sacn,
                "sACN",
            );
        });
        if let Some(error) = &midi.dmx_error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        } else if midi.dmx_listening {
            ui.label(egui::RichText::new("À l'écoute (sACN : univers 1 à 16)").weak());
        }
        ui.separator();
        ui.label(egui::RichText::new("OSC").semibold());
        ui.horizontal(|ui| {
            ui.checkbox(&mut preferences.osc_input, "Écouter sur le port");
            ui.add(egui::DragValue::new(&mut preferences.osc_port).range(1024..=65535));
        })
        .response
        .on_hover_text("Adresses /prism/… (voir l'aide) ou apprises comme une commande MIDI");
        ui.horizontal(|ui| {
            ui.checkbox(&mut preferences.osc_output, "Envoyer vers");
            ui.add(egui::TextEdit::singleline(&mut preferences.osc_target).desired_width(140.0))
                .on_hover_text("IP:port de la tablette ou du logiciel qui reçoit");
        });
        if let Some(port) = midi.osc_port {
            let addresses = local_addresses();
            ui.label(egui::RichText::new(format!("À l'écoute : {addresses} port {port}")).weak());
        }
        for error in &midi.osc_errors {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.separator();
        ui.label(egui::RichText::new("API réseau").semibold());
        ui.horizontal(|ui| {
            ui.checkbox(&mut preferences.api_enabled, "Activer sur le port");
            ui.add(egui::DragValue::new(&mut preferences.api_port).range(1024..=65535));
        })
        .response
        .on_hover_text("Télécommande depuis une tablette ou un autre ordinateur du réseau");
        if preferences.api_enabled && preferences.api_code.is_empty() {
            preferences.api_code = prism_control::access_code();
        }
        if preferences.api_enabled {
            ui.horizontal(|ui| {
                ui.label("Code d'accès :");
                ui.label(
                    egui::RichText::new(&preferences.api_code)
                        .monospace()
                        .strong(),
                );
                if ui
                    .small_button("Nouveau code")
                    .on_hover_text("Les appareils connectés devront entrer le nouveau code")
                    .clicked()
                {
                    preferences.api_code = prism_control::access_code();
                }
            });
        }
        if let Some(error) = &midi.api_error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        } else if let Some(port) = midi.api_port {
            let address = format!("http://{}:{port}", local_addresses());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Ouvrir sur la tablette :").weak());
                ui.hyperlink_to(&address, &address);
            });
        }
        if preferences != self.preferences {
            self.preferences = preferences;
            self.save_preferences();
        }
    }

    /// Audio input: on or off, device, sensitivity.
    fn audio_menu(&mut self, ui: &mut egui::Ui, status: &AudioStatus) {
        let devices = self
            .audio_devices
            .get_or_insert_with(prism_audio::input_devices)
            .clone();
        let mut preferences = self.preferences.clone();
        ui.checkbox(&mut preferences.clip_sound, "Son des clips")
            .on_hover_text("Jouer le son des vidéos sur la sortie audio du système");
        ui.add_enabled_ui(preferences.clip_sound, |ui| {
            ui.horizontal(|ui| {
                ui.label("Volume");
                ui.add(Slider::new(&mut preferences.clip_sound_volume, 0.0..=1.0).quarters());
            });
        });
        match (&status.output, &status.output_error) {
            (_, Some(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            (Some(device), None) if preferences.clip_sound => {
                ui.label(egui::RichText::new(format!("Sortie : {device}")).weak());
            }
            _ => {}
        }
        ui.separator();
        ui.checkbox(&mut preferences.audio_input, "Écouter une entrée audio")
            .on_hover_text(
                "Les réglages reliés à une bande (graves, médiums, aigus, niveau) suivent le son",
            );
        ui.add_enabled_ui(preferences.audio_input, |ui| {
            ui.separator();
            ui.radio_value(
                &mut preferences.audio_device,
                None,
                "Entrée par défaut du système",
            );
            for device in devices {
                ui.radio_value(&mut preferences.audio_device, Some(device.clone()), device);
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Sensibilité");
                ui.add(
                    Slider::new(
                        &mut preferences.audio_gain_db,
                        0.0..=prism_audio::MAX_GAIN_DB,
                    )
                    .suffix(" dB"),
                );
            });
        });
        match (&status.device, &status.error) {
            (_, Some(error)) => {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            (Some(device), None) => {
                ui.label(egui::RichText::new(format!("À l'écoute : {device}")).weak());
            }
            (None, None) => {}
        }
        if preferences != self.preferences {
            self.preferences = preferences;
            self.save_preferences();
        }
    }

    /// Tempo, tap tempo, resync and the beat of the bar.
    fn tempo(&mut self, ui: &mut egui::Ui, status: &EngineStatus) {
        let mut bpm = self.document.composition().tempo.get();
        let field = ui
            .add(
                egui::DragValue::new(&mut bpm)
                    .range(MIN_BPM..=MAX_BPM)
                    .speed(0.1)
                    .fixed_decimals(1)
                    .suffix(" BPM"),
            )
            .on_hover_text("Tempo de la composition");
        if field.changed() {
            self.document.composition_mut().tempo = Bpm::new(bpm);
        }
        // A tap counts when the button goes down, not when it comes up.
        let tap = ui
            .button("Tap")
            .on_hover_text("Tap tempo : frapper en rythme (touche T)");
        if !self.learn.active
            && tap.contains_pointer()
            && ui.input(|input| input.pointer.primary_pressed())
        {
            self.tap_tempo();
        }
        self.learn
            .cover(ui, tap.rect, prism_core::ControlTarget::Tap);
        let resync = ui
            .button("Resync")
            .on_hover_text("La mesure commence maintenant (touche R)");
        if resync.clicked() {
            self.resync();
        }
        self.learn
            .cover(ui, resync.rect, prism_core::ControlTarget::Resync);
        beat_lights(ui, status.beat);
    }

    /// Levels of the bands of the sound, while an input is measured.
    fn audio_meter(&self, ui: &mut egui::Ui, audio: &AudioStatus) {
        if audio.device.is_some() {
            audio_meter(ui, audio.levels);
        }
    }

    /// One row: tempo, tap, resync, the beat and the sound at the left,
    /// the health of the engine at the right.
    fn transport(&mut self, ui: &mut egui::Ui, status: &EngineStatus, audio: &AudioStatus) {
        ui.horizontal(|ui| {
            self.tempo(ui, status);
            self.audio_meter(ui, audio);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                engine_health(ui, status);
            });
        });
    }

    // File operations.

    fn new_project(&mut self) {
        if self.document.is_dirty() {
            self.dialogs.unsaved = Some(Pending::New);
            return;
        }
        self.replace_document(Document::default(), Vec::new());
    }

    fn open_project(&mut self) {
        if self.document.is_dirty() {
            self.dialogs.unsaved = Some(Pending::Open);
            return;
        }
        self.pick_and_open();
    }

    /// Asks for a project file and opens it, replacing the document.
    fn pick_and_open(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Projet Prism", &[prism_core::FILE_EXTENSION])
            .pick_file()
        else {
            return;
        };
        self.open_path(path);
    }

    /// Opens a project from the recent list, after asking about unsaved
    /// changes.
    fn open_recent(&mut self, path: PathBuf) {
        if self.document.is_dirty() {
            self.dialogs.unsaved = Some(Pending::OpenPath(path));
            return;
        }
        self.open_path(path);
    }

    fn open_path(&mut self, path: PathBuf) {
        match Document::open(&path) {
            Ok((document, missing)) => {
                self.replace_document(document, missing);
                self.remember_project();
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

    fn replace_document(&mut self, document: Document, missing: Vec<MissingMedia>) {
        // Keep the revision increasing, so the engine sees the new project.
        let revision = self.document.revision();
        self.document = document;
        self.document.bump_revision_past(revision);
        self.dialogs.missing = missing;
    }

    /// Saves; returns whether the document is saved afterwards.
    pub(crate) fn save_project(&mut self) -> bool {
        match self.document.save() {
            Ok(true) => {
                self.remember_project();
                true
            }
            Ok(false) => self.save_project_as(),
            Err(error) => {
                self.dialogs.message = Some(format!(
                    "Enregistrement impossible : {}",
                    crate::describe(&error)
                ));
                false
            }
        }
    }

    pub(crate) fn save_project_as(&mut self) -> bool {
        let name = format!(
            "{}.{}",
            self.document
                .path()
                .and_then(|path| path.file_stem())
                .map_or_else(|| "Sans titre".into(), |stem| stem.to_string_lossy()),
            prism_core::FILE_EXTENSION
        );
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Projet Prism", &[prism_core::FILE_EXTENSION])
            .set_file_name(name)
            .save_file()
        else {
            return false;
        };
        match self.document.save_as(&path) {
            Ok(()) => {
                self.remember_project();
                true
            }
            Err(error) => {
                self.dialogs.message = Some(format!(
                    "Enregistrement impossible : {}",
                    crate::describe(&error)
                ));
                false
            }
        }
    }

    pub(crate) fn import_dialog(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Vidéos et images", &media_extensions())
            .pick_files()
        {
            self.import_media(&files);
        }
    }

    pub(crate) fn import_vector_dialog(&mut self) {
        let Some(files) = rfd::FileDialog::new()
            .add_filter("Dessins vectoriels (SVG)", &["svg"])
            .pick_files()
        else {
            return;
        };
        if self.import_media(&files) == 0 {
            self.dialogs.message = Some(
                "Aucun dessin lisible dans ces fichiers : Prism lit les fichiers SVG.".to_owned(),
            );
        }
    }

    pub(crate) fn import_sequence_dialog(&mut self) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Dossier d'images PNG")
            .pick_folder()
        {
            self.import_media(&[folder]);
        }
    }

    pub(crate) fn relocate_dialog(&mut self, missing: &std::path::Path) {
        let sequence = self.document.is_sequence(missing);
        let path = if sequence {
            rfd::FileDialog::new()
                .set_title("Dossier d'images PNG")
                .pick_folder()
        } else {
            rfd::FileDialog::new()
                .add_filter("Vidéos et images", &media_extensions())
                .pick_file()
        };
        if let Some(path) = path {
            self.document.relink(missing, &path);
        }
    }

    /// Continues what waited for an answer about unsaved changes.
    pub(crate) fn resume(&mut self, pending: Pending) {
        match pending {
            Pending::New => self.replace_document(Document::default(), Vec::new()),
            Pending::Open => self.pick_and_open(),
            Pending::OpenPath(path) => self.open_path(path),
            Pending::Quit => self.actions.push(Action::Quit),
        }
    }
}

/// Extensions offered by the file dialogs.
fn media_extensions() -> Vec<&'static str> {
    VIDEO_EXTENSIONS
        .iter()
        .chain(&IMAGE_EXTENSIONS)
        .copied()
        .collect()
}

/// Explanation of the counters of the status line.
const STATUS_HELP: &str = "Saccades : images montrées plus d'une image et demie après la précédente. \
Sautées : le GPU était encore occupé par les images d'avant. \
En retard : l'image voulue n'était pas décodée à temps. \
Compté depuis le lancement.";

/// Frame rate, work per frame and the problems counted since the start.
fn status_line(status: &EngineStatus) -> String {
    let late = status.late_frames;
    format!(
        "{:.1} i/s · {:.1} ms par image · saccades : {} · sautées : {} · en retard : {late}",
        status.fps, status.frame_time_ms, status.hitches, status.gpu_skips
    )
}

/// What the engine reports, short: the rate and the time of a frame, then
/// one entry for each kind of problem that happened since the start.
fn health(status: &EngineStatus) -> (String, Vec<String>) {
    fn count(n: u64, one: &str, many: &str) -> Option<String> {
        match n {
            0 => None,
            1 => Some(format!("1 {one}")),
            n => Some(format!("{n} {many}")),
        }
    }
    let main = format!("{:.0} i/s · {:.1} ms", status.fps, status.frame_time_ms);
    let problems = [
        count(status.hitches, "saccade", "saccades"),
        count(status.gpu_skips, "image sautée", "images sautées"),
        count(status.late_frames, "image en retard", "images en retard"),
    ]
    .into_iter()
    .flatten()
    .collect();
    (main, problems)
}

/// The health of the engine, right-aligned: quiet while all is well, the
/// problems in red once there are some. The tooltip explains them.
fn engine_health(ui: &mut egui::Ui, status: &EngineStatus) {
    let palette = theme::palette(ui);
    let (main, problems) = health(status);
    let help = format!("{}\n\n{STATUS_HELP}", status_line(status));
    // Right to left: the last entry first.
    for problem in problems.iter().rev() {
        ui.label(
            egui::RichText::new(problem)
                .small()
                .color(palette.danger_text),
        )
        .on_hover_text(&help);
    }
    ui.label(
        egui::RichText::new(main)
            .small()
            .color(palette.text_secondary),
    )
    .on_hover_text(&help);
}

/// Addresses of this computer on the local network, to point a tablet at.
fn local_addresses() -> String {
    // The address used to reach outside, without sending anything.
    std::net::UdpSocket::bind(("0.0.0.0", 0))
        .and_then(|socket| {
            socket.connect(("192.0.2.1", 9))?;
            socket.local_addr()
        })
        .map_or_else(
            |_| "cet ordinateur".to_owned(),
            |address| address.ip().to_string(),
        )
}

/// One bar per band of the sound, from 0 to 1.
fn audio_meter(ui: &mut egui::Ui, levels: [f32; BAND_COUNT]) {
    let (width, gap, height) = (5.0, 2.0, 14.0);
    let size = egui::vec2((width + gap) * BAND_COUNT as f32, height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let visuals = ui.visuals();
    for (index, level) in levels.iter().enumerate() {
        let left = rect.left() + (width + gap) * index as f32;
        let bar = egui::Rect::from_min_max(
            egui::pos2(left, rect.top()),
            egui::pos2(left + width, rect.bottom()),
        );
        ui.painter()
            .rect_filled(bar, 1.0, visuals.widgets.inactive.bg_fill);
        let filled = egui::Rect::from_min_max(
            egui::pos2(left, rect.bottom() - height * level.clamp(0.0, 1.0)),
            bar.max,
        );
        ui.painter()
            .rect_filled(filled, 1.0, visuals.selection.bg_fill);
    }
    response.on_hover_text(
        Band::ALL
            .iter()
            .zip(levels)
            .map(|(band, level)| {
                format!(
                    "{} : {:.0} %",
                    crate::effects::band_label(*band),
                    level * 100.0
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
    );
}

/// One light per beat of the bar: the current beat is lit, the first beat
/// of the bar in the warning color.
fn beat_lights(ui: &mut egui::Ui, beat: f64) {
    let spacing = 10.0;
    let size = egui::vec2(spacing * BEATS_PER_BAR as f32, 12.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let current = beat_in_bar(beat);
    let visuals = ui.visuals();
    for index in 0..BEATS_PER_BAR {
        let center = egui::pos2(
            rect.left() + spacing * (index as f32 + 0.5),
            rect.center().y,
        );
        let color = match (index == current, index) {
            (true, 0) => visuals.warn_fg_color,
            (true, _) => visuals.strong_text_color(),
            (false, _) => visuals.widgets.inactive.bg_fill,
        };
        ui.painter().circle_filled(center, 3.5, color);
    }
    response.on_hover_text("Temps de la mesure");
}

/// A menu holding settings: clicking a checkbox, a switch or an option
/// inside leaves it open; its actions close it themselves.
fn settings_menu(title: &str) -> egui::containers::menu::MenuButton<'_> {
    egui::containers::menu::MenuButton::new(title).config(
        egui::containers::menu::MenuConfig::new()
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_core::{ControlSource, ControlTarget, Effect, EffectOwner};

    /// A panel whose composition has a blur, and the target of its radius.
    fn panel_with_blur() -> (ControlPanel, ControlTarget) {
        let mut composition = prism_core::Composition::default();
        composition.effects.push(Effect::new("blur"));
        let target = ControlTarget::EffectParam {
            owner: EffectOwner::Composition,
            index: 0,
            param: "radius".into(),
        };
        (
            ControlPanel::new(Document::new(composition), Vec::new()),
            target,
        )
    }

    fn radius(panel: &ControlPanel) -> f32 {
        panel.document.composition().effects[0]
            .param("radius")
            .unwrap()
    }

    #[test]
    fn console_channels_are_learned_like_faders() {
        let (mut panel, target) = panel_with_blur();
        let channel = |value: f32| ControlMessage {
            source: ControlSource::Dmx {
                universe: 0,
                channel: 12,
            },
            value,
            pressed: value >= 0.5,
        };
        panel.learn.active = true;
        panel.learn.selected = Some(target);
        // Even low, a console channel learns.
        panel.control([channel(0.1)]);
        assert_eq!(panel.document.composition().mappings.len(), 1);
        panel.learn.active = false;
        panel.control([channel(0.75)]);
        assert!((radius(&panel) - 48.0).abs() < 1e-3, "{}", radius(&panel));
    }

    #[test]
    fn learned_controls_drive_the_composition() {
        let (mut panel, target) = panel_with_blur();
        let fader = |value: f32| ControlMessage {
            source: ControlSource::MidiControl {
                channel: 0,
                number: 7,
            },
            value,
            pressed: value >= 0.5,
        };
        let pad = |pressed| ControlMessage {
            source: ControlSource::MidiNote {
                channel: 9,
                note: 36,
            },
            value: 1.0,
            pressed,
        };
        // Learn: the first control moved is mapped to the control picked.
        panel.learn.active = true;
        panel.learn.selected = Some(target);
        panel.control([fader(0.3)]);
        assert_eq!(panel.learn.selected, None);
        assert_eq!(panel.document.composition().mappings.len(), 1);
        panel.learn.selected = Some(ControlTarget::Tap);
        // A note off does not learn.
        panel.control([pad(false)]);
        assert_eq!(panel.document.composition().mappings.len(), 1);
        panel.control([pad(true)]);
        panel.learn.active = false;

        // Played: the fader moves the blur, the pad taps the tempo.
        let revision = panel.document.revision();
        panel.control([fader(0.25)]);
        assert!((radius(&panel) - 16.0).abs() < 1e-3, "{}", radius(&panel));
        assert!(panel.document.revision() > revision);
        let actions = panel.control([pad(true)]);
        assert!(matches!(
            actions.as_slice(),
            [Action::Engine(Command::Tap { .. })]
        ));
    }

    #[test]
    fn health_stays_quiet_until_something_goes_wrong() {
        let calm = EngineStatus {
            fps: 60.0,
            frame_time_ms: 3.46,
            ..EngineStatus::default()
        };
        assert_eq!(health(&calm), ("60 i/s · 3.5 ms".to_owned(), Vec::new()));
        let rough = EngineStatus {
            hitches: 1,
            gpu_skips: 2,
            late_frames: 0,
            ..calm
        };
        assert_eq!(
            health(&rough).1,
            ["1 saccade".to_owned(), "2 images sautées".to_owned()]
        );
    }

    #[test]
    fn status_line_counts_every_kind_of_problem() {
        let status = EngineStatus {
            fps: 59.94,
            frame_time_ms: 2.25,
            hitches: 3,
            gpu_skips: 2,
            late_frames: 5,
            ..EngineStatus::default()
        };
        assert_eq!(
            status_line(&status),
            "59.9 i/s · 2.2 ms par image · saccades : 3 · sautées : 2 · en retard : 5"
        );
    }
}
