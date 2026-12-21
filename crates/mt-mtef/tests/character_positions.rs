//! Byte-level form of the character records that carry a code position in their face.
//!
//! MathType draws the Symbol and MT Extra faces by code position, so a character record names
//! the position with the 8-bit option byte. The recorded streams MathType 7 saved show the
//! form: `ℝ` in the extra face is `02 04 8b 1d 21 a1` and a minus in the symbol face is
//! `02 04 86 12 22 2d`.

use mt_core::{Char, Class, Font, Math, Node, TextRun};
use mt_mtef::{parse_bare, read};

// The writer carries a loss report; these fixtures assert the bytes alone.
fn write_bare(math: &Math) -> Vec<u8> {
    mt_mtef::write_bare(math).into_value()
}

/// `\mathfrak{g}+\mathbb{R}`, saved by MathType 7.
const FRAKTUR: &[u8] = include_bytes!("data/euclid-fraktur.bin");

fn single(ch: char, class: Class, font: Font) -> Node {
    Node::row([Node::Char(Char::new(ch, class, font))])
}

fn record(ch: char, class: Class, font: Font) -> Vec<u8> {
    write_bare(&Math::new(Node::Char(Char::new(ch, class, font))))
}

fn holds(bytes: &[u8], record: &[u8]) -> bool {
    bytes.windows(record.len()).any(|window| window == record)
}

fn holds_text(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[test]
fn ell_is_written_in_the_extra_face_at_its_math_type_position() {
    let bytes = record('\u{2113}', Class::Ord, Font::Upright);
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x8b, 0x13, 0x21, 0x6c]),
        "the script small l takes the extra face at position 0x6C: {bytes:02x?}"
    );
}

#[test]
fn a_character_only_the_extra_encoding_places_reads_back_in_the_extra_face() {
    let bytes = record('\u{2113}', Class::Ord, Font::Upright);
    let parsed = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(
        parsed.body,
        single('\u{2113}', Class::Ord, Font::Extra),
        "the record names the extra face, so the face survives the read"
    );

    let math = Math::new(single('\u{2113}', Class::Ord, Font::Extra));
    let written = write_bare(&math);
    assert_eq!(
        parse_bare(&written).expect("the written stream reads").body,
        math.body,
        "the extra face round trips"
    );
}

#[test]
fn a_minus_is_written_in_the_symbol_face_at_its_adobe_position() {
    let bytes = record('\u{2212}', Class::Bin, Font::Upright);
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x86, 0x12, 0x22, 0x2d]),
        "the minus takes the symbol face at position 0x2D: {bytes:02x?}"
    );
    let parsed = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(
        parsed.body,
        single('\u{2212}', Class::Bin, Font::Upright),
        "the symbol face keeps reading back as the upright face"
    );
}

#[test]
fn the_mid_relation_takes_the_symbol_bar_position() {
    // The Symbol face has no glyph of its own for U+2223. Its `bar` at position 0x7C draws the
    // same vertical line, and MathType finds a face glyph only by the position the record names.
    let record_bytes = record('\u{2223}', Class::Rel, Font::Upright);
    assert!(
        holds(&record_bytes, &[0x02, 0x04, 0x86, 0x23, 0x22, 0x7c]),
        "the relation takes the Symbol face at position 0x7C: {record_bytes:02x?}"
    );
    let parsed = parse_bare(&record_bytes).expect("the written stream reads");
    assert_eq!(
        parsed.body,
        single('\u{2223}', Class::Rel, Font::Upright),
        "the relation keeps its character and reads back in the text face"
    );
    assert_eq!(
        write_bare(&Math::new(parsed.body)),
        record_bytes,
        "the relation is written back unchanged"
    );

    let source = mt_tex::parse("a\\mid b").expect("the source parses");
    let written = write_bare(&source);
    assert!(
        holds(&written, &[0x02, 0x04, 0x86, 0x23, 0x22, 0x7c]),
        "the LaTeX relation is written with its position: {written:02x?}"
    );
}

#[test]
fn a_symbol_in_a_greek_style_reads_back_in_the_text_face() {
    // MathType's Greek styles point at the Symbol font. A symbol recorded there is still a
    // symbol the tree spells in the text face, so it must not come back as Font::Symbol.
    let mut bytes = record('\u{2211}', Class::Op, Font::Upright);
    let record = bytes
        .windows(6)
        .position(|window| window == [0x02, 0x04, 0x86, 0x11, 0x22, 0xe5])
        .expect("the large operator is written in the Symbol face");
    bytes[record + 2] = 0x84;
    let parsed = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(
        parsed.body,
        single('\u{2211}', Class::Op, Font::Upright),
        "the Greek style is a way of spelling the symbol, not a face of its own"
    );
}

#[test]
fn the_universal_quantifier_is_written_in_the_symbol_face() {
    // The text face has no glyph for ∀, so an ordinary character that the Symbol encoding
    // places goes to the Symbol face at its position rather than to the text face.
    let bytes = record('\u{2200}', Class::Ord, Font::Upright);
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x86, 0x00, 0x22, 0x22]),
        "the universal quantifier takes the Symbol face at position 0x22: {bytes:02x?}"
    );
    let parsed = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(
        parsed.body,
        single('\u{2200}', Class::Ord, Font::Upright),
        "the quantifier keeps its ordinary class and reads back in the text face"
    );
}

#[test]
fn the_existential_quantifier_is_written_in_the_symbol_face() {
    // The text face has no glyph for ∃, so an ordinary character that the Symbol encoding
    // places goes to the Symbol face at its position rather than to the text face.
    let bytes = record('\u{2203}', Class::Ord, Font::Upright);
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x86, 0x03, 0x22, 0x24]),
        "the existential quantifier takes the Symbol face at position 0x24: {bytes:02x?}"
    );
    let parsed = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(
        parsed.body,
        single('\u{2203}', Class::Ord, Font::Upright),
        "the quantifier keeps its ordinary class and reads back in the text face"
    );
}

#[test]
fn a_formula_with_the_existential_quantifier_writes_the_symbol_face_record() {
    let math = mt_tex::parse("\\exists x").expect("the formula parses");
    let bytes = write_bare(&math);
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x86, 0x03, 0x22, 0x24]),
        "the quantifier parsed from LaTeX takes the Symbol face: {bytes:02x?}"
    );
    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(
        read_back.body, math.body,
        "the formula reads back with the same characters"
    );
}

#[test]
fn a_symbol_face_ascii_letter_writes_its_code_position() {
    let bytes = record('x', Class::Ord, Font::Symbol);
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x86, 0x78, 0x00, 0x78]),
        "the letter sits at its own code position: {bytes:02x?}"
    );
    let parsed = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(
        parsed.body,
        single('x', Class::Ord, Font::Symbol),
        "the symbol face round trips"
    );
}

#[test]
fn a_double_struck_capital_keeps_the_position_math_type_saved() {
    let math = Math::new(single('R', Class::Ord, Font::DoubleStruck));
    let written = write_bare(&math);
    assert!(
        holds(&written, &[0x02, 0x04, 0x8b, 0x1d, 0x21, 0xa1]),
        "the double-struck capital is the character MathType saves at 0xA1: {written:02x?}"
    );
    assert_eq!(
        parse_bare(&written).expect("the written stream reads").body,
        math.body,
        "the double-struck capital round trips"
    );
}

#[test]
fn a_letterlike_symbol_the_extra_face_lacks_takes_the_letter_face() {
    // The extra face places Rbb, Zbb, Cbb, Qbb and Nbb only, so ℍ and ℬ have no position there.
    // They are written in the explicit letter faces, with the private-use code carrying the letter.
    let double_struck = record('H', Class::Ord, Font::DoubleStruck);
    assert!(
        holds(&double_struck, &[0x02, 0x04, 0x7f, 0x87, 0xf0, 0x48]),
        "the double-struck H takes the explicit letter face: {double_struck:02x?}"
    );
    assert!(
        holds_text(&double_struck, "Euclid Math Two"),
        "the stream declares the face the record points at"
    );
    assert_eq!(
        parse_bare(&double_struck)
            .expect("the written stream reads")
            .body,
        single('H', Class::Ord, Font::DoubleStruck),
        "the explicit letter face round trips"
    );

    let script = record('B', Class::Ord, Font::Script);
    assert!(
        holds(&script, &[0x02, 0x04, 0x7f, 0x01, 0xf1, 0x42]),
        "the script B takes the explicit letter face: {script:02x?}"
    );
    assert_eq!(
        parse_bare(&script).expect("the written stream reads").body,
        single('B', Class::Ord, Font::Script),
        "the script letter round trips"
    );
}

#[test]
fn each_letter_face_a_letterlike_symbol_falls_back_to_is_declared() {
    // Two explicit letter faces in one formula: the negative typeface indexes the declarations
    // in the order the characters appear, so a missing declaration would point at the wrong face.
    let math = Math::new(Node::row([
        Node::Char(Char::new('A', Class::Ord, Font::Script)),
        Node::Char(Char::new('C', Class::Ord, Font::Fraktur)),
    ]));
    let bytes = write_bare(&math);
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x7f, 0x00, 0xf1, 0x41]),
        "the script A takes the first declared face: {bytes:02x?}"
    );
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x7e, 0x02, 0xf0, 0x43]),
        "the fraktur C takes the second declared face: {bytes:02x?}"
    );
    assert!(holds_text(&bytes, "Euclid Math One"));
    assert!(holds_text(&bytes, "Euclid Fraktur"));
    assert_eq!(
        parse_bare(&bytes).expect("the written stream reads").body,
        math.body,
        "both letter faces round trip"
    );
}

#[test]
fn a_symbol_both_encodings_place_is_written_in_the_symbol_face() {
    // The intersection sign has a position in both encodings. A stream MathType saved in the
    // extra face reads back there and is normalized to the Symbol face on the next write.
    let mut extra = write_bare(&Math::new(single('\u{2229}', Class::Bin, Font::Upright)));
    let record = extra
        .windows(6)
        .position(|window| window == [0x02, 0x04, 0x86, 0x29, 0x22, 0xc7])
        .expect("the intersection sign starts in the Symbol face");
    extra[record + 2] = 0x8b;
    extra[record + 5] = 0x49;
    let parsed = parse_bare(&extra).expect("the recorded stream reads");
    assert_eq!(
        parsed.body,
        single('\u{2229}', Class::Bin, Font::Extra),
        "the extra face the stream names survives the read"
    );

    let symbol = write_bare(&Math::new(parsed.body));
    assert!(
        holds(&symbol, &[0x02, 0x04, 0x86, 0x29, 0x22, 0xc7]),
        "the rewrite takes the Symbol face at 0xC7: {symbol:02x?}"
    );
}

#[test]
fn a_recorded_double_struck_capital_is_written_back_unchanged() {
    let parsed = read(FRAKTUR).expect("the recorded stream reads");
    let written = write_bare(&parsed.math);
    assert!(
        holds(&written, &[0x02, 0x04, 0x8b, 0x1d, 0x21, 0xa1]),
        "the re-saved stream keeps MathType's ℝ record: {written:02x?}"
    );
}

#[test]
fn a_character_neither_encoding_places_keeps_the_plain_symbol_record() {
    let bytes = record('\u{2225}', Class::Rel, Font::Upright);
    assert!(
        holds(&bytes, &[0x02, 0x00, 0x86, 0x25, 0x22]),
        "a parallel sign has no position in either encoding: {bytes:02x?}"
    );
}

#[test]
fn succeeds_or_equal_takes_the_euclid_math_two_position() {
    // MathType's Symbol and MT Extra encodings do not place U+227D. Its Euclid Math Two face
    // carries the relation at the position of its own encoding, and MathType writes the face as
    // an explicit font definition, which the negative typeface points at.
    let bytes = record('\u{227D}', Class::Rel, Font::Upright);
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x7f, 0x7d, 0x22, 0xb1]),
        "the relation takes Euclid Math Two at position 0xB1: {bytes:02x?}"
    );
    assert!(holds_text(&bytes, "EuclidMath2"));
    assert!(holds_text(&bytes, "Euclid Math Two"));
    assert_eq!(
        parse_bare(&bytes).expect("the written stream reads").body,
        single('\u{227D}', Class::Rel, Font::Upright),
        "the relation reads back as a text-face relation"
    );
}

#[test]
fn proper_inclusion_relations_take_their_euclid_math_two_positions() {
    // MathType's Symbol and MT Extra encodings do not place the proper inclusion signs. Its
    // Euclid Math Two face carries them at the positions of its own encoding, and a record
    // without the position byte draws a blank glyph in MathType.
    for (ch, record_bytes) in [
        ('\u{228A}', [0x02, 0x04, 0x7f, 0x8a, 0x22, 0xd6]),
        ('\u{228B}', [0x02, 0x04, 0x7f, 0x8b, 0x22, 0xd7]),
        ('\u{2ACB}', [0x02, 0x04, 0x7f, 0xcb, 0x2a, 0xdc]),
        ('\u{2ACC}', [0x02, 0x04, 0x7f, 0xcc, 0x2a, 0xdd]),
    ] {
        let bytes = record(ch, Class::Rel, Font::Upright);
        assert!(
            holds(&bytes, &record_bytes),
            "{ch:?} takes Euclid Math Two at its own position: {bytes:02x?}"
        );
        assert!(
            holds_text(&bytes, "Euclid Math Two"),
            "{ch:?} declares the face the record points at"
        );
        let parsed = parse_bare(&bytes).expect("the written stream reads");
        assert_eq!(
            parsed.body,
            single(ch, Class::Rel, Font::Upright),
            "{ch:?} reads back as a text-face relation"
        );
        assert_eq!(
            write_bare(&Math::new(parsed.body)),
            bytes,
            "{ch:?} is written back unchanged"
        );
    }
}

#[test]
fn colon_equals_is_written_as_the_colon_and_equal_glyphs() {
    // MathType has no glyph for U+2254 in any of its faces. The character spells a colon and an
    // equals sign, which is how mathtools builds `\coloneqq`, so the stream carries both glyphs.
    let bytes = record('\u{2254}', Class::Rel, Font::Upright);
    assert!(
        holds(
            &bytes,
            &[0x02, 0x00, 0x81, 0x3a, 0x00, 0x02, 0x00, 0x81, 0x3d, 0x00]
        ),
        "the colon and the equals are written next to each other: {bytes:02x?}"
    );
    assert_eq!(
        parse_bare(&bytes).expect("the written stream reads").body,
        Node::row([
            Node::Char(Char::new(':', Class::Rel, Font::Upright)),
            Node::Char(Char::new('=', Class::Rel, Font::Upright)),
        ]),
        "the two glyphs read back as the two characters"
    );
}

#[test]
fn colon_equals_in_a_text_run_takes_the_two_glyphs_too() {
    let math = Math::new(Node::Text(Box::new(TextRun {
        text: "\u{2254}".to_owned(),
        font: Font::Upright,
    })));
    let bytes = write_bare(&math);
    assert!(
        holds(
            &bytes,
            &[0x02, 0x00, 0x81, 0x3a, 0x00, 0x02, 0x00, 0x81, 0x3d, 0x00]
        ),
        "the text run carries the colon and the equals too: {bytes:02x?}"
    );
}

#[test]
fn colon_equals_in_a_face_without_a_standard_typeface_declares_it() {
    // The colon and the equals are written in the character's face. A face with no standard
    // typeface needs its definition collected before the split records point at it.
    let bytes = record('\u{2254}', Class::Rel, Font::SansSerif);
    assert!(
        holds_text(&bytes, "Arial"),
        "the stream declares the face the two glyphs use: {bytes:02x?}"
    );
    assert_eq!(
        parse_bare(&bytes).expect("the written stream reads").body,
        Node::row([
            Node::Char(Char::new(':', Class::Rel, Font::SansSerif)),
            Node::Char(Char::new('=', Class::Rel, Font::SansSerif)),
        ]),
        "the two glyphs read back in the declared face"
    );
}

#[test]
fn colon_equals_in_a_sans_serif_text_run_declares_the_face() {
    let math = Math::new(Node::Text(Box::new(TextRun {
        text: "\u{2254}".to_owned(),
        font: Font::SansSerif,
    })));
    let bytes = write_bare(&math);
    assert!(
        holds_text(&bytes, "Arial"),
        "the text run declares the face its two glyphs use: {bytes:02x?}"
    );
}

#[test]
fn succeeds_or_equal_in_a_text_run_takes_the_euclid_face() {
    let math = Math::new(Node::Text(Box::new(TextRun {
        text: "\u{227D}".to_owned(),
        font: Font::Upright,
    })));
    let bytes = write_bare(&math);
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x7f, 0x7d, 0x22, 0xb1]),
        "the text run takes Euclid Math Two at 0xB1: {bytes:02x?}"
    );
    assert!(holds_text(&bytes, "EuclidMath2"));
}

#[test]
fn an_embellished_colon_equals_writes_the_colon_with_its_embellishment() {
    use mt_core::{Accent, AccentKind};
    let math = Math::new(Node::Accent(Box::new(Accent {
        kind: AccentKind::Hat,
        base: Node::Char(Char::new('\u{2254}', Class::Rel, Font::Upright)),
        under: false,
    })));
    let bytes = write_bare(&math);
    assert!(
        holds(&bytes, &[0x02, 0x01, 0x81, 0x3a, 0x00]),
        "the colon carries the embellishment: {bytes:02x?}"
    );
    assert!(
        holds(&bytes, &[0x02, 0x00, 0x81, 0x3d, 0x00]),
        "the equals follows plainly: {bytes:02x?}"
    );
    assert!(
        !holds(&bytes, &[0x02, 0x01, 0x86, 0x54, 0x22]),
        "no single colon-equals record is written: {bytes:02x?}"
    );
}

#[test]
fn a_mark_outside_the_symbol_faces_stays_in_the_text_face() {
    // These marks sit at MT Extra positions but take no symbol face in the tree, so the writer
    // leaves them in the text face without a position. The preview follows the same rule.
    for ch in ['\u{22EE}', '\u{2195}'] {
        let bytes = record(ch, Class::Ord, Font::Upright);
        let low = (ch as u32 & 0xFF) as u8;
        let high = (ch as u32 >> 8) as u8;
        assert!(
            holds(&bytes, &[0x02, 0x00, 0x81, low, high]),
            "{ch:?} stays in the text face: {bytes:02x?}"
        );
    }
}

#[test]
fn the_union_intersection_delta_equal_and_midline_ellipsis_take_their_extra_positions() {
    for (ch, class, position) in [
        ('\u{22C3}', Class::Op, 0x55_u8),
        ('\u{22C2}', Class::Op, 0x49),
        ('\u{225C}', Class::Rel, 0x40),
        ('\u{22EF}', Class::Ord, 0x4C),
    ] {
        let bytes = record(ch, class, Font::Upright);
        let code = u32::from(ch);
        let low = (code & 0xFF) as u8;
        let high = (code >> 8) as u8;
        assert!(
            holds(&bytes, &[0x02, 0x04, 0x8b, low, high, position]),
            "{ch:?} takes the extra face at {position:#04x}: {bytes:02x?}"
        );
        let parsed = parse_bare(&bytes).expect("the written stream reads");
        assert_eq!(
            parsed.body,
            single(ch, class, Font::Extra),
            "{ch:?} keeps the extra face it was written in"
        );
        assert_eq!(
            write_bare(&Math::new(parsed.body)),
            bytes,
            "{ch:?} is written back unchanged"
        );
    }
}

#[test]
fn the_script_letters_of_a_subscript_are_positioned() {
    let math = mt_tex::parse("\\tau_\\ell").expect("the source parses");
    let bytes = write_bare(&math);
    assert!(
        holds(&bytes, &[0x02, 0x04, 0x8b, 0x13, 0x21, 0x6c]),
        "the subscript writes the script small l in the extra face: {bytes:02x?}"
    );
}
