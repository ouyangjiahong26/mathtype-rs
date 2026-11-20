//! Preview tests: the SVG `to_svg` emits.

use mt_core::{Class, Delim, Fence, Font, Frac, Math, Matrix, Node, Scripts, Sqrt};
use mt_layout::{
    ApproxMetrics, Box as LBox, FontMetrics, GlyphVariant, LayoutStyle, constants as c, layout,
    to_svg, view_box,
};

fn style() -> LayoutStyle {
    LayoutStyle::display(10.0)
}

fn boxes(body: Node) -> LBox {
    layout(&Math::new(body), &ApproxMetrics, &style())
}

fn svg(body: Node) -> String {
    to_svg(&boxes(body), &style())
}

/// The four numbers of the `viewBox` attribute.
#[track_caller]
fn parse_view_box(svg: &str) -> (f64, f64, f64, f64) {
    let start = svg.find("viewBox=\"").expect("a viewBox attribute") + "viewBox=\"".len();
    let rest = &svg[start..];
    let end = rest.find('"').expect("a closing quote");
    let parts: Vec<f64> = rest[..end]
        .split_whitespace()
        .map(|part| part.parse().expect("a number in the viewBox"))
        .collect();
    assert_eq!(
        parts.len(),
        4,
        "viewBox needs four numbers, got {:?}",
        rest[..end].to_owned()
    );
    assert!(parts.iter().all(|value| value.is_finite()));
    assert!(
        parts[2] > 0.0 && parts[3] > 0.0,
        "the view box needs a positive size"
    );
    (parts[0], parts[1], parts[2], parts[3])
}

#[test]
fn a_mixed_equation_previews_one_text_element_per_glyph() {
    // \frac{a}{b} + \sqrt{x_i^2}
    let body = Node::row([
        Node::Frac(Box::new(Frac::new(
            Node::variable('a'),
            Node::variable('b'),
        ))),
        Node::symbol('+', Class::Bin),
        Node::Sqrt(Box::new(Sqrt::square(Node::Scripts(Box::new(
            Scripts::attach(
                Node::variable('x'),
                Some(Node::variable('i')),
                Some(Node::variable('2')),
            ),
        ))))),
    ]);
    let boxes = boxes(body);
    let svg = to_svg(&boxes, &style());

    // a, b, +, the radical sign, x, i, 2.
    assert_eq!(svg.matches("<text").count(), 7);
    assert_eq!(svg.matches("</text>").count(), 7);
    assert_eq!(
        svg.matches("<rect").count(),
        2,
        "the fraction rule and the radical's overbar"
    );
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.trim_end().ends_with("</svg>"));
    assert!(svg.contains("font-family=\"Latin Modern Math, STIX Two Math, Cambria Math, serif\""));
    assert!(
        svg.ends_with("</svg>\n"),
        "a trailing newline closes the document"
    );

    let (x, y, width, height) = parse_view_box(&svg);
    let expected = view_box(&boxes, &style());
    for (actual, expected) in [
        (x, expected.0),
        (y, expected.1),
        (width, expected.2),
        (height, expected.3),
    ] {
        assert!(
            (actual - expected).abs() < 1e-3,
            "the viewBox matches the root box: {actual} vs {expected}"
        );
    }
    assert!(width > boxes.width());
    assert!(height > boxes.height() + boxes.depth());
}

#[test]
fn the_view_box_covers_the_root_box_plus_padding() {
    let boxes = boxes(Node::variable('x'));
    let (_, _, width, height) = view_box(&boxes, &style());
    let padding = c::SVG_PADDING * 10.0;
    assert!((width - (boxes.width() + 2.0 * padding)).abs() < 1e-9);
    assert!((height - (boxes.height() + boxes.depth() + 2.0 * padding)).abs() < 1e-9);
}

#[test]
fn text_is_escaped_and_faces_are_marked() {
    let svg = svg(Node::row([
        Node::text("<&>"),
        Node::variable('x'),
        Node::Styled(Box::new(mt_core::Styled {
            body: Node::variable('n'),
            style: None,
            font: Some(mt_core::Font::Bold),
            class: None,
        })),
    ]));
    // Each glyph is its own text element, so the three escaped characters stand apart.
    assert!(svg.contains("&lt;"), "less-than is escaped");
    assert!(svg.contains("&amp;"), "ampersand is escaped");
    assert!(svg.contains("&gt;"), "greater-than is escaped");
    assert!(!svg.contains(">&lt;&amp;&gt;<"));
    assert_eq!(svg.matches("<text").count(), 5);
    assert!(
        svg.contains("font-style=\"italic\""),
        "italic variables are marked"
    );
    assert!(svg.contains("font-weight=\"bold\""), "bold runs are marked");
}

#[test]
fn empty_slots_are_drawn_as_dashed_rectangles() {
    let svg = svg(Node::Frac(Box::new(Frac::new(
        Node::empty(),
        Node::variable('x'),
    ))));
    assert!(svg.contains("fill=\"none\" stroke=\"#888888\""));
    assert!(svg.contains("stroke-dasharray=\"1 1\""));
    // The fraction's rule is filled rather than stroked.
    assert!(svg.contains("fill=\"black\""));
}

#[test]
fn rules_are_drawn_as_rectangles_at_their_rule_position() {
    let math = Math::new(Node::Frac(Box::new(Frac::new(
        Node::variable('a'),
        Node::variable('b'),
    ))));
    let boxes = layout(&math, &ApproxMetrics, &style());
    let svg = to_svg(&boxes, &style());
    // The fraction rule is 0.4 points thick and centred on the axis, 2.5 points up; its two
    // full-size arguments are 5 points wide.
    assert!(svg.contains("y=\"-2.7\""), "the rule's top edge: {svg}");
    assert!(svg.contains("height=\"0.4\""));
    assert!(svg.contains("width=\"5\""));
}

#[test]
fn stretched_glyphs_carry_a_vertical_scale() {
    let mut matrix = Matrix::empty(4, 1);
    for row in &mut matrix.rows {
        row[0] = Node::symbol('\u{222B}', Class::Op);
    }
    let svg = svg(Node::Fence(Box::new(Fence {
        open: Delim::Paren,
        close: Delim::Paren,
        body: Node::Matrix(Box::new(matrix)),
    })));
    assert!(
        svg.contains("scale(1 4.95"),
        "the stretched delimiter is scaled: {svg}"
    );
    assert!(svg.contains("font-size=\"10\""));
}

/// A face that offers one taller parenthesis, so `fit_glyph` keeps `yscale` at 1 and records a
/// size variant instead.
struct VariantParens;

impl FontMetrics for VariantParens {
    fn advance(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.height(ch, font)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.depth(ch, font)
    }

    fn variant_count(&self, ch: char, _font: Font) -> u16 {
        u16::from(ch == '(')
    }

    fn variant(&self, ch: char, _font: Font, level: u16) -> Option<GlyphVariant> {
        (ch == '(' && level == 1).then_some(GlyphVariant {
            advance: 0.6,
            height: 1.2,
            depth: 0.4,
        })
    }
}

#[test]
fn a_variant_grown_glyph_keeps_its_base_size_in_the_text_svg() {
    let mut matrix = Matrix::empty(2, 1);
    for row in &mut matrix.rows {
        row[0] = Node::variable('g');
    }
    let math = Math::new(Node::Fence(Box::new(Fence {
        open: Delim::Paren,
        close: Delim::None,
        body: Node::Matrix(Box::new(matrix)),
    })));
    let boxes = layout(&math, &VariantParens, &style());
    let svg = to_svg(&boxes, &style());
    // A text element cannot name the variant glyph, so the preview keeps the base character at
    // the base size. This is the documented limit; the outline SVG draws the variant.
    assert!(svg.contains("font-size=\"10\""));
    assert!(
        !svg.contains("scale("),
        "the text preview does not stretch a variant-grown glyph: {svg}"
    );
}

/// Metrics carrying the Fences pieces, with the face's own measurements in em.
///
/// `F`/`H` are the left parenthesis hook and foot, `G` the segment between them, and `X`/`Y`/`Z`
/// the radical's three pieces.
struct FencesPieces;

impl FontMetrics for FencesPieces {
    fn advance(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.height(ch, font)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.depth(ch, font)
    }

    fn fence_piece(&self, ch: char) -> Option<GlyphVariant> {
        let (advance, height, depth) = match ch {
            'F' | 'H' => (0.192, 0.463, 0.147),
            'G' => (0.192, 0.463, 0.043),
            'X' => (0.343, 0.461, 0.042),
            'Y' => (0.137, 0.488, 0.044),
            'Z' => (0.343, 0.461, 0.041),
            _ => return None,
        };
        Some(GlyphVariant {
            advance,
            height,
            depth,
        })
    }
}

/// A one-column table of `rows` variables inside a fence, laid out against `FencesPieces`.
fn fenced(open: Delim, close: Delim, rows: usize) -> LBox {
    let mut matrix = Matrix::empty(rows, 1);
    for row in &mut matrix.rows {
        row[0] = Node::variable('a');
    }
    let body = Node::Matrix(Box::new(matrix));
    layout(
        &Math::new(Node::Fence(Box::new(Fence { open, close, body }))),
        &FencesPieces,
        &style(),
    )
}

#[test]
fn an_assembled_delimiter_previews_each_piece_in_the_fences_face() {
    let boxes = fenced(Delim::Paren, Delim::None, 3);
    let svg = to_svg(&boxes, &style());

    let mut pieces = Vec::new();
    fn collect(node: &LBox, pieces: &mut Vec<char>) {
        match node {
            LBox::HBox { items, .. } | LBox::VBox { items, .. } => {
                for item in items {
                    collect(item, pieces);
                }
            }
            LBox::FenceGlyph { ch, .. } => pieces.push(*ch),
            _ => {}
        }
    }
    collect(&boxes, &mut pieces);

    assert!(pieces.len() >= 3, "F, a segment and H: {pieces:?}");
    assert_eq!(pieces[0], 'F');
    assert_eq!(*pieces.last().unwrap(), 'H');
    // One text element per piece, each named in the Fences face. A reader without that face shows
    // the piece's own letter; the module documents that limit and the outline SVG draws the
    // pieces instead.
    assert_eq!(svg.matches("font-family=\"Fences\"").count(), pieces.len());
    assert!(svg.contains("font-size=\"10\" font-family=\"Fences\">F</text>"));
    assert!(svg.contains("font-size=\"10\" font-family=\"Fences\">H</text>"));
}

#[test]
fn a_stroked_delimiter_previews_square_capped_lines() {
    let boxes = fenced(Delim::Angle, Delim::None, 3);
    let svg = to_svg(&boxes, &style());
    // Two arms from the outer edge to the vertex, drawn as lines rather than named as a glyph.
    assert_eq!(
        svg.matches("<line ").count(),
        2,
        "the bracket is stroked, not named: {svg}"
    );
    assert_eq!(svg.matches("stroke-linecap=\"square\"").count(), 2);
    assert!(!svg.contains('\u{27E8}'));
}
