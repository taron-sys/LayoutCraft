//! Templates for File > New from template: which files there are, and the search over their names.
//!
//! Source 1 is a folder the user chooses (remembered between runs); the usual Office template folders are looked at too. Only the file
//! names are read here; the template is read when it is used and is never written.
use std::path::{Path, PathBuf};

/// How deep below a folder templates are looked for, and how many are listed at most (a folder with a whole disk in it stays usable).
const DEPTH: usize = 3;
const LIMIT: usize = 500;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TemplateEntry {
    /// The file name without its extension, as shown.
    pub name: String,
    pub path: PathBuf,
}

/// The folders Office programs keep personal templates in, when they exist.
pub(crate) fn usual_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Some(profile) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        folders.push(PathBuf::from(profile).join("Documents").join("Custom Office Templates"));
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        folders.push(PathBuf::from(appdata).join("Microsoft").join("Templates"));
    }
    folders.into_iter().filter(|folder| folder.is_dir()).collect()
}

/// The folder chosen last time, if it is still there.
pub(crate) fn remembered_folder() -> Option<String> {
    let text = crate::settings::read_text("template-folder.txt")?;
    let line = text.lines().next()?.trim().to_string();
    (!line.is_empty()).then_some(line)
}

pub(crate) fn remember_folder(folder: &str) {
    let _ = crate::settings::write_text("template-folder.txt", &format!("{}\n", folder.trim()));
}

/// Whether new drawings from the built-in templates use A4 paper (else US Letter), from `template-a4.txt`.
pub(crate) fn builtin_paper_a4() -> bool {
    if cfg!(test) {
        return false;
    }
    crate::settings::read_text("template-a4.txt").is_some_and(|text| text.trim() == "a4")
}

pub(crate) fn remember_builtin_paper_a4(a4: bool) {
    if cfg!(test) {
        return;
    }
    let _ = crate::settings::write_text("template-a4.txt", if a4 { "a4" } else { "letter" });
}

fn is_template(path: &Path) -> bool {
    path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| extension.eq_ignore_ascii_case("vstx"))
}

fn walk(folder: &Path, depth: usize, found: &mut Vec<TemplateEntry>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if found.len() >= LIMIT {
            return;
        }
        if path.is_dir() {
            if depth < DEPTH {
                walk(&path, depth + 1, found);
            }
        } else if is_template(&path) {
            let name = path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
            found.push(TemplateEntry { name, path });
        }
    }
}

/// The templates under `folders` whose name contains `query` (any case, empty: all), ordered by name.
pub(crate) fn find(folders: &[PathBuf], query: &str) -> Vec<TemplateEntry> {
    let mut found = Vec::new();
    for folder in folders {
        walk(folder, 0, &mut found);
    }
    let query = query.trim().to_lowercase();
    found.retain(|entry| query.is_empty() || entry.name.to_lowercase().contains(&query));
    found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.path.cmp(&b.path)));
    found.dedup_by(|a, b| a.path == b.path);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_found_below_a_folder_and_searched_by_name() {
        let root = std::env::temp_dir().join(format!("lc-templates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("network")).unwrap();
        for file in ["Basic flowchart.vstx", "network/Network diagram.VSTX", "notes.txt", "network/stencil.vssx"] {
            std::fs::write(root.join(file), b"x").unwrap();
        }
        let all = find(&[root.clone()], "");
        assert_eq!(all.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Basic flowchart", "Network diagram"], "only templates, ordered by name");
        let hit = find(&[root.clone()], "  NETWORK ");
        assert_eq!(hit.len(), 1);
        assert!(hit[0].path.ends_with("Network diagram.VSTX"));
        assert!(find(&[root.clone()], "nothing like it").is_empty());
        // the same folder given twice lists each file once
        assert_eq!(find(&[root.clone(), root.clone()], "").len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }
}
