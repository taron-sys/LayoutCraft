//! Leftovers of interrupted saves. Every save writes a hidden staging file beside its target and renames it over the target
//! (`craft_atomic::atomic_write`); a crash or power loss between the two leaves the staging file (`.<name>.<pid>-<n>.craft_tmp`) behind.
//! The app removes such files from the folder of a drawing it opens and from its settings folder at start.
//!
//! The name of a staging file does not say which program made it, so other programs that use craft-atomic leave files of the same form.
//! Only files older than `MIN_AGE` are removed: no save, of this app or another, is still writing a file it has not touched for that long.
//! Subfolders are not searched, symbolic links are not followed.
use std::path::Path;
use std::time::Duration;

/// How old a staging file must be before it counts as left over.
pub(crate) const MIN_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// Remove the left-over staging files of `dir`, off the UI thread (a network folder can be slow to list). Failures are ignored: a
/// folder that cannot be listed or a file that cannot be removed only keeps a hidden file.
pub(crate) fn sweep_in_background(dir: &Path) {
    let dir = dir.to_path_buf();
    let _ = std::thread::Builder::new().name("staging-sweep".to_string()).spawn(move || {
        let _ = craft_atomic::sweep_temp_files(&dir, MIN_AGE);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn only_old_staging_files_are_removed() {
        let dir = std::env::temp_dir().join(format!("layoutcraft-staging-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let aged = |name: &str, age: Duration| {
            let path = dir.join(name);
            std::fs::write(&path, b"x").unwrap();
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::now() - age).unwrap();
            path
        };
        // named the way a save of drawing.vsdx names its staging file
        let old_staging = aged(&craft_atomic::temp_name("drawing.vsdx"), MIN_AGE * 2);
        let new_staging = aged(&craft_atomic::temp_name("drawing.vsdx"), Duration::from_secs(60));
        let old_drawing = aged("drawing.vsdx", MIN_AGE * 2);
        assert_eq!(craft_atomic::sweep_temp_files(&dir, MIN_AGE).unwrap(), 1);
        assert!(!old_staging.exists(), "a staging file older than MIN_AGE is left over");
        assert!(new_staging.exists(), "a recent staging file may belong to a save that is still running");
        assert!(old_drawing.exists(), "other files are never touched");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
