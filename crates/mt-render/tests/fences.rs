//! Previews of delimiters that outgrow their base glyph.
//!
//! MathType assembles a tall delimiter from the Symbol face's extended glyphs, and draws a tall
//! angle bracket as two strokes instead. These tests follow the layout into the pictures the three
//! backends produce: which pieces a delimiter is made of, that the stroke keeps its width however
//! tall the assembly is, and that a missing Symbol face falls back to the stretched glyph.

use mt_core::{
    Accent, AccentKind, Class, Delim, Fence, FenceAlign, Font, Frac, Math, Matrix, Node, Scripts,
    Sqrt,
};
use mt_layout::{Box as LBox, FontMetrics, LayoutStyle, PieceFace, layout};
use mt_render::metrics::{FaceMetrics, MATH_FONT};
use mt_render::{RenderOptions, image_bounds, render, render_emf, render_svg};

fn style(size: f64) -> LayoutStyle {
    LayoutStyle::display(size)
}

/// A one-column table of `rows` variables, the material a delimiter test encloses.
fn body(rows: usize) -> Node {
    let mut matrix = Matrix::empty(rows, 1);
    for row in &mut matrix.rows {
        row[0] = Node::variable('a');
    }
    Node::Matrix(Box::new(matrix))
}

fn fenced(delim: Delim, rows: usize) -> Math {
    Math::new(Node::Fence(Box::new(Fence {
        open: delim,
        close: delim,
        body: body(rows),
        align: FenceAlign::Contents,
    })))
}

/// Metrics whose face set carries the Symbol face, or a skipped test when there is none.
///
/// The face is the Symbol font MathType draws with, which a machine without it does not have; a
/// checkout without it skips these tests and says why.
fn fence_metrics() -> Option<FaceMetrics> {
    let metrics = FaceMetrics::load();
    if metrics
        .faces()
        .piece_glyph(PieceFace::Symbol, '\u{F0E9}')
        .is_none()
    {
        eprintln!("skipping: no Symbol face in this environment");
        return None;
    }
    Some(metrics)
}

/// Metrics whose text face draws the double bar shorter than MathType's floor, or a skipped test.
///
/// The double bar is a plain character rather than a piece of the Symbol face. The tests below
/// check that it is stretched up to the floor, which only happens with a face whose glyph is
/// shorter than the floor: Latin Modern's bar already reaches further, so it is skipped.
fn short_double_bar_metrics() -> Option<FaceMetrics> {
    let metrics = FaceMetrics::load();
    let extent =
        metrics.height('\u{2016}', Font::Upright) + metrics.depth('\u{2016}', Font::Upright);
    if extent >= mt_layout::constants::DOUBLE_BAR_MIN_EXTENT {
        eprintln!("skipping: the text face draws the double bar {extent} em tall");
        return None;
    }
    Some(metrics)
}

/// With no tall-piece face at all, the preview is the compiled-in Latin Modern Math.
fn latin_metrics() -> FaceMetrics {
    FaceMetrics::parse(MATH_FONT, 0).expect("Latin Modern Math parses")
}

/// Pixel column runs of ink in `row` of the picture, as `(start, width)` in pixels.
fn ink_runs(image: &mt_render::Image, row: u32) -> Vec<(u32, u32)> {
    let mut runs = Vec::new();
    let mut start = None;
    for column in 0..image.width {
        let offset = ((row * image.width + column) * 4) as usize;
        let inked = image.rgba[offset + 3] > 0;
        match (inked, start) {
            (true, None) => start = Some(column),
            (false, Some(first)) => {
                runs.push((first, column - first));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(first) = start {
        runs.push((first, image.width - first));
    }
    runs
}

/// How wide the leftmost stroke of the picture is, in pixels, at its vertical middle.
fn stem_width(image: &mt_render::Image) -> u32 {
    let runs = ink_runs(image, image.height / 2);
    runs.first().map_or(0, |&(_, width)| width)
}

/// `B\left(g+\frac{T_c(t)}{m(t)}\right)`: the formula from the issue, written out by hand so the
/// test needs no LaTeX parser. Returns the fence's body alongside the whole formula.
fn reported_math() -> (Math, Node) {
    let t = || Node::row([Node::variable('t')]);
    let parens = |inner: Node| {
        Node::row([
            Node::symbol('(', Class::Open),
            inner,
            Node::symbol(')', Class::Close),
        ])
    };
    let numerator = Node::row([
        Node::Scripts(Box::new(Scripts::attach(
            Node::variable('T'),
            Some(Node::row([Node::variable('c')])),
            None,
        ))),
        parens(t()),
    ]);
    let denominator = Node::row([Node::variable('m'), parens(t())]);
    let body = Node::row([
        Node::variable('g'),
        Node::symbol('+', Class::Bin),
        Node::Frac(Box::new(Frac::new(numerator, denominator))),
    ]);
    let math = Math::new(Node::row([
        Node::variable('B'),
        Node::Fence(Box::new(Fence {
            open: Delim::Paren,
            close: Delim::Paren,
            body: body.clone(),
            align: FenceAlign::Axis,
        })),
    ]));
    (math, body)
}

#[test]
fn a_fraction_fence_is_fitted_to_the_fraction_it_covers() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let (math, body) = reported_math();
    let body_tree = layout(&Math::new(body), &metrics, &style(12.0));
    let tree = layout(&math, &metrics, &style(12.0));
    // Axis alignment centres the fence on the math axis and grows it symmetrically until it covers
    // the farther side of the fraction, plus the factory fence overhang.
    let axis = FontMetrics::axis_height(&metrics) * 12.0;
    let overhang = mt_layout::Spacing::default().fence_overhang / 100.0 * 12.0;
    let half = (body_tree.height() - axis).max(body_tree.depth() + axis) + overhang;
    assert!(
        (tree.height() - (axis + half)).abs() < 1e-9,
        "the parenthesis top is {} above the baseline, expected {}",
        tree.height(),
        axis + half
    );
    assert!(
        (tree.depth() - (half - axis)).abs() < 1e-9,
        "the parenthesis bottom is {} below the baseline, expected {}",
        tree.depth(),
        half - axis
    );
    assert!(
        tree.height() >= body_tree.height() && tree.depth() >= body_tree.depth(),
        "the parenthesis must cover the fraction"
    );
    let mut pieces = Vec::new();
    tree.visit(&mut |node| {
        if let LBox::FenceGlyph { ch, .. } = node {
            pieces.push(*ch);
        }
    });
    assert!(
        pieces.iter().all(|ch| matches!(
            *ch,
            '\u{F0E6}' | '\u{F0E7}' | '\u{F0E8}' | '\u{F0F6}' | '\u{F0F7}' | '\u{F0F8}'
        )),
        "the parenthesis is assembled from its own pieces: {pieces:?}"
    );
}

/// A short body keeps MathType's floor for the expanded double bar, and a tall one still fits.
#[test]
fn a_short_double_bar_keeps_math_types_height() {
    let Some(metrics) = short_double_bar_metrics() else {
        return;
    };
    let short = layout(&Math::new(body(1)), &metrics, &style(12.0));
    let tree = layout(&fenced(Delim::DoubleBar, 1), &metrics, &style(12.0));
    let extent = tree.height() + tree.depth();
    // The text glyph is 0.694 em, which is what the fence used to draw; the expanded double bar
    // MathType draws is 0.78 em at the smallest size it uses.
    assert!(
        extent >= 0.75 * 12.0,
        "the double bar is {extent} pt tall, the body {}",
        short.height() + short.depth()
    );
    assert!(
        (tree.height() - short.height() - (tree.depth() - short.depth())).abs() < 1e-9,
        "the floor is shared above and below the body"
    );

    let tall = layout(&Math::new(body(3)), &metrics, &style(12.0));
    let tree = layout(&fenced(Delim::DoubleBar, 3), &metrics, &style(12.0));
    assert!(
        tall.height() + tall.depth() > 0.78 * 12.0,
        "three rows reach past the floor"
    );
    // A face with taller prepared shapes may overshoot, but the bar always covers its body.
    assert!(tree.height() >= tall.height());
    assert!(tree.depth() >= tall.depth());
}

/// Two plain parallel signs, the way a reader keeps `\|x\|`, get the same floor as the fence.
#[test]
fn a_pair_of_parallel_signs_keeps_math_types_height() {
    let Some(metrics) = short_double_bar_metrics() else {
        return;
    };
    let tree = layout(
        &Math::new(Node::row([
            Node::symbol('\u{2016}', Class::Open),
            Node::variable('a'),
            Node::symbol('\u{2016}', Class::Close),
        ])),
        &metrics,
        &style(12.0),
    );
    let mut signs = Vec::new();
    tree.visit(&mut |node| {
        if let LBox::Glyph { ch, y, yscale, .. } = node {
            if *ch == '\u{2016}' {
                signs.push((*y, *yscale));
            }
        }
    });
    assert_eq!(signs.len(), 2, "both signs are drawn: {signs:?}");
    let plain = (metrics.height('\u{2016}', Font::Upright)
        + metrics.depth('\u{2016}', Font::Upright))
        * 12.0;
    for (_, yscale) in &signs {
        assert!(
            yscale * plain >= 0.75 * 12.0,
            "the sign is drawn {} pt tall, the plain glyph {plain}",
            yscale * plain
        );
    }
    // A sign stretched about its baseline reaches as far as the floor asks, whatever ink the
    // face puts below the baseline.
    assert!(
        tree.height() + tree.depth() >= 0.75 * 12.0,
        "the row is {} pt tall",
        tree.height() + tree.depth()
    );
}

#[test]
fn a_tall_parenthesis_is_assembled_from_symbol_pieces() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let tree = layout(&fenced(Delim::Paren, 3), &metrics, &style(12.0));
    let mut pieces = Vec::new();
    tree.visit(&mut |node| {
        if let LBox::FenceGlyph { ch, .. } = node {
            pieces.push(*ch);
        }
    });
    assert_eq!(pieces.first(), Some(&'\u{F0E6}'));
    assert_eq!(pieces.last(), Some(&'\u{F0F8}'));
    assert!(
        pieces.iter().all(|ch| matches!(
            *ch,
            '\u{F0E6}' | '\u{F0E7}' | '\u{F0E8}' | '\u{F0F6}' | '\u{F0F7}' | '\u{F0F8}'
        )),
        "a parenthesis is assembled from the parenthesis pieces only: {pieces:?}"
    );
}

#[test]
fn a_short_grown_parenthesis_is_one_continuous_stroke() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    // The reported formula. Its fence is 1.10 em tall with the real Symbol face, between the base
    // glyph's 0.91 em and the two hook pieces' 2.01 em, so a fitted assembly would leave the
    // hooks detached.
    let math =
        mt_tex::parse(r"\left(gh_{p}+v_{0}^{2}+\sqrt{\Delta}\right)").expect("the formula parses");
    let fence = match &math.body {
        Node::Fence(fence) => fence,
        Node::Row(row) => match row.as_slice() {
            [Node::Fence(fence)] => fence,
            other => panic!("expected one fence, got {other:?}"),
        },
        other => panic!("expected a fence, got {other:?}"),
    };
    let style = style(12.0);
    let tree = layout(&math, &metrics, &style);
    let mut pieces = 0;
    let mut open = None;
    tree.visit(&mut |node| match node {
        LBox::FenceGlyph { .. } => pieces += 1,
        LBox::Glyph {
            ch,
            x,
            y,
            size,
            yscale,
            ..
        } if *ch == '(' => open = Some((*x, *y, *size, *yscale)),
        _ => {}
    });
    assert_eq!(pieces, 0, "a short fence draws no pieces: {pieces} found");
    let (x, y, size, yscale) = open.expect("the fence draws an opening parenthesis");

    // The stretched glyph covers the material it encloses, like an assembled one would.
    let body = layout(&Math::new(fence.body.clone()), &metrics, &style);
    let extent =
        (metrics.height('(', Font::Upright) + metrics.depth('(', Font::Upright)) * size * yscale;
    let axis = FontMetrics::axis_height(&metrics) * 12.0;
    let overhang = mt_layout::Spacing::default().fence_overhang / 100.0 * 12.0;
    let need = 2.0 * ((body.height() - axis).max(0.0).max(body.depth() + axis) + overhang);
    assert!(
        (extent - need).abs() < 1e-9,
        "the parenthesis covers {extent} points, expected {need}"
    );

    let options = RenderOptions::default().with_scale(8.0);
    let image = render(&tree, &style, metrics.faces(), &options);
    // The stem runs the middle of the parenthesis. A gap there leaves the strip blank, which is
    // what the two hook pieces did when the joint closed too far.
    let (bx0, by0, _, _) = image_bounds(&tree, &style, metrics.faces(), &options);
    let scale = options.scale;
    let up = metrics.height('(', Font::Upright) * size * yscale;
    let down = metrics.depth('(', Font::Upright) * size * yscale;
    let top = ((y - up - by0) * scale) as i64;
    let bottom = ((y + down - by0) * scale) as i64;
    let left = ((x + 0.02 * size - bx0) * scale).max(0.0) as u32;
    let right = (((x + 0.12 * size - bx0) * scale).ceil() as u32).min(image.width);
    assert!(left < right, "the stem strip is inside the picture");
    for row in (top + (bottom - top) / 3).max(0) as u32..=(bottom - (bottom - top) / 3) as u32 {
        assert!(row < image.height, "the stem row is inside the picture");
        let inked = (left..right).any(|col| {
            image.rgba[((row as usize * image.width as usize + col as usize) * 4 + 3) as usize] > 0
        });
        assert!(inked, "the parenthesis stem has no ink at row {row}");
    }
    // A row where either side of the fence is missing shows up as a sideways jump.
    stroke_does_not_step(&image, false);
    stroke_does_not_step(&image, true);
}

#[test]
fn a_short_grown_brace_ends_in_curves() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    // The brace template with nothing typed yet. Its fence is 1.03 em tall with the real Symbol
    // face, between the base glyph's 0.91 em and the top, cusp and bottom pieces' 2.01 em at the
    // tightest joint. A fitted assembly would run the cusp's stems into the hooks' curves and
    // square off both ends of each brace.
    let tree = layout(
        &Math::new(Node::Fence(Box::new(Fence {
            open: Delim::Brace,
            close: Delim::Brace,
            body: Node::empty(),
            align: FenceAlign::Axis,
        }))),
        &metrics,
        &style(12.0),
    );
    let mut pieces = 0;
    let mut slot: Option<(f64, f64)> = None;
    tree.visit(&mut |node| match node {
        LBox::FenceGlyph { .. } => pieces += 1,
        LBox::Rule {
            x,
            width,
            dashed: true,
            ..
        } => slot = Some((*x, *width)),
        _ => {}
    });
    assert_eq!(pieces, 0, "a short brace draws no pieces: {pieces} found");
    let (slot_x, slot_width) = slot.expect("the empty slot draws its dashed box");

    // Outside the slot the picture holds the two braces and nothing else. Each end of a brace
    // curves in from the stem, so the ink at the very end starts well inside the stem. A squared
    // end puts the stem's edge on the top row.
    let options = RenderOptions::default().with_scale(8.0);
    let image = render(&tree, &style(12.0), metrics.faces(), &options);
    let (bx0, _, _, _) = image_bounds(&tree, &style(12.0), metrics.faces(), &options);
    let scale = options.scale;
    // The slot's dashes have a width of their own, so the regions stay clear of its edges.
    let slot_left = ((slot_x - bx0) * scale).ceil() as u32 - 3;
    let slot_right = ((slot_x + slot_width - bx0) * scale).floor() as u32 + 3;
    assert!(
        slot_left > 0 && slot_right + 3 < image.width,
        "the slot sits inside the picture"
    );
    let inked = |col: u32, row: u32| {
        image.rgba[((row as usize * image.width as usize + col as usize) * 4 + 3) as usize] > 0
    };
    // The column of the ink furthest out in `row` inside `columns`, left or right.
    let outermost = |mut columns: std::ops::Range<u32>, row: u32, left: bool| -> Option<u32> {
        if left {
            columns.find(|col| inked(*col, row))
        } else {
            columns.rev().find(|col| inked(*col, row))
        }
    };
    for (columns, left) in [(0..slot_left, true), (slot_right..image.width, false)] {
        let rows: Vec<u32> = (0..image.height)
            .filter(|row| outermost(columns.clone(), *row, left).is_some())
            .collect();
        let first = *rows.first().expect("the brace has ink");
        let last = *rows.last().expect("the brace has ink");
        let height = last - first;
        let furthest = |from: u32, to: u32| -> u32 {
            (first + height * from / 100..first + height * to / 100)
                .filter_map(|row| outermost(columns.clone(), row, left))
                .reduce(|a, b| if left { a.min(b) } else { a.max(b) })
                .expect("ink in the band")
        };
        // A band between the hook and the cusp, where the stem or the shoulder runs.
        let stem = furthest(15, 25);
        for (end, band) in [("top", furthest(0, 3)), ("bottom", furthest(97, 100))] {
            let inset = if left {
                i64::from(band) - i64::from(stem)
            } else {
                i64::from(stem) - i64::from(band)
            };
            // A stretched brace's end sits about a tenth of the height inside its stem. A squared
            // end sits on the stem, so a twentieth tells the two apart.
            let curve = i64::from(height / 20);
            assert!(
                inset >= curve,
                "the {end} of a {height} px brace sits {inset} px inside its stem, expected at least {curve} px of curve"
            );
        }
    }
}

#[test]
fn a_tall_radical_is_one_stretched_symbol_glyph() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let tree = layout(
        &Math::new(Node::Sqrt(Box::new(Sqrt::square(body(3))))),
        &metrics,
        &style(12.0),
    );
    let mut roots = Vec::new();
    tree.visit(&mut |node| {
        if let LBox::Glyph {
            ch, font, yscale, ..
        } = node
            && *ch == '\u{F0D6}'
        {
            roots.push((*font, *yscale));
        }
    });
    assert_eq!(roots.len(), 1, "one whole glyph: {roots:?}");
    let (font, yscale) = roots[0];
    assert_eq!(font, Font::Symbol);
    assert!(yscale > 1.0, "the glyph stretches to cover its radicand");

    let options = RenderOptions::default().with_scale(4.0);
    let image = render(&tree, &style(12.0), metrics.faces(), &options);
    // The overbar starts at the radical's advance, so ink left of it can only be the radical
    // glyph itself. Counting the whole picture would also pass on the radicand's ink.
    let bar_x = {
        let mut found = None;
        tree.visit(&mut |node| {
            if let LBox::Rule {
                x, dashed: false, ..
            } = node
            {
                found.get_or_insert(*x);
            }
        });
        found.expect("the radical draws an overbar")
    };
    let (x0, _, _, _) = image_bounds(&tree, &style(12.0), metrics.faces(), &options);
    let limit = (((bar_x - x0) * options.scale).floor() as u32).min(image.width);
    let inked = (0..image.height)
        .map(|row| {
            (0..limit)
                .filter(|&column| {
                    let offset = ((row * image.width + column) * 4) as usize;
                    image.rgba[offset + 3] > 0
                })
                .count()
        })
        .sum::<usize>();
    assert!(
        inked > 0,
        "the Symbol radical left no ink left of the overbar"
    );
}

#[test]
fn without_the_symbol_face_a_tall_radical_stretches_its_base_glyph() {
    let metrics = latin_metrics();
    let tree = layout(
        &Math::new(Node::Sqrt(Box::new(Sqrt::square(body(3))))),
        &metrics,
        &style(12.0),
    );
    let mut symbol = 0;
    let mut root = None;
    tree.visit(&mut |node| match node {
        LBox::Glyph { ch, .. } if *ch == '\u{F0D6}' => symbol += 1,
        LBox::Glyph {
            ch,
            yscale,
            variant,
            ..
        } if *ch == '\u{221A}' => root = Some((*yscale, *variant)),
        _ => {}
    });
    assert_eq!(symbol, 0, "no Symbol glyph without the face");
    assert!(
        root.is_some_and(|(yscale, variant)| yscale > 1.0 || variant > 0),
        "the upright face's radical grows instead: {root:?}"
    );
}

#[test]
fn a_tall_brace_is_assembled_from_symbol_pieces() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let tree = layout(&fenced(Delim::Brace, 3), &metrics, &style(12.0));
    let mut pieces = Vec::new();
    tree.visit(&mut |node| {
        if let LBox::FenceGlyph { ch, .. } = node {
            pieces.push(*ch);
        }
    });
    assert_eq!(pieces.first(), Some(&'\u{F0EC}'));
    assert_eq!(pieces.last(), Some(&'\u{F0FE}'));
    assert!(
        pieces
            .iter()
            .any(|ch| matches!(*ch, '\u{F0ED}' | '\u{F0FD}')),
        "a brace carries a cusp piece: {pieces:?}"
    );
}

#[test]
fn a_tall_bar_is_assembled_from_fences_pieces() {
    let metrics = FaceMetrics::load();
    if metrics
        .faces()
        .piece_glyph(PieceFace::Fences, '|')
        .is_none()
    {
        eprintln!("skipping: no Fences face in this environment");
        return;
    }
    let tree = layout(&fenced(Delim::Abs, 3), &metrics, &style(12.0));
    let mut pieces = Vec::new();
    tree.visit(&mut |node| {
        if let LBox::FenceGlyph { face, ch, .. } = node {
            pieces.push((*ch, *face));
        }
    });
    assert!(pieces.len() >= 2, "a bar grows by segments: {pieces:?}");
    assert!(
        pieces
            .iter()
            .all(|(ch, face)| *ch == '|' && *face == PieceFace::Fences),
        "a bar takes its segments from the Fences face: {pieces:?}"
    );
    let options = RenderOptions::default().with_scale(8.0);
    let image = render(&tree, &style(12.0), metrics.faces(), &options);
    assert!(stem_width(&image) > 0, "the Fences pieces left no ink");
}

#[test]
fn a_tall_bracket_is_assembled_from_symbol_pieces() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let options = RenderOptions::default().with_scale(8.33);
    let mut widths = Vec::new();
    // Two rows are short enough for the stretched base glyph; three rows already assemble.
    for rows in 3..=6 {
        let tree = layout(&fenced(Delim::Bracket, rows), &metrics, &style(12.0));
        let mut pieces = Vec::new();
        tree.visit(&mut |node| {
            if let LBox::FenceGlyph { ch, .. } = node {
                pieces.push(*ch);
            }
        });
        assert!(
            pieces.len() >= 4,
            "{rows} rows are drawn as two stacks of pieces: {pieces:?}"
        );
        assert!(
            pieces.iter().all(|ch| matches!(
                *ch,
                '\u{F0E9}' | '\u{F0EA}' | '\u{F0EB}' | '\u{F0F9}' | '\u{F0FA}' | '\u{F0FB}'
            )),
            "a bracket is assembled from the bracket pieces only: {pieces:?}"
        );
        assert_eq!(pieces.first(), Some(&'\u{F0E9}'));
        assert_eq!(pieces.last(), Some(&'\u{F0FB}'));
        let stems = pieces
            .iter()
            .filter(|ch| matches!(**ch, '\u{F0EA}' | '\u{F0FA}'))
            .count();
        if pieces.len() > 4 {
            assert!(
                stems >= 2,
                "a body taller than two hooks carries stem segments: {pieces:?}"
            );
        }
        let image = render(&tree, &style(12.0), metrics.faces(), &options);
        let width = stem_width(&image);
        assert!(width > 0, "{rows} rows left no ink");
        widths.push(width);
    }
    assert!(
        widths.iter().all(|width| *width == widths[0]),
        "the stroke keeps its width however tall the bracket is: {widths:?}"
    );
}

/// The rightmost (or leftmost) inked run must meet the one in the row above it.
///
/// A delimiter's pieces are stacked on one another, so the stroke crosses a joint without moving
/// sideways. A piece placed at the left of its cell instead of at its declared side bearing shows
/// up as a run that jumps to another column between two rows.
fn stroke_does_not_step(image: &mt_render::Image, right: bool) {
    let mut previous: Option<(u32, u32)> = None;
    for row in 0..image.height {
        let runs = ink_runs(image, row);
        let current = if right { runs.last() } else { runs.first() }
            .map(|&(start, width)| (start, start + width - 1));
        if let (Some((p0, p1)), Some((c0, c1))) = (previous, current) {
            assert!(
                c0 <= p1 + 1 && p0 <= c1 + 1,
                "the stroke steps sideways at row {row}: {p0}..{p1} then {c0}..{c1}"
            );
        }
        previous = current;
    }
}

#[test]
fn a_tall_fence_does_not_step_sideways_between_its_pieces() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let options = RenderOptions::default().with_scale(8.0);
    for delim in [Delim::Bracket, Delim::Paren, Delim::Brace] {
        let tree = layout(&fenced(delim, 4), &metrics, &style(12.0));
        let image = render(&tree, &style(12.0), metrics.faces(), &options);
        stroke_does_not_step(&image, false);
        stroke_does_not_step(&image, true);
    }
}

#[test]
fn a_tall_parenthesis_mirrors_across_the_fence() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let options = RenderOptions::default().with_scale(8.0);
    let tree = layout(&fenced(Delim::Paren, 4), &metrics, &style(12.0));
    let image = render(&tree, &style(12.0), metrics.faces(), &options);
    let (x0, _, _, _) = mt_render::image_bounds(&tree, &style(12.0), metrics.faces(), &options);
    let scale = options.scale;
    let mut leftmost = image.width;
    let mut rightmost = 0;
    for row in 0..image.height {
        for (start, width) in ink_runs(&image, row) {
            leftmost = leftmost.min(start);
            rightmost = rightmost.max(start + width - 1);
        }
    }
    // The opening parenthesis starts its ink on the larger of the base glyph's bearing and the
    // assembly's own; the closing one ends on the bearing the face declares. The standard Symbol
    // face mirrors the two, so the left-hand pieces' bearing is also the closing one's.
    let base = metrics
        .ink_left('(', Font::Upright)
        .expect("the text face carries a parenthesis");
    let pieces = metrics
        .fence_piece(PieceFace::Symbol, '\u{F0E6}')
        .map_or(0.0, |piece| piece.ink_left);
    let left_bearing = base.max(pieces) * 12.0 * scale;
    let right_bearing = pieces * 12.0 * scale;
    let left_gap = f64::from(leftmost) - (0.0 - x0) * scale;
    let right_gap = (tree.width() - x0) * scale - f64::from(rightmost);
    assert!(
        (left_gap - left_bearing).abs() <= 3.0,
        "the opening parenthesis starts {left_gap} px inside the fence, expected {left_bearing}"
    );
    assert!(
        (right_gap - right_bearing).abs() <= 3.0,
        "the closing parenthesis ends {right_gap} px inside the fence, expected {right_bearing}"
    );
}

#[test]
fn an_assembled_delimiter_reaches_every_backend() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let tree = layout(&fenced(Delim::Paren, 3), &metrics, &style(12.0));
    let options = RenderOptions::default().with_scale(4.0);

    let svg = render_svg(&tree, &style(12.0), metrics.faces(), &options);
    assert!(svg.contains("<path"), "the pieces are drawn as outlines");

    let image = render(&tree, &style(12.0), metrics.faces(), &options);
    let inked = image
        .rgba
        .chunks_exact(4)
        .filter(|pixel| pixel[3] > 0)
        .count();
    assert!(inked > 100, "only {inked} pixels of ink");

    let emf = render_emf(&tree, &style(12.0), metrics.faces(), &options);
    assert!(emf.len() > 100, "the metafile carries the picture");
}

#[test]
fn an_angle_bracket_is_drawn_with_strokes() {
    let metrics = latin_metrics();
    let tree = layout(&fenced(Delim::Angle, 3), &metrics, &style(12.0));
    let mut strokes = 0;
    tree.visit(&mut |node| {
        if let LBox::Stroke { .. } = node {
            strokes += 1;
        }
    });
    assert_eq!(strokes, 2, "one stroke per bracket side");
    let options = RenderOptions::default().with_scale(4.0);
    let image = render(&tree, &style(12.0), metrics.faces(), &options);
    let inked = image
        .rgba
        .chunks_exact(4)
        .filter(|pixel| pixel[3] > 0)
        .count();
    assert!(inked > 50, "the strokes left only {inked} pixels");
    let svg = render_svg(&tree, &style(12.0), metrics.faces(), &options);
    assert!(svg.contains("<path"), "the strokes are filled outlines");
    assert!(!render_emf(&tree, &style(12.0), metrics.faces(), &options).is_empty());
}

#[test]
fn every_backend_draws_the_same_assembly() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let tree = layout(&fenced(Delim::Brace, 3), &metrics, &style(12.0));
    let options = RenderOptions::default().with_scale(3.0);
    let (x0, y0, x1, y1) = mt_render::image_bounds(&tree, &style(12.0), metrics.faces(), &options);
    let (width, height) = (x1 - x0, y1 - y0);

    let image = render(&tree, &style(12.0), metrics.faces(), &options);
    assert_eq!(image.width, (width * options.scale).ceil() as u32);
    assert_eq!(image.height, (height * options.scale).ceil() as u32);

    let svg = render_svg(&tree, &style(12.0), metrics.faces(), &options);
    let view_box = svg
        .split("viewBox=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the SVG carries a view box");
    let values: Vec<f64> = view_box
        .split_whitespace()
        .filter_map(|value| value.parse().ok())
        .collect();
    assert_eq!(values.len(), 4, "view box: {view_box}");
    assert!((values[2] - width).abs() < 0.01, "view box: {view_box}");
    assert!((values[3] - height).abs() < 0.01, "view box: {view_box}");

    // EMR_HEADER: iType, nSize, then the inclusive device-unit bounds as four i32 values. The
    // device carries a fraction of a point so narrow strokes survive; the frame keeps the
    // picture's size in points, and the two bounds agree on the same ratio.
    let emf = render_emf(&tree, &style(12.0), metrics.faces(), &options);
    let record =
        |offset: usize| i32::from_le_bytes(emf[offset..offset + 4].try_into().expect("four bytes"));
    assert_eq!(record(0), 1, "the metafile starts with its header");
    let points = width.ceil() as i32;
    let units = (record(16) - record(8) + 1) / points;
    assert!(
        units >= 4,
        "the device carries only {units} units per point"
    );
    assert_eq!(record(16) - record(8) + 1, points * units);
    assert_eq!(record(20) - record(12) + 1, height.ceil() as i32 * units);
    let himetric = (f64::from(points) * 2540.0 / 72.0).round() as i32;
    assert!(
        (record(32) - himetric).abs() <= 1,
        "frame right was {}",
        record(32)
    );
}

#[test]
fn without_the_face_a_tall_bracket_stretches_its_base_glyph() {
    let metrics = latin_metrics();
    let tree = layout(&fenced(Delim::Bracket, 3), &metrics, &style(12.0));
    let mut pieces = 0;
    let mut grown = 0;
    tree.visit(&mut |node| match node {
        LBox::FenceGlyph { .. } => pieces += 1,
        // Without the face the delimiter keeps its base glyph: a taller size variant, or the base
        // shape stretched when no variant reaches far enough.
        LBox::Glyph {
            yscale, variant, ..
        } if *yscale > 1.0 || *variant > 0 => grown += 1,
        _ => {}
    });
    assert_eq!(pieces, 0, "no pieces without the face");
    assert!(grown > 0, "the base glyph grows instead");
    let options = RenderOptions::default().with_scale(4.0);
    let inked = render(&tree, &style(12.0), metrics.faces(), &options)
        .rgba
        .chunks_exact(4)
        .filter(|pixel| pixel[3] > 0)
        .count();
    assert!(inked > 100, "the fallback still draws the equation");
}

/// Gap in pixels between the picture's left edge and its leftmost ink.
fn left_ink_gap(image: &mt_render::Image) -> u32 {
    (0..image.height)
        .filter_map(|row| ink_runs(image, row).first().map(|&(start, _)| start))
        .min()
        .unwrap_or(0)
}

/// The leftmost ink edge of the tall pieces a delimiter is assembled from, in em.
fn piece_ink_left(metrics: &FaceMetrics, delim: Delim) -> f64 {
    let pieces: &[char] = match delim {
        Delim::Paren => &['\u{F0E6}', '\u{F0E7}', '\u{F0E8}'],
        Delim::Bracket => &['\u{F0E9}', '\u{F0EA}', '\u{F0EB}'],
        Delim::Brace => &['\u{F0EC}', '\u{F0ED}', '\u{F0EE}', '\u{F0EF}'],
        _ => &[],
    };
    pieces
        .iter()
        .filter_map(|ch| metrics.fence_piece(PieceFace::Symbol, *ch))
        .map(|piece| piece.ink_left)
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_tall_left_delimiter_starts_its_ink_on_the_base_glyphs_bearing() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let options = RenderOptions::default().with_scale(8.0);
    for delim in [Delim::Paren, Delim::Bracket, Delim::Brace] {
        let base = metrics.ink_left(delim.open().expect("a drawn delimiter"), Font::Upright);
        let base = base.unwrap_or(0.0);
        let assembled = base.max(piece_ink_left(&metrics, delim));
        for (rows, bearing) in [(1, base), (4, assembled)] {
            let tree = layout(&fenced(delim, rows), &metrics, &style(12.0));
            let image = render(&tree, &style(12.0), metrics.faces(), &options);
            let (x0, _, _, _) =
                mt_render::image_bounds(&tree, &style(12.0), metrics.faces(), &options);
            let gap = f64::from(left_ink_gap(&image)) - (0.0 - x0) * options.scale;
            let expected = bearing * 12.0 * options.scale;
            assert!(
                (gap - expected).abs() <= 3.0,
                "{delim:?} at {rows} rows starts its ink {gap} px inside the fence, expected {expected}"
            );
        }
    }
}

#[test]
fn a_left_delimiter_bearing_does_not_widen_the_fence() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let body_width = layout(&Math::new(body(4)), &metrics, &style(12.0)).width();
    for (delim, extend) in [
        (Delim::Paren, '\u{F0E7}'),
        (Delim::Bracket, '\u{F0EA}'),
        (Delim::Brace, '\u{F0EF}'),
    ] {
        let advance = metrics
            .fence_piece(PieceFace::Symbol, extend)
            .expect("the Symbol face carries the extension segment")
            .advance;
        let cell = (advance - mt_layout::Spacing::default().fence_kern / 100.0) * 12.0;
        let width = layout(&fenced(delim, 4), &metrics, &style(12.0)).width();
        assert!(
            (width - (2.0 * cell + body_width)).abs() < 1e-6,
            "{delim:?}: the fence is {width} pt wide, its two cells and body {:.6}",
            2.0 * cell + body_width
        );
    }
}

#[test]
fn a_horizontal_brace_prefers_the_fences_family() {
    let metrics = FaceMetrics::load();
    if metrics
        .faces()
        .piece_glyph(PieceFace::Fences, '0')
        .is_none()
    {
        eprintln!("skipping: no Fences face in this environment");
        return;
    }
    let tree = layout(
        &Math::new(Node::Accent(Box::new(Accent {
            kind: AccentKind::UnderBrace,
            base: Node::row(['a', 'a', 'a', 'a', 'a'].map(Node::variable)),
            under: true,
        }))),
        &metrics,
        &style(12.0),
    );
    let mut brace = None;
    tree.visit(&mut |node| {
        if let LBox::Glyph {
            ch, font, xscale, ..
        } = node
        {
            if *font == Font::Fences {
                brace = Some((*ch, *xscale));
            }
        }
    });
    let (ch, xscale) = brace.expect("the brace is drawn from the Fences face");
    assert!(
        matches!(ch, '0'..='4' | ':' | ';'),
        "an underbrace uses the bottom family: {ch:?}"
    );
    assert!(
        xscale > 1.0,
        "the body is wider than the widest family member"
    );
}
