//! Conventions shared by the reader and the writer: record tags, option bits, typefaces,
//! delimiter families and the default equation preferences.
//!
//! Everything that is a *convention* rather than a record layout lives here, so the reader and
//! the writer cannot drift apart. A character's atom class and whether MathType draws it from
//! the Symbol face are shared with the preview, so they live in [`mt_core::faces`].

use mt_core::{
    AccentKind, Class, Delim, Font, LineStyle, MathStyle, Side, Space, StyleRef, VerticalAlign,
};

use crate::Unit;

// ---------------------------------------------------------------------------- record tags

pub(crate) const TAG_END: u8 = 0x00;
pub(crate) const TAG_LINE: u8 = 0x01;
pub(crate) const TAG_CHAR: u8 = 0x02;
pub(crate) const TAG_TMPL: u8 = 0x03;
pub(crate) const TAG_PILE: u8 = 0x04;
pub(crate) const TAG_MATRIX: u8 = 0x05;
pub(crate) const TAG_EMBELL: u8 = 0x06;
pub(crate) const TAG_RULER: u8 = 0x07;
pub(crate) const TAG_FONT_STYLE_DEF: u8 = 0x08;
pub(crate) const TAG_SIZE: u8 = 0x09;
/// `FULL` through `SUBSYM` are consecutive one-byte records running up to this tag.
pub(crate) const TAG_TYPESIZE_FIRST: u8 = 0x0A;
pub(crate) const TAG_TYPESIZE_LAST: u8 = 0x0E;
pub(crate) const TAG_COLOR: u8 = 0x0F;
pub(crate) const TAG_COLOR_DEF: u8 = 0x10;
pub(crate) const TAG_FONT_DEF: u8 = 0x11;
pub(crate) const TAG_EQN_PREFS: u8 = 0x12;
pub(crate) const TAG_ENCODING_DEF: u8 = 0x13;
/// Records at or above this tag carry their own length and can therefore be skipped.
pub(crate) const TAG_FUTURE: u8 = 100;

// ------------------------------------------------------------------- option bits

pub(crate) const OPT_NUDGE: u8 = 0x08;
pub(crate) const OPT_LINE_NULL: u8 = 0x01;
pub(crate) const OPT_LINE_LSPACE: u8 = 0x04;
pub(crate) const OPT_LP_RULER: u8 = 0x02;
pub(crate) const OPT_CHAR_EMBELL: u8 = 0x01;
pub(crate) const OPT_CHAR_8BIT: u8 = 0x04;
pub(crate) const OPT_CHAR_16BIT: u8 = 0x10;
pub(crate) const OPT_CHAR_NO_MTCODE: u8 = 0x20;
pub(crate) const OPT_COLOR_CMYK: u8 = 0x01;
pub(crate) const OPT_COLOR_NAME: u8 = 0x04;

/// Character style bit marking a bold face.
pub(crate) const STYLE_BOLD: u8 = 0x01;
/// Character style bit marking an italic face.
pub(crate) const STYLE_ITALIC: u8 = 0x02;

// ------------------------------------------------------------------ typefaces

/// Typeface codes of the named MathType styles.
pub(crate) const TF_TEXT: i32 = 1;
pub(crate) const TF_FUNCTION: i32 = 2;
pub(crate) const TF_VARIABLE: i32 = 3;
pub(crate) const TF_NUMBER: i32 = 8;
pub(crate) const TF_LCGREEK: i32 = 4;
pub(crate) const TF_UCGREEK: i32 = 5;
pub(crate) const TF_SYMBOL: i32 = 6;
pub(crate) const TF_VECTOR: i32 = 7;
/// The first user style's typeface, whose face the style slot 9 names.
pub(crate) const TF_USER1: i32 = 9;
/// The second user style's typeface, whose face the style slot 10 names.
pub(crate) const TF_USER2: i32 = 10;
pub(crate) const TF_MTEXTRA: i32 = 11;
/// Typeface that draws CJK characters from the face MathType declares for them.
pub(crate) const TF_CJK: i32 = 12;
/// The font definition MathType declares for the CJK face.
pub(crate) const CJK_NAME: &str = "宋体";
/// Typeface used for the glyphs that decorate templates (fence characters, accents).
pub(crate) const TF_EXPAND: i32 = 22;
/// Typeface of the marks that carry no ink, such as the alignment point.
pub(crate) const TF_MARKER: i32 = 23;
/// Typeface of characters used as explicit horizontal space.
pub(crate) const TF_SPACE: i32 = 24;

/// The character MathType stores an alignment point as. `Translators/Texvc (chars).tdl` spells
/// MTCode 0xEF00 as ` & ` in an aligned pile.
pub(crate) const ALIGNMENT_MARK: char = '\u{EF00}';

/// The private character MathType names each positive width with, as `Translators/Texvc
/// (chars).tdl` defines the virtual spaces: U+EF01 zero width, U+EF02 1/6 em, U+EF03 1/4 em,
/// U+EF04 1/3 em, U+EF05 one em, U+EF06 two em.
///
/// MathType spells 1/3 em once, as the space its own name calls thick, so the tree's thick space
/// (5/18 em) and its 6/18 em space both take U+EF04. The 1/18 em between the two is finer than
/// the format can tell apart, and reading the character gives the thick space back. A negative
/// width and the point-sized space keep the plain space character, since MathType's spelling for
/// the two is not confirmed.
pub(crate) fn space_char(space: Space) -> char {
    match space {
        Space::ZeroWidth => '\u{EF01}',
        Space::Thin => '\u{EF02}',
        Space::Medium => '\u{EF03}',
        Space::Thick | Space::Sixteenth => '\u{EF04}',
        Space::Quad => '\u{EF05}',
        Space::DoubleQuad => '\u{EF06}',
        Space::OnePoint | Space::NegativeThin | Space::NegativeMedium | Space::NegativeThick => ' ',
        // A width a later version adds keeps the plain space character.
        _ => ' ',
    }
}

/// The width a space character names, the inverse of [`space_char`].
///
/// U+EF04 is the 1/3 em space MathType calls thick, so it reads back as [`Space::Thick`]. The
/// plain space character an earlier writer produced reads as [`Space::Thin`], the narrowest kind
/// the tree had before the zero-width space had a code of its own.
pub(crate) fn space_of_char(ch: char) -> Space {
    match ch {
        '\u{EF01}' => Space::ZeroWidth,
        '\u{EF03}' => Space::Medium,
        '\u{EF04}' => Space::Thick,
        '\u{EF05}' => Space::Quad,
        '\u{EF06}' => Space::DoubleQuad,
        _ => Space::Thin,
    }
}

/// Index the first `ENCODING_DEF` record in a stream receives.
pub(crate) const ENC_FIRST_DEFINED: usize = 5;

/// Built-in encoding the fixed definition block names for the Symbol face.
pub(crate) const ENC_SYMBOL: usize = 3;

/// Built-in encoding the fixed definition block names for the MT Extra face.
pub(crate) const ENC_EXTRA: usize = 4;

/// The font name and character style a face outside the standard styles is defined with.
///
/// Faces with no MathType style of their own are written as an explicit font definition; the
/// names below are the ones this crate uses for the faces that have no widely available system
/// font of the same shape.
pub(crate) fn explicit_font(font: Font) -> (&'static str, u8) {
    let bits = if font.is_bold() { STYLE_BOLD } else { 0 }
        | if font.is_italic() { STYLE_ITALIC } else { 0 };
    let name = match font {
        Font::SansSerif
        | Font::SansSerifBold
        | Font::SansSerifItalic
        | Font::SansSerifBoldItalic => "Arial",
        Font::Monospace => "Courier New",
        Font::Script | Font::BoldScript => "Euclid Math One",
        Font::DoubleStruck => "Euclid Math Two",
        Font::Fraktur | Font::BoldFraktur => "Euclid Fraktur",
        Font::Euclid | Font::EuclidItalic | Font::EuclidBold | Font::EuclidBoldItalic => "Euclid",
        Font::EuclidSymbol
        | Font::EuclidSymbolItalic
        | Font::EuclidSymbolBold
        | Font::EuclidSymbolBoldItalic => "Euclid Symbol",
        Font::EuclidExtra | Font::EuclidExtraBold => "Euclid Extra",
        _ => "Times New Roman",
    };
    (name, bits)
}

/// The encoding a custom face is written with, when MathType ships a font for it.
///
/// Euclid Math One draws script letters, Euclid Math Two draws double-struck letters and
/// Euclid Fraktur draws fraktur letters. Each maps the ASCII letter position to the matching
/// Unicode mathematical alphanumeric character, so the equation stream keeps the ASCII code
/// and the font definition decides the glyph.
pub(crate) fn explicit_encoding(name: &str) -> Option<&'static str> {
    match name {
        "Euclid Math One" => Some("EuclidMath1"),
        "Euclid Math Two" => Some("EuclidMath2"),
        "Euclid Fraktur" => Some("EuclidFraktur"),
        _ => None,
    }
}

/// The built-in encoding a face is written in, when it needs no definition of its own.
///
/// MathType draws a character of a legacy-encoded face by translating the stream's code through
/// the encoding its font definition names, which is how the fixed block's Symbol and MT Extra
/// definitions draw those faces. Euclid Symbol sits at the code positions of the Symbol encoding
/// and Euclid Extra at those of MT Extra, so their definitions name the encodings of those two
/// faces rather than the Unicode one the header declares first.
pub(crate) fn explicit_builtin_encoding(name: &str) -> Option<usize> {
    match name {
        "Euclid Symbol" => Some(ENC_SYMBOL),
        "Euclid Extra" => Some(ENC_EXTRA),
        _ => None,
    }
}

/// The MathType private-use code and the BMP character of a mathematical alphabet letter.
///
/// MathType assigns each mathematical alphanumeric block a private-use range: fraktur starts at
/// `F000`, double-struck at `F080`, script at `F100`. A letter the block has no BMP character
/// for is written with the private-use code and the ASCII letter as its font position. Letters
/// whose letterlike symbol exists in the BMP are written as that character instead, and the
/// letterlike table itself lives in [`mt_core::faces`], which the reader and the preview share.
pub(crate) fn math_alphabet(font: Font, ch: char) -> Option<(u16, Option<char>)> {
    let offset = match ch {
        'A'..='Z' => ch as u16 - 'A' as u16,
        'a'..='z' => 26 + ch as u16 - 'a' as u16,
        _ => return None,
    };
    let (base, letterlike): (u16, Font) = match font {
        Font::Script | Font::BoldScript => (0xF100, Font::Script),
        Font::Fraktur | Font::BoldFraktur => (0xF000, Font::Fraktur),
        Font::DoubleStruck => (0xF080, Font::DoubleStruck),
        _ => return None,
    };
    Some((base + offset, extra_symbol(ch, letterlike)))
}

/// The letter and face a MathType private-use code stands for.
pub(crate) fn math_alphabet_letter(code: u16) -> Option<(char, Font)> {
    let (base, font) = match code {
        0xF000..=0xF033 => (0xF000, Font::Fraktur),
        0xF080..=0xF0B3 => (0xF080, Font::DoubleStruck),
        0xF100..=0xF133 => (0xF100, Font::Script),
        _ => return None,
    };
    let offset = code - base;
    let ch = if offset < 26 {
        char::from_u32('A' as u32 + u32::from(offset))?
    } else {
        char::from_u32('a' as u32 + u32::from(offset - 26))?
    };
    Some((ch, font))
}

/// The face a font definition names, given its character style bits.
pub(crate) fn font_from(name: &str, style: u8) -> Font {
    let bold = style & STYLE_BOLD != 0;
    let italic = style & STYLE_ITALIC != 0;
    let lower = name.to_ascii_lowercase();
    if lower.contains("fences") {
        Font::Fences
    } else if lower.contains("euclid math one") || lower.contains("script") {
        if bold { Font::BoldScript } else { Font::Script }
    } else if lower.contains("euclid math two") {
        Font::DoubleStruck
    } else if lower.contains("fraktur") {
        if bold {
            Font::BoldFraktur
        } else {
            Font::Fraktur
        }
    } else if lower.contains("euclid") {
        euclid_font(&lower, bold, italic)
    } else if lower.contains("symbol") {
        Font::Symbol
    } else if lower.contains("extra") {
        Font::Extra
    } else if lower.contains("doublestruck") {
        Font::DoubleStruck
    } else if lower.contains("courier") || lower.contains("mono") {
        Font::Monospace
    } else if lower.contains("arial") || lower.contains("helvetica") || lower.contains("sans") {
        match (bold, italic) {
            (false, false) => Font::SansSerif,
            (true, false) => Font::SansSerifBold,
            (false, true) => Font::SansSerifItalic,
            (true, true) => Font::SansSerifBoldItalic,
        }
    } else {
        match (bold, italic) {
            (false, false) => Font::Upright,
            (true, false) => Font::Bold,
            (false, true) => Font::Italic,
            (true, true) => Font::BoldItalic,
        }
    }
}

/// The face a Euclid font definition names, given its character style bits.
///
/// MathType names three faces this way: Euclid, its text face, Euclid Symbol, whose characters
/// sit at the code positions of the Adobe Symbol encoding, and Euclid Extra, whose characters sit
/// at the positions of the MT Extra encoding. The caller takes Euclid Math One, Euclid Math Two
/// and Euclid Fraktur first, because those names begin with the same word but name letter faces.
fn euclid_font(lower: &str, bold: bool, italic: bool) -> Font {
    if lower.contains("symbol") {
        match (bold, italic) {
            (false, false) => Font::EuclidSymbol,
            (false, true) => Font::EuclidSymbolItalic,
            (true, false) => Font::EuclidSymbolBold,
            (true, true) => Font::EuclidSymbolBoldItalic,
        }
    } else if lower.contains("extra") {
        if bold {
            Font::EuclidExtraBold
        } else {
            Font::EuclidExtra
        }
    } else {
        match (bold, italic) {
            (false, false) => Font::Euclid,
            (false, true) => Font::EuclidItalic,
            (true, false) => Font::EuclidBold,
            (true, true) => Font::EuclidBoldItalic,
        }
    }
}

/// The face a named MathType style stands for when no font definition describes it.
pub(crate) fn style_font(typeface: i32) -> Font {
    match typeface {
        TF_VARIABLE | TF_LCGREEK => Font::Italic,
        TF_UCGREEK => Font::Upright,
        TF_SYMBOL => Font::Symbol,
        TF_VECTOR => Font::Bold,
        TF_MTEXTRA => Font::Extra,
        TF_EXPAND => Font::Fences,
        _ => Font::Upright,
    }
}

/// The typeface a character is written with, or `None` when the face needs an explicit font
/// definition.
pub(crate) fn standard_typeface(font: Font, class: Class) -> Option<i32> {
    Some(match font {
        Font::Italic => TF_VARIABLE,
        Font::Bold => TF_VECTOR,
        Font::Upright => {
            if class == Class::Op {
                TF_FUNCTION
            } else {
                TF_TEXT
            }
        }
        Font::Symbol => TF_SYMBOL,
        Font::Extra => TF_MTEXTRA,
        Font::Fences => TF_EXPAND,
        // Script, fraktur and double-struck have no standard typeface code. They are written
        // as explicit font definitions for the Euclid faces MathType ships, and so are the
        // Euclid, Euclid Symbol and Euclid Extra definitions a recorded stream names.
        _ => return None,
    })
}

// --------------------------------------------------------------------------- classes

pub(crate) use mt_core::faces::{
    class_of_char, euclid_math_two_position, extra_code, extra_letter, extra_symbol, is_cjk,
    is_symbol_face, symbol_code, symbol_position,
};

/// The atom class of a character read from a stream.
///
/// The stream records a typeface but no class, so the class comes from the character, except in
/// the function style, whose characters are operators whatever they spell.
pub(crate) fn class_of(ch: char, typeface: i32) -> Class {
    if typeface == TF_FUNCTION {
        Class::Op
    } else {
        class_of_char(ch)
    }
}

/// The typesize value a size class is written as.
///
/// The seven values are MathType's typesizes in the order its equation preferences list them.
pub(crate) fn typesize_of(style: MathStyle) -> u8 {
    match style {
        // Text size has no value of its own: a stream writes it at full size.
        MathStyle::Full | MathStyle::Text => 0,
        MathStyle::Script => 1,
        MathStyle::ScriptScript => 2,
        MathStyle::Symbol => 3,
        MathStyle::SubSymbol => 4,
        MathStyle::User1 => 5,
        MathStyle::User2 => 6,
        // A size class a later version adds writes as the full size.
        _ => 0,
    }
}

/// The size class a typesize value names. A value past the seven sizes reads as full size.
pub(crate) fn class_of_typesize(value: u8) -> MathStyle {
    match value {
        1 => MathStyle::Script,
        2 => MathStyle::ScriptScript,
        3 => MathStyle::Symbol,
        4 => MathStyle::SubSymbol,
        5 => MathStyle::User1,
        6 => MathStyle::User2,
        _ => MathStyle::Full,
    }
}

/// The typeface a user style is written as.
///
/// The typefaces are numbered like the style slots of the equation preferences, so the two user
/// styles sit at 9 and 10, after the seven functional slots and before the extra face.
pub(crate) fn typeface_of_style(style: StyleRef) -> i32 {
    match style {
        StyleRef::User1 => TF_USER1,
        StyleRef::User2 => TF_USER2,
        // A style a later version adds writes as the first user slot.
        _ => TF_USER1,
    }
}

/// The user style a typeface names, when it names one.
pub(crate) fn style_of_typeface(typeface: i32) -> Option<StyleRef> {
    match typeface {
        TF_USER1 => Some(StyleRef::User1),
        TF_USER2 => Some(StyleRef::User2),
        _ => None,
    }
}

/// The character a typesize record stands for, used when a template carries no operator glyph.
pub(crate) fn default_operator(selector: u8) -> char {
    match selector {
        15 => '\u{222B}',
        16 => '\u{2211}',
        17 => '\u{220F}',
        18 => '\u{2210}',
        19 => '\u{22C3}',
        20 => '\u{22C2}',
        21 => '\u{222B}',
        _ => '\u{2211}',
    }
}

// ------------------------------------------------------------------------ delimiters

/// A delimiter family: the template selector that draws it, with its two glyphs.
struct Family {
    selector: u8,
    open: char,
    close: char,
}

impl Family {
    /// Whether `ch` spells this family's glyph on either side.
    ///
    /// The double-bar family draws a parallel sign, which Unicode spells two ways.
    fn is_glyph(&self, ch: char) -> bool {
        self.open == ch || self.close == ch || (self.selector == DOUBLE_BAR && ch == '\u{2225}')
    }
}

const FAMILIES: [Family; 8] = [
    Family {
        selector: 0,
        open: '\u{27E8}',
        close: '\u{27E9}',
    },
    Family {
        selector: 1,
        open: '(',
        close: ')',
    },
    Family {
        selector: 2,
        open: '{',
        close: '}',
    },
    Family {
        selector: 3,
        open: '[',
        close: ']',
    },
    Family {
        selector: 4,
        open: '|',
        close: '|',
    },
    Family {
        selector: 5,
        open: '\u{2016}',
        close: '\u{2016}',
    },
    Family {
        selector: 6,
        open: '\u{230A}',
        close: '\u{230B}',
    },
    Family {
        selector: 7,
        open: '\u{2308}',
        close: '\u{2309}',
    },
];

/// Selector of the double-bar fence template.
const DOUBLE_BAR: u8 = 5;

/// The glyphs MathType records for a double-bar fence, left and right.
///
/// Neither double-bar glyph has a character the faces the stream names draw, so MathType assigns
/// them private MTCodes in the fences face and records those instead of a character.
const DOUBLE_BAR_GLYPHS: (char, char) = ('\u{EC09}', '\u{EC0A}');

/// The character MathType records for a fence decoration drawing `ch` on one side.
///
/// A parallel sign is drawn by the double-bar fence alone: both spellings of the sign stand for
/// that family's glyph, which MathType records with the private MTCodes above.
pub(crate) fn decoration_glyph(ch: char, opening: bool) -> char {
    match (ch, opening) {
        ('\u{2016}' | '\u{2225}', true) => DOUBLE_BAR_GLYPHS.0,
        ('\u{2016}' | '\u{2225}', false) => DOUBLE_BAR_GLYPHS.1,
        _ => ch,
    }
}

/// The delimiter glyph a private MTCode in the fences face stands for.
///
/// MathType records the two double-bar glyphs this way because neither has a character of its
/// own. The reader turns them back into the parallel sign the tree spells.
pub(crate) fn expand_delimiter(code: u16) -> Option<char> {
    match code {
        0xEC09 | 0xEC0A => Some('\u{2225}'),
        _ => None,
    }
}

/// The family a delimiter belongs to, if any.
///
/// A custom delimiter that spells the glyph one of the families draws belongs to that family, so
/// it is written with the template that draws it rather than as an ad-hoc interval.
pub(crate) fn family_of(delim: Delim) -> Option<(u8, char, char)> {
    let found = match delim {
        Delim::Angle | Delim::Arrow => &FAMILIES[0],
        Delim::Paren => &FAMILIES[1],
        Delim::Brace => &FAMILIES[2],
        Delim::Bracket => &FAMILIES[3],
        Delim::Abs => &FAMILIES[4],
        Delim::Norm | Delim::DoubleBar => &FAMILIES[5],
        Delim::Floor => &FAMILIES[6],
        Delim::Ceil => &FAMILIES[7],
        Delim::Custom(ch) => FAMILIES.iter().find(|family| family.is_glyph(ch))?,
        Delim::None => return None,
        // A delimiter a later version adds has no family.
        _ => return None,
    };
    Some((found.selector, found.open, found.close))
}

/// Whether a delimiter is the glyph its family draws on the given side.
pub(crate) fn natural_side(delim: Delim, family: (u8, char, char), opening: bool) -> bool {
    let natural = if opening { family.1 } else { family.2 };
    match delim {
        Delim::Custom(ch) => ch == natural || (family.0 == DOUBLE_BAR && ch == '\u{2225}'),
        _ => delimiter_char_of(delim, opening) == Some(natural),
    }
}

/// The character a named delimiter is drawn with on one side, or `None` when it draws nothing.
fn delimiter_char_of(delim: Delim, opening: bool) -> Option<char> {
    if opening { delim.open() } else { delim.close() }
}

/// The delimiter a fence template draws, given its selector and the sides that are present.
pub(crate) fn delimiter_of(selector: u8, left: bool, right: bool) -> (Delim, Delim) {
    let family = FAMILIES.iter().find(|family| family.selector == selector);
    let open = match (family, left) {
        (Some(family), true) => delim_from_glyph(family, family.open, true),
        _ => Delim::None,
    };
    let close = match (family, right) {
        (Some(family), true) => delim_from_glyph(family, family.close, false),
        _ => Delim::None,
    };
    (open, close)
}

/// The delimiter a glyph stands for inside a fence of `family`.
fn delim_from_glyph(family: &Family, glyph: char, opening: bool) -> Delim {
    match (family.selector, opening, glyph) {
        (0, true, _) => Delim::Angle,
        (0, false, _) => Delim::Angle,
        (1, _, '(') => Delim::Paren,
        (1, _, ')') => Delim::Paren,
        (2, _, '{') => Delim::Brace,
        (2, _, '}') => Delim::Brace,
        (3, _, '[') => Delim::Bracket,
        (3, _, ']') => Delim::Bracket,
        (4, _, '|') => Delim::Abs,
        (5, _, _) => Delim::DoubleBar,
        (6, _, '\u{230A}') => Delim::Floor,
        (6, _, '\u{230B}') => Delim::Floor,
        (7, _, '\u{2308}') => Delim::Ceil,
        (7, _, '\u{2309}') => Delim::Ceil,
        _ => Delim::Custom(glyph),
    }
}

/// The interval template codes for a delimiter, or `None` when it is not one of the four
/// characters the interval template can spell.
pub(crate) fn interval_code(delim: Delim, left: bool) -> Option<u32> {
    let ch = match delim {
        Delim::Paren => {
            if left {
                '('
            } else {
                ')'
            }
        }
        Delim::Bracket => {
            if left {
                '['
            } else {
                ']'
            }
        }
        Delim::Custom(ch) => ch,
        _ => return None,
    };
    let code = match ch {
        '(' => 0,
        ')' => 1,
        '[' => 2,
        ']' => 3,
        _ => return None,
    };
    Some(if left { code } else { code << 4 })
}

/// The delimiter an interval template code stands for.
///
/// An interval can draw a delimiter pointing "the wrong way" — a closing bracket as the left
/// delimiter, say — which is a custom delimiter in the equation tree.
pub(crate) fn interval_delim(code: u32, left: bool) -> Delim {
    if left {
        match code & 0x03 {
            0 => Delim::Paren,
            1 => Delim::Custom(')'),
            2 => Delim::Bracket,
            _ => Delim::Custom(']'),
        }
    } else {
        match code & 0x30 {
            0x00 => Delim::Custom('('),
            0x10 => Delim::Paren,
            0x20 => Delim::Custom('['),
            _ => Delim::Bracket,
        }
    }
}

/// Horizontal alignment from an MTEF alignment value.
pub(crate) fn side_of(value: u8) -> Side {
    match value {
        1 => Side::Left,
        3 => Side::Right,
        4 => Side::AtRelation,
        5 => Side::AtDecimal,
        _ => Side::Center,
    }
}

/// MTEF alignment value for a horizontal side.
pub(crate) fn side_value(side: Side) -> u8 {
    match side {
        Side::Left => 1,
        Side::Right => 3,
        Side::AtRelation => 4,
        Side::AtDecimal => 5,
        Side::Center => 2,
        // An alignment a later version adds writes as centred.
        _ => 2,
    }
}

/// Partition line style from an MTEF two-bit value.
pub(crate) fn line_of(value: u8) -> LineStyle {
    match value & 0x03 {
        1 => LineStyle::Solid,
        2 => LineStyle::Dashed,
        3 => LineStyle::Dotted,
        _ => LineStyle::None,
    }
}

/// MTEF two-bit value for a partition line style.
pub(crate) fn line_value(style: LineStyle) -> u8 {
    match style {
        LineStyle::None => 0,
        LineStyle::Solid => 1,
        LineStyle::Dashed => 2,
        LineStyle::Dotted => 3,
        // A line style a later version adds draws no line.
        _ => 0,
    }
}

/// Cell alignment from an MTEF v_just value.
///
/// A table record defines only the three cell alignments: top, baseline and bottom. The other
/// two values of [`VerticalAlign`] describe a whole table and fall back to the baseline.
pub(crate) fn cell_align_of(value: u8) -> VerticalAlign {
    match value {
        0 => VerticalAlign::Top,
        2 => VerticalAlign::Bottom,
        _ => VerticalAlign::Center,
    }
}

/// MTEF v_just value for a cell alignment.
pub(crate) fn cell_align_value(align: VerticalAlign) -> u8 {
    match align {
        VerticalAlign::Top => 0,
        VerticalAlign::Bottom => 2,
        _ => 1,
    }
}

/// Vertical alignment from an MTEF alignment value.
pub(crate) fn vertical_of(value: u8) -> VerticalAlign {
    match value {
        0 => VerticalAlign::Top,
        2 => VerticalAlign::Bottom,
        3 => VerticalAlign::Centered,
        4 => VerticalAlign::Axis,
        _ => VerticalAlign::Center,
    }
}

/// MTEF alignment value for a vertical alignment.
pub(crate) fn vertical_value(align: VerticalAlign) -> u8 {
    match align {
        VerticalAlign::Top => 0,
        VerticalAlign::Center => 1,
        VerticalAlign::Bottom => 2,
        VerticalAlign::Centered => 3,
        VerticalAlign::Axis => 4,
        // An alignment a later version adds writes as the baseline.
        _ => 1,
    }
}

// --------------------------------------------------------------------------- accents

/// The accent a template draws when its glyph is not decisive.
pub(crate) fn accent_of_template(selector: u8, variation: u32) -> (AccentKind, bool) {
    match selector {
        12 => (
            if variation & 0x0001 != 0 {
                AccentKind::Line
            } else {
                AccentKind::Bar
            },
            true,
        ),
        13 => (
            if variation & 0x0001 != 0 {
                AccentKind::Line
            } else {
                AccentKind::Bar
            },
            false,
        ),
        14 => (AccentKind::ArrowRight, false),
        24 => (
            if variation & 0x0001 != 0 {
                AccentKind::OverBrace
            } else {
                AccentKind::UnderBrace
            },
            variation & 0x0001 == 0,
        ),
        25 => (
            if variation & 0x0001 != 0 {
                AccentKind::OverBracket
            } else {
                AccentKind::UnderBracket
            },
            variation & 0x0001 == 0,
        ),
        31 => (AccentKind::Vector, variation & 0x0004 != 0),
        32 => (AccentKind::Tilde, false),
        33 => (AccentKind::Hat, false),
        34 => (AccentKind::Arc, false),
        35 => (AccentKind::JointStatus, false),
        36 => (
            match variation & 0x0007 {
                0x0002 => AccentKind::StrikeUp,
                0x0004 => AccentKind::StrikeDown,
                0x0006 => AccentKind::CrossStrike,
                _ => AccentKind::Strike,
            },
            false,
        ),
        _ => (AccentKind::Strike, false),
    }
}

/// The accent a decorative glyph stands for.
pub(crate) fn accent_of_glyph(glyph: char) -> Option<(AccentKind, bool)> {
    Some(match glyph {
        '\u{02C6}' => (AccentKind::Hat, false),
        '\u{0302}' => (AccentKind::WideHat, false),
        '~' => (AccentKind::Tilde, false),
        '\u{0303}' => (AccentKind::WideTilde, false),
        '\u{02D9}' => (AccentKind::Dot, false),
        '\u{00A8}' => (AccentKind::DoubleDot, false),
        '\u{20DB}' => (AccentKind::TripleDot, false),
        '\u{20DC}' => (AccentKind::QuadDot, false),
        '\u{02D8}' => (AccentKind::Breve, false),
        '\u{02C7}' => (AccentKind::Check, false),
        '\u{00B4}' => (AccentKind::Acute, false),
        '`' => (AccentKind::Grave, false),
        '\u{02DA}' | '\u{00B0}' => (AccentKind::Circle, false),
        '\u{20D7}' => (AccentKind::Vector, false),
        '\u{2192}' => (AccentKind::ArrowRight, false),
        '\u{2190}' => (AccentKind::ArrowLeft, false),
        '\u{21C0}' => (AccentKind::HarpoonRight, false),
        '\u{21BC}' => (AccentKind::HarpoonLeft, false),
        '\u{2194}' => (AccentKind::DoubleArrow, false),
        '\u{0311}' => (AccentKind::Arc, false),
        '\u{0338}' => (AccentKind::StrikeUp, false),
        '\u{0337}' => (AccentKind::StrikeDown, false),
        '\u{23DC}' | '\u{2322}' => (AccentKind::OverParen, false),
        '\u{23DD}' | '\u{2323}' => (AccentKind::UnderParen, true),
        '\u{23DE}' => (AccentKind::OverBrace, false),
        '\u{23DF}' => (AccentKind::UnderBrace, true),
        '\u{23B4}' | '\u{EC0D}' => (AccentKind::OverBracket, false),
        '\u{23B5}' | '\u{EC0C}' => (AccentKind::UnderBracket, true),
        _ => return None,
    })
}

/// The decorative glyph MathType writes in a horizontal template.
///
/// MathType names a brace through the Fences face's presentation forms, an under brace U+FE38 and
/// an over brace U+FE37, and names a bracket through that face's private MTCodes, an under bracket
/// U+EC0C and an over bracket U+EC0D. The plain Unicode bracket characters the tree carries
/// (U+23B4 and U+23B5) are not what its template draws.
fn horizontal_glyph(kind: AccentKind) -> Option<char> {
    match kind {
        AccentKind::UnderBrace => Some('\u{FE38}'),
        AccentKind::OverBrace => Some('\u{FE37}'),
        AccentKind::UnderBracket => Some('\u{EC0C}'),
        AccentKind::OverBracket => Some('\u{EC0D}'),
        _ => None,
    }
}

/// The template and variation a written accent uses, with the decorative glyph to emit.
///
/// The template decides which side of its contents the mark is drawn on, and the glyph decides
/// which mark it is, so an accent that goes under its contents and has no template of its own is
/// written as an underbar carrying its own glyph.
pub(crate) fn template_of_accent(kind: AccentKind, under: bool) -> (u8, u32, Option<char>) {
    let glyph = horizontal_glyph(kind).or_else(|| kind.glyph());
    if let Some((selector, variation)) = brace_template(kind) {
        return (selector, variation, glyph);
    }
    match kind {
        AccentKind::Bar | AccentKind::Line => (
            if under { 12 } else { 13 },
            u32::from(kind == AccentKind::Line),
            None,
        ),
        AccentKind::OverParen | AccentKind::UnderParen => (34, 0, glyph),
        AccentKind::Arc => (34, 0, None),
        AccentKind::JointStatus => (35, 0, None),
        AccentKind::Vector => (31, 0x0002 | if under { 0x0004 } else { 0 }, glyph),
        AccentKind::Strike => (36, 0x0001, None),
        AccentKind::StrikeUp => (36, 0x0002, None),
        AccentKind::StrikeDown => (36, 0x0004, None),
        AccentKind::CrossStrike => (36, 0x0006, None),
        AccentKind::HarpoonRight | AccentKind::HarpoonLeft | AccentKind::DoubleArrow if !under => (
            14,
            if kind == AccentKind::HarpoonRight {
                0x0002 | 0x0020
            } else if kind == AccentKind::HarpoonLeft {
                0x0002 | 0x0010
            } else {
                0x0000
            },
            glyph,
        ),
        AccentKind::ArrowRight | AccentKind::ArrowLeft if !under => (
            14,
            if kind == AccentKind::ArrowLeft {
                0x10
            } else {
                0x20
            },
            glyph,
        ),
        // Hats, arcs, points and the accents with no template of their own share the hat
        // template, which draws over its contents, or the underbar when they go under them.
        _ => (if under { 12 } else { 33 }, 0, glyph),
    }
}

/// The template selector and variation a labelled brace accent uses.
///
/// A horizontal brace and a horizontal bracket own a small slot beside their main slot, so an
/// accent drawn by one of them carries its label in that slot instead of in a limits template
/// around the accent. `None` names the accents that have no such template.
pub(crate) fn brace_template(kind: AccentKind) -> Option<(u8, u32)> {
    Some(match kind {
        AccentKind::OverBrace => (24, 0x0001),
        AccentKind::UnderBrace => (24, 0x0000),
        AccentKind::OverBracket => (25, 0x0001),
        AccentKind::UnderBracket => (25, 0x0000),
        _ => return None,
    })
}

/// Whether a template decides the side of the material it decorates itself.
pub(crate) fn template_has_side(selector: u8) -> bool {
    matches!(selector, 12 | 13 | 24 | 25 | 31)
}

// --------------------------------------------------------------------- embellishments

/// The accent an embellishment type draws.
pub(crate) fn accent_of_embellishment(kind: u8) -> Option<(AccentKind, bool)> {
    Some(match kind {
        2 => (AccentKind::Dot, false),
        3 => (AccentKind::DoubleDot, false),
        4 => (AccentKind::TripleDot, false),
        5 => (AccentKind::QuadDot, false),
        8 => (AccentKind::Tilde, false),
        9 => (AccentKind::Hat, false),
        10 => (AccentKind::Strike, false),
        11 => (AccentKind::ArrowRight, false),
        12 => (AccentKind::ArrowLeft, false),
        16 | 17 => (AccentKind::Bar, false),
        19 | 20 => (AccentKind::OverParen, false),
        21..=23 => (AccentKind::Strike, false),
        25 => (AccentKind::Dot, true),
        26 => (AccentKind::DoubleDot, true),
        27 => (AccentKind::TripleDot, true),
        28 => (AccentKind::QuadDot, true),
        29 => (AccentKind::Bar, true),
        30 => (AccentKind::Tilde, true),
        31 | 32 => (AccentKind::UnderParen, true),
        33 => (AccentKind::ArrowRight, true),
        34 => (AccentKind::ArrowLeft, true),
        _ => return None,
    })
}

/// The embellishment an accent is spelled as, for accents the format draws over or under a
/// single character.
///
/// This is how MathType itself writes an accent on one character; accents over anything longer
/// are written as templates instead.
pub(crate) fn embellishment_of_accent(kind: AccentKind, under: bool) -> Option<u8> {
    Some(match (kind, under) {
        (AccentKind::Dot, false) => 2,
        (AccentKind::DoubleDot, false) => 3,
        (AccentKind::TripleDot, false) => 4,
        (AccentKind::QuadDot, false) => 5,
        (AccentKind::Tilde, false) => 8,
        (AccentKind::Hat, false) => 9,
        (AccentKind::Strike, false) => 10,
        (AccentKind::ArrowRight, false) => 11,
        (AccentKind::ArrowLeft, false) => 12,
        (AccentKind::Dot, true) => 25,
        (AccentKind::DoubleDot, true) => 26,
        (AccentKind::TripleDot, true) => 27,
        (AccentKind::QuadDot, true) => 28,
        (AccentKind::Tilde, true) => 30,
        (AccentKind::UnderParen, true) => 31,
        (AccentKind::ArrowRight, true) => 33,
        (AccentKind::ArrowLeft, true) => 34,
        _ => return None,
    })
}

// ------------------------------------------------------------------------ preferences

/// The default typesizes every written stream declares, in the order the stream lists them.
pub(crate) const DEFAULT_SIZES: [(Unit, &str); 8] = [
    (Unit::Points, "12"),
    (Unit::Points, "7"),
    (Unit::Points, "5"),
    (Unit::Points, "18"),
    (Unit::Points, "12"),
    (Unit::Percent, "75"),
    (Unit::Percent, "150"),
    (Unit::Points, "1"),
];

/// The default spacing every written stream declares, in the order the stream lists them.
///
/// These are MathType 7's factory settings, all percentages of the full typesize; entries 16, 17
/// and 22 are percentages of their normal value.
pub(crate) const DEFAULT_SPACES: [(Unit, &str); 30] = [
    (Unit::Percent, "150"),
    (Unit::Percent, "150"),
    (Unit::Percent, "100"),
    (Unit::Percent, "45"),
    (Unit::Percent, "25"),
    (Unit::Percent, "8"),
    (Unit::Percent, "25"),
    (Unit::Percent, "100"),
    (Unit::Percent, "100"),
    (Unit::Percent, "35"),
    (Unit::Percent, "100"),
    (Unit::Percent, "8"),
    (Unit::Percent, "5"),
    (Unit::Percent, "2.5"),
    (Unit::Percent, "8"),
    (Unit::Percent, "8"),
    (Unit::Percent, "100"),
    (Unit::Percent, "100"),
    (Unit::Percent, "0"),
    (Unit::Percent, "8"),
    (Unit::Percent, "17"),
    (Unit::Percent, "8"),
    (Unit::Percent, "100"),
    (Unit::Percent, "12.5"),
    (Unit::Percent, "45"),
    (Unit::Percent, "5"),
    (Unit::Percent, "5"),
    (Unit::Percent, "5"),
    (Unit::Percent, "5"),
    (Unit::Percent, "10"),
];

/// The character style each standard style is defined with, in typeface order.
///
/// The last slot is the CJK style. MathType declares 宋体 as font definition 5 and points this
/// slot at it in every stream it writes, so a written stream declares the same table; the
/// recorded streams in `tests/data` end their style table with font definition 5.
pub(crate) const DEFAULT_STYLES: [(Option<usize>, u8); 12] = [
    (Some(1), 0),
    (Some(1), 0),
    (Some(1), STYLE_ITALIC),
    (Some(2), STYLE_ITALIC),
    (Some(2), 0),
    (Some(2), 0),
    (Some(1), STYLE_BOLD),
    (Some(1), 0),
    (Some(3), 0),
    (Some(1), 0),
    (Some(4), 0),
    (Some(5), 0),
];
