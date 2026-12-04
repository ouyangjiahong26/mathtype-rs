//! Palette contents: the groups of symbols and templates an author picks from.
//!
//! Groups are plain data so the windowing layer can render them without knowing what a template
//! is, and so tests can walk them.
//!
//! The symbol palettes follow MathType's symbol toolbar (manual 6.9, 8.5.7): ten dropdown panels,
//! in the order the manual lists them. The template palettes follow the template toolbar
//! (8.5.8): the nine panels of 8.5.8.2 to 8.5.8.10, in the manual's order. A palette declares
//! which row it belongs on, because a symbol panel may hold template entries: the embellishment
//! panel decorates a base the same way the accent templates do.

use crate::{BigOperator, Template};
use mt_core::{AccentKind, ArrowKind, Class, Delim, Font, MatrixKind, Space, class_of_char};

/// Which row of the toolbar a palette sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteKind {
    /// Entries insert an atom: a symbol, a space or an alignment point.
    Symbols,
    /// Entries insert a construct with empty slots.
    Templates,
}

/// One entry of a palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PaletteItem {
    /// A character inserted with an explicit class and font.
    Symbol { ch: char, class: Class, font: Font },
    /// A template inserted at the caret.
    Template(Template),
    /// Explicit horizontal space inserted at the caret.
    Space(Space),
    /// An alignment point inserted at the caret.
    Align,
}

impl PaletteItem {
    /// A symbol drawn from the text face, in the class the character carries.
    ///
    /// The class comes from [`mt_core::faces`] rather than the palette entry, because MTEF,
    /// MathML and OMML rebuild it from the character when they read a document back. A palette
    /// entry that carried a different class would change the spacing of its row on reopen.
    pub const fn symbol(ch: char) -> Self {
        PaletteItem::Symbol {
            ch,
            class: class_of_char(ch),
            font: Font::Upright,
        }
    }

    /// A variable drawn in the italic math face.
    pub const fn variable(ch: char) -> Self {
        PaletteItem::Symbol {
            ch,
            class: Class::Ord,
            font: Font::Italic,
        }
    }

    /// A letter drawn in a specific face, for entries that stand for a styled letter.
    ///
    /// The tree keeps the plain letter plus the face, the pair the MTEF reader produces from
    /// MathType's letterlike characters, so a panel entry that saved the character itself would
    /// insert a different node than reopening the equation does.
    pub const fn letter(ch: char, font: Font) -> Self {
        PaletteItem::Symbol {
            ch,
            class: class_of_char(ch),
            font,
        }
    }

    /// Stable identifier for the entry.
    ///
    /// The identifier is written to the user's settings file under `[shortcuts]`, so it must not
    /// follow `Debug` output: renaming an `mt-edit` or `mt-core` variant, field or field order
    /// must leave the text alone. The outer match lists all fields and has no wildcard, so a new
    /// variant or field fails to compile until its identifier is chosen. Once released, an
    /// identifier only gains additions.
    pub fn id(self) -> String {
        match self {
            // The class comes from the character and face, so it does not enter the identifier.
            PaletteItem::Symbol { ch, class: _, font } => {
                format!("symbol:U+{:04X}:{}", ch as u32, font_key(font))
            }
            PaletteItem::Template(template) => format!("template:{}", template_key(template)),
            PaletteItem::Space(space) => format!("space:{}", space_key(space)),
            PaletteItem::Align => "align".to_owned(),
        }
    }
}

/// The identifier of a font face.
fn font_key(font: Font) -> &'static str {
    match font {
        Font::Italic => "italic",
        Font::Upright => "upright",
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
        Font::Fences => "fences",
        Font::Euclid => "euclid",
        Font::EuclidItalic => "euclid-italic",
        Font::EuclidBold => "euclid-bold",
        Font::EuclidBoldItalic => "euclid-bold-italic",
        Font::EuclidSymbol => "euclid-symbol",
        Font::EuclidSymbolItalic => "euclid-symbol-italic",
        Font::EuclidSymbolBold => "euclid-symbol-bold",
        Font::EuclidSymbolBoldItalic => "euclid-symbol-bold-italic",
        Font::EuclidExtra => "euclid-extra",
        Font::EuclidExtraBold => "euclid-extra-bold",
        // A face from a later version has no shortcut key of its own.
        _ => "unknown",
    }
}

/// The identifier of a template. Templates of one family differ by parameters written after the
/// family name, separated by dots.
fn template_key(template: Template) -> String {
    match template {
        Template::Fraction => "fraction".to_owned(),
        Template::SmallFraction => "fraction.small".to_owned(),
        Template::DiagonalFraction => "fraction.diagonal".to_owned(),
        Template::SmallDiagonalFraction => "fraction.diagonal.small".to_owned(),
        Template::SlashFraction => "fraction.slash".to_owned(),
        Template::Binomial => "binomial".to_owned(),
        Template::SquareRoot => "root".to_owned(),
        Template::NthRoot => "root.nth".to_owned(),
        Template::LongDivision => "long-division".to_owned(),
        Template::LongDivisionWithQuotient => "long-division.quotient".to_owned(),
        Template::Superscript => "superscript".to_owned(),
        Template::Subscript => "subscript".to_owned(),
        Template::SubSuperscript => "subsuperscript".to_owned(),
        Template::LeftScripts { sub, sup } => {
            format!("left-scripts.{}", scripts_key(sub, sup))
        }
        Template::LimitAbove => "limit-above".to_owned(),
        Template::LimitBelow => "limit-below".to_owned(),
        Template::LimitBoth => "limit-both".to_owned(),
        Template::BigOp {
            operator,
            limits,
            sub,
            sup,
        } => format!(
            "big-op.{}.{}",
            big_operator_key(operator),
            limits_key(limits, sub, sup)
        ),
        Template::LargeOperator { limits, sub, sup } => {
            format!("large-operator.{}", limits_key(limits, sub, sup))
        }
        Template::OverBar => "over-bar".to_owned(),
        Template::UnderBar => "under-bar".to_owned(),
        Template::OverBrace => "over-brace".to_owned(),
        Template::UnderBrace => "under-brace".to_owned(),
        Template::OverArrow => "over-arrow".to_owned(),
        Template::UnderArrow => "under-arrow".to_owned(),
        Template::LabeledBrace(kind) => format!("labeled-brace.{}", accent_key(kind)),
        Template::Fence(open, close) => {
            format!("fence.{}.{}", delim_key(open), delim_key(close))
        }
        Template::BraKet => "bra-ket".to_owned(),
        Template::Matrix {
            rows,
            cols,
            kind,
            delims,
        } => {
            let shape = format!("matrix.{}.{}x{cols}", matrix_kind_key(kind), rows);
            match delims {
                Some((open, close)) => {
                    format!("{shape}.{}.{}", delim_key(open), delim_key(close))
                }
                None => shape,
            }
        }
        Template::Accent(kind) => format!("accent.{}", accent_key(kind)),
        Template::UnderAccent(kind) => format!("under-accent.{}", accent_key(kind)),
        Template::LabeledArrow { arrow, over, under } => format!(
            "labeled-arrow.{}.{}",
            arrow_key(arrow),
            labels_key(over, under)
        ),
        Template::Function(name) => format!("function.{name}"),
        Template::Pile => "pile".to_owned(),
    }
}

/// The identifier of a space, named after its width.
fn space_key(space: Space) -> &'static str {
    match space {
        Space::Thin => "thin",
        Space::Medium => "medium",
        Space::Thick => "thick",
        Space::Sixteenth => "sixteenth",
        Space::Quad => "quad",
        Space::DoubleQuad => "double-quad",
        Space::ZeroWidth => "zero-width",
        Space::OnePoint => "one-point",
        Space::NegativeThin => "negative-thin",
        Space::NegativeMedium => "negative-medium",
        Space::NegativeThick => "negative-thick",
        _ => "unknown",
    }
}

/// The identifier of a large operator.
fn big_operator_key(operator: BigOperator) -> &'static str {
    match operator {
        BigOperator::Sum => "sum",
        BigOperator::Product => "product",
        BigOperator::Coproduct => "coproduct",
        BigOperator::Intersection => "intersection",
        BigOperator::Union => "union",
        BigOperator::Integral => "integral",
        BigOperator::DoubleIntegral => "double-integral",
        BigOperator::TripleIntegral => "triple-integral",
        BigOperator::ContourIntegral => "contour-integral",
        BigOperator::AreaIntegral => "area-integral",
        BigOperator::VolumeIntegral => "volume-integral",
        BigOperator::CounterClockwiseLoop => "counterclockwise-loop",
        BigOperator::ClockwiseLoop => "clockwise-loop",
    }
}

/// The identifier of a delimiter. A custom character is written as its code point, not as the
/// character's `Debug` escape.
fn delim_key(delim: Delim) -> String {
    let key = match delim {
        Delim::Paren => "paren",
        Delim::Bracket => "bracket",
        Delim::Brace => "brace",
        Delim::Abs => "abs",
        Delim::Norm => "norm",
        Delim::Angle => "angle",
        Delim::Floor => "floor",
        Delim::Ceil => "ceil",
        Delim::None => "none",
        Delim::Custom(ch) => return format!("custom-U+{:04X}", ch as u32),
        Delim::Arrow => "arrow",
        Delim::DoubleBar => "double-bar",
        _ => "unknown",
    };
    key.to_owned()
}

/// The identifier of a table kind.
fn matrix_kind_key(kind: MatrixKind) -> &'static str {
    match kind {
        MatrixKind::Matrix => "matrix",
        MatrixKind::Cases => "cases",
        MatrixKind::Aligned => "aligned",
        MatrixKind::Array => "array",
        MatrixKind::Pile => "pile",
        MatrixKind::LongDivision => "long-division",
        _ => "unknown",
    }
}

/// The identifier of an accent shape.
fn accent_key(kind: AccentKind) -> &'static str {
    match kind {
        AccentKind::Hat => "hat",
        AccentKind::WideHat => "wide-hat",
        AccentKind::Tilde => "tilde",
        AccentKind::WideTilde => "wide-tilde",
        AccentKind::Bar => "bar",
        AccentKind::Vector => "vector",
        AccentKind::Dot => "dot",
        AccentKind::DoubleDot => "double-dot",
        AccentKind::TripleDot => "triple-dot",
        AccentKind::QuadDot => "quad-dot",
        AccentKind::Breve => "breve",
        AccentKind::Check => "check",
        AccentKind::Acute => "acute",
        AccentKind::Grave => "grave",
        AccentKind::Circle => "circle",
        AccentKind::OverBrace => "over-brace",
        AccentKind::UnderBrace => "under-brace",
        AccentKind::OverBracket => "over-bracket",
        AccentKind::UnderBracket => "under-bracket",
        AccentKind::OverParen => "over-paren",
        AccentKind::UnderParen => "under-paren",
        AccentKind::ArrowRight => "arrow-right",
        AccentKind::ArrowLeft => "arrow-left",
        AccentKind::HarpoonRight => "harpoon-right",
        AccentKind::HarpoonLeft => "harpoon-left",
        AccentKind::DoubleArrow => "double-arrow",
        AccentKind::Line => "line",
        AccentKind::Strike => "strike",
        AccentKind::StrikeUp => "strike-up",
        AccentKind::StrikeDown => "strike-down",
        AccentKind::CrossStrike => "cross-strike",
        AccentKind::Arc => "arc",
        AccentKind::JointStatus => "joint-status",
        _ => "unknown",
    }
}

/// The identifier of a labeled arrow shape.
fn arrow_key(arrow: ArrowKind) -> &'static str {
    match arrow {
        ArrowKind::Right => "right",
        ArrowKind::Left => "left",
        ArrowKind::DoubleHeaded => "double-headed",
        ArrowKind::Double => "double",
        ArrowKind::LargeOverSmall => "large-over-small",
        ArrowKind::SmallOverLarge => "small-over-large",
        ArrowKind::Harpoons => "harpoons",
        ArrowKind::LargeOverSmallHarpoons => "large-over-small-harpoons",
        ArrowKind::SmallOverLargeHarpoons => "small-over-large-harpoons",
        _ => "unknown",
    }
}

/// Which of the sub- and superscript slots a template has.
fn scripts_key(sub: bool, sup: bool) -> &'static str {
    match (sub, sup) {
        (true, true) => "sub-sup",
        (true, false) => "sub",
        (false, true) => "sup",
        (false, false) => "none",
    }
}

/// Where a large operator's limits sit and which of them it has.
fn limits_key(limits: bool, sub: bool, sup: bool) -> String {
    if !sub && !sup {
        return "none".to_owned();
    }
    let place = if limits { "limits" } else { "scripts" };
    format!("{place}-{}", scripts_key(sub, sup))
}

/// Which label slots a labeled arrow has.
fn labels_key(over: bool, under: bool) -> &'static str {
    match (over, under) {
        (true, true) => "over-under",
        (true, false) => "over",
        (false, true) => "under",
        (false, false) => "none",
    }
}

/// A named group of palette entries laid out in columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Stable identifier for the panel. Display text lives in the application's language table;
    /// the library only carries this key.
    pub id: &'static str,
    /// Row of the toolbar the palette belongs on. Only the toolbar palettes are split into the
    /// two rows; the category palettes always draw as one bar.
    pub kind: PaletteKind,
    pub columns: &'static [&'static [PaletteItem]],
}

/// Every palette of the editor toolbar, in toolbar order: the ten symbol panels first, then the
/// nine template panels of the manual.
pub fn palettes() -> &'static [Palette] {
    &PALETTES
}

/// A large operator entry with the given limit arrangement.
const fn big_op(operator: BigOperator, limits: bool, sub: bool, sup: bool) -> PaletteItem {
    PaletteItem::Template(Template::BigOp {
        operator,
        limits,
        sub,
        sup,
    })
}

/// A large operator entry whose glyph the author types.
const fn large_operator(limits: bool, sub: bool, sup: bool) -> PaletteItem {
    PaletteItem::Template(Template::LargeOperator { limits, sub, sup })
}

/// A left-script entry with the given scripts.
const fn left_scripts(sub: bool, sup: bool) -> PaletteItem {
    PaletteItem::Template(Template::LeftScripts { sub, sup })
}

/// A labeled arrow entry with the given text slots.
const fn labeled_arrow(arrow: ArrowKind, over: bool, under: bool) -> PaletteItem {
    PaletteItem::Template(Template::LabeledArrow { arrow, over, under })
}

/// A table entry of the given shape.
const fn matrix(
    rows: usize,
    cols: usize,
    kind: MatrixKind,
    delims: Option<(Delim, Delim)>,
) -> PaletteItem {
    PaletteItem::Template(Template::Matrix {
        rows,
        cols,
        kind,
        delims,
    })
}

static PALETTES: [Palette; 19] = [
    // 1. relations (manual 8.5.7.2)
    Palette {
        id: "relations",
        kind: PaletteKind::Symbols,
        columns: &[
            &[
                PaletteItem::symbol('\u{2264}'),
                PaletteItem::symbol('\u{2265}'),
                PaletteItem::symbol('\u{226A}'),
                PaletteItem::symbol('\u{226B}'),
                PaletteItem::symbol('\u{227A}'),
                PaletteItem::symbol('\u{227B}'),
            ],
            &[
                PaletteItem::symbol('\u{22B2}'),
                PaletteItem::symbol('\u{22B3}'),
                PaletteItem::symbol('\u{223C}'),
                PaletteItem::symbol('\u{2248}'),
                PaletteItem::symbol('\u{2243}'),
                PaletteItem::symbol('\u{2245}'),
            ],
            &[
                PaletteItem::symbol('\u{2260}'),
                PaletteItem::symbol('\u{2261}'),
                PaletteItem::symbol('\u{225C}'),
                PaletteItem::symbol('\u{2259}'),
                PaletteItem::symbol('\u{2250}'),
                PaletteItem::symbol('\u{221D}'),
            ],
        ],
    },
    // 2. spaces and ellipses (manual 8.5.7.3)
    Palette {
        id: "spaces",
        kind: PaletteKind::Symbols,
        columns: &[
            &[
                PaletteItem::Align,
                PaletteItem::Space(Space::ZeroWidth),
                PaletteItem::Space(Space::OnePoint),
                PaletteItem::Space(Space::Thin),
                PaletteItem::Space(Space::Thick),
                PaletteItem::Space(Space::Quad),
            ],
            &[
                PaletteItem::symbol('\u{2026}'),
                PaletteItem::symbol('\u{22EF}'),
                PaletteItem::symbol('\u{22EE}'),
                PaletteItem::symbol('\u{22F0}'),
                PaletteItem::symbol('\u{22F1}'),
            ],
        ],
    },
    // 3. embellishments (manual 8.5.7.4)
    Palette {
        id: "embellishments",
        kind: PaletteKind::Symbols,
        columns: &[
            &[
                PaletteItem::symbol('\u{2032}'),
                PaletteItem::symbol('\u{2033}'),
                PaletteItem::symbol('\u{2034}'),
                PaletteItem::symbol('\u{2035}'),
                PaletteItem::symbol('\u{0338}'),
                PaletteItem::Template(Template::Accent(AccentKind::Strike)),
            ],
            &[
                PaletteItem::symbol('\u{20E5}'),
                PaletteItem::symbol('\u{2571}'),
                PaletteItem::symbol('\u{2572}'),
                PaletteItem::Template(Template::Accent(AccentKind::Dot)),
                PaletteItem::Template(Template::Accent(AccentKind::DoubleDot)),
                PaletteItem::Template(Template::Accent(AccentKind::TripleDot)),
            ],
            &[
                PaletteItem::Template(Template::Accent(AccentKind::QuadDot)),
                PaletteItem::Template(Template::UnderAccent(AccentKind::Dot)),
                PaletteItem::Template(Template::UnderAccent(AccentKind::DoubleDot)),
                PaletteItem::Template(Template::UnderAccent(AccentKind::TripleDot)),
                PaletteItem::Template(Template::UnderAccent(AccentKind::QuadDot)),
                PaletteItem::Template(Template::OverBar),
            ],
            &[
                PaletteItem::Template(Template::Accent(AccentKind::Tilde)),
                PaletteItem::symbol('\u{0311}'),
                PaletteItem::symbol('\u{0306}'),
                PaletteItem::Template(Template::Accent(AccentKind::Hat)),
                PaletteItem::Template(Template::UnderBar),
                PaletteItem::Template(Template::UnderAccent(AccentKind::Tilde)),
            ],
            &[
                PaletteItem::symbol('\u{032F}'),
                PaletteItem::symbol('\u{032E}'),
                PaletteItem::Template(Template::Accent(AccentKind::ArrowRight)),
                PaletteItem::Template(Template::Accent(AccentKind::ArrowLeft)),
                PaletteItem::symbol('\u{20E1}'),
                PaletteItem::symbol('\u{20D1}'),
            ],
            &[
                PaletteItem::symbol('\u{20D0}'),
                PaletteItem::Template(Template::UnderAccent(AccentKind::ArrowRight)),
                PaletteItem::Template(Template::UnderAccent(AccentKind::ArrowLeft)),
                PaletteItem::symbol('\u{20EC}'),
                PaletteItem::symbol('\u{20ED}'),
            ],
        ],
    },
    // 4. operators (manual 8.5.7.5)
    Palette {
        id: "operators",
        kind: PaletteKind::Symbols,
        columns: &[
            &[
                PaletteItem::symbol('\u{00B1}'),
                PaletteItem::symbol('\u{2213}'),
                PaletteItem::symbol('\u{00D7}'),
                PaletteItem::symbol('\u{2217}'),
                PaletteItem::symbol('\u{00F7}'),
                PaletteItem::symbol('\u{2295}'),
            ],
            &[
                PaletteItem::symbol('\u{2297}'),
                PaletteItem::symbol('\u{2299}'),
                PaletteItem::symbol('\u{22C5}'),
                PaletteItem::symbol('\u{2219}'),
                PaletteItem::symbol('\u{2022}'),
                PaletteItem::symbol('\u{2218}'),
            ],
            &[
                PaletteItem::symbol('\u{27E8}'),
                PaletteItem::symbol('\u{27E9}'),
                PaletteItem::symbol('\u{27E6}'),
                PaletteItem::symbol('\u{27E7}'),
            ],
        ],
    },
    // 5. arrows (manual 8.5.7.6)
    Palette {
        id: "arrows",
        kind: PaletteKind::Symbols,
        columns: &[
            &[
                PaletteItem::symbol('\u{2194}'),
                PaletteItem::symbol('\u{2192}'),
                PaletteItem::symbol('\u{2190}'),
                PaletteItem::symbol('\u{2195}'),
                PaletteItem::symbol('\u{2191}'),
                PaletteItem::symbol('\u{2193}'),
            ],
            &[
                PaletteItem::symbol('\u{21D4}'),
                PaletteItem::symbol('\u{21D2}'),
                PaletteItem::symbol('\u{21D0}'),
                PaletteItem::symbol('\u{21D5}'),
                PaletteItem::symbol('\u{21D1}'),
                PaletteItem::symbol('\u{21D3}'),
            ],
            &[
                PaletteItem::symbol('\u{21D7}'),
                PaletteItem::symbol('\u{2197}'),
                PaletteItem::symbol('\u{2199}'),
                PaletteItem::symbol('\u{21D8}'),
                PaletteItem::symbol('\u{2198}'),
                PaletteItem::symbol('\u{2196}'),
            ],
            &[
                PaletteItem::symbol('\u{21C4}'),
                PaletteItem::symbol('\u{2942}'),
                PaletteItem::symbol('\u{21C6}'),
                PaletteItem::symbol('\u{21CC}'),
                PaletteItem::symbol('\u{2968}'),
                PaletteItem::symbol('\u{2966}'),
            ],
            &[
                PaletteItem::symbol('\u{21A6}'),
                PaletteItem::symbol('\u{21B5}'),
            ],
        ],
    },
    // 6. logic (manual 8.5.7.7)
    Palette {
        id: "logic",
        kind: PaletteKind::Symbols,
        columns: &[
            &[
                PaletteItem::symbol('\u{2234}'),
                PaletteItem::symbol('\u{2235}'),
                PaletteItem::symbol('\u{220D}'),
                PaletteItem::symbol('\u{2203}'),
                PaletteItem::symbol('\u{2200}'),
                PaletteItem::symbol('\u{00AC}'),
            ],
            &[
                PaletteItem::symbol('\u{2227}'),
                PaletteItem::symbol('\u{2228}'),
            ],
        ],
    },
    // 7. set theory (manual 8.5.7.8)
    Palette {
        id: "set-theory",
        kind: PaletteKind::Symbols,
        columns: &[
            &[
                PaletteItem::symbol('\u{2208}'),
                PaletteItem::symbol('\u{2209}'),
                PaletteItem::symbol('\u{222A}'),
                PaletteItem::symbol('\u{2229}'),
                PaletteItem::symbol('\u{22C3}'),
                PaletteItem::symbol('\u{22C2}'),
            ],
            &[
                PaletteItem::symbol('\u{2282}'),
                PaletteItem::symbol('\u{2283}'),
                PaletteItem::symbol('\u{2286}'),
                PaletteItem::symbol('\u{2287}'),
                PaletteItem::symbol('\u{2284}'),
                PaletteItem::symbol('\u{2205}'),
            ],
        ],
    },
    // 8. miscellaneous (manual 8.5.7.9)
    Palette {
        id: "miscellaneous",
        kind: PaletteKind::Symbols,
        columns: &[
            &[
                PaletteItem::symbol('\u{2202}'),
                PaletteItem::symbol('\u{2118}'),
                PaletteItem::letter('I', Font::Fraktur),
                PaletteItem::letter('R', Font::Fraktur),
                PaletteItem::symbol('\u{2135}'),
                PaletteItem::symbol('\u{210F}'),
            ],
            &[
                PaletteItem::symbol('\u{019B}'),
                PaletteItem::symbol('\u{2113}'),
                PaletteItem::letter('R', Font::DoubleStruck),
                PaletteItem::letter('Z', Font::DoubleStruck),
                PaletteItem::letter('C', Font::DoubleStruck),
                PaletteItem::letter('Q', Font::DoubleStruck),
            ],
            &[
                PaletteItem::letter('N', Font::DoubleStruck),
                PaletteItem::symbol('\u{221E}'),
                PaletteItem::symbol('\u{03A9}'),
                PaletteItem::symbol('\u{2127}'),
                PaletteItem::symbol('\u{2020}'),
                PaletteItem::symbol('\u{0394}'),
            ],
            &[
                PaletteItem::symbol('\u{2207}'),
                PaletteItem::symbol('\u{22C4}'),
                PaletteItem::symbol('\u{2211}'),
                PaletteItem::symbol('\u{220F}'),
                PaletteItem::symbol('\u{2210}'),
                PaletteItem::symbol('\u{222B}'),
            ],
            &[
                PaletteItem::symbol('\u{00B0}'),
                PaletteItem::symbol('\u{2220}'),
                PaletteItem::symbol('\u{2221}'),
                PaletteItem::symbol('\u{2222}'),
                PaletteItem::symbol('\u{22A5}'),
                PaletteItem::symbol('\u{2225}'),
            ],
            &[
                PaletteItem::symbol('\u{25B3}'),
                PaletteItem::symbol('\u{25A1}'),
                PaletteItem::symbol('\u{25AD}'),
                PaletteItem::symbol('\u{25B1}'),
                PaletteItem::symbol('\u{25CB}'),
            ],
        ],
    },
    // 9. lowercase Greek (manual 8.5.7.10)
    Palette {
        id: "greek-lowercase",
        kind: PaletteKind::Symbols,
        columns: &[
            &[
                PaletteItem::variable('\u{03B1}'),
                PaletteItem::variable('\u{03B2}'),
                PaletteItem::variable('\u{03C7}'),
                PaletteItem::variable('\u{03B4}'),
                PaletteItem::variable('\u{03B5}'),
                PaletteItem::variable('\u{03D5}'),
            ],
            &[
                PaletteItem::variable('\u{03C6}'),
                PaletteItem::variable('\u{03B3}'),
                PaletteItem::variable('\u{03B7}'),
                PaletteItem::variable('\u{03B9}'),
                PaletteItem::variable('\u{03BA}'),
                PaletteItem::variable('\u{03BB}'),
            ],
            &[
                PaletteItem::variable('\u{03BC}'),
                PaletteItem::variable('\u{03BD}'),
                PaletteItem::variable('\u{03BF}'),
                PaletteItem::variable('\u{03C0}'),
                PaletteItem::variable('\u{03D6}'),
                PaletteItem::variable('\u{03B8}'),
            ],
            &[
                PaletteItem::variable('\u{03D1}'),
                PaletteItem::variable('\u{03C1}'),
                PaletteItem::variable('\u{03C3}'),
                PaletteItem::variable('\u{03C2}'),
                PaletteItem::variable('\u{03C4}'),
                PaletteItem::variable('\u{03C5}'),
            ],
            &[
                PaletteItem::variable('\u{03C9}'),
                PaletteItem::variable('\u{03BE}'),
                PaletteItem::variable('\u{03C8}'),
                PaletteItem::variable('\u{03B6}'),
            ],
        ],
    },
    // 10. uppercase Greek (manual 8.5.7.11)
    Palette {
        id: "greek-uppercase",
        kind: PaletteKind::Symbols,
        columns: &[
            &[
                PaletteItem::variable('\u{0391}'),
                PaletteItem::variable('\u{0392}'),
                PaletteItem::variable('\u{03A7}'),
                PaletteItem::variable('\u{0394}'),
                PaletteItem::variable('\u{0395}'),
                PaletteItem::variable('\u{03A6}'),
            ],
            &[
                PaletteItem::variable('\u{0393}'),
                PaletteItem::variable('\u{0397}'),
                PaletteItem::variable('\u{0399}'),
                PaletteItem::variable('\u{039A}'),
                PaletteItem::variable('\u{039B}'),
                PaletteItem::variable('\u{039C}'),
            ],
            &[
                PaletteItem::variable('\u{039D}'),
                PaletteItem::variable('\u{039F}'),
                PaletteItem::variable('\u{03A0}'),
                PaletteItem::variable('\u{0398}'),
                PaletteItem::variable('\u{03A1}'),
                PaletteItem::variable('\u{03A3}'),
            ],
            &[
                PaletteItem::variable('\u{03A4}'),
                // MathType draws capital upsilon with a hook in place of the plain letter.
                PaletteItem::variable('\u{03D2}'),
                PaletteItem::variable('\u{03A9}'),
                PaletteItem::variable('\u{039E}'),
                PaletteItem::variable('\u{03A8}'),
                PaletteItem::variable('\u{0396}'),
            ],
        ],
    },
    // 11. fences (manual 8.5.8.2)
    Palette {
        id: "fences",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                PaletteItem::Template(Template::Fence(Delim::Paren, Delim::Paren)),
                PaletteItem::Template(Template::Fence(Delim::Bracket, Delim::Bracket)),
                PaletteItem::Template(Template::Fence(Delim::Brace, Delim::Brace)),
                PaletteItem::Template(Template::Fence(Delim::Angle, Delim::Angle)),
            ],
            &[
                PaletteItem::Template(Template::Fence(Delim::Abs, Delim::Abs)),
                PaletteItem::Template(Template::Fence(Delim::Norm, Delim::Norm)),
                PaletteItem::Template(Template::Fence(Delim::Floor, Delim::Floor)),
                PaletteItem::Template(Template::Fence(Delim::Ceil, Delim::Ceil)),
            ],
            // Intervals whose two sides are not a matched pair.
            &[
                PaletteItem::Template(Template::Fence(Delim::Custom('['), Delim::Custom(')'))),
                PaletteItem::Template(Template::Fence(Delim::Custom('('), Delim::Custom(']'))),
                PaletteItem::Template(Template::Fence(Delim::Custom(']'), Delim::Custom('['))),
                PaletteItem::Template(Template::Fence(Delim::Custom('['), Delim::Custom('['))),
                PaletteItem::Template(Template::Fence(Delim::Custom(']'), Delim::Custom(']'))),
            ],
            // Bra-ket notation.
            &[
                PaletteItem::Template(Template::Fence(Delim::Angle, Delim::Abs)),
                PaletteItem::Template(Template::Fence(Delim::Abs, Delim::Angle)),
                PaletteItem::Template(Template::BraKet),
            ],
            // Open brackets: one side drawn, the other absent.
            &[
                PaletteItem::Template(Template::Fence(Delim::Paren, Delim::None)),
                PaletteItem::Template(Template::Fence(Delim::None, Delim::Paren)),
                PaletteItem::Template(Template::Fence(Delim::Bracket, Delim::None)),
                PaletteItem::Template(Template::Fence(Delim::None, Delim::Bracket)),
                PaletteItem::Template(Template::Fence(Delim::Brace, Delim::None)),
                PaletteItem::Template(Template::Fence(Delim::None, Delim::Brace)),
            ],
            &[
                PaletteItem::Template(Template::Fence(Delim::Angle, Delim::None)),
                PaletteItem::Template(Template::Fence(Delim::None, Delim::Angle)),
                PaletteItem::Template(Template::Fence(Delim::Abs, Delim::None)),
                PaletteItem::Template(Template::Fence(Delim::None, Delim::Abs)),
                PaletteItem::Template(Template::Fence(Delim::Norm, Delim::None)),
                PaletteItem::Template(Template::Fence(Delim::None, Delim::Norm)),
            ],
            &[
                PaletteItem::Template(Template::Fence(Delim::Custom('\u{27E6}'), Delim::None)),
                PaletteItem::Template(Template::Fence(Delim::None, Delim::Custom('\u{27E7}'))),
                PaletteItem::Template(Template::LabeledBrace(AccentKind::OverBrace)),
                PaletteItem::Template(Template::LabeledBrace(AccentKind::UnderBrace)),
                PaletteItem::Template(Template::LabeledBrace(AccentKind::OverBracket)),
                PaletteItem::Template(Template::LabeledBrace(AccentKind::UnderBracket)),
            ],
        ],
    },
    // 12. fractions and radicals (manual 8.5.8.3)
    Palette {
        id: "fractions",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                PaletteItem::Template(Template::Fraction),
                PaletteItem::Template(Template::SmallFraction),
                PaletteItem::Template(Template::DiagonalFraction),
                PaletteItem::Template(Template::SmallDiagonalFraction),
            ],
            &[
                PaletteItem::Template(Template::SlashFraction),
                PaletteItem::Template(Template::SquareRoot),
                PaletteItem::Template(Template::NthRoot),
            ],
            &[
                PaletteItem::Template(Template::LongDivision),
                PaletteItem::Template(Template::LongDivisionWithQuotient),
            ],
        ],
    },
    // 13. subscripts and superscripts (manual 8.5.8.4)
    Palette {
        id: "scripts",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                PaletteItem::Template(Template::Superscript),
                PaletteItem::Template(Template::Subscript),
                PaletteItem::Template(Template::SubSuperscript),
            ],
            &[
                left_scripts(false, true),
                left_scripts(true, false),
                left_scripts(true, true),
            ],
            &[
                PaletteItem::Template(Template::LimitAbove),
                PaletteItem::Template(Template::LimitBelow),
                PaletteItem::Template(Template::LimitBoth),
            ],
            &[
                large_operator(false, false, true),
                large_operator(false, true, false),
                large_operator(false, true, true),
            ],
            &[
                large_operator(true, false, true),
                large_operator(true, true, false),
                large_operator(true, true, true),
            ],
        ],
    },
    // 14. summation (manual 8.5.8.5)
    Palette {
        id: "summation",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                big_op(BigOperator::Sum, false, false, false),
                big_op(BigOperator::Sum, true, true, false),
                big_op(BigOperator::Sum, true, true, true),
            ],
            &[
                big_op(BigOperator::Sum, false, true, false),
                big_op(BigOperator::Sum, false, true, true),
            ],
        ],
    },
    // 15. integrals (manual 8.5.8.6)
    Palette {
        id: "integrals",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                big_op(BigOperator::Integral, false, false, false),
                big_op(BigOperator::Integral, true, true, true),
                big_op(BigOperator::Integral, false, true, true),
                big_op(BigOperator::Integral, true, true, false),
                big_op(BigOperator::Integral, false, true, false),
            ],
            &[
                big_op(BigOperator::DoubleIntegral, false, false, false),
                big_op(BigOperator::DoubleIntegral, true, true, false),
                big_op(BigOperator::DoubleIntegral, false, true, false),
            ],
            &[
                big_op(BigOperator::TripleIntegral, false, false, false),
                big_op(BigOperator::TripleIntegral, true, true, false),
                big_op(BigOperator::TripleIntegral, false, true, false),
            ],
            &[
                big_op(BigOperator::ContourIntegral, false, false, false),
                big_op(BigOperator::ContourIntegral, true, true, false),
                big_op(BigOperator::ContourIntegral, false, true, false),
            ],
            &[
                big_op(BigOperator::AreaIntegral, false, false, false),
                big_op(BigOperator::AreaIntegral, true, true, false),
                big_op(BigOperator::AreaIntegral, false, true, false),
            ],
            &[
                big_op(BigOperator::VolumeIntegral, false, false, false),
                big_op(BigOperator::VolumeIntegral, true, true, false),
                big_op(BigOperator::VolumeIntegral, false, true, false),
            ],
            &[
                big_op(BigOperator::CounterClockwiseLoop, false, false, false),
                big_op(BigOperator::CounterClockwiseLoop, true, true, false),
                big_op(BigOperator::CounterClockwiseLoop, false, true, false),
            ],
            &[
                big_op(BigOperator::ClockwiseLoop, false, false, false),
                big_op(BigOperator::ClockwiseLoop, true, true, false),
                big_op(BigOperator::ClockwiseLoop, false, true, false),
            ],
        ],
    },
    // 16. underbars and overbars (manual 8.5.8.7)
    Palette {
        id: "bars",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                PaletteItem::Template(Template::Accent(AccentKind::Tilde)),
                PaletteItem::Template(Template::Accent(AccentKind::Hat)),
                PaletteItem::Template(Template::Accent(AccentKind::Arc)),
                PaletteItem::Template(Template::Accent(AccentKind::JointStatus)),
                PaletteItem::Template(Template::OverBar),
            ],
            &[
                PaletteItem::Template(Template::Accent(AccentKind::Line)),
                PaletteItem::Template(Template::UnderBar),
                PaletteItem::Template(Template::UnderAccent(AccentKind::Line)),
                PaletteItem::Template(Template::Accent(AccentKind::ArrowRight)),
                PaletteItem::Template(Template::Accent(AccentKind::ArrowLeft)),
            ],
            &[
                PaletteItem::Template(Template::Accent(AccentKind::HarpoonRight)),
                PaletteItem::Template(Template::Accent(AccentKind::DoubleArrow)),
                PaletteItem::Template(Template::UnderAccent(AccentKind::ArrowRight)),
                PaletteItem::Template(Template::UnderAccent(AccentKind::ArrowLeft)),
                PaletteItem::Template(Template::UnderAccent(AccentKind::HarpoonRight)),
            ],
            &[
                PaletteItem::Template(Template::UnderAccent(AccentKind::DoubleArrow)),
                PaletteItem::Template(Template::Accent(AccentKind::Strike)),
                PaletteItem::Template(Template::Accent(AccentKind::CrossStrike)),
                PaletteItem::Template(Template::Accent(AccentKind::StrikeUp)),
                PaletteItem::Template(Template::Accent(AccentKind::StrikeDown)),
            ],
        ],
    },
    // 17. labeled arrows (manual 8.5.8.8)
    Palette {
        id: "labeled-arrows",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                labeled_arrow(ArrowKind::Right, true, false),
                labeled_arrow(ArrowKind::Right, false, true),
                labeled_arrow(ArrowKind::Right, true, true),
            ],
            &[
                labeled_arrow(ArrowKind::Left, true, false),
                labeled_arrow(ArrowKind::Left, false, true),
                labeled_arrow(ArrowKind::Left, true, true),
            ],
            &[
                labeled_arrow(ArrowKind::DoubleHeaded, true, false),
                labeled_arrow(ArrowKind::DoubleHeaded, false, true),
                labeled_arrow(ArrowKind::DoubleHeaded, true, true),
            ],
            &[
                labeled_arrow(ArrowKind::Double, true, false),
                labeled_arrow(ArrowKind::Double, false, true),
                labeled_arrow(ArrowKind::Double, true, true),
            ],
            &[
                labeled_arrow(ArrowKind::LargeOverSmall, true, false),
                labeled_arrow(ArrowKind::LargeOverSmall, false, true),
                labeled_arrow(ArrowKind::LargeOverSmall, true, true),
            ],
            &[
                labeled_arrow(ArrowKind::SmallOverLarge, true, false),
                labeled_arrow(ArrowKind::SmallOverLarge, false, true),
                labeled_arrow(ArrowKind::SmallOverLarge, true, true),
            ],
            &[
                labeled_arrow(ArrowKind::Harpoons, true, false),
                labeled_arrow(ArrowKind::Harpoons, false, true),
                labeled_arrow(ArrowKind::Harpoons, true, true),
            ],
            &[
                labeled_arrow(ArrowKind::LargeOverSmallHarpoons, true, false),
                labeled_arrow(ArrowKind::LargeOverSmallHarpoons, false, true),
                labeled_arrow(ArrowKind::LargeOverSmallHarpoons, true, true),
            ],
            &[
                labeled_arrow(ArrowKind::SmallOverLargeHarpoons, true, false),
                labeled_arrow(ArrowKind::SmallOverLargeHarpoons, false, true),
                labeled_arrow(ArrowKind::SmallOverLargeHarpoons, true, true),
            ],
        ],
    },
    // 18. products and set theory (manual 8.5.8.9)
    Palette {
        id: "products",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                big_op(BigOperator::Product, false, false, false),
                big_op(BigOperator::Product, true, true, false),
                big_op(BigOperator::Product, true, true, true),
                big_op(BigOperator::Product, false, true, false),
                big_op(BigOperator::Product, false, true, true),
            ],
            &[
                big_op(BigOperator::Coproduct, false, false, false),
                big_op(BigOperator::Coproduct, true, true, false),
                big_op(BigOperator::Coproduct, true, true, true),
                big_op(BigOperator::Coproduct, false, true, false),
                big_op(BigOperator::Coproduct, false, true, true),
            ],
            &[
                big_op(BigOperator::Intersection, false, false, false),
                big_op(BigOperator::Intersection, true, true, false),
                big_op(BigOperator::Intersection, true, true, true),
                big_op(BigOperator::Intersection, false, true, false),
                big_op(BigOperator::Intersection, false, true, true),
            ],
            &[
                big_op(BigOperator::Union, false, false, false),
                big_op(BigOperator::Union, true, true, false),
                big_op(BigOperator::Union, true, true, true),
                big_op(BigOperator::Union, false, true, false),
                big_op(BigOperator::Union, false, true, true),
            ],
        ],
    },
    // 19. matrices (manual 8.5.8.10)
    Palette {
        id: "matrices",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                matrix(1, 2, MatrixKind::Matrix, Some((Delim::Paren, Delim::Paren))),
                matrix(2, 1, MatrixKind::Matrix, Some((Delim::Paren, Delim::Paren))),
                matrix(2, 2, MatrixKind::Matrix, Some((Delim::Paren, Delim::Paren))),
                matrix(3, 3, MatrixKind::Matrix, Some((Delim::Paren, Delim::Paren))),
            ],
            &[
                matrix(1, 3, MatrixKind::Matrix, Some((Delim::Paren, Delim::Paren))),
                matrix(3, 1, MatrixKind::Matrix, Some((Delim::Paren, Delim::Paren))),
                matrix(1, 4, MatrixKind::Matrix, Some((Delim::Paren, Delim::Paren))),
                matrix(4, 1, MatrixKind::Matrix, Some((Delim::Paren, Delim::Paren))),
            ],
            &[
                matrix(4, 4, MatrixKind::Matrix, Some((Delim::Paren, Delim::Paren))),
                matrix(1, 1, MatrixKind::Matrix, Some((Delim::Paren, Delim::Paren))),
                matrix(
                    1,
                    1,
                    MatrixKind::Matrix,
                    Some((Delim::Bracket, Delim::Bracket)),
                ),
                matrix(1, 1, MatrixKind::Matrix, None),
            ],
        ],
    },
];

/// The seven category palettes (Algebra through Geometry): further families of templates
/// and symbols, each behind its own toolbar button beside the symbol and template ones.
pub fn category_palettes() -> &'static [Palette] {
    &CATEGORY_PALETTES
}

static CATEGORY_PALETTES: [Palette; 7] = [
    // Algebra: roots, powers and the rearrangements that go with them.
    Palette {
        id: "category:algebra",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                PaletteItem::Template(Template::Fraction),
                PaletteItem::Template(Template::SlashFraction),
                PaletteItem::Template(Template::Binomial),
            ],
            &[
                PaletteItem::Template(Template::SquareRoot),
                PaletteItem::Template(Template::NthRoot),
            ],
            &[
                PaletteItem::Template(Template::Superscript),
                PaletteItem::Template(Template::Subscript),
                PaletteItem::Template(Template::SubSuperscript),
            ],
            &[
                PaletteItem::Template(Template::Pile),
                PaletteItem::Template(Template::Accent(AccentKind::Bar)),
            ],
        ],
    },
    // Derivatives: the d, the partial, the primes, and the operators they sit next to.
    Palette {
        id: "category:derivatives",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                PaletteItem::variable('d'),
                PaletteItem::symbol('\u{2202}'),
                PaletteItem::symbol('\u{2032}'),
                PaletteItem::symbol('\u{2033}'),
                PaletteItem::symbol('\u{0394}'),
                PaletteItem::symbol('\u{2207}'),
            ],
            &[
                PaletteItem::Template(Template::Fraction),
                PaletteItem::Template(Template::LimitAbove),
                PaletteItem::Template(Template::LimitBelow),
            ],
            &[
                big_op(BigOperator::Integral, false, true, true),
                big_op(BigOperator::DoubleIntegral, false, true, true),
            ],
        ],
    },
    // Statistics: the large operators and the marks distributions are written with.
    Palette {
        id: "category:statistics",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                big_op(BigOperator::Sum, true, true, true),
                big_op(BigOperator::Product, true, true, true),
                big_op(BigOperator::Coproduct, true, true, true),
            ],
            &[
                PaletteItem::Template(Template::Accent(AccentKind::Bar)),
                PaletteItem::Template(Template::OverBar),
                PaletteItem::Template(Template::Accent(AccentKind::Hat)),
            ],
            &[
                PaletteItem::variable('\u{03C3}'),
                PaletteItem::variable('\u{03BC}'),
                PaletteItem::variable('\u{03C1}'),
            ],
            &[
                PaletteItem::Template(Template::Fence(Delim::Paren, Delim::Paren)),
                PaletteItem::Template(Template::Fence(Delim::Bracket, Delim::Bracket)),
            ],
        ],
    },
    // Matrices: the usual shapes, plus the determinant and piecewise forms.
    Palette {
        id: "category:matrices",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                PaletteItem::Template(Template::Matrix {
                    rows: 2,
                    cols: 2,
                    kind: MatrixKind::Matrix,
                    delims: Some((Delim::Paren, Delim::Paren)),
                }),
                PaletteItem::Template(Template::Matrix {
                    rows: 2,
                    cols: 2,
                    kind: MatrixKind::Matrix,
                    delims: Some((Delim::Bracket, Delim::Bracket)),
                }),
                PaletteItem::Template(Template::Matrix {
                    rows: 3,
                    cols: 3,
                    kind: MatrixKind::Matrix,
                    delims: Some((Delim::Paren, Delim::Paren)),
                }),
            ],
            &[
                PaletteItem::Template(Template::Matrix {
                    rows: 2,
                    cols: 2,
                    kind: MatrixKind::Matrix,
                    delims: Some((Delim::Abs, Delim::Abs)),
                }),
                PaletteItem::Template(Template::Matrix {
                    rows: 2,
                    cols: 1,
                    kind: MatrixKind::Cases,
                    delims: Some((Delim::Brace, Delim::None)),
                }),
                PaletteItem::Template(Template::Matrix {
                    rows: 2,
                    cols: 1,
                    kind: MatrixKind::Aligned,
                    delims: None,
                }),
            ],
            &[
                PaletteItem::Template(Template::Matrix {
                    rows: 1,
                    cols: 2,
                    kind: MatrixKind::Matrix,
                    delims: Some((Delim::Paren, Delim::Paren)),
                }),
                PaletteItem::Template(Template::Matrix {
                    rows: 3,
                    cols: 1,
                    kind: MatrixKind::Matrix,
                    delims: Some((Delim::Bracket, Delim::Bracket)),
                }),
            ],
        ],
    },
    // Sets: membership, containment and the operations between sets.
    Palette {
        id: "category:sets",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                PaletteItem::symbol('\u{2208}'),
                PaletteItem::symbol('\u{2209}'),
                PaletteItem::symbol('\u{2282}'),
                PaletteItem::symbol('\u{2283}'),
                PaletteItem::symbol('\u{2286}'),
                PaletteItem::symbol('\u{2287}'),
            ],
            &[
                PaletteItem::symbol('\u{222A}'),
                PaletteItem::symbol('\u{2229}'),
                PaletteItem::symbol('\u{2216}'),
                PaletteItem::symbol('\u{2205}'),
                PaletteItem::symbol('\u{2135}'),
            ],
            &[
                PaletteItem::Template(Template::Fence(Delim::Brace, Delim::Brace)),
                PaletteItem::Template(Template::Fence(Delim::Angle, Delim::Angle)),
            ],
        ],
    },
    // Trigonometry: the function names and the angles they take.
    Palette {
        id: "category:trigonometry",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                PaletteItem::Template(Template::Function("sin")),
                PaletteItem::Template(Template::Function("cos")),
                PaletteItem::Template(Template::Function("tan")),
            ],
            &[
                PaletteItem::Template(Template::Function("arcsin")),
                PaletteItem::Template(Template::Function("arccos")),
                PaletteItem::Template(Template::Function("arctan")),
            ],
            &[
                PaletteItem::Template(Template::Function("sinh")),
                PaletteItem::Template(Template::Function("cosh")),
                PaletteItem::Template(Template::Function("tanh")),
            ],
            &[
                PaletteItem::Template(Template::Function("cot")),
                PaletteItem::Template(Template::Function("sec")),
                PaletteItem::Template(Template::Function("csc")),
            ],
            &[
                PaletteItem::Template(Template::Function("log")),
                PaletteItem::Template(Template::Function("ln")),
                PaletteItem::Template(Template::Function("exp")),
            ],
            &[
                PaletteItem::symbol('\u{2220}'),
                PaletteItem::symbol('\u{00B0}'),
                PaletteItem::variable('\u{03C0}'),
            ],
        ],
    },
    // Geometry: relations between figures and the marks drawn on them.
    Palette {
        id: "category:geometry",
        kind: PaletteKind::Templates,
        columns: &[
            &[
                PaletteItem::symbol('\u{2220}'),
                PaletteItem::symbol('\u{22A5}'),
                PaletteItem::symbol('\u{2225}'),
                PaletteItem::symbol('\u{2245}'),
                PaletteItem::symbol('\u{223C}'),
            ],
            &[
                PaletteItem::symbol('\u{00B0}'),
                PaletteItem::symbol('\u{25B3}'),
                PaletteItem::symbol('\u{25CB}'),
                PaletteItem::symbol('\u{25A1}'),
            ],
            &[
                PaletteItem::Template(Template::OverArrow),
                PaletteItem::Template(Template::Fence(Delim::Abs, Delim::Abs)),
                PaletteItem::Template(Template::Fence(Delim::Norm, Delim::Norm)),
            ],
        ],
    },
];

/// Explicit spacing commands, kept apart from the palettes because they have no glyph.
pub fn spacing_commands() -> &'static [(&'static str, Space)] {
    &[
        ("thin space", Space::Thin),
        ("medium space", Space::Medium),
        ("thick space", Space::Thick),
        ("quad", Space::Quad),
        ("double quad", Space::DoubleQuad),
        ("negative thin space", Space::NegativeThin),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Editor;
    use mt_core::{Node, Path};

    /// The IDs of the panels whose Greek letters are drawn as variables.
    const GREEK_PANELS: [&str; 4] = [
        "greek-lowercase",
        "greek-uppercase",
        "category:statistics",
        "category:trigonometry",
    ];

    /// Whether `ch` is one of the Greek letters the panels offer.
    fn is_greek_letter(ch: char) -> bool {
        matches!(ch as u32, 0x0391..=0x03A9 | 0x03B1..=0x03C9 | 0x03D1 | 0x03D2 | 0x03D5 | 0x03D6)
    }

    #[test]
    fn palette_greek_letters_insert_the_node_typing_inserts() {
        // 四个面板的希腊字母条目以键入结果为参考：同一个字符，同一个节点。
        // ∂、∇ 等符号条目与导数面板的 ∆ 是正体符号，不在这份修复的范围里。
        let in_scope = |palette: &Palette| GREEK_PANELS.contains(&palette.id);
        let mut grid = Editor::new();
        let mut typed = Editor::new();
        let mut checked = 0;
        for palette in palettes().iter().chain(category_palettes().iter()) {
            if !in_scope(palette) {
                continue;
            }
            for column in palette.columns {
                for item in *column {
                    let PaletteItem::Symbol { ch, class, font } = item else {
                        continue;
                    };
                    if !is_greek_letter(*ch) {
                        continue;
                    }
                    grid.insert_symbol(*ch, *class, *font);
                    typed.insert_char(*ch);
                    checked += 1;
                }
            }
        }
        let Node::Row(grid_row) = grid.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Row(typed_row) = typed.math().node_at(&Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(checked, 56, "四个面板的希腊字母条目都应核对");
        assert_eq!(grid_row, typed_row, "面板插入的希腊字母应与键入的节点一致");
    }

    #[test]
    fn no_palette_entry_keeps_the_symbol_face() {
        // 面板条目不再走 Symbol 面。∂、∇、∆ 这些正体符号仍是 Upright，希腊字母是 Italic。
        let mut upright_marks = 0;
        for palette in palettes().iter().chain(category_palettes().iter()) {
            for column in palette.columns {
                for item in *column {
                    let PaletteItem::Symbol { ch, font, .. } = item else {
                        continue;
                    };
                    assert_ne!(*font, Font::Symbol, "{} 的 {ch} 仍走符号面", palette.id);
                    if matches!(*ch, '\u{2202}' | '\u{2207}' | '\u{0394}') && *font == Font::Upright
                    {
                        upright_marks += 1;
                    }
                }
            }
        }
        assert!(upright_marks >= 6, "∂、∇、∆ 的正体条目仍在");
    }

    #[test]
    fn every_palette_has_a_distinct_id() {
        let mut ids: Vec<&str> = palettes()
            .iter()
            .chain(category_palettes().iter())
            .map(|palette| palette.id)
            .collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "面板 ID 互不相同");
        assert!(ids.iter().all(|id| !id.is_empty()), "面板 ID 非空");
    }

    #[test]
    fn category_palettes_are_the_seven_categories() {
        let ids: Vec<&str> = category_palettes().iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            [
                "category:algebra",
                "category:derivatives",
                "category:statistics",
                "category:matrices",
                "category:sets",
                "category:trigonometry",
                "category:geometry",
            ]
        );
        for palette in category_palettes() {
            assert!(
                !palettes().iter().any(|constant| constant.id == palette.id),
                "{} 与工具条面板 ID 重复",
                palette.id
            );
        }
    }

    #[test]
    fn every_category_is_populated_and_builds_its_templates() {
        for palette in category_palettes() {
            assert!(!palette.columns.is_empty(), "{} 没有列", palette.id);
            for column in palette.columns {
                assert!(!column.is_empty(), "{} 有空列", palette.id);
            }
            for column in palette.columns {
                for item in *column {
                    let PaletteItem::Template(template) = item else {
                        continue;
                    };
                    let (node, entry) = template.build();
                    assert!(
                        node.slot_count() > 0,
                        "{} 的模板 {} 建出空节点",
                        palette.id,
                        template.name()
                    );
                    assert!(
                        !entry.is_empty(),
                        "{} 的模板 {} 没有入口槽位",
                        palette.id,
                        template.name()
                    );
                    for slot in &entry {
                        assert!(
                            *slot < node.slot_count(),
                            "{} 的模板 {} 入口槽位越界",
                            palette.id,
                            template.name()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_palette_is_populated_and_has_consistent_columns() {
        let palettes = palettes();
        assert_eq!(palettes.len(), 19);
        for palette in palettes {
            assert!(!palette.id.is_empty());
            assert!(
                palette.columns.len() >= 2,
                "{} has too few columns",
                palette.id
            );
            for column in palette.columns {
                assert!(!column.is_empty(), "{} has an empty column", palette.id);
            }
        }
    }

    #[test]
    fn the_symbol_palettes_are_the_ten_manual_panels() {
        let ids: Vec<&str> = palettes()
            .iter()
            .filter(|palette| palette.kind == PaletteKind::Symbols)
            .map(|palette| palette.id)
            .collect();
        assert_eq!(
            ids,
            [
                "relations",
                "spaces",
                "embellishments",
                "operators",
                "arrows",
                "logic",
                "set-theory",
                "miscellaneous",
                "greek-lowercase",
                "greek-uppercase",
            ]
        );
    }

    #[test]
    fn the_symbol_palettes_hold_as_many_entries_as_the_manual_lists() {
        let counts: Vec<usize> = palettes()
            .iter()
            .filter(|palette| palette.kind == PaletteKind::Symbols)
            .map(|palette| palette.columns.iter().map(|column| column.len()).sum())
            .collect();
        // Relations 18, spaces and ellipses 11, embellishments 35 of the manual's 36, operators
        // 16, arrows 26, logic 8, set theory 12, miscellaneous 35, lowercase Greek 28, uppercase
        // Greek 24.
        assert_eq!(counts, [18, 11, 35, 16, 26, 8, 12, 35, 28, 24]);
    }

    #[test]
    fn the_spacing_palette_holds_the_special_entries() {
        let spacing = &palettes()[1];
        assert_eq!(spacing.id, "spaces");
        let items: Vec<PaletteItem> = spacing
            .columns
            .iter()
            .flat_map(|column| column.iter().copied())
            .collect();
        for expected in [
            PaletteItem::Align,
            PaletteItem::Space(Space::ZeroWidth),
            PaletteItem::Space(Space::OnePoint),
            PaletteItem::Space(Space::Thin),
            PaletteItem::Space(Space::Thick),
            PaletteItem::Space(Space::Quad),
        ] {
            assert!(items.contains(&expected), "间距面板缺 {expected:?}");
        }
        for ellipsis in ['\u{2026}', '\u{22EF}', '\u{22EE}', '\u{22F0}', '\u{22F1}'] {
            assert!(
                items.contains(&PaletteItem::symbol(ellipsis)),
                "间距面板缺省略号 {ellipsis}"
            );
        }
    }

    #[test]
    fn the_embellishment_palette_holds_the_marks_of_each_group() {
        let embellishments = &palettes()[2];
        assert_eq!(embellishments.id, "embellishments");
        assert_eq!(embellishments.kind, PaletteKind::Symbols);
        let items: Vec<PaletteItem> = embellishments
            .columns
            .iter()
            .flat_map(|column| column.iter().copied())
            .collect();
        // The prime group is symbol level, the stroke group mixes symbols and the strike rule.
        for prime in ['\u{2032}', '\u{2033}', '\u{2034}', '\u{2035}'] {
            assert!(
                items.contains(&PaletteItem::symbol(prime)),
                "装饰符面板缺 prime {prime}"
            );
        }
        assert!(items.contains(&PaletteItem::Template(Template::Accent(AccentKind::Strike))));
        assert!(items.contains(&PaletteItem::symbol('\u{0338}')));
        // The dot group has over and under variants, up to four dots.
        for kind in [
            AccentKind::Dot,
            AccentKind::DoubleDot,
            AccentKind::TripleDot,
            AccentKind::QuadDot,
        ] {
            assert!(items.contains(&PaletteItem::Template(Template::Accent(kind))));
            assert!(items.contains(&PaletteItem::Template(Template::UnderAccent(kind))));
        }
    }

    #[test]
    fn the_template_palettes_declare_themselves_as_such() {
        let templates: Vec<&Palette> = palettes()
            .iter()
            .filter(|palette| palette.kind == PaletteKind::Templates)
            .collect();
        assert_eq!(templates.len(), 9);
        for palette in templates {
            assert!(
                palette.columns.iter().any(|column| column
                    .iter()
                    .any(|item| matches!(item, PaletteItem::Template(_)))),
                "{} 声明为模板面板却没有模板条目",
                palette.id
            );
        }
    }

    #[test]
    fn the_template_palettes_are_the_nine_manual_panels() {
        let ids: Vec<&str> = palettes()
            .iter()
            .filter(|palette| palette.kind == PaletteKind::Templates)
            .map(|palette| palette.id)
            .collect();
        assert_eq!(
            ids,
            [
                "fences",
                "fractions",
                "scripts",
                "summation",
                "integrals",
                "bars",
                "labeled-arrows",
                "products",
                "matrices",
            ]
        );
    }

    #[test]
    fn the_template_palettes_hold_as_many_entries_as_the_manual_lists() {
        let counts: Vec<usize> = palettes()
            .iter()
            .filter(|palette| palette.kind == PaletteKind::Templates)
            .map(|palette| palette.columns.iter().map(|column| column.len()).sum())
            .collect();
        // Fences 34, fractions 9, scripts 15, summation 5, integrals 26 (the manual lists the
        // single integral's "no limits" entry twice), bars 20, labeled arrows 27, products and
        // set theory 20, matrices 12.
        assert_eq!(counts, [34, 9, 15, 5, 26, 20, 27, 20, 12]);
    }

    #[test]
    fn no_template_palette_repeats_an_entry() {
        for palette in palettes()
            .iter()
            .filter(|palette| palette.kind == PaletteKind::Templates)
        {
            let items: Vec<PaletteItem> = palette
                .columns
                .iter()
                .flat_map(|column| column.iter().copied())
                .collect();
            for (index, item) in items.iter().enumerate() {
                assert!(
                    !items[index + 1..].contains(item),
                    "{} repeats {item:?}",
                    palette.id
                );
            }
        }
    }

    #[test]
    fn the_integral_palette_covers_each_sign_and_limit_arrangement() {
        let integrals = palettes()
            .iter()
            .find(|palette| palette.id == "integrals")
            .expect("the integral panel exists");
        let items: Vec<PaletteItem> = integrals
            .columns
            .iter()
            .flat_map(|column| column.iter().copied())
            .collect();
        for operator in [
            BigOperator::Integral,
            BigOperator::DoubleIntegral,
            BigOperator::TripleIntegral,
            BigOperator::ContourIntegral,
            BigOperator::AreaIntegral,
            BigOperator::VolumeIntegral,
            BigOperator::CounterClockwiseLoop,
            BigOperator::ClockwiseLoop,
        ] {
            assert!(
                items.iter().any(|item| matches!(
                    item,
                    PaletteItem::Template(Template::BigOp { operator: seen, .. }) if *seen == operator
                )),
                "the integral panel lacks {operator:?}"
            );
        }
    }

    #[test]
    fn every_template_item_builds_a_node_with_the_expected_slot_count() {
        for palette in palettes() {
            for column in palette.columns {
                for item in *column {
                    if let PaletteItem::Template(template) = item {
                        let (node, entry) = template.build();
                        assert!(
                            node.slot_count() > 0,
                            "{} builds an empty node",
                            template.name()
                        );
                        assert!(!entry.is_empty(), "{} has no entry slot", template.name());
                        for slot in &entry {
                            assert!(
                                *slot < node.slot_count(),
                                "{} entry slot {slot} is out of range",
                                template.name()
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_symbol_entry_carries_the_class_of_its_character() {
        // MTEF, MathML and OMML rebuild the class from the character when they read a document
        // back, so an entry whose class disagreed with `mt_core::faces` would change the spacing
        // of its row on reopen.
        for palette in palettes().iter().chain(category_palettes()) {
            for column in palette.columns {
                for item in *column {
                    let PaletteItem::Symbol { ch, class, .. } = item else {
                        continue;
                    };
                    assert_eq!(
                        *class,
                        class_of_char(*ch),
                        "{} 的 {ch} 类别与 faces 不一致",
                        palette.id
                    );
                }
            }
        }
    }

    #[test]
    fn relations_and_binary_operators_keep_their_spacing_class() {
        assert_eq!(class_of_char('\u{2264}'), Class::Rel);
        assert_eq!(class_of_char('\u{00D7}'), Class::Bin);
        let relations = &palettes()[0];
        assert!(
            relations
                .columns
                .iter()
                .any(|column| column.contains(&PaletteItem::symbol('\u{2264}')))
        );
        let operators = &palettes()[3];
        assert!(
            operators
                .columns
                .iter()
                .any(|column| column.contains(&PaletteItem::symbol('\u{00D7}')))
        );
    }

    #[test]
    fn greek_panels_separate_the_cases() {
        let lowercase: Vec<PaletteItem> = palettes()[8]
            .columns
            .iter()
            .flat_map(|column| column.iter().copied())
            .collect();
        let uppercase: Vec<PaletteItem> = palettes()[9]
            .columns
            .iter()
            .flat_map(|column| column.iter().copied())
            .collect();
        assert!(lowercase.contains(&PaletteItem::variable('\u{03B1}')));
        assert!(!lowercase.contains(&PaletteItem::variable('\u{0391}')));
        assert!(uppercase.contains(&PaletteItem::variable('\u{0391}')));
        assert!(uppercase.contains(&PaletteItem::variable('\u{03D2}')));
        assert!(!uppercase.contains(&PaletteItem::variable('\u{03B1}')));
    }

    /// Panel IDs key the application's language table, so they must not change once released.
    #[test]
    fn the_palette_ids_are_fixed_text() {
        let toolbar: Vec<&str> = palettes().iter().map(|palette| palette.id).collect();
        assert_eq!(
            toolbar,
            [
                "relations",
                "spaces",
                "embellishments",
                "operators",
                "arrows",
                "logic",
                "set-theory",
                "miscellaneous",
                "greek-lowercase",
                "greek-uppercase",
                "fences",
                "fractions",
                "scripts",
                "summation",
                "integrals",
                "bars",
                "labeled-arrows",
                "products",
                "matrices",
            ]
        );
        let categories: Vec<&str> = category_palettes()
            .iter()
            .map(|palette| palette.id)
            .collect();
        assert_eq!(
            categories,
            [
                "category:algebra",
                "category:derivatives",
                "category:statistics",
                "category:matrices",
                "category:sets",
                "category:trigonometry",
                "category:geometry",
            ]
        );
    }

    /// IDs written to the user's settings.txt must not change once released.
    #[test]
    fn the_item_ids_are_fixed_text() {
        for (item, id) in [
            (PaletteItem::symbol('\u{2264}'), "symbol:U+2264:upright"),
            (PaletteItem::variable('\u{3B1}'), "symbol:U+03B1:italic"),
            (
                PaletteItem::letter('\u{212D}', Font::Fraktur),
                "symbol:U+212D:fraktur",
            ),
            (
                PaletteItem::Template(Template::Fraction),
                "template:fraction",
            ),
            (
                PaletteItem::Template(Template::BigOp {
                    operator: BigOperator::Sum,
                    limits: true,
                    sub: true,
                    sup: true,
                }),
                "template:big-op.sum.limits-sub-sup",
            ),
            (
                PaletteItem::Template(Template::LargeOperator {
                    limits: false,
                    sub: false,
                    sup: true,
                }),
                "template:large-operator.scripts-sup",
            ),
            (
                PaletteItem::Template(Template::LeftScripts {
                    sub: true,
                    sup: false,
                }),
                "template:left-scripts.sub",
            ),
            (
                PaletteItem::Template(Template::Matrix {
                    rows: 3,
                    cols: 3,
                    kind: MatrixKind::Matrix,
                    delims: Some((Delim::Bracket, Delim::Bracket)),
                }),
                "template:matrix.matrix.3x3.bracket.bracket",
            ),
            (
                PaletteItem::Template(Template::Matrix {
                    rows: 2,
                    cols: 1,
                    kind: MatrixKind::Cases,
                    delims: None,
                }),
                "template:matrix.cases.2x1",
            ),
            (
                PaletteItem::Template(Template::Fence(Delim::Paren, Delim::Paren)),
                "template:fence.paren.paren",
            ),
            (
                PaletteItem::Template(Template::Fence(
                    Delim::Custom('\u{27E6}'),
                    Delim::Custom('\u{27E7}'),
                )),
                "template:fence.custom-U+27E6.custom-U+27E7",
            ),
            (
                PaletteItem::Template(Template::Accent(AccentKind::Dot)),
                "template:accent.dot",
            ),
            (
                PaletteItem::Template(Template::UnderAccent(AccentKind::Dot)),
                "template:under-accent.dot",
            ),
            (
                PaletteItem::Template(Template::LabeledArrow {
                    arrow: ArrowKind::LargeOverSmall,
                    over: true,
                    under: false,
                }),
                "template:labeled-arrow.large-over-small.over",
            ),
            (
                PaletteItem::Template(Template::LabeledBrace(AccentKind::OverBrace)),
                "template:labeled-brace.over-brace",
            ),
            (
                PaletteItem::Template(Template::Function("sin")),
                "template:function.sin",
            ),
            (PaletteItem::Space(Space::Thin), "space:thin"),
            (PaletteItem::Space(Space::Medium), "space:medium"),
            (PaletteItem::Space(Space::Thick), "space:thick"),
            (PaletteItem::Space(Space::Sixteenth), "space:sixteenth"),
            (PaletteItem::Space(Space::Quad), "space:quad"),
            (PaletteItem::Space(Space::DoubleQuad), "space:double-quad"),
            (PaletteItem::Space(Space::ZeroWidth), "space:zero-width"),
            (PaletteItem::Space(Space::OnePoint), "space:one-point"),
            (
                PaletteItem::Space(Space::NegativeThin),
                "space:negative-thin",
            ),
            (
                PaletteItem::Space(Space::NegativeMedium),
                "space:negative-medium",
            ),
            (
                PaletteItem::Space(Space::NegativeThick),
                "space:negative-thick",
            ),
            (PaletteItem::Align, "align"),
        ] {
            assert_eq!(item.id(), id, "{item:?}");
        }
    }

    #[test]
    fn spacing_commands_cover_the_negative_case() {
        let commands = spacing_commands();
        assert!(
            commands
                .iter()
                .any(|(_, space)| *space == Space::NegativeThin)
        );
        assert_eq!(commands.len(), 6);
    }

    #[test]
    fn the_misc_panel_inserts_styled_letters_as_letters_with_a_face() {
        // MathType saves ℝ and its siblings as letterlike characters in the extra face. The
        // tree keeps the plain letter plus the face, so the panel entries insert that pair,
        // the same one the MTEF reader produces from a saved equation.
        let misc = palettes()
            .iter()
            .find(|palette| palette.id == "miscellaneous")
            .expect("the misc panel");
        let items: Vec<PaletteItem> = misc
            .columns
            .iter()
            .flat_map(|column| column.iter().copied())
            .collect();
        for (letterlike, letter, font) in [
            ('\u{211D}', 'R', Font::DoubleStruck),
            ('\u{2124}', 'Z', Font::DoubleStruck),
            ('\u{2102}', 'C', Font::DoubleStruck),
            ('\u{211A}', 'Q', Font::DoubleStruck),
            ('\u{2115}', 'N', Font::DoubleStruck),
            ('\u{2111}', 'I', Font::Fraktur),
            ('\u{211C}', 'R', Font::Fraktur),
        ] {
            assert_eq!(
                mt_core::faces::extra_letter(letterlike),
                Some((letter, font)),
                "{letterlike} 的字面符号映射"
            );
            assert!(
                items.contains(&PaletteItem::Symbol {
                    ch: letter,
                    class: Class::Ord,
                    font,
                }),
                "{letterlike} 应以 {letter} 加 {font:?} 插入"
            );
            assert!(
                !items.iter().any(|item| matches!(
                    item,
                    PaletteItem::Symbol { ch, font: Font::Upright, .. } if *ch == letterlike
                )),
                "{letterlike} 不应再以正体字面符号插入"
            );
        }
    }
}
