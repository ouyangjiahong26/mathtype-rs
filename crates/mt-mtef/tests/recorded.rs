//! Reading equations MathType recorded.
//!
//! Each fixture is the `Equation Native` stream of one equation saved by MathType: the object
//! header followed by the MTEF data. They are the recorded form this crate has to accept. The
//! math-alphabet fixtures are saved by MathType 7: for a face MathType has no standard typeface
//! slot for, it writes an encoding definition, a font definition and a font style definition
//! after the equation preferences, at the character that first uses the face, and the character
//! points at the style with a negative typeface. The horizontal fence fixture is saved by
//! MathType 6 and records its brace and bracket templates.

use mt_core::{AccentKind, Font, MatrixKind, Node};
use mt_mtef::{parse_bare, read};

// The writers carry a loss report; these fixtures assert the bytes alone.
fn write(math: &mt_core::Math) -> Vec<u8> {
    mt_mtef::write(math).into_value()
}

fn write_bare(math: &mt_core::Math) -> Vec<u8> {
    mt_mtef::write_bare(math).into_value()
}

mod common;

/// `\mathfrak{g}`, saved by MathType 7.
const FRAKTUR: &[u8] = include_bytes!("data/euclid-fraktur.bin");
/// `\mathbb{A}`, saved by MathType 7.
const DOUBLE_STRUCK: &[u8] = include_bytes!("data/euclid-doublestruck.bin");
/// `\mathcal{A}`, saved by MathType 7.
const SCRIPT: &[u8] = include_bytes!("data/euclid-script.bin");
/// An equation holding a pile and nested tables, saved by MathType 7.
const MATRIX_PILE: &[u8] = include_bytes!("data/matrix-pile.bin");
/// Horizontal brace and bracket templates saved by MathType 6.
///
/// The `Equation Native` stream of `mathtype5/fences.bin` in the `mathtype` gem; see
/// `data/NOTICE`.
const HORIZONTAL_FENCES: &[u8] = include_bytes!("data/horizontal-fences.bin");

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
fn writes_the_vertical_alignment_math_type_records() {
    let parsed = read(MATRIX_PILE).expect("the recorded stream reads");
    assert_eq!(parsed.header.creator, "DSMT7");

    // The recorded stream holds MathType's own `04 00 01 01` and
    // `05 00 01 01 01 02 01` records. The matrix side of the writer is covered by the fidelity
    // tests; this test pins the recorded pile and the one-column canonical form.
    for record in [
        &[0x04, 0x00, 0x01, 0x01][..],
        &[0x05, 0x00, 0x01, 0x01, 0x01, 0x02, 0x01][..],
    ] {
        assert!(
            MATRIX_PILE
                .windows(record.len())
                .any(|window| window == record),
            "the recorded stream holds MathType's {record:02x?}"
        );
    }
    let written = write_bare(&parsed.math);
    let pile = [0x04, 0x00, 0x01, 0x01];
    assert!(
        written.windows(pile.len()).any(|window| window == pile),
        "the written pile keeps MathType's vertical field: {written:02x?}"
    );
    let read_back = parse_bare(&written).expect("the written stream reads");
    assert_eq!(
        count_piles(&read_back.body),
        count_piles(&parsed.math.body) + 1,
        "the one-column table writes as another pile: {:#?}",
        read_back.body
    );
}

/// The bytes of one labelled horizontal template, as MathType records it.
///
/// The main slot holds `main` at the outer size, the small slot holds `label` at the script
/// size, the full size returns before the decoration glyph, and the glyph is in the fences face.
fn horizontal_template(
    selector: u8,
    variation: u8,
    main: u8,
    label: u8,
    glyph: [u8; 2],
) -> Vec<u8> {
    vec![
        0x03, 0x00, selector, variation, 0x00, // template, its variation and options
        0x01, 0x00, 0x02, 0x00, 0x83, main, 0x00, 0x00, // main slot line
        0x0B, 0x01, 0x00, 0x02, 0x00, 0x83, label, 0x00, 0x00, // script-size label line
        0x0A, 0x02, 0x00, 0x96, glyph[0], glyph[1], 0x00, // full size, then the glyph
    ]
}

#[test]
fn reads_the_horizontal_fence_templates_math_type_records() {
    // MathType records the bracket glyphs as the Fences face's private MTCodes U+EC0D and
    // U+EC0C, and writes them back the same way.
    for records in [
        horizontal_template(0x18, 0x01, b'a', b'b', [0x37, 0xFE]),
        horizontal_template(0x18, 0x00, b'b', b'c', [0x38, 0xFE]),
        horizontal_template(0x19, 0x01, b'a', b'b', [0x0D, 0xEC]),
        horizontal_template(0x19, 0x00, b'a', b'b', [0x0C, 0xEC]),
    ] {
        assert!(
            HORIZONTAL_FENCES
                .windows(records.len())
                .any(|window| window == records),
            "the recorded stream holds {records:02x?}"
        );
    }

    let parsed = read(HORIZONTAL_FENCES).expect("the recorded stream reads");
    let mut kinds = Vec::new();
    collect_accents(&parsed.math.body, &mut kinds);
    for kind in [
        AccentKind::OverBrace,
        AccentKind::UnderBrace,
        AccentKind::OverBracket,
        AccentKind::UnderBracket,
    ] {
        assert!(
            kinds.contains(&kind),
            "{kind:?} is read from the recording: {kinds:?}"
        );
    }

    let written = write_bare(&parsed.math);
    for glyph in [
        [0x02, 0x00, 0x96, 0x37, 0xFE],
        [0x02, 0x00, 0x96, 0x38, 0xFE],
        [0x02, 0x00, 0x96, 0x0D, 0xEC],
        [0x02, 0x00, 0x96, 0x0C, 0xEC],
    ] {
        assert!(
            written.windows(glyph.len()).any(|window| window == glyph),
            "the read recording writes MathType's glyph {glyph:02x?}: {written:02x?}"
        );
    }
    let read_back = parse_bare(&written).expect("the written stream reads");
    let mut read_kinds = Vec::new();
    collect_accents(&read_back.body, &mut read_kinds);
    for kind in [
        AccentKind::OverBrace,
        AccentKind::UnderBrace,
        AccentKind::OverBracket,
        AccentKind::UnderBracket,
    ] {
        assert!(
            read_kinds.contains(&kind),
            "{kind:?} survives a read and a write: {read_kinds:?}"
        );
    }
    let rewritten = write_bare(&read_back);
    for records in [
        &[0x03, 0x00, 0x18, 0x01][..],
        &[0x03, 0x00, 0x18, 0x00][..],
        &[0x03, 0x00, 0x19, 0x01][..],
        &[0x03, 0x00, 0x19, 0x00][..],
        &[0x02, 0x00, 0x96, 0x37, 0xFE][..],
        &[0x02, 0x00, 0x96, 0x38, 0xFE][..],
        &[0x02, 0x00, 0x96, 0x0D, 0xEC][..],
        &[0x02, 0x00, 0x96, 0x0C, 0xEC][..],
    ] {
        assert!(
            rewritten
                .windows(records.len())
                .any(|window| window == records),
            "the read-back keeps MathType's {records:02x?}: {rewritten:02x?}"
        );
    }
}

/// Every accent kind in the tree, including nested tables and fences.
fn collect_accents(node: &Node, kinds: &mut Vec<AccentKind>) {
    if let Node::Accent(accent) = node {
        kinds.push(accent.kind);
    }
    for index in 0..node.slot_count() {
        if let Some(slot) = node.slot(index) {
            collect_accents(slot, kinds);
        }
    }
}

/// Number of piles in the tree, including nested tables.
fn count_piles(node: &Node) -> usize {
    let mut count =
        usize::from(matches!(node, Node::Matrix(matrix) if matrix.kind == MatrixKind::Pile));
    for index in 0..node.slot_count() {
        if let Some(slot) = node.slot(index) {
            count += count_piles(slot);
        }
    }
    count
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

/// `D_k=\|c_k-c_0\|`, whose norm MathType saved as its double-bar fence template.
const DOUBLE_BAR: &[u8] = include_bytes!("data/double-bar.bin");

#[test]
fn reads_the_double_bar_fence_math_type_saves() {
    let parsed = read(DOUBLE_BAR).expect("the recorded stream reads");

    assert!(
        common::has_double_bar_fence(&parsed.math.body),
        "the norm comes back as a double-bar fence: {:#?}",
        parsed.math.body
    );
    assert!(
        !common::has_private_use(&parsed.math.body),
        "the fence's private glyphs do not reach the tree: {:#?}",
        parsed.math.body
    );

    // Writing the tree again keeps MathType's template and both glyph records.
    let written = write(&parsed.math);
    for record in [
        &[0x03, 0x00, 0x05, 0x03, 0x00][..],
        &[0x02, 0x00, 0x96, 0x09, 0xEC][..],
        &[0x02, 0x00, 0x96, 0x0A, 0xEC][..],
    ] {
        assert!(
            written.windows(record.len()).any(|window| window == record),
            "the written fence keeps MathType's {record:02x?}: {written:02x?}"
        );
    }
}
