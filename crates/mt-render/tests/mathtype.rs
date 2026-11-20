//! Preview tests for the MathType letter faces: glyph choice, metrics and pixels.

use mt_core::{Class, Font, Frac, Math, Node};
use mt_layout::{Box as LBox, LayoutStyle, layout, math_variant};
use mt_render::metrics::{FaceMetrics, Faces, MATH_FONT};
use mt_render::{Image, RenderOptions, image_size, render, render_emf, render_png, render_svg};

fn style() -> LayoutStyle {
    LayoutStyle::display(18.0)
}

fn metrics() -> FaceMetrics {
    FaceMetrics::bundled().expect("the bundled faces parse")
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
        .expect("the MathType face is bundled");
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
    let metrics = metrics();
    let faces = metrics.faces();
    for (font, letter, name) in [
        (Font::Script, 'A', "A"),
        (Font::DoubleStruck, 'A', "A"),
        (Font::DoubleStruck, 'R', "R"),
        (Font::Fraktur, 'g', "g"),
    ] {
        let ch = math_variant(letter, font);
        let face = faces.letter_face(font).expect("the face is bundled");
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
    let metrics = metrics();
    let faces = metrics.faces();
    for font in [
        Font::Script,
        Font::BoldScript,
        Font::DoubleStruck,
        Font::Fraktur,
        Font::BoldFraktur,
    ] {
        let letter_face = faces.letter_face(font).expect("the face is bundled");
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
                    // variant too, in which case nothing is drawn, as before this change.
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
    let metrics = metrics();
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
    let mathtype = metrics();
    let latin = FaceMetrics::parse(MATH_FONT, 0).expect("the bundled font parses");
    let options = RenderOptions {
        scale: 4.0,
        ..RenderOptions::default()
    };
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
    let mathtype = metrics();
    let latin = FaceMetrics::parse(MATH_FONT, 0).expect("the bundled font parses");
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
fn latin_modern_alone_keeps_the_variant_glyph_as_fallback() {
    let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("the bundled font parses");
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
    let options = RenderOptions {
        scale: 4.0,
        ..RenderOptions::default()
    };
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
    let metrics = metrics();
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
    let metrics = metrics();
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
