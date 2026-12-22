//! Output tests: real properties of the PNG and EPS a laid-out equation produces.

use mt_core::{Accent, AccentKind, Class, Delim, Font, Math, Matrix, Node, Scripts};
use mt_layout::{ApproxMetrics, Box as LBox, FontMetrics, LayoutStyle, layout};
use mt_render::metrics::{FaceMetrics, Faces, MATH_FONT};
use mt_render::{
    Image, Padding, RenderError, RenderOptions, image_bounds, image_bounds_with_padding,
    image_metrics_with_padding, image_size, render, render_eps, render_png, render_with_padding,
};

fn faces() -> Faces {
    Faces::latin_modern().expect("the bundled font parses")
}

fn style() -> LayoutStyle {
    LayoutStyle::display(10.0)
}

/// An upright digit.
fn digit(d: char) -> Node {
    Node::char_with(d, Class::Ord, Font::Upright)
}

/// `base` with a superscript.
fn superscript(base: Node, sup: Node) -> Node {
    Node::Scripts(Box::new(Scripts {
        base,
        sub: None,
        sup: Some(sup),
        precedes: false,
    }))
}

/// Lay out a body at full size with the approximate metrics.
fn boxes(body: Node) -> LBox {
    layout(&Math::new(body), &ApproxMetrics, &style())
}

/// `x^2 + y^2 = z^2`, a mixed equation with scripts, a binary operator and a relation.
fn sample() -> LBox {
    boxes(Node::row([
        superscript(Node::variable('x'), digit('2')),
        Node::symbol('+', Class::Bin),
        superscript(Node::variable('y'), digit('2')),
        Node::symbol('=', Class::Rel),
        superscript(Node::variable('z'), digit('2')),
    ]))
}

/// A single scripted variable.
fn scripted() -> LBox {
    boxes(superscript(Node::variable('x'), digit('2')))
}

/// Dimensions in the PNG IHDR chunk.
fn png_dimensions(png: &[u8]) -> (u32, u32) {
    assert_eq!(
        &png[..8],
        &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a],
        "PNG magic"
    );
    assert_eq!(&png[12..16], b"IHDR", "first chunk is IHDR");
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    (width, height)
}

/// Alpha of the pixel at `(x, y)`.
fn alpha(image: &Image, x: u32, y: u32) -> u8 {
    image.rgba[(y as usize * image.width as usize + x as usize) * 4 + 3]
}

/// The leftmost column that carries ink.
fn first_inked_column(image: &Image) -> Option<u32> {
    for x in 0..image.width {
        for y in 0..image.height {
            if alpha(image, x, y) > 0 {
                return Some(x);
            }
        }
    }
    None
}

#[test]
fn png_has_magic_and_header_dimensions_matching_the_image() {
    let faces = faces();
    let tree = sample();
    let options = RenderOptions::default().with_scale(2.0);
    let png = render_png(&tree, &style(), &faces, &options).expect("PNG encodes");

    let (width, height) = png_dimensions(&png);
    let image = render(&tree, &style(), &faces, &options);
    assert_eq!((width, height), (image.width, image.height));
    assert_eq!(
        (width, height),
        image_size(&tree, &style(), &faces, &options)
    );
    assert!(
        width > 12 && height > 12,
        "the equation occupies a real image: {width}x{height}"
    );
}

#[test]
fn a_glyph_puts_ink_inside_the_box_and_none_in_the_corner() {
    let faces = faces();
    let tree = boxes(Node::variable('x'));
    let options = RenderOptions::default().with_scale(3.0);
    let image = render(&tree, &style(), &faces, &options);

    let inked = image.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
    assert!(
        inked > 10,
        "the glyph leaves a real mark, got {inked} pixels"
    );

    // The top-left corner sits in the padding, away from every glyph.
    assert_eq!(image.rgba[3], 0, "the corner is background");
}

#[test]
fn scale_multiplies_the_output_dimensions() {
    let faces = faces();
    let tree = boxes(Node::row([
        Node::variable('x'),
        Node::symbol('+', Class::Bin),
        digit('1'),
    ]));
    let (x0, y0, x1, y1) = image_bounds(&tree, &style(), &faces, &RenderOptions::default());
    let (width, height) = (x1 - x0, y1 - y0);

    let small = render(
        &tree,
        &style(),
        &faces,
        &RenderOptions::default().with_scale(1.0),
    );
    let large = render(
        &tree,
        &style(),
        &faces,
        &RenderOptions::default().with_scale(2.0),
    );

    assert_eq!(small.width as f64, width.ceil());
    assert_eq!(small.height as f64, height.ceil());
    assert_eq!(large.width as f64, (width * 2.0).ceil());
    assert_eq!(large.height as f64, (height * 2.0).ceil());
    assert!(large.width >= small.width * 2 - 1 && large.height >= small.height * 2 - 1);
}

#[test]
fn a_rule_renders_as_a_filled_band() {
    let faces = faces();
    let rule = LBox::Rule {
        x: 5.0,
        y: 0.0,
        width: 10.0,
        height: 1.0,
        depth: 1.0,
        dashed: false,
    };
    let tree = LBox::HBox {
        items: vec![rule],
        width: 20.0,
        height: 1.0,
        depth: 1.0,
    };
    let options = RenderOptions::default().with_scale(4.0);
    let image = render(&tree, &style(), &faces, &options);

    let (bx0, by0, _, _) = image_bounds(&tree, &style(), &faces, &options);
    // Bottom edge of the band in pixels; the band spans rows [top, bottom).
    let band_top = ((0.0 - 1.0 - by0) * 4.0) as u32;
    let band_bottom = ((0.0 + 1.0 - by0) * 4.0) as u32;
    assert!(band_bottom > band_top);
    let middle = (band_top + band_bottom) / 2;
    let column = ((5.0 + 5.0 + 0.0 - bx0) * 4.0) as u32; // interior of the rule

    assert_eq!(
        alpha(&image, column, middle),
        255,
        "inside the band is filled"
    );
    assert!(
        band_top >= 2 && alpha(&image, column, band_top - 2) == 0,
        "above the band is empty"
    );
}

#[test]
fn a_dashed_rule_leaves_gaps() {
    let faces = faces();
    let rule = LBox::Rule {
        x: 5.0,
        y: 0.0,
        width: 10.0,
        height: 1.0,
        depth: 1.0,
        dashed: true,
    };
    let tree = LBox::HBox {
        items: vec![rule],
        width: 20.0,
        height: 1.0,
        depth: 1.0,
    };
    let options = RenderOptions::default().with_scale(4.0);
    let image = render(&tree, &style(), &faces, &options);

    let (bx0, _, _, _) = image_bounds(&tree, &style(), &faces, &options);
    let col0 = ((5.0 - bx0) * 4.0) as u32;
    let col1 = ((15.0 - bx0) * 4.0) as u32;

    // Some row along the outline must carry both dashes and the gaps between them.
    let mut row_with_gaps = None;
    for y in 0..image.height {
        let mut inked = 0u32;
        let mut empty = 0u32;
        for x in col0..col1 {
            if alpha(&image, x, y) > 0 {
                inked += 1;
            } else {
                empty += 1;
            }
        }
        if inked > 0 && empty > 0 {
            row_with_gaps = Some((y, inked, empty));
            break;
        }
    }
    let (y, inked, empty) = row_with_gaps.expect("a dashed outline has gaps");
    assert!(
        inked >= 2 && empty >= 2,
        "row {y} has {inked} ink and {empty} gaps"
    );
}

#[test]
fn eps_contains_the_required_structures() {
    let faces = faces();
    let tree = scripted();
    let eps = render_eps(&tree, &style(), &faces, &RenderOptions::default());

    assert!(eps.starts_with("%!PS-Adobe-3.0 EPSF-3.0"), "EPS header");
    assert!(eps.contains("%%BoundingBox:"), "integer bounding box");
    assert!(eps.contains("moveto"), "path start");
    assert!(eps.contains("curveto"), "outline curves");
    assert!(eps.contains("showpage"), "page trailer");
    assert!(eps.contains("%%EOF"), "EPS terminator");

    // Glyph outlines are emitted as Bézier paths, so curves follow the `moveto`s.
    let moves = eps.matches("moveto").count();
    let curves = eps.matches("curveto").count();
    assert!(moves >= 1, "at least one contour: {moves}");
    assert!(curves >= 1, "at least one outline curve: {curves}");
}

#[test]
fn eps_bounding_box_matches_the_image_box() {
    let faces = faces();
    let tree = sample();
    let (x0, y0, x1, y1) = image_bounds(&tree, &style(), &faces, &RenderOptions::default());
    let eps = render_eps(&tree, &style(), &faces, &RenderOptions::default());

    let line = eps
        .lines()
        .find(|line| line.starts_with("%%BoundingBox:"))
        .expect("a %%BoundingBox line");
    let values: Vec<i64> = line["%%BoundingBox:".len()..]
        .split_whitespace()
        .map(|part| part.parse().expect("an integer"))
        .collect();
    assert_eq!(values.len(), 4);
    assert_eq!(values[0], 0);
    assert_eq!(values[1], 0);
    assert_eq!(values[2] as f64, (x1 - x0).ceil(), "width in points");
    assert_eq!(values[3] as f64, (y1 - y0).ceil(), "height in points");
}

#[test]
fn eps_rule_rectangle_spans_the_rule_box() {
    let faces = faces();
    let rule = LBox::Rule {
        x: 5.0,
        y: 0.0,
        width: 10.0,
        height: 1.0,
        depth: 1.0,
        dashed: false,
    };
    let tree = LBox::HBox {
        items: vec![rule],
        width: 20.0,
        height: 1.0,
        depth: 1.0,
    };
    let options = RenderOptions::default();
    let (bx0, _, _, by1) = image_bounds(&tree, &style(), &faces, &options);
    let eps = render_eps(&tree, &style(), &faces, &options);

    // The rule is filled as `newpath <llx> <lly> <width> <height> rectfill`, after the y flip.
    let line = eps
        .lines()
        .find(|line| line.ends_with("rectfill"))
        .expect("the rule is filled with a rectangle");
    let values: Vec<f64> = line
        .split_whitespace()
        .filter_map(|token| token.parse().ok())
        .collect();
    assert_eq!(values.len(), 4, "a corner, width and height: {line}");
    let (llx, lly, width, height) = (values[0], values[1], values[2], values[3]);

    // The rectangle runs from the depth edge (layout y + depth) up to the top edge (y - height).
    assert!(
        (llx - (5.0 - bx0)).abs() < 1e-3,
        "left edge at {llx}, expected {}",
        5.0 - bx0
    );
    assert!((width - 10.0).abs() < 1e-3, "width {width}");
    assert!(
        height > 0.0,
        "the rectangle height must be positive, got {height}"
    );
    assert!(
        (height - 2.0).abs() < 1e-3,
        "height spans -1..1 in layout points, got {height}"
    );
    assert!(
        (lly - (by1 - 1.0)).abs() < 1e-3,
        "lower edge at {lly}, expected {}",
        by1 - 1.0
    );
    assert!(
        (lly + height - (by1 + 1.0)).abs() < 1e-3,
        "upper edge at {}",
        lly + height
    );
}

#[test]
fn an_empty_hbox_still_renders_a_valid_tiny_image() {
    let faces = faces();
    let tree = LBox::HBox {
        items: vec![],
        width: 0.0,
        height: 0.0,
        depth: 0.0,
    };
    let options = RenderOptions::default();
    let image = render(&tree, &style(), &faces, &options);

    // Six points of padding each way, rounded up at scale one.
    assert_eq!((image.width, image.height), (6, 6));
    assert_eq!(image.rgba.len(), 6 * 6 * 4);
    assert!(
        image.rgba.iter().all(|&byte| byte == 0),
        "transparent background"
    );

    let png = render_png(&tree, &style(), &faces, &options).expect("PNG encodes");
    assert_eq!(png_dimensions(&png), (6, 6));

    // An opaque background fills every pixel.
    let opaque = RenderOptions::default().with_background(Some([255, 0, 0, 255]));
    let filled = render(&tree, &style(), &faces, &opaque);
    assert!(
        filled
            .rgba
            .chunks_exact(4)
            .all(|pixel| pixel == [255, 0, 0, 255])
    );

    // EPS is valid too.
    let eps = render_eps(&tree, &style(), &faces, &options);
    assert!(eps.contains("%%BoundingBox: 0 0 6 6"));
    assert!(eps.contains("showpage"));
}

#[test]
fn a_glyph_at_ten_points_starts_near_that_column() {
    let faces = faces();
    let glyph = LBox::Glyph {
        ch: 'x',
        font: Font::Italic,
        x: 10.0,
        y: 0.0,
        size: 10.0,
        yscale: 1.0,
        xscale: 1.0,
        variant: 0,
    };
    let tree = LBox::HBox {
        items: vec![glyph],
        width: 15.0,
        height: 5.0,
        depth: 3.0,
    };
    let options = RenderOptions::default(); // scale 1, padding 0.3 em = 3 pt
    let image = render(&tree, &style(), &faces, &options);

    let (bx0, ..) = image_bounds(&tree, &style(), &faces, &options);
    let expected = (10.0 - bx0).round() as i64;
    let left = first_inked_column(&image).expect("the glyph is drawn") as i64;
    assert!(
        (left - expected).abs() <= 4,
        "leftmost ink at column {left}, expected near {expected}"
    );

    // Sanity: the ink really is on the right side of the image, not at the origin.
    assert!(
        left > (0.0 - bx0) as i64 + 5,
        "the glyph is not drawn at the padding edge"
    );
}

/// `RenderOptions` keeps the single `padding_em` field, so code written against 0.3.0 compiles
/// unchanged.
#[test]
fn options_keep_the_single_padding_field() {
    let options = RenderOptions::default()
        .with_scale(2.0)
        .with_padding_em(0.5)
        .with_foreground([0, 0, 0, 255])
        .with_background(None);
    assert_eq!(options.padding(), Padding::uniform(0.5));
}

/// The four sides are set one by one for a picture that must fill a frame: each side is padded
/// by its own value, and the two-axis builders keep working on such a padding by changing the
/// pair of sides they name.
#[test]
fn sides_padding_pads_each_side_on_its_own() {
    let faces = faces();
    let tree = sample();
    let size = style().size;
    let tight = Padding::new(0.0, 0.0);
    let (x0, y0, x1, y1) = image_bounds_with_padding(&tree, &style(), &faces, tight);
    let sides = Padding::sides(1.0, 2.0, 3.0, 4.0);
    let (sx0, sy0, sx1, sy1) = image_bounds_with_padding(&tree, &style(), &faces, sides);
    assert!((sx0 - (x0 - size)).abs() < 1e-9, "left side {}", sx0 - x0);
    assert!(
        (sy0 - (y0 - 2.0 * size)).abs() < 1e-9,
        "top side {}",
        sy0 - y0
    );
    assert!(
        (sx1 - (x1 + 3.0 * size)).abs() < 1e-9,
        "right side {}",
        sx1 - x1
    );
    assert!(
        (sy1 - (y1 + 4.0 * size)).abs() < 1e-9,
        "bottom side {}",
        sy1 - y1
    );
    let (hx0, hy0, hx1, hy1) =
        image_bounds_with_padding(&tree, &style(), &faces, sides.with_horizontal(0.5));
    assert!(
        (hx0 - (x0 - 0.5 * size)).abs() < 1e-9,
        "left after with_horizontal"
    );
    assert!(
        (hx1 - (x1 + 0.5 * size)).abs() < 1e-9,
        "right after with_horizontal"
    );
    assert_eq!(
        (hy0, hy1),
        (sy0, sy1),
        "with_horizontal touched the vertical sides"
    );
    let (vx0, vy0, vx1, vy1) =
        image_bounds_with_padding(&tree, &style(), &faces, sides.with_vertical(1.5));
    assert_eq!(
        (vx0, vx1),
        (sx0, sx1),
        "with_vertical touched the horizontal sides"
    );
    assert!(
        (vy0 - (y0 - 1.5 * size)).abs() < 1e-9,
        "top after with_vertical"
    );
    assert!(
        (vy1 - (y1 + 1.5 * size)).abs() < 1e-9,
        "bottom after with_vertical"
    );
}

/// The two axes are independent: a render can drop the side band while keeping the vertical air
/// that places the baseline, which is what a picture placed inline needs.
#[test]
fn horizontal_padding_is_separate_from_vertical_padding() {
    let faces = faces();
    let tree = sample();
    let padded = RenderOptions::default().with_scale(3.0);
    let full = padded.padding();
    let tight = Padding::new(0.0, full.vertical_em);
    let pad = padded.padding_em * style().size;

    let (x0, y0, x1, y1) = image_bounds_with_padding(&tree, &style(), &faces, full);
    let (tx0, ty0, tx1, ty1) = image_bounds_with_padding(&tree, &style(), &faces, tight);
    assert_eq!((ty0, ty1), (y0, y1), "the vertical padding changed");
    assert!(
        (tx0 - x0 - pad).abs() < 1e-9,
        "left edge {tx0}, padded {x0}"
    );
    assert!(
        (x1 - tx1 - pad).abs() < 1e-9,
        "right edge {tx1}, padded {x1}"
    );

    let padded_metrics = image_metrics_with_padding(&tree, &style(), &faces, &padded, full);
    let tight_metrics = image_metrics_with_padding(&tree, &style(), &faces, &padded, tight);
    assert_eq!(
        (tight_metrics.height, tight_metrics.baseline),
        (padded_metrics.height, padded_metrics.baseline),
        "the vertical size or the baseline moved"
    );
    let trimmed =
        f64::from(padded_metrics.width - tight_metrics.width) / 2.0 / padded.scale.max(1.0);
    assert!(
        (trimmed - pad).abs() <= 1.0 / padded.scale,
        "trimmed {trimmed} points per side, expected {pad}"
    );

    let tight_image = render_with_padding(&tree, &style(), &faces, &padded, tight);
    assert_eq!(tight_image.height, padded_metrics.height);
    assert_eq!(first_inked_column(&tight_image), Some(0));
}

#[test]
fn glyph_ink_beyond_the_advance_grows_the_image() {
    let faces = faces();
    let glyph = LBox::Glyph {
        ch: 'x',
        font: Font::Italic,
        x: 0.0,
        y: 0.0,
        size: 10.0,
        yscale: 1.0,
        xscale: 1.0,
        variant: 0,
    };
    // A deliberately too-narrow enclosing box: the glyph is wider than its advance.
    let tree = LBox::HBox {
        items: vec![glyph],
        width: 1.0,
        height: 1.0,
        depth: 1.0,
    };
    let options = RenderOptions::default();
    let pad = options.padding_em * style().size;

    let (_, _, x1, _) = image_bounds(&tree, &style(), &faces, &options);
    assert!(
        x1 > 1.0 + pad,
        "the ink box grew past the advance, x1 = {x1}"
    );

    let image = render(&tree, &style(), &faces, &options);
    let mut rightmost = 0;
    for x in 0..image.width {
        for y in 0..image.height {
            if alpha(&image, x, y) > 0 {
                rightmost = x;
            }
        }
    }
    assert!(
        rightmost > 3,
        "the overflowing glyph was still drawn, rightmost = {rightmost}"
    );
    assert!(rightmost < image.width, "the ink stayed inside the image");
}

/// Width of the first ink run in row `y`, i.e. the stroke at the left edge of the formula.
fn first_run_width(image: &Image, y: u32) -> u32 {
    let mut width = 0;
    let mut started = false;
    for x in 0..image.width {
        if alpha(image, x, y) > 128 {
            started = true;
            width += 1;
        } else if started {
            break;
        }
    }
    width
}

/// The vertical middle of the inked area, where the bracket's stem is a plain vertical stroke.
fn middle_inked_row(image: &Image) -> Option<u32> {
    let mut top = None;
    let mut bottom = None;
    for y in 0..image.height {
        if (0..image.width).any(|x| alpha(image, x, y) > 128) {
            top.get_or_insert(y);
            bottom = Some(y);
        }
    }
    Some((top? + bottom?) / 2)
}

#[test]
fn a_growing_bracket_does_not_fatten_its_stem() {
    let faces = faces();
    let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("the bundled math font parses");
    let style = LayoutStyle::display(12.0);
    let options = RenderOptions::default().with_scale(8.33);
    let mut widths = Vec::new();
    for rows in 1..=4 {
        let mut matrix = Matrix::empty(rows, 1);
        for row in &mut matrix.rows {
            row[0] = Node::variable('a');
        }
        matrix.delims = Some((Delim::Bracket, Delim::Bracket));
        let tree = layout(&Math::new(Node::Matrix(Box::new(matrix))), &metrics, &style);
        let image = render(&tree, &style, &faces, &options);
        let row = middle_inked_row(&image).expect("the bracket has ink");
        widths.push(first_run_width(&image, row));
    }
    let smallest = widths.iter().copied().min().unwrap_or(0);
    let largest = widths.iter().copied().max().unwrap_or(0);
    assert!(
        largest - smallest <= 2,
        "bracket stems keep their weight across 1 to 4 rows, got {widths:?} px"
    );
}

/// The size, vertical stretch and variant of the single glyph `ch` in a laid-out formula.
fn glyph_shape(tree: &LBox, ch: char) -> Option<(f64, f64, u16)> {
    let mut found = None;
    tree.visit(&mut |node| {
        if let LBox::Glyph {
            ch: seen,
            size,
            yscale,
            variant,
            ..
        } = node
            && *seen == ch
        {
            found = Some((*size, *yscale, *variant));
        }
    });
    found
}

#[test]
fn a_superscript_clears_the_drawn_glyphs_italic_correction() {
    // Real layout over the bundled math face: the superscript starts one MATH italic correction
    // past the advance of the glyph the base box actually carries, so the metric the metrics
    // layer reports and the glyph the layout draws agree.
    let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("the bundled math font parses");
    let style = LayoutStyle::display(10.0);
    let tree = layout(
        &Math::new(superscript(Node::variable('F'), digit('2'))),
        &metrics,
        &style,
    );
    let mut base = None;
    let mut sup = None;
    tree.visit(&mut |node| {
        if let LBox::Glyph {
            ch, font, x, size, ..
        } = node
        {
            if *ch == '\u{1D439}' {
                base = Some((*ch, *font, *x, *size));
            } else if *ch == '2' {
                sup = Some(*x);
            }
        }
    });
    let (ch, font, base_x, size) = base.expect("the italic F");
    let correction = metrics.italic_correction(ch, font) * size;
    assert!(
        (correction - 1.34).abs() < 1e-9,
        "F correction was {correction}"
    );
    let expected = base_x
        + metrics.advance(ch, font) * size
        + correction
        + mt_layout::Spacing::default().script_kern / 100.0 * size;
    let sup_x = sup.expect("the superscript");
    assert!(
        (sup_x - expected).abs() < 1e-9,
        "the superscript starts at {sup_x}, expected {expected}"
    );
}

#[test]
fn a_growing_radical_prefers_size_variants_and_stretches_past_them() {
    let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("the bundled math font parses");
    let style = LayoutStyle::display(12.0);
    let mut shapes = Vec::new();
    for rows in 1..=3 {
        let mut matrix = Matrix::empty(rows, 1);
        for row in &mut matrix.rows {
            row[0] = Node::variable('a');
        }
        let tree = layout(
            &Math::new(Node::Sqrt(Box::new(mt_core::Sqrt::square(Node::Matrix(
                Box::new(matrix),
            ))))),
            &metrics,
            &style,
        );
        shapes.push(glyph_shape(&tree, '\u{221A}').expect("the radical sign"));
    }
    for (size, yscale, _) in &shapes[..2] {
        assert_eq!(*size, 12.0, "the sign keeps the surrounding size");
        assert_eq!(*yscale, 1.0, "a prepared height covers the radicand");
    }
    assert_eq!(shapes[0].2, 0, "a single row uses the base sign");
    assert!(
        shapes[1].2 > 0,
        "a two-row radicand picks a prepared sign: {shapes:?}"
    );
    // The bundled face's prepared radicals stop below three rows, so the sign grows to the
    // surrounding size and stretches its strokes instead of taking a variant.
    assert_eq!(shapes[2].0, 12.0, "the sign keeps the surrounding size");
    assert!(
        shapes[2].1 > 1.0,
        "a three-row radicand stretches the sign: {shapes:?}"
    );
}

#[test]
fn render_error_displays() {
    let error = RenderError::Png("boom".to_owned());
    assert!(error.to_string().contains("boom"));
}

#[test]
fn a_horizontal_brace_takes_a_prepared_shape_near_the_base_width() {
    // Latin Modern Math carries prepared wider shapes for the brace, so the accent reaches a wide
    // base by stepping to one of them instead of stretching the smallest shape by a large factor.
    let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("the bundled font parses");
    let mut matrix = Matrix::empty(1, 2);
    matrix.rows[0][0] = Node::variable('V');
    matrix.rows[0][1] = Node::variable('0');
    let tree = layout(
        &Math::new(Node::Accent(Box::new(Accent {
            kind: AccentKind::UnderBrace,
            base: Node::Matrix(Box::new(matrix)),
            under: true,
        }))),
        &metrics,
        &style(),
    );
    let mut brace = None;
    tree.visit(&mut |node| {
        if let LBox::Glyph {
            ch,
            variant,
            xscale,
            ..
        } = node
        {
            if *ch == '\u{23DF}' {
                brace = Some((*variant, *xscale));
            }
        }
    });
    let (variant, xscale) = brace.expect("the brace is drawn");
    assert!(
        variant > 0,
        "a prepared wider shape is used, not the base one"
    );
    assert_eq!(
        xscale, 1.0,
        "a prepared shape covers the base without stretching"
    );
    assert!(tree.width() > 10.0, "the base is wider than one em");
}
