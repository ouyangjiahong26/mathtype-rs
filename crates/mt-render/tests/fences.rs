//! Previews of delimiters that outgrow their base glyph.
//!
//! MathType assembles a tall delimiter from pieces of its Fences face, and draws a tall angle
//! bracket as two strokes instead. These tests follow the layout into the pictures the three
//! backends produce: which pieces a delimiter is made of, that the stroke keeps its width however
//! tall the assembly is, and that a missing Fences face falls back to the stretched glyph.

use mt_core::{Delim, Fence, Math, Matrix, Node};
use mt_layout::{Box as LBox, LayoutStyle, layout};
use mt_render::metrics::{FaceMetrics, MATH_FONT};
use mt_render::{RenderOptions, render, render_emf, render_svg};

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
    })))
}

/// Metrics whose face set carries the Fences face, or a skipped test when there is none.
///
/// The face is MathType's own and is never committed, so a checkout without MathType installed and
/// without `MATHTYPE_RS_FONT_DIR` pointing at the face skips these tests and says why.
fn fence_metrics() -> Option<FaceMetrics> {
    let metrics = FaceMetrics::load();
    if metrics.faces().fence_glyph('F').is_none() {
        eprintln!("skipping: no Fences face in this environment");
        return None;
    }
    Some(metrics)
}

/// With no Fences face at all, the preview is the compiled-in Latin Modern Math.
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

#[test]
fn a_tall_bracket_is_assembled_from_fences_pieces() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let options = RenderOptions {
        scale: 8.33,
        ..RenderOptions::default()
    };
    let mut widths = Vec::new();
    for rows in 2..=5 {
        let tree = layout(&fenced(Delim::Bracket, rows), &metrics, &style(12.0));
        let mut pieces = Vec::new();
        tree.visit(&mut |node| {
            if let LBox::FenceGlyph { ch, .. } = node {
                pieces.push(*ch);
            }
        });
        assert!(
            pieces.len() >= 6,
            "{rows} rows are drawn as two stacks of pieces: {pieces:?}"
        );
        assert!(
            pieces
                .iter()
                .all(|ch| matches!(*ch, 'L' | 'M' | 'N' | 'O' | 'P' | 'Q')),
            "a bracket is assembled from the bracket pieces only: {pieces:?}"
        );
        assert_eq!(pieces.first(), Some(&'L'));
        assert_eq!(pieces.last(), Some(&'Q'));
        let stems = pieces.iter().filter(|ch| matches!(**ch, 'M' | 'P')).count();
        assert!(
            stems >= 2,
            "each side carries at least one stem segment: {pieces:?}"
        );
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

#[test]
fn an_assembled_delimiter_reaches_every_backend() {
    let Some(metrics) = fence_metrics() else {
        return;
    };
    let tree = layout(&fenced(Delim::Paren, 3), &metrics, &style(12.0));
    let options = RenderOptions {
        scale: 4.0,
        ..RenderOptions::default()
    };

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
    let options = RenderOptions {
        scale: 4.0,
        ..RenderOptions::default()
    };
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
    let options = RenderOptions {
        scale: 3.0,
        ..RenderOptions::default()
    };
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
    // metafile counts in points, so its extent is the same picture at `scale` 1.
    let emf = render_emf(&tree, &style(12.0), metrics.faces(), &options);
    let record =
        |offset: usize| i32::from_le_bytes(emf[offset..offset + 4].try_into().expect("four bytes"));
    assert_eq!(record(0), 1, "the metafile starts with its header");
    assert_eq!(record(16) - record(8) + 1, width.ceil() as i32);
    assert_eq!(record(20) - record(12) + 1, height.ceil() as i32);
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
    let options = RenderOptions {
        scale: 4.0,
        ..RenderOptions::default()
    };
    let inked = render(&tree, &style(12.0), metrics.faces(), &options)
        .rgba
        .chunks_exact(4)
        .filter(|pixel| pixel[3] > 0)
        .count();
    assert!(inked > 100, "the fallback still draws the equation");
}
