//! Bounded home-directory file search for the Super menu.
//!
//! The walk runs on a worker thread (see `Shell::search_files`) with hard
//! limits on depth and visited entries so a huge home directory can never
//! stall the shell. Every new query cancels the previous walk through a
//! shared generation token, and candidates are ranked before the best few
//! are returned. Hidden directories and well-known build/cache trees are
//! skipped.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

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
/// Candidate files kept before ranking. Ranking after the walk needs more
/// than the final result count, otherwise the first 10 found win.
const MAX_CANDIDATES: usize = 200;
const MAX_RESULTS: usize = 10;

const SKIP_DIRS: &[&str] = &["node_modules", "target", "__pycache__", "venv", ".venv"];

/// Hands out generation tokens for file searches. Creating a new guard
/// cancels every older one.
#[derive(Clone, Debug, Default)]
pub struct CancelToken {
    generation: Arc<AtomicU64>,
}

impl CancelToken {
    /// Starts a new search, cancelling the previous one.
    pub fn next(&self) -> SearchGuard {
        let id = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        SearchGuard {
            generation: self.generation.clone(),
            id,
        }
    }
}

/// A cancellation check for one search.
#[derive(Clone, Debug)]
pub struct SearchGuard {
    generation: Arc<AtomicU64>,
    id: u64,
}

impl SearchGuard {
    /// True once a newer search has started.
    pub fn is_cancelled(&self) -> bool {
        self.generation.load(Ordering::Relaxed) != self.id
    }
}

/// Directories searched for files. The home directory covers the XDG user
/// directories; hidden trees are skipped during the walk.
pub fn search_roots() -> Vec<PathBuf> {
    match std::env::var_os("HOME").map(PathBuf::from) {
        Some(home) => vec![home],
        None => Vec::new(),
    }
}

/// Searches the home directory for file names containing `query`, stopping
/// as soon as `guard` is cancelled. Queries shorter than two characters
/// return nothing.
pub fn search(query: &str, guard: &SearchGuard) -> Vec<FileHit> {
    let query = query.trim().to_lowercase();
    if query.chars().count() < 2 {
        return Vec::new();
    }
    let mut results = Vec::new();
    let mut visited = 0usize;
    for root in search_roots() {
        walk(&root, 0, &query, guard, &mut visited, &mut results);
        if guard.is_cancelled() || results.len() >= MAX_CANDIDATES {
            break;
        }
    }
    rank(&query, results)
}

fn walk(
    dir: &Path,
    depth: usize,
    query: &str,
    guard: &SearchGuard,
    visited: &mut usize,
    results: &mut Vec<FileHit>,
) {
    if guard.is_cancelled()
        || depth > MAX_DEPTH
        || *visited >= MAX_VISITED
        || results.len() >= MAX_CANDIDATES
    {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if guard.is_cancelled() || *visited >= MAX_VISITED || results.len() >= MAX_CANDIDATES {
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
            walk(&path, depth + 1, query, guard, visited, results);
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

/// Sorts candidates by match quality (exact name, prefix, earlier and
/// shorter substring matches), then by path length, and keeps the best.
fn rank(query: &str, mut hits: Vec<FileHit>) -> Vec<FileHit> {
    hits.sort_by(|a, b| {
        score(query, &b.name)
            .cmp(&score(query, &a.name))
            .then(a.path.as_os_str().len().cmp(&b.path.as_os_str().len()))
            .then(a.name.cmp(&b.name))
    });
    hits.truncate(MAX_RESULTS);
    hits
}

/// 0 means no match; higher is better.
fn score(query: &str, name: &str) -> i32 {
    let name = name.to_lowercase();
    if name == *query {
        100
    } else if name.starts_with(query) {
        80 - name.len().min(40) as i32
    } else if let Some(position) = name.find(query) {
        50 - position.min(30) as i32 - name.len().min(19) as i32
    } else {
        0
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

    fn guard() -> SearchGuard {
        CancelToken::default().next()
    }

    #[test]
    fn finds_matching_files_and_skips_ignored_trees() {
        let root = temp_tree("match");
        let mut results = Vec::new();
        let mut visited = 0;
        walk(&root, 0, "report", &guard(), &mut visited, &mut results);
        let names: Vec<&str> = results.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["report-2026.txt"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn short_queries_are_ignored() {
        assert!(search("", &guard()).is_empty());
        assert!(search("a", &guard()).is_empty());
    }

    #[test]
    fn results_carry_paths_and_file_icons() {
        let root = temp_tree("icons");
        let mut results = Vec::new();
        let mut visited = 0;
        walk(&root, 0, "notes", &guard(), &mut visited, &mut results);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].path, root.join("notes.md"));
        let item = to_item(&results[0]);
        assert_eq!(item.id, root.join("notes.md").display().to_string());
        assert!(item.icon.is_some());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn newer_search_cancels_older_walks() {
        let token = CancelToken::default();
        let first = token.next();
        assert!(!first.is_cancelled());
        let second = token.next();
        assert!(first.is_cancelled());
        assert!(!second.is_cancelled());
        // Clones share the cancellation state.
        let clone = first.clone();
        assert!(clone.is_cancelled());
    }

    #[test]
    fn cancelled_search_returns_nothing() {
        let token = CancelToken::default();
        let stale = token.next();
        let _current = token.next();
        assert!(search("report", &stale).is_empty());
    }

    #[test]
    fn ranking_prefers_exact_then_prefix_then_substring() {
        let hit = |name: &str| FileHit {
            path: PathBuf::from(format!("/tmp/{name}")),
            name: name.to_string(),
            parent: "/tmp".into(),
        };
        let ranked = rank(
            "report",
            vec![
                hit("old-report-archive.txt"),
                hit("reporting.md"),
                hit("report.txt"),
            ],
        );
        let names: Vec<&str> = ranked.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["report.txt", "reporting.md", "old-report-archive.txt"]
        );
    }

    #[test]
    fn ranking_keeps_the_best_of_many_candidates() {
        let mut hits: Vec<FileHit> = (0..MAX_CANDIDATES)
            .map(|i| FileHit {
                path: PathBuf::from(format!("/tmp/archive/report-{i:03}.txt")),
                name: format!("report-{i:03}.txt"),
                parent: "/tmp/archive".into(),
            })
            .collect();
        hits.push(FileHit {
            path: PathBuf::from("/tmp/report"),
            name: "report".into(),
            parent: "/tmp".into(),
        });
        let ranked = rank("report", hits);
        assert_eq!(ranked.len(), MAX_RESULTS);
        assert_eq!(ranked[0].name, "report");
    }
}
