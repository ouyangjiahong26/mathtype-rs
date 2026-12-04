//! Explicit horizontal spacing, which MathType writes as a character in the spacing style.
//!
//! The stream carries no width field for a space, so MathType names the width with a private
//! character code in the spacing typeface, as `Translators/Texvc (chars).tdl` defines the
//! virtual spaces: U+EF01 zero width, U+EF02 1/6 em, U+EF03 1/4 em, U+EF04 1/3 em, U+EF05 one
//! em and U+EF06 two. An explicit space is recorded as `02 00 98 <code little endian>`.

use mt_core::{Math, Node, Space};
use mt_mtef::parse_bare;

// The writer carries a loss report; these fixtures assert the bytes alone.
fn write_bare(math: &Math) -> Vec<u8> {
    mt_mtef::write_bare(math).into_value()
}

/// The character record a space in the spacing typeface is written as.
fn record(code: u16) -> Vec<u8> {
    let mut record = vec![0x02, 0x00, 0x98];
    record.extend_from_slice(&code.to_le_bytes());
    record
}

fn holds(bytes: &[u8], record: &[u8]) -> bool {
    bytes.windows(record.len()).any(|window| window == record)
}

/// The stream of `space` between two letters.
fn stream(space: Space) -> Vec<u8> {
    write_bare(&Math::new(Node::row([
        Node::variable('a'),
        Node::Space(space),
        Node::variable('b'),
    ])))
}

/// The spacing reads back as `space`.
fn reads_back(stream: &[u8], space: Space, label: &str) {
    let read = parse_bare(stream).unwrap_or_else(|error| panic!("`{label}`: {error}"));
    assert_eq!(
        read.body,
        Node::row([Node::variable('a'), Node::Space(space), Node::variable('b'),]),
        "`{label}`"
    );
}

#[test]
fn every_width_is_written_with_a_private_space_code() {
    let cases = [
        (Space::ZeroWidth, 0xEF01),
        (Space::Thin, 0xEF02),
        (Space::Medium, 0xEF03),
        (Space::Thick, 0xEF04),
        (Space::Sixteenth, 0xEF04),
        (Space::Quad, 0xEF05),
        (Space::DoubleQuad, 0xEF06),
    ];
    for (space, code) in cases {
        assert!(
            holds(&stream(space), &record(code)),
            "{space:?} should be written as the private code {code:#06X}"
        );
    }
}

#[test]
fn every_positive_width_round_trips_except_the_one_math_type_has_no_code_for() {
    for space in [
        Space::ZeroWidth,
        Space::Thin,
        Space::Medium,
        Space::Thick,
        Space::Quad,
        Space::DoubleQuad,
    ] {
        reads_back(&stream(space), space, "exact");
    }
    // MathType spells 1/3 em once, as its thick space; the tree's 6/18 kind has no code of its
    // own and reads back as that thick space.
    reads_back(&stream(Space::Sixteenth), Space::Thick, "sixteenth");
}

#[test]
fn a_negative_width_and_the_point_space_keep_the_plain_space_record() {
    for space in [
        Space::NegativeThin,
        Space::NegativeMedium,
        Space::NegativeThick,
        Space::OnePoint,
    ] {
        assert!(
            holds(&stream(space), &record(0x0020)),
            "{space:?} keeps the plain space record the format used before"
        );
        reads_back(&stream(space), Space::Thin, "negative");
    }
}

#[test]
fn a_plain_space_record_from_an_earlier_writer_is_a_thin_space() {
    let mut stream = stream(Space::Quad);
    let at = stream
        .windows(record(0xEF05).len())
        .position(|window| window == record(0xEF05))
        .expect("the quad space record");
    stream[at..at + record(0x0020).len()].copy_from_slice(&record(0x0020));
    reads_back(&stream, Space::Thin, "plain space");
}

#[test]
fn the_zero_width_code_is_a_zero_width_space() {
    let mut stream = stream(Space::Quad);
    let at = stream
        .windows(record(0xEF05).len())
        .position(|window| window == record(0xEF05))
        .expect("the quad space record");
    stream[at..at + record(0xEF01).len()].copy_from_slice(&record(0xEF01));
    reads_back(&stream, Space::ZeroWidth, "zero width");
}
