//! Preview tests for the MathType letter faces: glyph choice, metrics and pixels.
//!
//! The fonts are development storage in this repository and are not part of the published
//! package, so every test that needs them skips, and says why, when the checkout has no such
//! directory.

use mt_core::{Accent, AccentKind, Class, Font, Frac, Math, Node};
/// Embellishment gap of the factory spacing table, in em.
fn accent_gap() -> f64 {
    mt_layout::Spacing::default().embellishment_gap / 100.0
}
use mt_layout::{Box as LBox, LayoutStyle, layout, math_variant};
use mt_render::metrics::{FaceMetrics, Faces, MATH_FONT};
use mt_render::{Image, RenderOptions, image_size, render, render_emf, render_png, render_svg};
use std::path::{Path, PathBuf};

fn style() -> LayoutStyle {
    LayoutStyle::display(18.0)
}

/// The directory the MathType letter faces are committed to, or `None` when it is absent.
fn committed_letter_faces() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/mathtype");
    dir.join("eumat1.ttf").is_file().then_some(dir)
}

/// Metrics drawn with the committed letter faces, or `None` when the checkout has no such fonts.
fn metrics() -> Option<FaceMetrics> {
    let dir = committed_letter_faces()?;
    Some(FaceMetrics::from_faces(
        Faces::from_dir(&dir).expect("the committed fonts load"),
    ))
}

/// Metrics drawn with the committed letter faces, or a skipped test when they are absent.
macro_rules! letter_face_metrics {
    () => {
        match metrics() {
            Some(metrics) => metrics,
            None => {
                eprintln!("skipping: this checkout has no assets/fonts/mathtype/eumat1.ttf");
                return;
            }
        }
    };
}

/// The equation for one letter in one face.
fn letter(ch: char, font: Font) -> Math {
    Math::new(Node::char_with(ch, Class::Ord, font))
}

fn boxes(math: &Math, metrics: &FaceMetrics) -> LBox {
    layout(math, metrics, &style())
}

/// The advance of `ch` in `font`, read straight from the face the preview uses.
fn face_advance(metrics: &FaceMetrics, ch: char, font: Font) -> f64 {
    let face = metrics
        .faces()
        .letter_face(font)
        .expect("the face is configured");
    let glyph = face
        .glyph_index_by_name(&ch.to_string())
        .unwrap_or_else(|| panic!("{ch} is named in the face"));
    f64::from(
        face.glyph_hor_advance(glyph)
            .expect("the glyph has an advance"),
    ) / f64::from(face.units_per_em())
}

/// Count pixels whose alpha differs between two equally sized images.
fn differing_pixels(first: &Image, second: &Image) -> usize {
    assert_eq!((first.width, first.height), (second.width, second.height));
    first
        .rgba
        .chunks_exact(4)
        .zip(second.rgba.chunks_exact(4))
        .filter(|(a, b)| a[3] != b[3])
        .count()
}

#[test]
fn the_four_math_variants_take_the_euclid_glyphs() {
    let metrics = letter_face_metrics!();
    let faces = metrics.faces();
    for (font, letter, name) in [
        (Font::Script, 'A', "A"),
        (Font::DoubleStruck, 'A', "A"),
        (Font::DoubleStruck, 'R', "R"),
        (Font::Fraktur, 'g', "g"),
    ] {
        let ch = math_variant(letter, font);
        let face = faces.letter_face(font).expect("the face is configured");
        let expected = face
            .glyph_index_by_name(name)
            .unwrap_or_else(|| panic!("{name} is named in the face"));
        let (selected, glyph) = faces.glyph(ch, font).expect("the glyph resolves");
        assert!(std::ptr::eq(selected, face), "{letter} took another face");
        assert_eq!(glyph, expected, "{letter} took another glyph");
    }
}

#[test]
fn every_letter_a_face_has_is_drawn_from_that_face() {
    let metrics = letter_face_metrics!();
    let faces = metrics.faces();
    for font in [
        Font::Script,
        Font::BoldScript,
        Font::DoubleStruck,
        Font::Fraktur,
        Font::BoldFraktur,
    ] {
        let letter_face = faces.letter_face(font).expect("the face is configured");
        for base in ('A'..='Z').chain('a'..='z') {
            let ch = math_variant(base, font);
            match letter_face.glyph_index_by_name(&base.to_string()) {
                Some(expected) => {
                    let (face, glyph) = faces
                        .glyph(ch, font)
                        .expect("the letter face has the glyph");
                    assert!(
                        std::ptr::eq(face, letter_face),
                        "{base} in {font:?} took the main face"
                    );
                    assert_eq!(glyph, expected, "{base} in {font:?} took another glyph");
                }
                None => {
                    // Euclid Math One and Math Two carry uppercase only, so a lowercase letter
                    // the face lacks falls back to the main face. Latin Modern may lack the
                    // variant too, in which case nothing is drawn.
                    match faces.main().glyph_index(ch) {
                        Some(expected) => {
                            let (face, glyph) = faces.glyph(ch, font).expect("the glyph resolves");
                            assert!(
                                std::ptr::eq(face, faces.main()),
                                "{base} in {font:?} took another face"
                            );
                            assert_eq!(glyph, expected, "{base} in {font:?} took another glyph");
                        }
                        None => assert!(
                            faces.glyph(ch, font).is_none(),
                            "{base} in {font:?} drew a glyph no face has"
                        ),
                    }
                }
            }
        }
    }
}

#[test]
fn the_preview_width_follows_the_letter_face_advance() {
    let metrics = letter_face_metrics!();
    for (font, ch) in [
        (Font::Script, 'A'),
        (Font::DoubleStruck, 'A'),
        (Font::DoubleStruck, 'R'),
        (Font::Fraktur, 'g'),
    ] {
        let expected = face_advance(&metrics, ch, font) * style().size;
        let tree = boxes(&letter(ch, font), &metrics);
        assert!(
            (tree.width() - expected).abs() < 1e-9,
            "{ch} width was {}, expected {expected}",
            tree.width()
        );
    }
}

#[test]
fn the_math_type_faces_change_the_drawn_pixels() {
    let mathtype = letter_face_metrics!();
    let latin = FaceMetrics::parse(MATH_FONT, 0).expect("Latin Modern parses");
    let options = RenderOptions::default().with_scale(4.0);
    for (font, letter) in [
        (Font::Script, 'A'),
        (Font::DoubleStruck, 'A'),
        (Font::DoubleStruck, 'R'),
        (Font::Fraktur, 'g'),
    ] {
        // The same positioned glyph box for both renders, so the two pictures line up.
        let tree = LBox::HBox {
            items: vec![LBox::Glyph {
                ch: math_variant(letter, font),
                font,
                x: 10.0,
                y: 0.0,
                size: 18.0,
                yscale: 1.0,
                xscale: 1.0,
                variant: 0,
            }],
            width: 30.0,
            height: 15.0,
            depth: 5.0,
        };
        let after = render(&tree, &style(), mathtype.faces(), &options);
        let before = render(&tree, &style(), latin.faces(), &options);
        let diff = differing_pixels(&after, &before);
        assert!(
            diff > 50,
            "{letter} in {font:?} differs by only {diff} pixels from Latin Modern"
        );
    }
}

#[test]
fn both_backends_follow_the_selected_face() {
    let mathtype = letter_face_metrics!();
    let latin = FaceMetrics::parse(MATH_FONT, 0).expect("Latin Modern parses");
    let tree = boxes(&letter('A', Font::Script), &mathtype);

    let mathtype_emf = render_emf(&tree, &style(), mathtype.faces(), &RenderOptions::default());
    let latin_emf = render_emf(&tree, &style(), latin.faces(), &RenderOptions::default());
    assert_ne!(mathtype_emf, latin_emf, "EMF outlines did not change");

    let mathtype_png =
        render_png(&tree, &style(), mathtype.faces(), &RenderOptions::default()).unwrap();
    let latin_png = render_png(&tree, &style(), latin.faces(), &RenderOptions::default()).unwrap();
    assert_ne!(mathtype_png, latin_png, "PNG pixels did not change");
    assert!(mathtype_png.len() > 100);
    assert!(latin_png.len() > 100);
}

#[test]
fn proper_inclusion_relations_draw_ink_from_euclid_math_two() {
    let metrics = letter_face_metrics!();
    for ch in ['\u{228A}', '\u{228B}', '\u{2ACB}', '\u{2ACC}'] {
        let tree = boxes(&Math::new(Node::symbol(ch, Class::Rel)), &metrics);
        let image = render(&tree, &style(), metrics.faces(), &RenderOptions::default());
        assert!(
            image.rgba.iter().any(|byte| *byte != 0),
            "{ch:?} drew no ink"
        );
    }
}

#[test]
fn latin_modern_alone_keeps_the_variant_glyph_as_fallback() {
    let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("Latin Modern parses");
    let ch = math_variant('A', Font::Script);
    let main = metrics.faces().main();
    let expected = main.glyph_index(ch).expect("Latin Modern has the variant");
    let (face, glyph) = metrics
        .faces()
        .glyph(ch, Font::Script)
        .expect("the fallback resolves");
    assert!(std::ptr::eq(face, main));
    assert_eq!(glyph, expected);

    let tree = boxes(&letter('A', Font::Script), &metrics);
    let options = RenderOptions::default();
    let (width, height) = image_size(&tree, &style(), metrics.faces(), &options);
    let image = render(&tree, &style(), metrics.faces(), &options);
    assert_eq!((image.width, image.height), (width, height));
    assert!(
        image.rgba.iter().any(|byte| *byte != 0),
        "the fallback drew ink"
    );
}

#[test]
fn a_text_face_supplies_the_width_and_pixels() {
    let dir = std::env::temp_dir().join(format!("mt-render-text-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the fixture directory is created");
    std::fs::write(dir.join("times.ttf"), MATH_FONT).expect("the upright face is written");
    std::fs::write(dir.join("timesi.ttf"), MATH_FONT).expect("the italic face is written");
    let faces = Faces::from_dir(&dir).expect("the faces load");
    let metrics = FaceMetrics::from_faces(faces);
    let italic = metrics
        .faces()
        .text_face(Font::Italic)
        .expect("the italic face loads");
    let glyph = italic.glyph_index('x').expect("the face carries x");
    let expected = f64::from(italic.glyph_hor_advance(glyph).expect("x has an advance"))
        / f64::from(italic.units_per_em())
        * style().size;
    let tree = boxes(&letter('x', Font::Italic), &metrics);
    assert!(
        (tree.width() - expected).abs() < 1e-9,
        "x width was {}, expected {expected}",
        tree.width()
    );
    let latin = FaceMetrics::parse(MATH_FONT, 0).expect("the bundled font parses");
    let options = RenderOptions::default().with_scale(4.0);
    let after = render(&tree, &style(), metrics.faces(), &options);
    let before = render(&tree, &style(), latin.faces(), &options);
    assert!(
        (after.width, after.height) != (before.width, before.height)
            || differing_pixels(&after, &before) > 20,
        "the text face did not change the picture"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_svg_preview_carries_outlines_instead_of_text() {
    let metrics = letter_face_metrics!();
    let tree = boxes(&letter('A', Font::Script), &metrics);
    let svg = render_svg(&tree, &style(), metrics.faces(), &RenderOptions::default());

    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains("viewBox=\""));
    assert!(svg.contains("<path d=\"M"), "the glyph is an outline path");
    assert!(!svg.contains("<text"), "no font-dependent text is emitted");
    assert_eq!(svg.matches("<path").count(), 1, "one glyph, one path");
    assert!(svg.trim_end().ends_with("</svg>"));
}

#[test]
fn the_svg_preview_draws_rules_and_placeholders() {
    let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("Latin Modern parses");
    let math = Math::new(Node::Frac(Box::new(Frac::new(
        Node::empty(),
        Node::variable('b'),
    ))));
    let tree = boxes(&math, &metrics);
    let svg = render_svg(&tree, &style(), metrics.faces(), &RenderOptions::default());

    assert!(
        svg.contains("<rect"),
        "rules and placeholders are rectangles"
    );
    assert!(svg.contains("stroke-dasharray"), "the empty slot is dashed");
    assert!(
        svg.contains("stroke=\"#000000\""),
        "the placeholder uses the foreground ink"
    );
    assert!(
        svg.matches("<rect").count() >= 2,
        "the fraction rule and the placeholder"
    );
    assert!(!svg.contains("<text"));
}

/// The baseline and font size of the single glyph `ch` in a laid-out formula.
fn glyph_geometry(tree: &LBox, ch: char) -> (f64, f64) {
    let mut found = None;
    tree.visit(&mut |node| {
        if let LBox::Glyph {
            ch: seen, y, size, ..
        } = node
            && *seen == ch
        {
            found = Some((*y, *size));
        }
    });
    found.unwrap_or_else(|| panic!("no glyph {ch:?} in the box tree"))
}

/// The ink extent of `ch` below and above its baseline, in em units.
fn ink_extent(metrics: &FaceMetrics, ch: char, font: Font) -> (f64, f64) {
    let (face, glyph) = metrics
        .faces()
        .glyph(ch, font)
        .unwrap_or_else(|| panic!("{ch:?} has a glyph"));
    let bounds = face
        .glyph_bounding_box(glyph)
        .unwrap_or_else(|| panic!("{ch:?} has a bounding box"));
    let units = f64::from(face.units_per_em());
    (
        f64::from(bounds.y_min) / units,
        f64::from(bounds.y_max) / units,
    )
}

/// The ink gap in em units between a glyph accent and the base below it.
///
/// Both are measured from their real outlines, the way the rasterizer draws them.
fn accent_ink_gap(metrics: &FaceMetrics, kind: AccentKind, accent: char, base: Node) -> (f64, f64) {
    let math = Math::new(Node::Accent(Box::new(Accent {
        kind,
        base,
        under: false,
    })));
    let tree = boxes(&math, metrics);
    let (accent_y, accent_size) = glyph_geometry(&tree, accent);
    let base_ch = match kind {
        AccentKind::WideTilde => 'x',
        _ => 'y',
    };
    let (base_y, base_size) = glyph_geometry(&tree, math_variant(base_ch, Font::Italic));
    let (accent_lower, _) = ink_extent(metrics, accent, Font::Upright);
    let (_, base_upper) = ink_extent(metrics, math_variant(base_ch, Font::Italic), Font::Italic);
    let accent_ink_bottom = accent_y - accent_lower * accent_size;
    let base_ink_top = base_y - base_upper * base_size;
    ((base_ink_top - accent_ink_bottom) / base_size, accent_size)
}

#[test]
fn glyph_accents_sit_one_gap_above_the_base() {
    let metrics = letter_face_metrics!();
    for (kind, accent) in [(AccentKind::Dot, '\u{02D9}'), (AccentKind::Tilde, '~')] {
        let (gap, _) = accent_ink_gap(&metrics, kind, accent, Node::variable('y'));
        assert!(
            (gap - accent_gap()).abs() < 0.01,
            "{kind:?} left a {gap} em gap, expected {}",
            accent_gap()
        );
    }
}

#[test]
fn stretched_accents_sit_one_gap_above_the_base() {
    let metrics = letter_face_metrics!();
    let base = Node::row("xyz".chars().map(Node::variable));
    let (gap, size) = accent_ink_gap(&metrics, AccentKind::WideTilde, '~', base);
    assert!(
        size > 12.0,
        "the wide tilde was not stretched (size {size})"
    );
    assert!(
        (gap - accent_gap()).abs() < 0.01,
        "the wide tilde left a {gap} em gap, expected {}",
        accent_gap()
    );
}

/// The stroke boxes of a laid-out formula: their points and thickness.
fn strokes(tree: &LBox) -> Vec<(Vec<[f64; 2]>, f64)> {
    let mut out = Vec::new();
    tree.visit(&mut |node| {
        if let LBox::Stroke { points, thickness } = node {
            out.push((points.clone(), *thickness));
        }
    });
    out
}

#[test]
fn the_hat_is_a_stroked_caret_one_gap_above_the_base() {
    let metrics = letter_face_metrics!();
    for kind in [AccentKind::Hat, AccentKind::WideHat] {
        let math = Math::new(Node::Accent(Box::new(Accent {
            kind,
            base: Node::variable('y'),
            under: false,
        })));
        let tree = boxes(&math, &metrics);
        let mut wedges = 0;
        tree.visit(&mut |node| {
            if let LBox::Glyph { ch, .. } = node
                && *ch == '\u{02C6}'
            {
                wedges += 1;
            }
        });
        assert_eq!(wedges, 0, "{kind:?} still draws a face's circumflex");
        let strokes = strokes(&tree);
        assert_eq!(strokes.len(), 1, "{kind:?} is one stroked caret");
        let (points, thickness) = &strokes[0];
        assert_eq!(points.len(), 3, "two arms meeting at the apex");
        // The ink box the layout reserves: the stroke's points grown by half its thickness on
        // every side. A filled cap also lengthens its segment along the arm, reaching half a
        // stroke width times `|u_x| + |u_y| - 1` past the box edge, about 0.008 em here and
        // inside the tolerance below.
        let stroke_bottom = points
            .iter()
            .map(|point| point[1])
            .fold(f64::NEG_INFINITY, f64::max)
            + thickness / 2.0;
        let (base_y, base_size) = glyph_geometry(&tree, math_variant('y', Font::Italic));
        let (_, base_upper) = ink_extent(&metrics, math_variant('y', Font::Italic), Font::Italic);
        let base_ink_top = base_y - base_upper * base_size;
        let gap = (base_ink_top - stroke_bottom) / base_size;
        assert!(
            (gap - accent_gap()).abs() < 0.01,
            "{kind:?} left a {gap} em gap, expected {}",
            accent_gap()
        );
    }
}
