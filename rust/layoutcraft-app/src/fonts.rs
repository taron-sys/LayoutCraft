//! The font of the window: an installed sans face with a real bold, looked for after the start. The toolkit's own fonts stay behind it
//! for the signs it lacks, and stay alone when no listed face is installed or one cannot be read. No font file comes with the app, and
//! the drawing's fonts are the renderer's business.
use eframe::egui::{self, FontData, FontDefinitions, FontFamily, RichText, TextStyle};
use resvg::usvg::fontdb::{Database, Family, Query, Weight};
use std::sync::Arc;

/// The families tried, the first installed one with a regular and a bold face wins.
const FAMILIES: &[&str] = if cfg!(windows) {
    &["Segoe UI"]
} else if cfg!(target_os = "macos") {
    &["Helvetica Neue", "Arial"]
} else {
    &["Inter", "Noto Sans", "Ubuntu", "DejaVu Sans", "Liberation Sans"]
};

fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Text in the bold face. Until an installed one is loaded it is the regular face in the strong colour.
pub(super) fn bold(text: impl Into<String>) -> RichText {
    RichText::new(text).family(bold_family()).strong()
}

/// How wide a button's text is in the bold face.
pub(super) fn bold_width(ui: &egui::Ui, text: &str) -> f32 {
    let font = egui::FontId::new(TextStyle::Button.resolve(ui.style()).size, bold_family());
    ui.painter().layout_no_wrap(text.to_string(), font, ui.visuals().text_color()).size().x
}

/// The toolkit's fonts, with the bold family standing for the regular one.
fn fallback() -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    let regular = definitions.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    definitions.families.insert(bold_family(), regular);
    definitions
}

/// `fallback` with the two faces (file bytes and the face's number in the file) in front.
fn with_faces(regular: (Vec<u8>, u32), bold: (Vec<u8>, u32)) -> FontDefinitions {
    let mut definitions = fallback();
    for (name, (bytes, index), family) in [("ui", regular, FontFamily::Proportional), ("ui-bold", bold, bold_family())] {
        let mut data = FontData::from_owned(bytes);
        data.index = index;
        definitions.font_data.insert(name.to_string(), Arc::new(data));
        definitions.families.entry(family).or_default().insert(0, name.to_string());
    }
    definitions
}

/// Whether the toolkit can draw with these fonts. It stops the program on a face it cannot parse, so it is tried on a context of its own.
fn usable(definitions: &FontDefinitions) -> bool {
    let definitions = definitions.clone();
    // nothing is shared with the closure that could be left half changed
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let ctx = egui::Context::default();
        ctx.set_fonts(definitions);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.label("Ag");
            ui.label(bold("Ag"));
        });
        output.textures_delta.clear();
    }))
    .is_ok()
}

fn face(database: &Database, family: &str, weight: Weight) -> Option<(resvg::usvg::fontdb::ID, Vec<u8>, u32)> {
    let id = database.query(&Query { families: &[Family::Name(family)], weight, ..Query::default() })?;
    let (bytes, index) = database.with_face_data(id, |bytes, index| (bytes.to_vec(), index))?;
    Some((id, bytes, index))
}

/// The fonts of the first listed family that has two faces, one of them bold.
fn installed() -> Option<FontDefinitions> {
    let mut database = Database::new();
    database.load_system_fonts();
    FAMILIES.iter().find_map(|family| {
        let (regular, bytes, index) = face(&database, family, Weight::NORMAL)?;
        let (heavy, heavy_bytes, heavy_index) = face(&database, family, Weight::BOLD)?;
        if regular == heavy || database.face(heavy)?.weight < Weight::SEMIBOLD {
            return None;
        }
        let definitions = with_faces((bytes, index), (heavy_bytes, heavy_index));
        usable(&definitions).then_some(definitions)
    })
}

/// Name the bold family, and draw headings with it. The app does this before its first frame.
pub(super) fn prepare(ctx: &egui::Context) {
    ctx.set_fonts(fallback());
    ctx.all_styles_mut(|style| {
        if let Some(heading) = style.text_styles.get_mut(&TextStyle::Heading) {
            heading.family = bold_family();
        }
    });
}

/// Look for an installed face without holding up the window (listing the system's fonts takes a moment).
pub(super) fn load_installed(ctx: egui::Context) {
    std::thread::spawn(move || {
        if let Some(definitions) = installed() {
            ctx.set_fonts(definitions);
            ctx.request_repaint();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_no_font_is_not_used() {
        assert!(usable(&fallback()));
        assert!(!usable(&with_faces((b"not a font".to_vec(), 0), (Vec::new(), 7))));
    }
}
