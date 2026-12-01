//! The CJK face a preview draws Chinese with.
//!
//! The fixture is a subset of Noto Serif CJK SC that holds only the characters these tests use,
//! with its license in `tests/data/NOTICE`. It stands in for 宋体 under the file name the CJK
//! slot reads, `simsun.ttc`, so the test does not depend on the machine's fonts.

use mt_core::{Char, Class, Font, Math, Node};
use mt_layout::LayoutStyle;
use mt_render::RenderOptions;
use mt_render::metrics::{FaceMetrics, Faces};
use mt_render::render;
use std::path::{Path, PathBuf};

/// The equation `为中的相邻事件`.
fn chinese() -> Math {
    Math::new(Node::Row(
        "为中的相邻事件"
            .chars()
            .map(|ch| {
                Node::Char(Char {
                    style_ref: None,
                    ch,
                    class: Class::Ord,
                    font: Font::Upright,
                })
            })
            .collect(),
    ))
}

fn style() -> LayoutStyle {
    LayoutStyle::display(18.0)
}

/// A face set whose CJK slot holds the committed subset, and its directory to clean up. The
/// directory carries the test's name so tests running in parallel do not share one.
fn faces_with_cjk(name: &str) -> (Faces, PathBuf) {
    let dir = std::env::temp_dir().join(format!("mt-render-cjk-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the fixture directory is created");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/cjk-subset.otf"),
        dir.join("simsun.ttc"),
    )
    .expect("the CJK subset is written");
    let faces = Faces::from_dir(&dir).expect("the faces load");
    (faces, dir)
}

#[test]
fn the_cjk_face_supplies_the_glyph_and_the_picture() {
    let (faces, dir) = faces_with_cjk("glyph");
    let metrics = FaceMetrics::from_faces(faces);

    let cjk = metrics.faces().cjk_face().expect("the CJK face loads");
    let (face, _) = metrics
        .faces()
        .glyph('为', Font::Upright)
        .expect("the CJK face carries 为");
    assert!(
        std::ptr::eq(face, cjk),
        "为 is drawn from the CJK face, not another face"
    );

    let tree = mt_layout::layout(&chinese(), &metrics, &style());
    let options = RenderOptions {
        scale: 4.0,
        ..RenderOptions::default()
    };
    let image = render(&tree, &style(), metrics.faces(), &options);
    let ink = image
        .rgba
        .chunks_exact(4)
        .filter(|pixel| pixel[3] != 0)
        .count();
    assert!(ink > 0, "the Chinese characters drew no ink");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn without_a_cjk_face_the_chinese_leaves_no_ink() {
    let metrics = FaceMetrics::from_faces(Faces::latin_modern().expect("Latin Modern parses"));
    let tree = mt_layout::layout(&chinese(), &metrics, &style());
    let options = RenderOptions {
        scale: 4.0,
        ..RenderOptions::default()
    };
    let image = render(&tree, &style(), metrics.faces(), &options);
    assert!(
        image.rgba.iter().all(|byte| *byte == 0),
        "no configured face carries the Chinese characters"
    );
}

#[test]
fn the_font_report_lists_the_cjk_slot() {
    let (faces, dir) = faces_with_cjk("report");
    let report = faces.report();
    let entry = report
        .entries()
        .iter()
        .find(|entry| entry.slot() == "SimSun")
        .expect("the report has a CJK slot");
    assert!(
        entry.source().is_some(),
        "the configured subset fills the CJK slot"
    );
    let _ = std::fs::remove_dir_all(dir);
}
