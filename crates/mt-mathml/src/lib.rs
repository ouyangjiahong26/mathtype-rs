//! Reader and writer for Presentation MathML.
//!
//! [`parse`] turns a MathML 3 presentation document into an [`mt_core::Math`] tree, with or
//! without the conventional `m:` namespace prefix; [`write`] turns a tree back into a MathML
//! document that [`parse`] reads back to an equal tree, up to the canonical forms listed below.
//! The `display` attribute of `math` carries [`mt_core::Math::inline`]; the size preset is
//! written on an `mstyle` of its own.
//!
//! Every element and attribute decision lives in this crate; the atom classes a bare character
//! carries come from `mt_core::faces`.
//!
//! # Canonical forms
//!
//! MathML can express a few things the equation tree cannot, and the equation tree can express a
//! few things MathML has no spelling for. The round trip is exact for everything else, and these
//! are the documented exceptions:
//!
//! * [`mt_core::Delim::DoubleBar`] and [`mt_core::Delim::Norm`] are both the `‖` character, so
//!   `DoubleBar` reads back as `Norm`.
//! * `Delim::Arrow` is written as `→`; a `Delim::Custom('→')` reads back as `Delim::Arrow`.
//! * A fence whose two delimiters are not a matched pair reads back as two custom characters,
//!   because the pair is recognised from the characters alone.
//! * A [`mt_core::Node::Fence`] whose body is directly a [`mt_core::Node::Matrix`] is written as
//!   a table inside delimiters and reads back as a `Matrix` carrying those delimiters, which is
//!   the same construct spelled the other way round.
//! * A table's cell alignment is not written: `rowalign` is not mapped, so a table reads back
//!   with its cells centred on the baseline.
//! * `mfrac` attributes other than `bevelled`/`linethickness` (`numalign`, `denalign`) and
//!   `mo`'s `stretchy` have no field in the tree and are read but dropped.
//! * `mphantom`, `mpadded` and `menclose` have no node of their own; they read as a
//!   [`mt_core::Node::Styled`] wrapper (with `menclose` marked as an inner atom), which is what
//!   `write` emits for a `Styled` node, so the tree round trips even though the phantom/padding
//!   and enclosure decorations do not.
//! * `ms` reads as literal text; the quotation marks a renderer adds are not part of the tree.
//! * An empty slot inside a script, limit or root index reads as "absent", because MathML writes
//!   both as an empty `mrow`. Only the *empty* form collapses this way.
//! * A `Styled` node that carries only a style is lifted to [`mt_core::Math::style`] when it is
//!   the only child of `math`, which is how `write` records a size preset above full size.
//! * A reduced-size fraction ([`mt_core::Frac::small`]) has no markup attribute. It is written as
//!   a plain fraction and reads back full-size.
//! * A pre-script ([`mt_core::Scripts::precedes`]) is written as `mmultiscripts` with
//!   `mprescripts`, and reads back on the same side.
//! * A [`mt_core::LabeledArrow`] is written as `mover`, `munder` or `munderover` over the arrow
//!   character, and reads back as the labeled arrow when the base is one of the arrow characters
//!   `write` names. The large-over-small and small-over-large pairs have one character, so they
//!   read back as the plain pair.
//! * [`mt_core::AccentKind::CrossStrike`] has no single combining mark; it is written as the
//!   upward slash and reads back as [`mt_core::AccentKind::StrikeUp`].
//!   [`mt_core::AccentKind::JointStatus`] has no mark either and is written as the overbar, which
//!   reads back as [`mt_core::AccentKind::Bar`].
//! * Scripts, limits and accents whose base is a large operator character read as
//!   [`mt_core::Node::Big`], since that is the tree's spelling for an operator with limits.
//! * Fences, Euclid Symbol and Euclid Extra have no `mathvariant` value and no marker of their
//!   own, so a run in one of them is written without a variant and reads back in the default
//!   face, losing its weight and slant. The four Euclid styles are written as their
//!   `mathvariant` value and read back as the standard faces.
//!
//! # Slot order
//!
//! Every element writes its children in the order its specification names, which is not always
//! the field order of the tree: `mroot` takes its base first and its index second, while
//! [`mt_core::Sqrt`] lists the index first. Reading and writing both follow the markup order, so
//! the two round trip exactly.
//!
//! # Limits
//!
//! The reader is the boundary this crate stands at, so it refuses input it cannot handle instead
//! of panicking: elements nested deeper than 128 levels are rejected with
//! [`ParseError::Nesting`] before any recursive walk begins.

#![forbid(unsafe_code)]

mod dom;
mod parse;
mod write;

pub use parse::parse;
pub use write::write;

use mt_core::{
    AccentKind, Class, Convention, Delim, Font, LineStyle, MatrixKind, Side, Space, VerticalAlign,
    class_of_char_with, is_large_op_with,
};

/// The MathML namespace URI, declared by [`write`] on the root element.
pub const NAMESPACE: &str = "http://www.w3.org/1998/Math/MathML";

/// Why a MathML document could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseError {
    /// The document is not well-formed XML, or a reference or text node could not be decoded.
    Xml(String),
    /// The root element is not a MathML `math` element.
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
            ParseError::Root(name) => write!(f, "expected a <math> root element, found <{name}>"),
            ParseError::UnknownElement(name) => write!(f, "unsupported MathML element <{name}>"),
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
            ParseError::Xml(_) => "mathml-xml",
            ParseError::Root(_) => "mathml-root",
            ParseError::UnknownElement(_) => "mathml-unknown-element",
            ParseError::Structure(_) => "mathml-structure",
            ParseError::Nesting => "mathml-nesting",
            ParseError::InvalidAttribute { .. } => "mathml-invalid-attribute",
        }
    }

    fn position(&self) -> Option<usize> {
        None
    }
}

/// Characters that take limits above and below by default, i.e. the large operators of the markup
/// convention.
pub(crate) fn is_large_op(ch: char) -> bool {
    is_large_op_with(ch, Convention::Markup)
}

/// Atom class MathML's own defaults would give the bare character, used to decide when a written
/// `mo` needs an explicit class and to read a bare `mo` back.
pub(crate) fn class_of(ch: char) -> Class {
    class_of_char_with(ch, Convention::Markup)
}

/// The class an `mo` marked `fence="true"` takes, for characters that can act as a fence.
///
/// A vertical bar opens or closes a fence depending on where it sits, and the reader takes it as
/// the opening one.
pub(crate) fn fence_class(ch: char) -> Option<Class> {
    if ch == '|' {
        return Some(Class::Open);
    }
    match class_of(ch) {
        Class::Open => Some(Class::Open),
        Class::Close => Some(Class::Close),
        _ => None,
    }
}

/// Class marker carried in a `class` attribute when the tree's class differs from MathML's own.
pub(crate) fn class_marker(class: Class) -> &'static str {
    match class {
        Class::Ord => "mt-class-ord",
        Class::Op => "mt-class-op",
        Class::Bin => "mt-class-bin",
        Class::Rel => "mt-class-rel",
        Class::Open => "mt-class-open",
        Class::Close => "mt-class-close",
        Class::Punct => "mt-class-punct",
        Class::Inner => "mt-class-inner",
        // A class a later version adds takes MathML's ordinary marker.
        _ => "mt-class-ord",
    }
}

/// Inverse of [`class_marker`].
pub(crate) fn class_of_marker(token: &str) -> Option<Class> {
    Some(match token {
        "mt-class-ord" => Class::Ord,
        "mt-class-op" => Class::Op,
        "mt-class-bin" => Class::Bin,
        "mt-class-rel" => Class::Rel,
        "mt-class-open" => Class::Open,
        "mt-class-close" => Class::Close,
        "mt-class-punct" => Class::Punct,
        "mt-class-inner" => Class::Inner,
        _ => return None,
    })
}

/// Marker for the two faces `mathvariant` cannot name.
pub(crate) fn font_marker(font: Font) -> Option<&'static str> {
    match font {
        Font::Symbol => Some("mt-font-symbol"),
        Font::Extra => Some("mt-font-extra"),
        _ => None,
    }
}

/// Inverse of [`font_marker`].
pub(crate) fn font_of_marker(token: &str) -> Option<Font> {
    match token {
        "mt-font-symbol" => Some(Font::Symbol),
        "mt-font-extra" => Some(Font::Extra),
        _ => None,
    }
}

/// The `mathvariant` value naming `font`.
pub(crate) fn variant_of(font: Font) -> Option<&'static str> {
    Some(match font {
        Font::Italic => "italic",
        Font::Upright => "normal",
        Font::Bold => "bold",
        Font::BoldItalic => "bold-italic",
        Font::SansSerif => "sans-serif",
        Font::SansSerifBold => "bold-sans-serif",
        Font::SansSerifItalic => "sans-serif-italic",
        Font::SansSerifBoldItalic => "sans-serif-bold-italic",
        Font::Monospace => "monospace",
        Font::Script => "script",
        Font::BoldScript => "bold-script",
        Font::Fraktur => "fraktur",
        Font::BoldFraktur => "bold-fraktur",
        Font::DoubleStruck => "double-struck",
        // Euclid is a text face, so the variant carries its weight and slant but not the face
        // itself. The faces MathType names as Fences, Euclid Symbol and Euclid Extra have no
        // `mathvariant` value and are written without one, and none of the seven are recorded in
        // the marker [`font_marker`] writes for the Symbol and Extra faces.
        Font::Euclid => "normal",
        Font::EuclidItalic => "italic",
        Font::EuclidBold => "bold",
        Font::EuclidBoldItalic => "bold-italic",
        Font::Symbol
        | Font::Extra
        | Font::Fences
        | Font::EuclidSymbol
        | Font::EuclidSymbolItalic
        | Font::EuclidSymbolBold
        | Font::EuclidSymbolBoldItalic
        | Font::EuclidExtra
        | Font::EuclidExtraBold => return None,
        // A face a later version adds has no mathvariant value.
        _ => return None,
    })
}

/// Inverse of [`variant_of`]. The MathML values that only vary the glyph shape map to
/// [`Font::Upright`].
pub(crate) fn font_of_variant(value: &str) -> Option<Font> {
    Some(match value {
        "italic" => Font::Italic,
        "normal" => Font::Upright,
        "bold" => Font::Bold,
        "bold-italic" => Font::BoldItalic,
        "sans-serif" => Font::SansSerif,
        "bold-sans-serif" => Font::SansSerifBold,
        "sans-serif-italic" => Font::SansSerifItalic,
        "sans-serif-bold-italic" => Font::SansSerifBoldItalic,
        "monospace" => Font::Monospace,
        "script" => Font::Script,
        "bold-script" => Font::BoldScript,
        "fraktur" => Font::Fraktur,
        "bold-fraktur" => Font::BoldFraktur,
        "double-struck" => Font::DoubleStruck,
        "initial" | "tailed" | "looped" | "stretched" => Font::Upright,
        _ => return None,
    })
}

/// Named length MathML uses for `mspace` widths.
pub(crate) fn space_width(space: Space) -> &'static str {
    match space {
        Space::Thin => "thinmathspace",
        Space::Medium => "mediummathspace",
        Space::Thick => "thickmathspace",
        Space::Sixteenth => "verythickmathspace",
        Space::Quad => "1em",
        Space::DoubleQuad => "2em",
        // A width in points is what the point-sized space is; MathML takes the unit as it is.
        Space::OnePoint => "1pt",
        Space::ZeroWidth => "0em",
        Space::NegativeThin => "negativethinmathspace",
        Space::NegativeMedium => "negativemediummathspace",
        Space::NegativeThick => "negativethickmathspace",
        // A width a later version adds has no named MathML length.
        _ => "0em",
    }
}

/// Inverse of [`space_width`], also accepting the equivalent numeric lengths.
pub(crate) fn space_of_width(width: &str) -> Option<Space> {
    let named = match width.trim() {
        "thinmathspace" => Some(Space::Thin),
        "mediummathspace" => Some(Space::Medium),
        "thickmathspace" => Some(Space::Thick),
        "verythickmathspace" => Some(Space::Sixteenth),
        "negativethinmathspace" => Some(Space::NegativeThin),
        "negativemediummathspace" => Some(Space::NegativeMedium),
        "negativethickmathspace" => Some(Space::NegativeThick),
        _ => None,
    };
    if named.is_some() {
        return named;
    }
    // The point-sized space is written as the one point width it is; any other point width is
    // outside the model, so only that spelling is taken.
    if width.trim() == "1pt" {
        return Some(Space::OnePoint);
    }
    // Numeric lengths: `em` is the unit of the model, `mu` is 1/18 em.
    let (number, unit) = match width.trim().strip_suffix("em") {
        Some(number) => (number, 1.0),
        None => {
            let number = width.trim().strip_suffix("mu")?;
            (number, 1.0 / 18.0)
        }
    };
    let em = number.trim().parse::<f64>().ok()? * unit;
    const GRID: [(f64, Space); 10] = [
        (0.0, Space::ZeroWidth),
        (3.0 / 18.0, Space::Thin),
        (4.0 / 18.0, Space::Medium),
        (5.0 / 18.0, Space::Thick),
        (6.0 / 18.0, Space::Sixteenth),
        (1.0, Space::Quad),
        (2.0, Space::DoubleQuad),
        (-3.0 / 18.0, Space::NegativeThin),
        (-4.0 / 18.0, Space::NegativeMedium),
        (-5.0 / 18.0, Space::NegativeThick),
    ];
    GRID.iter()
        .find(|(grid, _)| (grid - em).abs() < 1e-4)
        .map(|(_, space)| *space)
}

/// The character that stands for an accent kind in markup, the inverse of [`accent_kind`].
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
        // MathML has no X cross-out and no joint status mark. The upward slash and the overbar
        // stand in for them, and both read back as the kind their character names.
        AccentKind::CrossStrike => '\u{0338}',
        AccentKind::JointStatus => '\u{00AF}',
        // A shape a later version adds is written as the plain hat.
        _ => '^',
    }
}

/// Inverse of [`accent_char`], also accepting the plain caret for a hat.
pub(crate) fn accent_kind(ch: char) -> Option<AccentKind> {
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
    KINDS.into_iter().find(|kind| accent_char(*kind) == ch)
}

/// The delimiter pair spelled by an opening and a closing character, `None` meaning "draw
/// nothing".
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

/// Horizontal alignment as MathML writes it.
pub(crate) fn side_name(side: Side) -> &'static str {
    match side {
        Side::Center => "center",
        Side::Left => "left",
        Side::Right => "right",
        // MathML spells a column left, centred or right only. Relation and decimal alignment
        // have no value of their own, so a table using them writes centred columns; the aligned
        // environment carries the same intent with its alignment points.
        Side::AtRelation | Side::AtDecimal => "center",
        // An alignment a later version adds writes as centred.
        _ => "center",
    }
}

/// Inverse of [`side_name`].
pub(crate) fn side_of_name(name: &str) -> Option<Side> {
    match name.trim() {
        "center" => Some(Side::Center),
        "left" => Some(Side::Left),
        "right" => Some(Side::Right),
        _ => None,
    }
}

/// Partition line style as MathML writes it.
///
/// MathML names solid and dashed lines only. `dotted` is written for the tree's dotted style so
/// that a table this crate writes reads back with all four styles; a reader that does not know
/// the value draws no line.
pub(crate) fn line_name(style: LineStyle) -> &'static str {
    match style {
        LineStyle::None => "none",
        LineStyle::Solid => "solid",
        LineStyle::Dashed => "dashed",
        LineStyle::Dotted => "dotted",
        // A line style a later version adds draws no line.
        _ => "none",
    }
}

/// Inverse of [`line_name`]. A value this crate cannot draw names no line.
pub(crate) fn line_of_name(name: &str) -> LineStyle {
    match name.trim() {
        "solid" => LineStyle::Solid,
        "dashed" => LineStyle::Dashed,
        "dotted" => LineStyle::Dotted,
        _ => LineStyle::None,
    }
}

/// How a table sits on its line, as MathML writes it.
pub(crate) fn table_align_name(align: VerticalAlign) -> &'static str {
    match align {
        VerticalAlign::Top => "top",
        VerticalAlign::Bottom => "bottom",
        // MathML centres the whole table on the baseline, which is the tree's centred setting;
        // the default, `baseline`, is the middle line's baseline.
        VerticalAlign::Centered => "center",
        VerticalAlign::Center => "baseline",
        VerticalAlign::Axis => "axis",
        // An alignment a later version adds writes as the baseline.
        _ => "baseline",
    }
}

/// Inverse of [`table_align_name`].
pub(crate) fn table_align_of_name(name: &str) -> Option<VerticalAlign> {
    match name.trim() {
        "top" => Some(VerticalAlign::Top),
        "bottom" => Some(VerticalAlign::Bottom),
        "center" => Some(VerticalAlign::Centered),
        "baseline" => Some(VerticalAlign::Center),
        "axis" => Some(VerticalAlign::Axis),
        _ => None,
    }
}

/// Cluster marker for the table kinds MathML has no attribute for.
pub(crate) fn kind_marker(kind: MatrixKind) -> Option<&'static str> {
    match kind {
        MatrixKind::Matrix => None,
        MatrixKind::Cases => Some("mt-cases"),
        MatrixKind::Aligned => Some("mt-aligned"),
        MatrixKind::Array => Some("mt-array"),
        MatrixKind::Pile => Some("mt-pile"),
        MatrixKind::LongDivision => Some("mt-long-division"),
        // A table kind a later version adds has no marker.
        _ => None,
    }
}

/// Inverse of [`kind_marker`].
pub(crate) fn kind_of_marker(token: &str) -> Option<MatrixKind> {
    Some(match token {
        "mt-cases" => MatrixKind::Cases,
        "mt-aligned" => MatrixKind::Aligned,
        "mt-array" => MatrixKind::Array,
        "mt-pile" => MatrixKind::Pile,
        "mt-long-division" => MatrixKind::LongDivision,
        _ => return None,
    })
}

/// Fold a list of per-column alignments into the tree's `align`/`columns` pair.
///
/// A list whose entries all agree is the same construct as an `align` default, so it becomes one;
/// a mixed list keeps every entry and neutralises `align`, since `columns` overrides it anyway.
pub(crate) fn fold_columns(columns: Vec<Side>) -> (Side, Vec<Side>) {
    match columns.split_first() {
        None => (Side::Center, Vec::new()),
        Some((first, rest)) if rest.iter().all(|side| side == first) => (*first, Vec::new()),
        Some(_) => (Side::Center, columns),
    }
}
