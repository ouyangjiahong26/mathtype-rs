//! Output fixtures: namespace declarations and escaping in what `write` emits.

use mt_core::{
    Char, Class, Delim, Fence, FenceAlign, Font, Frac, FracKind, Math, MathStyle, Matrix, Node,
    Scripts, Sqrt, Styled, TextRun,
};
use mt_mathml::parse;

// The writer carries a loss report; these fixtures assert the markup alone.
fn write(math: &Math) -> String {
    mt_mathml::write(math).into_value()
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
fn the_document_declares_the_mathml_namespace() {
    let document = write(&sample());
    assert!(
        document.starts_with("<m:math xmlns:m=\"http://www.w3.org/1998/Math/MathML\""),
        "{document}"
    );
    assert!(
        document.contains("xmlns:m=\"http://www.w3.org/1998/Math/MathML\""),
        "{document}"
    );
    assert!(document.ends_with("</m:math>"), "{document}");
    assert!(document.contains("<m:mi>x</m:mi>"), "{document}");
    // The namespace is declared once, on the root, not on every element.
    assert_eq!(document.matches("xmlns:m=").count(), 1, "{document}");
}

#[test]
fn a_proper_inclusion_relation_is_an_operator_without_a_variant() {
    for ch in ['\u{228A}', '\u{228B}', '\u{2ACB}', '\u{2ACC}'] {
        let math = Math::new(Node::symbol(ch, mt_core::faces::class_of_char(ch)));
        let document = write(&math);
        assert!(
            document.contains(&format!("<m:mo>{ch}</m:mo>")),
            "{ch:?} not written as an operator: {document}"
        );
        assert!(!document.contains("mathvariant"), "{document}");
        assert!(!document.contains("mt-class"), "{document}");
    }
}

#[test]
fn a_class_mathml_would_not_infer_from_the_character_is_marked() {
    let marked = write(&Math::new(Node::symbol('/', Class::Ord)));
    assert!(marked.contains("mt-class-ord"), "{marked}");
    let marked = write(&Math::new(Node::symbol(':', Class::Rel)));
    assert!(marked.contains("mt-class-rel"), "{marked}");
    let inferred = write(&Math::new(Node::symbol(':', Class::Punct)));
    assert!(!inferred.contains("mt-class"), "{inferred}");
    let inferred = write(&Math::new(Node::symbol('/', Class::Bin)));
    assert!(!inferred.contains("mt-class"), "{inferred}");
}

#[test]
fn the_display_attribute_follows_the_placement_flag() {
    let block = write(&Math::new(Node::variable('x')));
    assert!(block.contains("display=\"block\""), "{block}");
    let inline = write(&Math::new(Node::variable('x')).with_inline(true));
    assert!(inline.contains("display=\"inline\""), "{inline}");
    let script = write(&Math::new(Node::variable('x')).with_style(MathStyle::Script));
    assert!(script.contains("display=\"block\""), "{script}");
    assert!(script.contains("<m:mstyle scriptlevel=\"1\">"), "{script}");
}

#[test]
fn text_size_is_written_apart_from_the_placement() {
    let text = write(&Math::new(Node::variable('x')).with_style(MathStyle::Text));
    assert!(text.contains("display=\"block\""), "{text}");
    assert!(
        text.contains("<m:mstyle scriptlevel=\"0\" displaystyle=\"false\">"),
        "{text}"
    );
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
    assert_eq!(parse(&document).unwrap(), equation);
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
    assert!(document.contains("open=\"&amp;\""), "{document}");
    assert!(document.contains("close=\"&quot;\""), "{document}");
    assert!(!document.contains("open=\"&\""), "{document}");
    assert_eq!(parse(&document).unwrap(), equation);
}

#[test]
fn a_kept_error_node_is_escaped_too() {
    let equation = Math::new(Node::Error("x < y & \"z\"".to_owned()));
    let document = write(&equation);
    assert!(
        document.contains("<m:merror>x &lt; y &amp; &quot;z&quot;</m:merror>"),
        "{document}"
    );
    assert_eq!(parse(&document).unwrap(), equation);
}

#[test]
fn every_face_produces_a_mathvariant_or_a_marker() {
    for font in [Font::Upright, Font::Bold, Font::Monospace, Font::Symbol] {
        let document = write(&Math::new(Node::Text(Box::new(TextRun {
            text: "abc".to_owned(),
            font,
        }))));
        assert!(document.contains("<m:mtext"), "{document}");
        assert_eq!(
            parse(&document).unwrap().body,
            Node::Text(Box::new(TextRun {
                text: "abc".to_owned(),
                font
            }))
        );
    }
}

#[test]
fn an_indexed_root_writes_its_base_before_its_index() {
    let radicand = Node::variable('x');
    let index = Node::Char(Char::new('3', Class::Ord, Font::Upright));
    let document = write(&Math::new(Node::Sqrt(Box::new(Sqrt::nth(
        index.clone(),
        radicand.clone(),
    )))));
    // MathML's `mroot` takes the base first and the index second; the tree lists them the other
    // way round, so the writer has to reorder them.
    assert!(
        document.contains("<m:mroot><m:mi>x</m:mi><m:mn>3</m:mn></m:mroot>"),
        "{document}"
    );
    assert_eq!(
        parse(&document).unwrap().body,
        Node::Sqrt(Box::new(Sqrt::nth(index, radicand)))
    );
}

#[test]
fn writing_is_idempotent() {
    let once = write(&sample());
    let twice = write(&parse(&once).unwrap());
    assert_eq!(once, twice);

    let styled = write(
        &Math::new(sample().body)
            .with_style(MathStyle::ScriptScript)
            .with_inline(true),
    );
    assert_eq!(styled, write(&parse(&styled).unwrap()));
}

#[test]
fn a_size_class_mathml_cannot_spell_writes_at_full_size() {
    for style in [
        MathStyle::Symbol,
        MathStyle::SubSymbol,
        MathStyle::User1,
        MathStyle::User2,
    ] {
        let math = Math::new(Node::Styled(Box::new(
            mt_core::Styled::new(Node::variable('x')).with_style(style),
        )));
        let output = write(&math);
        assert!(output.contains('x'), "{style:?}: {output}");
        assert!(
            !output.contains("scriptlevel=\"1\"") && !output.contains("scriptlevel=\"2\""),
            "{style:?} must not pose as a script: {output}"
        );
    }
}

#[test]
fn a_table_carries_its_vertical_alignment_both_ways() {
    use mt_core::VerticalAlign;
    for (align, spelled) in [
        (VerticalAlign::Top, "top"),
        (VerticalAlign::Center, "baseline"),
        (VerticalAlign::Bottom, "bottom"),
        (VerticalAlign::Centered, "center"),
        (VerticalAlign::Axis, "axis"),
    ] {
        let mut matrix = Matrix::empty(1, 1);
        matrix.rows[0][0] = Node::row([Node::variable('x')]);
        matrix.stack_align = align;
        let equation = Math::new(Node::Matrix(Box::new(matrix)));
        let document = write(&equation);
        assert!(
            document.contains(&format!("align=\"{spelled}\"")),
            "{align:?}: {document}"
        );
        assert_eq!(parse(&document).unwrap().body, equation.body, "{align:?}");
    }
}

#[test]
fn a_relation_or_decimal_column_writes_a_centred_column() {
    use mt_core::Side;
    for align in [Side::AtRelation, Side::AtDecimal] {
        let mut matrix = Matrix::empty(1, 2);
        matrix.rows[0][0] = Node::variable('a');
        matrix.rows[0][1] = Node::variable('b');
        matrix.delims = Some((Delim::None, Delim::None));
        matrix.align = align;
        let equation = Math::new(Node::Matrix(Box::new(matrix)));
        let document = write(&equation);
        // MathML spells a column left, centred or right, so these two fall back to a centred
        // column and read back that way.
        assert!(document.contains("columnalign=\"center\""), "{document}");
        let back = parse(&document).unwrap();
        let matrix = match &back.body {
            Node::Matrix(matrix) => matrix,
            Node::Row(body) => match body.first() {
                Some(Node::Matrix(matrix)) => matrix,
                other => panic!("the equation reads as a table: {other:?}"),
            },
            other => panic!("the equation reads as a table: {other:?}"),
        };
        assert_eq!(matrix.align, Side::Center, "{align:?} falls back to centre");
    }
}

// ------------------------------------------------------------------------ loss reporting

#[test]
fn mathml_reports_the_fields_it_cannot_carry() {
    use mt_core::{LineStyle, Nudge, Size, VerticalAlign};

    let styled = Node::Styled(Box::new(
        Styled::new(Node::variable('x'))
            .with_class(Class::Inner)
            .with_size(Size::delta(2.0))
            .with_nudge(Nudge::new(1, 2)),
    ));
    let fence = Node::Fence(Box::new(
        Fence::new(Delim::Paren, Delim::Paren, Node::variable('y'))
            .with_align(FenceAlign::Contents),
    ));
    let mut table = Matrix::new(vec![vec![Node::variable('a')]]);
    table.line_spacings = vec![Some(14.0)];
    table.cell_align = VerticalAlign::Top;
    table.row_lines = vec![LineStyle::Solid, LineStyle::None];
    let table = Node::Matrix(Box::new(table));

    let written = mt_mathml::write(&Math::new(Node::row([styled, fence, table])));
    let losses: Vec<(&str, &str)> = written
        .report
        .losses
        .iter()
        .map(|loss| (loss.field, loss.path.as_str()))
        .collect();
    for (field, path) in [
        ("Styled.size", "0"),
        ("Styled.nudge", "0"),
        ("Fence.align", "1"),
        ("Matrix.line_spacings", "2"),
        ("Matrix.cell_align", "2"),
    ] {
        assert!(
            losses.contains(&(field, path)),
            "missing loss {field} at {path}: {losses:?}"
        );
    }
    assert!(
        !losses.iter().any(|(field, _)| *field == "Matrix.row_lines"),
        "row lines are written: {losses:?}"
    );
    // A wrapper's class is carried in the `class` attribute, so it is not a loss.
    assert!(
        !losses.iter().any(|(field, _)| *field == "Styled.class"),
        "the class marker is written: {losses:?}"
    );
}

#[test]
fn mathml_reports_small_fractions_and_labeled_arrow_slots() {
    use mt_core::{ArrowKind, LabeledArrow, Size, Styled};

    let small = Node::Frac(Box::new(
        Frac::new(Node::variable('n'), Node::variable('d')).with_small(true),
    ));
    let over = Node::Styled(Box::new(
        Styled::new(Node::variable('a')).with_size(Size::delta(1.0)),
    ));
    let under = Node::Styled(Box::new(
        Styled::new(Node::variable('b')).with_size(Size::delta(2.0)),
    ));
    let arrow = Node::LabeledArrow(Box::new(
        LabeledArrow::new(ArrowKind::Right)
            .with_over(over)
            .with_under(under),
    ));
    let written = mt_mathml::write(&Math::new(Node::row([small, arrow])));
    let losses: Vec<(&str, &str)> = written
        .report
        .losses
        .iter()
        .map(|loss| (loss.field, loss.path.as_str()))
        .collect();
    for (field, path) in [
        ("Frac.small", "0"),
        ("Styled.size", "1.0"),
        ("Styled.size", "1.1"),
    ] {
        assert!(
            losses.contains(&(field, path)),
            "missing loss {field} at {path}: {losses:?}"
        );
    }
}

#[test]
fn a_lossless_equation_reports_no_losses() {
    let math = parse("<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>").unwrap();
    let written = mt_mathml::write(&math);
    assert!(written.report.is_empty(), "{:?}", written.report.losses);
}

#[test]
fn mathml_reports_an_unrepresentable_equation_style() {
    let written =
        mt_mathml::write(&Math::new(Node::variable('x')).with_style(mt_core::MathStyle::Symbol));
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
