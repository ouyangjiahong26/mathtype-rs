//! The editor's saved preferences: the functions typing recognises, the workspace colours, the
//! clipboard formats, and where the equation preferences for new equations live.
//!
//! The file is plain text so it can be read and edited by hand, in the style of the formula
//! library and the style preset files:
//!
//! ```ini
//! [functions]
//! sin
//! cos
//!
//! [workspace]
//! background = #FFFFFF
//! spaces = #969696
//! alignment = #C80000
//! empty-slot = #008000
//! empty-slot-width = 1
//!
//! [clipboard]
//! mtef = true
//! html = true
//! latex = true
//! png = true
//!
//! [shortcuts]
//! zoom.200 = Ctrl+K
//! file.print = none
//! ```
//!
//! The `[shortcuts]` section lists only the entries whose keys differ from the factory ones,
//! under the IDs of [`crate::shortcuts`]; `none` leaves an entry without a key.
//!
//! Every section and key is optional. A missing file means the defaults, and a file that cannot
//! be parsed falls back to the defaults at the caller. The default location is beside the
//! formula library: `%APPDATA%\mathtype-rs\settings.txt` on Windows, and on other systems
//! `$XDG_DATA_HOME/mathtype-rs/settings.txt`, falling back to
//! `~/.local/share/mathtype-rs/settings.txt`.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::shortcuts::Keymap;

/// Longest function name the dialog accepts, as the manual sets for the Functions Recognized
/// dialog (8.4.12).
pub const MAX_FUNCTION_LEN: usize = 15;

/// Narrowest and widest empty-slot outline the workspace page accepts, in points.
pub const EMPTY_SLOT_WIDTH: std::ops::RangeInclusive<f32> = 0.5..=4.0;

/// The function names MathType recognises by factory default: the named operators the LaTeX
/// writer knows. Both sides read one table so a name the writer turns into a macro is also a
/// name typing sets in the function style.
pub fn factory_functions() -> Vec<String> {
    mt_tex::named_operators().map(str::to_owned).collect()
}

/// Why a settings file could not be read, with the line it happened on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsError {
    /// One-based line number, or zero when the problem is the whole file.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "line {}: {}", self.line, self.message)
        }
    }
}

impl std::error::Error for SettingsError {}

/// The colour and line-width preferences of the workspace (manual 6.9, 8.4.30).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Workspace {
    /// The canvas sheet's background.
    pub background: [u8; 3],
    /// The Show All marks over explicit spaces.
    pub spaces: [u8; 3],
    /// The Show All marks over alignment points.
    pub alignment: [u8; 3],
    /// The dotted outline of an empty argument slot.
    pub empty_slot: [u8; 3],
    /// Thickness of the empty-slot outline, in points.
    pub empty_slot_width: f32,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            background: [255, 255, 255],
            spaces: [150, 150, 150],
            alignment: [200, 0, 0],
            empty_slot: [0, 128, 0],
            empty_slot_width: 1.0,
        }
    }
}

/// The formats Cut and Copy write to the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipboardFormats {
    /// MathType's own stream, which pastes back into this editor losslessly.
    pub mtef: bool,
    /// HTML wrapping MathML and OMML, for browsers and word processors.
    pub html: bool,
    /// LaTeX source as plain text.
    pub latex: bool,
    /// A PNG bitmap fallback.
    pub png: bool,
}

impl Default for ClipboardFormats {
    fn default() -> Self {
        Self::all()
    }
}

impl ClipboardFormats {
    /// Every format, the behaviour before the preference existed.
    pub const fn all() -> Self {
        Self {
            mtef: true,
            html: true,
            latex: true,
            png: true,
        }
    }

    /// How many formats are selected.
    pub const fn count(self) -> usize {
        self.mtef as usize + self.html as usize + self.latex as usize + self.png as usize
    }
}

/// Everything the editor saves outside the equation: functions, workspace, clipboard and
/// shortcuts.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub functions: Vec<String>,
    pub workspace: Workspace,
    pub clipboard: ClipboardFormats,
    pub shortcuts: Keymap,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            functions: factory_functions(),
            workspace: Workspace::default(),
            clipboard: ClipboardFormats::default(),
            shortcuts: Keymap::factory(),
        }
    }
}

/// The settings file beside the formula library in the user's data directory.
pub fn default_path() -> PathBuf {
    crate::library::default_path().with_file_name("settings.txt")
}

/// The file the equation preferences for new equations are saved in, in the same directory.
pub fn new_equation_path() -> PathBuf {
    crate::library::default_path().with_file_name("new-equation.ini")
}

/// Check a name the Functions Recognized page is asked to add.
pub fn validate_function_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("函数名不能为空".to_owned());
    }
    let length = name.chars().count();
    if length > MAX_FUNCTION_LEN {
        return Err(format!(
            "函数名最多 {MAX_FUNCTION_LEN} 个字符，当前 {length} 个"
        ));
    }
    if !name.chars().all(char::is_alphabetic) {
        return Err("函数名只能由字母组成".to_owned());
    }
    Ok(())
}

impl Settings {
    /// Read the settings at `path`; a missing file gives the defaults.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, SettingsError> {
        let path = path.as_ref();
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => {
                return Err(SettingsError {
                    line: 0,
                    message: format!("{}: {error}", path.display()),
                });
            }
        };
        parse_settings(&text)
    }

    /// Write the settings to `path`. An empty path, which a test's settings carry, writes
    /// nothing.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        if path.as_os_str().is_empty() {
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        std::fs::write(path, self.to_text()).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Serialize in the section and key order [`parse_settings`] reads.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str("# mathtype-rs 设置：文本格式，编辑器改写这里。\n\n");
        out.push_str("[functions]\n");
        for name in &self.functions {
            out.push_str(name);
            out.push('\n');
        }
        out.push_str("\n[workspace]\n");
        out.push_str(&format!(
            "background = {}\n",
            color_text(self.workspace.background)
        ));
        out.push_str(&format!("spaces = {}\n", color_text(self.workspace.spaces)));
        out.push_str(&format!(
            "alignment = {}\n",
            color_text(self.workspace.alignment)
        ));
        out.push_str(&format!(
            "empty-slot = {}\n",
            color_text(self.workspace.empty_slot)
        ));
        out.push_str(&format!(
            "empty-slot-width = {}\n",
            self.workspace.empty_slot_width
        ));
        out.push_str("\n[clipboard]\n");
        out.push_str(&format!("mtef = {}\n", self.clipboard.mtef));
        out.push_str(&format!("html = {}\n", self.clipboard.html));
        out.push_str(&format!("latex = {}\n", self.clipboard.latex));
        out.push_str(&format!("png = {}\n", self.clipboard.png));
        out.push_str("\n[shortcuts]\n");
        out.push_str(&self.shortcuts.to_text());
        out
    }
}

fn color_text(color: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

/// Which section the reader is inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    None,
    Functions,
    Workspace,
    Clipboard,
    Shortcuts,
}

fn parse_settings(text: &str) -> Result<Settings, SettingsError> {
    let mut settings = Settings::default();
    let mut section = Section::None;
    let mut seen = Vec::new();
    let mut shortcuts = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(name) = trimmed
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            let name = name.trim();
            let next = match name {
                "functions" => Section::Functions,
                "workspace" => Section::Workspace,
                "clipboard" => Section::Clipboard,
                "shortcuts" => Section::Shortcuts,
                other => {
                    return Err(error(line, format!("unknown section [{other}]")));
                }
            };
            if seen.contains(&next) {
                return Err(error(line, format!("duplicate section [{name}]")));
            }
            seen.push(next);
            if next == Section::Functions {
                // An explicit list replaces the factory one, so an empty section is a choice.
                settings.functions.clear();
            }
            section = next;
            continue;
        }
        match section {
            Section::None => {
                return Err(error(line, format!("a key before any section: {trimmed}")));
            }
            Section::Functions => {
                if trimmed.contains('=') {
                    return Err(error(
                        line,
                        format!("function names are written one per line, without '=': {trimmed}"),
                    ));
                }
                if let Err(message) = validate_function_name(trimmed) {
                    return Err(error(line, message));
                }
                if settings.functions.iter().any(|name| name == trimmed) {
                    return Err(error(line, format!("duplicate function '{trimmed}'")));
                }
                settings.functions.push(trimmed.to_owned());
            }
            Section::Workspace => {
                let (key, value) = split_key(line, trimmed)?;
                match key {
                    "background" => settings.workspace.background = color(line, key, value)?,
                    "spaces" => settings.workspace.spaces = color(line, key, value)?,
                    "alignment" => settings.workspace.alignment = color(line, key, value)?,
                    "empty-slot" => settings.workspace.empty_slot = color(line, key, value)?,
                    "empty-slot-width" => {
                        settings.workspace.empty_slot_width = width(line, value)?;
                    }
                    other => {
                        return Err(error(
                            line,
                            format!(
                                "unknown key '{other}' in section [workspace] (background, spaces, alignment, empty-slot, empty-slot-width)"
                            ),
                        ));
                    }
                }
            }
            Section::Shortcuts => {
                let (key, value) = split_key(line, trimmed)?;
                shortcuts.push((line, key, value));
            }
            Section::Clipboard => {
                let (key, value) = split_key(line, trimmed)?;
                let selected = boolean(line, key, value)?;
                match key {
                    "mtef" => settings.clipboard.mtef = selected,
                    "html" => settings.clipboard.html = selected,
                    "latex" => settings.clipboard.latex = selected,
                    "png" => settings.clipboard.png = selected,
                    other => {
                        return Err(error(
                            line,
                            format!(
                                "unknown key '{other}' in section [clipboard] (mtef, html, latex, png)"
                            ),
                        ));
                    }
                }
            }
        }
    }
    settings.shortcuts =
        Keymap::from_overrides(&shortcuts).map_err(|(line, message)| error(line, message))?;
    if settings.clipboard.count() == 0 {
        return Err(error(0, "no clipboard format is selected".to_owned()));
    }
    Ok(settings)
}

fn split_key(line: usize, text: &str) -> Result<(&str, &str), SettingsError> {
    let (key, value) = text.split_once('=').ok_or_else(|| {
        error(
            line,
            format!("expected 'key = value', found no '=': {text}"),
        )
    })?;
    let (key, value) = (key.trim(), value.trim());
    if key.is_empty() {
        return Err(error(line, "the key before '=' is empty".to_owned()));
    }
    if value.is_empty() {
        return Err(error(line, format!("the value of '{key}' is empty")));
    }
    Ok((key, value))
}

fn color(line: usize, key: &str, value: &str) -> Result<[u8; 3], SettingsError> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(error(
            line,
            format!("'{key}' needs a #RRGGBB colour, found '{value}'"),
        ));
    }
    let byte = |range: std::ops::Range<usize>| {
        u8::from_str_radix(&hex[range], 16).expect("six hex digits were checked")
    };
    Ok([byte(0..2), byte(2..4), byte(4..6)])
}

fn width(line: usize, value: &str) -> Result<f32, SettingsError> {
    let parsed: f32 = value.parse().map_err(|_| {
        error(
            line,
            format!("empty-slot-width needs a number, found '{value}'"),
        )
    })?;
    if parsed.is_finite() && EMPTY_SLOT_WIDTH.contains(&parsed) {
        Ok(parsed)
    } else {
        Err(error(
            line,
            format!(
                "empty-slot-width must be between {} and {} points, found '{value}'",
                EMPTY_SLOT_WIDTH.start(),
                EMPTY_SLOT_WIDTH.end()
            ),
        ))
    }
}

fn boolean(line: usize, key: &str, value: &str) -> Result<bool, SettingsError> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(error(
            line,
            format!("'{key}' must be true or false, found '{other}'"),
        )),
    }
}

fn error(line: usize, message: String) -> SettingsError {
    SettingsError { line, message }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("mathtype-rs-settings-tests");
        std::fs::create_dir_all(&dir).expect("scratch directory");
        dir.join(name)
    }

    #[test]
    fn the_defaults_hold_the_writer_s_function_names_and_all_clipboard_formats() {
        let settings = Settings::default();
        assert!(settings.functions.iter().any(|name| name == "sin"));
        assert!(settings.functions.iter().any(|name| name == "tanh"));
        assert_eq!(settings.clipboard, ClipboardFormats::all());
        assert_eq!(settings.workspace, Workspace::default());
    }

    #[test]
    fn the_text_round_trips() {
        let mut settings = Settings {
            functions: vec!["sin".to_owned(), "cos".to_owned()],
            ..Settings::default()
        };
        settings.workspace.background = [1, 2, 3];
        settings.workspace.empty_slot_width = 2.5;
        settings.clipboard.png = false;
        let text = settings.to_text();
        let back = parse_settings(&text).expect("the written form parses");
        assert_eq!(back, settings);
    }

    #[test]
    fn a_missing_file_means_the_defaults() {
        let settings = Settings::load(scratch("missing.txt")).expect("a missing file is fine");
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn saving_and_loading_keeps_the_values() {
        let path = scratch("round-trip.txt");
        let mut settings = Settings {
            functions: vec!["Pr".to_owned()],
            ..Settings::default()
        };
        settings.clipboard.latex = false;
        settings.save(&path).expect("the settings save");
        assert_eq!(Settings::load(&path).expect("the settings load"), settings);
    }

    #[test]
    fn an_explicit_empty_function_section_turns_recognition_off() {
        let settings = parse_settings("[functions]\n").expect("an empty list is a choice");
        assert!(settings.functions.is_empty());
    }

    #[test]
    fn bad_function_names_are_rejected_with_their_line() {
        for (text, expected) in [
            ("[functions]\n123\n", "只能由字母"),
            ("[functions]\nabcdefghijklmnop\n", "最多"),
            ("[functions]\nsin\nsin\n", "duplicate"),
        ] {
            let error = parse_settings(text).expect_err("the file is rejected");
            assert!(error.message.contains(expected), "{error}");
        }
        assert!(validate_function_name("").unwrap_err().contains("不能为空"));
        assert!(validate_function_name("sin one").is_err());
        assert!(validate_function_name("sin1").is_err());
        assert!(validate_function_name("abcdefghijklmno").is_ok());
        assert!(validate_function_name("abcdefghijklmnop").is_err());
    }

    #[test]
    fn a_bad_colour_or_width_is_rejected() {
        for (text, expected) in [
            ("[workspace]\nbackground = red\n", "#RRGGBB"),
            ("[workspace]\nbackground = #12345\n", "#RRGGBB"),
            ("[workspace]\nempty-slot-width = 0.1\n", "between"),
            ("[workspace]\nempty-slot-width = wide\n", "number"),
        ] {
            let error = parse_settings(text).expect_err("the file is rejected");
            assert!(error.message.contains(expected), "{error}");
        }
    }

    #[test]
    fn the_clipboard_needs_one_format() {
        let error =
            parse_settings("[clipboard]\nmtef = false\nhtml = false\nlatex = false\npng = false\n")
                .expect_err("an empty clipboard is rejected");
        assert!(error.message.contains("clipboard"), "{error}");
    }

    #[test]
    fn duplicate_sections_and_unknown_keys_are_rejected() {
        assert!(parse_settings("[functions]\nsin\n[functions]\ncos\n").is_err());
        assert!(parse_settings("[clipboard]\nxml = true\n").is_err());
        assert!(parse_settings("sin\n").is_err());
    }

    fn with_shortcut(id: &str, chord: Option<&str>) -> Settings {
        let mut settings = Settings::default();
        let index = crate::shortcuts::entries()
            .iter()
            .position(|entry| entry.id == id)
            .expect("a known entry");
        let chord = chord.map(|text| crate::shortcuts::Chord::parse(text).expect("a chord"));
        settings
            .shortcuts
            .set(index, chord, false)
            .expect("the chord is free");
        settings
    }

    #[test]
    fn the_shortcuts_section_lists_only_the_changed_entries() {
        let text = Settings::default().to_text();
        assert!(text.ends_with("\n[shortcuts]\n"), "{text}");
        let text = with_shortcut("zoom.200", Some("Ctrl+K")).to_text();
        assert!(text.ends_with("[shortcuts]\nzoom.200 = Ctrl+K\n"), "{text}");
        let text = with_shortcut("file.print", None).to_text();
        assert!(text.ends_with("[shortcuts]\nfile.print = none\n"), "{text}");
    }

    #[test]
    fn the_shortcuts_round_trip_and_survive_a_save() {
        let path = scratch("shortcuts.txt");
        for settings in [
            with_shortcut("zoom.200", Some("Ctrl+K")),
            with_shortcut("file.print", None),
            with_shortcut("symbol:U+2264:upright", Some("Ctrl+Alt+L")),
        ] {
            assert_eq!(
                parse_settings(&settings.to_text()).expect("the written form parses"),
                settings
            );
            settings.save(&path).expect("the settings save");
            assert_eq!(Settings::load(&path).expect("the settings load"), settings);
        }
    }

    #[test]
    fn a_file_without_the_shortcuts_section_keeps_the_factory_keys() {
        let settings = parse_settings("[clipboard]\nmtef = true\n").expect("an older file");
        assert_eq!(settings.shortcuts, Keymap::factory());
        let settings = parse_settings("[shortcuts]\n").expect("an empty section");
        assert_eq!(settings.shortcuts, Keymap::factory());
    }

    #[test]
    fn a_bad_shortcut_line_is_rejected_with_its_one_based_line() {
        for (text, line, expected) in [
            ("[shortcuts]\nno.such = Ctrl+K\n", 2, "未知的条目 ID"),
            (
                "# 说明\n\n[shortcuts]\nzoom.200 = Ctrl+Banana\n",
                4,
                "不认识的键",
            ),
            ("[shortcuts]\nzoom.200 = K\n", 2, "需要配合 Ctrl 或 Alt"),
            ("[shortcuts]\nzoom.200\n", 2, "no '='"),
            ("[shortcuts]\nzoom.200 =\n", 2, "is empty"),
            (
                "[shortcuts]\nzoom.200 = Ctrl+K\nzoom.200 = Ctrl+L\n",
                3,
                "第 2 行已经写过",
            ),
            ("[shortcuts]\nzoom.200 = Ctrl+P\n", 2, "同时分配给"),
            ("[shortcuts]\nedit.copy = Ctrl+K\n", 2, "由平台固定"),
            ("[shortcuts]\n[shortcuts]\n", 2, "duplicate section"),
        ] {
            let error = parse_settings(text).expect_err("the file is rejected");
            assert_eq!(error.line, line, "{text:?}：{error}");
            assert!(error.message.contains(expected), "{text:?}：{error}");
        }
    }

    #[test]
    fn the_default_paths_sit_beside_the_library() {
        let library = crate::library::default_path();
        assert_eq!(default_path().with_file_name("library.txt"), library);
        assert_eq!(new_equation_path().parent(), library.parent());
    }
}
