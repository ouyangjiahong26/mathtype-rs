//! Caret geometry tests: the row anchors `layout_with_anchors` reports.

use mt_core::{
    Class, Delim, Frac, FracKind, Math, Matrix, MatrixKind, Node, Path, Scripts, Side, Space, Sqrt,
};
use mt_layout::{
    ApproxMetrics, Box as LBox, LayoutStyle, RowAnchor, constants as c, layout, layout_with_anchors,
};

fn style() -> LayoutStyle {
    LayoutStyle::display(10.0)
}

/// `value` percent of the test style's ten point full typesize.
fn pct(value: f64) -> f64 {
    value / 100.0 * 10.0
}

fn lay(body: Node) -> LBox {
    layout(&Math::new(body), &ApproxMetrics, &style())
}

#[track_caller]
fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

#[track_caller]
fn anchor<'a>(anchors: &'a [RowAnchor], path: &Path) -> &'a RowAnchor {
    anchors
        .iter()
        .find(|anchor| &anchor.path == path)
        .unwrap_or_else(|| panic!("no anchor for path {path}"))
}

#[test]
fn the_root_row_reports_one_offset_per_insertion_point() {
    let math = Math::new(Node::row([
        Node::variable('x'),
        Node::symbol('+', Class::Bin),
        Node::variable('n'),
    ]));
    let (boxes, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());
    // Recording anchors does not change the geometry.
    assert_eq!(boxes, lay(math.body.clone()));
    assert_eq!(anchors.len(), 1);

    let root = anchor(&anchors, &Path::root());
    assert_eq!(root.origin, (0.0, 0.0));
    assert_eq!(root.offsets.len(), 4, "one more insertion point than items");
    close(root.offsets[0], 0.0);
    // The insertion point in front of the binary operator follows its medium kern.
    close(root.offsets[1], 5.0 + c::MEDIUM_KERN * 10.0);
    close(root.offsets[2], 5.0 + 2.0 * c::MEDIUM_KERN * 10.0 + 7.8);
    close(*root.offsets.last().expect("a right edge"), boxes.width());
    assert!(root.offsets.windows(2).all(|pair| pair[1] >= pair[0]));
}

#[test]
fn a_caret_inside_a_fraction_numerator_uses_the_numerator_origin() {
    let math = Math::new(Node::Frac(Box::new(Frac::new(
        Node::row([Node::variable('a')]),
        Node::row([Node::variable('b')]),
    ))));
    let (_, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());

    // The numerator and the denominator are slots 0 and 1 of the fraction.
    let numerator = anchor(&anchors, &Path::root().child(0));
    let denominator = anchor(&anchors, &Path::root().child(1));
    let spacing = mt_layout::Spacing::default();
    close(numerator.origin.0, pct(spacing.fraction_bar_overhang));
    close(
        numerator.origin.1,
        -2.5 - pct(spacing.fraction_bar_thickness) / 2.0 - pct(spacing.numerator_height),
    );
    assert_eq!(
        numerator.offsets,
        vec![0.0, 5.0],
        "the cell keeps the surrounding size"
    );
    close(
        denominator.origin.1,
        -2.5 + pct(spacing.fraction_bar_thickness) / 2.0 + pct(spacing.denominator_depth),
    );
    assert_eq!(denominator.offsets, vec![0.0, 5.0]);
}

#[test]
fn every_row_of_the_tree_gets_exactly_one_anchor() {
    let math = Math::new(Node::row([
        Node::Frac(Box::new(Frac::new(
            Node::row([Node::variable('a'), Node::variable('b')]),
            Node::variable('c'),
        ))),
        Node::Sqrt(Box::new(Sqrt::square(Node::Scripts(Box::new(
            Scripts::attach(Node::variable('x'), None, Some(Node::variable('2'))),
        ))))),
    ]));
    let (_, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());

    let mut rows = 0;
    math.body.walk(&mut |node| {
        if matches!(node, Node::Row(_)) {
            rows += 1;
        }
    });
    assert_eq!(anchors.len(), rows);
    // The root row and the numerator row; the radical's base and scripts are not rows.
    assert_eq!(anchors.len(), 2);
    assert_eq!(anchors[0].path, Path::root());
    assert_eq!(anchors[1].path, Path::root().child(0).child(0));
    assert_eq!(
        anchors[1].offsets.len(),
        3,
        "two items, three insertion points"
    );
}

#[test]
fn empty_rows_report_a_single_insertion_point() {
    let math = Math::new(Node::row([Node::variable('x'), Node::empty()]));
    let (_, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());
    assert_eq!(anchors.len(), 2);
    let empty = anchor(&anchors, &Path::root().child(1));
    close(empty.origin.0, 5.0);
    close(empty.origin.1, 0.0);
    // An empty row has `row.len() == 0`, so the contract `offsets.len() == row.len() + 1` leaves
    // exactly one insertion point, at its left edge. A right edge offset would name caret index
    // `1`, which the caret rejects.
    assert_eq!(empty.offsets, vec![0.0]);
}

#[test]
fn inserting_material_moves_the_later_insertion_points() {
    let before = Math::new(Node::row([Node::variable('x'), Node::variable('n')]));
    let after = Math::new(Node::row([
        Node::variable('x'),
        Node::symbol('+', Class::Bin),
        Node::variable('n'),
    ]));
    let (_, before) = layout_with_anchors(&before, &ApproxMetrics, &style());
    let (_, after) = layout_with_anchors(&after, &ApproxMetrics, &style());
    assert_eq!(before[0].offsets.len(), 3);
    assert_eq!(after[0].offsets.len(), 4);
    // The insertion points in front of the inserted operator are untouched ...
    close(before[0].offsets[0], after[0].offsets[0]);
    close(before[0].offsets[1], 5.0);
    // ... while the ones after it, and the right edge, move right.
    assert!(after[0].offsets[2] > before[0].offsets[1]);
    assert!(after[0].offsets[3] > before[0].offsets[2]);
}

#[test]
fn matrix_cells_are_addressed_row_major() {
    let mut matrix = Matrix::empty(2, 2);
    matrix.rows[0][0] = Node::row([Node::variable('a')]);
    matrix.rows[1][1] = Node::row([Node::variable('d')]);
    let math = Math::new(Node::Matrix(Box::new(matrix)));
    let (_, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());

    // No row around the table, so the four cells are the first four flat slots of the matrix.
    assert_eq!(anchors.len(), 4);
    let first = anchor(&anchors, &Path::root().child(0));
    let last = anchor(&anchors, &Path::root().child(3));
    close(last.origin.0 - first.origin.0, 15.0);
    assert!(last.origin.1 > first.origin.1, "the second row sits lower");
    assert_eq!(first.offsets, vec![0.0, 5.0]);
    // Each empty cell still draws a placeholder, but reports its single insertion point.
    let empty = anchor(&anchors, &Path::root().child(1));
    assert_eq!(empty.offsets, vec![0.0]);
}

#[test]
fn a_relation_aligned_table_still_reports_every_cell_row() {
    let mut matrix = Matrix::empty(2, 1);
    matrix.kind = MatrixKind::Array;
    matrix.delims = Some((Delim::None, Delim::None));
    matrix.align = Side::AtRelation;
    matrix.rows[0][0] = Node::row([
        Node::variable('a'),
        Node::symbol('=', Class::Rel),
        Node::variable('b'),
    ]);
    matrix.rows[1][0] = Node::row([
        Node::variable('x'),
        Node::symbol('=', Class::Rel),
        Node::variable('n'),
    ]);
    let math = Math::new(Node::Matrix(Box::new(matrix)));
    let (_, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());

    // The cell row is what the caret addresses, so each split cell reports the insertion points of
    // the row it was cut from, not one anchor per half.
    for cell in 0..2 {
        let row = anchor(&anchors, &Path::root().child(cell));
        assert_eq!(
            row.offsets.len(),
            4,
            "three items leave four insertion points"
        );
    }
}

#[test]
fn anchors_stay_inside_the_root_box() {
    let math = Math::new(Node::row([
        Node::variable('x'),
        Node::Space(Space::Thick),
        Node::Frac(Box::new(Frac::new(
            Node::row([Node::variable('a')]),
            Node::row([Node::variable('b')]),
        ))),
    ]));
    let (boxes, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());
    assert_eq!(anchors.len(), 3);
    for anchor in &anchors {
        let right = anchor.origin.0 + anchor.offsets.last().copied().unwrap_or(0.0);
        assert!(
            anchor.origin.0 >= -1e-9,
            "left edge inside the box: {:?}",
            anchor.origin
        );
        assert!(
            right <= boxes.width() + 1e-9,
            "right edge inside the box: {right}"
        );
        assert!(
            anchor.origin.1 >= -boxes.height() - 1e-9,
            "origin below the box top"
        );
        assert!(
            anchor.origin.1 <= boxes.depth() + 1e-9,
            "origin above the box bottom"
        );
    }
}

#[test]
fn a_slash_fraction_keeps_row_anchors_unshifted() {
    // Placing the slash through the fraction's own context used to run its `shift_rows` and
    // move every anchor under the fraction a second time, so the anchors must sit exactly
    // where their rows' glyphs landed.
    let mut frac = Frac::new(
        Node::row([Node::variable('a')]),
        Node::row([Node::variable('b')]),
    );
    frac.kind = FracKind::Slash;
    let (boxes, anchors) = layout_with_anchors(
        &Math::new(Node::Frac(Box::new(frac))),
        &ApproxMetrics,
        &style(),
    );

    fn glyph_at(node: &LBox, ch: char) -> Option<(f64, f64)> {
        match node {
            LBox::Glyph {
                ch: found, x, y, ..
            } if *found == ch => Some((*x, *y)),
            LBox::HBox { items, .. } | LBox::VBox { items, .. } => {
                items.iter().find_map(|item| glyph_at(item, ch))
            }
            _ => None,
        }
    }
    let (a_x, a_y) = glyph_at(&boxes, '\u{1D44E}').expect("the italic variable a in the box tree");
    let (b_x, b_y) = glyph_at(&boxes, '\u{1D44F}').expect("the italic variable b in the box tree");

    let numerator = anchor(&anchors, &Path::root().child(0));
    close(numerator.origin.0, a_x);
    close(numerator.origin.1, a_y);
    let denominator = anchor(&anchors, &Path::root().child(1));
    close(denominator.origin.0, b_x);
    close(denominator.origin.1, b_y);
}

#[test]
fn a_line_split_at_its_alignment_point_keeps_one_caret_row() {
    let mut matrix = Matrix::empty(2, 1);
    matrix.kind = MatrixKind::Aligned;
    matrix.delims = Some((Delim::None, Delim::None));
    for (r, (left, right)) in [('x', '1'), ('y', '2')].into_iter().enumerate() {
        matrix.rows[r][0] = Node::row([
            Node::variable(left),
            Node::Align,
            Node::symbol('=', Class::Rel),
            Node::variable(right),
        ]);
    }
    let math = Math::new(Node::Matrix(Box::new(matrix)));
    let (_, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());

    let path = Path::root().child(0);
    let lines: Vec<&RowAnchor> = anchors
        .iter()
        .filter(|anchor| anchor.path == path)
        .collect();
    assert_eq!(lines.len(), 1, "the split line reports one caret row");
    let line = lines[0];
    assert_eq!(
        line.offsets.len(),
        5,
        "one insertion point per item plus the right edge"
    );
    assert!(line.offsets.windows(2).all(|pair| pair[1] >= pair[0]));
    // The alignment mark ends the left column, and the item after it starts in the next
    // column, one 0.5 em gap later.
    close(line.offsets[0], 0.0);
    close(line.offsets[1], 5.0);
    close(line.offsets[2], 15.0);
}

#[test]
fn a_row_reports_each_items_own_advance() {
    let math = Math::new(Node::row([
        Node::variable('x'),
        Node::symbol('+', Class::Bin),
        Node::variable('n'),
    ]));
    let (boxes, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());
    let root = anchor(&anchors, &Path::root());
    assert_eq!(root.advances.len(), 3, "one advance per item");
    // An advance is the item's own width: the inter-atom kerns stay out of it.
    close(root.advances[0], 5.0);
    close(root.advances[1], 7.8);
    close(root.advances[2], 5.0);
    close(root.width, boxes.width());
    let spacing: f64 = root.advances.iter().sum();
    assert!(
        root.width > spacing,
        "the medium kerns around the operator add to the row's width"
    );
}

#[test]
fn a_row_reports_the_extent_of_its_material() {
    let math = Math::new(Node::row([Node::variable('x'), Node::variable('g')]));
    let (boxes, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());
    let root = anchor(&anchors, &Path::root());
    close(root.height, boxes.height());
    close(root.depth, boxes.depth());
    // The x reaches no lower than the baseline, the g does.
    assert!(root.depth > 0.0);
}

#[test]
fn an_empty_row_reports_the_placeholder_extent() {
    let math = Math::new(Node::row([Node::empty()]));
    let (_, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());
    let empty = anchor(&anchors, &Path::root().child(0));
    close(empty.width, c::EMPTY_SLOT_WIDTH * 10.0);
    close(empty.height, c::EMPTY_SLOT_HEIGHT * 10.0);
    close(empty.depth, c::EMPTY_SLOT_DEPTH * 10.0);
    assert!(empty.advances.is_empty(), "an empty row has no items");
}

#[test]
fn a_split_line_keeps_item_advances_out_of_the_column_gap() {
    let mut matrix = Matrix::empty(2, 1);
    matrix.kind = MatrixKind::Aligned;
    matrix.delims = Some((Delim::None, Delim::None));
    for (r, (left, right)) in [('x', '1'), ('y', '2')].into_iter().enumerate() {
        matrix.rows[r][0] = Node::row([
            Node::variable(left),
            Node::Align,
            Node::symbol('=', Class::Rel),
            Node::variable(right),
        ]);
    }
    let math = Math::new(Node::Matrix(Box::new(matrix)));
    let (_, anchors) = layout_with_anchors(&math, &ApproxMetrics, &style());

    let line = anchor(&anchors, &Path::root().child(0));
    assert_eq!(line.advances.len(), 4, "one advance per row item");
    close(line.advances[0], 5.0);
    close(line.advances[1], 0.0);
    close(line.advances[2], 7.8);
    close(line.advances[3], 5.0);
    // The column gap between the alignment mark and the material after it is no item's advance.
    let gap = line.offsets[2] - line.offsets[1];
    close(gap, 15.0 - 5.0);
    close(line.width, line.offsets.last().copied().unwrap_or(f64::NAN));
}
