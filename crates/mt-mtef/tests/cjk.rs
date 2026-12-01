//! Writing and reading the CJK face, which MathType selects with typeface 12.
//!
//! The fixed definition block of every written stream already declares 宋体 at font definition
//! 5. A stream that draws a CJK character points its style slot 12 at that definition, which is
//! the shape MathType 7 writes: the character record carries typeface 12 and the preferences
//! resolve it to the CJK face.

use mt_core::{Char, Class, Font, Math, Node, TextRun};
use mt_mtef::{Dimension, Preferences, StyleDef, Unit, read, write, write_with_preferences};

/// The equation `为`.
fn chinese() -> Math {
    Math::new(Node::Char(Char {
        style_ref: None,
        ch: '为',
        class: Class::Ord,
        font: Font::Upright,
    }))
}

/// The index of the CJK face's font definition in the fixed block.
const CJK_FONT: usize = 5;
/// The typeface MathType selects the CJK face with.
const CJK_STYLE: usize = 12;

#[test]
fn a_chinese_character_is_written_in_the_cjk_face() {
    let stream = write(&chinese());
    assert!(
        stream
            .windows(5)
            .any(|window| window == [0x02, 0x00, 0x8C, 0x3A, 0x4E]),
        "the character record of 为 carries typeface 12: {stream:02X?}"
    );

    let parsed = read(&stream).expect("the stream reads");
    assert_eq!(
        parsed.header.preferences.styles[CJK_STYLE - 1],
        StyleDef {
            font: Some(CJK_FONT),
            style: 0
        },
        "style slot 12 draws in the 宋体 definition"
    );
    assert_eq!(
        parsed.math.body,
        Node::Row(vec![Node::Char(Char {
            style_ref: None,
            ch: '为',
            class: Class::Ord,
            font: Font::Upright,
        })])
    );
}

#[test]
fn a_stream_that_draws_chinese_round_trips_byte_for_byte() {
    let math = Math::new(Node::Text(Box::new(TextRun {
        text: "为中的相邻事件".to_owned(),
        font: Font::Upright,
    })));
    let first = write(&math);
    let read_back = read(&first).expect("the stream reads");
    assert_eq!(write(&read_back.math), first);
}

#[test]
fn a_cjk_character_in_another_face_needs_no_font_definition_of_its_own() {
    let math = Math::new(Node::Char(Char {
        style_ref: None,
        ch: '中',
        class: Class::Ord,
        font: Font::SansSerif,
    }));
    let first = write(&math);
    let read_back = read(&first).expect("the stream reads");
    assert!(
        !read_back
            .header
            .fonts
            .iter()
            .any(|font| font.name == "Arial"),
        "the CJK face replaces the sans-serif face, so no Arial definition is written"
    );
    assert_eq!(
        write(&read_back.math),
        first,
        "the stream rewrites to the same bytes"
    );
}

/// Preferences with a style table shorter than the twelve entries MathType declares.
fn short_preferences() -> Preferences {
    Preferences {
        sizes: vec![Dimension {
            unit: Unit::Points,
            value: "12".to_owned(),
        }],
        spaces: Vec::new(),
        styles: vec![
            StyleDef {
                font: Some(1),
                style: 0,
            },
            StyleDef {
                font: Some(1),
                style: 2,
            },
        ],
    }
}

#[test]
fn a_caller_that_declares_too_few_styles_still_lists_the_cjk_style() {
    let preferences = short_preferences();
    let parsed = read(&write_with_preferences(&chinese(), &preferences)).expect("the stream reads");
    assert_eq!(
        parsed.header.preferences.styles[CJK_STYLE - 1],
        StyleDef {
            font: Some(CJK_FONT),
            style: 0
        },
        "the writer completes the style table when the equation uses the CJK face"
    );
}

#[test]
fn cjk_text_in_an_error_node_declares_the_cjk_style() {
    let math = Math::new(Node::Error("为".to_owned()));
    let parsed =
        read(&write_with_preferences(&math, &short_preferences())).expect("the stream reads");
    assert_eq!(
        parsed.header.preferences.styles[CJK_STYLE - 1],
        StyleDef {
            font: Some(CJK_FONT),
            style: 0
        },
        "the error text is written in typeface 12, so the style table declares its font"
    );
}

#[test]
fn an_equation_without_chinese_keeps_the_callers_style_table() {
    let preferences = Preferences {
        sizes: vec![Dimension {
            unit: Unit::Points,
            value: "12".to_owned(),
        }],
        spaces: Vec::new(),
        styles: vec![StyleDef {
            font: Some(1),
            style: 0,
        }],
    };
    let math = Math::new(Node::variable('x'));
    let parsed = read(&write_with_preferences(&math, &preferences)).expect("the stream reads");
    assert_eq!(parsed.header.preferences.styles, preferences.styles);
}

#[test]
fn bold_and_italic_cjk_keep_their_face() {
    for font in [Font::Bold, Font::Italic, Font::BoldItalic] {
        let math = Math::new(Node::Char(Char {
            style_ref: None,
            ch: '中',
            class: Class::Ord,
            font,
        }));
        let stream = write(&math);
        let parsed = read(&stream).expect("the stream reads");
        assert_eq!(
            parsed.math.body,
            Node::Row(vec![Node::Char(Char {
                style_ref: None,
                ch: '中',
                class: Class::Ord,
                font,
            })]),
            "{font:?} comes back from a style definition of the CJK face"
        );
        assert_eq!(
            write(&parsed.math),
            stream,
            "{font:?} rewrites the same bytes"
        );
    }
}

#[test]
fn a_text_run_registers_its_faces_in_character_order() {
    let math = Math::new(Node::Text(Box::new(TextRun {
        text: "中A".to_owned(),
        font: Font::SansSerifBold,
    })));
    let first = write(&math);
    let parsed = read(&first).expect("the stream reads");
    assert_eq!(
        write(&parsed.math),
        first,
        "the CJK style and the sans-serif definition keep the order of the characters"
    );
}

#[test]
fn math_type_declares_the_cjk_style_in_every_stream() {
    let parsed = read(include_bytes!("data/euclid-script.bin")).expect("the recorded stream reads");
    assert_eq!(
        parsed.header.preferences.styles[CJK_STYLE - 1],
        StyleDef {
            font: Some(CJK_FONT),
            style: 0
        },
        "the stream MathType recorded ends its style table in the CJK font definition"
    );
}

#[test]
fn a_stream_without_chinese_declares_the_cjk_style_math_type_writes() {
    let parsed = read(&write(&Math::new(Node::variable('x')))).expect("the stream reads");
    assert_eq!(
        parsed.header.preferences.styles[CJK_STYLE - 1],
        StyleDef {
            font: Some(CJK_FONT),
            style: 0
        },
        "the default style table matches the one MathType writes"
    );
}
