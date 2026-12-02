//! Preview tests: the SVG `to_svg` emits.

use mt_core::{Class, Delim, Fence, FenceAlign, Font, Frac, Math, Matrix, Node, Scripts, Sqrt};
use mt_layout::{
    ApproxMetrics, Box as LBox, FontMetrics, GlyphVariant, LayoutStyle, PieceFace, constants as c,
    layout, to_svg, view_box,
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
            nudge: None,
            size: None,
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
    // The fraction rule is 0.5 points thick and centred on the axis, 2.5 points up; its two
    // full-size arguments are 5 points wide and the rule overhangs them by 0.8 points a side.
    assert!(svg.contains("y=\"-2.75\""), "the rule's top edge: {svg}");
    assert!(svg.contains("height=\"0.5\""));
    assert!(svg.contains("width=\"6.6\""));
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
        align: FenceAlign::Axis,
    })));
    assert!(
        svg.contains("scale(1 6.46"),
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
            height: 1.5,
            depth: 0.4,
            inset: 0.0,
            ink_left: 0.0,
            top_left: None,
        })
    }
}

#[test]
fn a_variant_grown_glyph_keeps_its_base_size_in_the_text_svg() {
    // Two dot rows keep the body taller than the base glyph and inside the prepared variant.
    let mut matrix = Matrix::empty(2, 1);
    for row in &mut matrix.rows {
        row[0] = Node::variable('.');
    }
    let math = Math::new(Node::Fence(Box::new(Fence {
        open: Delim::Paren,
        close: Delim::None,
        body: Node::Matrix(Box::new(matrix)),
        align: FenceAlign::Contents,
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

/// Metrics carrying the tall pieces, with the faces' own measurements in em.
///
/// `U+F0E6`/`F0E7`/`F0E8` are the left parenthesis hook, segment and foot in the Symbol face;
/// `U+F0D6` is that face's whole radical glyph, which layout stretches to cover a tall radicand.
struct Pieces;

impl FontMetrics for Pieces {
    fn advance(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.advance(ch, font)
    }

    fn height(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.height(ch, font)
    }

    fn depth(&self, ch: char, font: Font) -> f64 {
        ApproxMetrics.depth(ch, font)
    }

    fn fence_piece(&self, face: PieceFace, ch: char) -> Option<GlyphVariant> {
        let (advance, height, depth, top_left) = match (face, ch) {
            (PieceFace::Symbol, '\u{F0E6}' | '\u{F0E7}' | '\u{F0E8}') => {
                (0.384, 0.926, 0.081, None)
            }
            (PieceFace::Symbol, '\u{F0D6}') => (0.549, 0.913, 0.038, Some(0.472)),
            (PieceFace::Fences, '|') => (0.247, 0.468, 0.040, None),
            _ => return None,
        };
        Some(GlyphVariant {
            advance,
            height,
            depth,
            inset: 0.0,
            ink_left: 0.0,
            top_left,
        })
    }
}

/// A one-column table of `rows` variables inside a fence, laid out against `Pieces`.
fn fenced(open: Delim, close: Delim, rows: usize) -> LBox {
    let mut matrix = Matrix::empty(rows, 1);
    for row in &mut matrix.rows {
        row[0] = Node::variable('a');
    }
    let body = Node::Matrix(Box::new(matrix));
    layout(
        &Math::new(Node::Fence(Box::new(Fence {
            open,
            close,
            body,
            align: FenceAlign::Axis,
        }))),
        &Pieces,
        &style(),
    )
}

/// Tall pieces flattened out of the box tree, paired with the face they are drawn from.
fn pieces(node: &LBox) -> Vec<(char, PieceFace)> {
    fn collect(node: &LBox, found: &mut Vec<(char, PieceFace)>) {
        match node {
            LBox::HBox { items, .. } | LBox::VBox { items, .. } => {
                for item in items {
                    collect(item, found);
                }
            }
            LBox::FenceGlyph { face, ch, .. } => found.push((*ch, *face)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    collect(node, &mut found);
    found
}

#[test]
fn an_assembled_delimiter_previews_each_piece_in_the_symbol_face() {
    let boxes = fenced(Delim::Paren, Delim::None, 4);
    let svg = to_svg(&boxes, &style());
    let pieces = pieces(&boxes);

    assert!(
        pieces.len() >= 2,
        "a hook, a segment and a foot: {pieces:?}"
    );
    assert!(
        pieces.iter().all(|(_, face)| *face == PieceFace::Symbol),
        "a parenthesis takes its pieces from the Symbol face: {pieces:?}"
    );
    assert_eq!(pieces[0].0, '\u{F0E6}');
    assert_eq!(pieces.last().unwrap().0, '\u{F0E8}');
    // One text element per piece, each named in the Symbol face. A reader without that face shows
    // the piece's own character; the module documents that limit and the outline SVG draws the
    // pieces instead.
    assert_eq!(svg.matches("font-family=\"Symbol\"").count(), pieces.len());
    assert!(svg.contains("font-size=\"10\" font-family=\"Symbol\">\u{F0E6}</text>"));
    assert!(svg.contains("font-size=\"10\" font-family=\"Symbol\">\u{F0E8}</text>"));
}

#[test]
fn a_fences_piece_delimiter_previews_in_the_fences_face() {
    let boxes = fenced(Delim::Abs, Delim::None, 3);
    let svg = to_svg(&boxes, &style());
    let pieces = pieces(&boxes);

    assert!(pieces.len() >= 2, "a bar grows by its segments: {pieces:?}");
    assert!(
        pieces
            .iter()
            .all(|(ch, face)| *ch == '|' && *face == PieceFace::Fences),
        "a bar takes its segments from the Fences face: {pieces:?}"
    );
    // The Fences branch of the family dispatch is covered here: a swap of the two faces would
    // name these pieces in the Symbol face and show a different glyph.
    assert_eq!(svg.matches("font-family=\"Fences\"").count(), pieces.len());
    assert!(svg.contains("font-size=\"10\" font-family=\"Fences\">|</text>"));
}

#[test]
fn a_tall_radical_previews_as_one_stretched_symbol_glyph() {
    let mut matrix = Matrix::empty(3, 1);
    for row in &mut matrix.rows {
        row[0] = Node::variable('a');
    }
    let boxes = layout(
        &Math::new(Node::Sqrt(Box::new(Sqrt::square(Node::Matrix(Box::new(
            matrix,
        )))))),
        &Pieces,
        &style(),
    );
    let svg = to_svg(&boxes, &style());
    assert!(
        svg.contains("font-family=\"Symbol\"") && svg.contains(">\u{F0D6}</text>"),
        "the radical is the Symbol face's whole glyph: {svg}"
    );
    assert!(
        svg.contains(" scale(1 "),
        "the whole glyph is stretched to the radicand: {svg}"
    );
    assert!(
        !svg.contains("font-family=\"Fences\">X</text>"),
        "the radical is one Symbol glyph, not a Fences stack: {svg}"
    );
}

#[test]
fn a_short_radical_previews_as_the_unstretched_symbol_glyph_with_a_bar_over_the_radicand() {
    let body = Node::Sqrt(Box::new(Sqrt::square(Node::variable('x'))));
    let boxes = layout(&Math::new(body.clone()), &Pieces, &style());
    let svg = to_svg(&boxes, &style());
    assert!(
        svg.contains("font-family=\"Symbol\"") && svg.contains(">\u{F0D6}</text>"),
        "a radicand that fits the base glyph still takes the Symbol radical: {svg}"
    );
    assert!(
        !svg.contains(" scale(1 ") && !svg.contains(">\u{221A}</text>"),
        "the glyph is neither stretched nor the upright face's radical: {svg}"
    );
    // The bar starts at the left end of the diagonal's flat top, 0.472 em into the sign, and
    // ends at the radicand's right edge.
    let (_, _, width, _) = parse_view_box(&svg);
    let content = width - 2.0 * 0.3 * 10.0;
    let start_x = format!("<rect x=\"{:.2}\"", 0.472 * 10.0);
    assert!(
        svg.contains(&start_x),
        "the bar starts at the flat top's left end: {svg}"
    );
    let start = svg.find(&start_x).expect("the overbar") + start_x.len();
    let rest = &svg[start..];
    let bar_start = rest.find("width=\"").expect("a width") + "width=\"".len();
    let bar_end = bar_start + rest[bar_start..].find('"').expect("a closing quote");
    let bar: f64 = rest[bar_start..bar_end].parse().expect("a number");
    assert!(
        (0.472 * 10.0 + bar - content).abs() < 0.01,
        "the bar ends at the radicand's right edge {content}: {svg}"
    );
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

#[test]
fn a_fences_glyph_names_the_fences_family_in_svg() {
    // A Fences codepoint is that face's own letter, so the text element must name the face
    // instead of the math-font stack.
    let glyph = LBox::HBox {
        items: vec![LBox::Glyph {
            ch: '4',
            font: Font::Fences,
            x: 0.0,
            y: 0.0,
            size: 10.0,
            yscale: 1.0,
            xscale: 1.0,
            variant: 0,
        }],
        width: 6.0,
        height: 2.0,
        depth: 1.0,
    };
    let svg = to_svg(&glyph, &style());
    assert!(
        svg.contains("font-family=\"Fences\">4</text>"),
        "the Fences glyph names its face: {svg}"
    );
}
