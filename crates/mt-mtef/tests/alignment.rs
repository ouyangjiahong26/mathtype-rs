//! Alignment points in a pile.
//!
//! MathType aligns the material around an alignment point across the lines of a pile. A line
//! that has no point for a column does not take part in that column's width, so a line with
//! fewer points is padded to the widest line's count when the pile is written. The padding
//! lives in the stream only: the tree the caller passes in is not changed.

use mt_core::{Math, Matrix, MatrixKind, Node};
use mt_mtef::parse_bare;

// The writer carries a loss report; these fixtures assert the bytes alone.
fn write_bare(math: &Math) -> Vec<u8> {
    mt_mtef::write_bare(math).into_value()
}

/// A one-column line stack: each row is one cell holding a row of items.
fn line_stack(rows: Vec<Vec<Node>>) -> Math {
    let mut matrix = Matrix::empty(rows.len(), 1);
    matrix.kind = MatrixKind::Aligned;
    for (index, row) in rows.into_iter().enumerate() {
        matrix.rows[index][0] = Node::Row(row);
    }
    Math::new(Node::Matrix(Box::new(matrix)))
}

/// The rows of the pile that `math` writes and reads back as.
fn pile_rows(math: &Math) -> &[Vec<Node>] {
    let Node::Row(body) = &math.body else {
        panic!("the equation reads as a row: {math:?}");
    };
    let [Node::Matrix(pile)] = body.as_slice() else {
        panic!("the equation reads as a pile: {math:?}");
    };
    assert_eq!(pile.kind, MatrixKind::Pile);
    &pile.rows
}

/// Number of alignment points in one pile line.
fn alignments(row: &[Node]) -> usize {
    row.iter()
        .map(|cell| match cell {
            Node::Row(items) => items
                .iter()
                .filter(|item| matches!(item, Node::Align))
                .count(),
            Node::Align => 1,
            _ => 0,
        })
        .sum()
}

/// Number of marker character records in a stream. The record is `02 00 97 00 EF`: a character
/// in the marker typeface carrying MTCode 0xEF00.
fn markers(bytes: &[u8]) -> usize {
    bytes
        .windows(5)
        .filter(|window| *window == [0x02, 0x00, 0x97, 0x00, 0xEF])
        .count()
}

/// The three lines of the issue: the first has three alignment points, the next two have one.
fn issue_rows() -> Vec<Vec<Node>> {
    let variable = |ch| Node::variable(ch);
    vec![
        vec![
            Node::Align,
            variable('A'),
            Node::Align,
            Node::Align,
            variable('B'),
        ],
        vec![Node::Align, variable('C'), variable('D')],
        vec![Node::Align, variable('E')],
    ]
}

#[test]
fn the_reported_formula_writes_three_points_on_every_line() {
    let source = r"\begin{aligned}
&\dot{x}(t) = A(\omega)\,x(t) + B(g + u(t)), \qquad \dot{z}(t) = -\alpha \sigma(t) && \forall t \in [0, t_f] \\
&x(t) = [r(t); \dot{r}(t)] \in \chi; \qquad \Vert \dot{r}(t) \Vert \le V_{\max}; \qquad
\Vert E(r(t) - r_{t_f}) \Vert \le c^T (r(t) - r_{t_f}) \\
&\Vert u(t) \Vert \le \sigma(t); \qquad \hat{n}^T u(t) \ge \cos\theta\, \sigma(t)
\end{aligned}";
    let math = mt_tex::parse(source).expect("the issue's formula parses");
    let bytes = write_bare(&math);
    assert_eq!(
        markers(&bytes),
        9,
        "three lines with three alignment points each: {bytes:02x?}"
    );

    let read = parse_bare(&bytes).expect("the stream reads");
    let rows = pile_rows(&read);
    assert_eq!(rows.len(), 3);
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(alignments(row), 3, "line {index} carries every column");
    }
    let Node::Row(second) = &rows[1][0] else {
        panic!("the second line reads as a row: {:?}", rows[1]);
    };
    assert!(
        second.ends_with(&[Node::Align, Node::Align]),
        "the long line ends with the two added points: {second:?}"
    );
}

#[test]
fn every_pile_line_carries_the_widest_lines_alignment_points() {
    let math = line_stack(issue_rows());
    let bytes = write_bare(&math);
    assert_eq!(
        markers(&bytes),
        9,
        "three lines with three alignment points each: {bytes:02x?}"
    );

    let read = parse_bare(&bytes).expect("the stream reads");
    for (index, row) in pile_rows(&read).iter().enumerate() {
        assert_eq!(alignments(row), 3, "line {index} carries every column");
    }
    assert_eq!(
        write_bare(&read),
        bytes,
        "the padded pile writes back unchanged"
    );
}

#[test]
fn padding_follows_the_last_item_of_the_line() {
    let math = line_stack(issue_rows());
    let read = parse_bare(&write_bare(&math)).expect("the stream reads");
    let rows = pile_rows(&read);

    let Node::Row(second) = &rows[1][0] else {
        panic!("the second line reads as a row: {rows:?}");
    };
    assert_eq!(
        second.as_slice(),
        [
            Node::Align,
            Node::variable('C'),
            Node::variable('D'),
            Node::Align,
            Node::Align,
        ],
        "the two added points come after the line's own items"
    );
}

#[test]
fn equal_alignment_counts_are_left_alone() {
    let rows = vec![
        vec![
            Node::Align,
            Node::variable('A'),
            Node::Align,
            Node::variable('B'),
        ],
        vec![
            Node::Align,
            Node::variable('C'),
            Node::Align,
            Node::variable('D'),
        ],
    ];
    let math = line_stack(rows.clone());
    let bytes = write_bare(&math);
    assert_eq!(
        markers(&bytes),
        4,
        "two lines with two points each: {bytes:02x?}"
    );

    let read = parse_bare(&bytes).expect("the stream reads");
    let read_rows = pile_rows(&read);
    for (index, row) in read_rows.iter().enumerate() {
        let Node::Row(items) = &row[0] else {
            panic!("line {index} reads as a row: {row:?}");
        };
        assert_eq!(
            items.as_slice(),
            rows[index].as_slice(),
            "line {index} keeps its items"
        );
    }
}
