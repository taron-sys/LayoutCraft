//! Bringing SVG files into a drawing: the question whether they become pictures or editable shapes, with a preview and what would
//! be lost. Dropping a file uses a remembered answer; Insert > Picture always asks, so the answer can be changed there.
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

/// The files waiting for an answer.
pub(super) struct Asking {
    files: Vec<(PathBuf, Vec<u8>)>,
    /// What the first file would become.
    choice: SvgChoice,
    preview: Option<egui::TextureHandle>,
    shapes: bool,
    remember: bool,
    /// Where the first one goes, in page inches.
    at: (f64, f64),
    focused: bool,
}

fn remembered() -> Option<bool> {
    let text = std::fs::read_to_string(store()?).ok()?;
    match text.trim() {
        "shapes" => Some(true),
        "picture" => Some(false),
        _ => None,
    }
}

/// Keep the answer, or forget it (`None`).
fn remember(shapes: Option<bool>) {
    let Some(path) = store() else { return };
    let _ = match shapes {
        Some(shapes) => {
            if let Some(folder) = path.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            craft_atomic::atomic_write(&path, if shapes { b"shapes" } else { b"picture" }).map_err(|e| e.to_string())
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
        if let Some(shapes) = known.filter(|shapes| !ask && (!*shapes || choice.shapes.is_ok())) {
            self.place_svg(ctx, &files, at, shapes);
            self.status.push_str(" Insert > Picture asks again.");
            return;
        }
        let preview = image::load_from_memory(&choice.png).ok().map(|image| {
            let image = image.thumbnail(320, 220).to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            ctx.load_texture("svg-preview", egui::ColorImage::from_rgba_unmultiplied(size, &image), egui::TextureOptions::LINEAR)
        });
        let shapes = known.unwrap_or(false) && choice.shapes.is_ok();
        self.svg_asking = Some(Asking { files, choice, preview, shapes, remember: known.is_some(), at, focused: false });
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
            let picture = ui.radio_value(&mut asking.shapes, false, "Picture (looks exactly as the file)");
            ui.add_enabled_ui(asking.choice.shapes.is_ok(), |ui| {
                ui.radio_value(&mut asking.shapes, true, "Editable shapes (colours and outlines can be changed)");
            });
            if !asking.focused {
                picture.request_focus();
                asking.focused = true;
            }
            let notes: Vec<&String> = match &asking.choice.shapes {
                Ok(lost) if asking.shapes => asking.choice.notes.iter().chain(lost).collect(),
                Ok(_) => asking.choice.notes.iter().collect(),
                Err(why) => asking.choice.notes.iter().chain(std::iter::once(why)).collect(),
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
                remember(asking.remember.then_some(asking.shapes));
                self.place_svg(ctx, &asking.files, asking.at, asking.shapes);
            }
        } else if cancel {
            self.svg_asking = None;
        }
    }
}
