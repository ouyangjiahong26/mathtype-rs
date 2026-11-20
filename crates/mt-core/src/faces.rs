//! The character-to-face conventions MathType's own output follows.
//!
//! An MTEF stream records the typeface of every character but not its atom class, so the reader and
//! the writer derive a character's class from the character itself. The preview draws a character
//! with the face MathType drew it with, which needs the same answer. Both sides consult the tables
//! here, so the preview and the embedded object cannot drift apart.

use crate::Class;

/// Characters that take limits when they carry scripts.
const LARGE_OPS: &str = "\u{2211}\u{220F}\u{2210}\u{22C0}\u{22C1}\u{22C2}\u{22C3}\u{2A00}\u{2A01}\u{2A02}\u{2A03}\u{2A04}\u{2A05}\u{2A06}\u{222B}\u{222C}\u{222D}\u{222E}\u{222F}\u{2230}";

const BINARY: &str = "+-*\u{2212}\u{00B1}\u{2213}\u{00D7}\u{00F7}\u{22C5}\u{2217}\u{00B7}\u{2218}\u{2216}\u{2227}\u{2228}\u{2229}\u{222A}\u{2295}\u{2296}\u{2297}\u{2299}\u{2216}";

const RELATIONS: &str = "=<>:\u{2264}\u{2265}\u{2260}\u{2248}\u{2261}\u{2208}\u{2209}\u{2282}\u{2283}\u{2286}\u{2287}\
\u{2192}\u{2190}\u{2194}\u{21D2}\u{21D4}\u{21A6}\u{2191}\u{2193}\u{27F9}\u{27FA}\u{223C}\u{221D}\u{2245}\u{225C}\
\u{2323}\u{2254}\u{2255}\u{220B}\u{2225}\u{2223}\u{2224}\u{22A5}\u{224D}\u{226A}\u{226B}";

const OPENERS: &str = "([{\u{27E8}\u{230A}\u{2308}\u{27E6}\u{301A}";
const CLOSERS: &str = ")]}\u{27E9}\u{230B}\u{2309}\u{27E7}\u{301B}";
const PUNCTUATION: &str = ",;";

/// Whether the character is a large operator.
fn is_large_op(ch: char) -> bool {
    LARGE_OPS.contains(ch)
}

/// The atom class a bare character carries.
///
/// Deliberately mirrors the conventions of the LaTeX codec: a character that is not in one of the
/// tables is an ordinary atom, so a variable and a digit classify the same way.
pub fn class_of_char(ch: char) -> Class {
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

#[cfg(test)]
mod tests {
    use super::{class_of_char, is_symbol_face};
    use crate::Class;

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
}
