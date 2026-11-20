//! The encoding and font definitions a stream opens with.
//!
//! MathType numbers encoding definitions in the order they appear, starting after the ones its
//! fixed block declares, and a font definition names the encoding index it is written in. The
//! writer must reproduce that numbering, because a reader resolves a face through the encoding
//! the definition names.

use mt_core::{Class, Font, Math, Node};
use mt_mtef::{read, write};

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
