//! The equation files worked on most recently, listed at the bottom of the File menu.
//!
//! The list is a text file beside the formula library, one path per line, most recently used
//! first. It is a convenience rather than a document: a list that cannot be read starts empty and
//! a list that cannot be written loses only itself.

use crate::i18n::{Text, t};
use std::path::{Path, PathBuf};

/// How many files the menu lists, the same count MathType shows (manual 6.9, 8.3.1).
pub const LIMIT: usize = 4;

#[derive(Clone, Debug, Default)]
pub struct Recent {
    /// File the list is read from and written back to.
    pub path: PathBuf,
    /// Paths, most recently used first.
    files: Vec<PathBuf>,
}

impl Recent {
    /// The list stored beside the formula library, in the user's data directory.
    pub fn load_default() -> Self {
        Self::load(crate::library::default_path().with_file_name("recent.txt"))
    }

    /// Read the list at `path`. A missing or unreadable list starts empty.
    pub fn load(path: PathBuf) -> Self {
        let files = std::fs::read_to_string(&path)
            .map(|text| parse(&text))
            .unwrap_or_default();
        Self { path, files }
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// Move `path` to the front, forgetting the oldest entries beyond the limit.
    pub fn record(&mut self, path: &Path) {
        self.files.retain(|kept| kept != path);
        self.files.insert(0, path.to_path_buf());
        self.files.truncate(LIMIT);
        self.store();
    }

    /// Drop `path` from the list, reporting whether it was there. The file itself is untouched.
    pub fn remove(&mut self, path: &Path) -> bool {
        let listed = self.files.len();
        self.files.retain(|kept| kept != path);
        let removed = self.files.len() != listed;
        if removed {
            self.store();
        }
        removed
    }

    /// Write the list back. A failure costs the list at the next start, which is not worth a
    /// dialog in the middle of editing.
    fn store(&self) {
        // A list with nowhere to go, which a test's list has, writes nothing.
        if self.path.as_os_str().is_empty() {
            return;
        }
        if let Some(parent) = self.path.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                eprintln!("{}", t!(Text::RecentWriteFailed, error = error));
                return;
            }
        }
        let mut text = String::new();
        for path in &self.files {
            text.push_str(&path.to_string_lossy());
            text.push('\n');
        }
        if let Err(error) = std::fs::write(&self.path, text) {
            eprintln!("{}", t!(Text::RecentWriteFailed, error = error));
        }
    }
}

/// The paths a list file holds, oldest dropped beyond the limit.
fn parse(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .take(LIMIT)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("mathtype-rs-recent-tests");
        std::fs::create_dir_all(&dir).expect("scratch directory");
        dir.join(name)
    }

    #[test]
    fn recording_puts_the_file_in_front_and_keeps_it_once() {
        let mut recent = Recent::load(scratch("front.txt"));
        recent.record(Path::new("/tmp/a.bin"));
        recent.record(Path::new("/tmp/b.bin"));
        recent.record(Path::new("/tmp/a.bin"));
        assert_eq!(
            recent.files(),
            [PathBuf::from("/tmp/a.bin"), PathBuf::from("/tmp/b.bin")]
        );
    }

    #[test]
    fn recording_keeps_four_files() {
        let mut recent = Recent::load(scratch("limit.txt"));
        for name in ["a", "b", "c", "d", "e"] {
            recent.record(Path::new(&format!("/tmp/{name}.bin")));
        }
        assert_eq!(recent.files().len(), LIMIT);
        assert_eq!(recent.files()[0], PathBuf::from("/tmp/e.bin"));
        assert_eq!(recent.files()[3], PathBuf::from("/tmp/b.bin"));
    }

    #[test]
    fn the_list_survives_a_restart() {
        let path = scratch("restart.txt");
        let mut recent = Recent::load(path.clone());
        recent.record(Path::new("/tmp/x.bin"));
        recent.record(Path::new("/tmp/y.bin"));
        assert_eq!(
            Recent::load(path).files(),
            [PathBuf::from("/tmp/y.bin"), PathBuf::from("/tmp/x.bin")]
        );
    }

    #[test]
    fn removing_reports_whether_the_file_was_listed() {
        let path = scratch("remove.txt");
        let mut recent = Recent::load(path.clone());
        recent.record(Path::new("/tmp/kept.bin"));
        assert!(!recent.remove(Path::new("/tmp/missing.bin")));
        assert!(recent.remove(Path::new("/tmp/kept.bin")));
        assert!(Recent::load(path).files().is_empty());
    }

    #[test]
    fn an_unreadable_list_starts_empty() {
        let recent = Recent::load(scratch("no-such-directory/list.txt"));
        assert!(recent.files().is_empty());
    }

    #[test]
    fn blank_lines_are_skipped_and_the_oldest_dropped() {
        let files = parse("\n/tmp/a\n\n/tmp/b\n/tmp/c\n/tmp/d\n/tmp/e\n");
        assert_eq!(files.len(), LIMIT);
        assert_eq!(files[0], PathBuf::from("/tmp/a"));
        assert_eq!(files[3], PathBuf::from("/tmp/d"));
    }
}
