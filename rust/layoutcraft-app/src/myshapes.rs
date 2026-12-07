//! The user's own stencils: the files of the My Shapes folder, listed for the More shapes menu.
//!
//! Visio keeps them in a per-user folder, by default `Documents\My Shapes` (`Application.MyShapesPath`, read on a Visio 16.0 install on
//! 2026-12-07, docs/53). The scan is cheap and is made when the menu is open, never at start-up: a stencil put into the folder shows up
//! the next time the menu opens. It lists the stencils directly in the folder and, one level down, in each subfolder (a subfolder
//! becomes a submenu). It never fails: a folder that is missing or cannot be read gives an empty list, an entry that cannot be read
//! is left out. Only names are read; a stencil is opened when it is chosen, so a stencil in an old format costs nothing here.
use std::path::{Path, PathBuf};

use super::settings;

/// The most stencils listed in all; more are counted in [`Scan::left_out`] and said so in the menu.
pub(crate) const MAX_LISTED: usize = 500;

/// One subfolder of the My Shapes folder that holds stencils.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Folder {
    pub name: String,
    pub files: Vec<PathBuf>,
}

/// What a scan found, in the order the menu shows it: names without regard to case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Scan {
    pub root: Vec<PathBuf>,
    pub folders: Vec<Folder>,
    /// Stencils found beyond [`MAX_LISTED`] and not listed.
    pub left_out: usize,
}

impl Scan {
    pub(crate) fn is_empty(&self) -> bool {
        self.root.is_empty() && self.folders.is_empty()
    }
}

/// Whether the file name says it is a stencil the app can open (the endings of the Open stencil dialog, and the macro-enabled one).
pub(crate) fn is_stencil(path: &Path) -> bool {
    path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| ["vssx", "vssm", "vss", "vsx"].iter().any(|known| extension.eq_ignore_ascii_case(known)))
}

/// The folder Visio uses unless it was changed: `Documents\My Shapes` of the user.
pub(crate) fn default_folder() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)?;
    Some(home.join("Documents").join("My Shapes"))
}

/// The folder to scan: the first line of `myshapes.txt` in the app's own folder when there is one (how a different folder is chosen),
/// else [`default_folder`].
pub(crate) fn folder() -> Option<PathBuf> {
    let chosen = settings::file("myshapes.txt").and_then(|file| std::fs::read_to_string(file).ok()).and_then(|text| text.lines().next().map(|line| line.trim().to_string())).filter(|line| !line.is_empty());
    chosen.map(PathBuf::from).or_else(default_folder)
}

fn sort_key(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// The stencils directly in `dir`, by name.
fn stencils_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_stencil(path))
        .collect();
    found.sort_by_key(|path| sort_key(path));
    found
}

/// Scan `dir` (`None`: there is no folder). A subfolder without a stencil is left out, and so is anything below the first level.
pub(crate) fn scan(dir: Option<&Path>) -> Scan {
    let Some(dir) = dir else { return Scan::default() };
    let mut found = Scan { root: stencils_in(dir), ..Scan::default() };
    let mut subfolders: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).filter(|path| path.is_dir() && !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'))).collect())
        .unwrap_or_default();
    subfolders.sort_by_key(|path| sort_key(path));
    for subfolder in subfolders {
        let files = stencils_in(&subfolder);
        if !files.is_empty() {
            found.folders.push(Folder { name: subfolder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(), files });
        }
    }
    // keep the menu a size it can be shown in; what is left out is counted
    let mut room = MAX_LISTED;
    let mut left_out = 0;
    let mut cut = |files: &mut Vec<PathBuf>| {
        if files.len() > room {
            left_out += files.len() - room;
            files.truncate(room);
        }
        room -= files.len();
    };
    cut(&mut found.root);
    for folder in &mut found.folders {
        cut(&mut folder.files);
    }
    found.folders.retain(|folder| !folder.files.is_empty());
    found.left_out = left_out;
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lc-myshapes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp folder");
        dir
    }

    fn names(files: &[PathBuf]) -> Vec<String> {
        files.iter().map(|path| path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()).collect()
    }

    #[test]
    fn stencils_are_listed_by_name_one_folder_down_and_nothing_else() {
        let dir = temp("list");
        for file in ["b.vssx", "A.VSSX", "old.vss", "notes.txt", "drawing.vsdx", ".hidden.vssx", "desktop.ini"] {
            std::fs::write(dir.join(file), b"x").expect("file");
        }
        // a stencil that is empty is still listed (Visio keeps an empty Favorites stencil there)
        std::fs::write(dir.join("Favorites.vssx"), []).expect("file");
        std::fs::create_dir_all(dir.join("Network").join("deeper")).expect("folder");
        std::fs::write(dir.join("Network").join("rack.vssx"), b"x").expect("file");
        std::fs::write(dir.join("Network").join("deeper").join("too-deep.vssx"), b"x").expect("file");
        std::fs::create_dir_all(dir.join("Empty folder")).expect("folder");
        std::fs::create_dir_all(dir.join("_private")).expect("folder");
        std::fs::write(dir.join("_private").join("folder.ico"), b"x").expect("file");

        let found = scan(Some(&dir));
        assert_eq!(names(&found.root), ["A.VSSX", "b.vssx", "Favorites.vssx", "old.vss"]);
        assert_eq!(found.folders.len(), 1, "a folder without a stencil is left out: {found:?}");
        assert_eq!(found.folders[0].name, "Network");
        assert_eq!(names(&found.folders[0].files), ["rack.vssx"], "nothing below the first level");
        assert_eq!(found.left_out, 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_folder_that_is_not_there_or_not_a_folder_gives_an_empty_list() {
        assert!(scan(None).is_empty());
        let dir = temp("gone");
        assert!(scan(Some(&dir.join("missing"))).is_empty());
        let file = dir.join("a-file.vssx");
        std::fs::write(&file, b"x").expect("file");
        assert!(scan(Some(&file)).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_very_long_list_is_cut_and_the_cut_is_counted() {
        let dir = temp("many");
        for number in 0..(MAX_LISTED + 7) {
            std::fs::write(dir.join(format!("s{number:04}.vssx")), b"x").expect("file");
        }
        let found = scan(Some(&dir));
        assert_eq!(found.root.len(), MAX_LISTED);
        assert_eq!(found.left_out, 7);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_endings_of_stencils_are_told_apart_from_other_files() {
        for yes in ["a.vssx", "a.VSSX", "a.vssm", "a.vss", "a.vsx"] {
            assert!(is_stencil(Path::new(yes)), "{yes}");
        }
        for no in ["a.vsdx", "a.vstx", "a.txt", "vssx", "a"] {
            assert!(!is_stencil(Path::new(no)), "{no}");
        }
    }
}
