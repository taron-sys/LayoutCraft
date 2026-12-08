//! Making stencils in the desktop app: a new stencil, the selected shapes added to it as one master, and saving it as `.vssx`.
//! The rules are the engine's (`Engine::stencil_new`, `stencil_add_master`, `stencil_export`); this is the dialogs and the
//! unsaved mark. Nothing is written to a file until it is saved, and closing asks first.
use std::collections::BTreeSet;
use std::path::PathBuf;

use eframe::egui;

use super::{file_dialog, name_control, LayoutCraftApp, StencilEntry};

#[derive(Default)]
pub(crate) struct State {
    /// Engine numbers of the stencils with changes that are not in a file.
    pub dirty: BTreeSet<usize>,
    /// The name being typed for a new master.
    naming: Option<Naming>,
    /// The name being typed for a master that is renamed.
    renaming: Option<Renaming>,
    /// What waits for the answer to "save the changes?".
    asking: Option<Asking>,
    /// Where the Shapes panel was drawn, for shapes dragged onto it.
    pub pane: Option<egui::Rect>,
    /// The window may close: the question was answered.
    closing: bool,
}

struct Naming {
    stencil: Option<usize>,
    ids: Vec<String>,
    page: usize,
    name: String,
    focused: bool,
}

/// A change to one master of a stencil, or to the stencil's history.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum MasterOp {
    /// Open it in a view of its own.
    Edit,
    Rename,
    Duplicate,
    Delete,
    /// One place towards the start (false) or the end (true).
    Move(bool),
}

struct Renaming {
    stencil: usize,
    id: String,
    name: String,
    focused: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Asking {
    CloseStencil(usize),
    Quit,
}

impl LayoutCraftApp {
    /// The stencil the next master goes into: the shown one when shapes can be added to it.
    pub(crate) fn writable_shown_stencil(&self) -> Option<usize> {
        self.open_stencil_shown.filter(|index| self.engine.stencil_writable(*index))
    }

    /// A new, unsaved stencil in the pane, shown. `None`: it could not be made.
    pub(crate) fn new_stencil(&mut self) -> Option<usize> {
        let taken: BTreeSet<&str> = self.stencils.iter().map(|s| s.name.as_str()).collect();
        let name = (1..).map(|n| if n == 1 { "New stencil".to_string() } else { format!("New stencil {n}") }).find(|name| !taken.contains(name.as_str()))?;
        match self.engine.stencil_new().and_then(|json| self.register_stencil(&name, &json)) {
            Ok(()) => {
                let index = self.stencils.last()?.index;
                self.stencil_ui.dirty.insert(index);
                self.shapes_open = true;
                self.status = format!("Made {name}: add shapes to it, then save it.");
                Some(index)
            }
            Err(error) => {
                self.status = format!("Could not make a stencil: {error}");
                None
            }
        }
    }

    /// Ask for the name of a master made of the selected shapes.
    pub(crate) fn begin_master(&mut self) {
        let ids = self.all_selected();
        if ids.is_empty() {
            self.status = "Select the shapes to add to a stencil first.".to_string();
            return;
        }
        let names: serde_json::Value = self.engine.shape_names_json(self.page_index).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        let name = match ids.as_slice() {
            [one] => names[one.as_str()].as_str().unwrap_or("Shape").to_string(),
            _ => "Group".to_string(),
        };
        self.stencil_ui.naming = Some(Naming { stencil: self.writable_shown_stencil(), ids, page: self.page_index, name, focused: false });
    }

    fn add_master(&mut self, naming: Naming) {
        let Some(index) = naming.stencil.or_else(|| self.new_stencil()) else { return };
        let added = self.engine.stencil_add_master(index, naming.page, &naming.ids, &naming.name).and_then(|json| serde_json::from_str::<serde_json::Value>(&json).map_err(|e| e.to_string()));
        match added {
            Ok(added) => {
                let name = added["name"].as_str().unwrap_or("").to_string();
                let stencil = self.stencil_changed(index, &added);
                self.status = format!("Added \"{name}\" to {stencil}. Save the stencil to keep it.");
            }
            Err(error) => self.status = format!("Could not add to the stencil: {error}"),
        }
    }

    /// One master for each SVG file, named after it, in the shown stencil when it takes shapes and else in a new one. `new`:
    /// always in a new one.
    pub(crate) fn add_svgs_to_stencil(&mut self, files: &[(PathBuf, Vec<u8>)], new: bool) {
        let Some(index) = self.writable_shown_stencil().filter(|_| !new).or_else(|| self.new_stencil()) else { return };
        let (mut added, mut stencil, mut said) = (0usize, String::new(), Vec::new());
        for (path, bytes) in files {
            let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let made = self.engine.stencil_add_svg(index, bytes, &name).and_then(|json| serde_json::from_str::<serde_json::Value>(&json).map_err(|e| e.to_string()));
            match made {
                Ok(made) => {
                    added += 1;
                    stencil = self.stencil_changed(index, &made);
                    said.extend(made["notes"].as_array().into_iter().flatten().filter_map(|note| note.as_str()).map(|note| format!("{file}: {note}")));
                }
                Err(error) => said.push(format!("Could not add {file}: {error}")),
            }
        }
        let head = match added {
            0 => String::new(),
            1 => format!("Added 1 shape to {stencil}. Save the stencil to keep it."),
            n => format!("Added {n} shapes to {stencil}. Save the stencil to keep it."),
        };
        self.status = std::iter::once(head).chain(said).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ");
    }

    /// Stencil `index` took a master (`added`, the engine's answer): list it, mark it unsaved and show it. Its name is returned.
    fn stencil_changed(&mut self, index: usize, added: &serde_json::Value) -> String {
        let masters = added["masters"].as_array().map_or_else(Vec::new, |list| list.iter().map(|m| (m["id"].as_str().map_or_else(|| m["id"].to_string(), str::to_string), m["name"].as_str().unwrap_or("").to_string())).collect());
        let mut stencil = String::new();
        if let Some(entry) = self.stencils.iter_mut().find(|s| s.index == index) {
            entry.masters = masters;
            stencil = entry.name.clone();
        }
        self.stencil_textures.retain(|(other, _), _| *other != index);
        self.stencil_ui.dirty.insert(index);
        self.open_stencil_shown = Some(index);
        self.shapes_open = true;
        self.shapes_minimised = false;
        stencil
    }

    /// Whether master `id` of stencil `index` has the keyboard keys of a master pressed on it.
    pub(crate) fn master_key(ctx: &egui::Context) -> Option<MasterOp> {
        use egui::{Key, Modifiers};
        ctx.input_mut(|input| {
            [
                (Modifiers::COMMAND, Key::E, MasterOp::Edit),
                (Modifiers::NONE, Key::F2, MasterOp::Rename),
                (Modifiers::COMMAND, Key::D, MasterOp::Duplicate),
                (Modifiers::NONE, Key::Delete, MasterOp::Delete),
                (Modifiers::ALT, Key::ArrowLeft, MasterOp::Move(false)),
                (Modifiers::ALT, Key::ArrowRight, MasterOp::Move(true)),
            ]
            .into_iter()
            .find(|(modifiers, key, _)| input.consume_key(*modifiers, *key))
            .map(|(.., op)| op)
        })
    }

    pub(crate) fn manage_master(&mut self, index: usize, id: &str, op: MasterOp) {
        let Some((at, name)) = self.stencils.iter().find(|s| s.index == index).and_then(|s| s.masters.iter().enumerate().find(|(_, (one, _))| one == id).map(|(at, (_, name))| (at, name.clone()))) else { return };
        let (done, said) = match op {
            // needs the window: `edit_master`
            MasterOp::Edit => return,
            MasterOp::Rename => {
                self.stencil_ui.renaming = Some(Renaming { stencil: index, id: id.to_string(), name, focused: false });
                return;
            }
            MasterOp::Duplicate => (self.engine.stencil_duplicate_master(index, id), format!("Copied \"{name}\".")),
            MasterOp::Delete => (self.engine.stencil_delete_master(index, id), format!("Deleted \"{name}\". Undo in stencil brings it back.")),
            MasterOp::Move(later) => {
                let to = if later { at + 1 } else { at.saturating_sub(1) };
                (self.engine.stencil_move_master(index, id, to), format!("Moved \"{name}\"."))
            }
        };
        self.after_stencil_change(index, done, said);
    }

    /// Take back the last change of stencil `index`, or do it again.
    pub(crate) fn undo_stencil(&mut self, index: usize, redo: bool) {
        let done = self.engine.stencil_undo(index, redo);
        self.after_stencil_change(index, done, if redo { "Did the stencil change again." } else { "Took back the last stencil change." }.to_string());
    }

    pub(crate) fn after_stencil_change(&mut self, index: usize, done: Result<String, String>, said: String) {
        match done.and_then(|json| serde_json::from_str::<serde_json::Value>(&json).map_err(|e| e.to_string())) {
            Ok(changed) => {
                self.stencil_changed(index, &changed);
                let there: Vec<String> = self.stencils.iter().find(|s| s.index == index).map_or_else(Vec::new, |s| s.masters.iter().map(|(id, _)| id.clone()).collect());
                self.recent_masters.retain(|(other, id, _)| *other != index || there.contains(id));
                if self.armed_master.as_ref().is_some_and(|(other, id, _)| *other == index && !there.contains(id)) {
                    self.armed_master = None;
                }
                self.status = said;
            }
            Err(error) => self.status = format!("Could not change the stencil: {error}"),
        }
    }

    /// Write stencil `index` to its file, or ask for one (`ask`, a stencil without a file, or one read from another format).
    /// `true`: it is saved.
    pub(crate) fn save_stencil(&mut self, index: usize, ask: bool) -> bool {
        let Some(entry) = self.stencils.iter().find(|s| s.index == index) else { return false };
        let ending = self.engine.stencil_extension(index);
        let own = entry.path.clone().filter(|path| !ask && path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)));
        let chosen = own.or_else(|| file_dialog::save_ext(&format!("{}.{ending}", entry.name), "Visio stencils", ending));
        let Some(mut path) = chosen else { return false };
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)) {
            path.set_extension(ending);
        }
        self.write_stencil(index, path)
    }

    pub(crate) fn write_stencil(&mut self, index: usize, path: PathBuf) -> bool {
        let written = self.engine.stencil_export(index).and_then(|bytes| craft_atomic::atomic_write(&path, &bytes).map_err(|e| e.to_string()));
        match written {
            Ok(()) => {
                if let Some(entry) = self.stencils.iter_mut().find(|s| s.index == index) {
                    entry.name = path.file_stem().map_or_else(|| entry.name.clone(), |stem| stem.to_string_lossy().into_owned());
                    entry.path = Some(path.clone());
                }
                self.stencil_ui.dirty.remove(&index);
                self.remember_stencils();
                self.status = format!("Saved the stencil {}.", path.display());
                true
            }
            Err(error) => {
                self.status = format!("Could not save {}: {error}", path.display());
                false
            }
        }
    }

    /// Close stencil `index`, asking first when it has unsaved changes.
    pub(crate) fn close_stencil(&mut self, index: usize) {
        if self.master_view.as_ref().is_some_and(|view| view.stencil == index) {
            self.master_view_blocks();
            return;
        }
        if self.stencil_ui.dirty.contains(&index) {
            self.stencil_ui.asking = Some(Asking::CloseStencil(index));
            return;
        }
        self.engine.stencil_close(index);
        self.stencils.retain(|s| s.index != index);
        self.recent_masters.retain(|(other, ..)| *other != index);
        self.also_shown.retain(|other| *other != index);
        if self.open_stencil_shown == Some(index) {
            self.open_stencil_shown = self.stencils.last().map(|s| s.index);
        }
        self.remember_stencils();
        self.stencil_textures.retain(|(i, _), _| *i != index);
    }

    /// The buttons under the list of stencils.
    pub(crate) fn stencil_buttons(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let selected = self.selected.is_some();
            if ui.add_enabled(selected, egui::Button::new("Add selection\u{2026}")).on_hover_text("Add the selected shapes to a stencil as one shape").on_disabled_hover_text("Select shapes on the page to add them to a stencil").clicked() {
                self.begin_master();
            }
            if let Some(index) = self.writable_shown_stencil() {
                let (undo, redo) = self.engine.stencil_can_undo_redo(index);
                if undo && ui.button("Undo in stencil").clicked() {
                    self.undo_stencil(index, false);
                }
                if redo && ui.button("Redo in stencil").clicked() {
                    self.undo_stencil(index, true);
                }
            }
            if let Some(index) = self.writable_shown_stencil().filter(|index| self.stencil_ui.dirty.contains(index)) {
                let save = ui.button("Save stencil");
                name_control(ui, &save, "Save stencil, it has unsaved changes");
                if save.clicked() {
                    self.save_stencil(index, false);
                }
            }
        });
    }

    /// What a stencil's row in the pane reads: a star marks unsaved changes.
    pub(crate) fn stencil_title(&self, entry: &StencilEntry) -> String {
        if self.stencil_ui.dirty.contains(&entry.index) {
            format!("{} *", entry.name)
        } else {
            entry.name.clone()
        }
    }

    /// The name of a new master, and the question before unsaved stencils are lost.
    pub(crate) fn draw_stencil_dialogs(&mut self, ctx: &egui::Context) {
        if ctx.input(|input| input.viewport().close_requested()) && !self.stencil_ui.closing && !self.stencil_ui.dirty.is_empty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.stencil_ui.asking = Some(Asking::Quit);
        }
        self.draw_naming(ctx);
        self.draw_renaming(ctx);
        self.draw_asking(ctx);
    }

    fn draw_renaming(&mut self, ctx: &egui::Context) {
        let Some(mut renaming) = self.stencil_ui.renaming.take() else { return };
        let (mut accept, mut cancel) = (false, false);
        let modal = egui::Modal::new(egui::Id::unique("rename-master")).show(ctx, |ui| {
            ui.set_width(300.0);
            ui.heading("Rename shape");
            let label = ui.label("Name of the shape");
            let field = ui.add(egui::TextEdit::singleline(&mut renaming.name).desired_width(f32::INFINITY)).labelled_by(label.id);
            if !renaming.focused {
                field.request_focus();
                renaming.focused = true;
            }
            let named = !renaming.name.trim().is_empty();
            if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                accept = named;
            }
            ui.horizontal(|ui| {
                accept |= ui.add_enabled(named, egui::Button::new("Rename")).clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if accept {
            let done = self.engine.stencil_rename_master(renaming.stencil, &renaming.id, &renaming.name);
            let name = done.as_ref().ok().and_then(|json| serde_json::from_str::<serde_json::Value>(json).ok()).and_then(|v| v["name"].as_str().map(str::to_string)).unwrap_or_default();
            self.after_stencil_change(renaming.stencil, done, format!("Renamed to \"{name}\"."));
        } else if !cancel && !modal.should_close() {
            self.stencil_ui.renaming = Some(renaming);
        }
    }

    fn draw_naming(&mut self, ctx: &egui::Context) {
        let Some(mut naming) = self.stencil_ui.naming.take() else { return };
        let targets: Vec<(usize, String)> = self.stencils.iter().filter(|s| self.engine.stencil_writable(s.index)).map(|s| (s.index, s.name.clone())).collect();
        let (mut accept, mut cancel) = (false, false);
        let modal = egui::Modal::new(egui::Id::unique("name-master")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.heading("Add to stencil");
            let label = ui.label("Name of the shape");
            let field = ui.add(egui::TextEdit::singleline(&mut naming.name).desired_width(f32::INFINITY)).labelled_by(label.id);
            if !naming.focused {
                naming.focused = true;
                field.request_focus();
            }
            accept = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                let label = ui.label("Stencil");
                let shown = naming.stencil.and_then(|index| targets.iter().find(|(i, _)| *i == index)).map_or_else(|| "A new stencil".to_string(), |(_, name)| name.clone());
                egui::ComboBox::from_id_salt("master-target").selected_text(shown).show_ui(ui, |ui| {
                    for (index, name) in &targets {
                        ui.selectable_value(&mut naming.stencil, Some(*index), name);
                    }
                    ui.selectable_value(&mut naming.stencil, None, "A new stencil");
                })
                .response
                .labelled_by(label.id);
            });
            ui.horizontal(|ui| {
                accept |= ui.button("Add").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if accept {
            self.add_master(naming);
        } else if !cancel && !modal.should_close() {
            self.stencil_ui.naming = Some(naming);
        }
    }

    fn draw_asking(&mut self, ctx: &egui::Context) {
        let Some(asking) = self.stencil_ui.asking else { return };
        let unsaved: Vec<usize> = match asking {
            Asking::CloseStencil(index) => vec![index],
            Asking::Quit => self.stencil_ui.dirty.iter().copied().collect(),
        };
        let names: Vec<String> = self.stencils.iter().filter(|s| unsaved.contains(&s.index)).map(|s| s.name.clone()).collect();
        let (mut save, mut discard, mut cancel) = (false, false, false);
        let modal = egui::Modal::new(egui::Id::unique("save-stencil")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.heading("Save the stencil?");
            ui.label(format!("Changes that are not saved: {}.", names.join(", ")));
            ui.horizontal(|ui| {
                save = ui.button("Save").clicked();
                discard = ui.button("Don't save").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if save {
            // a cancelled file dialog keeps the question open
            if !unsaved.iter().all(|index| self.save_stencil(*index, false)) {
                return;
            }
        } else if discard {
            for index in &unsaved {
                self.stencil_ui.dirty.remove(index);
            }
        } else {
            if cancel || modal.should_close() {
                self.stencil_ui.asking = None;
            }
            return;
        }
        self.stencil_ui.asking = None;
        match asking {
            Asking::CloseStencil(index) => self.close_stencil(index),
            Asking::Quit => {
                self.stencil_ui.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}
