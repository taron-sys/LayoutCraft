//! File > Options: which commands the quick access toolbar holds, and which the ribbon shows. Two small text files keep
//! the choices (`qat.txt`, `ribbon-hidden.txt`); both are lists of command ids, in order.
use std::path::Path;

use eframe::egui;

use super::{ribbon, settings, LayoutCraftApp};

/// The commands the quick access toolbar holds until the user changes them.
const QAT_DEFAULT: [&str; 3] = ["save", "undo", "redo"];
/// How many commands the quick access toolbar may hold.
const QAT_LIMIT: usize = 10;

/// The default quick access toolbar.
pub(super) fn default_qat() -> Vec<String> {
    QAT_DEFAULT.iter().map(|id| id.to_string()).collect()
}

#[cfg(not(test))]
fn qat_file() -> Option<std::path::PathBuf> {
    settings::file("qat.txt")
}

#[cfg(not(test))]
fn hidden_file() -> Option<std::path::PathBuf> {
    settings::file("ribbon-hidden.txt")
}

/// The command ids in `file`, one per line, in order; an empty list when it cannot be read.
fn read_ids(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file).unwrap_or_default().lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect()
}

fn write_ids(file: &Path, ids: &[String]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let text: String = ids.iter().map(|id| format!("{id}\n")).collect();
    craft_atomic::atomic_write(file, text.as_bytes())
}

impl LayoutCraftApp {
    /// The quick access toolbar and the hidden ribbon commands kept from the last run.
    pub(super) fn restore_ribbon_options(&mut self) {
        #[cfg(not(test))]
        {
            if let Some(file) = qat_file().filter(|file| file.exists()) {
                self.qat_commands = read_ids(&file);
            }
            if let Some(file) = hidden_file().filter(|file| file.exists()) {
                self.hidden_commands = read_ids(&file).into_iter().collect();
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
            if let Some(file) = qat_file() {
                let _ = write_ids(&file, &self.qat_commands);
            }
            if let Some(file) = hidden_file() {
                let _ = write_ids(&file, &self.hidden_commands.iter().cloned().collect::<Vec<_>>());
            }
        }
    }

    /// The Options window: the quick access toolbar's commands, and which ribbon commands are shown.
    pub(super) fn options_window(&mut self, ctx: &egui::Context) {
        if !self.options_open {
            return;
        }
        let (mut open, mut changed, mut restore) = (true, false, false);
        let (mut remove, mut up, mut down, mut add) = (None, None, None, None);
        egui::Window::new("Options").open(&mut open).collapsible(false).resizable(true).default_width(580.0).show(ctx, |ui| {
            ui.heading("Quick access toolbar");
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
            ui.separator();
            ui.heading("Ribbon");
            ui.label("Clear a command to leave it out of its tab.");
            egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                let all = ribbon::Ribbon::for_desktop();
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
            ui.separator();
            if ui.button("Restore the defaults").clicked() {
                restore = true;
            }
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
        self.options_open = open && !ctx.input(|input| input.key_pressed(egui::Key::Escape));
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
