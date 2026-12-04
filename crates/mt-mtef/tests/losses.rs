//! Loss reports: what a write or a read could not carry, named by field and path.

use mt_core::{
    Char, Class, Delim, Fence, FenceAlign, Font, LineStyle, Math, Matrix, Node, Nudge, Size,
    Styled, VerticalAlign,
};

/// The header of a bare equation stream: version, platform, producer and the equation options.
fn bare_header() -> Vec<u8> {
    vec![5, 1, 0, 0, 0, 0x00, 0x00]
}

fn fields_and_paths(written: &mt_core::Written<Vec<u8>>) -> Vec<(&'static str, &str)> {
    written
        .report
        .losses
        .iter()
        .map(|loss| (loss.field, loss.path.as_str()))
        .collect()
}

#[test]
fn a_write_names_the_tree_fields_the_stream_cannot_carry() {
    let styled = Node::Styled(Box::new(
        Styled::new(Node::variable('x'))
            .with_font(Font::Bold)
            .with_class(Class::Bin)
            .with_size(Size::delta(2.0))
            .with_nudge(Nudge::new(0, 0)),
    ));
    let error = Node::Error("\\frac{".to_owned());
    let astral = Node::Char(Char::new('\u{1D54F}', Class::Ord, Font::Upright));
    let fence = Node::Fence(Box::new(
        Fence::new(Delim::Paren, Delim::Paren, Node::variable('y'))
            .with_align(FenceAlign::Contents),
    ));
    let mut table = Matrix::new(vec![vec![Node::variable('a')]]);
    table.row_lines = vec![LineStyle::Solid, LineStyle::None];
    table.line_spacings = vec![Some(14.0)];
    table.cell_align = VerticalAlign::Top;
    let table = Node::Matrix(Box::new(table));

    let math = Math::new(Node::row([styled, error, astral, fence, table]));
    let written = mt_mtef::write_bare(&math);
    let losses = fields_and_paths(&written);
    for (field, path) in [
        ("Styled.font", "0"),
        ("Styled.class", "0"),
        ("Styled.size", "0"),
        ("Styled.nudge", "0"),
        ("Node.Error", "1"),
        ("Char.ch", "2"),
    ] {
        assert!(
            losses.contains(&(field, path)),
            "missing loss {field} at {path}: {losses:?}"
        );
    }
    // The fence alignment, table rules and row distances do have records.
    for field in [
        "Fence.align",
        "Matrix.row_lines",
        "Matrix.line_spacings",
        "Matrix.cell_align",
    ] {
        assert!(
            !losses.iter().any(|(seen, _)| *seen == field),
            "{field} is written: {losses:?}"
        );
    }
}

#[test]
fn a_lossless_equation_reports_no_losses() {
    let math = Math::new(Node::row([
        Node::variable('x'),
        Node::symbol('+', Class::Bin),
        Node::variable('y'),
    ]));
    let written = mt_mtef::write_bare(&math);
    assert!(written.report.is_empty(), "{:?}", written.report.losses);
}

#[test]
fn a_read_names_each_record_it_cannot_write_back() {
    let mut bytes = bare_header();
    bytes.extend_from_slice(&[
        0x07, 0x00, // ruler with no stops
        0x0F, 0x01, // colour 1
        0x10, 0x00, // colour definition, no CMYK, no name
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // three colour components
        0x64, 0x02, 0xAA, 0xBB, // a record for a later version, two bytes long
        0x00, // end of the equation list
    ]);
    let parsed = mt_mtef::read_bare(&bytes).expect("the records read");
    let losses: Vec<(&str, &str)> = parsed
        .report
        .losses
        .iter()
        .map(|loss| (loss.field, loss.path.as_str()))
        .collect();
    for (field, tag) in [
        ("ruler", "0x07"),
        ("colour", "0x0F"),
        ("colour-definition", "0x10"),
        ("future-record", "0x64"),
    ] {
        let loss = parsed
            .report
            .losses
            .iter()
            .find(|loss| loss.field == field)
            .unwrap_or_else(|| panic!("missing {field}: {losses:?}"));
        assert!(loss.path.starts_with("0x"), "{field}: {:?}", loss.path);
        assert!(
            loss.detail.contains(tag),
            "{field} does not name its tag {tag}: {:?}",
            loss.detail
        );
    }
    assert_eq!(parsed.report.skipped, 4);
}

#[test]
fn a_non_bmp_custom_delimiter_is_reported() {
    let fence = Fence::new(Delim::Custom('\u{1D54F}'), Delim::None, Node::variable('x'));
    let written = mt_mtef::write_bare(&Math::new(Node::Fence(Box::new(fence))));
    let losses = fields_and_paths(&written);
    assert!(
        losses.contains(&("Fence.open", ".")),
        "missing Fence.open loss: {losses:?}"
    );
}
