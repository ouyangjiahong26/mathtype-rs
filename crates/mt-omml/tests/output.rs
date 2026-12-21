//! Output fixtures: namespace declarations and escaping in what the writers emit.

use mt_core::{
    Char, Class, Delim, Fence, FenceAlign, Font, Frac, FracKind, Math, Matrix, Node, Scripts, Sqrt,
    Styled,
};
use mt_omml::parse;

// The writers carry a loss report; these fixtures assert the markup alone.
fn write(math: &Math) -> String {
    mt_omml::write(math).into_value()
}

fn write_paragraph(math: &Math, align: Option<&str>) -> String {
    mt_omml::write_paragraph(math, align).into_value()
}

/// An expression using most of the tree.
fn sample() -> Math {
    Math::new(Node::row([
        Node::variable('x'),
        Node::symbol('=', Class::Rel),
        Node::Frac(Box::new(Frac {
            num: Node::text("a < b"),
            den: Node::variable('c'),
            kind: FracKind::Bar,
            small: false,
        })),
        Node::Scripts(Box::new(Scripts {
            base: Node::variable('y'),
            sub: Some(Node::text("1 & 2")),
            sup: None,
            precedes: false,
        })),
        Node::Fence(Box::new(Fence {
            open: Delim::Paren,
            close: Delim::Paren,
            body: Node::variable('z'),
            align: FenceAlign::Axis,
        })),
    ]))
}

#[test]
fn the_document_declares_the_office_math_namespace() {
    let document = write(&sample());
    assert!(
        document.starts_with(
            "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">"
        ),
        "{document}"
    );
    assert!(document.ends_with("</m:oMath>"), "{document}");
    assert!(document.contains("<m:r><m:t>x</m:t></m:r>"), "{document}");
    // The namespace is declared once, on the root, not on every element.
    assert_eq!(document.matches("xmlns:m=").count(), 1, "{document}");
    // Every element is written in the `m` namespace, so a Word document can pasted it as is.
    for element in ["<m:f>", "<m:sSub>", "<m:d>", "<m:num>", "<m:den>", "<m:e>"] {
        assert!(
            document.contains(element),
            "missing {element} in {document}"
        );
    }
}

#[test]
fn a_paragraph_declares_the_namespace_and_its_justification() {
    let document = write_paragraph(&sample(), Some("center"));
    assert!(
        document.starts_with(
            "<m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">"
        ),
        "{document}"
    );
    assert!(
        document.contains("<m:oMathParaPr><m:jc m:val=\"center\"/></m:oMathParaPr>"),
        "{document}"
    );
    assert!(document.contains("<m:oMath>"), "{document}");
    assert!(document.ends_with("</m:oMath></m:oMathPara>"), "{document}");
    assert_eq!(parse(&document).unwrap().body, sample().body);

    let bare = write_paragraph(&sample(), None);
    assert!(!bare.contains("oMathParaPr"), "{bare}");
    assert!(!bare.contains("m:jc"), "{bare}");

    let left = write_paragraph(&sample(), Some("left"));
    assert!(left.contains("m:jc m:val=\"left\""), "{left}");
    // An unknown justification is written as centred rather than passed on.
    let fallback = write_paragraph(&sample(), Some("diagonal"));
    assert!(fallback.contains("m:jc m:val=\"center\""), "{fallback}");
}

#[test]
fn text_content_is_escaped() {
    let equation = Math::new(Node::row([
        Node::text("a < b & c > \"d\" 'e'"),
        Node::variable('x'),
    ]));
    let document = write(&equation);
    for escaped in ["&lt;", "&amp;", "&gt;", "&quot;", "&apos;"] {
        assert!(
            document.contains(escaped),
            "missing {escaped} in {document}"
        );
    }
    for raw in ["a < b", "& c", "> \"d\"", "'e'"] {
        assert!(!document.contains(raw), "unescaped {raw} in {document}");
    }
    assert_eq!(parse(&document).unwrap().body, equation.body);
}

#[test]
fn attribute_values_are_escaped() {
    let equation = Math::new(Node::Fence(Box::new(Fence {
        open: Delim::Custom('&'),
        close: Delim::Custom('"'),
        body: Node::variable('x'),
        align: FenceAlign::Axis,
    })));
    let document = write(&equation);
    assert!(
        document.contains("<m:begChr m:val=\"&amp;\"/>"),
        "{document}"
    );
    assert!(
        document.contains("<m:endChr m:val=\"&quot;\"/>"),
        "{document}"
    );
    assert_eq!(parse(&document).unwrap().body, equation.body);
}

#[test]
fn a_proper_inclusion_relation_is_written_as_a_plain_character() {
    for ch in ['\u{228A}', '\u{228B}', '\u{2ACB}', '\u{2ACC}'] {
        let math = Math::new(Node::symbol(ch, mt_core::faces::class_of_char(ch)));
        let document = write(&math);
        assert!(
            document.contains(&format!("<m:t>{ch}</m:t>")),
            "{ch:?} missing from {document}"
        );
        assert!(!document.contains("double-struck"), "{document}");
    }
}

#[test]
fn text_that_needs_its_whitespace_asks_for_it() {
    let padded = write(&Math::new(Node::text(" a ")));
    assert!(
        padded.contains("<m:t xml:space=\"preserve\"> a </m:t>"),
        "{padded}"
    );
    let plain = write(&Math::new(Node::text("a")));
    assert!(plain.contains("<m:t>a</m:t>"), "{plain}");
    assert!(!plain.contains("xml:space"), "{plain}");
}

#[test]
fn a_kept_markup_node_is_written_as_escaped_text() {
    let document = write(&Math::new(Node::Error("x < y & \"z\"".to_owned())));
    assert!(document.contains("<m:nor m:val=\"1\"/>"), "{document}");
    assert!(
        document.contains("x &lt; y &amp; &quot;z&quot;"),
        "{document}"
    );
}

#[test]
fn every_face_produces_run_properties() {
    // A variable is italic by default, so it needs no properties at all.
    assert!(write(&Math::new(Node::variable('x'))).contains("<m:r><m:t>x</m:t></m:r>"));
    for (font, expected) in [
        (Font::Upright, "<m:rPr><m:sty m:val=\"p\"/></m:rPr>"),
        (Font::Bold, "<m:rPr><m:sty m:val=\"b\"/></m:rPr>"),
        (
            Font::Monospace,
            "<m:rPr><m:scr m:val=\"monospace\"/><m:sty m:val=\"p\"/></m:rPr>",
        ),
    ] {
        let document = write(&Math::new(Node::Char(Char::new('R', Class::Ord, font))));
        assert!(document.contains(expected), "{font:?} in {document}");
    }
    // Literal text is marked as normal text so that it does not read back as a variable.
    let document = write(&Math::new(Node::text("abc")));
    assert!(
        document.contains("<m:rPr><m:nor m:val=\"1\"/><m:sty m:val=\"p\"/></m:rPr>"),
        "{document}"
    );
    assert!(
        write(&Math::new(Node::text("abc"))).contains("<m:t>abc</m:t>"),
        "{document}"
    );
}

#[test]
fn an_upright_wrapper_marks_its_variables_upright() {
    let equation = Math::new(Node::Styled(Box::new(
        Styled::new(Node::row([Node::variable('x')])).with_font(Font::Upright),
    )));
    let document = write(&equation);
    assert!(
        document.contains("<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>x</m:t></m:r>"),
        "{document}"
    );
}

#[test]
fn an_upright_wrapper_marks_the_letters_of_its_templates_upright() {
    let equation = Math::new(Node::Styled(Box::new(
        Styled::new(Node::Frac(Box::new(Frac {
            num: Node::variable('a'),
            den: Node::variable('b'),
            kind: FracKind::Bar,
            small: false,
        })))
        .with_font(Font::Upright),
    )));
    let document = write(&equation);
    for letter in ['a', 'b'] {
        let run = format!("<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>{letter}</m:t></m:r>");
        assert!(document.contains(&run), "{document}");
    }
}

#[test]
fn an_inner_face_wrapper_stops_the_upright_marking() {
    let equation = Math::new(Node::Styled(Box::new(
        Styled::new(Node::Styled(Box::new(
            Styled::new(Node::variable('x')).with_font(Font::Bold),
        )))
        .with_font(Font::Upright),
    )));
    let document = write(&equation);
    assert!(document.contains("<m:r><m:t>x</m:t></m:r>"), "{document}");
    assert!(!document.contains("m:sty m:val=\"p\""), "{document}");
}

#[test]
fn a_wrapper_for_another_face_keeps_its_variables_as_written() {
    for font in [Font::Italic, Font::Bold] {
        let document = write(&Math::new(Node::Styled(Box::new(
            Styled::new(Node::variable('x')).with_font(font),
        ))));
        assert!(
            document.contains("<m:r><m:t>x</m:t></m:r>"),
            "{font:?}: {document}"
        );
        assert!(!document.contains("m:rPr"), "{font:?}: {document}");
    }
}

#[test]
fn writing_is_idempotent() {
    let once = write(&sample());
    assert_eq!(once, write(&parse(&once).unwrap()));
    let paragraph = write_paragraph(&sample(), Some("right"));
    let read = parse(&paragraph).unwrap();
    assert_eq!(write(&read), write(&parse(&write(&read)).unwrap()));
}

#[test]
fn control_characters_are_dropped_not_written_raw() {
    // `U+0001`..`U+0008` are illegal in XML 1.0; tab, line feed and carriage return are kept.
    let equation = Math::new(Node::row([Node::text("a\u{0001}b\u{0007}c\td\ne\rf")]));
    let document = write(&equation);
    for forbidden in ['\u{0001}', '\u{0007}'] {
        assert!(
            !document.contains(forbidden),
            "illegal character {forbidden:?} written raw in {document}"
        );
    }
    // Tab and line feed survive raw; carriage return must be escaped (`&#13;`) because XML
    // parsers normalize a raw CR to LF, which would silently lose the character.
    assert!(document.contains('\t'), "tab dropped in {document}");
    assert!(document.contains('\n'), "line feed dropped in {document}");
    assert!(
        document.contains("&#13;"),
        "carriage return neither escaped nor kept in {document}"
    );
    // What the writer emits is well-formed enough for the reader to take back, whitespace
    // intact (`parse` unwraps a single-run body).
    let read = parse(&document).unwrap();
    assert_eq!(read.body, Node::text("abc\td\ne\rf"));
}

#[test]
fn a_radical_without_index_still_writes_the_degree_element() {
    // `m:deg` is a required child of `m:rad`. LibreOffice's importer takes the children by
    // position, so a missing degree makes it read the radicand as the degree and the equation
    // comes in as `sqrt <?>`: an empty box under the radical.
    let equation = Math::new(Node::Sqrt(Box::new(Sqrt::square(Node::variable('x')))));
    let document = write(&equation);
    assert!(
        document.contains("<m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/>"),
        "the hidden degree is still written as an empty element: {document}"
    );
    // With an index the degree carries it, as before.
    let indexed = Math::new(Node::Sqrt(Box::new(Sqrt {
        index: Some(Node::variable('n')),
        radicand: Node::variable('x'),
    })));
    let document = write(&indexed);
    assert!(document.contains("<m:degHide m:val=\"0\"/></m:radPr><m:deg>"));
    assert!(!document.contains("<m:deg/>"));
    // Both read back to what was written.
    assert_eq!(parse(&document).unwrap().body, indexed.body);
    let without_index = write(&equation);
    assert_eq!(parse(&without_index).unwrap().body, equation.body);
}

#[test]
fn a_table_carries_its_vertical_alignment_where_office_math_spells_it() {
    use mt_core::{Matrix, Side, VerticalAlign};
    // Office Math justifies a table top, centre or bottom; the two fine settings fall back to
    // the centre, which is what the writer used to hardcode for every table.
    for (align, spelled, read_back) in [
        (VerticalAlign::Top, "top", VerticalAlign::Top),
        (VerticalAlign::Center, "center", VerticalAlign::Center),
        (VerticalAlign::Bottom, "bottom", VerticalAlign::Bottom),
        (VerticalAlign::Centered, "center", VerticalAlign::Center),
        (VerticalAlign::Axis, "center", VerticalAlign::Center),
    ] {
        let mut matrix = Matrix::empty(1, 1);
        matrix.rows[0][0] = Node::row([Node::variable('x')]);
        matrix.stack_align = align;
        let equation = Math::new(Node::Matrix(Box::new(matrix)));
        let document = write(&equation);
        assert!(
            document.contains(&format!("<m:baseJc m:val=\"{spelled}\"/>")),
            "{align:?}: {document}"
        );
        let back = parse(&document).unwrap();
        let matrix = match &back.body {
            Node::Matrix(matrix) => matrix,
            Node::Row(body) => match body.first() {
                Some(Node::Matrix(matrix)) => matrix,
                other => panic!("the equation reads as a table: {other:?}"),
            },
            other => panic!("the equation reads as a table: {other:?}"),
        };
        assert_eq!(matrix.stack_align, read_back, "{align:?}");
        assert_eq!(matrix.align, Side::Center);
    }
}

// ------------------------------------------------------------------------ loss reporting

#[test]
fn omml_reports_the_fields_it_cannot_carry() {
    use mt_core::{LineStyle, Nudge, Size, VerticalAlign};

    let styled = Node::Styled(Box::new(
        Styled::new(Node::variable('x'))
            .with_font(Font::Bold)
            .with_class(Class::Bin)
            .with_size(Size::delta(2.0))
            .with_nudge(Nudge::new(1, 2)),
    ));
    let fence = Node::Fence(Box::new(
        Fence::new(Delim::Paren, Delim::Paren, Node::variable('y'))
            .with_align(FenceAlign::Contents),
    ));
    let mut table = Matrix::new(vec![vec![Node::variable('a')]]);
    table.row_lines = vec![LineStyle::Solid, LineStyle::None];
    table.col_lines = vec![LineStyle::Dashed, LineStyle::None];
    table.line_spacings = vec![Some(14.0)];
    table.cell_align = VerticalAlign::Top;
    let table = Node::Matrix(Box::new(table));
    let small = Node::Frac(Box::new(
        Frac::new(Node::variable('n'), Node::variable('d')).with_small(true),
    ));

    let written = mt_omml::write(&Math::new(Node::row([styled, fence, table, small])));
    let losses: Vec<(&str, &str)> = written
        .report
        .losses
        .iter()
        .map(|loss| (loss.field, loss.path.as_str()))
        .collect();
    for (field, path) in [
        ("Styled.font", "0"),
        ("Styled.class", "0"),
        ("Styled.size", "0"),
        ("Styled.nudge", "0"),
        ("Fence.align", "1"),
        ("Matrix.row_lines", "2"),
        ("Matrix.col_lines", "2"),
        ("Matrix.line_spacings", "2"),
        ("Matrix.cell_align", "2"),
        ("Frac.small", "3"),
    ] {
        assert!(
            losses.contains(&(field, path)),
            "missing loss {field} at {path}: {losses:?}"
        );
    }
}

#[test]
fn a_lossless_equation_reports_no_losses() {
    let math = parse("<m:oMath><m:f><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f></m:oMath>").unwrap();
    let written = mt_omml::write(&math);
    assert!(written.report.is_empty(), "{:?}", written.report.losses);
}

#[test]
fn omml_reports_an_unrepresentable_equation_style() {
    let written =
        mt_omml::write(&Math::new(Node::variable('x')).with_style(mt_core::MathStyle::Script));
    let losses: Vec<(&str, &str)> = written
        .report
        .losses
        .iter()
        .map(|loss| (loss.field, loss.path.as_str()))
        .collect();
    assert!(
        losses.contains(&("Math.style", ".")),
        "missing Math.style loss: {losses:?}"
    );
}
