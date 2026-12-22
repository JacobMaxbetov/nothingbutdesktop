//! Bounded home-directory file search for the Super menu.
//!
//! The walk runs on a worker thread (see `Shell::search_files`) with hard
//! limits on depth and visited entries so a huge home directory can never
//! stall the shell. Hidden directories and well-known build/cache trees are
//! skipped.

use std::path::{Path, PathBuf};

use nbd_ui::widgets::LauncherItem;

/// A file search result. Plain data so it can cross the worker thread
/// boundary; the main thread turns it into a `LauncherItem` with an icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHit {
    pub path: PathBuf,
    pub name: String,
    pub parent: String,
}

const MAX_DEPTH: usize = 4;
const MAX_VISITED: usize = 20_000;
const MAX_RESULTS: usize = 10;

const SKIP_DIRS: &[&str] = &["node_modules", "target", "__pycache__", "venv", ".venv"];

/// Directories searched for files. The home directory covers the XDG user
/// directories; hidden trees are skipped during the walk.
pub fn search_roots() -> Vec<PathBuf> {
    match std::env::var_os("HOME").map(PathBuf::from) {
        Some(home) => vec![home],
        None => Vec::new(),
    }
}

/// Searches the home directory for file names containing `query`.
/// Queries shorter than two characters return nothing.
pub fn search(query: &str) -> Vec<FileHit> {
    let query = query.trim().to_lowercase();
    if query.chars().count() < 2 {
        return Vec::new();
    }
    let mut results = Vec::new();
    let mut visited = 0usize;
    for root in search_roots() {
        walk(&root, 0, &query, &mut visited, &mut results);
        if results.len() >= MAX_RESULTS {
            break;
        }
    }
    results
}

fn walk(dir: &Path, depth: usize, query: &str, visited: &mut usize, results: &mut Vec<FileHit>) {
    if depth > MAX_DEPTH || *visited >= MAX_VISITED || results.len() >= MAX_RESULTS {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if *visited >= MAX_VISITED || results.len() >= MAX_RESULTS {
            return;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        *visited += 1;
        let path = entry.path();
        if file_type.is_dir() {
            if SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            walk(&path, depth + 1, query, visited, results);
        } else if file_type.is_file() && name.to_lowercase().contains(query) {
            results.push(FileHit {
                parent: path
                    .parent()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
                path,
                name,
            });
        }
    }
}

/// Builds a launcher row for a file hit. Must run on the main thread
/// because it creates a GObject icon.
pub fn to_item(hit: &FileHit) -> LauncherItem {
    let icon = content_icon(&hit.path);
    LauncherItem::file(
        hit.path.display().to_string(),
        hit.name.clone(),
        hit.parent.clone(),
        icon,
    )
}

fn content_icon(path: &Path) -> Option<gio::Icon> {
    let (content_type, _uncertain) = gio::content_type_guess(Some(path), None);
    if content_type.is_empty() {
        return None;
    }
    Some(gio::content_type_get_icon(&content_type))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_tree(name: &str) -> PathBuf {
        let base =
            std::env::temp_dir().join(format!("nbd-filesearch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("docs")).unwrap();
        std::fs::create_dir_all(base.join("node_modules")).unwrap();
        std::fs::create_dir_all(base.join(".hidden")).unwrap();
        std::fs::write(base.join("docs").join("report-2026.txt"), "x").unwrap();
        std::fs::write(base.join("notes.md"), "x").unwrap();
        std::fs::write(base.join("node_modules").join("report-skip.txt"), "x").unwrap();
        std::fs::write(base.join(".hidden").join("report-hidden.txt"), "x").unwrap();
        base
    }

    #[test]
    fn finds_matching_files_and_skips_ignored_trees() {
        let root = temp_tree("match");
        let mut results = Vec::new();
        let mut visited = 0;
        walk(&root, 0, "report", &mut visited, &mut results);
        let names: Vec<&str> = results.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["report-2026.txt"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn short_queries_are_ignored() {
        assert!(search("").is_empty());
        assert!(search("a").is_empty());
    }

    #[test]
    fn results_carry_paths_and_file_icons() {
        let root = temp_tree("icons");
        let mut results = Vec::new();
        let mut visited = 0;
        walk(&root, 0, "notes", &mut visited, &mut results);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].path, root.join("notes.md"));
        let item = to_item(&results[0]);
        assert_eq!(item.id, root.join("notes.md").display().to_string());
        assert!(item.icon.is_some());
        let _ = std::fs::remove_dir_all(root);
    }
}
