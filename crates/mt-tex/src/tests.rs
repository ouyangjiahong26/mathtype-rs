//! Behavioural tests: structural assertions on the parsed tree, round-trip stability of the
//! serialiser, and the error paths.

use mt_core::{
    Accent, AccentKind, BigOp, Char, Class, Delim, Fence, FenceAlign, Font, Frac, FracKind, Limits,
    LineStyle, Math, Matrix, MatrixKind, Node, Scripts, Side, Space, Sqrt, Styled, TextRun,
    VerticalAlign,
};

use crate::parse;

// The writers now carry a loss report; these tests assert the written text alone.
fn to_latex(math: &Math) -> String {
    crate::to_latex(math).into_value()
}

fn to_latex_fragment(node: &Node) -> String {
    crate::to_latex_fragment(node).into_value()
}

fn to_latex_standard(math: &Math) -> String {
    crate::to_latex_standard(math).into_value()
}

fn to_latex_standard_fragment(node: &Node) -> String {
    crate::to_latex_standard_fragment(node).into_value()
}

fn v(ch: char) -> Node {
    Node::variable(ch)
}

fn sym(ch: char, class: Class) -> Node {
    Node::symbol(ch, class)
}

fn dig(digits: &str) -> Node {
    Node::row(digits.chars().map(|ch| sym(ch, Class::Ord)))
}

fn ro(items: Vec<Node>) -> Node {
    Node::row(items)
}

fn frac(numerator: Node, denominator: Node, kind: FracKind) -> Node {
    Node::Frac(Box::new(Frac {
        num: numerator,
        den: denominator,
        kind,
        small: false,
    }))
}

/// A table with no partition lines unless `rules` asks for one on every boundary.
fn matrix(
    rows: Vec<Vec<Node>>,
    delims: Option<(Delim, Delim)>,
    kind: MatrixKind,
    align: Side,
    columns: Vec<Side>,
    rules: bool,
) -> Matrix {
    let row_count = rows.len();
    let column_count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let style = if rules {
        LineStyle::Solid
    } else {
        LineStyle::None
    };
    Matrix {
        line_spacings: vec![None; row_count],
        rows,
        delims,
        kind,
        align,
        columns,
        stack_align: VerticalAlign::Center,
        cell_align: VerticalAlign::Center,
        row_lines: vec![style; row_count + 1],
        col_lines: vec![style; column_count + 1],
    }
}

fn body(input: &str) -> Node {
    let mut math = parse(input).unwrap_or_else(|error| panic!("`{input}` failed: {error}"));
    math.body.normalize();
    math.body
}

/// Assert that `input` parses to the normalised `expected` tree.
fn check(input: &str, expected: Node) {
    let mut expected = expected;
    expected.normalize();
    assert_eq!(body(input), expected, "structure mismatch for `{input}`");
}

/// Serialise `node` (as the sole item of a row), re-parse, and assert equality; return the LaTeX.
fn assert_round_trips(node: Node) -> String {
    let math = Math::new(ro(vec![node]));
    let latex = to_latex(&math);
    let reparsed =
        parse(&latex).unwrap_or_else(|error| panic!("`{latex}` failed to re-parse: {error}"));
    let mut left = math.body.clone();
    let mut right = reparsed.body;
    left.normalize();
    right.normalize();
    assert_eq!(left, right, "round trip mismatch for `{latex}`");
    latex
}

// ------------------------------------------------------------------ structure

#[test]
fn single_variable() {
    check("a", ro(vec![v('a')]));
}

#[test]
fn binary_operator_classes() {
    check("a+b", ro(vec![v('a'), sym('+', Class::Bin), v('b')]));
    check("a=b", ro(vec![v('a'), sym('=', Class::Rel), v('b')]));
    check(
        "a(b)",
        ro(vec![
            v('a'),
            sym('(', Class::Open),
            v('b'),
            sym(')', Class::Close),
        ]),
    );
}

#[test]
fn superscript_only() {
    check(
        "x^2",
        ro(vec![Node::Scripts(Box::new(Scripts {
            base: v('x'),
            sub: None,
            sup: Some(sym('2', Class::Ord)),
            precedes: false,
        }))]),
    );
}

#[test]
fn subscript_and_superscript() {
    check(
        "x^a_b",
        ro(vec![Node::Scripts(Box::new(Scripts {
            base: v('x'),
            sub: Some(v('b')),
            sup: Some(v('a')),
            precedes: false,
        }))]),
    );
}

#[test]
fn multi_item_argument_stays_a_row() {
    check(
        "x^{a+b}",
        ro(vec![Node::Scripts(Box::new(Scripts {
            base: v('x'),
            sub: None,
            sup: Some(ro(vec![v('a'), sym('+', Class::Bin), v('b')])),
            precedes: false,
        }))]),
    );
}

#[test]
fn single_item_group_is_canonicalised_to_its_item() {
    check(
        "x^{2}",
        ro(vec![Node::Scripts(Box::new(Scripts {
            base: v('x'),
            sub: None,
            sup: Some(sym('2', Class::Ord)),
            precedes: false,
        }))]),
    );
}

#[test]
fn fraction_owns_two_slots() {
    check(
        "\\frac{a}{b}",
        ro(vec![frac(v('a'), v('b'), FracKind::Bar)]),
    );
}

#[test]
fn fraction_with_single_token_arguments() {
    check(
        "\\frac12",
        ro(vec![frac(
            sym('1', Class::Ord),
            sym('2', Class::Ord),
            FracKind::Bar,
        )]),
    );
}

#[test]
fn dfrac_is_a_display_styled_fraction() {
    check(
        "\\dfrac{a}{b}",
        ro(vec![Node::Styled(Box::new(
            Styled::new(frac(v('a'), v('b'), FracKind::Bar)).with_style(mt_core::MathStyle::Full),
        ))]),
    );
}

#[test]
fn over_splits_the_group() {
    check(
        "{a \\over b}",
        ro(vec![frac(v('a'), v('b'), FracKind::Bar)]),
    );
}

#[test]
fn square_root_slot() {
    check(
        "\\sqrt{x}",
        ro(vec![Node::Sqrt(Box::new(Sqrt {
            index: None,
            radicand: v('x'),
        }))]),
    );
}

#[test]
fn nth_root_index_slot() {
    check(
        "\\sqrt[3]{x}",
        ro(vec![Node::Sqrt(Box::new(Sqrt {
            index: Some(sym('3', Class::Ord)),
            radicand: v('x'),
        }))]),
    );
}

#[test]
fn sum_takes_limits() {
    check(
        "\\sum_{i=1}^n",
        ro(vec![Node::Big(Box::new(BigOp {
            base: sym('∑', Class::Op),
            sub: Some(ro(vec![v('i'), sym('=', Class::Rel), sym('1', Class::Ord)])),
            sup: Some(v('n')),
            limits: true,
        }))]),
    );
}

#[test]
fn integral_limits_are_sideways_by_default() {
    check(
        "\\int_0^\\infty",
        ro(vec![Node::Big(Box::new(BigOp {
            base: sym('∫', Class::Op),
            sub: Some(sym('0', Class::Ord)),
            sup: Some(sym('∞', Class::Ord)),
            limits: false,
        }))]),
    );
}

#[test]
fn explicit_limits_switches_placement() {
    check(
        "\\int\\limits_0^1",
        ro(vec![Node::Big(Box::new(BigOp {
            base: sym('∫', Class::Op),
            sub: Some(sym('0', Class::Ord)),
            sup: Some(sym('1', Class::Ord)),
            limits: true,
        }))]),
    );
    check(
        "\\sum\\nolimits_{i}",
        ro(vec![Node::Big(Box::new(BigOp {
            base: sym('∑', Class::Op),
            sub: Some(v('i')),
            sup: None,
            limits: false,
        }))]),
    );
}

#[test]
fn the_named_operator_list_is_the_writer_s_own_table() {
    let names: Vec<&str> = crate::named_operators().collect();
    for name in [
        "lim", "log", "ln", "exp", "sin", "cos", "tan", "sinh", "cosh", "tanh",
    ] {
        assert!(names.contains(&name), "{name} is missing from {names:?}");
    }
    assert!(
        names.iter().all(|name| !name.is_empty()
            && name.len() <= 15
            && name.chars().all(char::is_alphabetic)),
        "functions are alphabetic names of at most 15 characters: {names:?}"
    );
}

#[test]
fn named_operator_gets_a_text_base() {
    check(
        "\\lim_{x\\to0}",
        ro(vec![Node::Big(Box::new(BigOp {
            base: Node::Text(Box::new(TextRun {
                text: "lim".to_owned(),
                font: Font::Upright,
            })),
            sub: Some(ro(vec![v('x'), sym('→', Class::Rel), sym('0', Class::Ord)])),
            sup: None,
            limits: true,
        }))]),
    );
}

#[test]
fn left_right_builds_a_fence() {
    check(
        "\\left(x\\right)",
        ro(vec![Node::Fence(Box::new(Fence {
            align: FenceAlign::default(),
            open: Delim::Paren,
            close: Delim::Paren,
            body: v('x'),
        }))]),
    );
}

#[test]
fn missing_delimiter_side_is_none() {
    check(
        "\\left.\\frac{a}{b}\\right|",
        ro(vec![Node::Fence(Box::new(Fence {
            align: FenceAlign::default(),
            open: Delim::None,
            close: Delim::Abs,
            body: frac(v('a'), v('b'), FracKind::Bar),
        }))]),
    );
}

#[test]
fn bare_parentheses_are_plain_characters() {
    check(
        "(x)",
        ro(vec![sym('(', Class::Open), v('x'), sym(')', Class::Close)]),
    );
}

#[test]
fn big_sizing_macro_is_ignored() {
    check(
        "\\bigl(x\\bigr)",
        ro(vec![sym('(', Class::Open), v('x'), sym(')', Class::Close)]),
    );
}

#[test]
fn accents_over_and_under() {
    check(
        "\\hat{x}",
        ro(vec![Node::Accent(Box::new(Accent {
            kind: AccentKind::Hat,
            base: v('x'),
            under: false,
        }))]),
    );
    check(
        "\\vec{v}",
        ro(vec![Node::Accent(Box::new(Accent {
            kind: AccentKind::Vector,
            base: v('v'),
            under: false,
        }))]),
    );
    check(
        "\\dot{x}",
        ro(vec![Node::Accent(Box::new(Accent {
            kind: AccentKind::Dot,
            base: v('x'),
            under: false,
        }))]),
    );
    check(
        "\\underline{x}",
        ro(vec![Node::Accent(Box::new(Accent {
            kind: AccentKind::Bar,
            base: v('x'),
            under: true,
        }))]),
    );
    check(
        "\\overline{x}",
        ro(vec![Node::Accent(Box::new(Accent {
            kind: AccentKind::Bar,
            base: v('x'),
            under: false,
        }))]),
    );
    check(
        "\\overrightarrow{AB}",
        ro(vec![Node::Accent(Box::new(Accent {
            kind: AccentKind::ArrowRight,
            base: ro(vec![v('A'), v('B')]),
            under: false,
        }))]),
    );
}

#[test]
fn a_bar_accent_writes_on_the_side_it_is_drawn() {
    let over = Math::new(Node::Accent(Box::new(Accent {
        kind: AccentKind::Bar,
        base: v('x'),
        under: false,
    })));
    assert_eq!(to_latex(&over), "\\bar {x}");
    let under = Math::new(Node::Accent(Box::new(Accent {
        kind: AccentKind::Bar,
        base: v('x'),
        under: true,
    })));
    assert_eq!(to_latex(&under), "\\underline {x}");
    // The long spelling reads as the same single bar and writes as the short one.
    assert_eq!(to_latex(&parse("\\overline{x}").unwrap()), "\\bar {x}");
}

#[test]
fn an_under_accent_without_a_macro_stacks_its_mark_below() {
    // LaTeX has no under spelling for the dot groups, the tilde or the arrows, so the mark is
    // written as material stacked under the base rather than as an over accent.
    for (kind, mark) in [
        (AccentKind::Dot, "\\cdot"),
        (AccentKind::DoubleDot, "\\cdot\\cdot"),
        (AccentKind::TripleDot, "\\cdot\\cdot\\cdot"),
        (AccentKind::QuadDot, "\\cdot\\cdot\\cdot\\cdot"),
        (AccentKind::Tilde, "\\sim"),
        (AccentKind::ArrowRight, "\\rightarrow"),
        (AccentKind::ArrowLeft, "\\leftarrow"),
    ] {
        let under = Math::new(Node::Accent(Box::new(Accent {
            kind,
            base: v('x'),
            under: true,
        })));
        let latex = to_latex(&under);
        assert_eq!(latex, format!("\\underset {{{mark}}}{{x}}"), "{kind:?}");
        let read = parse(&latex).unwrap();
        let limits = match &read.body {
            Node::Limits(limits) => limits,
            Node::Row(row) => match row.as_slice() {
                [Node::Limits(limits)] => limits,
                other => panic!("{latex} 读回的该是下置材料：{other:?}"),
            },
            other => panic!("{latex} 读回的该是下置材料：{other:?}"),
        };
        assert!(limits.under.is_some(), "{latex} 的标记在下");
        assert!(limits.over.is_none(), "{latex} 的标记不在上");
    }
}

#[test]
fn a_doubled_line_writes_as_the_single_line_macro_it_has() {
    let over = Math::new(Node::Accent(Box::new(Accent {
        kind: AccentKind::Line,
        base: v('x'),
        under: false,
    })));
    assert_eq!(to_latex(&over), "\\overline {x}");
    let under = Math::new(Node::Accent(Box::new(Accent {
        kind: AccentKind::Line,
        base: v('x'),
        under: true,
    })));
    assert_eq!(to_latex(&under), "\\underline {x}");
    // LaTeX has no macro for the doubled line, so both read back as the single bar.
    assert_eq!(
        parse("\\overline{x}").unwrap().body,
        ro(vec![Node::Accent(Box::new(Accent {
            kind: AccentKind::Bar,
            base: v('x'),
            under: false,
        }))])
    );
}

#[test]
fn not_is_a_strike_accent() {
    check(
        "\\not=",
        ro(vec![Node::Accent(Box::new(Accent {
            kind: AccentKind::StrikeUp,
            base: sym('=', Class::Rel),
            under: false,
        }))]),
    );
}

#[test]
fn overset_and_underset_are_limits() {
    check(
        "\\overset{a}{b}",
        ro(vec![Node::Limits(Box::new(Limits {
            base: v('b'),
            under: None,
            over: Some(v('a')),
            align: Side::Center,
        }))]),
    );
    check(
        "\\underset{a}{b}",
        ro(vec![Node::Limits(Box::new(Limits {
            base: v('b'),
            under: Some(v('a')),
            over: None,
            align: Side::Center,
        }))]),
    );
}

#[test]
fn font_macros_style_the_body() {
    check(
        "\\mathbb{R}",
        ro(vec![Node::Styled(Box::new(
            Styled::new(v('R')).with_font(Font::DoubleStruck),
        ))]),
    );
    check(
        "\\mathbf{v}",
        ro(vec![Node::Styled(Box::new(
            Styled::new(v('v')).with_font(Font::Bold),
        ))]),
    );
}

#[test]
fn text_macro_produces_a_text_run() {
    check(
        "\\text{abc}",
        ro(vec![Node::Text(Box::new(TextRun {
            text: "abc".to_owned(),
            font: Font::Upright,
        }))]),
    );
    check(
        "\\text{if }",
        ro(vec![Node::Text(Box::new(TextRun {
            text: "if ".to_owned(),
            font: Font::Upright,
        }))]),
    );
}

#[test]
fn operatorname_is_an_op_class_styled_node() {
    check(
        "\\operatorname{foo}",
        ro(vec![Node::Styled(Box::new(
            Styled::new(Node::Text(Box::new(TextRun {
                text: "foo".to_owned(),
                font: Font::Upright,
            })))
            .with_class(Class::Op),
        ))]),
    );
}

#[test]
fn operatorname_star_takes_limits() {
    check(
        "\\operatorname*{lim}_{x}",
        ro(vec![Node::Big(Box::new(BigOp {
            base: Node::Text(Box::new(TextRun {
                text: "lim".to_owned(),
                font: Font::Upright,
            })),
            sub: Some(v('x')),
            sup: None,
            limits: true,
        }))]),
    );
}

#[test]
fn binomial_is_a_delimited_rule_less_fraction() {
    check(
        "\\binom{n}{k}",
        ro(vec![Node::Fence(Box::new(Fence {
            align: FenceAlign::default(),
            open: Delim::Paren,
            close: Delim::Paren,
            body: frac(v('n'), v('k'), FracKind::NoBar),
        }))]),
    );
}

#[test]
fn style_switch_wraps_the_row() {
    check(
        "\\displaystyle \\frac12",
        ro(vec![Node::Styled(Box::new(
            Styled::new(frac(
                sym('1', Class::Ord),
                sym('2', Class::Ord),
                FracKind::Bar,
            ))
            .with_style(mt_core::MathStyle::Full),
        ))]),
    );
}

#[test]
fn spacing_macros_map_to_spaces() {
    check("\\,", ro(vec![Node::Space(Space::Thin)]));
    check("\\:", ro(vec![Node::Space(Space::Medium)]));
    check("\\;", ro(vec![Node::Space(Space::Thick)]));
    check("\\!", ro(vec![Node::Space(Space::NegativeThin)]));
    check("\\quad", ro(vec![Node::Space(Space::Quad)]));
    check("\\qquad", ro(vec![Node::Space(Space::DoubleQuad)]));
    check("\\ ", ro(vec![Node::Space(Space::Sixteenth)]));
    check("\\hspace{2em}", ro(vec![Node::Space(Space::DoubleQuad)]));
}

#[test]
fn escaped_braces_are_delimiter_characters() {
    check(
        "\\{x\\}",
        ro(vec![sym('{', Class::Open), v('x'), sym('}', Class::Close)]),
    );
}

#[test]
fn greek_and_symbols_carry_their_classes() {
    check(
        "\\alpha",
        ro(vec![Node::char_with('α', Class::Ord, Font::Italic)]),
    );
    check("\\Gamma", ro(vec![sym('Γ', Class::Ord)]));
    check("\\leq", ro(vec![sym('≤', Class::Rel)]));
    check("\\times", ro(vec![sym('×', Class::Bin)]));
    check("\\infty", ro(vec![sym('∞', Class::Ord)]));
}

#[test]
fn the_two_phi_macros_take_the_characters_latex_names() {
    // \phi is the straight phi and \varphi the loopy one, the shapes the Symbol face draws at
    // 0x66 and 0x6A.
    check(
        "\\phi",
        ro(vec![Node::char_with('\u{03D5}', Class::Ord, Font::Italic)]),
    );
    check(
        "\\varphi",
        ro(vec![Node::char_with('\u{03C6}', Class::Ord, Font::Italic)]),
    );
    assert_eq!(to_latex(&parse("\\phi").unwrap()), "\\phi ");
    assert_eq!(to_latex(&parse("\\varphi").unwrap()), "\\varphi ");
}

#[test]
fn pmatrix_becomes_a_fenced_matrix() {
    check(
        "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
        ro(vec![Node::Matrix(Box::new(matrix(
            vec![vec![v('a'), v('b')], vec![v('c'), v('d')]],
            Some((Delim::Paren, Delim::Paren)),
            MatrixKind::Matrix,
            Side::Center,
            Vec::new(),
            false,
        )))]),
    );
}

#[test]
fn a_delimited_pile_keeps_its_delimiters() {
    let math = Math::new(Node::Matrix(Box::new(matrix(
        vec![vec![v('a')], vec![v('b')]],
        Some((Delim::Bracket, Delim::Bracket)),
        MatrixKind::Pile,
        Side::Center,
        Vec::new(),
        false,
    ))));
    assert_eq!(
        to_latex(&math),
        "\\left[\\begin{gathered}a \\\\ b\\end{gathered}\\right]"
    );
}

#[test]
fn a_delimited_pile_falls_back_to_symbols_in_standard_latex() {
    let math = Math::new(Node::Matrix(Box::new(matrix(
        vec![vec![v('a')], vec![v('b')]],
        Some((Delim::Arrow, Delim::Arrow)),
        MatrixKind::Pile,
        Side::Center,
        Vec::new(),
        false,
    ))));
    let latex = to_latex_standard(&math);
    assert!(!latex.contains("\\left"), "{latex}");
    assert!(!latex.contains("\\right\\rightarrow"), "{latex}");
    assert!(latex.contains("\\rightarrow"), "{latex}");
    assert!(latex.contains("\\begin{gathered}"), "{latex}");
}

#[test]
fn a_mixed_symbol_fence_keeps_both_sides_as_symbols() {
    let math = Math::new(Node::Matrix(Box::new(matrix(
        vec![vec![v('a')], vec![v('b')]],
        Some((Delim::Paren, Delim::Arrow)),
        MatrixKind::Pile,
        Side::Center,
        Vec::new(),
        false,
    ))));
    let latex = to_latex_standard(&math);
    assert!(latex.starts_with('('), "{latex}");
    assert!(!latex.contains("\\left"), "{latex}");
    assert!(!latex.contains("\\right\\rightarrow"), "{latex}");
    assert!(latex.contains("\\rightarrow"), "{latex}");
}

#[test]
fn cases_use_a_left_brace() {
    check(
        "\\begin{cases} a & b \\end{cases}",
        ro(vec![Node::Matrix(Box::new(matrix(
            vec![vec![v('a'), v('b')]],
            Some((Delim::Brace, Delim::None)),
            MatrixKind::Cases,
            Side::Left,
            vec![Side::Left, Side::Left],
            false,
        )))]),
    );
}

#[test]
fn array_honours_the_column_spec() {
    check(
        "\\begin{array}{cc} a & b \\end{array}",
        ro(vec![Node::Matrix(Box::new(matrix(
            vec![vec![v('a'), v('b')]],
            None,
            MatrixKind::Array,
            Side::Center,
            vec![Side::Center, Side::Center],
            true,
        )))]),
    );
}

#[test]
fn aligned_marks_alignment_points() {
    check(
        "\\begin{aligned} a &= b \\end{aligned}",
        ro(vec![Node::Matrix(Box::new(matrix(
            vec![vec![ro(vec![
                v('a'),
                Node::Align,
                sym('=', Class::Rel),
                v('b'),
            ])]],
            None,
            MatrixKind::Aligned,
            Side::Center,
            Vec::new(),
            false,
        )))]),
    );
}

#[test]
fn gathered_is_a_pile() {
    check(
        "\\begin{gathered} a \\\\ b \\end{gathered}",
        ro(vec![Node::Matrix(Box::new(matrix(
            vec![vec![v('a')], vec![v('b')]],
            None,
            MatrixKind::Pile,
            Side::Center,
            Vec::new(),
            false,
        )))]),
    );
}

#[test]
fn substack_is_a_pile() {
    check(
        "\\substack{a \\\\ b}",
        ro(vec![Node::Matrix(Box::new(matrix(
            vec![vec![v('a')], vec![v('b')]],
            None,
            MatrixKind::Pile,
            Side::Center,
            Vec::new(),
            false,
        )))]),
    );
}

#[test]
fn wrappers_are_stripped() {
    assert_eq!(parse("$x$").unwrap(), parse("x").unwrap());
    assert_eq!(parse("$$x$$").unwrap(), parse("x").unwrap());
    assert_eq!(parse("\\(x\\)").unwrap(), parse("x").unwrap());
    assert_eq!(parse("\\[x\\]").unwrap(), parse("x").unwrap());
}

// ---------------------------------------------------- non-canonical tree shapes

#[test]
fn bare_char_fraction_arguments_are_braced() {
    let node = frac(v('a'), v('b'), FracKind::Bar);
    assert_eq!(assert_round_trips(node), "\\frac{a}{b}");
}

#[test]
fn bare_scripts_radicand_is_braced() {
    let radicand = Node::Scripts(Box::new(Scripts {
        base: v('x'),
        sub: Some(v('i')),
        sup: Some(sym('2', Class::Ord)),
        precedes: false,
    }));
    let node = Node::Sqrt(Box::new(Sqrt {
        index: None,
        radicand,
    }));
    assert_eq!(assert_round_trips(node), "\\sqrt{x_i^2}");
}

#[test]
fn bare_char_script_base_round_trips() {
    let node = Node::Scripts(Box::new(Scripts {
        base: v('x'),
        sub: Some(v('i')),
        sup: Some(sym('2', Class::Ord)),
        precedes: false,
    }));
    assert_eq!(assert_round_trips(node), "x_i^2");
}

#[test]
fn bare_char_matrix_cell_and_fence_body_round_trip() {
    let table = Node::Matrix(Box::new(matrix(
        vec![vec![v('a'), v('b')]],
        Some((Delim::Paren, Delim::Paren)),
        MatrixKind::Matrix,
        Side::Center,
        Vec::new(),
        false,
    )));
    assert_eq!(
        assert_round_trips(table),
        "\\begin{pmatrix}a & b\\end{pmatrix}"
    );

    let fence = Node::Fence(Box::new(Fence {
        align: FenceAlign::default(),
        open: Delim::Paren,
        close: Delim::Paren,
        body: v('x'),
    }));
    assert_eq!(assert_round_trips(fence), "\\left(x\\right)");
}

#[test]
fn bare_char_sqrt_index_round_trips() {
    let node = Node::Sqrt(Box::new(Sqrt {
        index: Some(sym('3', Class::Ord)),
        radicand: v('x'),
    }));
    assert_eq!(assert_round_trips(node), "\\sqrt[3]{x}");
}

#[test]
fn omml_codec_pipeline_output() {
    // A tree in the canonical form mt-omml produces: single-item slots are the bare item.
    let math = parse("\\frac{a}{b}+\\sqrt{x_i^2}").unwrap();
    assert!(
        matches!(math.body.slot(0), Some(Node::Frac(_))),
        "first term should be a fraction"
    );
    assert_eq!(to_latex(&math), "\\frac{a}{b}+\\sqrt{x_i^2}");
}

// -------------------------------------------------------- round-trip regressions

#[test]
fn nested_scripts_round_trip() {
    // A self-scripted argument must be braced, otherwise `a^{b^c}` serialises to `a^b^c`.
    assert_eq!(to_latex(&parse("a^{b^c}").unwrap()), "a^{b^c}");
    assert_eq!(to_latex(&parse("a_{b_c}").unwrap()), "a_{b_c}");

    let nested = Node::Scripts(Box::new(Scripts {
        base: v('a'),
        sub: None,
        sup: Some(Node::Scripts(Box::new(Scripts {
            base: v('b'),
            sub: None,
            sup: Some(v('c')),
            precedes: false,
        }))),
        precedes: false,
    }));
    assert_eq!(assert_round_trips(nested), "a^{b^c}");
}

#[test]
fn escaped_characters_round_trip() {
    for ch in ['%', '#', '&', '$', '_', '^', '~'] {
        let latex = assert_round_trips(sym(ch, Class::Ord));
        assert_eq!(latex, format!("\\{ch}"));
    }
}

#[test]
fn literal_backslash_round_trips() {
    // `\\` is a row separator, so a literal backslash is written `\backslash`.
    assert_eq!(assert_round_trips(sym('\\', Class::Ord)), "\\backslash");
}

#[test]
fn backslash_inside_a_matrix_cell_survives() {
    let table = Node::Matrix(Box::new(matrix(
        vec![vec![sym('\\', Class::Ord), v('a')]],
        None,
        MatrixKind::Matrix,
        Side::Center,
        Vec::new(),
        false,
    )));
    let latex = assert_round_trips(table);
    assert!(
        !latex.contains("\\\\"),
        "a literal backslash must not become a row separator: {latex}"
    );
}

#[test]
fn every_face_with_a_control_word_round_trips() {
    let faces = [
        Font::DoubleStruck,
        Font::Script,
        Font::BoldScript,
        Font::Fraktur,
        Font::BoldFraktur,
        Font::Bold,
        Font::Italic,
        Font::BoldItalic,
        Font::Upright,
        Font::SansSerif,
        Font::SansSerifBold,
        Font::SansSerifItalic,
        Font::SansSerifBoldItalic,
        Font::Monospace,
        Font::Symbol,
        Font::Extra,
    ];
    for font in faces {
        let node = Node::Styled(Box::new(Styled::new(v('A')).with_font(font)));
        assert_round_trips(node);
    }
}

#[test]
fn the_faces_an_equation_stream_names_read_back_as_their_style() {
    // The four Euclid styles keep their weight and slant in both flavors, and the three faces
    // without either read a letter back as the default italic and a symbol as the upright face.
    // The face itself has no control word, which is the lossy mapping the module documents.
    for to_text in [to_latex, to_latex_standard] {
        for (font, letter, symbol) in [
            (Font::Euclid, Font::Upright, Font::Upright),
            (Font::EuclidItalic, Font::Italic, Font::Italic),
            (Font::EuclidBold, Font::Bold, Font::Bold),
            (Font::EuclidBoldItalic, Font::BoldItalic, Font::BoldItalic),
            (Font::Fences, Font::Italic, Font::Upright),
            (Font::EuclidSymbol, Font::Italic, Font::Upright),
            (Font::EuclidSymbolItalic, Font::Italic, Font::Upright),
            (Font::EuclidSymbolBold, Font::Italic, Font::Upright),
            (Font::EuclidSymbolBoldItalic, Font::Italic, Font::Upright),
            (Font::EuclidExtra, Font::Italic, Font::Upright),
            (Font::EuclidExtraBold, Font::Italic, Font::Upright),
        ] {
            for (ch, expected) in [('a', letter), ('+', symbol)] {
                let latex = to_text(&Math::new(Node::char_with(ch, Class::Ord, font)));
                let back =
                    parse(&latex).unwrap_or_else(|error| panic!("`{latex}` failed: {error}"));
                let mut body = back.body;
                body.normalize();
                let font_back = written_font(&body);
                assert_eq!(
                    font_back,
                    Some(expected),
                    "{ch} in {font:?} read back as {font_back:?} from `{latex}`"
                );
            }
        }
    }
}

/// The face a read-back tree wraps its characters in: the outermost styled wrapper that names
/// one, since a macro the writer emitted wraps the character rather than replacing it.
fn written_font(node: &Node) -> Option<Font> {
    match node {
        Node::Styled(styled) => styled.font.or_else(|| written_font(&styled.body)),
        Node::Row(items) => items.iter().find_map(written_font),
        Node::Char(character) => Some(character.font),
        _ => None,
    }
}

#[test]
fn bold_script_font_round_trips() {
    let node = Node::Styled(Box::new(Styled::new(v('g')).with_font(Font::BoldScript)));
    assert_eq!(assert_round_trips(node), "\\mathbfcal{g}");
}

#[test]
fn arrow_delimiter_round_trips() {
    let fence = Node::Fence(Box::new(Fence {
        align: FenceAlign::default(),
        open: Delim::Arrow,
        close: Delim::Arrow,
        body: v('x'),
    }));
    assert_eq!(assert_round_trips(fence), "\\left→x\\right→");

    // Arrow and Angle are distinct even though the model draws them alike.
    let mixed = Node::Fence(Box::new(Fence {
        align: FenceAlign::default(),
        open: Delim::Arrow,
        close: Delim::Angle,
        body: v('x'),
    }));
    let latex = assert_round_trips(mixed);
    assert!(
        latex.starts_with("\\left→x\\right\\rangle"),
        "unexpected `{latex}`"
    );
}

// ---------------------------------------------------------------- round trips

const CORPUS: &[&str] = &[
    "x",
    "a+b-c",
    "x^2",
    "x^a_b",
    "x^{a+b}",
    "x_1^2",
    "a^{b^c}",
    "a_{b_c}",
    "x^{a^{b}}",
    "{}",
    "a^{}",
    "{}^a",
    "\\%",
    "\\#",
    "\\&",
    "\\$",
    "\\_",
    "\\^",
    "\\~",
    "\\backslash",
    "50\\%",
    "\\#1",
    "\\frac{a}{b}",
    "\\frac12",
    "\\frac{a+b}{c}",
    "\\dfrac{a}{b}",
    "\\tfrac{a}{b}",
    "\\cfrac{a}{b}",
    "{a \\over b}",
    "\\sqrt{x}",
    "\\sqrt[3]{x}",
    "\\sqrt[n+1]{x}",
    "\\sum_{i=1}^n",
    "\\int_0^\\infty",
    "\\lim_{x\\to0}",
    "\\int\\limits_0^1",
    "\\sum\\nolimits_{i}",
    "\\prod_{k=1}^{n}",
    "\\log_2 x",
    "\\left(x\\right)",
    "\\left[\\frac{a}{b}\\right]",
    "\\left\\{\\begin{matrix}a\\end{matrix}\\right\\}",
    "\\left.\\frac{a}{b}\\right|",
    "\\left\\langle x \\right\\rangle",
    "\\left→x\\right→",
    "\\left\\lfloor x \\right\\rfloor",
    "\\bigl(x\\bigr)",
    "(x)",
    "\\hat{x}",
    "\\widehat{abc}",
    "\\bar{x}",
    "\\overline{abc}",
    "\\underline{abc}",
    "\\vec{v}",
    "\\dot{x}",
    "\\ddot{x}",
    "\\dddot{x}",
    "\\tilde{x}",
    "\\widetilde{abc}",
    "\\check{x}",
    "\\breve{x}",
    "\\acute{x}",
    "\\grave{x}",
    "\\mathring{x}",
    "\\overbrace{a+b}",
    "\\underbrace{a+b}",
    "\\overrightarrow{AB}",
    "\\overleftarrow{AB}",
    "\\overleftrightarrow{AB}",
    "\\not=",
    "\\overset{a}{b}",
    "\\underset{a}{b}",
    "\\stackrel{a}{b}",
    "\\mathbb{R}",
    "\\mathcal{L}",
    "\\mathfrak{g}",
    "\\mathbfcal{F}",
    "\\mathbffrak{g}",
    "\\mathbf{v}",
    "\\mathit{x}",
    "\\mathrm{d}",
    "\\mathsf{A}",
    "\\mathsfbf{A}",
    "\\mathsfit{A}",
    "\\mathsfbfit{A}",
    "\\mathtt{x}",
    "\\mathsymbol{x}",
    "\\mathextra{x}",
    "\\boldsymbol{\\alpha}",
    "\\bm{v}",
    "\\operatorname{foo}",
    "\\operatorname*{lim}_x",
    "\\displaystyle \\frac12",
    "\\textstyle x",
    "\\scriptstyle x",
    "\\scriptscriptstyle x",
    "\\text{hello world}",
    "\\textrm{abc}",
    "\\textnormal{abc}",
    "\\textbf{abc}",
    "\\text{escaped \\{brace\\}}",
    "\\geq",
    "\\alpha\\beta\\Gamma\\Delta",
    "\\pm\\mp\\times\\div\\cdot",
    "\\leq\\geq\\neq\\approx\\equiv",
    "\\subset\\subseteq\\in\\notin\\ni",
    "\\forall\\exists\\emptyset\\angle\\perp",
    "\\to\\rightarrow\\leftarrow\\leftrightarrow\\Rightarrow",
    "\\mapsto\\uparrow\\downarrow\\ldots\\cdots\\vdots\\ddots",
    "\\aleph\\hbar\\ell\\Re\\Im\\prime\\degree",
    "\\sum\\prod\\coprod\\int\\iint\\iiint\\oint",
    "\\bigcup\\bigcap\\bigvee\\bigwedge",
    "\\lim\\max\\min\\sup\\inf\\det\\gcd",
    "\\log\\ln\\exp\\sin\\cos\\tan\\cot\\sec\\csc\\arcsin\\arccos\\arctan\\sinh\\cosh\\tanh",
    "\\binom{n}{k}",
    "\\genfrac{(}{)}{0pt}{}{a}{b}",
    "\\genfrac{}{}{}{}{a}{b}",
    "\\{x\\}",
    "\\|x\\|",
    "\\langle x \\rangle",
    "\\lfloor x \\rfloor",
    "\\lceil x \\rceil",
    "a\\,b\\:c\\;d\\!e",
    "\\quad x\\qquad y",
    "\\hspace{1em}",
    "\\[?\\]",
    "\\begin{matrix} a & b \\\\ c & d \\end{matrix}",
    "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
    "\\begin{bmatrix} a & b \\end{bmatrix}",
    "\\begin{Bmatrix} a \\end{Bmatrix}",
    "\\begin{vmatrix} a \\end{vmatrix}",
    "\\begin{Vmatrix} a \\end{Vmatrix}",
    "\\begin{cases} a & b \\\\ c & d \\end{cases}",
    "\\begin{array}{lcr} a & b & c \\end{array}",
    "\\begin{aligned} a &= b \\\\ c &= d \\end{aligned}",
    "\\begin{gathered} a \\\\ b \\end{gathered}",
    "\\begin{smallmatrix} a & b \\end{smallmatrix}",
    "\\substack{a \\\\ b}",
    "\\frac{a}{b}+\\sqrt{x_i^2}",
    "\\sum_{F}\\alpha",
];

#[test]
fn corpus_round_trips() {
    for input in CORPUS {
        let math =
            parse(input).unwrap_or_else(|error| panic!("`{input}` failed to parse: {error}"));
        let latex = to_latex(&math);
        let reparsed = parse(&latex)
            .unwrap_or_else(|error| panic!("`{input}` -> `{latex}` failed to re-parse: {error}"));
        let mut left = math;
        let mut right = reparsed;
        left.body.normalize();
        right.body.normalize();
        assert_eq!(
            left, right,
            "round trip mismatch for `{input}` (serialised as `{latex}`)"
        );
    }
}

#[test]
fn corpus_is_large_enough() {
    assert!(
        CORPUS.len() >= 40,
        "corpus only has {} entries",
        CORPUS.len()
    );
}

#[test]
fn fragment_serialises_a_node() {
    let math = parse("\\alpha+\\beta").unwrap();
    let fragment = to_latex_fragment(&math.body);
    let mut expected = math.body.clone();
    expected.normalize();
    let mut actual = parse(&fragment).unwrap().body;
    actual.normalize();
    assert_eq!(actual, expected);
    assert!(
        fragment.contains("\\alpha") && fragment.contains("\\beta"),
        "fragment was `{fragment}`"
    );
}

#[test]
fn digit_run_parses_to_ordinary_characters() {
    assert_eq!(body("12"), dig("12"));
    assert_eq!(
        body("\\frac12"),
        ro(vec![frac(
            sym('1', Class::Ord),
            sym('2', Class::Ord),
            FracKind::Bar
        )])
    );
}

// --------------------------------------------------------------------- errors

#[test]
fn unbalanced_group_is_an_error() {
    let error = parse("{a").unwrap_err();
    assert!(
        error.message.contains("unclosed"),
        "unexpected message: {error}"
    );
}

#[test]
fn dangling_superscript_is_an_error() {
    let error = parse("x^").unwrap_err();
    assert!(
        error.message.contains("end of input"),
        "unexpected message: {error}"
    );
}

#[test]
fn unknown_macro_reports_its_offset() {
    let error = parse("a\\foo").unwrap_err();
    assert!(
        error.message.contains("\\foo"),
        "unexpected message: {error}"
    );
    assert_eq!(error.offset, 1);
}

#[test]
fn left_without_right_is_an_error() {
    let error = parse("\\left( x").unwrap_err();
    assert!(
        error.message.contains("\\right"),
        "unexpected message: {error}"
    );
}

#[test]
fn unknown_environment_is_an_error() {
    let error = parse("\\begin{foo} x \\end{foo}").unwrap_err();
    assert!(
        error.message.contains("unknown environment"),
        "unexpected message: {error}"
    );
}

#[test]
fn malformed_hspace_is_an_error() {
    assert!(parse("\\hspace{x}").is_err());
    assert!(parse("\\hspace{1furlong}").is_err());
    assert!(parse("\\hspace").is_err());
}

#[test]
fn mismatched_end_is_an_error() {
    let error = parse("\\begin{matrix} a \\end{pmatrix}").unwrap_err();
    assert!(
        error.message.contains("does not match"),
        "unexpected message: {error}"
    );
}

#[test]
fn newcommand_is_rejected() {
    assert!(parse("\\newcommand{\\x}{1}").is_err());
}

// ------------------------------------------------------------------ nesting limit

#[test]
fn deeply_nested_input_is_rejected_not_crashed() {
    for input in [
        "{".repeat(129),
        format!("{0}{1}{0}", "{".repeat(129), "x"),
        format!("{}x", "\\left(".repeat(129)),
        format!("\\frac{}{{b}}", "\\frac{a}".repeat(129)),
    ] {
        let error = match parse(&input) {
            Ok(_) => panic!(
                "deeply nested input parsed: {}",
                input.chars().take(24).collect::<String>()
            ),
            Err(error) => error,
        };
        assert!(
            error.message.contains("nests deeper"),
            "unexpected error for {}: {error}",
            input.chars().take(24).collect::<String>()
        );
    }
    // Just inside the limit the parser still reports the real syntax error, not the depth gate.
    let error = parse(&"{".repeat(64)).unwrap_err();
    assert!(
        error.message.contains("unclosed"),
        "unexpected message: {error}"
    );
}

// ------------------------------------------------------------------ font and class round trips

#[test]
fn forced_font_characters_keep_their_face() {
    // What the MathML reader produces for `<mi mathvariant="bold">a</mi>`: the face rides on
    // the character itself. Writing it wraps the character in the font macro, and re-parsing
    // keeps the face.
    for font in [
        Font::Bold,
        Font::DoubleStruck,
        Font::Monospace,
        Font::SansSerifItalic,
    ] {
        let node = Node::Char(Char::new('a', Class::Ord, font));
        let latex = to_latex_fragment(&node);
        assert!(
            latex.starts_with('\\'),
            "forced font `{font:?}` must be spelled with a macro, got `{latex}`"
        );
        let reparsed = parse(&latex).unwrap_or_else(|error| panic!("`{latex}` failed: {error}"));
        assert!(
            fragment_has_font(reparsed.body, font),
            "font `{font:?}` lost in `{latex}`"
        );
    }
    // Default face writes directly with no macro.
    assert_eq!(to_latex_fragment(&v('x')), "x");
}

/// Whether the node, or a single-item font wrapper inside it, carries `font`.
fn fragment_has_font(node: Node, font: Font) -> bool {
    match node {
        Node::Char(ch) => ch.font == font,
        Node::Styled(styled) => styled.font == Some(font) || fragment_has_font(styled.body, font),
        Node::Row(row) => row.into_iter().any(|item| fragment_has_font(item, font)),
        _ => false,
    }
}

#[test]
fn forced_class_characters_keep_their_class() {
    // What the MathML reader produces for `<mo class="mt-class-bin">x</mo>`.
    let node = Node::Char(Char::new('x', Class::Bin, Font::Italic));
    let latex = to_latex_fragment(&node);
    // `push_macro` writes a separating space after a control word; the parser skips it.
    assert_eq!(latex, "\\mathbin {x}");
    assert_eq!(
        body(&latex),
        ro(vec![Node::Char(Char::new('x', Class::Bin, Font::Italic))])
    );
    // A forced class on a symbol written as a macro wraps the macro.
    let node = Node::Char(Char::new('→', Class::Ord, Font::Upright));
    let latex = to_latex_fragment(&node);
    assert!(latex.starts_with("\\mathord"), "{latex}");
    assert_eq!(body(&latex), ro(vec![sym('→', Class::Ord)]));
    // Natural classes write directly.
    assert_eq!(to_latex_fragment(&sym('+', Class::Bin)), "+");
    // Class macros parse onto single characters and larger bodies alike.
    assert_eq!(
        body("\\mathrel{ab}"),
        ro(vec![Node::Styled(Box::new(
            Styled::new(ro(vec![v('a'), v('b')])).with_class(Class::Rel),
        ))])
    );
}

#[test]
fn styled_bodies_keep_their_class() {
    // `\mathbin{\mathbf{x}}`: the class macro must scope the font wrapper, not be dropped by it.
    assert_round_trips(Node::Styled(Box::new(
        Styled::new(Node::Styled(Box::new(
            Styled::new(v('x')).with_font(Font::Bold),
        )))
        .with_class(Class::Bin),
    )));
    // `\mathbin{x^2}`: same for a template body.
    assert_round_trips(Node::Styled(Box::new(
        Styled::new(Node::Scripts(Box::new(Scripts {
            base: v('x'),
            sub: None,
            sup: Some(sym('2', Class::Ord)),
            precedes: false,
        })))
        .with_class(Class::Bin),
    )));
}

// ------------------------------------------------------------------ lossy output spells parseably

#[test]
fn align_writes_parseably_in_its_contexts() {
    // Top level: no parseable spelling for an alignment point, so a placeholder space.
    let latex = to_latex_fragment(&Node::Align);
    assert_eq!(latex, "\\;");
    assert_eq!(body(&latex), ro(vec![Node::Space(Space::Thick)]));
    // Inside an `aligned` cell the alignment point round trips.
    let table = matrix(
        vec![vec![ro(vec![v('a'), Node::Align, v('b')])]],
        None,
        MatrixKind::Aligned,
        Side::Center,
        Vec::new(),
        false,
    );
    assert_round_trips(Node::Matrix(Box::new(table)));
}

#[test]
fn error_nodes_write_escaped_text() {
    let node = Node::Error("a & b {c}".to_owned());
    let latex = to_latex_fragment(&node);
    assert_eq!(latex, "\\text{a \\& b \\{c\\}}");
    // The output parses; the error nature is dropped (documented exception).
    assert_eq!(
        body(&latex),
        ro(vec![Node::Text(Box::new(TextRun {
            text: "a & b {c}".to_owned(),
            font: Font::Upright,
        }))])
    );
}

// ------------------------------------------------------------------ standard LaTeX output

#[test]
fn standard_output_unwraps_symbol_faces() {
    let math = parse("\\mathsymbol{\\delta}+\\mathextra{\\ell}").unwrap();
    assert_eq!(to_latex_standard(&math), "\\delta +\\ell ");
}

#[test]
fn standard_maps_private_use_script_letters() {
    for (glyph, expected) in [
        ('\u{f102}', "\\mathcal{C}"),
        ('\u{f113}', "\\mathcal{T}"),
        ('\u{f116}', "\\mathcal{W}"),
        ('\u{f103}', "\\mathcal{D}"),
        ('\u{f11a}', "\\mathcal{a}"),
    ] {
        let node = Node::Char(Char::new(glyph, Class::Ord, Font::Upright));
        assert_eq!(to_latex_standard_fragment(&node), expected, "{glyph:?}");
    }
}

#[test]
fn standard_writes_omicron_as_the_latin_letter() {
    let math = parse("\\omicron").unwrap();
    assert_eq!(to_latex(&math), "\\omicron ");
    assert_eq!(to_latex_standard(&math), "o");
}

#[test]
fn standard_writes_coloneqq_as_the_colon_and_equals() {
    // mathtools defines \coloneqq, the standard packages do not, so the standard flavor writes
    // the two characters the relation spells.
    let math = parse("a \\coloneqq b").unwrap();
    assert_eq!(to_latex(&math), "a\\coloneqq b");
    assert_eq!(to_latex_standard(&math), "a\\mathrel{:=}b");
}

#[test]
fn proper_inclusion_relations_use_their_macros() {
    for (name, ch) in [
        ("subsetneq", '\u{228A}'),
        ("supsetneq", '\u{228B}'),
        ("subsetneqq", '\u{2ACB}'),
        ("supsetneqq", '\u{2ACC}'),
    ] {
        let input = format!("A \\{name} B");
        check(&input, ro(vec![v('A'), sym(ch, Class::Rel), v('B')]));
        let math = parse(&input).unwrap();
        assert_eq!(to_latex(&math), format!("A\\{name} B"));
        assert_eq!(to_latex_standard(&math), format!("A\\{name} B"));
    }
}

#[test]
fn standard_writes_slashed_fractions_inline() {
    let no_bar = parse("\\genfrac{}{}{}{}{T}{2}").unwrap();
    assert_eq!(to_latex_standard(&no_bar), "T/2");

    let slash = Math::new(frac(v('T'), sym('2', Class::Ord), FracKind::Slash));
    assert_eq!(to_latex_standard(&slash), "T/2");

    let linear = Math::new(frac(v('a'), v('b'), FracKind::Linear));
    assert_eq!(to_latex_standard(&linear), "a/b");

    let bar = parse("\\frac{T}{2}").unwrap();
    assert_eq!(to_latex_standard(&bar), "\\frac{T}{2}");

    let binomial = parse("\\binom{n}{k}").unwrap();
    assert_eq!(to_latex_standard(&binomial), "\\binom{n}{k}");
}

#[test]
fn standard_piles_use_an_environment_that_accepts_every_cell() {
    let multi = parse("\\begin{gathered} a & b \\\\ c & d \\end{gathered}").unwrap();
    let latex = to_latex_standard(&multi);
    assert!(latex.starts_with("\\begin{matrix}"), "{latex}");
    assert!(latex.contains("a & b"), "{latex}");
    assert!(!latex.contains("gathered"), "{latex}");

    let single = parse("\\begin{gathered} a \\\\ b \\end{gathered}").unwrap();
    assert_eq!(
        to_latex_standard(&single),
        "\\begin{gathered}a \\\\ b\\end{gathered}"
    );

    let nested =
        parse("\\begin{gathered} \\begin{matrix} a & b \\end{matrix} \\end{gathered}").unwrap();
    let latex = to_latex_standard(&nested);
    assert!(latex.starts_with("\\begin{gathered}"), "{latex}");
    assert!(
        latex.contains("\\begin{matrix}a & b\\end{matrix}"),
        "{latex}"
    );
}

#[test]
fn standard_promotes_scripted_set_operators() {
    let union = parse("\\cup _{c\\in J}").unwrap();
    assert_eq!(to_latex_standard(&union), "\\bigcup_{c\\in J}");

    let intersection = parse("\\cap_{i}").unwrap();
    assert_eq!(to_latex_standard(&intersection), "\\bigcap_i");

    let bare = parse("A\\cup B").unwrap();
    assert_eq!(to_latex_standard(&bare), "A\\cup B");
}

/// Macros the standard flavor may write. Each one is defined by the LaTeX kernel, amsmath or
/// amssymb. A new macro in the output must be added here deliberately, after checking that the
/// standard packages define it.
const STANDARD_MACROS: &[&str] = &[
    // structures
    "begin",
    "end",
    "frac",
    "dfrac",
    "tfrac",
    "sqrt",
    "binom",
    "left",
    "right",
    "overset",
    "underset",
    "overleftrightarrow",
    "limits",
    "nolimits",
    "operatorname",
    "text",
    "textbf",
    "textit",
    "texttt",
    "textsf",
    "displaystyle",
    "textstyle",
    "scriptstyle",
    "scriptscriptstyle",
    "backslash",
    "hspace",
    "textasciicircum",
    "textasciitilde",
    // classes
    "mathord",
    "mathbin",
    "mathrel",
    "mathopen",
    "mathclose",
    "mathpunct",
    // fonts
    "mathbb",
    "mathcal",
    "mathfrak",
    "boldsymbol",
    "mathbf",
    "mathit",
    "mathrm",
    "mathsf",
    "mathtt",
    // big operators
    "sum",
    "prod",
    "coprod",
    "bigcup",
    "bigcap",
    "bigvee",
    "bigwedge",
    "bigoplus",
    "bigotimes",
    "bigodot",
    "biguplus",
    "bigsqcup",
    "int",
    "iint",
    "iiint",
    "oint",
    // accents
    "hat",
    "widehat",
    "tilde",
    "widetilde",
    "bar",
    "vec",
    "dot",
    "ddot",
    "dddot",
    "breve",
    "check",
    "acute",
    "grave",
    "mathring",
    "underline",
    "overline",
    "overbrace",
    "underbrace",
    "overrightarrow",
    "overleftarrow",
    "not",
    "circ",
    // spacing
    "quad",
    "qquad",
    // named operators
    "lim",
    "max",
    "min",
    "sup",
    "inf",
    "det",
    "gcd",
    "limsup",
    "liminf",
    "log",
    "ln",
    "exp",
    "sin",
    "cos",
    "tan",
    "cot",
    "sec",
    "csc",
    "arcsin",
    "arccos",
    "arctan",
    "sinh",
    "cosh",
    "tanh",
    // greek
    "alpha",
    "beta",
    "gamma",
    "delta",
    "epsilon",
    "varepsilon",
    "zeta",
    "eta",
    "theta",
    "vartheta",
    "iota",
    "kappa",
    "varkappa",
    "lambda",
    "mu",
    "nu",
    "xi",
    "pi",
    "varpi",
    "rho",
    "varrho",
    "sigma",
    "varsigma",
    "tau",
    "upsilon",
    "phi",
    "varphi",
    "chi",
    "psi",
    "omega",
    "Gamma",
    "Delta",
    "Theta",
    "Lambda",
    "Xi",
    "Pi",
    "Sigma",
    "Upsilon",
    "Phi",
    "Psi",
    "Omega",
    // ordinary symbols
    "infty",
    "partial",
    "nabla",
    "forall",
    "exists",
    "nexists",
    "emptyset",
    "varnothing",
    "angle",
    "aleph",
    "hbar",
    "ell",
    "Re",
    "Im",
    "prime",
    "ldots",
    "cdots",
    "vdots",
    "ddots",
    // binary operators and relations
    "pm",
    "mp",
    "times",
    "div",
    "cdot",
    "ast",
    "star",
    "circ",
    "bullet",
    "oplus",
    "otimes",
    "odot",
    "setminus",
    "cup",
    "cap",
    "vee",
    "wedge",
    "leq",
    "le",
    "geq",
    "ge",
    "neq",
    "ne",
    "approx",
    "equiv",
    "sim",
    "simeq",
    "cong",
    "propto",
    "ll",
    "gg",
    "subset",
    "supset",
    "subseteq",
    "supseteq",
    "subsetneq",
    "supsetneq",
    "subsetneqq",
    "supsetneqq",
    "succcurlyeq",
    "in",
    "notin",
    "ni",
    "perp",
    "parallel",
    "mid",
    "nmid",
    "to",
    "rightarrow",
    "leftarrow",
    "leftrightarrow",
    "rightleftarrows",
    "rightleftharpoons",
    "Rightarrow",
    "Leftarrow",
    "Leftrightarrow",
    "mapsto",
    "uparrow",
    "downarrow",
    "implies",
    "iff",
    "lbrace",
    "rbrace",
    "Vert",
    "langle",
    "rangle",
    "lfloor",
    "rfloor",
    "lceil",
    "rceil",
];

fn macros_in(latex: &str) -> Vec<&str> {
    let bytes = latex.as_bytes();
    let mut names = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic) {
            let start = i + 1;
            let mut end = start;
            while bytes.get(end).is_some_and(u8::is_ascii_alphabetic) {
                end += 1;
            }
            names.push(&latex[start..end]);
            i = end;
        } else {
            i += 1;
        }
    }
    names
}

fn standard_samples() -> Vec<Math> {
    let mut samples: Vec<Math> = [
        "\\mathsymbol{\\delta}+\\mathextra{\\ell}",
        "\\genfrac{}{}{}{}{T}{2}",
        "\\begin{gathered} a & b \\\\ c & d \\end{gathered}",
        "\\cup _{c\\in J}",
        "Q \\succcurlyeq 0",
        "A \\subsetneq B \\supsetneq C \\subsetneqq D \\supsetneqq E",
        "\\frac{a}{b}+\\sqrt{x_i^2}",
        "30\\degree",
        "\\omicron",
        "\\left→x\\right→",
    ]
    .iter()
    .map(|input| parse(input).unwrap())
    .collect();
    samples.push(Math::new(Node::Char(Char::new(
        '\u{f102}',
        Class::Ord,
        Font::Upright,
    ))));
    samples.push(Math::new(frac(v('a'), v('b'), FracKind::Slash)));
    samples.push(Math::new(Node::Char(Char::new(
        '∑',
        Class::Op,
        Font::Upright,
    ))));
    samples.push(Math::new(Node::Fence(Box::new(Fence {
        align: FenceAlign::default(),
        open: Delim::Custom('°'),
        close: Delim::Custom('ο'),
        body: v('x'),
    }))));
    samples.push(Math::new(Node::Fence(Box::new(Fence {
        align: FenceAlign::default(),
        open: Delim::Bracket,
        close: Delim::Custom(')'),
        body: v('x'),
    }))));
    samples.push(Math::new(Node::Fence(Box::new(Fence {
        align: FenceAlign::default(),
        open: Delim::Custom('&'),
        close: Delim::Custom('&'),
        body: v('x'),
    }))));
    for kind in [AccentKind::OverBracket, AccentKind::UnderParen] {
        samples.push(Math::new(Node::Accent(Box::new(Accent {
            kind,
            base: v('a'),
            under: false,
        }))));
    }
    samples.push(Math::new(Node::LabeledArrow(Box::new(
        mt_core::LabeledArrow {
            arrow: mt_core::ArrowKind::Right,
            over: Some(v('u')),
            under: Some(v('l')),
        },
    ))));
    samples.push(Math::new(Node::row([
        Node::LabeledArrow(Box::new(mt_core::LabeledArrow {
            arrow: mt_core::ArrowKind::Right,
            over: None,
            under: None,
        })),
        v('x'),
    ])));
    for font in [
        Font::BoldScript,
        Font::BoldFraktur,
        Font::SansSerifBold,
        Font::SansSerifItalic,
        Font::SansSerifBoldItalic,
        Font::Monospace,
        Font::Symbol,
        Font::Extra,
    ] {
        samples.push(Math::new(Node::Styled(Box::new(
            Styled::new(v('A')).with_font(font),
        ))));
    }
    samples
}

#[test]
fn standard_output_only_writes_known_macros() {
    for math in standard_samples() {
        let latex = to_latex_standard(&math);
        for name in macros_in(&latex) {
            assert!(
                STANDARD_MACROS.contains(&name),
                "`{latex}` writes `\\{name}`, which is not in the standard macro list"
            );
        }
    }
}

/// Compiles the standard output with amsmath and amssymb. Needs `pdflatex` and is ignored by
/// default because the CI test image has no TeX. Run it with
/// `cargo test -p mt-tex -- --ignored standard_output_compiles_with_amsmath`.
#[test]
#[ignore = "requires pdflatex"]
fn standard_output_compiles_with_amsmath() {
    let mut lines = String::new();
    for math in standard_samples() {
        lines.push_str(&to_latex_standard(&math));
        lines.push_str(" \\\\\n");
    }
    for input in CORPUS {
        let math = parse(input).unwrap();
        lines.push_str(&to_latex_standard(&math));
        lines.push_str(" \\\\\n");
    }
    let document = format!(
        "\\documentclass{{article}}\n\
         \\usepackage{{amsmath}}\n\
         \\usepackage{{amssymb}}\n\
         \\begin{{document}}\n\
         \\begin{{gather*}}\n\
         {lines}\
         \\end{{gather*}}\n\
         \\end{{document}}\n"
    );
    let dir = std::env::temp_dir().join(format!("mt-tex-standard-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    std::fs::write(dir.join("main.tex"), document).expect("write document");
    let output = std::process::Command::new("pdflatex")
        .args([
            "-interaction=nonstopmode",
            "-halt-on-error",
            "-no-shell-escape",
            "-output-directory",
        ])
        .arg(&dir)
        .arg(dir.join("main.tex"))
        .output();
    let result = output.expect("pdflatex must be installed to run this test");
    let log = std::fs::read_to_string(dir.join("main.log")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        result.status.success(),
        "standard output did not compile:\n{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        log
    );
}

#[test]
fn standard_writes_bare_large_operators_as_macros() {
    let node = Node::Char(Char::new('∑', Class::Op, Font::Upright));
    assert_eq!(to_latex_standard_fragment(&node), "\\sum ");
}

#[test]
fn standard_writes_fences_without_stretchy_delimiters_when_it_must() {
    let arrow = parse("\\left→x\\right→").unwrap();
    assert_eq!(to_latex_standard(&arrow), "\\rightarrow x\\rightarrow ");

    let custom = Math::new(Node::Fence(Box::new(Fence {
        align: FenceAlign::default(),
        open: Delim::Custom('°'),
        close: Delim::Custom('ο'),
        body: v('x'),
    })));
    let latex = to_latex_standard(&custom);
    assert_eq!(latex, "\\circ xo ");
    assert!(!latex.contains("\\left"), "{latex}");
    assert!(!latex.contains("\\degree"), "{latex}");
    assert!(!latex.contains("\\omicron"), "{latex}");

    let half_open = Math::new(Node::Fence(Box::new(Fence {
        align: FenceAlign::default(),
        open: Delim::Bracket,
        close: Delim::Custom(')'),
        body: v('x'),
    })));
    assert_eq!(to_latex_standard(&half_open), "\\left[x\\right)");

    let angle = Math::new(Node::Fence(Box::new(Fence {
        align: FenceAlign::default(),
        open: Delim::Custom('⟨'),
        close: Delim::Custom('⟩'),
        body: v('x'),
    })));
    assert_eq!(
        to_latex_standard(&angle),
        "\\left\\langle x\\right\\rangle "
    );

    let escaped = Math::new(Node::Fence(Box::new(Fence {
        align: FenceAlign::default(),
        open: Delim::Custom('&'),
        close: Delim::Custom('&'),
        body: v('x'),
    })));
    assert_eq!(to_latex_standard(&escaped), "\\&x\\&");
}

#[test]
fn brace_labels_are_limit_positions() {
    // TeX gives \underbrace and \overbrace the limit positions, so the label sits outside the
    // brace rather than at its lower right.
    assert_eq!(
        parse("\\underbrace{a+b}_{n}").unwrap(),
        Math::new(ro(vec![Node::Limits(Box::new(Limits {
            base: Node::Accent(Box::new(Accent {
                kind: AccentKind::UnderBrace,
                base: ro(vec![v('a'), sym('+', Class::Bin), v('b')]),
                under: true,
            })),
            under: Some(v('n')),
            over: None,
            align: Side::Center,
        }))])),
    );
    assert_eq!(
        parse("\\overbrace{a+b}^{n}").unwrap(),
        Math::new(ro(vec![Node::Limits(Box::new(Limits {
            base: Node::Accent(Box::new(Accent {
                kind: AccentKind::OverBrace,
                base: ro(vec![v('a'), sym('+', Class::Bin), v('b')]),
                under: false,
            })),
            under: None,
            over: Some(v('n')),
            align: Side::Center,
        }))])),
    );
}

#[test]
fn brace_labels_write_back_as_the_brace_script() {
    for (source, written) in [
        ("\\underbrace{a+b}_{n}", "\\underbrace{a+b}_n"),
        ("\\overbrace{a+b}^{n}", "\\overbrace{a+b}^n"),
        ("\\underbrace{a+b}_{n}^{m}", "\\underbrace{a+b}_n^m"),
    ] {
        let math = parse(source).unwrap();
        assert_eq!(to_latex(&math), written, "{source}");
        assert_eq!(parse(&to_latex(&math)).unwrap(), math, "{source}");
    }
}

#[test]
fn a_size_class_latex_cannot_spell_writes_at_full_size() {
    let styled = mt_core::Node::Styled(Box::new(
        mt_core::Styled::new(mt_core::Node::variable('x')).with_style(mt_core::MathStyle::Symbol),
    ));
    let latex = to_latex(&mt_core::Math::new(styled.clone()));
    assert!(latex.contains("\\displaystyle"), "{latex}");
    for style in [
        mt_core::MathStyle::SubSymbol,
        mt_core::MathStyle::User1,
        mt_core::MathStyle::User2,
    ] {
        let node = mt_core::Node::Styled(Box::new(
            mt_core::Styled::new(mt_core::Node::variable('x')).with_style(style),
        ));
        let latex = to_latex(&mt_core::Math::new(node));
        assert!(latex.contains("\\displaystyle"), "{style:?}: {latex}");
        assert!(!latex.contains("\\scriptstyle"), "{style:?}: {latex}");
    }
}

#[test]
fn labeled_arrows_parse_through_the_x_macros() {
    use mt_core::ArrowKind;
    for (input, arrow, over, under) in [
        ("\\xrightarrow{u}", ArrowKind::Right, Some('u'), None),
        (
            "\\xrightarrow[l]{u}",
            ArrowKind::Right,
            Some('u'),
            Some('l'),
        ),
        ("\\xleftarrow{u}", ArrowKind::Left, Some('u'), None),
        (
            "\\xleftrightarrow{u}",
            ArrowKind::DoubleHeaded,
            Some('u'),
            None,
        ),
        ("\\xrightleftarrows{u}", ArrowKind::Double, Some('u'), None),
        (
            "\\xrightleftharpoons[l]{u}",
            ArrowKind::Harpoons,
            Some('u'),
            Some('l'),
        ),
    ] {
        check(
            input,
            ro(vec![Node::LabeledArrow(Box::new(mt_core::LabeledArrow {
                arrow,
                over: over.map(v),
                under: under.map(v),
            }))]),
        );
    }
}

#[test]
fn labeled_arrows_round_trip_through_the_dialect() {
    use mt_core::ArrowKind;
    for arrow in [
        ArrowKind::Right,
        ArrowKind::Left,
        ArrowKind::DoubleHeaded,
        ArrowKind::Double,
        ArrowKind::Harpoons,
    ] {
        assert_round_trips(Node::LabeledArrow(Box::new(mt_core::LabeledArrow {
            arrow,
            over: Some(v('u')),
            under: Some(v('l')),
        })));
    }
}

// ------------------------------------------------------------------------ loss reporting

#[test]
fn latex_reports_the_style_fields_and_table_properties_it_drops() {
    use mt_core::{Nudge, Size};

    let styled = Node::Styled(Box::new(
        Styled::new(v('x'))
            .with_size(Size::delta(2.0))
            .with_nudge(Nudge::new(1, 2))
            .with_class(Class::Inner),
    ));
    let fence = Node::Fence(Box::new(
        Fence::new(Delim::Paren, Delim::Paren, v('y')).with_align(FenceAlign::Contents),
    ));
    let mut table = Matrix::new(vec![vec![v('a')]]);
    table.row_lines = vec![LineStyle::Solid, LineStyle::None];
    table.col_lines = vec![LineStyle::Dashed, LineStyle::None];
    table.line_spacings = vec![Some(14.0)];
    table.stack_align = VerticalAlign::Top;
    table.cell_align = VerticalAlign::Bottom;
    let table = Node::Matrix(Box::new(table));

    let written = crate::to_latex_fragment(&Node::row([styled, fence, table]));
    let losses: Vec<(&str, &str)> = written
        .report
        .losses
        .iter()
        .map(|loss| (loss.field, loss.path.as_str()))
        .collect();
    for (field, path) in [
        ("Styled.size", "0"),
        ("Styled.nudge", "0"),
        ("Styled.class", "0"),
        ("Fence.align", "1"),
        ("Matrix.row_lines", "2"),
        ("Matrix.col_lines", "2"),
        ("Matrix.line_spacings", "2"),
        ("Matrix.stack_align", "2"),
        ("Matrix.cell_align", "2"),
    ] {
        assert!(
            losses.contains(&(field, path)),
            "missing loss {field} at {path}: {losses:?}"
        );
    }
}

#[test]
fn a_lossless_equation_reports_no_losses() {
    for source in [
        "\\frac{a}{b}+x",
        "\\operatorname{foo}",
        "\\left(x\\right)",
        "\\begin{matrix}a & b\\\\c & d\\end{matrix}",
    ] {
        let math = parse(source).unwrap();
        let written = crate::to_latex(&math);
        assert!(
            written.report.is_empty(),
            "{source}: {:?}",
            written.report.losses
        );
    }
}

#[test]
fn latex_reports_small_fractions_it_cannot_size() {
    let frac = Node::Frac(Box::new(
        Frac::new(v('a'), v('b'))
            .with_kind(FracKind::Slash)
            .with_small(true),
    ));
    let written = crate::to_latex_fragment(&frac);
    let losses: Vec<(&str, &str)> = written
        .report
        .losses
        .iter()
        .map(|loss| (loss.field, loss.path.as_str()))
        .collect();
    assert!(
        losses.contains(&("Frac.small", ".")),
        "missing Frac.small loss: {losses:?}"
    );
}

#[test]
fn latex_reports_size_classes_it_writes_at_full_size() {
    use mt_core::MathStyle;

    let styled = Node::Styled(Box::new(Styled::new(v('x')).with_style(MathStyle::Symbol)));
    let written = crate::to_latex_fragment(&styled);
    let losses: Vec<(&str, &str)> = written
        .report
        .losses
        .iter()
        .map(|loss| (loss.field, loss.path.as_str()))
        .collect();
    assert!(
        losses.contains(&("Styled.style", ".")),
        "missing Styled.style loss: {losses:?}"
    );
}

#[test]
fn latex_reports_a_face_it_has_no_control_word_for() {
    let styled = Node::Styled(Box::new(Styled::new(v('x')).with_font(Font::Fences)));
    let written = crate::to_latex_fragment(&styled);
    let losses: Vec<(&str, &str)> = written
        .report
        .losses
        .iter()
        .map(|loss| (loss.field, loss.path.as_str()))
        .collect();
    assert!(
        losses.contains(&("Styled.font", ".")),
        "missing Styled.font loss: {losses:?}"
    );
}
