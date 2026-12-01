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

    /// A short human-readable description, used as the tooltip.
    pub fn label(self) -> String {
        match self {
            PaletteItem::Symbol { ch, .. } => ch.to_string(),
            PaletteItem::Template(template) => template.name().to_owned(),
            PaletteItem::Space(space) => format!("{} space", space_width(space)),
            PaletteItem::Align => "alignment mark".to_owned(),
        }
    }
}

/// Width of a space as the tooltip spells it: an em fraction on the eighteen-unit grid, or the
/// point width for the one space whose width is measured in points.
fn space_width(space: Space) -> String {
    if space == Space::OnePoint {
        return "1 pt".to_owned();
    }
    let em = space.em(12.0);
    let sign = if em < 0.0 { "-" } else { "" };
    format!("{sign}{:.0}/18", em.abs() * 18.0)
}

/// A named group of palette entries laid out in columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub name: &'static str,
    /// Compact label for the palette bar's button; `name` stays in the tooltip.
    pub short: &'static str,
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
        name: "关系符",
        short: "关系符",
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
        name: "间距与省略号",
        short: "间距",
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
        name: "装饰符",
        short: "装饰符",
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
        name: "运算符",
        short: "运算符",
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
        name: "箭头",
        short: "箭头",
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
        name: "逻辑符",
        short: "逻辑",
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
        name: "集合论",
        short: "集合论",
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
        name: "杂项",
        short: "杂项",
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
        name: "小写希腊",
        short: "小写希腊",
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
        name: "大写希腊",
        short: "大写希腊",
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
        name: "括号",
        short: "括号",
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
        name: "分式与根式",
        short: "分式",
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
        name: "上下标",
        short: "上下标",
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
        name: "求和",
        short: "求和",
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
        name: "积分",
        short: "积分",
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
        name: "上下划线",
        short: "上下划线",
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
        name: "带标签箭头",
        short: "标签箭头",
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
        name: "乘积与集合论",
        short: "乘积集合",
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
        name: "矩阵模板",
        short: "矩阵模板",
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
        name: "代数",
        short: "代数",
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
        name: "导数",
        short: "导数",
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
        name: "统计",
        short: "统计",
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
        name: "矩阵",
        short: "矩阵",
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
        name: "集合",
        short: "集合",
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
        name: "三角",
        short: "三角",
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
        name: "几何",
        short: "几何",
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

    /// The panels whose Greek letters are drawn as variables.
    const GREEK_PANELS: [&str; 4] = ["小写希腊", "大写希腊", "统计", "三角"];

    /// Whether `ch` is one of the Greek letters the panels offer.
    fn is_greek_letter(ch: char) -> bool {
        matches!(ch as u32, 0x0391..=0x03A9 | 0x03B1..=0x03C9 | 0x03D1 | 0x03D2 | 0x03D5 | 0x03D6)
    }

    #[test]
    fn palette_greek_letters_insert_the_node_typing_inserts() {
        // 四个面板的希腊字母条目以键入结果为参考：同一个字符，同一个节点。
        // ∂、∇ 等符号条目与导数面板的 ∆ 是正体符号，不在这份修复的范围里。
        let in_scope = |palette: &Palette| GREEK_PANELS.contains(&palette.name);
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
                    assert_ne!(*font, Font::Symbol, "{} 的 {ch} 仍走符号面", palette.name);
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
    fn every_palette_has_a_distinct_short_label() {
        let mut shorts: Vec<&str> = palettes()
            .iter()
            .chain(category_palettes().iter())
            .map(|palette| palette.short)
            .collect();
        let count = shorts.len();
        shorts.sort_unstable();
        shorts.dedup();
        assert_eq!(shorts.len(), count, "短标签互不相同");
        assert!(shorts.iter().all(|short| !short.is_empty()), "短标签非空");
    }

    #[test]
    fn category_palettes_are_the_seven_categories() {
        let names: Vec<&str> = category_palettes().iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            ["代数", "导数", "统计", "矩阵", "集合", "三角", "几何"]
        );
        for palette in category_palettes() {
            assert!(
                !palettes()
                    .iter()
                    .any(|constant| constant.name == palette.name),
                "{} 与面板按钮行重名",
                palette.name
            );
        }
    }

    #[test]
    fn every_category_is_populated_and_builds_its_templates() {
        for palette in category_palettes() {
            assert!(!palette.columns.is_empty(), "{} 没有列", palette.name);
            for column in palette.columns {
                assert!(!column.is_empty(), "{} 有空列", palette.name);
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
                        palette.name,
                        template.name()
                    );
                    assert!(
                        !entry.is_empty(),
                        "{} 的模板 {} 没有入口槽位",
                        palette.name,
                        template.name()
                    );
                    for slot in &entry {
                        assert!(
                            *slot < node.slot_count(),
                            "{} 的模板 {} 入口槽位越界",
                            palette.name,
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
            assert!(!palette.name.is_empty());
            assert!(
                palette.columns.len() >= 2,
                "{} has too few columns",
                palette.name
            );
            for column in palette.columns {
                assert!(!column.is_empty(), "{} has an empty column", palette.name);
            }
        }
    }

    #[test]
    fn the_symbol_palettes_are_the_ten_manual_panels() {
        let names: Vec<&str> = palettes()
            .iter()
            .filter(|palette| palette.kind == PaletteKind::Symbols)
            .map(|palette| palette.name)
            .collect();
        assert_eq!(
            names,
            [
                "关系符",
                "间距与省略号",
                "装饰符",
                "运算符",
                "箭头",
                "逻辑符",
                "集合论",
                "杂项",
                "小写希腊",
                "大写希腊",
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
        assert_eq!(spacing.name, "间距与省略号");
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
        assert_eq!(embellishments.name, "装饰符");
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
                palette.name
            );
        }
    }

    #[test]
    fn the_template_palettes_are_the_nine_manual_panels() {
        let names: Vec<&str> = palettes()
            .iter()
            .filter(|palette| palette.kind == PaletteKind::Templates)
            .map(|palette| palette.name)
            .collect();
        assert_eq!(
            names,
            [
                "括号",
                "分式与根式",
                "上下标",
                "求和",
                "积分",
                "上下划线",
                "带标签箭头",
                "乘积与集合论",
                "矩阵模板",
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
                    palette.name
                );
            }
        }
    }

    #[test]
    fn the_integral_palette_covers_each_sign_and_limit_arrangement() {
        let integrals = palettes()
            .iter()
            .find(|palette| palette.name == "积分")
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
                        palette.name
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

    #[test]
    fn palette_labels_are_non_empty() {
        for palette in palettes() {
            for column in palette.columns {
                for item in *column {
                    assert!(!item.label().is_empty());
                }
            }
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
    fn spacing_entries_label_their_width() {
        let label = PaletteItem::Space(Space::NegativeThin).label();
        assert_eq!(label, "-3/18 space");
        assert_eq!(PaletteItem::Space(Space::Quad).label(), "18/18 space");
        assert_eq!(PaletteItem::Space(Space::ZeroWidth).label(), "0/18 space");
        assert_eq!(PaletteItem::Space(Space::OnePoint).label(), "1 pt space");
        assert_eq!(PaletteItem::Align.label(), "alignment mark");
    }

    #[test]
    fn the_misc_panel_inserts_styled_letters_as_letters_with_a_face() {
        // MathType saves ℝ and its siblings as letterlike characters in the extra face. The
        // tree keeps the plain letter plus the face, so the panel entries insert that pair,
        // the same one the MTEF reader produces from a saved equation.
        let misc = palettes()
            .iter()
            .find(|palette| palette.name == "杂项")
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
