//! Reading streams that are damaged or cut short: every one of them must come back as a value
//! or an error, never as a panic.

use mt_core::{Class, Delim, Fence, FenceAlign, Font, Frac, FracKind, Math, Node, Sqrt};
use mt_mtef::{MtefError, parse_bare, read, read_bare};

// The writer carries a loss report; these fixtures assert the bytes alone.
fn write_bare(math: &Math) -> Vec<u8> {
    mt_mtef::write_bare(math).into_value()
}

/// An equation that uses most of the records the writer emits.
fn rich_equation() -> Math {
    let variable = |name: char| Node::variable(name);
    Math::new(Node::row([
        Node::Frac(Box::new(Frac {
            num: Node::row([variable('a'), Node::symbol('+', Class::Bin), variable('b')]),
            den: Node::Char(mt_core::Char::new('x', Class::Ord, Font::Bold)),
            kind: FracKind::Bar,
            small: false,
        })),
        Node::Sqrt(Box::new(Sqrt::nth(variable('n'), variable('x')))),
        Node::Fence(Box::new(Fence {
            open: Delim::Paren,
            close: Delim::Bracket,
            body: Node::row([variable('y'), Node::symbol('=', Class::Rel)]),
            align: FenceAlign::Axis,
        })),
    ]))
}

#[test]
fn cut_short_streams_do_not_panic() {
    let bytes = write_bare(&rich_equation());
    for length in 0..bytes.len() {
        // A cut-short stream is either still readable or an error, and reading it does not panic.
        let _ = read_bare(&bytes[..length]);
    }
    assert!(parse_bare(&bytes).is_ok());
}

#[test]
fn damaged_streams_do_not_panic() {
    let bytes = write_bare(&rich_equation());
    for index in 0..bytes.len() {
        for mask in [0x01, 0x5A, 0x80, 0xFF] {
            let mut damaged = bytes.clone();
            damaged[index] ^= mask;
            // The reader may read anything at all out of a damaged stream; it may not panic.
            let _ = read_bare(&damaged);
        }
    }
    // A stream that is nothing but noise is rejected rather than read as an equation.
    assert!(matches!(read_bare(&[0x00; 64]), Err(MtefError::Version(0))));
    assert_eq!(read_bare(&[]).unwrap_err(), MtefError::Truncated);
}

/// The header of a bare equation stream: version, platform, producer and the equation options.
fn bare_header() -> Vec<u8> {
    vec![5, 1, 0, 0, 0, 0x00, 0x00]
}

#[test]
fn a_line_reads_the_ruler_that_follows_its_options() {
    // A line with OPT_LP_RULER carries the ruler inline, without a record tag of its own.
    let mut bytes = bare_header();
    bytes.extend_from_slice(&[
        0x01, 0x02, // TAG_LINE, OPT_LP_RULER
        0x01, 0x00, 0x34, 0x12, // one left stop at 0x1234
        0x00, // END of the line
        0x00, // END of the equation
    ]);
    let parsed = read_bare(&bytes).expect("the line with its ruler reads");
    assert!(parsed.math.body == Node::row([]));
    assert_eq!(parsed.report.skipped, 1, "the ruler adds no content");
    assert_eq!(
        parsed.report.losses.len(),
        1,
        "the ruler cannot be written back"
    );
    let loss = &parsed.report.losses[0];
    assert_eq!(loss.field, "ruler");
    assert!(loss.path.starts_with("0x"), "{:?}", loss.path);
    assert!(loss.detail.contains("0x01"), "{:?}", loss.detail);
}

#[test]
fn a_pile_reads_the_ruler_that_follows_its_options() {
    let mut bytes = bare_header();
    bytes.extend_from_slice(&[
        0x04, 0x02, // TAG_PILE, OPT_LP_RULER
        0x02, 0x00, // halign, valign
        0x01, 0x00, 0x34, 0x12, // one left stop at 0x1234
        0x01, 0x00, // TAG_LINE, no options
        0x00, // END of the line
        0x00, // END of the pile
        0x00, // END of the equation
    ]);
    let parsed = read_bare(&bytes).expect("the pile with its ruler reads");
    assert!(matches!(
        &parsed.math.body,
        Node::Row(row) if matches!(row.as_slice(), [Node::Matrix(matrix)] if matrix.kind == mt_core::MatrixKind::Pile)
    ));
    assert_eq!(parsed.report.skipped, 1, "the ruler adds no content");
    assert_eq!(
        parsed.report.losses.len(),
        1,
        "the ruler cannot be written back"
    );
    let loss = &parsed.report.losses[0];
    assert_eq!(loss.field, "ruler");
    assert!(loss.path.starts_with("0x"), "{:?}", loss.path);
    assert!(loss.detail.contains("0x04"), "{:?}", loss.detail);
}

#[test]
fn a_ruler_cut_short_is_rejected() {
    let mut bytes = bare_header();
    bytes.extend_from_slice(&[
        0x01, 0x02, // TAG_LINE, OPT_LP_RULER
        0x01, // one stop, whose bytes are missing
    ]);
    assert_eq!(read_bare(&bytes).unwrap_err(), MtefError::Truncated);
}

#[test]
fn an_unknown_record_names_its_tag_offset_and_progress() {
    let mut bytes = bare_header();
    bytes.push(0x1B);
    assert_eq!(
        read_bare(&bytes).unwrap_err(),
        MtefError::UnknownRecord {
            tag: 0x1B,
            offset: bare_header().len(),
            records: 0,
        }
    );
    assert_eq!(
        read_bare(&bytes).unwrap_err().to_string(),
        "unknown record tag 0x1B at offset 0x0007 after 0 records"
    );
}

#[test]
fn a_full_stream_offsets_the_error_from_its_start() {
    let mut stream = vec![0u8; 28];
    stream[..4].copy_from_slice(&28u32.to_le_bytes());
    stream.extend_from_slice(&bare_header());
    stream.push(0x1B);
    let expected = MtefError::UnknownRecord {
        tag: 0x1B,
        offset: 28 + bare_header().len(),
        records: 0,
    };
    assert_eq!(read(&stream).unwrap_err(), expected);
    let split = mt_mtef::Stream::split(&stream).expect("the stream splits");
    assert_eq!(split.parse().unwrap_err(), expected);
}

#[test]
fn a_chain_of_scripts_is_bounded() {
    let mut bytes = bare_header();
    for _ in 0..2_000 {
        // TAG_TMPL, no options, selector 27 (scripts), variation 0, template options, END.
        bytes.extend_from_slice(&[0x03, 0x00, 0x1B, 0x00, 0x00, 0x00]);
    }
    bytes.push(0x00); // END the outer list
    assert_eq!(read_bare(&bytes).unwrap_err(), MtefError::Nesting);
}

#[test]
fn a_chain_of_embellishments_is_bounded() {
    let mut bytes = bare_header();
    // TAG_CHAR, OPT_CHAR_EMBELL, typeface 0, a two-byte character code.
    bytes.extend_from_slice(&[0x02, 0x01, 0x80, 0x00, 0x00]);
    for _ in 0..2_000 {
        // TAG_EMBELL, no options, embellishment type 2 (a dot).
        bytes.extend_from_slice(&[0x06, 0x00, 0x02]);
    }
    bytes.push(0x00); // END the embellishment list and the outer list
    assert_eq!(read_bare(&bytes).unwrap_err(), MtefError::Nesting);
}
