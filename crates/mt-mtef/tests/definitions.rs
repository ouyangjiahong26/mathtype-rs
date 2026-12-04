//! The encoding and font definitions a stream opens with.
//!
//! MathType numbers encoding definitions in the order they appear, starting after the ones its
//! fixed block declares, and a font definition names the encoding index it is written in. The
//! writer must reproduce that numbering, because a reader resolves a face through the encoding
//! the definition names.

use mt_core::{Class, Font, Math, Node};
use mt_mtef::read;

// The writer carries a loss report; these fixtures assert the bytes alone.
fn write(math: &Math) -> Vec<u8> {
    mt_mtef::write(math).into_value()
}

/// An equation drawing one character in each face that needs an explicit definition.
fn math_alphabet_equation() -> Math {
    Math::new(Node::row([
        Node::char_with('A', Class::Ord, Font::Script),
        Node::char_with('A', Class::Ord, Font::DoubleStruck),
        Node::char_with('g', Class::Ord, Font::Fraktur),
    ]))
}

#[test]
fn extra_faces_name_encodings_after_the_fixed_block() {
    let parsed = read(&write(&math_alphabet_equation())).expect("the stream reads");

    assert_eq!(
        parsed.header.encodings,
        vec![
            "WinAllBasicCodePages".to_owned(),
            "WinAllCodePages".to_owned(),
            "EuclidMath1".to_owned(),
            "EuclidMath2".to_owned(),
            "EuclidFraktur".to_owned(),
        ],
        "the two encodings of the fixed block come first, then one per extra face"
    );

    let faces: Vec<(usize, &str)> = parsed
        .header
        .fonts
        .iter()
        .map(|font| (font.encoding, font.name.as_str()))
        .collect();
    // ENC_FIRST_DEFINED is 5, so the two fixed encodings occupy 5 and 6.
    assert!(
        faces.contains(&(7, "Euclid Math One")),
        "the script face is written in the first extra encoding: {faces:?}"
    );
    assert!(
        faces.contains(&(8, "Euclid Math Two")),
        "the double-struck face is written in the second extra encoding: {faces:?}"
    );
    assert!(
        faces.contains(&(9, "Euclid Fraktur")),
        "the fraktur face is written in the third extra encoding: {faces:?}"
    );
}

#[test]
fn the_symbol_coded_faces_name_the_legacy_encodings() {
    // Euclid Symbol draws at the code positions of the Symbol encoding and Euclid Extra at those
    // of MT Extra, so their definitions name the encodings the fixed block gives those two faces.
    // A Unicode encoding would send MathType to a cmap the faces do not carry.
    for (font, name, encoding) in [
        (Font::EuclidSymbol, "Euclid Symbol", 3),
        (Font::EuclidSymbolBoldItalic, "Euclid Symbol", 3),
        (Font::EuclidExtra, "Euclid Extra", 4),
        (Font::EuclidExtraBold, "Euclid Extra", 4),
    ] {
        let math = Math::new(Node::char_with('\u{03B1}', Class::Ord, font));
        let parsed = read(&write(&math)).expect("the stream reads");
        let definition = parsed
            .header
            .fonts
            .iter()
            .find(|definition| definition.name == name)
            .unwrap_or_else(|| panic!("{font:?} defines no {name} face"));
        assert_eq!(
            definition.encoding, encoding,
            "{font:?} took another encoding"
        );
        assert_eq!(
            parsed.header.encodings,
            vec![
                "WinAllBasicCodePages".to_owned(),
                "WinAllCodePages".to_owned(),
            ],
            "{font:?} declared an encoding definition of its own"
        );
    }
}

#[test]
fn bmp_double_struck_letters_are_written_as_characters() {
    // MathType saves \mathbb{R} as the character U+211D, not in Euclid Math Two.
    let math = Math::new(Node::char_with('R', Class::Ord, Font::DoubleStruck));
    let parsed = read(&write(&math)).expect("the stream reads");

    assert_eq!(
        parsed.header.encodings,
        vec![
            "WinAllBasicCodePages".to_owned(),
            "WinAllCodePages".to_owned(),
        ],
        "a letter Unicode spells in the BMP needs no Euclid Math Two definition"
    );
    assert!(
        parsed
            .header
            .fonts
            .iter()
            .all(|font| font.name != "Euclid Math Two"),
        "no Euclid face is defined for it"
    );
    assert_eq!(
        double_struck_letters(&parsed.math.body),
        vec!['R'],
        "the letter comes back in the double-struck face: {:#?}",
        parsed.math.body
    );
}

#[test]
fn letters_without_a_bmp_character_use_the_euclid_face() {
    // \mathbb{A} has no BMP character, so MathType writes it in Euclid Math Two.
    let math = Math::new(Node::char_with('A', Class::Ord, Font::DoubleStruck));
    let parsed = read(&write(&math)).expect("the stream reads");

    assert!(
        parsed
            .header
            .encodings
            .iter()
            .any(|encoding| encoding == "EuclidMath2"),
        "the face's encoding is defined: {:?}",
        parsed.header.encodings
    );
    assert!(
        parsed
            .header
            .fonts
            .iter()
            .any(|font| font.name == "Euclid Math Two"),
        "the face is defined: {:?}",
        parsed.header.fonts
    );
}

/// The letters a tree draws in the double-struck face.
fn double_struck_letters(node: &Node) -> Vec<char> {
    match node {
        Node::Row(items) => items.iter().flat_map(double_struck_letters).collect(),
        Node::Char(character) if character.font == Font::DoubleStruck => vec![character.ch],
        _ => Vec::new(),
    }
}

#[test]
fn the_euclid_faces_math_type_defines_for_itself_round_trip() {
    // Euclid, Euclid Symbol and Euclid Extra appear only as explicit font definitions in a stream
    // MathType recorded, each in its four or two styles. Reading one back must give the same face.
    for font in [
        Font::Euclid,
        Font::EuclidItalic,
        Font::EuclidBold,
        Font::EuclidBoldItalic,
        Font::EuclidSymbol,
        Font::EuclidSymbolItalic,
        Font::EuclidSymbolBold,
        Font::EuclidSymbolBoldItalic,
        Font::EuclidExtra,
        Font::EuclidExtraBold,
    ] {
        let math = Math::new(Node::char_with('R', Class::Ord, font));
        let stream = write(&math);
        let parsed = read(&stream).expect("the stream reads");
        assert_eq!(
            faces(&parsed.math.body),
            vec![font],
            "{font:?} came back as another face"
        );
        assert_eq!(
            write(&parsed.math),
            stream,
            "{font:?} does not write the stream it was read from"
        );
    }
}

#[test]
fn the_fences_face_is_written_in_typeface_22() {
    // MathType writes the characters decorating a template with typeface 22, which names Fences.
    let math = Math::new(Node::char_with('[', Class::Open, Font::Fences));
    let stream = write(&math);
    let parsed = read(&stream).expect("the stream reads");
    assert_eq!(faces(&parsed.math.body), vec![Font::Fences]);
    assert_eq!(
        write(&parsed.math),
        stream,
        "the typeface does not survive a round trip"
    );
}

#[test]
fn the_letter_faces_keep_their_face_through_their_own_definitions() {
    // A character the face's private-use alphabet does not cover takes its face from the font
    // definition name alone, and a bold letter face takes its weight from the definition's bits.
    for (font, ch) in [
        (Font::BoldScript, 'A'),
        (Font::Script, '+'),
        (Font::DoubleStruck, '+'),
        (Font::BoldFraktur, 'A'),
        (Font::Fraktur, '+'),
    ] {
        let math = Math::new(Node::char_with(ch, Class::Ord, font));
        let stream = write(&math);
        let parsed = read(&stream).expect("the stream reads");
        assert_eq!(
            faces(&parsed.math.body),
            vec![font],
            "{font:?} came back as another face"
        );
    }
}

#[test]
fn a_symbol_the_symbol_face_draws_keeps_that_face_whatever_the_tree_names() {
    // MathType writes a character the Symbol face draws in that face, whatever font the tree
    // gives it, and the reader spells it in the upright face again. A face an equation stream
    // defines for itself therefore survives only for the characters that rule leaves alone.
    for font in [
        Font::EuclidSymbol,
        Font::EuclidSymbolBold,
        Font::EuclidExtra,
        Font::EuclidExtraBold,
    ] {
        let math = Math::new(Node::char_with('\u{00B1}', Class::Bin, font));
        let parsed = read(&write(&math)).expect("the stream reads");
        assert_eq!(
            faces(&parsed.math.body),
            vec![Font::Upright],
            "{font:?} kept a face the Symbol rule overrides"
        );
    }
}

/// The face of every character in a tree.
fn faces(node: &Node) -> Vec<Font> {
    match node {
        Node::Row(items) => items.iter().flat_map(faces).collect(),
        Node::Char(character) => vec![character.font],
        _ => Vec::new(),
    }
}
