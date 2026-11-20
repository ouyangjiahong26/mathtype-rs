//! Reading equations MathType 7 recorded that draw a math-alphabet face.
//!
//! Each fixture is the `Equation Native` stream of one equation saved by MathType 7: the object
//! header followed by the MTEF data. They are the recorded form this crate has to accept. For a
//! face MathType has no standard typeface slot for, it writes an encoding definition, a font
//! definition and a font style definition after the equation preferences, at the character that
//! first uses the face, and the character points at the style with a negative typeface.

use mt_core::Font;
use mt_mtef::read;

mod common;

/// `\mathfrak{g}`, saved by MathType 7.
const FRAKTUR: &[u8] = include_bytes!("data/euclid-fraktur.bin");
/// `\mathbb{A}`, saved by MathType 7.
const DOUBLE_STRUCK: &[u8] = include_bytes!("data/euclid-doublestruck.bin");
/// `\mathcal{A}`, saved by MathType 7.
const SCRIPT: &[u8] = include_bytes!("data/euclid-script.bin");

#[test]
fn reads_the_fraktur_definition_math_type_writes() {
    assert_recorded_face(FRAKTUR, "EuclidFraktur", "Euclid Fraktur", Font::Fraktur);

    // The same equation holds \mathbb{R}, which MathType saves as the character U+211D.
    let parsed = read(FRAKTUR).expect("the recorded stream reads");
    assert!(
        common::has_font(&parsed.math.body, Font::DoubleStruck),
        "the recorded ℝ comes back in the double-struck face: {:#?}",
        parsed.math.body
    );
}

#[test]
fn reads_the_script_definition_math_type_writes() {
    assert_recorded_face(SCRIPT, "EuclidMath1", "Euclid Math One", Font::Script);
}

#[test]
fn reads_the_double_struck_definition_math_type_writes() {
    assert_recorded_face(
        DOUBLE_STRUCK,
        "EuclidMath2",
        "Euclid Math Two",
        Font::DoubleStruck,
    );
}

/// Check one recorded stream against the face it defines and draws.
fn assert_recorded_face(stream: &[u8], encoding: &str, name: &str, font: Font) {
    let parsed = read(stream).expect("the recorded stream reads");

    assert_eq!(parsed.header.creator, "DSMT7");
    assert_eq!(
        parsed.header.encodings,
        vec![
            "WinAllBasicCodePages".to_owned(),
            "WinAllCodePages".to_owned(),
            encoding.to_owned(),
        ],
        "the face's encoding definition follows the two the fixed block declares"
    );

    let position = parsed
        .header
        .encodings
        .iter()
        .position(|seen| seen == encoding)
        .expect("the stream defines the face's encoding");
    let definition = parsed
        .header
        .fonts
        .iter()
        .find(|font| font.name.eq_ignore_ascii_case(name))
        .expect("the stream defines the face");
    assert_eq!(
        definition.encoding,
        5 + position,
        "the font definition names the encoding at its position in the stream"
    );

    assert!(
        common::has_font(&parsed.math.body, font),
        "the character MathType wrote in {name} comes back as {font:?}: {:#?}",
        parsed.math.body
    );
}
