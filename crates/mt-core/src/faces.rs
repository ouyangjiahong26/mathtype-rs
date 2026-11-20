//! The character-to-class conventions the formats follow.
//!
//! MTEF records the typeface of every character but not its atom class, Office Math records
//! neither, and MathML records the class only where it differs from its own defaults. Every
//! reader therefore derives a character's class from the character itself, and the writer of a
//! format that has defaults needs the same answer to know when it has to write the class out.
//! The preview also needs it, because it draws a character with the face MathType drew it with.
//!
//! Two conventions cover that work, and each format names the one it follows:
//!
//! * [`Convention::MathType`] is the class MathType's own output implies, taken from the TeX
//!   classes. The MTEF reader and writer and the preview use it.
//! * [`Convention::Markup`] is the default class MathML's writer and reader share. Office Math
//!   follows it too, since it records no class at all. MathML spaces `mo` by its operator
//!   dictionary rather than by the TeX classes, so the two conventions disagree about `/`, which
//!   is a binary operator in the markup convention and an ordinary character in MathType, about
//!   `:`, which is punctuation in the markup convention and a relation in MathType, and about the
//!   characters MathType classes as operators or relations while the markup convention leaves
//!   them ordinary. Those are the circled n-ary operators 2A00 and 2A03 to 2A06, the union and
//!   intersection signs 2229 and 222A, the arrows 2191, 2193, 2194, 21A6, 27F9 and 27FA, and the
//!   relations 220B, 2223, 2224, 2225, 22A5, 224D, 226A and 226B.
//!
//! What a format adds on top of the class stays in that format's crate: the `fence`, `separators`
//! and class markers `mt-mathml` writes on `mo`, the delimiters each markup format spells a
//! `Delim` as, and the operator spacing both formats leave to the renderer.

use crate::{Class, Font};

/// Characters that take limits when they carry scripts.
const LARGE_OPS: &str = "\u{2211}\u{220F}\u{2210}\u{22C0}\u{22C1}\u{22C2}\u{22C3}\u{2A00}\u{2A01}\u{2A02}\u{2A03}\u{2A04}\u{2A05}\u{2A06}\u{222B}\u{222C}\u{222D}\u{222E}\u{222F}\u{2230}";

const BINARY: &str = "+-*\u{2212}\u{00B1}\u{2213}\u{00D7}\u{00F7}\u{22C5}\u{2217}\u{00B7}\u{2218}\u{2216}\u{2227}\u{2228}\u{2229}\u{222A}\u{2295}\u{2296}\u{2297}\u{2299}\u{2216}";

const RELATIONS: &str = "=<>:\u{2264}\u{2265}\u{2260}\u{2248}\u{2261}\u{2208}\u{2209}\u{2282}\u{2283}\u{2286}\u{2287}\
\u{2192}\u{2190}\u{2194}\u{21D2}\u{21D4}\u{21A6}\u{2191}\u{2193}\u{27F9}\u{27FA}\u{223C}\u{221D}\u{2245}\u{225C}\
\u{2323}\u{2254}\u{2255}\u{220B}\u{2225}\u{2223}\u{2224}\u{22A5}\u{224D}\u{226A}\u{226B}";

const OPENERS: &str = "([{\u{27E8}\u{230A}\u{2308}\u{27E6}\u{301A}";
const CLOSERS: &str = ")]}\u{27E9}\u{230B}\u{2309}\u{27E7}\u{301B}";
const PUNCTUATION: &str = ",;";

/// Characters the MathType convention classes as operators or relations and the markup convention
/// leaves ordinary. The module documentation lists them by group.
const MARKUP_ORDINARY: &str = "\u{2A00}\u{2A03}\u{2A04}\u{2A05}\u{2A06}\u{2229}\u{222A}\u{2191}\u{2193}\u{2194}\u{21A6}\u{27F9}\u{27FA}\u{220B}\u{2225}\u{2223}\u{2224}\u{22A5}\u{224D}\u{226A}\u{226B}";

/// The character the markup convention spaces as a binary operator while the MathType convention
/// leaves it ordinary.
const MARKUP_BINARY: &str = "/";

/// The character the markup convention spaces as punctuation while the MathType convention
/// classes it as a relation.
const MARKUP_PUNCTUATION: &str = ":";

/// The character-classification convention a format follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Convention {
    /// The class MathType's own output implies, which follows the TeX classes.
    MathType,
    /// The default class MathML's writer and reader share, which Office Math follows as well.
    Markup,
}

/// Whether the character is a large operator in the MathType convention.
fn is_large_op(ch: char) -> bool {
    LARGE_OPS.contains(ch)
}

/// The atom class the bare character carries in the MathType convention.
fn mathtype_class(ch: char) -> Class {
    if is_large_op(ch) {
        Class::Op
    } else if OPENERS.contains(ch) {
        Class::Open
    } else if CLOSERS.contains(ch) {
        Class::Close
    } else if PUNCTUATION.contains(ch) {
        Class::Punct
    } else if BINARY.contains(ch) {
        Class::Bin
    } else if RELATIONS.contains(ch) {
        Class::Rel
    } else {
        Class::Ord
    }
}

/// The atom class a bare character carries in the MathType convention.
///
/// A character that is not in one of the tables is an ordinary atom, so a variable and a digit
/// classify the same way.
pub fn class_of_char(ch: char) -> Class {
    class_of_char_with(ch, Convention::MathType)
}

/// The atom class a bare character carries in `convention`.
pub fn class_of_char_with(ch: char, convention: Convention) -> Class {
    match convention {
        Convention::MathType => mathtype_class(ch),
        Convention::Markup => {
            if MARKUP_ORDINARY.contains(ch) {
                Class::Ord
            } else if MARKUP_BINARY.contains(ch) {
                Class::Bin
            } else if MARKUP_PUNCTUATION.contains(ch) {
                Class::Punct
            } else {
                mathtype_class(ch)
            }
        }
    }
}

/// Whether the character takes limits when it carries scripts in `convention`.
pub fn is_large_op_with(ch: char, convention: Convention) -> bool {
    match convention {
        Convention::MathType => is_large_op(ch),
        Convention::Markup => is_large_op(ch) && !MARKUP_ORDINARY.contains(ch),
    }
}

/// Whether MathType draws the character from the Symbol face: operators, relations and the
/// ordinary symbols the text face has no glyph for.
pub fn is_symbol_face(ch: char) -> bool {
    if ch.is_ascii() {
        return false;
    }
    is_large_op(ch)
        || matches!(class_of_char(ch), Class::Bin | Class::Rel)
        || matches!(
            ch,
            '\u{2205}'
                | '\u{221E}'
                | '\u{2202}'
                | '\u{2207}'
                | '\u{210F}'
                | '\u{2113}'
                | '\u{2135}'
                | '\u{2118}'
                | '\u{2220}'
        )
}

/// Whether MathType draws the character from the CJK face.
///
/// The CJK face covers the writing systems of Chinese, Japanese and Korean: their punctuation,
/// kana and ideographs, including the compatibility and extension blocks. MathType declares that
/// face in every stream it writes and selects it with typeface 12.
pub fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x1100..=0x11FF      // hangul jamo
        | 0x2E80..=0x2FDF    // CJK radicals and Kangxi radicals
        | 0x2FF0..=0x2FFF    // ideographic description characters
        | 0x3000..=0x30FF    // CJK punctuation, hiragana and katakana
        | 0x3100..=0x312F    // bopomofo
        | 0x3130..=0x318F    // hangul compatibility jamo
        | 0x3190..=0x319F    // kanbun
        | 0x31A0..=0x31BF    // bopomofo extended
        | 0x31C0..=0x31EF    // CJK strokes
        | 0x31F0..=0x31FF    // katakana phonetic extensions
        | 0x3200..=0x33FF    // enclosed CJK letters and months, compatibility
        | 0x3400..=0x4DBF    // CJK unified ideographs extension A
        | 0x4E00..=0x9FFF    // CJK unified ideographs
        | 0xA960..=0xA97F    // hangul jamo extended-A
        | 0xAC00..=0xD7AF    // hangul syllables
        | 0xD7B0..=0xD7FF    // hangul jamo extended-B
        | 0xF900..=0xFAFF    // CJK compatibility ideographs
        | 0xFE10..=0xFE1F    // vertical forms
        | 0xFE30..=0xFE4F    // CJK compatibility forms
        | 0xFE50..=0xFE6F    // small form variants
        | 0xFF00..=0xFFEF    // halfwidth and fullwidth forms
        | 0x1B000..=0x1B16F  // kana supplement and extended
        | 0x1F200..=0x1F2FF  // enclosed ideographic supplement
        | 0x20000..=0x3FFFF  // CJK unified ideographs extensions B and later
    )
}

/// Letterlike symbols in the BMP, with the letter and face each one stands for.
///
/// MathType spells a styled letter whose Unicode block has a BMP character as that character, in
/// the face its standard faces do not cover, i.e. the extra face. A tree keeps the plain letter in
/// the styled face instead, so this table is the way between the two: the reader recovers the
/// letter and face from the saved character, the writer recovers the saved character from them,
/// and the preview asks which characters MathType saved in the extra face at all.
///
/// Sorted by character, for a binary search.
const EXTRA_LETTERS: [(char, char, Font); 23] = [
    ('\u{2102}', 'C', Font::DoubleStruck),
    ('\u{210A}', 'g', Font::Script),
    ('\u{210B}', 'H', Font::Script),
    ('\u{210C}', 'H', Font::Fraktur),
    ('\u{210D}', 'H', Font::DoubleStruck),
    ('\u{2110}', 'I', Font::Script),
    ('\u{2111}', 'I', Font::Fraktur),
    ('\u{2112}', 'L', Font::Script),
    ('\u{2115}', 'N', Font::DoubleStruck),
    ('\u{2119}', 'P', Font::DoubleStruck),
    ('\u{211A}', 'Q', Font::DoubleStruck),
    ('\u{211B}', 'R', Font::Script),
    ('\u{211C}', 'R', Font::Fraktur),
    ('\u{211D}', 'R', Font::DoubleStruck),
    ('\u{2124}', 'Z', Font::DoubleStruck),
    ('\u{2128}', 'Z', Font::Fraktur),
    ('\u{212C}', 'B', Font::Script),
    ('\u{212D}', 'C', Font::Fraktur),
    ('\u{212F}', 'e', Font::Script),
    ('\u{2130}', 'E', Font::Script),
    ('\u{2131}', 'F', Font::Script),
    ('\u{2133}', 'M', Font::Script),
    ('\u{2134}', 'o', Font::Script),
];

/// The letter and face a letterlike symbol in the BMP stands for.
pub fn extra_letter(ch: char) -> Option<(char, Font)> {
    let index = EXTRA_LETTERS
        .binary_search_by_key(&ch, |(symbol, _, _)| *symbol)
        .ok()?;
    let (_, letter, font) = EXTRA_LETTERS[index];
    Some((letter, font))
}

/// The letterlike symbol in the BMP MathType saves a styled letter as, when Unicode has one.
pub fn extra_symbol(letter: char, font: Font) -> Option<char> {
    EXTRA_LETTERS
        .iter()
        .find(|(_, saved, face)| *saved == letter && *face == font)
        .map(|(symbol, _, _)| *symbol)
}

/// Whether MathType saves the character in the extra face.
pub fn is_extra_face(ch: char) -> bool {
    extra_letter(ch).is_some()
}

#[cfg(test)]
mod tests {
    use super::{
        Convention, class_of_char, class_of_char_with, is_cjk, is_large_op_with, is_symbol_face,
    };
    use crate::Class;

    #[test]
    fn cjk_letters_and_punctuation_take_the_cjk_face() {
        for ch in [
            '\u{4E3A}',
            '\u{4E2D}',
            '\u{3001}',
            '\u{3002}',
            '\u{300C}',
            '\u{3042}',
            '\u{30A2}',
            '\u{2FF0}',
            '\u{31B0}',
            '\u{31F0}',
            '\u{FF08}',
            '\u{FF11}',
            '\u{FA0E}',
            '\u{1B000}',
            '\u{1F200}',
            '\u{20000}',
            '\u{1100}',
            '\u{3131}',
            '\u{AC00}',
            '\u{3190}',
            '\u{FE10}',
            '\u{FE50}',
        ] {
            assert!(is_cjk(ch), "{ch:?} is drawn from the CJK face");
        }
    }

    #[test]
    fn latin_letters_greek_and_math_symbols_stay_out_of_the_cjk_face() {
        for ch in [
            'A', 'x', '0', '\u{03B1}', '\u{2211}', '\u{2192}', '\u{00E9}',
        ] {
            assert!(!is_cjk(ch), "{ch:?} is not drawn from the CJK face");
        }
    }

    #[test]
    fn operators_relations_and_large_operators_take_the_symbol_face() {
        for ch in [
            '\u{2212}', '\u{2211}', '\u{2208}', '\u{2264}', '\u{00B1}', '\u{00D7}', '\u{222B}',
            '\u{220F}',
        ] {
            assert!(is_symbol_face(ch), "{ch:?} is drawn from the Symbol face");
        }
    }

    #[test]
    fn ordinary_symbols_the_text_face_lacks_take_the_symbol_face() {
        for ch in ['\u{2205}', '\u{221E}', '\u{2202}', '\u{2207}'] {
            assert!(is_symbol_face(ch), "{ch:?} is drawn from the Symbol face");
        }
    }

    #[test]
    fn ascii_and_variable_letters_stay_in_the_text_face() {
        for ch in [
            '-', '+', '=', 'x', 'A', '0', '\u{03B1}', '\u{03C6}', '\u{221A}',
        ] {
            assert!(!is_symbol_face(ch), "{ch:?} is drawn from the text face");
        }
    }

    #[test]
    fn a_bare_character_classifies_by_the_latex_conventions() {
        assert_eq!(class_of_char('\u{2211}'), Class::Op);
        assert_eq!(class_of_char('\u{2212}'), Class::Bin);
        assert_eq!(class_of_char('\u{2208}'), Class::Rel);
        assert_eq!(class_of_char('('), Class::Open);
        assert_eq!(class_of_char(']'), Class::Close);
        assert_eq!(class_of_char(','), Class::Punct);
        assert_eq!(class_of_char('x'), Class::Ord);
        assert_eq!(class_of_char('0'), Class::Ord);
    }

    #[test]
    fn the_markup_convention_takes_the_slash_as_binary_and_the_colon_as_punctuation() {
        assert_eq!(class_of_char_with('/', Convention::MathType), Class::Ord);
        assert_eq!(class_of_char_with('/', Convention::Markup), Class::Bin);
        assert_eq!(class_of_char_with(':', Convention::MathType), Class::Rel);
        assert_eq!(class_of_char_with(':', Convention::Markup), Class::Punct);
    }

    #[test]
    fn the_markup_convention_leaves_the_arrows_and_the_extra_relations_ordinary() {
        for ch in [
            '\u{2191}', '\u{2193}', '\u{2194}', '\u{21A6}', '\u{27F9}', '\u{27FA}', '\u{220B}',
            '\u{2225}', '\u{2223}', '\u{2224}', '\u{22A5}', '\u{224D}', '\u{226A}', '\u{226B}',
        ] {
            assert_eq!(class_of_char_with(ch, Convention::MathType), Class::Rel);
            assert_eq!(
                class_of_char_with(ch, Convention::Markup),
                Class::Ord,
                "{ch:?} is ordinary in the markup convention"
            );
        }
    }

    #[test]
    fn the_markup_convention_leaves_the_union_intersection_and_the_circled_operators_ordinary() {
        for ch in ['\u{2229}', '\u{222A}'] {
            assert_eq!(class_of_char_with(ch, Convention::MathType), Class::Bin);
            assert_eq!(class_of_char_with(ch, Convention::Markup), Class::Ord);
        }
        for ch in ['\u{2A00}', '\u{2A03}', '\u{2A04}', '\u{2A05}', '\u{2A06}'] {
            assert!(is_large_op_with(ch, Convention::MathType), "{ch:?}");
            assert!(!is_large_op_with(ch, Convention::Markup), "{ch:?}");
            assert_eq!(class_of_char_with(ch, Convention::Markup), Class::Ord);
        }
    }

    #[test]
    fn both_conventions_agree_on_the_shared_operators_and_the_delimiters() {
        for ch in [
            '\u{2211}', '\u{220F}', '\u{2210}', '\u{222B}', '\u{2230}', '\u{22C0}', '\u{22C1}',
            '\u{22C2}', '\u{22C3}', '\u{2A01}', '\u{2A02}',
        ] {
            assert!(is_large_op_with(ch, Convention::MathType), "{ch:?}");
            assert!(is_large_op_with(ch, Convention::Markup), "{ch:?}");
        }
        for (ch, class) in [
            ('(', Class::Open),
            (')', Class::Close),
            ('[', Class::Open),
            (']', Class::Close),
            ('{', Class::Open),
            ('}', Class::Close),
            ('\u{27E8}', Class::Open),
            ('\u{27E9}', Class::Close),
            ('+', Class::Bin),
            ('=', Class::Rel),
            (',', Class::Punct),
            (';', Class::Punct),
            ('x', Class::Ord),
            ('0', Class::Ord),
        ] {
            assert_eq!(class_of_char_with(ch, Convention::MathType), class);
            assert_eq!(class_of_char_with(ch, Convention::Markup), class);
        }
    }

    #[test]
    fn the_letterlike_table_is_sorted_for_the_binary_search() {
        assert!(
            super::EXTRA_LETTERS
                .windows(2)
                .all(|pair| pair[0].0 < pair[1].0),
            "the table is searched by character, so it must stay sorted"
        );
    }

    #[test]
    fn letterlike_symbols_name_the_letter_and_face_math_type_saved_them_for() {
        use super::extra_letter;
        assert_eq!(
            extra_letter('\u{211D}'),
            Some(('R', crate::Font::DoubleStruck))
        );
        assert_eq!(extra_letter('\u{212C}'), Some(('B', crate::Font::Script)));
        assert_eq!(extra_letter('\u{212D}'), Some(('C', crate::Font::Fraktur)));
        assert_eq!(extra_letter('R'), None);
        assert_eq!(
            extra_letter('\u{1D54D}'),
            None,
            "the block has no BMP character"
        );
    }

    #[test]
    fn the_extra_face_covers_the_letterlike_symbols_in_the_bmp() {
        use super::is_extra_face;
        for ch in ['\u{211D}', '\u{212C}', '\u{212D}', '\u{2102}', '\u{2134}'] {
            assert!(is_extra_face(ch), "{ch:?} is saved in the extra face");
        }
        for ch in ['R', '\u{1D54D}', '\u{2113}', '\u{210F}'] {
            assert!(!is_extra_face(ch), "{ch:?} is not saved in the extra face");
        }
    }
}
