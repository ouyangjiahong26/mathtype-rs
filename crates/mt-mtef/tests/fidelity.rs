//! Byte-level fidelity of the written equation stream.
//!
//! Every equation in the corpus is written, read back and written again; the two byte streams
//! must agree exactly, which is the guarantee another tool can rely on when it re-saves a
//! stream this crate produced. Entries the format cannot spell exactly are marked as
//! documented exceptions (see the canonical-forms section of the crate documentation) and
//! assert the read-back the format *can* express instead of the original tree.

use mt_core::{
    Accent, AccentKind, BigOp, Char, Class, Delim, Fence, FenceAlign, Font, Frac, FracKind, Limits,
    LineStyle, Math, MathStyle, Matrix, MatrixKind, Node, Scripts, Side, Space, Sqrt, Styled,
    TextRun, VerticalAlign,
};
use mt_mtef::{parse, parse_bare};

// The writers carry a loss report; these fixtures assert the bytes alone.
fn write(math: &Math) -> Vec<u8> {
    mt_mtef::write(math).into_value()
}

fn write_bare(math: &Math) -> Vec<u8> {
    mt_mtef::write_bare(math).into_value()
}

mod common;

use common::extra_face_symbols;

/// One corpus entry: an equation and what reading its stream back is expected to give.
struct Case {
    label: &'static str,
    math: Math,
    /// The documented read-back, or `None` when the tree round trips exactly (up to the
    /// canonical forms every stream shares, cleared by [`canon`]).
    exception: Option<Node>,
}

fn case(label: &'static str, node: Node) -> Case {
    Case {
        label,
        math: Math::new(node),
        exception: None,
    }
}

fn lost(label: &'static str, node: Node, read_back: Node) -> Case {
    Case {
        label,
        math: Math::new(node),
        exception: Some(read_back),
    }
}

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

fn scripts(base: Node, sub: Option<Node>, sup: Option<Node>) -> Node {
    Node::Scripts(Box::new(Scripts {
        base,
        sub,
        sup,
        precedes: false,
    }))
}

fn limits(base: Node, under: Option<Node>, over: Option<Node>) -> Node {
    Node::Limits(Box::new(Limits {
        base,
        under,
        over,
        align: Side::Center,
    }))
}

fn big(base: Node, sub: Option<Node>, sup: Option<Node>, with_limits: bool) -> Node {
    Node::Big(Box::new(BigOp {
        base,
        sub,
        sup,
        limits: with_limits,
    }))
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

fn styled(
    body: Node,
    style: Option<mt_core::MathStyle>,
    font: Option<Font>,
    class: Option<Class>,
) -> Node {
    let mut styled = Styled::new(body);
    styled.style = style;
    styled.font = font;
    styled.class = class;
    Node::Styled(Box::new(styled))
}

/// The tree with the canonical forms every read-back shares applied: the format aligns a whole
/// table in one step, so a matrix never reads back its per-column alignment, and norm and
/// double bar are spellings of the same template.
fn canon(node: &mut Node) {
    if let Node::Matrix(matrix) = node {
        matrix.columns.clear();
    }
    let delims: Option<(&mut Delim, &mut Delim)> = match node {
        Node::Matrix(matrix) => matrix.delims.as_mut().map(|(open, close)| (open, close)),
        Node::Fence(fence) => Some((&mut fence.open, &mut fence.close)),
        _ => None,
    };
    if let Some((open, close)) = delims {
        for delim in [open, close] {
            if *delim == Delim::Norm {
                *delim = Delim::DoubleBar;
            }
        }
    }
    for index in 0..node.slot_count() {
        if let Some(slot) = node.slot_mut(index) {
            canon(slot);
        }
    }
}

/// Assert both levels of fidelity for one entry: the read-back tree, and that writing the
/// read-back reproduces the first write byte for byte — as a bare stream and as a complete
/// stream.
fn check(case: &Case) {
    let Case {
        label,
        math,
        exception,
    } = case;
    let bare = write_bare(math);
    let read = parse_bare(&bare).unwrap_or_else(|error| panic!("`{label}`: {error}"));
    let rewritten = write_bare(&read);
    assert_eq!(
        rewritten, bare,
        "`{label}`: writing the read-back must reproduce the bytes"
    );

    let stream = write(math);
    let read_stream = parse(&stream).unwrap_or_else(|error| panic!("`{label}`: {error}"));
    assert_eq!(
        write(&read_stream),
        stream,
        "`{label}`: stream round trip must reproduce the bytes"
    );

    let mut expected = match exception {
        Some(read_back) => read_back.clone(),
        None => math.body.clone(),
    };
    match &mut expected {
        Node::Row(_) => {}
        other => *other = Node::row([std::mem::replace(other, Node::empty())]),
    }
    let mut actual = read.body;
    expected.normalize();
    actual.normalize();
    canon(&mut expected);
    canon(&mut actual);
    assert_eq!(actual, expected, "`{label}`: read-back tree");
    assert_eq!(read.style, math.style, "`{label}`: read-back style");
}

/// The corpus: LaTeX-parsed equations covering the constructs the format spells.
fn latex_cases() -> Vec<Case> {
    [
        "a",
        "x+y=z",
        "\\frac{a+b}{c-d}",
        "\\frac{\\frac{a}{b}}{\\frac{c}{d}}",
        "\\frac{1}{2}+\\frac{x}{y}",
        "\\sqrt{x+1}",
        "\\sqrt[3]{27}",
        "\\sqrt[n+1]{x^{2}}",
        "x^2",
        "a_i",
        "x_i^j",
        "x^{a+b}",
        "e^{-x^2/2}",
        "x^{y^{z^{w}}}",
        "a^{ }",
        "(a+b)\\cdot(c-d)",
        "\\left(\\frac{a}{b}\\right)^2",
        "\\left[x, y\\right]",
        "\\left\\{x : x>0\\right\\}",
        "\\left|x\\right|",
        "\\left\\|A\\right\\|",
        "\\left\\lfloor x \\right\\rfloor",
        "\\left\\lceil x \\right\\rceil",
        "\\langle x \\rangle",
        "\\left. x \\right)",
        "\\binom{n}{k}",
        "\\hat{x}\\bar{y}\\vec{v}",
        "\\dot{x}\\ddot{y}\\tilde{z}",
        "\\widehat{abc}\\widetilde{def}",
        "\\overline{xy}\\underline{xy}",
        "\\overbrace{xy}^{n}",
        "\\underbrace{xy}_{n}",
        "\\underbrace{\\begin{bmatrix}V & 0 \\\\ 0 & I\\end{bmatrix}}_{T}",
        "\\underbrace{x}_{}",
        "\\underbrace{x}_{y^2}",
        "\\overset{!}{=}",
        "\\begin{matrix}a&b\\\\c&d\\end{matrix}",
        "\\begin{pmatrix}1&0\\\\0&1\\end{pmatrix}",
        "\\begin{bmatrix}a&b\\\\c&d\\end{bmatrix}",
        "\\begin{vmatrix}a&b\\\\c&d\\end{vmatrix}",
        "\\begin{Vmatrix}a&b\\\\c&d\\end{Vmatrix}",
        "\\begin{Bmatrix}a&b\\\\c&d\\end{Bmatrix}",
        "\\begin{cases}a&1\\\\b&2\\end{cases}",
        "\\sum_{i=1}^{n}i",
        "\\prod_{k=1}^{m}k",
        "\\int_0^1 x\\,dx",
        "\\iint_D f",
        "\\oint_C F\\cdot dl",
        "\\bigcup_{i} A_i",
        "\\bigcap_{i} B_i",
        "\\int_0^{2\\pi}\\left|x^2+1\\right|\\,dx",
        "\\alpha\\beta\\gamma\\delta\\epsilon",
        "\\Gamma\\Delta\\Omega\\nabla",
        "\\forall\\epsilon>0,\\exists\\delta>0",
        "\\pm\\times\\div\\leq\\geq\\neq\\approx",
        "\\frac{d}{dx}\\int_a^b f(t)\\,dt",
        "f(x)=\\sum_{n=0}^{\\infty}\\frac{f^{(n)}(a)}{n!}(x-a)^n",
        "e^{i\\pi}+1=0",
        "\\sqrt{\\frac{a^2+b^2}{c^2}}",
        "\\frac{a}{b}=\\frac{c}{d}",
    ]
    .iter()
    .map(|source| {
        let math = mt_tex::parse(source).unwrap_or_else(|error| panic!("`{source}`: {error}"));
        let mut read_back = math.body.clone();
        let exception = extra_face_symbols(&mut read_back).then_some(read_back);
        Case {
            label: source,
            math,
            exception,
        }
    })
    .collect()
}

/// Corpus entries whose documented read-back differs from the tree, built directly.
fn exception_cases() -> Vec<Case> {
    vec![
        // A style override has no record; a font override is applied to the characters.
        lost(
            "font override",
            styled(Node::variable('v'), None, Some(Font::Bold), None),
            ch('v', Class::Ord, Font::Bold),
        ),
        // A size class is written as the general record MathType keeps for it, so it survives.
        case(
            "style override",
            styled(
                Node::variable('x'),
                Some(mt_core::MathStyle::Script),
                None,
                None,
            ),
        ),
        // A class override is dropped: the class comes from the glyph.
        lost(
            "class override",
            styled(
                ch('x', Class::Rel, Font::Italic),
                None,
                None,
                Some(Class::Rel),
            ),
            Node::variable('x'),
        ),
        // The class of a character is recomputed from the glyph on reading.
        lost(
            "recomputed class",
            ch('\u{2211}', Class::Bin, Font::Upright),
            ch('\u{2211}', Class::Op, Font::Upright),
        ),
        // Literal text and an unrepresentable construct read back as characters.
        lost(
            "text run",
            Node::Text(Box::new(TextRun {
                text: "a+b".to_owned(),
                font: Font::Upright,
            })),
            Node::row([
                ch('a', Class::Ord, Font::Upright),
                ch('+', Class::Bin, Font::Upright),
                ch('b', Class::Ord, Font::Upright),
            ]),
        ),
        // A symbol glyph in a non-standard face is written in the Symbol face and reads back
        // as the upright face, so no font definition for the original face survives.
        lost(
            "symbol glyph in a sans face",
            ch('\u{2264}', Class::Rel, Font::SansSerif),
            ch('\u{2264}', Class::Rel, Font::Upright),
        ),
        lost(
            "error node",
            Node::Error("??".to_owned()),
            Node::row([
                ch('?', Class::Ord, Font::Upright),
                ch('?', Class::Ord, Font::Upright),
            ]),
        ),
        // MathType spells 1/3 em once, as its thick space.
        lost(
            "sixteenth space",
            Node::row([Node::Space(Space::Sixteenth), Node::variable('x')]),
            Node::row([Node::Space(Space::Thick), Node::variable('x')]),
        ),
        // A custom delimiter spelling a drawn fence reads back as that fence.
        lost(
            "custom fence glyphs",
            fence(Delim::Custom('('), Delim::Custom(')'), Node::variable('x')),
            fence(Delim::Paren, Delim::Paren, Node::variable('x')),
        ),
        // Norm and double bar are spellings of the same template, as are arrow and angle.
        lost(
            "norm delimiter",
            fence(Delim::Norm, Delim::Norm, Node::variable('x')),
            fence(Delim::DoubleBar, Delim::DoubleBar, Node::variable('x')),
        ),
        lost(
            "arrow delimiter",
            fence(Delim::Arrow, Delim::Arrow, Node::variable('x')),
            fence(Delim::Angle, Delim::Angle, Node::variable('x')),
        ),
        // A one-column aligned table is written as the pile MathType uses for gathered
        // material, and reads back as that pile.
        lost(
            "gathered equations",
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                None,
                MatrixKind::Aligned,
                Side::Center,
                false,
            ),
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                None,
                MatrixKind::Pile,
                Side::Center,
                false,
            ),
        ),
        // A one-column aligned table that draws cell rules keeps a table record, which reads
        // back as an array.
        lost(
            "aligned table with rules",
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                None,
                MatrixKind::Aligned,
                Side::Center,
                true,
            ),
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                None,
                MatrixKind::Array,
                Side::Center,
                true,
            ),
        ),
        // A delimited one-column aligned table is written as a fence around the pile and reads
        // back as that pile carrying the delimiters.
        lost(
            "delimited gathered equations",
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                Some((Delim::Bracket, Delim::Bracket)),
                MatrixKind::Aligned,
                Side::Center,
                false,
            ),
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                Some((Delim::Bracket, Delim::Bracket)),
                MatrixKind::Pile,
                Side::Center,
                false,
            ),
        ),
        // A one-column aligned table with only a left brace and left alignment reads back as
        // cases, so its table record stays.
        lost(
            "cases-like gathered equations",
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                Some((Delim::Brace, Delim::None)),
                MatrixKind::Aligned,
                Side::Left,
                false,
            ),
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                Some((Delim::Brace, Delim::None)),
                MatrixKind::Cases,
                Side::Left,
                false,
            ),
        ),
        // A pile carrying only a left brace and left alignment reads back as cases, so its
        // table record stays.
        lost(
            "cases-like pile",
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                Some((Delim::Brace, Delim::None)),
                MatrixKind::Pile,
                Side::Left,
                false,
            ),
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                Some((Delim::Brace, Delim::None)),
                MatrixKind::Cases,
                Side::Left,
                false,
            ),
        ),
        // The same cases-like table can sit inside a fence node rather than carry its own
        // delimiters.
        lost(
            "cases-like fenced aligned table",
            fence(
                Delim::Brace,
                Delim::None,
                table(
                    vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                    None,
                    MatrixKind::Aligned,
                    Side::Left,
                    false,
                ),
            ),
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                Some((Delim::Brace, Delim::None)),
                MatrixKind::Cases,
                Side::Left,
                false,
            ),
        ),
        lost(
            "cases-like fenced matrix",
            fence(
                Delim::Brace,
                Delim::None,
                table(
                    vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                    None,
                    MatrixKind::Matrix,
                    Side::Left,
                    false,
                ),
            ),
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                Some((Delim::Brace, Delim::None)),
                MatrixKind::Cases,
                Side::Left,
                false,
            ),
        ),
        // A fence around a one-column matrix carries the delimiters of that table, so the
        // table stays a matrix and reads back with the delimiters folded onto it.
        lost(
            "fenced column vector",
            fence(
                Delim::Paren,
                Delim::Paren,
                table(
                    vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                    None,
                    MatrixKind::Matrix,
                    Side::Center,
                    false,
                ),
            ),
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                Some((Delim::Paren, Delim::Paren)),
                MatrixKind::Matrix,
                Side::Center,
                false,
            ),
        ),
        // An aligned table with no cells is not a stack, so it keeps a table record.
        lost(
            "empty aligned table",
            table(Vec::new(), None, MatrixKind::Aligned, Side::Center, false),
            table(Vec::new(), None, MatrixKind::Matrix, Side::Center, false),
        ),
        // A large operator spelled with more than one glyph is written as limits material.
        lost(
            "named limit",
            big(
                Node::Text(Box::new(TextRun {
                    text: "lim".to_owned(),
                    font: Font::Upright,
                })),
                Some(Node::variable('x')),
                None,
                true,
            ),
            limits(
                Node::row([
                    ch('l', Class::Ord, Font::Upright),
                    ch('i', Class::Ord, Font::Upright),
                    ch('m', Class::Ord, Font::Upright),
                ]),
                Some(Node::variable('x')),
                None,
            ),
        ),
        // A symbol the Symbol encoding does not place is written in the extra face, which is the
        // face the stream names, so it reads back there.
        lost(
            "extra face symbol",
            ch('\u{2213}', Class::Bin, Font::Upright),
            ch('\u{2213}', Class::Bin, Font::Extra),
        ),
    ]
}

/// Corpus entries that round trip exactly, built directly.
fn exact_cases() -> Vec<Case> {
    let mut cases = vec![
        case("bare variable", Node::variable('x')),
        case("script capital", ch('A', Class::Ord, Font::Script)),
        case(
            "double-struck capital",
            ch('R', Class::Ord, Font::DoubleStruck),
        ),
        case("fraktur lower", ch('g', Class::Ord, Font::Fraktur)),
        case("empty equation", Node::empty()),
        // Fractions of every kind, nested.
        case(
            "bar fraction",
            frac(Node::variable('a'), Node::variable('b'), FracKind::Bar),
        ),
        case(
            "slash fraction",
            frac(Node::variable('a'), Node::variable('b'), FracKind::Slash),
        ),
        case(
            "linear fraction",
            frac(Node::variable('a'), Node::variable('b'), FracKind::Linear),
        ),
        case(
            "barless fraction",
            frac(Node::variable('a'), Node::variable('b'), FracKind::NoBar),
        ),
        case(
            "nested fractions",
            frac(
                frac(Node::variable('a'), Node::variable('b'), FracKind::Slash),
                frac(Node::variable('c'), Node::variable('d'), FracKind::NoBar),
                FracKind::Bar,
            ),
        ),
        // Radicals with and without an index.
        case(
            "square root",
            Node::Sqrt(Box::new(Sqrt::square(Node::variable('x')))),
        ),
        case(
            "nth root",
            Node::Sqrt(Box::new(Sqrt::nth(
                Node::variable('n'),
                Node::variable('x'),
            ))),
        ),
        case(
            "root of a fraction",
            Node::Sqrt(Box::new(Sqrt::square(frac(
                Node::variable('a'),
                Node::variable('b'),
                FracKind::Bar,
            )))),
        ),
        // Scripts: single-sided, combined, empty slots, on a structured base.
        case(
            "subscript only",
            scripts(Node::variable('x'), Some(Node::variable('i')), None),
        ),
        case(
            "superscript only",
            scripts(Node::variable('x'), None, Some(Node::variable('n'))),
        ),
        case(
            "combined scripts",
            scripts(
                frac(Node::variable('a'), Node::variable('b'), FracKind::Bar),
                Some(Node::variable('i')),
                Some(Node::row([
                    Node::variable('n'),
                    Node::symbol('+', Class::Bin),
                    Node::variable('1'),
                ])),
            ),
        ),
        case(
            "empty superscript",
            scripts(Node::variable('a'), None, Some(Node::empty())),
        ),
        case(
            "empty subscript",
            scripts(Node::variable('a'), Some(Node::empty()), None),
        ),
        case(
            "scripts on empty base",
            scripts(Node::empty(), Some(Node::variable('x')), None),
        ),
        case(
            "stacked scripts",
            scripts(
                scripts(Node::variable('x'), Some(Node::variable('i')), None),
                None,
                Some(Node::variable('2')),
            ),
        ),
        // Limits: under, over, both, and an empty drawn slot.
        case(
            "under limit",
            limits(Node::variable('x'), Some(Node::variable('a')), None),
        ),
        case(
            "over limit",
            limits(Node::variable('x'), None, Some(Node::variable('b'))),
        ),
        case(
            "under and over",
            limits(
                Node::variable('x'),
                Some(Node::variable('a')),
                Some(Node::variable('b')),
            ),
        ),
        case(
            "empty under limit",
            limits(Node::variable('x'), Some(Node::empty()), None),
        ),
        // Fences: every named delimiter, mixed, one-sided and custom pairs.
        case(
            "parentheses",
            fence(Delim::Paren, Delim::Paren, Node::variable('x')),
        ),
        case(
            "brackets",
            fence(Delim::Bracket, Delim::Bracket, Node::variable('x')),
        ),
        case(
            "braces",
            fence(Delim::Brace, Delim::Brace, Node::variable('x')),
        ),
        case("bars", fence(Delim::Abs, Delim::Abs, Node::variable('x'))),
        case(
            "double bars",
            fence(Delim::DoubleBar, Delim::DoubleBar, Node::variable('x')),
        ),
        case(
            "floor",
            fence(Delim::Floor, Delim::Floor, Node::variable('x')),
        ),
        case(
            "ceiling",
            fence(Delim::Ceil, Delim::Ceil, Node::variable('x')),
        ),
        case(
            "angle brackets",
            fence(Delim::Angle, Delim::Angle, Node::variable('x')),
        ),
        case(
            "mixed delimiters",
            fence(Delim::Paren, Delim::Bracket, Node::variable('x')),
        ),
        case(
            "left only",
            fence(Delim::Brace, Delim::None, Node::variable('x')),
        ),
        case(
            "right only",
            fence(Delim::None, Delim::DoubleBar, Node::variable('x')),
        ),
        case("box", fence(Delim::None, Delim::None, Node::variable('x'))),
        case(
            "custom delimiters",
            fence(
                Delim::Custom('\u{2191}'),
                Delim::Custom('\u{2193}'),
                Node::variable('x'),
            ),
        ),
        case(
            "reversed interval",
            fence(Delim::Custom(')'), Delim::Custom('('), Node::variable('x')),
        ),
        // Tables: with delimiters, with rules, stacked, and a long division.
        case(
            "table with delimiters",
            table(
                vec![
                    vec![Node::variable('a'), Node::variable('b')],
                    vec![Node::variable('c'), Node::variable('d')],
                ],
                Some((Delim::Paren, Delim::Paren)),
                MatrixKind::Matrix,
                Side::Center,
                false,
            ),
        ),
        case(
            "table with rules",
            table(
                vec![
                    vec![Node::variable('a'), Node::variable('b')],
                    vec![Node::variable('c'), Node::variable('d')],
                ],
                None,
                MatrixKind::Array,
                Side::Center,
                true,
            ),
        ),
        case(
            "left aligned table",
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                None,
                MatrixKind::Array,
                Side::Left,
                true,
            ),
        ),
        case(
            "empty pile",
            table(Vec::new(), None, MatrixKind::Pile, Side::Center, false),
        ),
        case(
            "right aligned stack",
            table(
                vec![vec![Node::variable('a')], vec![Node::variable('b')]],
                None,
                MatrixKind::Pile,
                Side::Right,
                false,
            ),
        ),
        case(
            "long division",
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
        ),
        // Large operators: each selector, with and without limits, with and without scripts.
        case(
            "sum with limits",
            Node::row([
                big(
                    ch('\u{2211}', Class::Op, Font::Upright),
                    Some(Node::variable('i')),
                    Some(Node::variable('n')),
                    true,
                ),
                Node::variable('a'),
            ]),
        ),
        case(
            "sum without limits",
            Node::row([
                big(
                    ch('\u{2211}', Class::Op, Font::Upright),
                    Some(Node::variable('i')),
                    None,
                    false,
                ),
                Node::variable('a'),
            ]),
        ),
        case(
            "product with limits",
            Node::row([
                big(
                    ch('\u{220F}', Class::Op, Font::Upright),
                    Some(Node::variable('k')),
                    Some(Node::variable('m')),
                    true,
                ),
                Node::variable('x'),
            ]),
        ),
        case(
            "coproduct with limits",
            Node::row([
                big(
                    ch('\u{2210}', Class::Op, Font::Extra),
                    None,
                    Some(Node::variable('n')),
                    true,
                ),
                Node::variable('x'),
            ]),
        ),
        lost(
            "union with limits",
            Node::row([
                big(
                    ch('\u{22C3}', Class::Op, Font::Upright),
                    Some(Node::variable('i')),
                    None,
                    true,
                ),
                Node::variable('A'),
            ]),
            Node::row([
                big(
                    ch('\u{22C3}', Class::Op, Font::Extra),
                    Some(Node::variable('i')),
                    None,
                    true,
                ),
                Node::variable('A'),
            ]),
        ),
        lost(
            "intersection with limits",
            Node::row([
                big(
                    ch('\u{22C2}', Class::Op, Font::Upright),
                    Some(Node::variable('i')),
                    None,
                    true,
                ),
                Node::variable('B'),
            ]),
            Node::row([
                big(
                    ch('\u{22C2}', Class::Op, Font::Extra),
                    Some(Node::variable('i')),
                    None,
                    true,
                ),
                Node::variable('B'),
            ]),
        ),
        case(
            "integral",
            Node::row([
                big(
                    ch('\u{222B}', Class::Op, Font::Upright),
                    Some(Node::variable('a')),
                    Some(Node::variable('b')),
                    false,
                ),
                Node::variable('x'),
            ]),
        ),
        case(
            "double integral",
            Node::row([
                big(
                    ch('\u{222C}', Class::Op, Font::Upright),
                    Some(Node::variable('D')),
                    None,
                    false,
                ),
                Node::variable('f'),
            ]),
        ),
        case(
            "triple integral",
            Node::row([
                big(ch('\u{222D}', Class::Op, Font::Upright), None, None, false),
                Node::variable('f'),
            ]),
        ),
        case(
            "contour integral",
            Node::row([
                big(
                    ch('\u{222E}', Class::Op, Font::Upright),
                    Some(Node::variable('C')),
                    None,
                    false,
                ),
                Node::variable('F'),
            ]),
        ),
        case(
            "operator without scripts",
            Node::row([
                big(ch('\u{2211}', Class::Op, Font::Upright), None, None, false),
                Node::variable('a'),
            ]),
        ),
        // Faces: the named styles and the ones that need a font definition. The script,
        // fraktur and double-struck faces have no installed font of their own, so they are
        // written in the nearest standard face and read back as that face.

        // Explicit spacing round trips exactly at every width MathType names.
        case(
            "thin space",
            Node::row([Node::Space(Space::Thin), Node::variable('x')]),
        ),
        case(
            "medium space",
            Node::row([Node::Space(Space::Medium), Node::variable('x')]),
        ),
        case(
            "thick space",
            Node::row([Node::Space(Space::Thick), Node::variable('x')]),
        ),
        case(
            "quad space",
            Node::row([Node::Space(Space::Quad), Node::variable('x')]),
        ),
        case(
            "double quad space",
            Node::row([Node::Space(Space::DoubleQuad), Node::variable('x')]),
        ),
        // A deep mix of everything at once.
        case(
            "deep nesting",
            frac(
                Node::Sqrt(Box::new(Sqrt::nth(
                    Node::variable('n'),
                    scripts(Node::variable('x'), None, Some(Node::variable('2'))),
                ))),
                fence(Delim::Abs, Delim::Abs, Node::variable('z')),
                FracKind::Bar,
            ),
        ),
    ];

    // Accents: every kind, over a group and over a single character, over and under.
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
        (AccentKind::Vector, true),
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
        cases.push(case(
            "accent over a group",
            accent(
                kind,
                Node::row([Node::variable('x'), Node::variable('y')]),
                under,
            ),
        ));
        cases.push(case(
            "accent over a character",
            accent(kind, Node::variable('x'), under),
        ));
    }
    // Two accents on one character, written as one embellishment list.
    cases.push(case(
        "stacked accents",
        accent(
            AccentKind::Hat,
            accent(AccentKind::Tilde, Node::variable('x'), false),
            false,
        ),
    ));

    cases
}

#[test]
fn corpus_round_trips_byte_for_byte() {
    let mut cases = latex_cases();
    cases.extend(exception_cases());
    cases.extend(exact_cases());
    assert!(
        cases.len() >= 50,
        "the corpus covers the constructs the format spells"
    );
    for case in &cases {
        check(case);
    }
}

#[test]
fn corpus_size_is_reported() {
    let mut cases = latex_cases();
    cases.extend(exception_cases());
    cases.extend(exact_cases());
    let exact = cases.iter().filter(|case| case.exception.is_none()).count();
    assert!(
        exact >= 50,
        "{exact} of {} corpus entries round trip exactly; the rest are documented exceptions",
        cases.len(),
    );
}

#[test]
fn a_subscript_template_carries_the_script_size() {
    let math = Math::new(Node::row([scripts(
        Node::variable('x'),
        Some(ch('0', Class::Ord, Font::Upright)),
        None,
    )]));
    let bytes = write_bare(&math);

    // The records MathType 7 writes for `x_0`: the template selector, the type size of the
    // subscript, the subscript line, the empty superscript line, and the record that returns
    // the enclosing material to full size.
    let subscript = [
        0x03, 0x00, 0x1B, 0x00, 0x00, // template 27
        0x0B, // subscript type size
        0x01, 0x00, // subscript line
        0x02, 0x00, 0x88, 0x30, 0x00, // `0`
        0x00, // end of the line
        0x01, 0x01, // superscript line, not drawn
        0x00, // end of the template
        0x0A, // full type size
        0x00, 0x00, // end of the equation line and of the equation
    ];
    assert!(
        bytes.ends_with(&subscript),
        "the subscript records match MathType's: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(read_back, math, "the tree survives the added records");
}

#[test]
fn a_subscript_inside_a_subscript_steps_down_again() {
    let math = Math::new(Node::row([scripts(
        Node::variable('x'),
        Some(scripts(
            Node::variable('y'),
            Some(ch('0', Class::Ord, Font::Upright)),
            None,
        )),
        None,
    )]));
    let bytes = write_bare(&math);

    // The inner template is set one size below the outer subscript, and each template returns
    // the list around it to the size that list had.
    let subscript = [
        0x03, 0x00, 0x1B, 0x00, 0x00, // outer template 27
        0x0B, // outer subscript type size
        0x01, 0x00, // outer subscript line
        0x02, 0x00, 0x83, 0x79, 0x00, // `y`
        0x03, 0x00, 0x1B, 0x00, 0x00, // inner template 27
        0x0C, // subscript of a subscript type size
        0x01, 0x00, // inner subscript line
        0x02, 0x00, 0x88, 0x30, 0x00, // `0`
        0x00, // end of the inner line
        0x01, 0x01, // inner superscript line, not drawn
        0x00, // end of the inner template
        0x0B, // back to the outer subscript type size
        0x00, // end of the outer line
        0x01, 0x01, // outer superscript line, not drawn
        0x00, // end of the outer template
        0x0A, // back to full type size
        0x00, 0x00, // end of the equation line and of the equation
    ];
    assert!(
        bytes.ends_with(&subscript),
        "a nested subscript steps down and back up: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(read_back, math, "the tree survives the added records");
}

#[test]
fn scripts_on_both_sides_share_the_slot_size_and_return_to_full() {
    let math = Math::new(Node::row([
        scripts(
            Node::variable('x'),
            Some(ch('0', Class::Ord, Font::Upright)),
            Some(ch('2', Class::Ord, Font::Upright)),
        ),
        ch('+', Class::Bin, Font::Upright),
        ch('1', Class::Ord, Font::Upright),
    ]));
    let bytes = write_bare(&math);

    // Both slots of template 29 sit one size down, and the material after the template is back
    // at full size.
    let template = [0x03, 0x00, 0x1D, 0x00, 0x00, 0x0B, 0x01, 0x00];
    assert!(
        bytes
            .windows(template.len())
            .any(|window| window == template),
        "both script slots are set at the script size: {bytes:02x?}"
    );
    let end = [0x01, 0x00, 0x02, 0x00, 0x88, 0x32, 0x00, 0x00, 0x00, 0x0A];
    assert!(
        bytes.windows(end.len()).any(|window| window == end),
        "the template ends with a record that returns to full size: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(read_back, math, "the tree survives the added records");
}

#[test]
fn a_subscript_in_a_script_sized_equation_steps_down_from_the_equation_preset() {
    let mut math = Math::new(Node::row([scripts(
        Node::variable('x'),
        Some(ch('0', Class::Ord, Font::Upright)),
        None,
    )]));
    math.style = MathStyle::Script;
    let bytes = write_bare(&math);

    // A slot one level below the equation preset, and a record that returns to that preset
    // rather than to full size.
    let subscript = [
        0x03, 0x00, 0x1B, 0x00, 0x00, // template 27
        0x0C, // subscript type size
        0x01, 0x00, // subscript line
        0x02, 0x00, 0x88, 0x30, 0x00, // `0`
        0x00, // end of the line
        0x01, 0x01, // superscript line, not drawn
        0x00, // end of the template
        0x0B, // back to the equation preset
        0x00, 0x00, // end of the equation line and of the equation
    ];
    assert!(
        bytes.ends_with(&subscript),
        "the slot steps down from the equation preset: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(
        read_back, math,
        "the style and the tree survive the round trip"
    );
}

#[test]
fn a_superscript_template_carries_the_script_size() {
    let math = Math::new(Node::row([scripts(
        Node::variable('x'),
        None,
        Some(ch('2', Class::Ord, Font::Upright)),
    )]));
    let bytes = write_bare(&math);

    // Template 28 draws only its superscript slot, which MathType still writes after the
    // subscript line it leaves out.
    let superscript = [
        0x03, 0x00, 0x1C, 0x00, 0x00, // template 28
        0x0B, // superscript type size
        0x01, 0x01, // subscript line, not drawn
        0x01, 0x00, // superscript line
        0x02, 0x00, 0x88, 0x32, 0x00, // `2`
        0x00, // end of the line
        0x00, // end of the template
        0x0A, // full type size
        0x00, 0x00, // end of the equation line and of the equation
    ];
    assert!(
        bytes.ends_with(&superscript),
        "the superscript records match MathType's: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(read_back, math, "the tree survives the added records");
}

/// Whether the stream holds the given record bytes.
fn holds(bytes: &[u8], record: &[u8]) -> bool {
    bytes.windows(record.len()).any(|window| window == record)
}

#[test]
fn gathered_material_is_written_as_a_pile() {
    let math = Math::new(table(
        vec![vec![Node::variable('a')], vec![Node::variable('b')]],
        None,
        MatrixKind::Aligned,
        Side::Center,
        false,
    ));
    let bytes = write_bare(&math);

    // PILE, no options, centred horizontally, centred on the baseline of the middle line.
    assert!(
        holds(&bytes, &[0x04, 0x00, 0x02, 0x01]),
        "a gathered stack is a pile: {bytes:02x?}"
    );
    assert!(
        !holds(&bytes, &[0x05, 0x00, 0x03, 0x02, 0x03, 0x02, 0x01])
            && !holds(&bytes, &[0x05, 0x00, 0x01, 0x02, 0x01, 0x02, 0x01]),
        "a gathered stack is not a matrix: {bytes:02x?}"
    );

    let expected = Math::new(Node::row([table(
        vec![vec![Node::variable('a')], vec![Node::variable('b')]],
        None,
        MatrixKind::Pile,
        Side::Center,
        false,
    )]));
    assert_eq!(
        parse_bare(&bytes).expect("the written stream reads"),
        expected,
        "the gathered stack reads back as a pile"
    );
}

#[test]
fn a_delimited_one_column_aligned_table_is_a_pile_inside_its_fence() {
    // An `m:d` around an `m:eqArr` reads as an aligned table carrying the delimiters. The
    // stack is still a pile, and reading it back folds the delimiters onto that pile.
    let rows = vec![vec![Node::variable('a')], vec![Node::variable('b')]];
    let math = Math::new(table(
        rows.clone(),
        Some((Delim::Bracket, Delim::Bracket)),
        MatrixKind::Aligned,
        Side::Center,
        false,
    ));
    let bytes = write_bare(&math);

    assert!(
        holds(&bytes, &[0x04, 0x00, 0x02, 0x01]),
        "a delimited gathered stack is a pile: {bytes:02x?}"
    );
    let expected = Math::new(Node::row([table(
        rows,
        Some((Delim::Bracket, Delim::Bracket)),
        MatrixKind::Pile,
        Side::Center,
        false,
    )]));
    assert_eq!(
        parse_bare(&bytes).expect("the written stream reads"),
        expected,
        "the delimiters fold onto the pile"
    );
}

#[test]
fn an_undelimited_one_column_matrix_is_written_as_a_pile() {
    // The gathered stack pandoc produces is a plain m:m with one column and no delimiters.
    let math = Math::new(table(
        vec![vec![Node::variable('a')], vec![Node::variable('b')]],
        None,
        MatrixKind::Matrix,
        Side::Center,
        false,
    ));
    let bytes = write_bare(&math);

    assert!(
        holds(&bytes, &[0x04, 0x00, 0x02, 0x01]),
        "a one-column table is the pile it looks like: {bytes:02x?}"
    );
    assert!(
        !holds(&bytes, &[0x05, 0x00, 0x01, 0x02, 0x01, 0x02, 0x01]),
        "a one-column table is not written as a matrix: {bytes:02x?}"
    );

    let expected = Math::new(Node::row([table(
        vec![vec![Node::variable('a')], vec![Node::variable('b')]],
        None,
        MatrixKind::Pile,
        Side::Center,
        false,
    )]));
    assert_eq!(
        parse_bare(&bytes).expect("the written stream reads"),
        expected,
        "the one-column table reads back as a pile"
    );
}

#[test]
fn a_delimited_one_column_matrix_keeps_its_table() {
    // MathType writes a bracketed column vector as a matrix inside its fence.
    let math = Math::new(table(
        vec![vec![Node::variable('a')], vec![Node::variable('b')]],
        Some((Delim::Bracket, Delim::Bracket)),
        MatrixKind::Matrix,
        Side::Center,
        false,
    ));
    let bytes = write_bare(&math);

    assert!(
        holds(&bytes, &[0x05, 0x00, 0x01, 0x02, 0x01, 0x02, 0x01]),
        "a bracketed column vector keeps its matrix record: {bytes:02x?}"
    );

    let expected = Math::new(Node::row([table(
        vec![vec![Node::variable('a')], vec![Node::variable('b')]],
        Some((Delim::Bracket, Delim::Bracket)),
        MatrixKind::Matrix,
        Side::Center,
        false,
    )]));
    assert_eq!(
        parse_bare(&bytes).expect("the written stream reads"),
        expected,
        "the delimiters fold back onto the table"
    );
}

#[test]
fn a_table_carries_its_cell_alignment_and_partition_lines() {
    let mut matrix = Matrix::empty(1, 2);
    matrix.rows[0][0] = Node::variable('a');
    matrix.rows[0][1] = Node::variable('b');
    matrix.cell_align = VerticalAlign::Bottom;
    // Boundary 0 and 1: solid then dotted. The first boundary is in the low two bits.
    matrix.row_lines = vec![LineStyle::Solid, LineStyle::Dotted];
    // Boundary 0, 1 and 2: none, dashed then solid.
    matrix.col_lines = vec![LineStyle::None, LineStyle::Dashed, LineStyle::Solid];
    let bytes = write_bare(&Math::new(Node::Matrix(Box::new(matrix))));
    let record = [
        // tag, options, valign, h_just, v_just, rows, cols, row parts, column parts
        0x05, 0x00, 0x01, 0x02, 0x02, 0x01, 0x02, 0x0D, 0x18,
    ];
    assert!(
        holds(&bytes, &record),
        "the table carries its cell alignment and packed partition lines: {bytes:02x?}"
    );
}

#[test]
fn an_old_all_solid_table_reads_back_as_dotted() {
    // Before partition lines were per-boundary, a ruled table wrote 0xFF in every boundary
    // byte. The two-bit encoding reads that as dotted, which is what MathType reads from those
    // bytes, so the reader keeps the encoding instead of special-casing the old output.
    let mut matrix = Matrix::empty(1, 1);
    matrix.kind = MatrixKind::Array;
    matrix.rows[0][0] = Node::variable('a');
    matrix.row_lines = vec![LineStyle::Solid; 2];
    matrix.col_lines = vec![LineStyle::Solid; 2];
    let mut bytes = write_bare(&Math::new(Node::Matrix(Box::new(matrix))));
    let header = [0x05, 0x00, 0x01, 0x02, 0x01, 0x01, 0x01];
    let start = bytes
        .windows(header.len() + 2)
        .position(|window| {
            window[..header.len()] == header && window[7] == 0x05 && window[8] == 0x05
        })
        .expect("the table record");
    bytes[start + header.len()] = 0xFF;
    bytes[start + header.len() + 1] = 0xFF;
    let read = parse_bare(&bytes).expect("the patched stream reads");
    let Node::Row(body) = read.body else {
        panic!("a row")
    };
    let [Node::Matrix(matrix)] = body.as_slice() else {
        panic!("a table: {body:?}")
    };
    assert_eq!(matrix.row_lines, vec![LineStyle::Dotted; 2]);
    assert_eq!(matrix.col_lines, vec![LineStyle::Dotted; 2]);
}

#[test]
fn a_matrix_carries_math_types_vertical_alignment() {
    for (side, horizontal) in [
        (Side::Center, 0x02),
        (Side::Left, 0x01),
        (Side::Right, 0x03),
        (Side::AtRelation, 0x04),
        (Side::AtDecimal, 0x05),
    ] {
        let math = Math::new(table(
            vec![vec![
                Node::variable('a'),
                Node::variable('b'),
                Node::variable('c'),
                Node::variable('d'),
                Node::variable('e'),
                Node::variable('f'),
            ]],
            None,
            MatrixKind::Matrix,
            side,
            false,
        ));
        let bytes = write_bare(&math);
        let record = [0x05, 0x00, 0x01, horizontal, 0x01, 0x01, 0x06];
        assert!(
            holds(&bytes, &record),
            "the one-row matrix centres vertically and keeps its column alignment: {bytes:02x?}"
        );
    }

    let math = Math::new(table(
        vec![
            vec![Node::variable('a'), Node::variable('b')],
            vec![Node::variable('c'), Node::variable('d')],
        ],
        None,
        MatrixKind::Matrix,
        Side::Center,
        false,
    ));
    let bytes = write_bare(&math);
    let record = [0x05, 0x00, 0x01, 0x02, 0x01, 0x02, 0x02];
    assert!(
        holds(&bytes, &record),
        "the two-by-two matrix centres its rows and columns: {bytes:02x?}"
    );
}

#[test]
fn a_pile_carries_math_types_vertical_alignment() {
    for (side, horizontal) in [
        (Side::Center, 0x02),
        (Side::Left, 0x01),
        (Side::Right, 0x03),
    ] {
        let math = Math::new(table(
            vec![vec![Node::variable('a')], vec![Node::variable('b')]],
            None,
            MatrixKind::Pile,
            side,
            false,
        ));
        let bytes = write_bare(&math);
        let record = [0x04, 0x00, horizontal, 0x01];
        assert!(
            holds(&bytes, &record),
            "the pile centres vertically and keeps its horizontal alignment: {bytes:02x?}"
        );
    }
}

#[test]
fn a_table_carries_every_vertical_alignment() {
    for (align, vertical) in [
        (VerticalAlign::Top, 0x00),
        (VerticalAlign::Center, 0x01),
        (VerticalAlign::Bottom, 0x02),
        (VerticalAlign::Centered, 0x03),
        (VerticalAlign::Axis, 0x04),
    ] {
        let mut pile = Matrix::empty(2, 1);
        pile.kind = MatrixKind::Pile;
        pile.rows[0][0] = Node::variable('a');
        pile.rows[1][0] = Node::variable('b');
        pile.stack_align = align;
        let bytes = write_bare(&Math::new(Node::Matrix(Box::new(pile))));
        let record = [0x04, 0x00, 0x02, vertical];
        assert!(holds(&bytes, &record), "a pile: {align:?}: {bytes:02x?}");
    }

    let mut matrix = Matrix::empty(1, 2);
    matrix.rows[0][0] = Node::variable('a');
    matrix.rows[0][1] = Node::variable('b');
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.stack_align = VerticalAlign::Bottom;
    let bytes = write_bare(&Math::new(Node::Matrix(Box::new(matrix))));
    let record = [0x05, 0x00, 0x02, 0x02, 0x01, 0x01, 0x02];
    assert!(
        holds(&bytes, &record),
        "a table's vertical alignment: {bytes:02x?}"
    );
}

#[test]
fn the_reported_state_vector_is_a_pile_with_centred_rows() {
    // Pandoc puts the gathered environment in OMML as a plain one-column m:m, so the outer
    // node is a Matrix. The inner row vectors are one-row matrices.
    let row = || {
        Node::Matrix(Box::new(Matrix {
            rows: vec![vec![
                Node::variable('a'),
                Node::variable('b'),
                Node::variable('c'),
                Node::variable('d'),
                Node::variable('e'),
                Node::variable('f'),
            ]],
            line_spacings: vec![None; 1],
            delims: None,
            kind: MatrixKind::Matrix,
            align: Side::Center,
            columns: Vec::new(),
            stack_align: VerticalAlign::Center,
            cell_align: VerticalAlign::Center,
            row_lines: vec![LineStyle::None; 2],
            col_lines: vec![LineStyle::None; 7],
        }))
    };
    let math = Math::new(Node::Matrix(Box::new(Matrix {
        rows: vec![vec![row()], vec![row()]],
        line_spacings: vec![None; 2],
        delims: None,
        kind: MatrixKind::Matrix,
        align: Side::Center,
        columns: Vec::new(),
        stack_align: VerticalAlign::Center,
        cell_align: VerticalAlign::Center,
        row_lines: vec![LineStyle::None; 3],
        col_lines: vec![LineStyle::None; 2],
    })));
    let bytes = write_bare(&math);

    assert!(
        holds(&bytes, &[0x04, 0x00, 0x02, 0x01]),
        "the gathered equation is a pile: {bytes:02x?}"
    );
    let row = [0x05, 0x00, 0x01, 0x02, 0x01, 0x01, 0x06];
    let rows = bytes
        .windows(row.len())
        .filter(|window| *window == row)
        .count();
    assert_eq!(
        rows, 2,
        "both one-row matrices centre vertically and keep six columns: {bytes:02x?}"
    );
}

// -------------------------------------------------------------- double bar fences

/// The name MathType records for the two glyphs of a double-bar fence: private MTCodes in the
/// fences face, since neither glyph has a Unicode character the faces the stream names draw.
const DOUBLE_BAR_OPEN: [u8; 5] = [0x02, 0x00, 0x96, 0x09, 0xEC];
const DOUBLE_BAR_CLOSE: [u8; 5] = [0x02, 0x00, 0x96, 0x0A, 0xEC];

/// A character record writing the parallel sign itself, which MathType cannot draw.
const PLAIN_PARALLEL: [u8; 5] = [0x02, 0x00, 0x86, 0x25, 0x22];

fn parallel(class: Class) -> Node {
    ch('\u{2225}', class, Font::Upright)
}

#[test]
fn a_parallel_fence_is_written_as_the_double_bar_template() {
    let math = Math::new(fence(
        Delim::Custom('\u{2225}'),
        Delim::Custom('\u{2225}'),
        Node::variable('x'),
    ));
    let bytes = write_bare(&math);

    assert!(
        holds(&bytes, &[0x03, 0x00, 0x05, 0x03, 0x00]),
        "both sides draw the double-bar template: {bytes:02x?}"
    );
    assert!(
        holds(&bytes, &DOUBLE_BAR_OPEN) && holds(&bytes, &DOUBLE_BAR_CLOSE),
        "the decorations are MathType's private glyphs: {bytes:02x?}"
    );
    assert!(
        !holds(&bytes, &PLAIN_PARALLEL),
        "the parallel sign is not written as a character: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    let expected = Node::row([fence(
        Delim::DoubleBar,
        Delim::DoubleBar,
        Node::variable('x'),
    )]);
    assert_eq!(
        read_back.body, expected,
        "the fence reads back as a double bar"
    );
}

#[test]
fn every_spelling_of_the_double_bar_fence_writes_the_private_glyphs() {
    for (label, open, close) in [
        ("Norm", Delim::Norm, Delim::Norm),
        ("DoubleBar", Delim::DoubleBar, Delim::DoubleBar),
        (
            "Custom double vertical line",
            Delim::Custom('\u{2016}'),
            Delim::Custom('\u{2016}'),
        ),
    ] {
        let math = Math::new(fence(open, close, Node::variable('x')));
        let bytes = write_bare(&math);
        assert!(
            holds(&bytes, &[0x03, 0x00, 0x05, 0x03, 0x00]),
            "`{label}` draws the double-bar template: {bytes:02x?}"
        );
        assert!(
            holds(&bytes, &DOUBLE_BAR_OPEN) && holds(&bytes, &DOUBLE_BAR_CLOSE),
            "`{label}` writes MathType's private glyphs: {bytes:02x?}"
        );
        assert!(
            !holds(&bytes, &[0x02, 0x00, 0x96, 0x16, 0x20]),
            "`{label}` keeps the double vertical line out of the decoration records: {bytes:02x?}"
        );
        let read_back = parse_bare(&bytes).expect("the written stream reads");
        assert_eq!(
            read_back.body,
            Node::row([fence(
                Delim::DoubleBar,
                Delim::DoubleBar,
                Node::variable('x')
            )]),
            "`{label}` reads back as a double-bar fence"
        );
    }
}

#[test]
fn one_sided_double_bars_write_their_own_variation_and_glyph() {
    let left = write_bare(&Math::new(fence(
        Delim::DoubleBar,
        Delim::None,
        Node::variable('x'),
    )));
    assert!(
        holds(&left, &[0x03, 0x00, 0x05, 0x01, 0x00]),
        "the left side alone draws the left variation: {left:02x?}"
    );
    assert!(
        holds(&left, &DOUBLE_BAR_OPEN) && !holds(&left, &DOUBLE_BAR_CLOSE),
        "the left side alone writes the opening glyph: {left:02x?}"
    );

    let right = write_bare(&Math::new(fence(
        Delim::None,
        Delim::DoubleBar,
        Node::variable('x'),
    )));
    assert!(
        holds(&right, &[0x03, 0x00, 0x05, 0x02, 0x00]),
        "the right side alone draws the right variation: {right:02x?}"
    );
    assert!(
        holds(&right, &DOUBLE_BAR_CLOSE) && !holds(&right, &DOUBLE_BAR_OPEN),
        "the right side alone writes the closing glyph: {right:02x?}"
    );
}

#[test]
fn a_pair_of_parallel_signs_is_written_as_the_double_bar_fence() {
    let math = Math::new(Node::row([
        ch('D', Class::Ord, Font::Italic),
        ch('=', Class::Rel, Font::Upright),
        parallel(Class::Rel),
        Node::variable('x'),
        parallel(Class::Rel),
    ]));
    let bytes = write_bare(&math);

    assert!(
        holds(&bytes, &[0x03, 0x00, 0x05, 0x03, 0x00]),
        "the pair draws the double-bar template: {bytes:02x?}"
    );
    assert!(
        holds(&bytes, &DOUBLE_BAR_OPEN)
            && holds(&bytes, &DOUBLE_BAR_CLOSE)
            && !holds(&bytes, &PLAIN_PARALLEL),
        "the pair writes MathType's glyphs instead of characters: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    let expected = Node::row([
        ch('D', Class::Ord, Font::Italic),
        ch('=', Class::Rel, Font::Upright),
        fence(Delim::DoubleBar, Delim::DoubleBar, Node::variable('x')),
    ]);
    assert_eq!(
        read_back.body, expected,
        "the material between the signs becomes the fence body"
    );
    assert_eq!(
        write_bare(&read_back),
        bytes,
        "writing the read-back reproduces the bytes"
    );
}

#[test]
fn two_pairs_of_parallel_signs_write_two_fences() {
    let math = Math::new(Node::row([
        parallel(Class::Rel),
        Node::variable('a'),
        parallel(Class::Rel),
        ch('+', Class::Bin, Font::Upright),
        parallel(Class::Rel),
        Node::variable('b'),
        parallel(Class::Rel),
    ]));
    let bytes = write_bare(&math);

    let templates = bytes
        .windows(5)
        .filter(|window| *window == [0x03, 0x00, 0x05, 0x03, 0x00])
        .count();
    assert_eq!(
        templates, 2,
        "each pair draws its own template: {bytes:02x?}"
    );
    assert!(
        !holds(&bytes, &PLAIN_PARALLEL),
        "no parallel sign is left as a character: {bytes:02x?}"
    );
}

#[test]
fn an_unpaired_parallel_sign_keeps_its_character_record() {
    let math = Math::new(Node::row([
        Node::variable('a'),
        parallel(Class::Rel),
        Node::variable('b'),
    ]));
    let bytes = write_bare(&math);

    assert!(
        holds(&bytes, &PLAIN_PARALLEL),
        "a single sign keeps the character record: {bytes:02x?}"
    );
    assert!(
        !holds(&bytes, &[0x03, 0x00, 0x05]),
        "a single sign draws no fence: {bytes:02x?}"
    );
}

#[test]
fn a_scripted_closing_sign_draws_the_fence_and_then_its_script() {
    let sup = ch('2', Class::Ord, Font::Upright);
    let math = Math::new(Node::row([
        parallel(Class::Rel),
        Node::variable('b'),
        scripts(parallel(Class::Rel), None, Some(sup.clone())),
    ]));
    let bytes = write_bare(&math);

    assert!(
        holds(&bytes, &[0x03, 0x00, 0x05, 0x03, 0x00]),
        "the scripted pair draws the double-bar template: {bytes:02x?}"
    );
    assert!(
        !holds(&bytes, &PLAIN_PARALLEL),
        "neither sign is left as a character: {bytes:02x?}"
    );
    assert!(
        holds(&bytes, &[0x03, 0x00, 0x1C, 0x00, 0x00]),
        "the script follows the fence as a superscript template: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    let expected = Node::row([scripts(
        fence(Delim::DoubleBar, Delim::DoubleBar, Node::variable('b')),
        None,
        Some(sup),
    )]);
    assert_eq!(
        read_back.body, expected,
        "the sign's script attaches to the fence"
    );
    assert_eq!(
        write_bare(&read_back),
        bytes,
        "writing the read-back reproduces the bytes"
    );
}

#[test]
fn a_text_run_with_a_pair_of_parallel_signs_writes_the_fence() {
    let math = Math::new(Node::Text(Box::new(TextRun {
        text: "\u{2225}x\u{2225}".to_owned(),
        font: Font::Upright,
    })));
    let bytes = write_bare(&math);

    assert!(
        holds(&bytes, &[0x03, 0x00, 0x05, 0x03, 0x00])
            && holds(&bytes, &DOUBLE_BAR_OPEN)
            && holds(&bytes, &DOUBLE_BAR_CLOSE)
            && !holds(&bytes, &PLAIN_PARALLEL),
        "a run's pair draws the double-bar template: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(
        read_back.body,
        Node::row([fence(
            Delim::DoubleBar,
            Delim::DoubleBar,
            ch('x', Class::Ord, Font::Upright),
        )]),
        "the run reads back as the fence"
    );
    assert_eq!(
        write_bare(&read_back),
        bytes,
        "writing the read-back reproduces the bytes"
    );
}

#[test]
fn a_mixed_fence_writes_the_private_glyph_on_the_double_bar_side() {
    let math = Math::new(fence(
        Delim::Paren,
        Delim::Custom('\u{2225}'),
        Node::variable('x'),
    ));
    let bytes = write_bare(&math);

    assert!(
        holds(&bytes, &[0x02, 0x00, 0x96, 0x28, 0x00]),
        "the parenthesis side keeps its own glyph: {bytes:02x?}"
    );
    assert!(
        holds(&bytes, &DOUBLE_BAR_CLOSE),
        "the double-bar side takes MathType's private glyph: {bytes:02x?}"
    );
}

#[test]
fn a_limits_node_without_material_writes_only_its_base() {
    let math = Math::new(limits(Node::variable('x'), None, None));
    let bytes = write_bare(&math);

    assert!(
        !holds(&bytes, &[0x03, 0x00, 0x17, 0x00, 0x00]),
        "a limits node with no limits must not write an empty limits template: {bytes:02x?}"
    );
    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(
        read_back,
        Math::new(Node::row([Node::variable('x')])),
        "the base is what remains after reading"
    );
}

#[test]
fn a_limits_template_sets_its_limits_at_the_script_size() {
    let math = Math::new(Node::row([limits(
        Node::row([
            ch('m', Class::Ord, Font::Upright),
            ch('i', Class::Ord, Font::Upright),
            ch('n', Class::Ord, Font::Upright),
        ]),
        Some(Node::variable('n')),
        None,
    )]));
    let bytes = write_bare(&math);

    // MathType keeps the base of a limits template at the enclosing size, sets the limits at the
    // subscript size, and returns the list to its own size after the template. The size record
    // follows the base line.
    let template = [
        0x03, 0x00, 0x17, 0x10, 0x00, // template 23, lower limit, limits
        0x01, 0x00, // base line
        0x02, 0x00, 0x81, 0x6D, 0x00, // `m`
        0x02, 0x00, 0x81, 0x69, 0x00, // `i`
        0x02, 0x00, 0x81, 0x6E, 0x00, // `n`
        0x00, // end of the base line
        0x0B, // limits type size
        0x01, 0x00, 0x02, 0x00, 0x83, 0x6E, 0x00, 0x00, // lower limit `n`
        0x01, 0x01, // upper line, not drawn
        0x00, // end of the template
        0x0A, // back to full type size
    ];
    assert!(
        holds(&bytes, &template),
        "the limits template sets its limit at the script size: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(read_back, math, "the tree survives the added records");
    assert_eq!(
        write_bare(&read_back),
        bytes,
        "writing the read-back reproduces the bytes"
    );
}

#[test]
fn a_large_operator_sets_its_limits_at_the_script_size() {
    let math = mt_tex::parse("\\int_0^t").expect("the source parses");
    let bytes = write_bare(&math);

    // MathType writes the operator template as the main slot, the limits' type size, the lower
    // and upper limit slots, the symbol size of the operator glyph, the glyph itself, and the
    // record that returns the list to its own size after the template.
    let template = [
        0x03, 0x00, 0x0F, 0x31, 0x00, // template 15, both limits, integral
        0x01, 0x01, // main line, not drawn
        0x0B, // limits type size
        0x01, 0x00, 0x02, 0x00, 0x88, 0x30, 0x00, 0x00, // lower limit `0`
        0x01, 0x00, 0x02, 0x00, 0x83, 0x74, 0x00, 0x00, // upper limit `t`
        0x0D, // the operator glyph's symbol size
        0x02, 0x04, 0x86, 0x2B, 0x22, 0xF2, // the integral glyph
        0x00, // end of the template
        0x0A, // back to full type size
    ];
    assert!(
        holds(&bytes, &template),
        "the integral's limits carry the script size: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(read_back, math, "the tree survives the added records");
    assert_eq!(
        write_bare(&read_back),
        bytes,
        "writing the read-back reproduces the bytes"
    );
}

#[test]
fn a_large_operator_in_a_script_slot_steps_down_from_the_enclosing_size() {
    let math = mt_tex::parse("x^{\\int_0^t}").expect("the source parses");
    let bytes = write_bare(&math);

    let template = [
        0x03, 0x00, 0x0F, 0x31, 0x00, // template 15, both limits, integral
        0x01, 0x01, // main line, not drawn
        0x0C, // limits one size below the script slot they sit in
        0x01, 0x00, 0x02, 0x00, 0x88, 0x30, 0x00, 0x00, // lower limit `0`
        0x01, 0x00, 0x02, 0x00, 0x83, 0x74, 0x00, 0x00, // upper limit `t`
        0x0D, // the operator glyph's symbol size
        0x02, 0x04, 0x86, 0x2B, 0x22, 0xF2, // the integral glyph
        0x00, // end of the template
        0x0B, // back to the script size of the enclosing slot
    ];
    assert!(
        holds(&bytes, &template),
        "a nested integral steps down and back up: {bytes:02x?}"
    );

    let read_back = parse_bare(&bytes).expect("the written stream reads");
    assert_eq!(read_back, math, "the tree survives the added records");
}

#[test]
fn stacked_limits_carry_the_script_size() {
    let stacked = |ch: char| {
        Math::new(big(
            Node::symbol(ch, Class::Op),
            Some(Node::variable('k')),
            Some(Node::variable('n')),
            true,
        ))
    };
    let sum = write_bare(&stacked('\u{2211}'));
    let template = [
        0x03, 0x00, 0x10, 0x70, 0x00, // template 16, both limits stacked, summation
        0x01, 0x01, // main line, not drawn
        0x0B, // limits type size
        0x01, 0x00, 0x02, 0x00, 0x83, 0x6B, 0x00, 0x00, // lower limit `k`
        0x01, 0x00, 0x02, 0x00, 0x83, 0x6E, 0x00, 0x00, // upper limit `n`
        0x0D, // the operator glyph's symbol size
        0x02, 0x04, 0x86, 0x11, 0x22, 0xE5, // the summation glyph
        0x00, // end of the template
        0x0A, // back to full type size
    ];
    assert!(
        holds(&sum, &template),
        "a summation's stacked limits carry the script size: {sum:02x?}"
    );

    let integral = write_bare(&stacked('\u{222B}'));
    let template = [
        0x03, 0x00, 0x0F, 0x71, 0x00, // template 15, both limits stacked, integral
        0x01, 0x01, // main line, not drawn
        0x0B, // limits type size
        0x01, 0x00, 0x02, 0x00, 0x83, 0x6B, 0x00, 0x00, // lower limit `k`
        0x01, 0x00, 0x02, 0x00, 0x83, 0x6E, 0x00, 0x00, // upper limit `n`
        0x0D, // the operator glyph's symbol size
        0x02, 0x04, 0x86, 0x2B, 0x22, 0xF2, // the integral glyph
        0x00, // end of the template
        0x0A, // back to full type size
    ];
    assert!(
        holds(&integral, &template),
        "an integral's stacked limits carry the script size: {integral:02x?}"
    );
}

#[test]
fn a_labelled_horizontal_brace_is_written_as_math_types_brace_template() {
    let math = Math::new(limits(
        accent(AccentKind::UnderBrace, Node::variable('x'), true),
        Some(Node::variable('T')),
        None,
    ));
    let bytes = write_bare(&math);

    // Template 24, variation 0: the brace under its main slot, with the label in the small slot.
    let records = [
        0x03, 0x00, 0x18, 0x00, 0x00, // template 24, variation 0
        0x01, 0x00, // main slot line
        0x02, 0x00, 0x83, 0x78, 0x00, // `x`
        0x00, // end of the main slot
        0x0B, // the small slot is written at subscript size
        0x01, 0x00, // small slot line
        0x02, 0x00, 0x83, 0x54, 0x00, // `T`
        0x00, // end of the small slot
        0x0A, // the brace returns to the size outside the template first
        0x02, 0x00, 0x96, 0x38, 0xFE, // the under brace MathType names, in the fences face
        0x00, // end of the template
    ];
    assert!(
        bytes.windows(records.len()).any(|window| window == records),
        "the labelled brace is the brace template with its small slot: {bytes:02x?}"
    );

    let read = parse_bare(&bytes).expect("the stream reads");
    assert_eq!(
        read.body,
        Node::row([limits(
            accent(AccentKind::UnderBrace, Node::variable('x'), true),
            Some(Node::variable('T')),
            None,
        )])
    );
    assert_eq!(
        write_bare(&read),
        bytes,
        "the read-back writes the same bytes"
    );
}

#[test]
fn a_script_on_a_brace_accent_is_written_as_the_small_slot() {
    let math = Math::new(scripts(
        accent(AccentKind::UnderBrace, Node::variable('x'), true),
        Some(Node::variable('T')),
        None,
    ));
    let bytes = write_bare(&math);
    assert!(
        bytes
            .windows(4)
            .any(|window| window == [0x03, 0x00, 0x18, 0x00]),
        "a subscript on an underbrace is written as the brace's small slot: {bytes:02x?}"
    );

    let read = parse_bare(&bytes).expect("the stream reads");
    assert_eq!(
        read.body,
        Node::row([limits(
            accent(AccentKind::UnderBrace, Node::variable('x'), true),
            Some(Node::variable('T')),
            None,
        )])
    );
}

#[test]
fn an_overbrace_label_uses_the_upper_variation() {
    let math = Math::new(limits(
        accent(AccentKind::OverBrace, Node::variable('x'), false),
        None,
        Some(Node::variable('T')),
    ));
    let bytes = write_bare(&math);
    assert!(
        bytes
            .windows(4)
            .any(|window| window == [0x03, 0x00, 0x18, 0x01]),
        "an overbrace label is written with variation 1: {bytes:02x?}"
    );
    assert!(
        bytes
            .windows(5)
            .any(|window| window == [0x02, 0x00, 0x96, 0x37, 0xFE]),
        "an overbrace carries the glyph MathType names: {bytes:02x?}"
    );
}

#[test]
fn a_bare_horizontal_brace_carries_math_types_brace_glyph() {
    for (kind, under, glyph) in [
        (AccentKind::UnderBrace, true, [0x02, 0x00, 0x96, 0x38, 0xFE]),
        (AccentKind::OverBrace, false, [0x02, 0x00, 0x96, 0x37, 0xFE]),
    ] {
        let math = Math::new(accent(kind, Node::variable('x'), under));
        let bytes = write_bare(&math);
        assert!(
            bytes.windows(glyph.len()).any(|window| window == glyph),
            "{kind:?} carries the brace glyph MathType names: {bytes:02x?}"
        );

        let read = parse_bare(&bytes).expect("the stream reads");
        assert_eq!(
            write_bare(&read),
            bytes,
            "{kind:?} writes the same bytes after a read"
        );
    }
}

#[test]
fn a_labelled_horizontal_bracket_uses_its_own_template() {
    let math = Math::new(limits(
        accent(AccentKind::UnderBracket, Node::variable('x'), true),
        Some(Node::variable('T')),
        None,
    ));
    let bytes = write_bare(&math);
    assert!(
        bytes
            .windows(4)
            .any(|window| window == [0x03, 0x00, 0x19, 0x00]),
        "a horizontal bracket is template 25: {bytes:02x?}"
    );
    assert!(
        bytes
            .windows(7)
            .any(|window| window == [0x0A, 0x02, 0x00, 0x96, 0x0C, 0xEC, 0x00]),
        "a horizontal bracket restores the template's size before its decoration: {bytes:02x?}"
    );
    let read = parse_bare(&bytes).expect("the stream reads");
    assert_eq!(
        read.body,
        Node::row([limits(
            accent(AccentKind::UnderBracket, Node::variable('x'), true),
            Some(Node::variable('T')),
            None,
        )])
    );
}

#[test]
fn an_over_bracket_label_uses_the_upper_variation_and_glyph() {
    let math = Math::new(limits(
        accent(AccentKind::OverBracket, Node::variable('x'), false),
        None,
        Some(Node::variable('T')),
    ));
    let bytes = write_bare(&math);
    assert!(
        bytes
            .windows(4)
            .any(|window| window == [0x03, 0x00, 0x19, 0x01]),
        "an over bracket label is written with variation 1: {bytes:02x?}"
    );
    assert!(
        bytes
            .windows(7)
            .any(|window| window == [0x0A, 0x02, 0x00, 0x96, 0x0D, 0xEC, 0x00]),
        "an over bracket carries the glyph MathType names: {bytes:02x?}"
    );
    let read = parse_bare(&bytes).expect("the stream reads");
    assert_eq!(
        read.body,
        Node::row([limits(
            accent(AccentKind::OverBracket, Node::variable('x'), false),
            None,
            Some(Node::variable('T')),
        )])
    );
}

#[test]
fn a_bare_horizontal_bracket_carries_math_types_bracket_glyph() {
    for (kind, under, glyph) in [
        (
            AccentKind::UnderBracket,
            true,
            [0x02, 0x00, 0x96, 0x0C, 0xEC],
        ),
        (
            AccentKind::OverBracket,
            false,
            [0x02, 0x00, 0x96, 0x0D, 0xEC],
        ),
    ] {
        let math = Math::new(accent(kind, Node::variable('x'), under));
        let bytes = write_bare(&math);
        assert!(
            bytes.windows(glyph.len()).any(|window| window == glyph),
            "{kind:?} carries the bracket glyph MathType names: {bytes:02x?}"
        );

        let read = parse_bare(&bytes).expect("the stream reads");
        assert_eq!(
            read.body,
            Node::row([accent(kind, Node::variable('x'), under)]),
            "{kind:?} reads back as the same accent"
        );
        assert_eq!(
            write_bare(&read),
            bytes,
            "{kind:?} writes the same bytes after a read"
        );
    }
}

#[test]
fn an_empty_brace_label_keeps_the_limits_template() {
    // A drawn but empty label has no small-slot form, so it stays a limit around the brace.
    let math = mt_tex::parse("\\underbrace{x}_{}").unwrap();
    let bytes = write_bare(&math);
    assert!(
        bytes.windows(3).any(|window| window == [0x03, 0x00, 0x17]),
        "the empty label is written through the limits template: {bytes:02x?}"
    );
    let read = parse_bare(&bytes).expect("the stream reads");
    assert_eq!(
        write_bare(&read),
        bytes,
        "the read-back writes the same bytes"
    );
}

#[test]
fn a_script_inside_a_brace_label_steps_down_from_the_label_size() {
    let math = mt_tex::parse("\\underbrace{x}_{y^2}").unwrap();
    let bytes = write_bare(&math);
    // Superscript template 28, then the sub-subscript size record, inside the small slot.
    assert!(
        bytes
            .windows(6)
            .any(|window| window == [0x03, 0x00, 0x1C, 0x00, 0x00, 0x0C]),
        "a script inside the label is set one size below the label: {bytes:02x?}"
    );
}
