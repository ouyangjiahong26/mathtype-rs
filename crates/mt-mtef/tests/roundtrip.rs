//! Round trips of the equation tree through the equation byte stream.

use mt_core::{
    Accent, AccentKind, BigOp, Char, Class, Delim, Fence, FenceAlign, Font, Frac, FracKind, Limits,
    LineStyle, Math, Matrix, MatrixKind, Node, Nudge, Scripts, Side, Space, Sqrt, Styled,
    VerticalAlign,
};
use mt_mtef::{Dimension, Preferences, StyleDef, Unit, parse, parse_bare, read};

// The writers carry a loss report; these fixtures assert the bytes alone.
fn write(math: &Math) -> Vec<u8> {
    mt_mtef::write(math).into_value()
}

fn write_bare(math: &Math) -> Vec<u8> {
    mt_mtef::write_bare(math).into_value()
}

fn write_with_preferences(math: &Math, preferences: &Preferences) -> Vec<u8> {
    mt_mtef::write_with_preferences(math, preferences).into_value()
}

fn write_bare_with_preferences(math: &Math, preferences: &Preferences) -> Vec<u8> {
    mt_mtef::write_bare_with_preferences(math, preferences).into_value()
}

mod common;

use common::extra_face_symbols;

/// Equations covering every construct the format spells: fractions, radicals, scripts, fences,
/// tables, accents, large operators with limits, and the spacing the format can carry.
const CORPUS: &[&str] = &[
    "a",
    "x+1",
    "2a-b",
    "x=1",
    "(a+b)",
    "\\frac{a}{b}",
    "\\frac{a+b}{c-d}",
    "\\frac{1}{2}",
    "\\frac{x+1}{y-1}",
    "\\sqrt{x}",
    "\\sqrt{x+1}",
    "\\sqrt[3]{x}",
    "\\sqrt[n]{a+b}",
    "x^2",
    "a_i",
    "x_i^2",
    "x^{2n}",
    "e^{-x}",
    "x^{y^{z}}",
    "\\left(a+b\\right)",
    "\\left[\\frac{a}{b}\\right]",
    "\\left\\{x\\right\\}",
    "\\left|x\\right|",
    "\\left\\lfloor x\\right\\rfloor",
    "\\left\\lceil x\\right\\rceil",
    "\\langle x\\rangle",
    "\\binom{n}{k}",
    "\\hat{x}",
    "\\widehat{abc}",
    "\\bar{x}",
    "\\overline{xy}",
    "\\underline{xy}",
    "\\vec{v}",
    "\\dot{x}",
    "\\ddot{x}",
    "\\tilde{x}",
    "\\begin{matrix}a&b\\\\c&d\\end{matrix}",
    "\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}",
    "\\begin{bmatrix}1&0\\\\0&1\\end{bmatrix}",
    "\\begin{vmatrix}a&b\\\\c&d\\end{vmatrix}",
    "\\begin{pmatrix}1&2&3\\\\4&5&6\\end{pmatrix}",
    "\\begin{pmatrix}\\frac{1}{2}&0\\\\0&\\frac{1}{2}\\end{pmatrix}",
    "\\sum_{i=1}^{n}a_i",
    "\\prod_{k=0}^{n}x_k",
    "\\int_0^1 x",
    "\\bigcup_{i}A_i",
    "\\bigcap_{i}B_i",
    "\\sum_{i=1}^{n}i",
    "\\frac{1}{2}\\sum_{i=1}^{n}\\frac{a_i}{b_i}",
    "\\sqrt{\\frac{a}{b}}",
    "\\left(\\sum_{i=1}^{n}a_i\\right)^2",
    "\\frac{a}{b}=\\frac{c}{d}",
    "\\int_0^1\\frac{x}{x+1}",
    "\\alpha+\\beta=\\gamma",
];

fn ch(ch: char, class: Class, font: Font) -> Node {
    Node::Char(Char::new(ch, class, font))
}

fn frac(num: Node, den: Node, kind: FracKind) -> Node {
    Node::Frac(Box::new(Frac {
        num,
        den,
        kind,
        small: false,
    }))
}

fn fence(open: Delim, close: Delim, body: Node) -> Node {
    Node::Fence(Box::new(Fence {
        open,
        close,
        body,
        align: FenceAlign::Axis,
    }))
}

fn accent(kind: AccentKind, base: Node, under: bool) -> Node {
    Node::Accent(Box::new(Accent { kind, base, under }))
}

fn table(
    rows: Vec<Vec<Node>>,
    delims: Option<(Delim, Delim)>,
    kind: MatrixKind,
    align: Side,
    rules: bool,
) -> Node {
    let line_spacings = vec![None; rows.len()];
    let row_count = rows.len();
    let column_count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let style = if rules {
        LineStyle::Solid
    } else {
        LineStyle::None
    };
    Node::Matrix(Box::new(Matrix {
        row_lines: vec![style; row_count + 1],
        col_lines: vec![style; column_count + 1],
        rows,
        line_spacings,
        delims,
        kind,
        align,
        columns: Vec::new(),
        stack_align: VerticalAlign::Center,
        cell_align: VerticalAlign::Center,
    }))
}

/// Assert that a tree survives writing and reading back.
///
/// The format always reads a top-level row, so a lone node is wrapped in one, which is the same
/// equation.
fn check(node: Node, label: &str) {
    let mut expected = match node {
        Node::Row(_) => node,
        other => Node::row([other]),
    };
    expected.normalize();
    let math = Math::new(expected.clone());

    let bare = write_bare(&math);
    let read = parse_bare(&bare).unwrap_or_else(|error| panic!("`{label}`: {error}"));
    let mut body = read.body.clone();
    body.normalize();
    assert_eq!(body, expected, "bare round trip of `{label}`");
    assert_eq!(read.style, math.style, "bare round trip style of `{label}`");

    let stream = write(&math);
    let read = parse(&stream).unwrap_or_else(|error| panic!("`{label}`: {error}"));
    let mut body = read.body;
    body.normalize();
    assert_eq!(body, expected, "stream round trip of `{label}`");
}

#[test]
fn latex_corpus_round_trips() {
    for source in CORPUS {
        let math = mt_tex::parse(source).unwrap_or_else(|error| panic!("`{source}`: {error}"));
        // A large operator the Symbol encoding does not place is written in the extra face,
        // which is the face the stream names, so the tree reads back there. The writer picks
        // that face whatever font the tree gives the character.
        let mut body = math.body;
        extra_face_symbols(&mut body);
        check(body, source);
    }
    assert!(
        CORPUS.len() >= 25,
        "the corpus covers the constructs the format spells"
    );
}

#[test]
fn trees_built_from_the_model_round_trip() {
    // Faces that need a font definition of their own.
    let faces = [
        Font::Upright,
        Font::Italic,
        Font::Bold,
        Font::BoldItalic,
        Font::SansSerif,
        Font::SansSerifBold,
        Font::SansSerifItalic,
        Font::SansSerifBoldItalic,
        Font::Monospace,
        Font::Symbol,
        Font::Extra,
    ];
    check(
        Node::row(faces.map(|font| ch('x', Class::Ord, font))),
        "faces",
    );
    check(
        Node::row([
            ch('a', Class::Ord, Font::Italic),
            ch('+', Class::Bin, Font::Upright),
            ch('\u{2211}', Class::Op, Font::Upright),
            ch('\u{222B}', Class::Op, Font::Upright),
            ch('\u{2264}', Class::Rel, Font::Upright),
            ch('+', Class::Bin, Font::Extra),
        ]),
        "classes",
    );

    // Spacing.
    check(
        Node::row([Node::Space(Space::Thin), Node::variable('x')]),
        "spacing",
    );

    // Fences: a matched pair, a mixed pair, delimiters drawn on one side only, none at all,
    // custom characters, and a box.
    let body = Node::variable('x');
    check(
        fence(Delim::Paren, Delim::Paren, body.clone()),
        "parentheses",
    );
    check(
        fence(Delim::Paren, Delim::Bracket, body.clone()),
        "mixed delimiters",
    );
    check(
        fence(Delim::Brace, Delim::None, body.clone()),
        "one-sided fence",
    );
    check(
        fence(Delim::None, Delim::DoubleBar, body.clone()),
        "closing fence only",
    );
    check(
        fence(
            Delim::Custom('\u{2191}'),
            Delim::Custom('\u{2193}'),
            body.clone(),
        ),
        "custom delimiters",
    );
    check(fence(Delim::None, Delim::None, body), "box");

    // Fractions of every kind.
    for kind in [
        FracKind::Bar,
        FracKind::Slash,
        FracKind::Linear,
        FracKind::NoBar,
    ] {
        check(
            frac(
                Node::variable('a'),
                Node::row([Node::variable('b'), Node::variable('c')]),
                kind,
            ),
            "fraction kind",
        );
    }

    // Radicals, scripts and limits.
    check(
        Node::Sqrt(Box::new(Sqrt::nth(
            Node::variable('n'),
            Node::variable('x'),
        ))),
        "nth root",
    );
    check(
        Node::Sqrt(Box::new(Sqrt::square(Node::row([
            Node::variable('a'),
            Node::variable('b'),
        ])))),
        "square root",
    );
    check(
        Node::Scripts(Box::new(Scripts {
            base: Node::variable('x'),
            sub: Some(Node::variable('i')),
            sup: Some(Node::variable('j')),
            precedes: false,
        })),
        "scripts",
    );
    check(
        Node::Limits(Box::new(Limits {
            base: Node::variable('x'),
            under: Some(Node::variable('a')),
            over: Some(Node::row([
                Node::variable('b'),
                Node::symbol('=', Class::Rel),
            ])),
            align: Side::Center,
        })),
        "limits",
    );

    // Accents, over a group and over a single character, in every drawable position.
    let accents = [
        (AccentKind::Hat, false),
        (AccentKind::WideHat, false),
        (AccentKind::Tilde, false),
        (AccentKind::WideTilde, false),
        (AccentKind::Bar, false),
        (AccentKind::Bar, true),
        (AccentKind::Line, false),
        (AccentKind::Line, true),
        (AccentKind::Vector, false),
        (AccentKind::Dot, false),
        (AccentKind::Dot, true),
        (AccentKind::DoubleDot, false),
        (AccentKind::DoubleDot, true),
        (AccentKind::TripleDot, false),
        (AccentKind::TripleDot, true),
        (AccentKind::Circle, false),
        (AccentKind::Breve, false),
        (AccentKind::Check, false),
        (AccentKind::Acute, false),
        (AccentKind::Grave, false),
        (AccentKind::OverBrace, false),
        (AccentKind::UnderBrace, true),
        (AccentKind::OverBracket, false),
        (AccentKind::UnderBracket, true),
        (AccentKind::OverParen, false),
        (AccentKind::UnderParen, true),
        (AccentKind::Strike, false),
        (AccentKind::ArrowRight, false),
        (AccentKind::ArrowRight, true),
        (AccentKind::ArrowLeft, false),
        (AccentKind::ArrowLeft, true),
    ];
    for (kind, under) in accents {
        check(
            accent(
                kind,
                Node::row([Node::variable('x'), Node::variable('y')]),
                under,
            ),
            "accent over a group",
        );
        check(
            accent(kind, Node::variable('x'), under),
            "accent over a character",
        );
    }
    // Two accents on one character, which the format writes as one embellishment list.
    check(
        accent(
            AccentKind::Hat,
            accent(AccentKind::Tilde, Node::variable('x'), false),
            false,
        ),
        "stacked accents",
    );

    // Large operators, with and without limits.
    for (operator, limits) in [('\u{2211}', true), ('\u{222B}', false), ('\u{220F}', true)] {
        check(
            Node::row([
                Node::Big(Box::new(BigOp {
                    base: ch(operator, Class::Op, Font::Upright),
                    sub: Some(Node::variable('i')),
                    sup: Some(Node::variable('n')),
                    limits,
                })),
                Node::variable('a'),
            ]),
            "large operator",
        );
    }

    // Tables: with delimiters, drawing cell rules, stacked, and a long division.
    let cells = || {
        vec![
            vec![Node::variable('a'), Node::variable('b')],
            vec![Node::variable('c'), Node::variable('d')],
        ]
    };
    check(
        table(
            cells(),
            Some((Delim::Paren, Delim::Paren)),
            MatrixKind::Matrix,
            Side::Center,
            false,
        ),
        "table with delimiters",
    );
    check(
        table(cells(), None, MatrixKind::Array, Side::Center, true),
        "table with rules",
    );
    check(
        table(
            vec![
                vec![Node::variable('a')],
                vec![Node::variable('b')],
                vec![Node::variable('c')],
            ],
            None,
            MatrixKind::Pile,
            Side::Center,
            false,
        ),
        "stack",
    );
    check(
        table(
            vec![
                vec![Node::row([Node::variable('a'), Node::variable('b')])],
                vec![Node::variable('c')],
            ],
            None,
            MatrixKind::LongDivision,
            Side::Center,
            false,
        ),
        "long division",
    );
    check(
        table(
            vec![Vec::new(), Vec::new()],
            None,
            MatrixKind::Matrix,
            Side::Center,
            false,
        ),
        "empty table",
    );
}

#[test]
fn an_under_vector_accent_keeps_its_position() {
    let math = Math::new(Node::row([accent(
        AccentKind::Vector,
        Node::row([Node::variable('x'), Node::variable('y')]),
        true,
    )]));
    let read = parse(&write(&math)).unwrap();
    let mut expected = math.body.clone();
    expected.normalize();
    let mut read = read.body;
    read.normalize();
    assert_eq!(
        read, expected,
        "a vector accent written under its contents reads back under"
    );
}

#[test]
fn written_preferences_round_trip() {
    let mut styles = vec![
        StyleDef {
            font: Some(1),
            style: 0,
        },
        StyleDef {
            font: Some(2),
            style: 3,
        },
    ];
    styles.resize(
        12,
        StyleDef {
            font: None,
            style: 0,
        },
    );
    let preferences = Preferences {
        sizes: vec![
            Dimension {
                unit: Unit::Points,
                value: "11".to_owned(),
            },
            Dimension {
                unit: Unit::Centimeters,
                value: "0.4".to_owned(),
            },
        ],
        spaces: vec![Dimension {
            unit: Unit::Percent,
            value: "120".to_owned(),
        }],
        styles,
    };
    let math = Math::new(Node::variable('x'));

    let parsed = read(&write_with_preferences(&math, &preferences)).unwrap();
    assert_eq!(
        parsed.header.preferences, preferences,
        "stream preferences round trip"
    );

    let bare = mt_mtef::read_bare(&write_bare_with_preferences(&math, &preferences)).unwrap();
    assert_eq!(
        bare.header.preferences, preferences,
        "bare stream preferences round trip"
    );
}

#[test]
fn an_alignment_point_is_written_as_the_marker_character() {
    let math = Math::new(Node::row([
        Node::variable('x'),
        Node::Align,
        mt_core::Node::symbol('=', Class::Rel),
        Node::variable('y'),
    ]));
    let bytes = write_bare(&math);
    // `Translators/Texvc (chars).tdl`: `char/0xEF00/mathmode = " & "`. MathType's marker
    // typeface is 23, written biased by 128.
    let record = [0x02, 0x00, 0x97, 0x00, 0xEF];
    assert!(
        bytes.windows(record.len()).any(|window| window == record),
        "the alignment point is written as {record:02x?}: {bytes:02x?}"
    );
    assert!(
        !bytes.windows(2).any(|window| window == [0x26, 0x00]),
        "no `&` character record is left: {bytes:02x?}"
    );

    let read = parse_bare(&bytes).expect("the stream reads");
    assert_eq!(read.body, math.body, "the alignment point reads back");
    assert_eq!(write_bare(&read), bytes, "the stream writes back unchanged");
}

#[test]
fn a_pile_line_reads_back_as_one_cell_holding_its_items() {
    // A pile line keeps its items in one row, so material inside the line stays a line: the
    // preview can space it as a row and split it at its alignment points.
    let line = |left: char, right: char| {
        Node::row([
            Node::variable(left),
            Node::Align,
            mt_core::Node::symbol('=', Class::Rel),
            Node::variable(right),
        ])
    };
    let mut matrix = Matrix::empty(2, 1);
    matrix.kind = MatrixKind::Aligned;
    matrix.rows[0][0] = line('x', 'a');
    matrix.rows[1][0] = line('y', 'b');
    let math = Math::new(Node::Matrix(Box::new(matrix)));

    let bytes = write_bare(&math);
    let read = parse_bare(&bytes).expect("the stream reads");
    let Node::Row(body) = &read.body else {
        panic!("the equation reads as a row");
    };
    let [Node::Matrix(pile)] = body.as_slice() else {
        panic!("the pile reads as a matrix: {body:?}");
    };
    assert_eq!(pile.kind, MatrixKind::Pile);
    assert_eq!(pile.rows.len(), 2);
    for (row, (left, right)) in pile.rows.iter().zip([('x', 'a'), ('y', 'b')]) {
        assert_eq!(
            row.as_slice(),
            [line(left, right)],
            "one cell holds the whole line"
        );
    }
    assert_eq!(write_bare(&read), bytes, "the pile writes back unchanged");
}

#[test]
fn a_stack_keeps_both_of_its_alignments() {
    for align in [
        Side::Left,
        Side::Center,
        Side::Right,
        Side::AtRelation,
        Side::AtDecimal,
    ] {
        for stack_align in [
            VerticalAlign::Top,
            VerticalAlign::Center,
            VerticalAlign::Bottom,
            VerticalAlign::Centered,
            VerticalAlign::Axis,
        ] {
            let mut pile = Matrix::empty(2, 1);
            pile.kind = MatrixKind::Pile;
            pile.rows[0][0] = Node::variable('a');
            pile.rows[1][0] = Node::variable('n');
            pile.align = align;
            pile.stack_align = stack_align;
            check(Node::Matrix(Box::new(pile)), "a pile with both alignments");
        }
    }
}

#[test]
fn a_table_keeps_its_cell_alignment_and_partition_lines() {
    for align in [
        VerticalAlign::Top,
        VerticalAlign::Center,
        VerticalAlign::Bottom,
    ] {
        let mut matrix = Matrix::empty(1, 1);
        matrix.rows[0][0] = Node::variable('a');
        matrix.delims = Some((Delim::None, Delim::None));
        matrix.cell_align = align;
        check(Node::Matrix(Box::new(matrix)), "cell alignment");
    }

    // Without delimiters a one-column table is normally written as a pile. A non-baseline cell
    // alignment keeps it a table, because a pile record carries no cell alignment.
    let mut matrix = Matrix::empty(1, 1);
    matrix.rows[0][0] = Node::variable('a');
    matrix.cell_align = VerticalAlign::Top;
    check(
        Node::Matrix(Box::new(matrix)),
        "one-column cell alignment keeps the table",
    );

    // A table with every line style on a boundary of its own: two rows and two columns, so
    // three row boundaries and three column boundaries.
    let mut matrix = Matrix::empty(2, 2);
    matrix.kind = MatrixKind::Array;
    matrix.rows[0][0] = Node::variable('a');
    matrix.rows[0][1] = Node::variable('b');
    matrix.rows[1][0] = Node::variable('c');
    matrix.rows[1][1] = Node::variable('d');
    matrix.row_lines = vec![LineStyle::Solid, LineStyle::None, LineStyle::Dashed];
    matrix.col_lines = vec![LineStyle::Dotted, LineStyle::Dashed, LineStyle::Solid];
    check(
        Node::Matrix(Box::new(matrix)),
        "table with per-boundary partition lines",
    );

    // Five rows and columns give six boundaries each, so the packed styles cross a byte.
    let mut matrix = Matrix::empty(5, 5);
    matrix.kind = MatrixKind::Array;
    for (index, ch) in "abcdefghijklmnopqrstuvwxy".chars().enumerate() {
        let row = index / 5;
        let column = index % 5;
        matrix.rows[row][column] = Node::variable(ch);
    }
    matrix.row_lines = vec![
        LineStyle::Solid,
        LineStyle::Dashed,
        LineStyle::Dotted,
        LineStyle::None,
        LineStyle::Solid,
        LineStyle::Dashed,
    ];
    matrix.col_lines = vec![
        LineStyle::None,
        LineStyle::Solid,
        LineStyle::Dotted,
        LineStyle::Dashed,
        LineStyle::Solid,
        LineStyle::Dotted,
    ];
    check(
        Node::Matrix(Box::new(matrix)),
        "table with partition lines across a byte",
    );
}

#[test]
fn a_table_keeps_its_alignments() {
    for align in [Side::AtRelation, Side::AtDecimal] {
        for stack_align in [VerticalAlign::Top, VerticalAlign::Axis] {
            let mut matrix = Matrix::empty(2, 2);
            matrix.rows[0][0] = Node::variable('a');
            matrix.rows[0][1] = Node::symbol('=', Class::Rel);
            matrix.rows[1][0] = Node::variable('n');
            matrix.rows[1][1] = Node::variable('m');
            matrix.delims = Some((Delim::None, Delim::None));
            matrix.align = align;
            matrix.stack_align = stack_align;
            check(
                Node::Matrix(Box::new(matrix)),
                "a table with both alignments",
            );
        }
    }
}

#[test]
fn the_placement_flag_travels_in_the_equation_options() {
    let mut inline = Math::new(Node::variable('x'));
    inline.inline = true;
    let parsed = read(&write(&inline)).expect("the inline stream reads");
    assert_eq!(
        parsed.header.options & 1,
        1,
        "bit 0 of the equation options marks an inline equation"
    );
    assert!(parsed.math.inline, "the flag reaches the tree");

    let parsed = read(&write(&Math::new(Node::variable('x')))).expect("the display stream reads");
    assert_eq!(
        parsed.header.options & 1,
        0,
        "a display equation clears bit 0"
    );
    assert!(!parsed.math.inline);
}

#[test]
fn a_stream_that_marks_the_equation_inline_reads_that_way() {
    let mut bytes = write_bare(&Math::new(Node::variable('x')));
    // Version, platform, product, product version, product subversion, application key, then
    // the equation options.
    bytes[11] |= 0x01;
    assert!(parse_bare(&bytes).expect("the stream reads").inline);
}

#[test]
fn line_spacings_survive_the_stream() {
    for kind in [MatrixKind::Matrix, MatrixKind::Pile] {
        let mut matrix = Matrix::empty(3, 1);
        for (row, ch) in matrix.rows.iter_mut().zip(['a', 'n', 'm']) {
            row[0] = Node::variable(ch);
        }
        matrix.kind = kind;
        matrix.delims = (kind == MatrixKind::Matrix).then_some((Delim::None, Delim::None));
        matrix.line_spacings = vec![Some(1.5), None, Some(20.0)];
        check(Node::Matrix(Box::new(matrix)), "a table with line spacings");
    }
}

#[test]
fn a_fence_around_a_table_keeps_its_alignment() {
    let mut matrix = Matrix::empty(2, 1);
    matrix.rows[0][0] = Node::variable('a');
    matrix.rows[1][0] = Node::variable('n');
    for align in [FenceAlign::Contents, FenceAlign::Centered] {
        let node = Node::Fence(Box::new(Fence {
            open: Delim::Brace,
            close: Delim::None,
            body: Node::Matrix(Box::new(matrix.clone())),
            align,
        }));
        check(node, "a fence around a table");
    }
}

#[test]
fn the_line_spacing_field_is_thirty_seconds_of_a_point() {
    let mut matrix = Matrix::empty(1, 1);
    matrix.rows[0][0] = Node::variable('a');
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.line_spacings = vec![Some(1.5)];
    let math = Math::new(Node::Matrix(Box::new(matrix)));
    let bytes = write_bare(&math);
    let parsed = parse_bare(&bytes).expect("the stream parses");
    let Node::Row(row) = &parsed.body else {
        panic!("expected a row, got {:?}", parsed.body);
    };
    let [Node::Matrix(matrix)] = row.as_slice() else {
        panic!("expected one table, got {row:?}");
    };
    assert_eq!(matrix.line_spacings, vec![Some(1.5)]);
}

#[test]
fn fence_alignment_survives_the_stream() {
    for align in [FenceAlign::Axis, FenceAlign::Contents, FenceAlign::Centered] {
        let node = Node::Fence(Box::new(Fence {
            open: Delim::Brace,
            close: Delim::Brace,
            body: Node::variable('x'),
            align,
        }));
        check(node, "a fence with an alignment");
    }
}

#[test]
fn the_fence_template_options_byte_carries_the_alignment() {
    let bytes = |align| {
        write_bare(&Math::new(Node::Fence(Box::new(Fence {
            open: Delim::Paren,
            close: Delim::Paren,
            body: Node::variable('x'),
            align,
        }))))
    };
    let axis = bytes(FenceAlign::Axis);
    for (align, expected) in [(FenceAlign::Contents, 1), (FenceAlign::Centered, 2)] {
        let stream = bytes(align);
        assert_eq!(stream.len(), axis.len());
        let changed: Vec<usize> = stream
            .iter()
            .zip(&axis)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(index, _)| index)
            .collect();
        assert_eq!(changed.len(), 1, "only the options byte changes");
        assert_eq!(stream[changed[0]], expected);
    }
}

#[test]
fn a_spaced_row_with_padded_cells_keeps_its_line_spacing() {
    // The second row has fewer cells than the table is wide, so the writer pads it with absent
    // lines. They carry the row's spacing too and must keep the field in step with the tag.
    let mut matrix = Matrix::empty(2, 2);
    matrix.rows[0][0] = Node::variable('a');
    matrix.rows[0][1] = Node::variable('b');
    matrix.rows[1][0] = Node::variable('c');
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.line_spacings = vec![Some(24.0), None];
    check(Node::Matrix(Box::new(matrix)), "a padded row with spacing");
}

#[test]
fn pre_scripts_keep_their_side() {
    for (sub, sup) in [
        (Some(Node::variable('i')), None),
        (None, Some(Node::variable('2'))),
        (Some(Node::variable('i')), Some(Node::variable('2'))),
    ] {
        check(
            Node::Scripts(Box::new(Scripts {
                base: Node::variable('x'),
                sub,
                sup,
                precedes: true,
            })),
            "a pre-script",
        );
    }
}

#[test]
fn small_fractions_keep_their_size() {
    for kind in [
        FracKind::Bar,
        FracKind::Slash,
        FracKind::Linear,
        FracKind::NoBar,
    ] {
        check(
            Node::Frac(Box::new(Frac {
                num: Node::variable('a'),
                den: Node::variable('b'),
                kind,
                small: true,
            })),
            "a reduced-size fraction",
        );
    }
}

#[test]
fn labeled_arrows_keep_their_shape_and_slots() {
    for arrow in [
        mt_core::ArrowKind::Right,
        mt_core::ArrowKind::Left,
        mt_core::ArrowKind::DoubleHeaded,
        mt_core::ArrowKind::Double,
        mt_core::ArrowKind::LargeOverSmall,
        mt_core::ArrowKind::SmallOverLarge,
        mt_core::ArrowKind::Harpoons,
        mt_core::ArrowKind::LargeOverSmallHarpoons,
        mt_core::ArrowKind::SmallOverLargeHarpoons,
    ] {
        for (over, under) in [(true, false), (false, true), (true, true)] {
            check(
                Node::LabeledArrow(Box::new(mt_core::LabeledArrow {
                    arrow,
                    over: over.then(|| Node::variable('u')),
                    under: under.then(|| Node::variable('l')),
                })),
                "a labeled arrow",
            );
        }
    }
}

#[test]
fn the_new_accents_round_trip() {
    for kind in [
        AccentKind::Arc,
        AccentKind::JointStatus,
        AccentKind::HarpoonRight,
        AccentKind::HarpoonLeft,
        AccentKind::DoubleArrow,
        AccentKind::StrikeUp,
        AccentKind::StrikeDown,
        AccentKind::CrossStrike,
    ] {
        check(
            accent(kind, Node::variable('x'), false),
            "a template accent",
        );
    }
}

#[test]
fn the_set_operators_and_the_loop_integrals_round_trip() {
    for operator in [
        '\u{22C2}', '\u{22C3}', '\u{222F}', '\u{2230}', '\u{2232}', '\u{2233}',
    ] {
        for limits in [false, true] {
            let math = Math::new(Node::Big(Box::new(BigOp {
                base: ch(operator, Class::Op, Font::Extra),
                sub: Some(Node::variable('i')),
                sup: Some(Node::variable('n')),
                limits,
            })));
            let bytes = write_bare(&math);
            let read = parse_bare(&bytes).expect("the stream reads");
            let Node::Row(row) = &read.body else {
                panic!("the equation reads as a row");
            };
            let [Node::Big(big)] = row.as_slice() else {
                panic!("the operator reads as a big node: {row:?}");
            };
            let Node::Char(base) = &big.base else {
                panic!("the operator glyph reads as a character: {:?}", big.base);
            };
            assert_eq!(base.ch, operator);
            assert_eq!(big.limits, limits);
            assert_eq!(big.sub, Some(Node::variable('i')));
            assert_eq!(big.sup, Some(Node::variable('n')));
            assert_eq!(
                write_bare(&read),
                bytes,
                "the operator writes back unchanged"
            );
        }
    }
}

/// A subtree carrying a position offset, the shape the tree stores a nudge in.
fn nudged(body: Node, dx: i32, dy: i32) -> Node {
    Node::Styled(Box::new(Styled::new(body).with_nudge(Nudge { dx, dy })))
}

#[test]
fn a_nudged_character_round_trips() {
    check(
        nudged(ch('x', Class::Ord, Font::Italic), 12, -34),
        "a nudged character",
    );
}

#[test]
fn a_nudged_template_round_trips() {
    check(
        nudged(
            frac(Node::variable('a'), Node::variable('b'), FracKind::Bar),
            5,
            7,
        ),
        "a nudged fraction",
    );
}

#[test]
fn a_nudged_table_round_trips_in_both_record_forms() {
    let matrix = || {
        Node::Matrix(Box::new(Matrix {
            rows: vec![vec![Node::variable('a'), Node::variable('b')]],
            delims: None,
            kind: MatrixKind::Matrix,
            line_spacings: vec![None; 1],
            align: Side::Center,
            columns: Vec::new(),
            stack_align: VerticalAlign::Center,
            cell_align: VerticalAlign::Center,
            row_lines: vec![LineStyle::None; 2],
            col_lines: vec![LineStyle::None; 3],
        }))
    };
    check(nudged(matrix(), 8, 9), "a nudged table record");

    // A one-column undelimited table is written as a pile record instead, which reads back as a
    // pile, so the input is a pile already.
    let mut pile = Matrix::empty(2, 1);
    pile.kind = MatrixKind::Pile;
    pile.rows[0][0] = Node::variable('c');
    pile.rows[1][0] = Node::variable('d');
    check(
        nudged(Node::Matrix(Box::new(pile)), -3, 4),
        "a nudged pile record",
    );
}

#[test]
fn the_extended_nudge_form_round_trips() {
    // A component outside the biased byte range takes the six-byte form.
    check(
        nudged(ch('y', Class::Ord, Font::Italic), -200, 300),
        "an extended nudge",
    );
}

#[test]
fn a_nudged_fenced_table_round_trips() {
    let mut matrix = Matrix::empty(1, 2);
    matrix.rows[0][0] = Node::variable('a');
    matrix.rows[0][1] = Node::variable('b');
    matrix.delims = Some((Delim::Paren, Delim::Paren));
    check(
        nudged(Node::Matrix(Box::new(matrix)), 6, -2),
        "a nudged fenced table",
    );
}

#[test]
fn a_nudged_script_template_round_trips_as_one_construct() {
    // The offset goes on the base record and the script template together, and reads back as one
    // wrapper around the scripts.
    let scripts = Node::Scripts(Box::new(Scripts {
        base: Node::variable('x'),
        sub: None,
        sup: Some(Node::variable('y')),
        precedes: false,
    }));
    check(nudged(scripts, 4, -3), "a nudged script template");
}

#[test]
fn an_explicit_face_and_an_offset_survive_together() {
    // An explicit face is folded into the character records, so the offset keeps a wrapper of
    // its own and the face still reaches the character.
    let node = Node::Styled(Box::new(
        Styled::new(Node::variable('x'))
            .with_font(Font::Bold)
            .with_nudge(Nudge { dx: 3, dy: 2 }),
    ));
    let math = Math::new(Node::row([node]));
    let parsed = parse_bare(&write_bare(&math)).expect("the stream reads");
    let Node::Row(row) = &parsed.body else {
        panic!("expected a row");
    };
    let Node::Styled(styled) = &row[0] else {
        panic!("expected the offset wrapper, got {:?}", row[0]);
    };
    assert_eq!(styled.nudge, Some(Nudge { dx: 3, dy: 2 }));
    assert!(
        matches!(&styled.body, Node::Char(character) if character.font == Font::Bold),
        "the explicit face reaches the character: {:?}",
        styled.body
    );
}

#[test]
fn a_nudged_row_puts_the_offset_on_every_item() {
    let math = Math::new(Node::row([nudged(
        Node::row([Node::variable('a'), Node::variable('b')]),
        5,
        -2,
    )]));
    let parsed = parse_bare(&write_bare(&math)).expect("the stream reads");
    let Node::Row(row) = &parsed.body else {
        panic!("expected a row");
    };
    assert_eq!(row.len(), 2);
    for (node, ch) in row.iter().zip(['a', 'b']) {
        assert!(
            matches!(node, Node::Styled(styled)
                if styled.nudge == Some(Nudge { dx: 5, dy: -2 })
                    && styled.body == Node::variable(ch)),
            "the item {ch} carries the offset: {node:?}"
        );
    }
}

#[test]
fn a_nudged_double_colon_equals_keeps_the_offset_on_both_records() {
    let math = Math::new(Node::row([nudged(
        Node::char_with('\u{2254}', Class::Rel, Font::Upright),
        6,
        1,
    )]));
    let parsed = parse_bare(&write_bare(&math)).expect("the stream reads");
    let Node::Row(row) = &parsed.body else {
        panic!("expected a row");
    };
    assert_eq!(row.len(), 2, "the character is written as two records");
    for (node, ch) in row.iter().zip([':', '=']) {
        assert!(
            matches!(node, Node::Styled(styled)
                if styled.nudge == Some(Nudge { dx: 6, dy: 1 })
                    && matches!(&styled.body, Node::Char(character) if character.ch == ch)),
            "the {ch} record carries the offset: {node:?}"
        );
    }
}

#[test]
fn a_zero_offset_writes_and_reads_as_no_offset() {
    let plain = write_bare(&Math::new(Node::row([Node::variable('x')])));
    let zero = write_bare(&Math::new(Node::row([nudged(Node::variable('x'), 0, 0)])));
    assert_eq!(plain, zero, "a zero offset leaves no trace in the stream");
    let parsed = parse_bare(&zero).expect("the stream reads");
    assert!(
        matches!(&parsed.body, Node::Row(row) if row.as_slice() == [Node::variable('x')]),
        "no wrapper comes back: {:?}",
        parsed.body
    );
}

#[test]
fn the_biased_byte_and_extended_nudge_forms_switch_at_the_range_edges() {
    let small = write_bare(&Math::new(Node::row([nudged(
        Node::variable('x'),
        -128,
        127,
    )])));
    let large = write_bare(&Math::new(Node::row([nudged(
        Node::variable('x'),
        128,
        -129,
    )])));
    assert_eq!(
        large.len(),
        small.len() + 4,
        "the extended form adds four bytes"
    );
    check(
        nudged(Node::variable('x'), -128, 127),
        "the small form edge",
    );
    check(
        nudged(Node::variable('x'), 128, -129),
        "the extended form edge",
    );
}

#[test]
fn an_offset_beyond_the_stream_range_saturates() {
    let math = Math::new(Node::row([nudged(Node::variable('x'), i32::MAX, i32::MIN)]));
    let parsed = parse_bare(&write_bare(&math)).expect("the stream reads");
    let Node::Row(row) = &parsed.body else {
        panic!("expected a row");
    };
    assert!(
        matches!(&row[0], Node::Styled(styled)
            if styled.nudge == Some(Nudge { dx: 32767, dy: -32768 })),
        "the offset is clamped to what a sixteen-bit field holds: {:?}",
        row[0]
    );
}

#[test]
fn a_nudged_pre_script_round_trips_as_one_construct() {
    let scripts = Node::Scripts(Box::new(Scripts::attach_preceding(
        Node::variable('x'),
        Some(Node::variable('i')),
        None,
    )));
    check(nudged(scripts, -2, 5), "a nudged pre-script");
}

#[test]
fn a_nudged_script_with_a_row_base_shifts_every_base_record() {
    // `{ab}^2` parses with a row for the base. A script template attaches to the record before
    // it, so the base is written as its items; every one of them must keep the offset.
    let scripts = Node::Scripts(Box::new(Scripts {
        base: Node::row([Node::variable('a'), Node::variable('b')]),
        sub: None,
        sup: Some(Node::variable('2')),
        precedes: false,
    }));
    let math = Math::new(Node::row([nudged(scripts, 3, -4)]));
    let parsed = parse_bare(&write_bare(&math)).expect("the stream reads");
    let Node::Row(row) = &parsed.body else {
        panic!("expected a row");
    };
    let offset = Some(Nudge { dx: 3, dy: -4 });
    assert!(
        matches!(&row[0], Node::Styled(styled) if styled.nudge == offset && styled.body == Node::variable('a')),
        "the first base item keeps the offset: {:?}",
        row[0]
    );
    let Node::Styled(styled) = &row[1] else {
        panic!("the second base item keeps the offset: {:?}", row[1]);
    };
    assert_eq!(styled.nudge, offset);
    let Node::Scripts(scripts) = &styled.body else {
        panic!("expected scripts, got {:?}", styled.body);
    };
    assert_eq!(scripts.base, Node::variable('b'));
    assert_eq!(scripts.sup, Some(Node::variable('2')));
}
