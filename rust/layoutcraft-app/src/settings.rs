//! Where the app keeps its own state: the opened stencils, the recent drawings and the chosen palette (one small text file each).
//!
//! Normally that is a per-user folder: `%APPDATA%\LayoutCraft` on Windows, else `$XDG_CONFIG_HOME/LayoutCraft` or `~/.config/LayoutCraft`.
//! Portable mode: when a file named `portable.txt` sits beside the program (the portable Windows zip ships one), the state goes into a
//! `LayoutCraftData` folder beside the program instead, so the whole folder can be carried to another machine and nothing is written to the
//! per-user folder. When that folder cannot be created or written (a read-only drive, for example), the app falls back to the per-user folder
//! and says so in the status line (`Place::notice`). The choice is made once per run.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The file beside the program that switches portable mode on.
pub(crate) const MARKER: &str = "portable.txt";
/// The folder beside the program that holds the state in portable mode.
pub(crate) const DATA_FOLDER: &str = "LayoutCraftData";

/// The folder chosen for the state, and what the user has to be told about the choice.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Place {
    /// `None`: no folder could be found; nothing is remembered between runs.
    pub folder: Option<PathBuf>,
    pub notice: Option<String>,
}

/// The choice for a program in `program_dir`, with `per_user` as the normal folder.
pub(crate) fn choose(program_dir: Option<&Path>, per_user: Option<PathBuf>) -> Place {
    let Some(program_dir) = program_dir.filter(|dir| dir.join(MARKER).is_file()) else {
        return Place { folder: per_user, notice: None };
    };
    let data = program_dir.join(DATA_FOLDER);
    match check_writable(&data) {
        Ok(()) => Place { folder: Some(data), notice: None },
        Err(error) => {
            let instead = match &per_user {
                Some(folder) => format!("settings are kept in {} instead", folder.display()),
                None => "settings are not kept".to_string(),
            };
            let notice = format!("Portable mode: {} cannot be written ({error}); {instead}.", data.display());
            Place { folder: per_user, notice: Some(notice) }
        }
    }
}

/// Create `dir` if needed and write (then remove) a small file in it: the only reliable test, as permissions and ACLs say too little.
fn check_writable(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let probe = dir.join(".layoutcraft-write-check");
    std::fs::write(&probe, b"")?;
    std::fs::remove_file(&probe)
}

/// The per-user folder (see the module comment).
fn per_user_folder() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config").into_os_string()))?;
    Some(PathBuf::from(base).join("LayoutCraft"))
}

/// The choice of this run.
pub(crate) fn place() -> &'static Place {
    static PLACE: OnceLock<Place> = OnceLock::new();
    PLACE.get_or_init(|| {
        let program = std::env::current_exe().ok();
        choose(program.as_deref().and_then(Path::parent), per_user_folder())
    })
}

/// The state file `name` (for example `recent.txt`) in the chosen folder.
pub(crate) fn file(name: &str) -> Option<PathBuf> {
    place().folder.as_ref().map(|folder| folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh scratch folder with a program folder and a per-user folder in it.
    fn scratch(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("layoutcraft-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let program = root.join("program");
        std::fs::create_dir_all(&program).unwrap();
        (root.clone(), program, root.join("per-user"))
    }

    #[test]
    fn without_the_marker_the_state_stays_out_of_the_program_folder() {
        let (root, program, per_user) = scratch("normal");
        let place = choose(Some(&program), Some(per_user.clone()));
        assert_eq!(place.folder, Some(per_user));
        assert!(place.notice.is_none());
        assert!(!program.join(DATA_FOLDER).exists(), "nothing is created beside the program");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn with_the_marker_the_state_is_inside_the_program_folder() {
        let (root, program, per_user) = scratch("portable");
        std::fs::write(program.join(MARKER), "portable").unwrap();
        let place = choose(Some(&program), Some(per_user.clone()));
        let folder = place.folder.clone().unwrap();
        assert!(folder.starts_with(&program) && folder.is_dir());
        assert!(place.notice.is_none());
        assert!(!per_user.exists(), "the per-user folder is not touched");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "the write check leaves nothing behind");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_data_folder_that_cannot_be_written_falls_back_and_says_so() {
        let (root, program, per_user) = scratch("blocked");
        std::fs::write(program.join(MARKER), "portable").unwrap();
        // a file where the folder should be: creating the folder fails on every platform
        std::fs::write(program.join(DATA_FOLDER), "in the way").unwrap();
        let place = choose(Some(&program), Some(per_user.clone()));
        assert_eq!(place.folder, Some(per_user));
        assert!(place.notice.as_deref().is_some_and(|notice| notice.contains(DATA_FOLDER)));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
