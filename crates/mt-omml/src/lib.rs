//! Reader and writer for Office Math (OMML), the equation language of Word and PowerPoint.
//!
//! [`parse`] reads an `<m:oMath>` or `<m:oMathPara>` fragment into an [`mt_core::Math`] tree;
//! [`write`] returns an `<m:oMath>` fragment and [`write_paragraph`] wraps it in `<m:oMathPara>`
//! with a justification, both with the `m:` namespace declared so they can be pasted into a Word
//! document.
//!
//! # Canonical forms
//!
//! OMML is a run-based sequence language with far fewer structural hooks than the tree, so a few
//! things cannot be spelled exactly. The round trip is exact for everything else, and these are
//! the documented exceptions:
//!
//! * OMML has no row element: a sequence of items is written inline. A [`mt_core::Node::Row`]
//!   holding exactly one item therefore reads back as that item.
//! * Runs do not carry an atom class. A [`mt_core::Char`] class is derived from the character
//!   itself by the markup convention `mt_core::faces` holds, so a class that disagrees with the
//!   character reads back as the character's own.
//! * [`mt_core::Font::Symbol`], [`mt_core::Font::Extra`], Fences, Euclid Symbol and Euclid Extra
//!   have no `m:scr` value; they read back as [`mt_core::Font::Upright`]. The four Euclid styles
//!   keep their weight and slant in `m:sty` but not the face, so they read back as the standard
//!   face of that weight and slant.
//! * `m:nor` (normal text) is what distinguishes literal text from a variable, so a text run
//!   reads back as [`mt_core::Node::Text`] and never as a character.
//! * `m:func` has no node of its own: it reads as a row of the function name and its argument, so
//!   it writes back as a plain sequence.
//! * `m:d`'s `m:sepChr` has no field, and several `m:e` groups read as one body, so the separator
//!   is read but dropped.
//! * `m:sPre` keeps its pre-position: its scripts read as [`mt_core::Scripts`] with `precedes`
//!   set, and write back as `m:sPre`.
//! * A reduced-size fraction ([`mt_core::Frac::small`]) has no Office Math attribute. It is
//!   written as a plain fraction and reads back full-size.
//! * A [`mt_core::LabeledArrow`] has no element of its own. It is written as the arrow character
//!   with `m:limUpp`/`m:limLow` labels, and reads back as [`mt_core::Limits`] rather than as a
//!   labeled arrow.
//! * [`mt_core::AccentKind::CrossStrike`] and [`mt_core::AccentKind::JointStatus`] have no
//!   character of their own. The first is written as the upward slash and reads back as
//!   [`mt_core::AccentKind::StrikeUp`], the second as the overbar and reads back as
//!   [`mt_core::AccentKind::Bar`].
//! * `m:m` cannot say what kind of table it is, and cannot draw cell rules: a
//!   [`mt_core::Matrix`] reads back as [`mt_core::MatrixKind::Matrix`] with no partition lines
//!   and its cells centred, except that `m:eqArr` reads as [`mt_core::MatrixKind::Aligned`], and
//!   a `&` in one of its lines reads as [`mt_core::Node::Align`] the way pandoc writes the
//!   alignment point. `m:baseJc` and `m:plcHide` have no field and are read but dropped.
//! * [`mt_core::Limits`] alignment has no spelling; it reads back centred.
//! * A brace-like accent is drawn on the side its kind names, so `OverBrace`/`OverBracket`/
//!   `OverParen` read back above the base and their `Under…` variants below it; a kind that
//!   disagrees with its side reads back as the variant matching the side.
//! * A limit whose material is only a brace-like character reads as the accent that character
//!   draws, so `m:limLow` holding `⏟` is a bottom brace over its base. Writing it back uses
//!   `m:groupChr` around the base instead of the character in the limit slot.
//! * `m:acc` has no position attribute in the schema, so an accent drawn below the base that is
//!   not a rule or a brace-like character is written as `m:groupChr` with `m:pos` set to `bot`,
//!   which reads back as the same accent with `under` set.
//! * A combining mark that names an accent, such as U+0307 in `m:chr`, reads as the accent kind
//!   and writes back as that kind's character, so the mark itself is not preserved and a bar
//!   reads back as `m:bar`. U+033F is the double overline's own character and is written back
//!   unchanged.
//! * `m:mcs`'s `m:count` is capped at the table's own column count, so a justification claiming
//!   more columns than the table has is read as though it claimed exactly the table's columns.
//! * [`mt_core::Styled`] carries a style and a face that `m:box` cannot hold. An upright face is
//!   written onto the variables it covers, so it reads back as upright characters on a plain
//!   wrapper. Any other face and the style are lost; only [`mt_core::Class::Inner`] survives, as
//!   `m:borderBox`.
//! * The equation's size preset is not an OMML concept: [`mt_core::Math::style`] always reads
//!   back as [`mt_core::MathStyle::Full`], and `m:oMathPara`'s justification is not kept.
//! * [`mt_core::Node::Error`] has no OMML element; it writes as literal text and reads back as
//!   [`mt_core::Node::Text`].
//! * The width of a [`mt_core::Node::Space`] is written as the matching Unicode space character;
//!   the negative widths become zero-width spaces, which reserve no space when rendered.
//!
//! # Limits
//!
//! The reader is the boundary this crate stands at, so it refuses input it cannot handle instead
//! of panicking: elements nested deeper than 128 levels are rejected with [`ParseError::Nesting`]
//! before any recursive walk begins.

#![forbid(unsafe_code)]

mod dom;
mod parse;
mod write;

pub use parse::parse;
pub use write::{write, write_paragraph};

use mt_core::{
    AccentKind, Class, Convention, Delim, Font, Side, Space, VerticalAlign, class_of_char_with,
};

/// The Office Math namespace URI, declared by the writers.
pub const NAMESPACE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

/// Why an OMML document could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseError {
    /// The document is not well-formed XML, or a reference or text node could not be decoded.
    Xml(String),
    /// The root element is neither `<m:oMath>` nor `<m:oMathPara>`.
    Root(String),
    /// An element that has no counterpart in the equation tree.
    UnknownElement(String),
    /// A known element is used in a way the equation tree cannot represent.
    Structure(String),
    /// The elements nest deeper than the reader accepts (128 levels); see the crate docs.
    Nesting,
    /// An attribute value could not be interpreted.
    InvalidAttribute {
        element: String,
        attribute: String,
        value: String,
    },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::Xml(reason) => write!(f, "malformed XML: {reason}"),
            ParseError::Root(name) => {
                write!(
                    f,
                    "expected an <oMath> or <oMathPara> root element, found <{name}>"
                )
            }
            ParseError::UnknownElement(name) => {
                write!(f, "unsupported Office Math element <{name}>")
            }
            ParseError::Structure(detail) => f.write_str(detail),
            ParseError::Nesting => write!(f, "elements nest deeper than the reader accepts"),
            ParseError::InvalidAttribute {
                element,
                attribute,
                value,
            } => {
                write!(
                    f,
                    "unsupported value {value:?} for {attribute} on <{element}>"
                )
            }
        }
    }
}

impl std::error::Error for ParseError {}

impl mt_core::ConvertError for ParseError {
    fn kind(&self) -> &'static str {
        match self {
            ParseError::Xml(_) => "omml-xml",
            ParseError::Root(_) => "omml-root",
            ParseError::UnknownElement(_) => "omml-unknown-element",
            ParseError::Structure(_) => "omml-structure",
            ParseError::Nesting => "omml-nesting",
            ParseError::InvalidAttribute { .. } => "omml-invalid-attribute",
        }
    }

    fn position(&self) -> Option<usize> {
        None
    }
}

/// Atom class Office Math does not record and therefore infers from the character, by the markup
/// convention MathML uses as well.
pub(crate) fn class_of(ch: char) -> Class {
    class_of_char_with(ch, Convention::Markup)
}

/// The character that stands for an accent kind, the inverse of [`accent_kind`].
pub(crate) fn accent_char(kind: AccentKind) -> char {
    match kind {
        AccentKind::Hat => '^',
        AccentKind::WideHat => '\u{0302}',
        AccentKind::Tilde => '~',
        AccentKind::WideTilde => '\u{0303}',
        AccentKind::Bar => '\u{00AF}',
        AccentKind::Vector => '\u{20D7}',
        AccentKind::Line => '\u{033F}',
        AccentKind::Strike => '\u{0336}',
        AccentKind::Dot => '\u{02D9}',
        AccentKind::DoubleDot => '\u{00A8}',
        AccentKind::TripleDot => '\u{20DB}',
        AccentKind::QuadDot => '\u{20DC}',
        AccentKind::Breve => '\u{02D8}',
        AccentKind::Check => '\u{02C7}',
        AccentKind::Acute => '\u{00B4}',
        AccentKind::Grave => '`',
        AccentKind::Circle => '\u{02DA}',
        AccentKind::OverBrace => '\u{23DE}',
        AccentKind::UnderBrace => '\u{23DF}',
        AccentKind::OverBracket => '\u{23B4}',
        AccentKind::UnderBracket => '\u{23B5}',
        AccentKind::OverParen => '\u{23DC}',
        AccentKind::UnderParen => '\u{23DD}',
        AccentKind::ArrowRight => '\u{2192}',
        AccentKind::ArrowLeft => '\u{2190}',
        AccentKind::HarpoonRight => '\u{21C0}',
        AccentKind::HarpoonLeft => '\u{21BC}',
        AccentKind::DoubleArrow => '\u{2194}',
        AccentKind::Arc => '\u{0311}',
        AccentKind::StrikeUp => '\u{0338}',
        AccentKind::StrikeDown => '\u{0337}',
        // Office Math has no X cross-out and no joint status mark. The upward slash and the
        // overbar stand in for them, and both read back as the kind their character names.
        AccentKind::CrossStrike => '\u{0338}',
        AccentKind::JointStatus => '\u{00AF}',
        // A shape a later version adds is written as the plain hat.
        _ => '^',
    }
}

/// Inverse of [`accent_char`], also accepting the plain caret for a hat and the combining marks
/// documents use to spell the same accents.
pub(crate) fn accent_kind(ch: char) -> Option<AccentKind> {
    // A combining mark carries no advance of its own; a document that accents a base this way
    // still names an accent the model knows.
    const COMBINING: [(char, AccentKind); 7] = [
        ('\u{0300}', AccentKind::Grave),
        ('\u{0301}', AccentKind::Acute),
        ('\u{0306}', AccentKind::Breve),
        ('\u{0307}', AccentKind::Dot),
        ('\u{0308}', AccentKind::DoubleDot),
        ('\u{030A}', AccentKind::Circle),
        ('\u{030C}', AccentKind::Check),
    ];
    const KINDS: [AccentKind; 33] = [
        AccentKind::Hat,
        AccentKind::WideHat,
        AccentKind::Tilde,
        AccentKind::WideTilde,
        AccentKind::Bar,
        AccentKind::Vector,
        AccentKind::Line,
        AccentKind::Strike,
        AccentKind::Dot,
        AccentKind::DoubleDot,
        AccentKind::TripleDot,
        AccentKind::QuadDot,
        AccentKind::Breve,
        AccentKind::Check,
        AccentKind::Acute,
        AccentKind::Grave,
        AccentKind::Circle,
        AccentKind::OverBrace,
        AccentKind::UnderBrace,
        AccentKind::OverBracket,
        AccentKind::UnderBracket,
        AccentKind::OverParen,
        AccentKind::UnderParen,
        AccentKind::ArrowRight,
        AccentKind::ArrowLeft,
        AccentKind::HarpoonRight,
        AccentKind::HarpoonLeft,
        AccentKind::DoubleArrow,
        AccentKind::Arc,
        AccentKind::StrikeUp,
        AccentKind::StrikeDown,
        AccentKind::CrossStrike,
        AccentKind::JointStatus,
    ];
    if ch == '\u{02C6}' {
        return Some(AccentKind::Hat);
    }
    // U+0304 COMBINING MACRON, U+0305 COMBINING OVERLINE and U+203E OVERLINE all draw one line
    // over the base. Only U+033F COMBINING DOUBLE OVERLINE draws two, and it names `Line`.
    if matches!(ch, '\u{0304}' | '\u{0305}' | '\u{203E}') {
        return Some(AccentKind::Bar);
    }
    if let Some((_, kind)) = COMBINING.iter().find(|(mark, _)| *mark == ch) {
        return Some(*kind);
    }
    KINDS.into_iter().find(|kind| accent_char(*kind) == ch)
}

/// Whether the accent character itself is drawn below the base, whatever `m:pos` says.
pub(crate) fn accent_is_under(ch: char) -> bool {
    matches!(ch, '\u{23DF}' | '\u{23DD}' | '\u{23B5}')
}

/// Whether an accent kind is one of the brace-like shapes Office Math draws with `m:groupChr`.
pub(crate) fn is_group_character(kind: AccentKind) -> bool {
    matches!(
        kind,
        AccentKind::OverBrace
            | AccentKind::UnderBrace
            | AccentKind::OverBracket
            | AccentKind::UnderBracket
            | AccentKind::OverParen
            | AccentKind::UnderParen
    )
}

/// The brace-like accent a group character draws, accepting both the plain and the stretched
/// spellings Office Math uses.
pub(crate) fn group_character_kind(ch: char) -> Option<AccentKind> {
    Some(match ch {
        '{' | '}' => AccentKind::OverBrace,
        '[' | ']' => AccentKind::OverBracket,
        '(' | ')' => AccentKind::OverParen,
        other => accent_kind(other).filter(|kind| is_group_character(*kind))?,
    })
}

/// The Unicode space a width is written as. Office Math has no spacing element, so a run holding
/// the matching space character stands in for one.
pub(crate) fn space_text(space: Space) -> &'static str {
    match space {
        Space::Thin => "\u{2009}",
        Space::Medium => "\u{2005}",
        Space::Thick => "\u{2008}",
        Space::Sixteenth => "\u{2004}",
        Space::Quad => "\u{2003}",
        Space::DoubleQuad => "\u{2003}\u{2003}",
        // Office Math has no spacing element, so the nearest space character stands in. The
        // hair space is the narrowest one, and the six-per-em space is the nearest to a point.
        Space::ZeroWidth => "\u{200A}",
        Space::OnePoint => "\u{2006}",
        Space::NegativeThin => "\u{200B}",
        Space::NegativeMedium => "\u{200B}\u{200B}",
        Space::NegativeThick => "\u{200B}\u{200B}\u{200B}",
        // A width a later version adds is written as no space.
        _ => "",
    }
}

/// Inverse of [`space_text`].
///
/// A one-em space has two spellings: U+2003, which [`space_text`] writes, and U+2001, which
/// pandoc's LaTeX reader writes for `\quad` and `\qquad`.
pub(crate) fn space_of_text(text: &str) -> Option<Space> {
    Some(match text {
        "\u{2009}" => Space::Thin,
        "\u{2005}" => Space::Medium,
        "\u{2008}" => Space::Thick,
        "\u{2004}" => Space::Sixteenth,
        "\u{200A}" => Space::ZeroWidth,
        "\u{2006}" => Space::OnePoint,
        "\u{2001}" | "\u{2003}" => Space::Quad,
        "\u{2001}\u{2001}" | "\u{2003}\u{2003}" => Space::DoubleQuad,
        "\u{200B}" => Space::NegativeThin,
        "\u{200B}\u{200B}" => Space::NegativeMedium,
        "\u{200B}\u{200B}\u{200B}" => Space::NegativeThick,
        _ => return None,
    })
}

/// The `m:scr` and `m:sty` values that spell a face, the inverse of [`font_of_properties`].
pub(crate) fn font_properties(font: Font) -> (&'static str, &'static str) {
    match font {
        Font::Italic => ("roman", "i"),
        Font::Upright => ("roman", "p"),
        Font::Bold => ("roman", "b"),
        Font::BoldItalic => ("roman", "bi"),
        Font::SansSerif => ("sans-serif", "p"),
        Font::SansSerifItalic => ("sans-serif", "i"),
        Font::SansSerifBold => ("sans-serif", "b"),
        Font::SansSerifBoldItalic => ("sans-serif", "bi"),
        Font::Monospace => ("monospace", "p"),
        Font::Script => ("script", "p"),
        Font::BoldScript => ("script", "b"),
        Font::Fraktur => ("fraktur", "p"),
        Font::BoldFraktur => ("fraktur", "b"),
        Font::DoubleStruck => ("double-struck", "p"),
        // Euclid keeps its weight and slant in `m:sty`. The faces MathType names as Fences,
        // Euclid Symbol and Euclid Extra have no `m:scr` value; they are written as plain roman,
        // like the Symbol and Extra faces.
        Font::Euclid => ("roman", "p"),
        Font::EuclidItalic => ("roman", "i"),
        Font::EuclidBold => ("roman", "b"),
        Font::EuclidBoldItalic => ("roman", "bi"),
        Font::Symbol
        | Font::Extra
        | Font::Fences
        | Font::EuclidSymbol
        | Font::EuclidSymbolItalic
        | Font::EuclidSymbolBold
        | Font::EuclidSymbolBoldItalic
        | Font::EuclidExtra
        | Font::EuclidExtraBold => ("roman", "p"),
        // A face a later version adds is written as plain roman.
        _ => ("roman", "p"),
    }
}

/// Inverse of [`font_properties`]: `None` when a value is not one Office Math defines.
pub(crate) fn font_of_properties(
    script: Option<&str>,
    style: Option<&str>,
    normal_text: bool,
) -> Option<Font> {
    let (bold, italic) = match style {
        None => (false, !normal_text),
        Some("p") => (false, false),
        Some("b") => (true, false),
        Some("i") => (false, true),
        Some("bi") => (true, true),
        Some(_) => return None,
    };
    Some(match script.unwrap_or("roman") {
        "roman" => match (bold, italic) {
            (false, false) => Font::Upright,
            (false, true) => Font::Italic,
            (true, false) => Font::Bold,
            (true, true) => Font::BoldItalic,
        },
        "script" => {
            if bold {
                Font::BoldScript
            } else {
                Font::Script
            }
        }
        "fraktur" => {
            if bold {
                Font::BoldFraktur
            } else {
                Font::Fraktur
            }
        }
        "double-struck" => Font::DoubleStruck,
        "sans-serif" => match (bold, italic) {
            (false, false) => Font::SansSerif,
            (false, true) => Font::SansSerifItalic,
            (true, false) => Font::SansSerifBold,
            (true, true) => Font::SansSerifBoldItalic,
        },
        "monospace" => Font::Monospace,
        _ => return None,
    })
}

/// The delimiter pair spelled by a `m:begChr`/`m:endChr` pair, `None` meaning "draw nothing".
pub(crate) fn delim_pair(open: Option<char>, close: Option<char>) -> (Delim, Delim) {
    match (open, close) {
        (None, None) => (Delim::None, Delim::None),
        (Some('('), Some(')')) => (Delim::Paren, Delim::Paren),
        (Some('['), Some(']')) => (Delim::Bracket, Delim::Bracket),
        (Some('{'), Some('}')) => (Delim::Brace, Delim::Brace),
        (Some('|'), Some('|')) => (Delim::Abs, Delim::Abs),
        (Some('\u{2016}'), Some('\u{2016}')) => (Delim::Norm, Delim::Norm),
        (Some('\u{27E8}'), Some('\u{27E9}')) => (Delim::Angle, Delim::Angle),
        (Some('\u{230A}'), Some('\u{230B}')) => (Delim::Floor, Delim::Floor),
        (Some('\u{2308}'), Some('\u{2309}')) => (Delim::Ceil, Delim::Ceil),
        (Some('\u{2192}'), Some('\u{2192}')) => (Delim::Arrow, Delim::Arrow),
        (Some(open), Some(close)) => (Delim::Custom(open), Delim::Custom(close)),
        (Some(open), None) => (Delim::Custom(open), Delim::None),
        (None, Some(close)) => (Delim::None, Delim::Custom(close)),
    }
}

/// The opening and closing characters a delimiter pair is written with.
pub(crate) fn delim_chars(open: Delim, close: Delim) -> (Option<char>, Option<char>) {
    let open = match open {
        Delim::None => None,
        Delim::Arrow => Some('\u{2192}'),
        other => other.open(),
    };
    let close = match close {
        Delim::None => None,
        Delim::Arrow => Some('\u{2192}'),
        other => other.close(),
    };
    (open, close)
}

/// Horizontal alignment as Office Math writes it.
pub(crate) fn side_name(side: Side) -> &'static str {
    match side {
        Side::Center => "center",
        Side::Left => "left",
        Side::Right => "right",
        // Office Math justifies a column left, centred or right only.
        Side::AtRelation | Side::AtDecimal => "center",
        // An alignment a later version adds writes as centred.
        _ => "center",
    }
}

/// How a table sits on its line, as Office Math writes it.
pub(crate) fn base_jc_name(align: VerticalAlign) -> &'static str {
    match align {
        VerticalAlign::Top => "top",
        VerticalAlign::Bottom => "bottom",
        VerticalAlign::Center | VerticalAlign::Centered | VerticalAlign::Axis => "center",
        // An alignment a later version adds writes as centred.
        _ => "center",
    }
}

/// Inverse of [`base_jc_name`].
pub(crate) fn base_jc_of_name(name: &str) -> Option<VerticalAlign> {
    match name.trim() {
        "top" => Some(VerticalAlign::Top),
        "bottom" => Some(VerticalAlign::Bottom),
        "center" => Some(VerticalAlign::Center),
        _ => None,
    }
}

/// Inverse of [`side_name`], also accepting the group spelling of "centre".
pub(crate) fn side_of_name(name: &str) -> Option<Side> {
    match name.trim() {
        "center" | "centerGroup" => Some(Side::Center),
        "left" => Some(Side::Left),
        "right" => Some(Side::Right),
        _ => None,
    }
}

/// Fold per-column alignments into the tree's `align`/`columns` pair, exactly as MathML does, so
/// that both readers agree on one canonical spelling.
pub(crate) fn fold_columns(columns: Vec<Side>) -> (Side, Vec<Side>) {
    match columns.split_first() {
        None => (Side::Center, Vec::new()),
        Some((first, rest)) if rest.iter().all(|side| side == first) => (*first, Vec::new()),
        Some(_) => (Side::Center, columns),
    }
}
