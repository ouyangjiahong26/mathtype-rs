//! The preset format and the built-in `school-thesis` data.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;
use std::sync::LazyLock;

/// A length written with an explicit unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length {
    /// The number as written.
    pub value: f64,
    /// The unit the number is in.
    pub unit: Unit,
}

/// The units a preset may write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// Centimetres.
    Cm,
    /// Points.
    Pt,
    /// Twentieths of a point, Word's own unit.
    Twips,
}

impl Length {
    /// A length in `unit`.
    pub const fn new(value: f64, unit: Unit) -> Self {
        Self { value, unit }
    }

    /// The length in twentieths of a point.
    pub fn twips(self) -> i64 {
        let twips = match self.unit {
            Unit::Cm => self.value * 1440.0 / 2.54,
            Unit::Pt => self.value * 20.0,
            Unit::Twips => self.value,
        };
        twips.round() as i64
    }

    /// The length in points.
    pub fn points(self) -> f64 {
        self.twips() as f64 / 20.0
    }

    /// The length in half-points, the unit `w:sz` uses.
    pub fn half_points(self) -> i64 {
        (self.points() * 2.0).round() as i64
    }
}

impl fmt::Display for Length {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = match self.unit {
            Unit::Cm => "cm",
            Unit::Pt => "pt",
            Unit::Twips => "twips",
        };
        write!(formatter, "{}{unit}", trim_number(self.value))
    }
}

impl FromStr for Length {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        let split = text
            .find(|character: char| character.is_ascii_alphabetic())
            .ok_or_else(|| format!("length '{text}' needs a unit: cm, pt or twips"))?;
        let (number, unit) = text.split_at(split);
        let value: f64 = number
            .trim()
            .parse()
            .map_err(|_| format!("'{number}' is not a number"))?;
        if !value.is_finite() || value < 0.0 {
            return Err(format!("length '{text}' must be zero or positive"));
        }
        let unit = match unit.trim().to_ascii_lowercase().as_str() {
            "cm" => Unit::Cm,
            "pt" => Unit::Pt,
            "twips" => Unit::Twips,
            other => return Err(format!("unknown length unit '{other}'")),
        };
        Ok(Self { value, unit })
    }
}

/// Formats a number without a trailing `.0`.
fn trim_number(value: f64) -> String {
    let text = format!("{value}");
    text.strip_suffix(".0").unwrap_or(&text).to_owned()
}

/// How a heading is numbered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numbering {
    /// No number.
    None,
    /// `三、`
    Chinese,
    /// `（一）`
    ChineseParen,
    /// `1.`
    ArabicDot,
    /// `（1）`
    ArabicParen,
    /// `1）`
    ArabicParenClose,
}

/// How display equations are numbered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EquationNumbering {
    /// `(n)` over the whole document.
    Plain,
    /// `(c.n)`, restarting in every chapter.
    Chapter,
    /// `(c.s.n)`, restarting in every chapter and section.
    Section,
}

impl EquationNumbering {
    /// The scheme a `plain|chapter|section` word names.
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "plain" => Some(Self::Plain),
            "chapter" => Some(Self::Chapter),
            "section" => Some(Self::Section),
            _ => None,
        }
    }

    /// The word that names this scheme.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Chapter => "chapter",
            Self::Section => "section",
        }
    }
}

/// Equation numbering settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EquationStyle {
    /// The scheme.
    pub numbering: EquationNumbering,
    /// The first number of each sequence.
    pub start: usize,
}

/// Paragraph alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    /// Left edge.
    Left,
    /// Centred.
    Center,
    /// Right edge.
    Right,
    /// Both edges.
    Justify,
}

/// The page and its footer.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// Page width.
    pub width: Length,
    /// Page height.
    pub height: Length,
    /// Top margin.
    pub top: Length,
    /// Bottom margin.
    pub bottom: Length,
    /// Left margin.
    pub left: Length,
    /// Right margin.
    pub right: Length,
    /// Whether the footer carries a centred `PAGE` field.
    pub footer: bool,
}

/// The body text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Western font.
    pub west: String,
    /// Chinese font.
    pub east: String,
    /// Type size.
    pub size: Length,
    /// Line spacing as a multiple of a single line.
    pub line_spacing: f64,
    /// First-line indent, in characters.
    pub first_line: f64,
}

/// One heading level.
#[derive(Clone, Debug, PartialEq)]
pub struct HeadingStyle {
    /// Western font.
    pub west: String,
    /// Chinese font.
    pub east: String,
    /// Type size.
    pub size: Length,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
    /// Alignment.
    pub align: Alignment,
    /// Line spacing as a multiple of a single line.
    pub line_spacing: f64,
    /// First-line indent, in characters.
    pub first_line: f64,
    /// Space before, in lines.
    pub space_before_lines: u32,
    /// Space after, in lines.
    pub space_after_lines: u32,
    /// Numbering scheme.
    pub numbering: Numbering,
}

/// The chapter container table.
#[derive(Clone, Debug, PartialEq)]
pub struct ChapterStyle {
    /// Number of the first chapter, 3 for `三、`.
    pub start: usize,
    /// Outer border width.
    pub border: Length,
    /// Width of the line under the chapter title.
    pub separator: Length,
    /// Border width of tables inside the chapter.
    pub content_border: Length,
    /// Type size of text inside content tables.
    pub content_size: Length,
    /// Smallest body-row height.
    pub min_body_row: Length,
    /// Height charged to the title row when computing the body row.
    pub title_row: Length,
    /// Space kept free for the page-break paragraph.
    pub page_break_allowance: Length,
}

/// Caption labels.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptionStyle {
    /// Figure label, `图`.
    pub figure: String,
    /// Table label, `表`.
    pub table: String,
}

/// Where the bibliography goes and how its entries hang.
#[derive(Clone, Debug, PartialEq)]
pub struct BibliographyStyle {
    /// Text in the chapter title that receives the bibliography.
    pub chapter: String,
    /// Heading placed above the entries.
    pub heading: String,
    /// Hanging indent, in characters.
    pub hanging: f64,
}

/// The pandoc invocation.
#[derive(Clone, Debug, PartialEq)]
pub struct Pandoc {
    /// The executable.
    pub binary: String,
    /// Base arguments.
    pub args: Vec<String>,
}

/// A whole document preset.
#[derive(Clone, Debug, PartialEq)]
pub struct DocumentPreset {
    /// Display name.
    pub name: String,
    /// Page setup.
    pub page: Page,
    /// Body text.
    pub text: TextStyle,
    /// Heading levels one through five.
    pub headings: [HeadingStyle; 5],
    /// Chapter tables.
    pub chapter: ChapterStyle,
    /// Display equation numbering.
    pub equation: EquationStyle,
    /// Caption labels.
    pub caption: CaptionStyle,
    /// Bibliography placement.
    pub bibliography: BibliographyStyle,
    /// Macro rewrites applied to the LaTeX source before pandoc.
    pub macros: BTreeMap<String, String>,
    /// Environments removed from the LaTeX source.
    pub strip_environments: Vec<String>,
    /// Commands removed from the LaTeX source.
    pub strip_commands: Vec<String>,
    /// pandoc.
    pub pandoc: Pandoc,
    /// Word compatibility mode.
    pub compat: u8,
}

/// The names of the built-in presets.
pub fn builtin_names() -> &'static [&'static str] {
    &["school-thesis"]
}

/// A built-in preset by name.
pub fn builtin(name: &str) -> Option<&'static DocumentPreset> {
    match name {
        "school-thesis" => Some(&*SCHOOL_THESIS),
        _ => None,
    }
}

impl DocumentPreset {
    /// Parses the INI-style text. Missing sections and keys keep [`builtin`]'s defaults.
    pub fn parse(text: &str) -> Result<Self, PresetError> {
        let mut preset = SCHOOL_THESIS.clone();
        let mut section: Option<String> = None;
        for (index, raw) in text.lines().enumerate() {
            let line = index + 1;
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if let Some(inner) = trimmed.strip_prefix('[') {
                let name = inner.strip_suffix(']').ok_or_else(|| {
                    PresetError::new(line, format!("unclosed section '{trimmed}'"))
                })?;
                if !known_section(name) {
                    return Err(PresetError::new(line, format!("unknown section [{name}]")));
                }
                section = Some(name.to_owned());
                continue;
            }
            let Some(section) = section.as_deref() else {
                return Err(PresetError::new(
                    line,
                    format!("'{trimmed}' is outside any section"),
                ));
            };
            let (key, value) = trimmed.split_once('=').ok_or_else(|| {
                PresetError::new(line, format!("'{trimmed}' is not a key = value line"))
            })?;
            let key = key.trim();
            let value = value.trim();
            apply_key(&mut preset, section, key, value, line)?;
        }
        Ok(preset)
    }

    /// Serialises the preset in the form [`DocumentPreset::parse`] accepts.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str("[meta]\n");
        push_key(&mut out, "name", &self.name);

        out.push_str("\n[page]\n");
        push_key(&mut out, "width", &self.page.width.to_string());
        push_key(&mut out, "height", &self.page.height.to_string());
        push_key(&mut out, "top", &self.page.top.to_string());
        push_key(&mut out, "bottom", &self.page.bottom.to_string());
        push_key(&mut out, "left", &self.page.left.to_string());
        push_key(&mut out, "right", &self.page.right.to_string());
        push_key(
            &mut out,
            "footer",
            if self.page.footer { "page" } else { "none" },
        );

        out.push_str("\n[text]\n");
        push_key(&mut out, "west", &self.text.west);
        push_key(&mut out, "east", &self.text.east);
        push_key(&mut out, "size", &self.text.size.to_string());
        push_key(
            &mut out,
            "line-spacing",
            &trim_number(self.text.line_spacing),
        );
        push_key(&mut out, "first-line", &trim_number(self.text.first_line));

        for (index, heading) in self.headings.iter().enumerate() {
            out.push_str(&format!("\n[heading-{}]\n", index + 1));
            push_key(&mut out, "west", &heading.west);
            push_key(&mut out, "east", &heading.east);
            push_key(&mut out, "size", &heading.size.to_string());
            push_key(&mut out, "bold", bool_text(heading.bold));
            push_key(&mut out, "italic", bool_text(heading.italic));
            push_key(&mut out, "align", alignment_text(heading.align));
            push_key(&mut out, "line-spacing", &trim_number(heading.line_spacing));
            push_key(&mut out, "first-line", &trim_number(heading.first_line));
            push_key(
                &mut out,
                "space-before-lines",
                &heading.space_before_lines.to_string(),
            );
            push_key(
                &mut out,
                "space-after-lines",
                &heading.space_after_lines.to_string(),
            );
            push_key(&mut out, "numbering", numbering_text(heading.numbering));
        }

        out.push_str("\n[chapter]\n");
        push_key(&mut out, "start", &self.chapter.start.to_string());
        push_key(&mut out, "border", &self.chapter.border.to_string());
        push_key(&mut out, "separator", &self.chapter.separator.to_string());
        push_key(
            &mut out,
            "content-border",
            &self.chapter.content_border.to_string(),
        );
        push_key(
            &mut out,
            "content-size",
            &self.chapter.content_size.to_string(),
        );
        push_key(
            &mut out,
            "min-body-row",
            &self.chapter.min_body_row.to_string(),
        );
        push_key(&mut out, "title-row", &self.chapter.title_row.to_string());
        push_key(
            &mut out,
            "page-break-allowance",
            &self.chapter.page_break_allowance.to_string(),
        );

        out.push_str("\n[equation]\n");
        push_key(&mut out, "numbering", self.equation.numbering.as_str());
        push_key(&mut out, "start", &self.equation.start.to_string());

        out.push_str("\n[caption]\n");
        push_key(&mut out, "figure", &self.caption.figure);
        push_key(&mut out, "table", &self.caption.table);

        out.push_str("\n[bibliography]\n");
        push_key(&mut out, "chapter", &self.bibliography.chapter);
        push_key(&mut out, "heading", &self.bibliography.heading);
        push_key(&mut out, "hanging", &trim_number(self.bibliography.hanging));

        out.push_str("\n[macros]\n");
        for (name, replacement) in &self.macros {
            push_key(&mut out, name, replacement);
        }

        out.push_str("\n[strip]\n");
        push_key(
            &mut out,
            "environments",
            &self.strip_environments.join(", "),
        );
        push_key(&mut out, "commands", &self.strip_commands.join(", "));

        out.push_str("\n[pandoc]\n");
        push_key(&mut out, "binary", &self.pandoc.binary);
        let args = self
            .pandoc
            .args
            .iter()
            .map(|argument| quote_argument(argument))
            .collect::<Vec<_>>()
            .join(" ");
        push_key(&mut out, "args", &args);

        out.push_str("\n[compat]\n");
        push_key(&mut out, "mode", &self.compat.to_string());
        out
    }
}

fn push_key(out: &mut String, key: &str, value: &str) {
    out.push_str(key);
    out.push_str(" = ");
    out.push_str(value);
    out.push('\n');
}

fn known_section(name: &str) -> bool {
    matches!(
        name,
        "meta"
            | "page"
            | "text"
            | "heading-1"
            | "heading-2"
            | "heading-3"
            | "heading-4"
            | "heading-5"
            | "chapter"
            | "equation"
            | "caption"
            | "bibliography"
            | "macros"
            | "strip"
            | "pandoc"
            | "compat"
    )
}

fn apply_key(
    preset: &mut DocumentPreset,
    section: &str,
    key: &str,
    value: &str,
    line: usize,
) -> Result<(), PresetError> {
    let bad = |message: String| PresetError::new(line, message);
    match section {
        "meta" => match key {
            "name" => preset.name = value.to_owned(),
            other => return Err(bad(format!("unknown key '{other}' in section [meta]"))),
        },
        "page" => match key {
            "width" => preset.page.width = parse_length(value, line)?,
            "height" => preset.page.height = parse_length(value, line)?,
            "top" => preset.page.top = parse_length(value, line)?,
            "bottom" => preset.page.bottom = parse_length(value, line)?,
            "left" => preset.page.left = parse_length(value, line)?,
            "right" => preset.page.right = parse_length(value, line)?,
            "footer" => {
                preset.page.footer = match value.to_ascii_lowercase().as_str() {
                    "page" | "true" | "yes" | "on" => true,
                    "none" | "false" | "no" | "off" => false,
                    other => {
                        return Err(bad(format!("footer must be page or none, not '{other}'")));
                    }
                }
            }
            other => return Err(bad(format!("unknown key '{other}' in section [page]"))),
        },
        "text" => match key {
            "west" => preset.text.west = value.to_owned(),
            "east" => preset.text.east = value.to_owned(),
            "size" => preset.text.size = parse_length(value, line)?,
            "line-spacing" => preset.text.line_spacing = parse_positive(value, line, key)?,
            "first-line" => preset.text.first_line = parse_nonnegative(value, line, key)?,
            other => return Err(bad(format!("unknown key '{other}' in section [text]"))),
        },
        section if section.starts_with("heading-") => {
            let level: usize = section
                .trim_start_matches("heading-")
                .parse()
                .map_err(|_| bad(format!("unknown section [{section}]")))?;
            if !(1..=5).contains(&level) {
                return Err(bad(format!("heading level {level} is outside 1 to 5")));
            }
            let heading = &mut preset.headings[level - 1];
            match key {
                "west" => heading.west = value.to_owned(),
                "east" => heading.east = value.to_owned(),
                "size" => heading.size = parse_length(value, line)?,
                "bold" => heading.bold = parse_bool(value, line, key)?,
                "italic" => heading.italic = parse_bool(value, line, key)?,
                "align" => heading.align = parse_alignment(value, line)?,
                "line-spacing" => heading.line_spacing = parse_positive(value, line, key)?,
                "first-line" => heading.first_line = parse_nonnegative(value, line, key)?,
                "space-before-lines" => heading.space_before_lines = parse_count(value, line, key)?,
                "space-after-lines" => heading.space_after_lines = parse_count(value, line, key)?,
                "numbering" => heading.numbering = parse_numbering(value, line)?,
                other => {
                    return Err(bad(format!("unknown key '{other}' in section [{section}]")));
                }
            }
        }
        "chapter" => match key {
            "start" => preset.chapter.start = parse_count(value, line, key)? as usize,
            "border" => preset.chapter.border = parse_length(value, line)?,
            "separator" => preset.chapter.separator = parse_length(value, line)?,
            "content-border" => preset.chapter.content_border = parse_length(value, line)?,
            "content-size" => preset.chapter.content_size = parse_length(value, line)?,
            "min-body-row" => preset.chapter.min_body_row = parse_length(value, line)?,
            "title-row" => preset.chapter.title_row = parse_length(value, line)?,
            "page-break-allowance" => {
                preset.chapter.page_break_allowance = parse_length(value, line)?
            }
            other => return Err(bad(format!("unknown key '{other}' in section [chapter]"))),
        },
        "equation" => match key {
            "numbering" => {
                preset.equation.numbering = EquationNumbering::parse(value).ok_or_else(|| {
                    bad(format!(
                        "equation numbering must be plain, chapter or section, not '{value}'"
                    ))
                })?;
            }
            "start" => {
                let start = parse_count(value, line, key)?;
                if start == 0 {
                    return Err(bad("start must be at least 1".to_owned()));
                }
                preset.equation.start = start as usize;
            }
            other => return Err(bad(format!("unknown key '{other}' in section [equation]"))),
        },
        "caption" => match key {
            "figure" => preset.caption.figure = value.to_owned(),
            "table" => preset.caption.table = value.to_owned(),
            other => return Err(bad(format!("unknown key '{other}' in section [caption]"))),
        },
        "bibliography" => match key {
            "chapter" => preset.bibliography.chapter = value.to_owned(),
            "heading" => preset.bibliography.heading = value.to_owned(),
            "hanging" => preset.bibliography.hanging = parse_nonnegative(value, line, key)?,
            other => {
                return Err(bad(format!(
                    "unknown key '{other}' in section [bibliography]"
                )));
            }
        },
        "macros" => {
            if key.is_empty() {
                return Err(bad("a macro rule needs a name".to_owned()));
            }
            preset.macros.insert(key.to_owned(), value.to_owned());
        }
        "strip" => match key {
            "environments" => preset.strip_environments = parse_list(value),
            "commands" => preset.strip_commands = parse_list(value),
            other => return Err(bad(format!("unknown key '{other}' in section [strip]"))),
        },
        "pandoc" => match key {
            "binary" => preset.pandoc.binary = value.to_owned(),
            "args" => {
                preset.pandoc.args =
                    split_arguments(value).map_err(|message| bad(format!("args: {message}")))?
            }
            other => return Err(bad(format!("unknown key '{other}' in section [pandoc]"))),
        },
        "compat" => match key {
            "mode" => {
                let mode = parse_count(value, line, key)?;
                preset.compat = u8::try_from(mode)
                    .map_err(|_| bad(format!("compatibility mode {mode} is too large")))?;
            }
            other => return Err(bad(format!("unknown key '{other}' in section [compat]"))),
        },
        _ => return Err(bad(format!("unknown section [{section}]"))),
    }
    Ok(())
}

fn parse_length(value: &str, line: usize) -> Result<Length, PresetError> {
    value
        .parse()
        .map_err(|message| PresetError::new(line, message))
}

fn parse_positive(value: &str, line: usize, key: &str) -> Result<f64, PresetError> {
    let number: f64 = value
        .parse()
        .map_err(|_| PresetError::new(line, format!("{key} must be a number, not '{value}'")))?;
    if !number.is_finite() || number <= 0.0 {
        return Err(PresetError::new(
            line,
            format!("{key} must be greater than zero"),
        ));
    }
    Ok(number)
}

fn parse_nonnegative(value: &str, line: usize, key: &str) -> Result<f64, PresetError> {
    let number: f64 = value
        .parse()
        .map_err(|_| PresetError::new(line, format!("{key} must be a number, not '{value}'")))?;
    if !number.is_finite() || number < 0.0 {
        return Err(PresetError::new(
            line,
            format!("{key} must be zero or greater"),
        ));
    }
    Ok(number)
}

fn parse_count(value: &str, line: usize, key: &str) -> Result<u32, PresetError> {
    value
        .parse()
        .map_err(|_| PresetError::new(line, format!("{key} must be a whole number, not '{value}'")))
}

fn parse_bool(value: &str, line: usize, key: &str) -> Result<bool, PresetError> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Ok(true),
        "false" | "no" | "off" | "0" => Ok(false),
        other => Err(PresetError::new(
            line,
            format!("{key} must be true or false, not '{other}'"),
        )),
    }
}

fn parse_alignment(value: &str, line: usize) -> Result<Alignment, PresetError> {
    match value.to_ascii_lowercase().as_str() {
        "left" => Ok(Alignment::Left),
        "center" | "centre" => Ok(Alignment::Center),
        "right" => Ok(Alignment::Right),
        "justify" => Ok(Alignment::Justify),
        other => Err(PresetError::new(
            line,
            format!("align must be left, center, right or justify, not '{other}'"),
        )),
    }
}

fn parse_numbering(value: &str, line: usize) -> Result<Numbering, PresetError> {
    match value.to_ascii_lowercase().as_str() {
        "none" => Ok(Numbering::None),
        "chinese" => Ok(Numbering::Chinese),
        "chinese-paren" => Ok(Numbering::ChineseParen),
        "arabic-dot" => Ok(Numbering::ArabicDot),
        "arabic-paren" => Ok(Numbering::ArabicParen),
        "arabic-paren-close" => Ok(Numbering::ArabicParenClose),
        other => Err(PresetError::new(
            line,
            format!("unknown numbering '{other}'"),
        )),
    }
}

fn parse_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect()
}

fn bool_text(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn alignment_text(value: Alignment) -> &'static str {
    match value {
        Alignment::Left => "left",
        Alignment::Center => "center",
        Alignment::Right => "right",
        Alignment::Justify => "justify",
    }
}

fn numbering_text(value: Numbering) -> &'static str {
    match value {
        Numbering::None => "none",
        Numbering::Chinese => "chinese",
        Numbering::ChineseParen => "chinese-paren",
        Numbering::ArabicDot => "arabic-dot",
        Numbering::ArabicParen => "arabic-paren",
        Numbering::ArabicParenClose => "arabic-paren-close",
    }
}

/// Splits a command line into arguments, honouring double quotes anywhere in a word.
fn split_arguments(text: &str) -> Result<Vec<String>, String> {
    let mut arguments = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' => quoted = !quoted,
            '\\' if matches!(characters.peek(), Some('"') | Some('\\')) => {
                if let Some(escaped) = characters.next() {
                    current.push(escaped);
                }
            }
            character if character.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    arguments.push(std::mem::take(&mut current));
                }
            }
            character => current.push(character),
        }
    }
    if quoted {
        return Err("an argument has an unclosed quote".to_owned());
    }
    if !current.is_empty() {
        arguments.push(current);
    }
    Ok(arguments)
}

/// Quotes one argument so [`split_arguments`] reads it back unchanged.
fn quote_argument(argument: &str) -> String {
    if let Some((name, value)) = argument.split_once('=') {
        if value.chars().any(char::is_whitespace) || value.contains('"') {
            return format!("{name}={}", quote(value));
        }
    }
    if argument.chars().any(char::is_whitespace) || argument.contains('"') {
        return quote(argument);
    }
    argument.to_owned()
}

fn quote(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// Why a preset could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetError {
    /// One-based line number.
    pub line: usize,
    /// What is wrong.
    pub message: String,
}

impl PresetError {
    fn new(line: usize, message: String) -> Self {
        Self { line, message }
    }
}

impl fmt::Display for PresetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for PresetError {}

static SCHOOL_THESIS: LazyLock<DocumentPreset> = LazyLock::new(|| DocumentPreset {
    name: "school-thesis".to_owned(),
    page: Page {
        width: Length::new(21.0, Unit::Cm),
        height: Length::new(29.7, Unit::Cm),
        top: Length::new(2.54, Unit::Cm),
        bottom: Length::new(2.54, Unit::Cm),
        left: Length::new(3.17, Unit::Cm),
        right: Length::new(3.17, Unit::Cm),
        footer: true,
    },
    text: TextStyle {
        west: "Times New Roman".to_owned(),
        east: "宋体".to_owned(),
        size: Length::new(12.0, Unit::Pt),
        line_spacing: 1.5,
        first_line: 2.0,
    },
    headings: [
        HeadingStyle {
            west: "Times New Roman".to_owned(),
            east: "黑体".to_owned(),
            size: Length::new(12.0, Unit::Pt),
            bold: false,
            italic: false,
            align: Alignment::Center,
            line_spacing: 1.0,
            first_line: 0.0,
            space_before_lines: 1,
            space_after_lines: 1,
            numbering: Numbering::Chinese,
        },
        HeadingStyle {
            west: "Times New Roman".to_owned(),
            east: "楷体".to_owned(),
            size: Length::new(12.0, Unit::Pt),
            bold: false,
            italic: false,
            align: Alignment::Justify,
            line_spacing: 1.5,
            first_line: 2.0,
            space_before_lines: 0,
            space_after_lines: 0,
            numbering: Numbering::ChineseParen,
        },
        HeadingStyle {
            west: "Times New Roman".to_owned(),
            east: "宋体".to_owned(),
            size: Length::new(12.0, Unit::Pt),
            bold: true,
            italic: false,
            align: Alignment::Justify,
            line_spacing: 1.5,
            first_line: 2.0,
            space_before_lines: 0,
            space_after_lines: 0,
            numbering: Numbering::ArabicDot,
        },
        HeadingStyle {
            west: "Times New Roman".to_owned(),
            east: "宋体".to_owned(),
            size: Length::new(12.0, Unit::Pt),
            bold: true,
            italic: false,
            align: Alignment::Justify,
            line_spacing: 1.5,
            first_line: 2.0,
            space_before_lines: 0,
            space_after_lines: 0,
            numbering: Numbering::ArabicParen,
        },
        HeadingStyle {
            west: "Times New Roman".to_owned(),
            east: "宋体".to_owned(),
            size: Length::new(12.0, Unit::Pt),
            bold: false,
            italic: false,
            align: Alignment::Justify,
            line_spacing: 1.5,
            first_line: 2.0,
            space_before_lines: 0,
            space_after_lines: 0,
            numbering: Numbering::ArabicParenClose,
        },
    ],
    chapter: ChapterStyle {
        start: 3,
        border: Length::new(1.5, Unit::Pt),
        separator: Length::new(1.0, Unit::Pt),
        content_border: Length::new(0.5, Unit::Pt),
        content_size: Length::new(10.5, Unit::Pt),
        min_body_row: Length::new(12019.0, Unit::Twips),
        title_row: Length::new(840.0, Unit::Twips),
        page_break_allowance: Length::new(200.0, Unit::Twips),
    },
    caption: CaptionStyle {
        figure: "图".to_owned(),
        table: "表".to_owned(),
    },
    equation: EquationStyle {
        numbering: EquationNumbering::Plain,
        start: 1,
    },
    bibliography: BibliographyStyle {
        chapter: "国内外研究概况和水平".to_owned(),
        heading: "参考文献".to_owned(),
        hanging: 2.0,
    },
    macros: BTreeMap::from([("diffmark".to_owned(), "\\hl".to_owned())]),
    strip_environments: vec!["titlepage".to_owned()],
    strip_commands: vec![
        "tableofcontents".to_owned(),
        "newpage".to_owned(),
        "printbibliography".to_owned(),
    ],
    pandoc: Pandoc {
        binary: "pandoc".to_owned(),
        args: Vec::new(),
    },
    compat: 15,
});
