//! File > Print: the drawing goes to a printer as the PDF that File > Export makes (the engine makes it; this module only hands it to the
//! system).
//!
//! Linux and macOS: the CUPS commands, `lpstat` for the printers and `lp` to queue the PDF. Both run with `LC_ALL=C`, so their output can be
//! read whatever the user's language. Windows: there is no print path here yet. The PDF opens in the system's viewer, to be printed from
//! there, and the dialog says so.
use std::path::PathBuf;

use eframe::egui;

/// The Print Preview: the page shown, its picture and the key (page, scale) it was drawn at.
pub(super) struct Preview {
    pub page: usize,
    pub texture: Option<egui::TextureHandle>,
    key: Option<(usize, u64)>,
}

impl Default for Preview {
    fn default() -> Self {
        Self { page: 0, texture: None, key: None }
    }
}

/// A PDF beside the other temporary files, under a name no other run uses.
fn temp_pdf() -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    std::env::temp_dir().join(format!("LayoutCraft-print-{}-{}.pdf", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}

#[cfg(not(windows))]
pub(crate) use cups::{printers, send, Printers};

#[cfg(not(windows))]
mod cups {
    use std::ffi::OsString;
    use std::path::Path;
    use std::process::Command;

    /// The printers the print queue knows, and its default.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub(crate) struct Printers {
        pub names: Vec<String>,
        pub default: Option<String>,
        /// Why the list is empty, when it could not be read.
        pub problem: Option<String>,
    }

    fn command(program: &str) -> Command {
        let mut command = Command::new(program);
        command.env("LC_ALL", "C").env("LANG", "C");
        command
    }

    /// Ask `lpstat` for the printers.
    pub(crate) fn printers() -> Printers {
        let names = match command("lpstat").arg("-e").output() {
            Ok(out) if out.status.success() => parse_names(&String::from_utf8_lossy(&out.stdout)),
            Ok(out) => {
                let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Printers { problem: Some(if why.is_empty() { "the print queue lists no printers".to_string() } else { why }), ..Default::default() };
            }
            Err(error) => return Printers { problem: Some(format!("lpstat (CUPS) could not run: {error}")), ..Default::default() },
        };
        let default = command("lpstat").arg("-d").output().ok().and_then(|out| parse_default(&String::from_utf8_lossy(&out.stdout)));
        let problem = names.is_empty().then(|| "the print queue lists no printers".to_string());
        Printers { names, default, problem }
    }

    /// `lpstat -e`: one printer name per line.
    pub(super) fn parse_names(out: &str) -> Vec<String> {
        out.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect()
    }

    /// `lpstat -d` in the C locale: "system default destination: NAME", or "no system default destination".
    pub(super) fn parse_default(out: &str) -> Option<String> {
        out.lines().find_map(|line| line.trim().strip_prefix("system default destination:")).map(str::trim).filter(|name| !name.is_empty()).map(str::to_string)
    }

    /// The arguments of `lp`: the printer (else the default), the copies, the job title, then the file.
    pub(super) fn lp_args(printer: Option<&str>, copies: u32, title: &str, file: &Path) -> Vec<OsString> {
        let mut args: Vec<OsString> = Vec::new();
        if let Some(printer) = printer {
            args.extend(["-d".into(), printer.into()]);
        }
        args.extend(["-n".into(), copies.clamp(1, 99).to_string().into(), "-t".into(), title.into(), "--".into(), file.as_os_str().to_owned()]);
        args
    }

    /// Queue `pdf` on `printer` (the default when `None`); what `lp` answered ("request id is ...") on success. `lp` has handed the file
    /// to the print queue when it returns, so the temporary copy is removed then.
    pub(crate) fn send(pdf: &[u8], printer: Option<&str>, copies: u32, title: &str) -> Result<String, String> {
        let file = super::temp_pdf();
        std::fs::write(&file, pdf).map_err(|error| format!("could not write {}: {error}", file.display()))?;
        let result = command("lp").args(lp_args(printer, copies, title, &file)).output();
        let _ = std::fs::remove_file(&file);
        match result {
            Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).trim().to_string()),
            Ok(out) => {
                let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
                Err(if why.is_empty() { format!("lp ended with {}", out.status) } else { why })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err("the print command lp (CUPS) is not installed".to_string()),
            Err(error) => Err(format!("lp could not run: {error}")),
        }
    }
}

/// Windows: write the PDF and open it in the system's PDF viewer; the file it opened.
#[cfg(windows)]
pub(crate) fn open_in_viewer(pdf: &[u8]) -> Result<PathBuf, String> {
    let file = temp_pdf();
    std::fs::write(&file, pdf).map_err(|error| format!("could not write {}: {error}", file.display()))?;
    // Explorer opens a file with the program registered for its type. The file stays: the viewer reads it after this returns.
    std::process::Command::new("explorer").arg(&file).spawn().map_err(|error| format!("could not open {}: {error}", file.display()))?;
    Ok(file)
}

/// The job title the print queue shows: the drawing's file name.
#[cfg(not(windows))]
fn job_title(app: &super::LayoutCraftApp) -> String {
    app.loaded_path.as_ref().and_then(|path| path.file_name()).map_or_else(|| "drawing".to_string(), |name| name.to_string_lossy().into_owned())
}

/// The note on pages the PDF had to carry as pictures (the export's own words), or nothing.
fn picture_pages(export: &layoutcraft_engine::pdf::PdfExport) -> String {
    if export.fallbacks.is_empty() {
        String::new()
    } else {
        format!(" ({} page(s) as pictures: {})", export.fallbacks.len(), export.fallbacks.join("; "))
    }
}

impl super::LayoutCraftApp {
    /// File > Print (Ctrl+P): read the printers and show the dialog.
    pub(super) fn open_print(&mut self) {
        if self.engine.export().is_none() {
            self.status = "Open a drawing to print it.".to_string();
            return;
        }
        #[cfg(not(windows))]
        {
            self.print_printers = printers();
        }
        self.print_open = true;
    }

    /// File > Print Preview: show the pages as they print.
    pub(super) fn open_print_preview(&mut self) {
        if self.engine.export().is_none() {
            self.status = "Open a drawing to preview its print.".to_string();
            return;
        }
        self.print_preview = Some(Preview { page: self.page_index, ..Default::default() });
        self.print_preview_open = true;
    }

    /// The Print Preview window: one page as it prints, with the pages before and after.
    pub(super) fn print_preview_window(&mut self, ctx: &egui::Context) {
        if !self.print_preview_open {
            return;
        }
        let count = self.page_names().len().max(1);
        let mut open = true;
        let chosen = self.print_preview.as_ref().map_or(self.page_index, |preview| preview.page);
        let mut next = None;
        egui::Window::new("Print Preview").open(&mut open).collapsible(false).resizable(true).default_width(680.0).show(ctx, |ui| {
            let width = self
                .engine
                .page_size_json(chosen)
                .ok()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
                .and_then(|size| size["w"].as_f64())
                .unwrap_or(8.5);
            let scale = (640.0 / (width * 96.0)).clamp(0.05, 4.0);
            self.update_print_preview(ctx, chosen, scale);
            egui::ScrollArea::both().max_height(560.0).show(ui, |ui| {
                if let Some(texture) = self.print_preview.as_ref().and_then(|preview| preview.texture.as_ref()) {
                    let size = texture.resolution_vec2();
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(texture.id(), size)).fit_to_exact_size(size));
                } else {
                    ui.label("Drawing the page...");
                }
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(chosen > 0, egui::Button::new("Previous page")).clicked() {
                    next = Some(chosen - 1);
                }
                ui.label(format!("Page {} of {count}", chosen + 1));
                if ui.add_enabled(chosen + 1 < count, egui::Button::new("Next page")).clicked() {
                    next = Some(chosen + 1);
                }
            });
            ui.label(egui::RichText::new("The print view; the PDF that File > Export makes is what goes to the printer.").small().weak());
        });
        if let Some(page) = next {
            if let Some(preview) = self.print_preview.as_mut() {
                preview.page = page;
            }
        }
        self.print_preview_open = open && !ctx.input(|input| input.key_pressed(egui::Key::Escape));
    }

    /// Draw the page for the preview when it or the scale changed.
    fn update_print_preview(&mut self, ctx: &egui::Context, page: usize, scale: f64) {
        let key = (page, scale.to_bits());
        if self.print_preview.as_ref().and_then(|preview| preview.key) == Some(key) {
            return;
        }
        match self.engine.print_page_rgba(page, scale) {
            Ok((width, height, rgba)) => {
                let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
                let texture = ctx.load_texture(format!("print-preview-{page}"), image, egui::TextureOptions::LINEAR);
                if let Some(preview) = self.print_preview.as_mut() {
                    preview.page = page;
                    preview.texture = Some(texture);
                    preview.key = Some(key);
                }
            }
            Err(error) => self.status = format!("Could not draw the print preview: {error}"),
        }
    }

    /// The Print dialog, while it is open.
    pub(super) fn print_window(&mut self, ctx: &egui::Context) {
        if !self.print_open {
            return;
        }
        let (mut open, mut go, mut cancel, mut preview) = (true, false, false, false);
        egui::Window::new("Print").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            #[cfg(not(windows))]
            {
                ui.label("Every page of the drawing goes to the print queue, as the PDF that File > Export makes.");
                egui::Grid::new("print-grid").num_columns(2).show(ui, |ui| {
                    let label = ui.label("Printer");
                    let default = match &self.print_printers.default {
                        Some(name) => format!("Default printer ({name})"),
                        None => "Default printer".to_string(),
                    };
                    let shown = self.print_choice.clone().unwrap_or_else(|| default.clone());
                    egui::ComboBox::from_id_salt("print-printer")
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.print_choice, None, default);
                            for name in &self.print_printers.names {
                                ui.selectable_value(&mut self.print_choice, Some(name.clone()), name);
                            }
                        })
                        .response
                        .labelled_by(label.id);
                    ui.end_row();
                    let label = ui.label("Copies");
                    ui.add(egui::DragValue::new(&mut self.print_copies).range(1..=99)).labelled_by(label.id);
                    ui.end_row();
                });
                if let Some(problem) = &self.print_printers.problem {
                    ui.label(format!("No list of printers: {problem}. Print tries the default printer."));
                }
            }
            #[cfg(windows)]
            ui.label("LayoutCraft cannot send a drawing to a printer on Windows yet. It can open every page as a PDF in your PDF viewer, to print it from there.");
            ui.horizontal(|ui| {
                go = ui.button(if cfg!(windows) { "Open as PDF" } else { "Print" }).clicked();
                preview = ui.button("Preview...").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if go {
            self.print_now();
        }
        if preview {
            self.print_open = false;
            self.open_print_preview();
        }
        self.print_open = open && !go && !cancel && !preview;
    }

    fn print_now(&mut self) {
        let export = match self.engine.export_pdf(2.0) {
            Ok(export) => export,
            Err(error) => {
                self.status = format!("Could not print: {error}");
                return;
            }
        };
        #[cfg(not(windows))]
        {
            let printer = self.print_choice.clone();
            self.status = match send(&export.bytes, printer.as_deref(), self.print_copies, &job_title(self)) {
                Ok(answer) => {
                    let to = printer.unwrap_or_else(|| "the default printer".to_string());
                    let answer = if answer.is_empty() { String::new() } else { format!(": {answer}") };
                    format!("Sent {} page(s) to {to}{answer}{}", export.pages, picture_pages(&export))
                }
                Err(error) => format!("Could not print: {error}"),
            };
        }
        #[cfg(windows)]
        {
            self.status = match open_in_viewer(&export.bytes) {
                Ok(file) => format!(
                    "Opened the drawing as a PDF ({}){}; print it from your PDF viewer. LayoutCraft cannot print directly on Windows yet.",
                    file.display(),
                    picture_pages(&export)
                ),
                Err(error) => format!("Could not open the PDF: {error}"),
            };
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::cups::{lp_args, parse_default, parse_names, send};
    use std::path::Path;

    #[test]
    fn the_printer_list_and_default_are_read_from_lpstat() {
        assert_eq!(parse_names("Office_Laser\nPDF\n\n"), ["Office_Laser", "PDF"]);
        assert_eq!(parse_default("system default destination: Office_Laser\n").as_deref(), Some("Office_Laser"));
        assert_eq!(parse_default("no system default destination\n"), None);
    }

    #[test]
    fn lp_gets_the_printer_the_copies_and_the_file_last() {
        let args = lp_args(Some("Office_Laser"), 2, "plan.vsdx", Path::new("/tmp/a.pdf"));
        let args: Vec<_> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["-d", "Office_Laser", "-n", "2", "-t", "plan.vsdx", "--", "/tmp/a.pdf"]);
        // the default printer: no -d; a file name that starts with "-" is still a file (after "--")
        let args = lp_args(None, 1, "x", Path::new("-odd.pdf"));
        assert!(!args.iter().any(|a| a == "-d"));
        assert_eq!(args.last().unwrap(), "-odd.pdf");
        assert_eq!(args[args.len() - 2], "--");
    }

    /// A printer that does not exist: `lp` refuses the job (or is not installed) and the user is told; no paper is used.
    #[test]
    fn a_job_that_cannot_be_queued_is_an_error() {
        let result = send(b"%PDF-1.4\n%%EOF\n", Some("layoutcraft-test-no-such-printer"), 1, "test");
        assert!(result.as_ref().is_err_and(|why| !why.is_empty()), "{result:?}");
    }
}
