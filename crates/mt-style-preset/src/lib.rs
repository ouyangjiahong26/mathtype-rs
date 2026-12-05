//! Style presets: the text format, the built-ins, and how a preset drives layout and streams.
//!
//! A preset is the whole style a run of the editor is set with: the seven typesizes plus the text
//! size, MathType's spacing table, the font each functional style slot is set in, and the layout
//! defaults. The format is a plain INI-style text a person can read and edit:
//!
//! ```ini
//! [meta]
//! name = 紧凑
//!
//! [sizes]
//! full = 12
//! script = 8
//! symbol = 18
//! user1 = 75%
//! step = 1
//!
//! [spaces]
//! operator-spacing = 100
//!
//! [styles]
//! variable = italic
//! vector = bold
//! user1 = upright
//!
//! [layout]
//! alignment = center
//! ```
//!
//! The symbol sizes are points; a file that leaves them out keeps MathType's ratio to the full
//! size. The two user sizes are percentages of the full size, written with a trailing `%`, so a
//! change to the full size moves them. `step` is what the smaller and larger commands move a size
//! by, in points. The `[spaces]` values are percentages as well: a distance is a percentage of
//! the full typesize, while `operator-spacing`, `non-operator-spacing` and `radical-width` are
//! percentages of their normal value.
//!
//! Every section and key is optional; whatever the file leaves out keeps the engine's default
//! (see [`mt_layout::Spacing::default`] and [`mt_layout::StyleFonts::default`]). Errors name the
//! line they came from. A preset converts to a [`mt_layout::LayoutStyle`] for rendering and to
//! [`mt_mtef::Preferences`] for embedding in an equation stream.

use std::fmt;
use std::sync::LazyLock;

use mt_core::{Font, Side};
use mt_layout::{LayoutStyle, Spacing, StyleFonts};

mod mtef;

pub use mtef::{from_preferences, layout_style_from_sizes, merge_preferences, to_preferences};

// --------------------------------------------------------------------------- format

/// The size classes a preset sets: the seven MathType typesizes plus the text size, and the
/// step the smaller and larger commands take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresetSizes {
    /// Full size, the size top-level material is set at.
    pub full: f64,
    /// Text size, the size literal text runs default to.
    pub text: f64,
    /// Script size, one nesting level deep.
    pub script: f64,
    /// Script-script size, two or more levels deep.
    pub script_script: f64,
    /// Symbol size, the size a large operator's own glyph is drawn at.
    pub symbol: f64,
    /// Sub-symbol size, the symbol size inside a script.
    pub sub_symbol: f64,
    /// First user size, as a percentage of the full size.
    pub user1: f64,
    /// Second user size, as a percentage of the full size.
    pub user2: f64,
    /// How many points the smaller and larger commands move the size by.
    pub step: f64,
}

impl Default for PresetSizes {
    fn default() -> Self {
        Self {
            full: 12.0,
            text: 12.0,
            script: 7.0,
            script_script: 5.0,
            symbol: 18.0,
            sub_symbol: 12.0,
            user1: 75.0,
            user2: 150.0,
            step: 1.0,
        }
    }
}

/// One style preset: sizes, spacing, style slots and layout defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct StylePreset {
    /// Name shown in the preset list.
    pub name: String,
    /// The four type sizes, in points.
    pub sizes: PresetSizes,
    /// The spacing table. A distance is a percentage of the full typesize; the operator spacing,
    /// non-operator spacing and radical width entries are percentages of their normal value.
    pub spaces: Spacing,
    /// The font each functional style slot is set in.
    pub styles: StyleFonts,
    /// Default alignment of the equation in its container.
    pub alignment: Side,
}

impl Default for StylePreset {
    fn default() -> Self {
        Self {
            name: "unnamed".to_owned(),
            sizes: PresetSizes::default(),
            spaces: Spacing::default(),
            styles: StyleFonts::default(),
            alignment: Side::Center,
        }
    }
}

impl StylePreset {
    /// The layout style this preset runs with: full size, the nesting factors the script sizes
    /// imply, the spacing table and the font slots.
    ///
    /// `script` and `script-script` name points, so the factors are their ratio to `full` —
    /// the customary 0.7 and 0.5 fall out of a 12/8.4/6 preset.
    pub fn layout_style(&self) -> LayoutStyle {
        LayoutStyle::default()
            .with_size(self.sizes.full)
            .with_script_scale(self.sizes.script / self.sizes.full)
            .with_script_script_scale(self.sizes.script_script / self.sizes.full)
            .with_symbol_scale(self.sizes.symbol / self.sizes.full)
            .with_sub_symbol_scale(self.sizes.sub_symbol / self.sizes.full)
            .with_user1_scale(self.sizes.user1 / 100.0)
            .with_user2_scale(self.sizes.user2 / 100.0)
            .with_spacing(self.spaces)
            .with_fonts(self.styles)
    }

    /// Serialize in the preset text format, in the section and key order [`parse`] reads.
    ///
    /// Numbers are written in the shortest form that reads back as the same value, so
    /// `parse(preset.to_text())` is always `Ok(preset)`.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str("# mathtype-rs 样式预设：文本格式，可直接编辑后从编辑器导入。\n\n");
        out.push_str("[meta]\n");
        out.push_str(&format!("name = {}\n\n", self.name));
        out.push_str("[sizes]\n");
        for (key, value) in [
            ("full", self.sizes.full),
            ("text", self.sizes.text),
            ("script", self.sizes.script),
            ("script-script", self.sizes.script_script),
            ("symbol", self.sizes.symbol),
            ("sub-symbol", self.sizes.sub_symbol),
            ("step", self.sizes.step),
        ] {
            out.push_str(&format!("{key} = {}\n", number(value)));
        }
        // The user sizes are percentages of the full size, so changing the full size moves them.
        out.push_str(&format!("user1 = {}%\n", number(self.sizes.user1)));
        out.push_str(&format!("user2 = {}%\n", number(self.sizes.user2)));
        out.push_str("\n[spaces]\n");
        for key in Spacing::KEYS {
            out.push_str(&format!(
                "{key} = {}\n",
                number(self.spaces.get(key).unwrap_or(0.0))
            ));
        }
        out.push_str("\n[styles]\n");
        for (key, font) in style_slots(&self.styles) {
            out.push_str(&format!("{key} = {}\n", font_name(font)));
        }
        out.push_str("\n[layout]\n");
        out.push_str(&format!("alignment = {}\n", side_name(self.alignment)));
        out
    }
}

/// The preset's style slots as (text key, font) rows, in slot order.
fn style_slots(styles: &StyleFonts) -> [(&'static str, Font); 9] {
    [
        ("text", styles.text),
        ("function", styles.function),
        ("variable", styles.variable),
        ("greek", styles.greek),
        ("symbol", styles.symbol),
        ("vector", styles.vector),
        ("number", styles.number),
        ("user1", styles.user1),
        ("user2", styles.user2),
    ]
}

/// Format a number the way the format writes it: plain decimal, shortest round-trip form.
fn number(value: f64) -> String {
    format!("{value}")
}

/// The text name of a face, for the `[styles]` section.
pub fn font_name(font: Font) -> &'static str {
    match font {
        Font::Upright => "upright",
        Font::Italic => "italic",
        Font::Bold => "bold",
        Font::BoldItalic => "bold-italic",
        Font::SansSerif => "sans-serif",
        Font::SansSerifBold => "sans-serif-bold",
        Font::SansSerifItalic => "sans-serif-italic",
        Font::SansSerifBoldItalic => "sans-serif-bold-italic",
        Font::Monospace => "monospace",
        Font::Script => "script",
        Font::BoldScript => "bold-script",
        Font::Fraktur => "fraktur",
        Font::BoldFraktur => "bold-fraktur",
        Font::DoubleStruck => "double-struck",
        Font::Symbol => "symbol",
        Font::Extra => "extra",
        // A preset names the seven functional styles, which never carry the faces an equation
        // stream defines for itself. Those faces, including any this version does not know, fall
        // back to the face of their weight and slant.
        _ => match (font.is_bold(), font.is_italic()) {
            (false, false) => "upright",
            (false, true) => "italic",
            (true, false) => "bold",
            (true, true) => "bold-italic",
        },
    }
}

/// The face a `[styles]` value names, or `None` when the value is not a face.
pub fn font_of_name(name: &str) -> Option<Font> {
    Some(match name {
        "upright" => Font::Upright,
        "italic" => Font::Italic,
        "bold" => Font::Bold,
        "bold-italic" => Font::BoldItalic,
        "sans-serif" => Font::SansSerif,
        "sans-serif-bold" => Font::SansSerifBold,
        "sans-serif-italic" => Font::SansSerifItalic,
        "sans-serif-bold-italic" => Font::SansSerifBoldItalic,
        "monospace" => Font::Monospace,
        "script" => Font::Script,
        "bold-script" => Font::BoldScript,
        "fraktur" => Font::Fraktur,
        "bold-fraktur" => Font::BoldFraktur,
        "double-struck" => Font::DoubleStruck,
        "symbol" => Font::Symbol,
        "extra" => Font::Extra,
        _ => return None,
    })
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Left => "left",
        Side::Center => "center",
        Side::Right => "right",
        // A preset names a column alignment; relation and decimal alignment belong to one table,
        // not to a whole document, and an alignment this version does not know falls back the
        // same way.
        _ => "center",
    }
}

fn side_of_name(name: &str) -> Option<Side> {
    Some(match name {
        "left" => Side::Left,
        "center" => Side::Center,
        "right" => Side::Right,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------- errors

/// Why a preset file could not be read, with the line it happened on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetError {
    /// One-based line number the error is about.
    pub line: usize,
    /// What is wrong with that line.
    pub message: String,
}

impl fmt::Display for PresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for PresetError {}

fn error(line: usize, message: impl Into<String>) -> PresetError {
    PresetError {
        line,
        message: message.into(),
    }
}

// ----------------------------------------------------------------------------- parse

/// The section a line of the file is in.
#[derive(Clone, Copy, PartialEq)]
enum Section {
    Meta,
    Sizes,
    Spaces,
    Styles,
    Layout,
}

impl Section {
    fn from_header(header: &str) -> Option<Self> {
        Some(match header {
            "meta" => Section::Meta,
            "sizes" => Section::Sizes,
            "spaces" => Section::Spaces,
            "styles" => Section::Styles,
            "layout" => Section::Layout,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Section::Meta => "meta",
            Section::Sizes => "sizes",
            Section::Spaces => "spaces",
            Section::Styles => "styles",
            Section::Layout => "layout",
        }
    }
}

/// Read a preset from its text format.
///
/// Sections and keys may appear in any order; every one of them is optional. Unknown sections,
/// unknown keys, duplicated keys and malformed or out-of-range values are errors that name the
/// line they were found on.
pub fn parse(text: &str) -> Result<StylePreset, PresetError> {
    let mut preset = StylePreset::default();
    let mut section: Option<Section> = None;
    let mut seen_sections: Vec<Section> = Vec::new();
    let mut seen: Vec<(Section, String)> = Vec::new();

    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(header) = trimmed.strip_prefix('[') {
            let name = header.strip_suffix(']').ok_or_else(|| {
                error(line, format!("a section header must end in ']': {trimmed}"))
            })?;
            let parsed = Section::from_header(name).ok_or_else(|| {
                error(
                    line,
                    format!(
                        "unknown section [{name}] (expected meta, sizes, spaces, styles or layout)"
                    ),
                )
            })?;
            if seen_sections.contains(&parsed) {
                return Err(error(
                    line,
                    format!("section [{}] appears twice", parsed.name()),
                ));
            }
            seen_sections.push(parsed);
            section = Some(parsed);
            continue;
        }
        let Some(section) = section else {
            return Err(error(line, format!("a key before any section: {trimmed}")));
        };
        let (key, value) = trimmed.split_once('=').ok_or_else(|| {
            error(
                line,
                format!("expected 'key = value', found no '=': {trimmed}"),
            )
        })?;
        let (key, value) = (key.trim(), value.trim());
        if key.is_empty() {
            return Err(error(line, "the key before '=' is empty"));
        }
        if value.is_empty() {
            return Err(error(line, format!("the value of '{key}' is empty")));
        }
        if seen.contains(&(section, key.to_owned())) {
            return Err(error(
                line,
                format!("duplicate key '{key}' in section [{}]", section.name()),
            ));
        }
        seen.push((section, key.to_owned()));
        match section {
            Section::Meta => {
                if key == "name" {
                    preset.name = value.to_owned();
                } else {
                    return Err(error(
                        line,
                        format!("unknown key '{key}' in section [meta] (only name)"),
                    ));
                }
            }
            Section::Sizes => match key {
                // The user sizes are written as percentages of the full size.
                "user1" => preset.sizes.user1 = percentage(line, key, value)?,
                "user2" => preset.sizes.user2 = percentage(line, key, value)?,
                _ => {
                    let parsed = positive(line, key, value)?;
                    match key {
                        "full" => preset.sizes.full = parsed,
                        "text" => preset.sizes.text = parsed,
                        "script" => preset.sizes.script = parsed,
                        "script-script" => preset.sizes.script_script = parsed,
                        "symbol" => preset.sizes.symbol = parsed,
                        "sub-symbol" => preset.sizes.sub_symbol = parsed,
                        "step" => preset.sizes.step = parsed,
                        _ => {
                            return Err(error(
                                line,
                                format!(
                                    "unknown key '{key}' in section [sizes] (full, text, script, script-script, symbol, sub-symbol, user1, user2, step)"
                                ),
                            ));
                        }
                    }
                }
            },
            Section::Spaces => {
                let value = non_negative(line, key, value)?;
                if !preset.spaces.set(key, value) {
                    return Err(error(
                        line,
                        format!("unknown spacing '{key}' in section [spaces]"),
                    ));
                }
            }
            Section::Styles => {
                let font = font_of_name(value).ok_or_else(|| {
                    error(line, format!("unknown font '{value}' for style '{key}'"))
                })?;
                let slots = style_slots(&preset.styles);
                if !slots.iter().any(|(slot, _)| *slot == key) {
                    return Err(error(
                        line,
                        format!(
                            "unknown style '{key}' in section [styles] (text, function, variable, greek, symbol, vector, number, user1, user2)"
                        ),
                    ));
                }
                let target = &mut preset.styles;
                match key {
                    "text" => target.text = font,
                    "function" => target.function = font,
                    "variable" => target.variable = font,
                    "greek" => target.greek = font,
                    "symbol" => target.symbol = font,
                    "vector" => target.vector = font,
                    "user1" => target.user1 = font,
                    "user2" => target.user2 = font,
                    _ => target.number = font,
                }
            }
            Section::Layout => {
                if key == "alignment" {
                    preset.alignment = side_of_name(value).ok_or_else(|| {
                        error(
                            line,
                            format!("alignment must be left, center or right, not '{value}'"),
                        )
                    })?;
                } else {
                    return Err(error(
                        line,
                        format!("unknown key '{key}' in section [layout] (only alignment)"),
                    ));
                }
            }
        }
    }
    // A file that leaves the symbol sizes out keeps the ratio MathType's default table has:
    // the symbol size at 1.5 times the full size, the sub-symbol at the full size.
    let seen_size = |key: &str| {
        seen.iter()
            .any(|(section, seen_key)| *section == Section::Sizes && seen_key == key)
    };
    if !seen_size("symbol") {
        preset.sizes.symbol = preset.sizes.full * 1.5;
    }
    if !seen_size("sub-symbol") {
        preset.sizes.sub_symbol = preset.sizes.full;
    }
    Ok(preset)
}

/// A strictly positive finite number.
fn positive(line: usize, key: &str, value: &str) -> Result<f64, PresetError> {
    let parsed = value.parse::<f64>().map_err(|_| {
        error(
            line,
            format!("'{key}' needs a number of points, found '{value}'"),
        )
    })?;
    if parsed.is_finite() && parsed > 0.0 {
        Ok(parsed)
    } else {
        Err(error(line, format!("'{key}' must be greater than zero")))
    }
}

/// A percentage of the full size, written either as `75%` or as a bare number.
fn percentage(line: usize, key: &str, value: &str) -> Result<f64, PresetError> {
    let number = value.strip_suffix('%').unwrap_or(value);
    let parsed = number.parse::<f64>().map_err(|_| {
        error(
            line,
            format!("'{key}' needs a percentage of the full size, found '{value}'"),
        )
    })?;
    if parsed.is_finite() && parsed > 0.0 {
        Ok(parsed)
    } else {
        Err(error(line, format!("'{key}' must be greater than zero")))
    }
}

/// A finite number that is at least zero.
fn non_negative(line: usize, key: &str, value: &str) -> Result<f64, PresetError> {
    let parsed = value
        .parse::<f64>()
        .map_err(|_| error(line, format!("'{key}' needs a percentage, found '{value}'")))?;
    if parsed.is_finite() && parsed >= 0.0 {
        Ok(parsed)
    } else {
        Err(error(line, format!("'{key}' must not be negative")))
    }
}

// --------------------------------------------------------------------------- builtins

/// One built-in preset: its short id and the file it is read from.
struct Builtin {
    id: &'static str,
    text: &'static str,
}

const BUILTINS: [Builtin; 4] = [
    Builtin {
        id: "default",
        text: include_str!("../presets/default.ini"),
    },
    Builtin {
        id: "classic",
        text: include_str!("../presets/classic.ini"),
    },
    Builtin {
        id: "compact",
        text: include_str!("../presets/compact.ini"),
    },
    Builtin {
        id: "large-print",
        text: include_str!("../presets/large-print.ini"),
    },
];

static PARSED_BUILTINS: LazyLock<Vec<StylePreset>> = LazyLock::new(|| {
    BUILTINS
        .iter()
        .map(|builtin| parse(builtin.text).expect("builtin presets parse"))
        .collect()
});

/// The built-in presets in menu order: 默认, 经典 MathType, 紧凑, 大字号.
pub fn builtins() -> &'static [StylePreset] {
    &PARSED_BUILTINS
}

/// The id of a built-in preset, for stable naming of exported files.
pub fn builtin_id(preset: &StylePreset) -> Option<&'static str> {
    PARSED_BUILTINS
        .iter()
        .zip(BUILTINS.iter())
        .find(|(parsed, _)| *parsed == preset)
        .map(|(_, builtin)| builtin.id)
}

/// A built-in preset by id or by its display name.
pub fn builtin(value: &str) -> Option<StylePreset> {
    PARSED_BUILTINS
        .iter()
        .zip(BUILTINS.iter())
        .find(|(parsed, builtin)| builtin.id == value || parsed.name == value)
        .map(|(parsed, _)| parsed.clone())
}

/// Resolve a preset spec: a built-in by id or display name, otherwise a preset file.
pub fn resolve(spec: &str) -> Result<StylePreset, String> {
    if let Some(preset) = builtin(spec) {
        return Ok(preset);
    }
    let text = std::fs::read_to_string(spec).map_err(|error| {
        format!(
            "{spec}: not a built-in preset (default, classic, compact, large-print), \
             and cannot be read as a preset file: {error}"
        )
    })?;
    parse(&text).map_err(|error| format!("{spec}: {error}"))
}

/// MathType's factory equation preferences: the table "restore factory settings" installs and
/// the one new equations start from when no preference file exists.
///
/// This is not the built-in 默认 preset, which is tuned for this editor's own default.
pub fn factory() -> StylePreset {
    StylePreset {
        name: "工厂设置".to_owned(),
        ..StylePreset::default()
    }
}

/// The preset in a new-equation file. A missing file is the factory table; a file that cannot
/// be read or parsed is an error.
pub fn new_equation_preset(path: &std::path::Path) -> Result<StylePreset, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text).map_err(|error| format!("{}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(factory()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::Font;

    #[test]
    fn a_full_preset_round_trips_through_text() {
        for preset in builtins() {
            let text = preset.to_text();
            let back = parse(&text).unwrap_or_else(|error| panic!("{}: {error}", preset.name));
            assert_eq!(
                &back, preset,
                "{} must survive its own text form",
                preset.name
            );
        }
    }

    #[test]
    fn the_new_size_keys_parse_and_write_back() {
        let preset = parse(
            "[sizes]\nfull = 10\nsymbol = 24\nsub-symbol = 11\nstep = 2\n\
             user1 = 80%\nuser2 = 140%\n\
             [styles]\nuser1 = bold\nuser2 = italic\n",
        )
        .expect("the preset parses");
        assert_eq!(preset.sizes.symbol, 24.0);
        assert_eq!(preset.sizes.sub_symbol, 11.0);
        assert_eq!(preset.sizes.step, 2.0);
        assert_eq!(preset.sizes.user1, 80.0);
        assert_eq!(preset.sizes.user2, 140.0);
        assert_eq!(preset.styles.user1, Font::Bold);
        assert_eq!(preset.styles.user2, Font::Italic);
        let text = preset.to_text();
        assert!(text.contains("user1 = 80%"), "{text}");
        assert!(text.contains("sub-symbol = 11"), "{text}");
        let back = parse(&text).expect("the written form parses");
        assert_eq!(back, preset);
    }

    #[test]
    fn the_user_sizes_take_a_bare_number_as_a_percentage() {
        let preset = parse("[sizes]\nuser1 = 60\n").expect("the preset parses");
        assert_eq!(preset.sizes.user1, 60.0);
    }

    #[test]
    fn a_file_without_the_symbol_sizes_scales_them_with_the_full_size() {
        let preset = parse("[sizes]\nfull = 20\n").expect("the preset parses");
        assert_eq!(preset.sizes.symbol, 30.0);
        assert_eq!(preset.sizes.sub_symbol, 20.0);
    }

    #[test]
    fn four_builtins_exist_and_are_valid() {
        let presets = builtins();
        assert!(presets.len() >= 4, "at least four built-in presets");
        let names: Vec<&str> = presets.iter().map(|preset| preset.name.as_str()).collect();
        assert_eq!(names, ["默认", "经典 MathType", "紧凑", "大字号"]);
        for preset in presets {
            assert!(preset.sizes.full > 0.0);
            assert!(preset.sizes.script <= preset.sizes.full);
            assert!(preset.sizes.script_script <= preset.sizes.script);
        }
        assert_eq!(builtin_id(&presets[0]), Some("default"));
        assert_eq!(builtin_id(&presets[3]), Some("large-print"));
    }

    #[test]
    fn builtins_resolve_by_id_and_by_name() {
        let by_id = builtin("compact").expect("the compact id");
        let by_name = builtin("紧凑").expect("the compact name");
        assert_eq!(by_id, by_name);
        assert_eq!(builtin_id(&by_id), Some("compact"));
        assert!(builtin("nonesuch").is_none());
    }

    #[test]
    fn a_preset_spec_can_name_a_file() {
        let path = std::env::temp_dir().join(format!("mt-style-preset-{}.ini", std::process::id()));
        std::fs::write(&path, "[meta]\nname = 测试\n[sizes]\nfull = 13\n").unwrap();
        let preset = resolve(path.to_str().unwrap()).expect("the preset file resolves");
        assert_eq!(preset.name, "测试");
        assert_eq!(preset.sizes.full, 13.0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_unreadable_spec_names_the_spec() {
        let error = resolve("definitely-not-a-preset").expect_err("no built-in and no file");
        assert!(error.contains("definitely-not-a-preset"), "{error}");
    }

    #[test]
    fn the_factory_preset_is_not_the_default_builtin() {
        let factory = factory();
        assert_eq!(factory.name, "工厂设置");
        assert_ne!(factory, builtins()[0]);
    }

    #[test]
    fn a_missing_new_equation_file_is_the_factory_table() {
        let path = std::env::temp_dir().join(format!(
            "mt-new-equation-missing-{}.ini",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            new_equation_preset(&path).expect("the missing file"),
            factory()
        );
    }

    #[test]
    fn a_new_equation_file_is_parsed_and_a_bad_one_is_an_error() {
        let path = std::env::temp_dir().join(format!("mt-new-equation-{}.ini", std::process::id()));
        std::fs::write(&path, "[meta]\nname = 新公式\n[sizes]\nfull = 11\n").unwrap();
        let preset = new_equation_preset(&path).expect("the file parses");
        assert_eq!(preset.name, "新公式");
        assert_eq!(preset.sizes.full, 11.0);
        std::fs::write(&path, "[sizes]\nunknown = 1\n").unwrap();
        assert!(new_equation_preset(&path).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_unreadable_new_equation_path_is_an_error() {
        let directory = std::env::temp_dir();
        let error = new_equation_preset(&directory).expect_err("a directory is not a preset file");
        assert!(error.contains("cannot read"), "{error}");
    }

    #[test]
    fn the_builtins_keep_their_atomic_spacing_and_spatial_scale() {
        let presets = builtins();
        assert_eq!(presets[0].spaces, Spacing::default(), "默认用出厂表");
        assert_eq!(
            presets[1].spaces,
            Spacing::default(),
            "经典 MathType 用出厂表"
        );
        let em = |normal: f64, factor: f64| normal * factor / 100.0;
        let compact = &presets[2];
        assert!(
            (em(
                mt_layout::constants::THIN_KERN,
                compact.spaces.non_operator_spacing
            ) - 0.13)
                .abs()
                < 0.01
        );
        assert!(
            (em(
                mt_layout::constants::MEDIUM_KERN,
                compact.spaces.operator_spacing
            ) - 0.17)
                .abs()
                < 0.01
        );
        assert!(
            (em(
                mt_layout::constants::THICK_KERN,
                compact.spaces.operator_spacing
            ) - 0.21)
                .abs()
                < 0.01
        );
        let large = &presets[3];
        assert!(
            (em(
                mt_layout::constants::THIN_KERN,
                large.spaces.non_operator_spacing
            ) - 0.2)
                .abs()
                < 0.01
        );
        assert!(
            (em(
                mt_layout::constants::MEDIUM_KERN,
                large.spaces.operator_spacing
            ) - 0.27)
                .abs()
                < 0.01
        );
        assert!(
            (em(
                mt_layout::constants::THICK_KERN,
                large.spaces.operator_spacing
            ) - 0.33)
                .abs()
                < 0.01
        );
        // The distance items scale with the preset: the compact table is tighter than the large
        // one, and the large numerator is looser than the factory one.
        assert!(compact.spaces.matrix_col_spacing < large.spaces.matrix_col_spacing);
        assert!(compact.spaces.numerator_height < presets[0].spaces.numerator_height);
        assert!(large.spaces.numerator_height > presets[0].spaces.numerator_height);
    }

    #[test]
    fn the_default_preset_scales_the_customary_ratios_to_the_engine_full_size() {
        let preset = &builtins()[0];
        assert_eq!(preset.sizes.full, PresetSizes::default().full);
        assert_eq!(preset.sizes.text, PresetSizes::default().text);
        assert_eq!(preset.spaces, Spacing::default());
        assert_eq!(preset.styles, StyleFonts::default());
        let style = preset.layout_style();
        assert_eq!(style.size, 12.0);
        assert!((style.script_scale - 0.7).abs() < 1e-12);
        assert!((style.script_script_scale - 0.5).abs() < 1e-12);
    }

    #[test]
    fn a_preset_with_every_face_and_partial_sections_parses() {
        let text = "[styles]\n\
                    text = fraktur\n\
                    function = sans-serif\n\
                    variable = script\n\
                    greek = bold-italic\n\
                    symbol = symbol\n\
                    vector = bold-fraktur\n\
                    number = double-struck\n\
                    [sizes]\n\
                    full = 24\n";
        let preset = parse(text).expect("parses");
        assert_eq!(preset.styles.text, Font::Fraktur);
        assert_eq!(preset.styles.variable, Font::Script);
        assert_eq!(preset.styles.greek, Font::BoldItalic);
        assert_eq!(preset.styles.vector, Font::BoldFraktur);
        assert_eq!(preset.styles.number, Font::DoubleStruck);
        assert_eq!(preset.sizes.full, 24.0);
        // Whatever the file leaves out keeps the defaults, and the name falls back.
        assert_eq!(preset.name, "unnamed");
        assert_eq!(preset.sizes.script, PresetSizes::default().script);
        assert_eq!(preset.spaces, Spacing::default());
        assert_eq!(preset.alignment, Side::Center);
    }

    #[test]
    fn the_keys_of_the_old_engine_are_unknown() {
        for key in [
            "thin-space",
            "medium-space",
            "thick-space",
            "frac-rule-thickness",
            "frac-gap",
            "script-offset",
            "subscript-offset",
            "matrix-col-gap",
        ] {
            let error = parse(&format!("[spaces]\n{key} = 0.1\n"))
                .expect_err(&format!("{key} must not parse"));
            assert!(
                error.message.contains("unknown spacing"),
                "{key}: {}",
                error.message
            );
        }
    }

    #[test]
    fn errors_name_their_line() {
        let bad = |text: &str| parse(text).unwrap_err();

        let error = bad("[sizes]\nfull = twelve\n");
        assert_eq!(error.line, 2);
        assert!(error.message.contains("full"));

        let error = bad("[spaces]\noperator-spacing = -1\n");
        assert_eq!(error.line, 2);
        assert!(error.message.contains("negative"));

        let error = bad("[styles]\nvariable = copperplate\n");
        assert_eq!(error.line, 2);
        assert!(error.message.contains("copperplate"));

        let error = bad("[layout]\nalignment = justified\n");
        assert_eq!(error.line, 2);

        let error = bad("[spaces]\nwide-space = 0.2\n");
        assert_eq!(error.line, 2);
        assert!(error.message.contains("wide-space"));

        let error = bad("[styles]\nvector = bold\nvector = italic\n");
        assert_eq!(error.line, 3);
        assert!(error.message.contains("duplicate"));

        let error = bad("[cymbals]\nfull = 1\n");
        assert_eq!(error.line, 1);
        assert!(error.message.contains("cymbals"));

        let error = bad("full = 12\n");
        assert_eq!(error.line, 1);
        assert!(error.message.contains("section"));

        let error = bad("[sizes]\nfull 12\n");
        assert_eq!(error.line, 2);
        assert!(error.message.contains("'='"));

        let error = bad("[sizes]\n[sizes]\n");
        assert_eq!(error.line, 2);
        assert!(error.message.contains("twice"));

        let error = bad("[sizes]\n= 12\n");
        assert_eq!(error.line, 2);
        assert!(error.message.contains("key"));

        let error = bad("[meta]\nname =\n");
        assert_eq!(error.line, 2);
        assert!(error.message.contains("empty"));
    }

    #[test]
    fn comments_and_blank_lines_are_ignored() {
        let text = "# a comment\n\n;syntax from another editor\n[meta]\nname = X\n";
        assert_eq!(parse(text).unwrap().name, "X");
    }
}
