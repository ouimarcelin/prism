//! Command line and initial composition.

use std::path::PathBuf;

use prism_core::vector::Scene;
use prism_core::{FILE_EXTENSION, MissingMedia};
use prism_ui::Document;

/// Usage text, shown by `--help`.
pub const USAGE: &str = "\
Prism – VJing et projection mapping

Utilisation :
  prism [FICHIER.prism]
  prism [--sortie N] VIDEO.mov [VIDEO.mov ...]

Options :
  --sortie N   ouvre tout de suite la sortie plein écran sur l'écran N
  --help       affiche cette aide

Chaque média (vidéo HAP, image PNG ou JPEG, dossier d'images PNG joué en
séquence) devient une scène dont il remplit le dessin.

Raccourcis : voir le menu Aide de la fenêtre de contrôle.";

/// What the command line asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Project file to open.
    pub project: Option<PathBuf>,
    /// Media files, one scene each.
    pub files: Vec<PathBuf>,
    /// Screen, numbered from 1, on which to open the output at start.
    pub output_screen: Option<usize>,
    /// Whether to print the usage and stop.
    pub help: bool,
}

impl Options {
    /// Reads the command line arguments (without the program name).
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--help" | "-h" => options.help = true,
                "--sortie" | "--output" => {
                    let value = args
                        .next()
                        .ok_or_else(|| format!("{arg} attend un numéro d'écran"))?;
                    let screen = value
                        .parse::<usize>()
                        .ok()
                        .filter(|screen| *screen >= 1)
                        .ok_or_else(|| format!("numéro d'écran invalide : {value}"))?;
                    options.output_screen = Some(screen);
                }
                flag if flag.starts_with("--") => return Err(format!("option inconnue : {flag}")),
                path => {
                    let path = PathBuf::from(path);
                    if path.extension().is_some_and(|ext| ext == FILE_EXTENSION) {
                        if options.project.replace(path).is_some() {
                            return Err("un seul projet à la fois".into());
                        }
                    } else {
                        options.files.push(path);
                    }
                }
            }
        }
        if options.project.is_some() && !options.files.is_empty() {
            return Err("ouvrez un projet ou des vidéos, pas les deux".into());
        }
        Ok(options)
    }

    /// The project to start with, and the clips whose media is missing.
    pub fn document(&self) -> Result<(Document, Vec<MissingMedia>), String> {
        if let Some(path) = &self.project {
            return Document::open(path)
                .map_err(|error| format!("impossible d'ouvrir {} : {error}", path.display()));
        }

        // Videos and image folders given on the command line: a scene each,
        // with the media filling the drawing.
        let mut document = Document::default();
        let mut scenes = Vec::new();
        for file in &self.files {
            let path = absolute(file);
            let mut scene = Scene::new(path.file_stem().map_or_else(
                || "Média".to_owned(),
                |name| name.to_string_lossy().into_owned(),
            ));
            if prism_ui::import_media_into(&mut scene, std::slice::from_ref(&path)) == 0 {
                return Err(format!("média non reconnu : {}", path.display()));
            }
            scenes.push(scene);
        }
        if !scenes.is_empty() {
            document.set_first_scenes(scenes);
        }
        Ok((document, Vec::new()))
    }
}

fn absolute(path: &std::path::Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        Options::parse(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn files_and_output_screen() {
        let options = parse(&["--sortie", "2", "a.mov", "b.mov"]).unwrap();
        assert_eq!(options.output_screen, Some(2));
        assert_eq!(
            options.files,
            [PathBuf::from("a.mov"), PathBuf::from("b.mov")]
        );
        assert_eq!(options.project, None);
    }

    #[test]
    fn project_is_recognised_by_its_extension() {
        let options = parse(&["show.prism"]).unwrap();
        assert_eq!(options.project, Some(PathBuf::from("show.prism")));
        assert!(parse(&["a.prism", "b.prism"]).is_err());
        assert!(parse(&["a.prism", "b.mov"]).is_err());
    }

    #[test]
    fn invalid_arguments_are_refused() {
        assert!(parse(&["--sortie"]).is_err());
        assert!(parse(&["--sortie", "0"]).is_err());
        assert!(parse(&["--sortie", "deux"]).is_err());
        assert!(parse(&["--inconnue"]).is_err());
        assert!(parse(&["--help"]).unwrap().help);
    }

    #[test]
    fn each_media_file_becomes_a_scene() {
        let names: Vec<String> = (0..3).map(|i| format!("/media/{i}.mov")).collect();
        let (document, missing) = Options::parse(names).unwrap().document().unwrap();
        assert!(missing.is_empty());
        let scenes = document.scenes();
        assert_eq!(scenes.len(), 3);
        assert_eq!(scenes[2].name, "2");
        assert_eq!(scenes[2].items().len(), 1);
        assert!(!document.is_dirty(), "a fresh start is not a modification");
    }

    #[test]
    fn a_file_that_is_not_media_is_refused() {
        let options = Options::parse(["/media/notes.txt".to_owned()]).unwrap();
        assert!(options.document().is_err());
    }
}
