//! Bringing SVG files in: the question whether they become pictures, editable shapes or shapes of a stencil, with a preview and
//! what would be lost. Dropping a file uses a remembered answer; Insert > Picture always asks, so the answer can be changed there.
use super::{settings, LayoutCraftApp};
use eframe::egui;
use layoutcraft_engine::SvgChoice;
use std::path::{Path, PathBuf};

/// The file that holds the remembered answer; the tests keep out of the user's.
fn store() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    settings::file("svg-import.txt")
}

/// What the files become.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Answer {
    Picture,
    Shapes,
    Stencil,
}

const ANSWERS: [(&str, Answer); 3] = [("picture", Answer::Picture), ("shapes", Answer::Shapes), ("stencil", Answer::Stencil)];

/// The files waiting for an answer.
pub(super) struct Asking {
    files: Vec<(PathBuf, Vec<u8>)>,
    /// What the first file would become.
    choice: SvgChoice,
    preview: Option<egui::TextureHandle>,
    answer: Answer,
    remember: bool,
    /// Where the first one goes, in page inches.
    at: (f64, f64),
    focused: bool,
}

fn remembered() -> Option<Answer> {
    let text = std::fs::read_to_string(store()?).ok()?;
    ANSWERS.iter().find(|(word, _)| *word == text.trim()).map(|(_, answer)| *answer)
}

/// The remembered answer for dropped SVG files, if any (for File > Options).
pub(super) fn remembered_answer() -> Option<Answer> {
    remembered()
}

/// Keep or forget the answer for dropped files (File > Options).
pub(super) fn set_remembered(answer: Option<Answer>) {
    remember(answer);
}

/// The words of an answer in File > Options.
pub(super) fn answer_label(answer: Option<Answer>) -> &'static str {
    match answer {
        None => "Ask each time",
        Some(Answer::Picture) => "Picture (looks exactly as the file)",
        Some(Answer::Shapes) => "Editable shapes (colours and outlines can be changed)",
        Some(Answer::Stencil) => "Add to the active stencil",
    }
}

/// Keep the answer, or forget it (`None`).
fn remember(answer: Option<Answer>) {
    let Some(path) = store() else { return };
    let _ = match ANSWERS.iter().find(|(_, one)| Some(*one) == answer) {
        Some((word, _)) => {
            if let Some(folder) = path.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            craft_atomic::atomic_write(&path, word.as_bytes()).map_err(|e| e.to_string())
        }
        None => std::fs::remove_file(path).map_err(|e| e.to_string()),
    };
}

pub(super) fn is_svg_name(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
}

impl LayoutCraftApp {
    /// Bring the SVG files in at (`x`, `y`) in page inches. `ask`: show the question even when an answer is remembered.
    pub(super) fn import_svg(&mut self, ctx: &egui::Context, paths: &[PathBuf], at: (f64, f64), ask: bool) {
        let mut files = Vec::new();
        for path in paths {
            match std::fs::read(path) {
                Ok(bytes) => files.push((path.clone(), bytes)),
                Err(error) => self.status = format!("Could not read {}: {error}", path.display()),
            }
        }
        let Some((first_path, first)) = files.first() else { return };
        let choice = match self.engine.svg_choice(first) {
            Ok(choice) => choice,
            Err(error) => {
                self.status = format!("Could not insert {}: {error}", first_path.display());
                return;
            }
        };
        let known = remembered();
        if let Some(answer) = known.filter(|answer| !ask && (*answer != Answer::Shapes || choice.shapes.is_ok())) {
            self.bring_in(ctx, &files, at, answer);
            self.status.push_str(" Insert > Picture asks again.");
            return;
        }
        let preview = image::load_from_memory(&choice.png).ok().map(|image| {
            let image = image.thumbnail(320, 220).to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            ctx.load_texture("svg-preview", egui::ColorImage::from_rgba_unmultiplied(size, &image), egui::TextureOptions::LINEAR)
        });
        // several files are most likely a set of symbols
        let answer = match known {
            Some(Answer::Shapes) if choice.shapes.is_err() => Answer::Picture,
            Some(answer) => answer,
            None if files.len() > 1 => Answer::Stencil,
            None => Answer::Picture,
        };
        self.svg_asking = Some(Asking { files, choice, preview, answer, remember: known.is_some(), at, focused: false });
    }

    fn bring_in(&mut self, ctx: &egui::Context, files: &[(PathBuf, Vec<u8>)], at: (f64, f64), answer: Answer) {
        match answer {
            Answer::Stencil => self.add_svgs_to_stencil(files, false),
            Answer::Picture => self.place_svg(ctx, files, at, false),
            Answer::Shapes => self.place_svg(ctx, files, at, true),
        }
    }

    /// Several files stand a little apart.
    fn place_svg(&mut self, ctx: &egui::Context, files: &[(PathBuf, Vec<u8>)], at: (f64, f64), shapes: bool) {
        let page = self.page_index;
        let (mut placed, mut last, mut said) = (0usize, None, Vec::new());
        for (n, (path, bytes)) in files.iter().enumerate() {
            let (x, y) = (at.0 + 0.3 * n as f64, at.1 - 0.3 * n as f64);
            let result = if shapes { self.engine.place_svg_shapes(page, bytes, x, y) } else { self.engine.place_picture(page, bytes, x, y) };
            let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
            match result {
                Ok(id) => {
                    placed += 1;
                    last = Some(id);
                    said.extend(self.engine.take_picture_notice().map(|notice| format!("{name}: {notice}")));
                }
                Err(error) => said.push(format!("Could not insert {name}: {error}")),
            }
        }
        if let Some(id) = last {
            self.extra_selected.clear();
            let what = match (placed, shapes) {
                (1, false) => "Put the picture on the page.".to_string(),
                (1, true) => "Put the shapes on the page.".to_string(),
                (n, false) => format!("Put {n} pictures on the page."),
                (n, true) => format!("Put {n} drawings on the page."),
            };
            self.finish_edit(ctx, Ok(()), &what, Some(id));
            self.status = what;
        } else {
            self.status.clear();
        }
        for line in said {
            self.status = format!("{} {line}", self.status).trim().to_string();
        }
    }

    pub(super) fn draw_svg_question(&mut self, ctx: &egui::Context) {
        let stencil = self.writable_shown_stencil().and_then(|index| self.stencils.iter().find(|s| s.index == index)).map_or_else(|| "a new stencil".to_string(), |s| s.name.clone());
        let Some(asking) = &mut self.svg_asking else { return };
        let (mut insert, mut cancel) = (false, false);
        let modal = egui::Modal::new(egui::Id::unique("svg-import")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.heading("Insert SVG");
            let first = asking.files[0].0.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
            ui.label(match asking.files.len() {
                1 => first.clone(),
                n => format!("{n} files; the preview shows {first}."),
            });
            if let Some(preview) = &asking.preview {
                ui.add(egui::Image::new(preview).alt_text(format!("Preview of {first}")));
            }
            let picture = ui.radio_value(&mut asking.answer, Answer::Picture, "Picture (looks exactly as the file)");
            let shapes = ui.add_enabled_ui(asking.choice.shapes.is_ok(), |ui| ui.radio_value(&mut asking.answer, Answer::Shapes, "Editable shapes (colours and outlines can be changed)")).inner;
            let keep = ui.radio_value(&mut asking.answer, Answer::Stencil, format!("Add to {stencil} (one shape for each file)"));
            if !asking.focused {
                match asking.answer {
                    Answer::Picture => picture,
                    Answer::Shapes => shapes,
                    Answer::Stencil => keep,
                }
                .request_focus();
                asking.focused = true;
            }
            let notes: Vec<&String> = match &asking.choice.shapes {
                Ok(lost) if asking.answer != Answer::Picture => asking.choice.notes.iter().chain(lost).collect(),
                Ok(_) => asking.choice.notes.iter().collect(),
                Err(why) => asking.choice.notes.iter().chain(std::iter::once(why).filter(|_| asking.answer != Answer::Picture)).collect(),
            };
            for note in notes {
                ui.label(format!("Note: {note}"));
            }
            ui.checkbox(&mut asking.remember, "Remember my choice for dropped files");
            ui.horizontal(|ui| {
                insert = ui.button("Insert").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if modal.should_close() {
            cancel = true;
        }
        if insert {
            if let Some(asking) = self.svg_asking.take() {
                remember(asking.remember.then_some(asking.answer));
                self.bring_in(ctx, &asking.files, asking.at, asking.answer);
            }
        } else if cancel {
            self.svg_asking = None;
        }
    }
}
