//! The Small bar: one row of often-used expressions kept in a readable text file under the
//! user's data directory, added by dragging a canvas selection onto the bar and inserted by
//! clicking an entry.
//!
//! The file is one LaTeX expression per line, so it can be edited or shared by hand:
//!
//! ```text
//! # mathtype-rs 小条 v1
//! \frac{a}{b}
//! x^2
//! ```
//!
//! The default location follows the formula library's convention:
//! `%APPDATA%\mathtype-rs\small-bar.txt` on Windows, and on other systems
//! `$XDG_DATA_HOME/mathtype-rs/small-bar.txt`, falling back to
//! `~/.local/share/mathtype-rs/small-bar.txt`.

use crate::i18n::{Text, t};
use std::path::PathBuf;

/// One expression on the bar: the LaTeX it round-trips through and the tree it draws and
/// inserts as.
#[derive(Clone, Debug, PartialEq)]
pub struct SmallBarEntry {
    pub latex: String,
    pub math: mt_core::Math,
}

/// The expressions of the Small bar, plus where they are saved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SmallBar {
    /// The expressions, in the order the bar shows them.
    pub entries: Vec<SmallBarEntry>,
    /// The file the bar is read from and written back to.
    pub path: PathBuf,
}

/// What reading the bar file found besides the entries themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadReport {
    /// One-based line numbers whose content did not parse as LaTeX.
    pub skipped: Vec<usize>,
    /// Why the file could not be read, when it exists but is unreadable.
    pub error: Option<String>,
}

impl LoadReport {
    /// The line the status bar shows, or nothing when the file was read cleanly.
    pub fn message(&self) -> Option<String> {
        if let Some(error) = &self.error {
            return Some(t!(Text::SmallBarUnreadable, error = error));
        }
        if self.skipped.is_empty() {
            return None;
        }
        let lines: Vec<String> = self.skipped.iter().map(usize::to_string).collect();
        Some(t!(
            Text::SmallBarSkipped,
            count = self.skipped.len(),
            lines = lines.join(t!(Text::SepList))
        ))
    }
}

impl SmallBar {
    /// The default bar location, beside the formula library in the user's data directory.
    pub fn default_path() -> PathBuf {
        crate::library::default_path().with_file_name("small-bar.txt")
    }

    /// Read the default bar; a missing file starts an empty one.
    pub fn load_default() -> (Self, LoadReport) {
        Self::load(Self::default_path())
    }

    /// Read the bar in `path`; a missing file starts an empty bar bound to that path.
    pub fn load(path: impl Into<PathBuf>) -> (Self, LoadReport) {
        let path = path.into();
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return (
                    Self {
                        entries: Vec::new(),
                        path,
                    },
                    LoadReport::default(),
                );
            }
            Err(error) => {
                return (
                    Self {
                        entries: Vec::new(),
                        path: path.clone(),
                    },
                    LoadReport {
                        skipped: Vec::new(),
                        error: Some(format!("{}: {error}", path.display())),
                    },
                );
            }
        };
        let text = String::from_utf8_lossy(&bytes);
        let (entries, skipped) = parse(&text);
        (
            Self { entries, path },
            LoadReport {
                skipped,
                error: None,
            },
        )
    }

    /// Append `math` as the bar's last entry. The tree is canonicalised through LaTeX so the
    /// entry in memory is the one a reload produces.
    pub fn add(&mut self, math: &mt_core::Math) {
        let latex = mt_tex::to_latex(math).value;
        if latex.trim().is_empty() {
            return;
        }
        let math = mt_tex::parse(&latex).unwrap_or_else(|_| math.clone());
        self.entries.push(SmallBarEntry { latex, math });
    }

    /// Write the bar back to its file, creating the directory when needed.
    pub fn save(&self) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        }
        std::fs::write(&self.path, to_text(&self.entries))
            .map_err(|error| format!("{}: {error}", self.path.display()))
    }
}

/// Read the entries of a bar file.
///
/// A line must be one LaTeX expression; blank lines and lines starting with `#` or `;` are
/// skipped. Lines that do not parse are skipped and reported by their one-based line number.
pub fn parse(text: &str) -> (Vec<SmallBarEntry>, Vec<usize>) {
    let mut entries = Vec::new();
    let mut skipped = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        match mt_tex::parse(trimmed) {
            Ok(math) => entries.push(SmallBarEntry {
                latex: trimmed.to_owned(),
                math,
            }),
            Err(_) => skipped.push(line),
        }
    }
    (entries, skipped)
}

/// Write entries in the bar file format.
pub fn to_text(entries: &[SmallBarEntry]) -> String {
    let mut out = String::from("# mathtype-rs 小条 v1\n");
    for entry in entries {
        out.push_str(&entry.latex);
        out.push('\n');
    }
    out
}

/// Insert a bar entry into `editor` at the caret, as the tree it was saved as.
pub fn insert_entry(editor: &mut mt_edit::Editor, entry: &SmallBarEntry) {
    editor.insert_node(entry.math.body.clone());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn math(latex: &str) -> mt_core::Math {
        mt_tex::parse(latex).expect("the test's LaTeX parses")
    }

    fn empty_bar() -> SmallBar {
        SmallBar {
            entries: Vec::new(),
            path: PathBuf::new(),
        }
    }

    #[test]
    fn entries_round_trip_through_the_file_format() {
        let mut bar = empty_bar();
        bar.add(&math("\\frac{a}{b}"));
        bar.add(&math("x_{1}^{2} + \\sum_{i=1}^{n} i"));
        let text = to_text(&bar.entries);
        let (entries, skipped) = parse(&text);
        assert!(skipped.is_empty(), "the bar's own output parses cleanly");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].latex, "\\frac{a}{b}");
        assert_eq!(
            mt_tex::to_latex(&entries[1].math),
            mt_tex::to_latex(&bar.entries[1].math)
        );
    }

    #[test]
    fn a_missing_file_starts_an_empty_bar_without_a_message() {
        let missing = std::env::temp_dir().join("mathtype-rs-small-bar-missing-3184.txt");
        let (bar, report) = SmallBar::load(&missing);
        assert!(bar.entries.is_empty());
        assert_eq!(bar.path, missing);
        assert_eq!(report.message(), None);
    }

    #[test]
    fn an_unreadable_file_starts_empty_and_reports_it() {
        // A regular file where the bar's parent directory should be makes the read fail with
        // something other than "missing", the case that must be reported.
        let blocker = std::env::temp_dir().join("mathtype-rs-small-bar-blocker-3184");
        std::fs::write(&blocker, b"x").expect("write the blocker file");
        let (bar, report) = SmallBar::load(blocker.join("small-bar.txt"));
        assert!(bar.entries.is_empty());
        let message = report.message().expect("an unreadable file is reported");
        assert!(message.contains("小条无法读取"), "{message}");
        std::fs::remove_file(&blocker).ok();
    }

    #[test]
    fn unreadable_lines_are_skipped_with_their_line_numbers() {
        let text = "# 小条\n\n\\frac{a}{b}\n\\frac{a\nx^2\n";
        let (entries, skipped) = parse(text);
        assert_eq!(entries.len(), 2, "the two valid lines survive");
        assert_eq!(skipped, vec![4], "the unfinished fraction is line 4");
        let report = LoadReport {
            skipped,
            error: None,
        };
        let message = report.message().expect("a skipped line is reported");
        assert!(
            message.contains('4'),
            "the message names the line: {message}"
        );
    }

    #[test]
    fn comments_and_blank_lines_are_ignored() {
        let (entries, skipped) = parse("# comment\n\n; another\nx\n");
        assert_eq!(entries.len(), 1);
        assert!(skipped.is_empty());
    }

    #[test]
    fn an_empty_expression_is_not_added() {
        let mut bar = empty_bar();
        bar.add(&mt_core::Math::default());
        assert!(bar.entries.is_empty());
    }

    #[test]
    fn adding_appends_in_order() {
        let mut bar = empty_bar();
        bar.add(&math("a"));
        bar.add(&math("b"));
        assert_eq!(bar.entries.len(), 2);
        assert_eq!(bar.entries[0].latex, "a");
        assert_eq!(bar.entries[1].latex, "b");
    }

    #[test]
    fn saving_creates_directories_and_reads_back() {
        let dir = std::env::temp_dir().join("mathtype-rs-small-bar-save-3184");
        let path = dir.join("nested").join("small-bar.txt");
        let mut bar = SmallBar {
            entries: Vec::new(),
            path: path.clone(),
        };
        bar.add(&math("a+b"));
        bar.save().expect("saving creates the directories");
        let (reloaded, report) = SmallBar::load(&path);
        assert_eq!(report.message(), None);
        assert_eq!(reloaded.entries, bar.entries);
        let read = std::fs::read_to_string(&path).expect("the file is readable by hand");
        assert!(read.starts_with("# mathtype-rs 小条 v1\n"));
        std::fs::remove_dir_all(&dir).ok();
    }

    fn frac_count(math: &mt_core::Math) -> usize {
        let mut count = 0;
        math.body.walk(&mut |node| {
            count += usize::from(matches!(node, mt_core::Node::Frac(_)));
        });
        count
    }

    #[test]
    fn entries_insert_at_the_caret() {
        let mut editor = mt_edit::Editor::new();
        let mut bar = empty_bar();
        bar.add(&math("\\frac{a}{b}"));
        insert_entry(&mut editor, &bar.entries[0]);
        assert_eq!(
            frac_count(editor.math()),
            1,
            "the first insert lands at the caret: {:?}",
            editor.math().body
        );
        insert_entry(&mut editor, &bar.entries[0]);
        assert_eq!(
            frac_count(editor.math()),
            2,
            "the second insert appends at the caret: {:?}",
            editor.math().body
        );
    }
}
