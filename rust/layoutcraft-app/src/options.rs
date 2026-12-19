//! File > Options: the settings of the application in one window with sections: the quick access toolbar and ribbon, the UI color
//! mode, folders, language, the SVG import choice, glue settings of the shown drawing, AutoRecover and stencil pairs. Controls that
//! also exist elsewhere (the View tab's UI color mode, the template window's paper check box, the SVG question) edit the same
//! setting.
#[cfg(test)]
use std::path::Path;

use eframe::egui;

use super::{appearance, autorecover, i18n, myshapes, quick_shapes, ribbon, settings, svgimport, templates, LayoutCraftApp};

/// The commands the quick access toolbar holds until the user changes them.
const QAT_DEFAULT: [&str; 3] = ["save", "undo", "redo"];
/// How many commands the quick access toolbar may hold.
const QAT_LIMIT: usize = 10;

/// The default quick access toolbar.
pub(super) fn default_qat() -> Vec<String> {
    QAT_DEFAULT.iter().map(|id| id.to_string()).collect()
}

/// The command ids in `text`, one per line, in order.
fn parse_ids(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect()
}

/// The command ids in `file`, one per line, in order; an empty list when it cannot be read.
#[cfg(test)]
fn read_ids(file: &Path) -> Vec<String> {
    parse_ids(&std::fs::read_to_string(file).unwrap_or_default())
}

fn ids_text(ids: &[String]) -> String {
    ids.iter().map(|id| format!("{id}\n")).collect()
}

#[cfg(test)]
fn write_ids(file: &Path, ids: &[String]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    craft_atomic::atomic_write(file, ids_text(ids).as_bytes())
}

impl LayoutCraftApp {
    /// Write a setting kept in the settings folder; tests keep out of the user's own files.
    fn remember_setting(&self, name: &str, text: &str) -> std::io::Result<()> {
        if cfg!(test) {
            return Ok(());
        }
        settings::write_text(name, text)
    }

    /// The quick access toolbar and the hidden ribbon commands kept from the last run.
    pub(super) fn restore_ribbon_options(&mut self) {
        #[cfg(not(test))]
        {
            if let Some(text) = settings::read_text("qat.txt") {
                self.qat_commands = parse_ids(&text);
            }
            if let Some(text) = settings::read_text("ribbon-hidden.txt") {
                self.hidden_commands = parse_ids(&text).into_iter().collect();
            }
        }
        self.rebuild_ribbon();
    }

    /// Build the ribbon again, leaving out the hidden commands.
    pub(super) fn rebuild_ribbon(&mut self) {
        self.ribbon = ribbon::Ribbon::for_desktop();
        self.ribbon.hide(&self.hidden_commands);
    }

    fn persist_ribbon_options(&self) {
        #[cfg(not(test))]
        {
            let _ = settings::write_text("qat.txt", &ids_text(&self.qat_commands));
            let _ = settings::write_text("ribbon-hidden.txt", &ids_text(&self.hidden_commands.iter().cloned().collect::<Vec<_>>()));
        }
    }

    /// The Options window, in one scrollable window with a section for each group of settings.
    pub(super) fn options_window(&mut self, ctx: &egui::Context) {
        if !self.options_open {
            return;
        }
        if self.options_my_shapes.is_none() {
            self.options_my_shapes = Some(if cfg!(test) {
                String::new()
            } else {
                settings::read_text("myshapes.txt").unwrap_or_default().lines().next().unwrap_or("").trim().to_string()
            });
        }
        if self.options_template_folder.is_none() {
            self.options_template_folder = Some(if cfg!(test) { String::new() } else { templates::remembered_folder().unwrap_or_default() });
        }
        let (mut open, mut changed, mut restore) = (true, false, false);
        let (mut remove, mut up, mut down, mut add) = (None, None, None, None);
        let mut apply_my_shapes = false;
        let mut apply_template_folder = false;
        let mut clear_recent = false;
        let mut colour_changed: Option<egui::ThemePreference> = None;
        let mut language_changed: Option<String> = None;
        let mut svg_changed: Option<Option<svgimport::Answer>> = None;
        let mut paper_changed = false;
        let before_glue = self.engine.glue_settings().0;
        let mut glue = before_glue;
        let has_drawing = self.engine.package.is_some();
        egui::Window::new("Options").open(&mut open).collapsible(false).resizable(true).default_width(620.0).show(ctx, |ui| {
            ui.heading("Ribbon and toolbar");
            ui.label(egui::RichText::new("Quick access toolbar").strong());
            ui.label("The commands above the ribbon, in this order.");
            let count = self.qat_commands.len();
            for index in 0..count {
                let id = self.qat_commands[index].clone();
                ui.horizontal(|ui| {
                    ui.label(ribbon::label(&id));
                    if ui.add_enabled(index > 0, egui::Button::new("Up")).clicked() {
                        up = Some(index);
                    }
                    if ui.add_enabled(index + 1 < count, egui::Button::new("Down")).clicked() {
                        down = Some(index);
                    }
                    if ui.button("Remove").clicked() {
                        remove = Some(index);
                    }
                });
            }
            // the built commands not already on the toolbar, by their names
            let mut available: Vec<(String, String)> = ribbon::Ribbon::for_desktop()
                .tabs
                .iter()
                .flat_map(|tab| tab.groups.iter())
                .flat_map(|group| group.items.iter())
                .flat_map(|item| match item {
                    ribbon::Item::Command { id } => vec![id.as_str()],
                    ribbon::Item::Menu { ids, .. } => ids.iter().map(String::as_str).collect(),
                })
                .filter(|id| ribbon::native(id).is_some() && !self.qat_commands.iter().any(|chosen| chosen == id))
                .map(|id| (id.to_string(), ribbon::label(id)))
                .collect();
            available.sort_by_key(|(_, name)| name.to_lowercase());
            available.dedup_by(|a, b| a.0 == b.0);
            ui.horizontal(|ui| {
                let label = ui.label("Add");
                egui::ComboBox::from_id_salt("qat-add").selected_text("A command...").show_ui(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                        for (id, name) in &available {
                            if ui.button(name).clicked() {
                                add = Some(id.clone());
                                ui.close();
                            }
                        }
                    });
                })
                .response
                .labelled_by(label.id);
            });
            ui.label(egui::RichText::new("Ribbon").strong());
            ui.label("Clear a command to leave it out of its tab.");
            let all = ribbon::Ribbon::for_desktop();
            egui::CollapsingHeader::new("Commands on the ribbon").default_open(false).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for tab in &all.tabs {
                        egui::CollapsingHeader::new(&tab.name).show(ui, |ui| {
                            for group in &tab.groups {
                                ui.label(egui::RichText::new(&group.name).small().weak());
                                for id in group.items.iter().flat_map(|item| match item {
                                    ribbon::Item::Command { id } => std::slice::from_ref(id),
                                    ribbon::Item::Menu { ids, .. } => ids.as_slice(),
                                }) {
                                    let mut shown = !self.hidden_commands.contains(id);
                                    if ui.checkbox(&mut shown, ribbon::label(id)).changed() {
                                        if shown {
                                            self.hidden_commands.remove(id);
                                        } else {
                                            self.hidden_commands.insert(id.clone());
                                        }
                                        changed = true;
                                    }
                                }
                            }
                        });
                    }
                });
            });
            if ui.button("Restore the defaults").clicked() {
                restore = true;
            }
            ui.separator();

            ui.heading("Appearance and language");
            ui.horizontal(|ui| {
                let label = ui.label("UI color mode").on_hover_text("The colours of the application window; the drawing keeps its own colours (Design > Themes)");
                let current = ctx.options(|options| options.theme_preference);
                let mut chosen = current;
                egui::ComboBox::from_id_salt("options-color-mode").selected_text(appearance::shown_name(current)).show_ui(ui, |ui| {
                    for (_, name, preference) in appearance::PALETTES {
                        ui.selectable_value(&mut chosen, preference, name);
                    }
                })
                .response
                .labelled_by(label.id);
                if chosen != current {
                    colour_changed = Some(chosen);
                }
            });
            ui.horizontal(|ui| {
                let label = ui.label("Language");
                let current = i18n::language();
                let mut chosen = current.clone();
                egui::ComboBox::from_id_salt("options-language").selected_text(i18n::language_name(&current)).show_ui(ui, |ui| {
                    for code in i18n::languages() {
                        ui.selectable_value(&mut chosen, code.to_string(), i18n::language_name(code));
                    }
                })
                .response
                .labelled_by(label.id);
                if chosen != current {
                    language_changed = Some(chosen);
                }
                if i18n::languages().len() < 2 {
                    ui.label(egui::RichText::new("more come with a reviewed language").small().weak());
                }
            });
            ui.separator();

            ui.heading("Files and folders");
            let files_enabled = !cfg!(target_arch = "wasm32");
            ui.add_enabled_ui(files_enabled, |ui| {
                if let Some(folder) = self.options_my_shapes.as_mut() {
                    ui.horizontal(|ui| {
                        let label = ui.label("My Shapes folder");
                        let hint = myshapes::default_folder().map(|folder| folder.display().to_string()).unwrap_or_else(|| "Documents\\My Shapes".to_string());
                        let edit = ui.add(egui::TextEdit::singleline(folder).hint_text(hint).desired_width(380.0)).labelled_by(label.id);
                        if edit.lost_focus() {
                            apply_my_shapes = true;
                        }
                    });
                }
                if let Some(folder) = self.options_template_folder.as_mut() {
                    ui.horizontal(|ui| {
                        let label = ui.label("Template folder");
                        let edit = ui.add(egui::TextEdit::singleline(folder).hint_text("the usual Office template folders").desired_width(380.0)).labelled_by(label.id);
                        if edit.lost_focus() {
                            apply_template_folder = true;
                        }
                    });
                }
                if ui.checkbox(&mut self.template_a4, "A4 paper for built-in templates (otherwise US Letter)").changed() {
                    paper_changed = true;
                }
                if ui.button("Clear recent list").on_hover_text("Forget the drawings listed under Recent on the File page").clicked() {
                    clear_recent = true;
                }
            });
            if !files_enabled {
                ui.label("Choosing folders is not available in the browser.");
            }
            ui.horizontal(|ui| {
                let before = self.stencil_variant;
                let label = ui.label("Stencil pairs (US units and metric)");
                egui::ComboBox::from_id_salt("stencil-variant")
                    .selected_text(self.stencil_variant.label())
                    .show_ui(ui, |ui| {
                        for variant in quick_shapes::Variant::ALL {
                            ui.selectable_value(&mut self.stencil_variant, variant, variant.label());
                        }
                    })
                    .response
                    .labelled_by(label.id);
                if before != self.stencil_variant {
                    self.stencil_variant.save();
                }
            });
            ui.separator();

            ui.heading("SVG files");
            ui.horizontal(|ui| {
                let label = ui.label("Dropped SVG files").on_hover_text("Insert > Picture always asks; a remembered choice is for files dropped on the page");
                let current = svgimport::remembered_answer();
                let mut chosen = current;
                egui::ComboBox::from_id_salt("options-svg-choice").selected_text(svgimport::answer_label(chosen)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, None, svgimport::answer_label(None));
                    for answer in [svgimport::Answer::Picture, svgimport::Answer::Shapes, svgimport::Answer::Stencil] {
                        ui.selectable_value(&mut chosen, Some(answer), svgimport::answer_label(Some(answer)));
                    }
                })
                .response
                .labelled_by(label.id);
                if chosen != current {
                    svg_changed = Some(chosen);
                }
            });
            ui.separator();

            ui.heading("This drawing");
            ui.add_enabled_ui(has_drawing, |ui| {
                use layoutcraft_engine::gluesettings as bits;
                let mut on = glue & bits::GLUE_OFF == 0;
                ui.checkbox(&mut on, "Connector ends attach where they are dropped").on_hover_text("Off: a dropped end stays loose");
                glue = if on { glue & !bits::GLUE_OFF } else { glue | bits::GLUE_OFF };
                ui.add_enabled_ui(on, |ui| {
                    let mut points = glue & bits::GLUE_TO_CONNECTION_POINTS != 0;
                    ui.checkbox(&mut points, "Connection points").on_hover_text("Off: an end attaches to the shape as a whole, never to a point");
                    glue = if points { glue | bits::GLUE_TO_CONNECTION_POINTS } else { glue & !bits::GLUE_TO_CONNECTION_POINTS };
                    for (bit, name) in [(bits::GLUE_TO_GUIDES, "Ruler guides"), (bits::GLUE_TO_HANDLES, "Shape handles"), (bits::GLUE_TO_VERTICES, "Shape vertices"), (bits::GLUE_TO_GEOMETRY, "Shape outlines")] {
                        let mut set = glue & bit != 0;
                        ui.checkbox(&mut set, format!("{name} (kept in the file; not used here yet)")).on_hover_text("Saved with the drawing for other programs; LayoutCraft attaches only to connection points and whole shapes");
                        glue = if set { glue | bit } else { glue & !bit };
                    }
                });
            });
            if !has_drawing {
                ui.label("No drawing is open.");
            }
            ui.separator();

            ui.heading("AutoRecover");
            ui.horizontal(|ui| {
                let before = self.autorecover;
                ui.checkbox(&mut self.autorecover.on, "Keep a copy of unsaved changes every");
                egui::ComboBox::from_id_salt("autorecover-minutes")
                    .selected_text(format!("{} min", self.autorecover.minutes))
                    .show_ui(ui, |ui| {
                        for minutes in autorecover::MINUTES {
                            ui.selectable_value(&mut self.autorecover.minutes, minutes, format!("{minutes} min"));
                        }
                    });
                if before != self.autorecover {
                    self.autorecover.save();
                }
            });
        });
        if let Some(index) = remove {
            self.qat_commands.remove(index);
            changed = true;
        }
        if let Some(index) = up {
            self.qat_commands.swap(index, index - 1);
            changed = true;
        }
        if let Some(index) = down {
            self.qat_commands.swap(index, index + 1);
            changed = true;
        }
        if let Some(id) = add {
            if self.qat_commands.len() < QAT_LIMIT {
                self.qat_commands.push(id);
                changed = true;
            }
        }
        if restore {
            self.hidden_commands.clear();
            self.qat_commands = default_qat();
            changed = true;
        }
        if changed {
            self.rebuild_ribbon();
            self.persist_ribbon_options();
        }
        if let Some(preference) = colour_changed {
            ctx.set_theme(preference);
            let stored = appearance::stored_name(preference);
            self.status = match self.remember_setting("appearance.txt", stored) {
                Ok(()) => format!("UI color mode: {}", appearance::shown_name(preference)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => format!("UI color mode: {} (it will not be remembered: no settings folder)", appearance::shown_name(preference)),
                Err(error) => format!("UI color mode: {} (it could not be saved: {error})", appearance::shown_name(preference)),
            };
        }
        if apply_my_shapes {
            if let Some(folder) = self.options_my_shapes.take() {
                let folder = folder.trim().to_string();
                self.status = match self.remember_setting("myshapes.txt", &format!("{folder}\n")) {
                    Ok(()) => {
                        self.my_shapes = None;
                        if folder.is_empty() {
                            "My Shapes folder: the default folder.".to_string()
                        } else {
                            format!("My Shapes folder: {folder}")
                        }
                    }
                    Err(error) => format!("Could not keep the My Shapes folder: {error}"),
                };
            }
        }
        if apply_template_folder {
            if let Some(folder) = self.options_template_folder.take() {
                let folder = folder.trim().to_string();
                self.status = match self.remember_setting("template-folder.txt", &format!("{folder}\n")) {
                    Ok(()) => {
                        if folder.is_empty() {
                            "Template folder: the usual Office template folders.".to_string()
                        } else {
                            format!("Template folder: {folder}")
                        }
                    }
                    Err(error) => format!("Could not keep the template folder: {error}"),
                };
            }
        }
        if paper_changed {
            templates::remember_builtin_paper_a4(self.template_a4);
            self.status = if self.template_a4 { "Built-in templates: A4 paper.".to_string() } else { "Built-in templates: US Letter paper.".to_string() };
        }
        if clear_recent {
            let _ = self.remember_setting("recent.txt", "");
            self.recent_dates.clear();
            self.status = "Recent list cleared.".to_string();
        }
        if let Some(code) = language_changed {
            i18n::set_language(&code);
            match self.remember_setting("language.txt", &code) {
                Ok(()) => self.status = format!("Language: {}", i18n::language_name(&code)),
                Err(error) => self.status = format!("Language: {} (it could not be saved: {error})", i18n::language_name(&code)),
            }
        }
        if let Some(answer) = svg_changed {
            svgimport::set_remembered(answer);
            self.status = format!("SVG files dropped on the page: {}", svgimport::answer_label(answer));
        }
        if glue != before_glue {
            let result = self.engine.set_glue_settings(glue);
            self.finish_edit(ctx, result, "Changed what connector ends attach to", self.selected.clone());
        }
        let still_open = open && !ctx.input(|input| input.key_pressed(egui::Key::Escape));
        if !still_open {
            self.options_my_shapes = None;
            self.options_template_folder = None;
        }
        self.options_open = still_open;
    }
}

#[cfg(test)]
mod tests {
    use super::{read_ids, write_ids};

    #[test]
    fn the_lists_read_back_in_order_and_ignore_empty_lines() {
        let folder = std::env::temp_dir().join(format!("layoutcraft-options-{}", std::process::id()));
        let file = folder.join("qat.txt");
        assert!(read_ids(&file).is_empty());
        write_ids(&file, &["save".to_string(), "undo".to_string(), "redo".to_string()]).unwrap();
        assert_eq!(read_ids(&file), ["save", "undo", "redo"]);
        std::fs::write(&file, "save\n\nundo\n").unwrap();
        assert_eq!(read_ids(&file), ["save", "undo"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
