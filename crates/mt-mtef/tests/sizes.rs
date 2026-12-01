//! Size classes, sizes recorded on a subtree, and the user styles.

use mt_core::{Char, Class, Font, Math, MathStyle, Node, Size, StyleRef, Styled};
use mt_mtef::{parse_bare, write_bare};

fn variable() -> Node {
    Node::Char(Char {
        ch: 'x',
        class: Class::Ord,
        font: Font::Italic,
        style_ref: None,
    })
}

fn sized(style: Option<MathStyle>, size: Option<Size>) -> Node {
    Node::Styled(Box::new(Styled {
        nudge: None,
        body: variable(),
        style,
        font: None,
        class: None,
        size,
    }))
}

/// Writing, reading and writing again must agree byte for byte.
fn round_trip(node: Node) {
    let math = Math::new(Node::row([node]));
    let bytes = write_bare(&math);
    let read = parse_bare(&bytes).unwrap_or_else(|error| panic!("{error}: {bytes:?}"));
    assert_eq!(read, math, "the tree survives the stream");
    assert_eq!(write_bare(&read), bytes, "the bytes survive the stream");
}

#[test]
fn every_size_class_round_trips() {
    // Text size has no record of its own and reads back as full size.
    for style in [
        MathStyle::Full,
        MathStyle::Script,
        MathStyle::ScriptScript,
        MathStyle::Symbol,
        MathStyle::SubSymbol,
        MathStyle::User1,
        MathStyle::User2,
    ] {
        round_trip(sized(Some(style), None));
    }
}

#[test]
fn a_size_recorded_on_a_subtree_round_trips() {
    round_trip(sized(Some(MathStyle::Script), Some(Size::delta(1.0))));
    round_trip(sized(Some(MathStyle::Full), Some(Size::delta(-0.5))));
    round_trip(sized(Some(MathStyle::User2), Some(Size::delta(2.0))));
    // An explicit point size replaces the class, and the record carries no class.
    round_trip(sized(None, Some(Size::points(14.0))));
    round_trip(sized(None, Some(Size::points(9.5))));
}

#[test]
fn a_delta_larger_than_the_short_form_round_trips() {
    round_trip(sized(Some(MathStyle::Full), Some(Size::delta(6.0))));
    round_trip(sized(Some(MathStyle::Script), Some(Size::delta(-5.0))));
}

#[test]
fn the_equation_class_survives() {
    for style in [
        MathStyle::Script,
        MathStyle::ScriptScript,
        MathStyle::Symbol,
        MathStyle::SubSymbol,
        MathStyle::User1,
        MathStyle::User2,
    ] {
        let math = Math {
            body: Node::row([variable()]),
            style,
            inline: false,
        };
        let bytes = write_bare(&math);
        let read = parse_bare(&bytes).expect("the stream parses");
        assert_eq!(read.style, style, "the equation's class reads back");
        assert_eq!(write_bare(&read), bytes);
    }
}

#[test]
fn the_user_styles_keep_their_slot_rather_than_a_face() {
    for style in [StyleRef::User1, StyleRef::User2] {
        let node = Node::Char(Char {
            ch: 'x',
            class: Class::Ord,
            font: Font::Italic,
            style_ref: Some(style),
        });
        let math = Math::new(node);
        let bytes = write_bare(&math);
        let read = parse_bare(&bytes).expect("the stream parses");
        let Some(Node::Char(character)) = read.body.slot(0) else {
            panic!("expected a character, got {:?}", read.body);
        };
        assert_eq!(character.style_ref, Some(style));
        assert_eq!(write_bare(&read), bytes);
    }
}

#[test]
fn a_size_class_nested_in_a_script_keeps_its_own_size() {
    let sup = sized(Some(MathStyle::User1), None);
    let node = Node::Scripts(Box::new(mt_core::Scripts {
        base: variable(),
        sub: None,
        sup: Some(sup),
        precedes: false,
    }));
    round_trip(node);
}

#[test]
fn a_font_override_elsewhere_keeps_a_user_style() {
    let user = Node::Char(Char {
        ch: 'y',
        class: Class::Ord,
        font: Font::Italic,
        style_ref: Some(StyleRef::User2),
    });
    let bold = Node::Styled(Box::new(Styled {
        nudge: None,
        body: variable(),
        style: None,
        font: Some(Font::Bold),
        class: None,
        size: None,
    }));
    let math = Math::new(Node::row([bold, user]));
    let bytes = write_bare(&math);
    let read = parse_bare(&bytes).expect("the stream parses");
    let Node::Row(row) = &read.body else {
        panic!("expected one row, got {:?}", read.body);
    };
    let Some(Node::Char(character)) = row.get(1) else {
        panic!("expected a character, got {:?}", row);
    };
    assert_eq!(character.style_ref, Some(StyleRef::User2));
}

#[test]
fn a_size_class_wrapping_scripts_covers_the_whole_construct() {
    let body = Node::Scripts(Box::new(mt_core::Scripts {
        base: variable(),
        sub: None,
        sup: Some(variable()),
        precedes: false,
    }));
    let node = Node::Styled(Box::new(Styled {
        nudge: None,
        body,
        style: Some(MathStyle::Script),
        font: None,
        class: None,
        size: None,
    }));
    round_trip(node);
}

#[test]
fn a_font_override_keeps_a_size_recorded_elsewhere() {
    let bold = Node::Styled(Box::new(Styled {
        nudge: None,
        body: variable(),
        style: None,
        font: Some(Font::Bold),
        class: None,
        size: None,
    }));
    let sized = Node::Styled(Box::new(Styled {
        nudge: None,
        body: variable(),
        style: Some(MathStyle::Script),
        font: None,
        class: None,
        size: Some(Size::delta(1.0)),
    }));
    let math = Math::new(Node::row([bold, sized]));
    let bytes = write_bare(&math);
    let read = parse_bare(&bytes).expect("the stream parses");
    let Node::Row(row) = &read.body else {
        panic!("expected one row, got {:?}", read.body);
    };
    let Some(Node::Styled(styled)) = row.get(1) else {
        panic!("expected the sized node, got {:?}", row);
    };
    assert_eq!(styled.size, Some(Size::delta(1.0)));
    assert_eq!(write_bare(&read), bytes);
}

#[test]
fn an_offset_inside_an_outer_class_measures_from_it() {
    let inner = Node::Styled(Box::new(Styled {
        nudge: None,
        body: variable(),
        style: None,
        font: None,
        class: None,
        size: Some(Size::delta(1.0)),
    }));
    let outer = Node::Styled(Box::new(Styled {
        nudge: None,
        body: Node::row([inner]),
        style: Some(MathStyle::Script),
        font: None,
        class: None,
        size: None,
    }));
    let math = Math::new(Node::row([outer]));
    let bytes = write_bare(&math);
    // One point above the subscript class is 32 in 32nds of a point, written as 160.
    let record = [0x09, 0x01, 160];
    assert!(
        bytes.windows(record.len()).any(|window| window == record),
        "the offset measures from the outer class, not from full size: {bytes:?}"
    );
    // Reading collapses the two nested classes into the one class its record names; writing
    // that back must agree with itself.
    let read = parse_bare(&bytes).expect("the stream parses");
    let canonical = format!("{read:?}");
    assert!(canonical.contains("Delta(32)"), "{canonical}");
    let rewritten = write_bare(&read);
    let again = parse_bare(&rewritten).expect("the canonical stream parses");
    assert_eq!(write_bare(&again), rewritten);
}

#[test]
fn a_symbol_class_wrapping_scripts_round_trips() {
    let body = Node::Scripts(Box::new(mt_core::Scripts {
        base: variable(),
        sub: None,
        sup: Some(variable()),
        precedes: false,
    }));
    let node = Node::Styled(Box::new(Styled {
        nudge: None,
        body,
        style: Some(MathStyle::Symbol),
        font: None,
        class: None,
        size: None,
    }));
    round_trip(node);
    let math = Math {
        body: Node::row([Node::Scripts(Box::new(mt_core::Scripts {
            base: variable(),
            sub: None,
            sup: Some(variable()),
            precedes: false,
        }))]),
        style: MathStyle::Symbol,
        inline: false,
    };
    let bytes = write_bare(&math);
    let read = parse_bare(&bytes).expect("the stream parses");
    assert_eq!(read.style, MathStyle::Symbol);
    assert_eq!(write_bare(&read), bytes);
}

#[test]
fn a_sub_symbol_class_wrapping_scripts_round_trips() {
    let body = Node::Scripts(Box::new(mt_core::Scripts {
        base: variable(),
        sub: None,
        sup: Some(variable()),
        precedes: false,
    }));
    let node = Node::Styled(Box::new(Styled {
        nudge: None,
        body,
        style: Some(MathStyle::SubSymbol),
        font: None,
        class: None,
        size: None,
    }));
    round_trip(node);
    let math = Math {
        body: Node::row([Node::Scripts(Box::new(mt_core::Scripts {
            base: variable(),
            sub: None,
            sup: Some(variable()),
            precedes: false,
        }))]),
        style: MathStyle::SubSymbol,
        inline: false,
    };
    let bytes = write_bare(&math);
    let read = parse_bare(&bytes).expect("the stream parses");
    assert_eq!(read.style, MathStyle::SubSymbol);
    assert_eq!(write_bare(&read), bytes);
}
