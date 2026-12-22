//! Fixture documents and pipeline coverage for #13.
//!
//! The fixture is a real container: a zip holding `word/document.xml` with 22 paragraphs of Office
//! Math plus two paragraphs of broken OLE objects (a real `w:object` run whose data part is
//! garbage), and the relationship part the objects' `r:id`s hang from.

use std::io::{Read, Write};

use crate::{
    Entry, Failure, FormatScope, Mode, Options, PlanStats, Progress, Report, TargetFormat,
    format_equations, format_equations_with_scope, format_target_indices_in_range, format_targets,
    plan, run,
};
use mt_core::{AccentKind, Node};
use mt_docx::{Block, Document, Item};

/// The LaTeX sources of the fixture's Office Math formulas; 22 of them.
fn formulas() -> Vec<&'static str> {
    (1..=22)
        .map(|index| match index % 4 {
            0 => "e^{i\\pi}+1",
            1 => "x^2",
            2 => "\\frac{a}{b}",
            _ => "\\sqrt{2}",
        })
        .collect()
}

/// Builds a .docx container: `count` Office Math paragraphs plus two broken OLE object paragraphs.
fn fixture(count: usize) -> Vec<u8> {
    let mut xml = documents_open();
    for source in formulas().into_iter().take(count) {
        let math = mt_tex::parse(source).unwrap();
        let markup = mt_omml::write(&math).value;
        xml.push_str("<w:p>");
        xml.push_str(&markup);
        xml.push_str("</w:p>");
    }
    for id in ["rIdBad1", "rIdBad2"] {
        xml.push_str(&format!(
            "<w:p><w:r><w:object><o:OLEObject Type=\"Embed\" ProgID=\"Equation.3\" \
             ShapeID=\"_s{id}\" DrawAspect=\"Content\" ObjectID=\"_o{id}\" r:id=\"{id}\"/></w:object></w:r></w:p>"
        ));
    }
    xml.push_str("</w:body></w:document>");

    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rIdBad1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject\" Target=\"embeddings/bad1.bin\"/>\
        <Relationship Id=\"rIdBad2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject\" Target=\"embeddings/bad2.bin\"/>\
        </Relationships>";
    pack(
        &xml,
        rels,
        &[
            ("word/embeddings/bad1.bin", b"this is not a compound file"),
            ("word/embeddings/bad2.bin", &[0xde, 0xad, 0xbe, 0xef]),
        ],
    )
}

/// One inline formula inside a text paragraph and one display formula in a paragraph of its own.
fn display_fixture() -> Vec<u8> {
    display_fixture_with("")
}

/// The display fixture with the given paragraph properties before its display formula.
fn display_fixture_with(properties: &str) -> Vec<u8> {
    let mut xml = documents_open();
    let inline = mt_omml::write(&mt_tex::parse("x^2").unwrap()).value;
    xml.push_str("<w:p><w:r><w:t>before </w:t></w:r>");
    xml.push_str(&inline);
    xml.push_str("<w:r><w:t> after</w:t></w:r></w:p>");
    let display =
        mt_omml::write_paragraph(&mt_tex::parse("\\frac{a}{b}").unwrap(), Some("center")).value;
    xml.push_str("<w:p>");
    xml.push_str(properties);
    xml.push_str(&display);
    xml.push_str("</w:p></w:body></w:document>");
    pack(&xml, empty_rels(), &[])
}

/// One inline formula between two text runs, the shape a document body paragraph takes.
fn inline_formula_fixture(source: &str) -> Vec<u8> {
    let mut xml = documents_open();
    let inline = mt_omml::write(&mt_tex::parse(source).unwrap()).value;
    xml.push_str("<w:p><w:r><w:t>前文</w:t></w:r>");
    xml.push_str(&inline);
    xml.push_str("<w:r><w:t>后文</w:t></w:r></w:p></w:body></w:document>");
    pack(&xml, empty_rels(), &[])
}

/// Two display formulas, each in a paragraph of its own.
fn two_display_fixture() -> Vec<u8> {
    let mut xml = documents_open();
    for source in ["x^2", "\\frac{a}{b}"] {
        let display =
            mt_omml::write_paragraph(&mt_tex::parse(source).unwrap(), Some("center")).value;
        xml.push_str("<w:p>");
        xml.push_str(&display);
        xml.push_str("</w:p>");
    }
    xml.push_str("</w:body></w:document>");
    pack(&xml, empty_rels(), &[])
}

/// One display formula alone in its paragraph, as an Office Math run.
fn one_display_fixture(source: &str) -> Vec<u8> {
    let mut xml = documents_open();
    xml.push_str("<w:p>");
    xml.push_str(&mt_omml::write_paragraph(&mt_tex::parse(source).unwrap(), Some("center")).value);
    xml.push_str("</w:p></w:body></w:document>");
    pack(&xml, empty_rels(), &[])
}

/// A container holding one real equation object, with MathType's ProgID and no preview.
fn object_fixture() -> Vec<u8> {
    object_between("", "")
}

/// The same object, alone in its paragraph or between text runs.
fn object_between(before: &str, after: &str) -> Vec<u8> {
    let math = mt_tex::parse("\\sqrt{2}").unwrap();
    let ole = mt_mtef::create_ole(&mt_mtef::write(&math).value).unwrap();
    let mut xml = documents_open();
    xml.push_str("<w:p>");
    if !before.is_empty() {
        xml.push_str(&format!("<w:r><w:t>{before}</w:t></w:r>"));
    }
    xml.push_str(
        "<w:r><w:object><o:OLEObject Type=\"Embed\" ProgID=\"MathTypeRs.Equation.1\" \
         ShapeID=\"_s1\" DrawAspect=\"Content\" ObjectID=\"_o1\" r:id=\"rIdObj1\"/></w:object></w:r>",
    );
    if !after.is_empty() {
        xml.push_str(&format!("<w:r><w:t>{after}</w:t></w:r>"));
    }
    xml.push_str("</w:p></w:body></w:document>");
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rIdObj1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject\" Target=\"embeddings/oleObject1.bin\"/>\
        </Relationships>";
    pack(&xml, rels, &[("word/embeddings/oleObject1.bin", &ole)])
}

/// The document root and namespaces the fixtures below start from.
fn documents_open() -> String {
    String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
         xmlns:o=\"urn:schemas-microsoft-com:office:office\"><w:body>",
    )
}

/// A relationship part with no relationships.
fn empty_rels() -> &'static str {
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
     <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"/>"
}

/// Writes a container from the main document, its relationships, and any extra parts.
fn pack(document_xml: &str, rels: &str, parts: &[(&str, &[u8])]) -> Vec<u8> {
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    writer.start_file("word/document.xml", options).unwrap();
    writer.write_all(document_xml.as_bytes()).unwrap();
    writer
        .start_file("word/_rels/document.xml.rels", options)
        .unwrap();
    writer.write_all(rels.as_bytes()).unwrap();
    for (name, bytes) in parts {
        writer.start_file(*name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// Baseline options: whole document, LaTeX text.
fn options(format: TargetFormat, mode: Mode, export_dir: &std::path::Path) -> Options {
    Options {
        format,
        mode,
        dpi: 300.0,
        size: 12.0,
        export_dir: export_dir.to_owned(),
        scope: None,
    }
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mt-batch-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn keep_going(_progress: &Progress) -> bool {
    true
}

#[test]
fn dry_run_statistics_count_every_formula() {
    let bytes = fixture(22);
    let doc = Document::open(&bytes).unwrap();
    let plan = plan(
        &doc,
        &options(
            TargetFormat::Latex,
            Mode::Report,
            std::path::Path::new("/tmp"),
        ),
    );
    assert_eq!(
        plan.stats,
        PlanStats {
            total: 24,
            omath: 22,
            ole: 2,
            unreadable: 2,
            planned: 24
        }
    );
    // The positions run in document order and name the carrier.
    assert_eq!(plan.items[0].location, "block 0, item 0 (Office Math)");
    assert!(
        plan.items[22].location.contains("Equation.3"),
        "{}",
        plan.items[22].location
    );
}

#[test]
fn report_mode_leaves_the_document_bytes_alone_and_lists_every_formula() {
    let bytes = fixture(22);
    let dir = temp_dir("report");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Latex, Mode::Report, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert!(
        outcome.docx.is_none(),
        "report mode never rewrites the container"
    );
    assert_eq!(outcome.report.total, 24);
    assert_eq!(outcome.report.succeeded, 22);
    assert_eq!(outcome.report.failures.len(), 2);
    // The 清单 holds one entry per readable formula, in order, matching the sources.
    let sources = formulas();
    for (position, entry) in outcome.report.entries.iter().take(22).enumerate() {
        let math = mt_tex::parse(sources[position]).unwrap();
        assert_eq!(entry.output, mt_tex::to_latex(&math).value);
    }
    // The two broken objects failed, with their 序号 and a reason each.
    for (offset, failure) in outcome.report.failures.iter().enumerate() {
        assert_eq!(failure.index, 23 + offset);
        assert!(failure.error.contains("无法读取"), "{}", failure.error);
    }
    drop(dir);
}

#[test]
fn replace_mode_converts_every_readable_formula_to_latex_text() {
    let bytes = fixture(22);
    let dir = temp_dir("replace-latex");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Latex, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    let rewritten = outcome.docx.expect("replace mode returns the container");
    assert_eq!(outcome.report.succeeded, 22);
    assert_eq!(outcome.report.failures.len(), 2);
    let doc = Document::open(&rewritten).unwrap();
    // 22 text replacements plus the two untouched broken objects.
    let equations = doc.equations();
    assert_eq!(
        equations.len(),
        2,
        "every readable formula stopped being an equation"
    );
    assert!(matches!(
        equations[0].kind,
        mt_docx::EquationKind::Ole { .. }
    ));
    // The paragraph texts now hold the LaTeX of their formulas.
    for (position, source) in formulas().into_iter().enumerate() {
        let math = mt_tex::parse(source).unwrap();
        let expected = mt_tex::to_latex(&math).value;
        let paragraph = &doc.blocks()[position];
        let mt_docx::Block::Paragraph(paragraph) = paragraph else {
            panic!("not a paragraph")
        };
        assert_eq!(paragraph.text(), expected, "paragraph {position}");
    }
    drop(dir);
}

#[test]
fn replace_mode_turns_latex_into_equivalent_office_math() {
    // A pure Office Math document: after replacement the count is unchanged and every tree is
    // equivalent to the one it replaced.
    let bytes = fixture(22);
    let dir = temp_dir("replace-omath");
    let outcome = run(
        &bytes,
        &options(TargetFormat::OMath, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 22);
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    let equations = doc.equations();
    assert_eq!(
        equations.len(),
        24,
        "22 replacements plus the two broken objects"
    );
    for (position, equation) in equations.iter().take(22).enumerate() {
        let expected = mt_tex::to_latex(&mt_tex::parse(formulas()[position]).unwrap()).value;
        let actual = mt_tex::to_latex(equation.math.as_ref().unwrap()).value;
        assert_eq!(actual, expected, "equation {position} changed meaning");
    }
    drop(dir);
}

#[test]
fn export_mode_writes_one_png_per_readable_formula() {
    let bytes = fixture(22);
    let dir = temp_dir("export-png");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Png, Mode::Export, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 22);
    let images: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .map(|e| e.path().extension().is_some_and(|e| e == "png"))
                .unwrap_or(false)
        })
        .collect();
    assert_eq!(images.len(), 22);
    for entry in &images {
        let bytes = std::fs::read(entry.as_ref().unwrap().path()).unwrap();
        // PNG magic.
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }
    drop(dir);
}

#[test]
fn replace_mode_to_png_embeds_pictures() {
    let bytes = fixture(22);
    let dir = temp_dir("replace-png");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Png, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 22);
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    let images = doc
        .blocks()
        .iter()
        .filter_map(|block| match block {
            mt_docx::Block::Paragraph(paragraph) => Some(paragraph),
            _ => None,
        })
        .flat_map(|paragraph| paragraph.items.iter())
        .filter(|item| matches!(item, mt_docx::Item::Image { .. }))
        .count();
    assert_eq!(images, 22, "every readable formula became a picture");
    drop(dir);
}

/// The half-points the first picture is lowered by, if the document carries one.
fn picture_lowering(xml: &str) -> Option<i32> {
    let rest = xml.split_once("<w:position w:val=\"")?.1;
    rest.split_once('"')?.0.parse().ok()
}

/// The extent the first inline picture carries, in English Metric Units.
fn picture_extent(xml: &str) -> Option<(u32, u32)> {
    let rest = xml.split_once("<wp:extent cx=\"")?.1;
    let (width, rest) = rest.split_once("\" cy=\"")?;
    let (height, _) = rest.split_once('"')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

/// The half-points the pipeline lowers a picture of `source` by, from the same layout and faces.
fn expected_picture_lowering(source: &str, options: &Options) -> i32 {
    let math = mt_tex::parse(source).unwrap();
    let metrics = mt_render::metrics::FaceMetrics::load();
    let preferences = mt_mtef::default_preferences_at(options.size);
    let style = mt_style_preset::layout_style_from_sizes(&preferences);
    let tree = mt_layout::layout(&math, &metrics, &style);
    let render = mt_render::RenderOptions::default().with_scale(options.dpi / 72.0);
    let picture = mt_render::image_metrics(&tree, &style, metrics.faces(), &render);
    let baseline_emu = (picture.baseline * crate::EMU_PER_POINT).round() as u32;
    ((baseline_emu + 6350 / 2) / 6350) as i32
}

/// The half-points the pipeline lowers an object replacing `source` by: the depth of the frame
/// MathType gives the equation, in half-points of 6350 EMU rounded to the nearest one.
fn expected_lowering(source: &str, options: &Options) -> i32 {
    let math = mt_tex::parse(source).unwrap();
    let frame = crate::compat::object_box(&math, options.size);
    let baseline_emu = (f64::from(frame.depth) / 32.0 * crate::EMU_PER_POINT).round() as u32;
    ((baseline_emu + 6350 / 2) / 6350) as i32
}
/// The pixel size of the first PNG embedded in `docx`.
fn first_picture_size(docx: &[u8]) -> (u32, u32) {
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(docx)).expect("the document is a zip");
    let name = (0..archive.len())
        .map(|index| {
            archive
                .by_index(index)
                .unwrap()
                .name()
                .expect("the entry has a name")
                .into_owned()
        })
        .find(|name| name.starts_with("word/media/") && name.ends_with(".png"))
        .expect("a picture is embedded");
    let mut picture = archive.by_name(&name).expect("the picture opens");
    let mut header = [0_u8; 24];
    picture
        .read_exact(&mut header)
        .expect("the picture header is complete");
    assert_eq!(&header[..8], b"\x89PNG\r\n\x1a\n", "not a PNG");
    (
        u32::from_be_bytes(header[16..20].try_into().unwrap()),
        u32::from_be_bytes(header[20..24].try_into().unwrap()),
    )
}

/// The first four typesizes the first embedded object's stream declares: full, sub, subsub and
/// symbol.
fn first_ole_sizes(docx: &[u8]) -> Vec<String> {
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(docx)).expect("the document is a zip");
    let name = (0..archive.len())
        .map(|index| {
            archive
                .by_index(index)
                .unwrap()
                .name()
                .expect("the entry has a name")
                .into_owned()
        })
        .find(|name| name.starts_with("word/embeddings/") && name.ends_with(".bin"))
        .expect("an object part is embedded");
    let mut object = Vec::new();
    archive
        .by_name(&name)
        .expect("the object opens")
        .read_to_end(&mut object)
        .expect("the object reads");
    let stream = mt_mtef::read_from_ole(&object)
        .expect("the compound file reads")
        .expect("an equation stream");
    let parsed = mt_mtef::read(&stream).expect("the stream reads");
    parsed
        .header
        .preferences
        .sizes
        .iter()
        .take(4)
        .map(|dimension| dimension.value.clone())
        .collect()
}

/// An inline picture is lowered far enough that the equation's own baseline meets the text
/// baseline: the offset is the layout depth plus the bottom padding, and differs per formula.
/// The expected half-points come from the same layout and faces in this process, so the test
/// keeps each formula's own value without pinning one host's fonts.
#[test]
fn inline_pictures_are_lowered_by_the_formula_baseline() {
    for source in ["T", "g", "x_0"] {
        let bytes = inline_formula_fixture(source);
        let dir = temp_dir("baseline");
        let options = options(TargetFormat::Png, Mode::Replace, &dir);
        let outcome = run(&bytes, &options, &mut keep_going).unwrap();
        let docx = outcome.docx.unwrap();
        let doc = Document::open(&docx).unwrap();
        let xml = doc.document_xml().to_owned();
        assert!(
            doc.equations().is_empty(),
            "{source} is still a formula: {xml}"
        );
        let lowering =
            picture_lowering(&xml).unwrap_or_else(|| panic!("{source} is not lowered: {xml}"));
        assert_eq!(
            lowering,
            -expected_picture_lowering(source, &options),
            "{source} is lowered by the wrong amount"
        );
        let (width, height) = first_picture_size(&docx);
        let expected = crate::pixels_to_emu(width, height, options.dpi);
        assert_eq!(
            picture_extent(&xml),
            Some(expected),
            "{source} extent does not match its {width}x{height} picture"
        );
        drop(dir);
    }
}

/// A display formula fills its own paragraph, so its picture is placed by its box and carries no
/// lowering; only an inline picture meets the surrounding text's baseline.
#[test]
fn display_pictures_are_not_lowered() {
    let bytes = two_display_fixture();
    let dir = temp_dir("display-baseline");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Png, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    assert!(doc.equations().is_empty(), "both formulas became pictures");
    let xml = doc.document_xml().to_owned();
    assert!(!xml.contains("w:position"), "{xml}");
    assert_eq!(xml.matches("<wp:inline").count(), 2, "{xml}");
    drop(dir);
}

/// A MathType object alone in its paragraph is a display equation whatever its carrier says, so
/// its picture keeps the layout's box; the same object between text runs meets their baseline.
#[test]
fn an_objects_paragraph_decides_whether_its_picture_is_lowered() {
    for (before, after, inline) in [("", "", false), ("前文 ", " 后文", true)] {
        let bytes = object_between(before, after);
        let dir = temp_dir("object-baseline");
        let outcome = run(
            &bytes,
            &options(TargetFormat::Png, Mode::Replace, &dir),
            &mut keep_going,
        )
        .unwrap();
        let doc = Document::open(&outcome.docx.unwrap()).unwrap();
        let xml = doc.document_xml().to_owned();
        assert!(
            doc.equations().is_empty(),
            "the object is still there: {xml}"
        );
        if inline {
            let lowering = picture_lowering(&xml)
                .unwrap_or_else(|| panic!("the inline picture is not lowered: {xml}"));
            assert!(
                lowering < 0,
                "the inline picture is lowered by {lowering} half-points"
            );
        } else {
            assert!(
                !xml.contains("w:position"),
                "the display picture is lowered: {xml}"
            );
        }
        drop(dir);
    }
}

/// An object replacing an inline formula is lowered by the depth of the frame MathType gives
/// the equation, the same offset an inline picture gets from its layout: without it the object
/// sits on the text baseline and the formula rises above the surrounding text.
#[test]
fn inline_objects_are_lowered_by_the_formula_baseline() {
    let mut seen: Vec<i32> = Vec::new();
    for source in ["T", "g", "x_0"] {
        let bytes = inline_formula_fixture(source);
        let dir = temp_dir("object-lowering");
        let options = options(TargetFormat::Ole, Mode::Replace, &dir);
        let outcome = run(&bytes, &options, &mut keep_going).unwrap();
        let doc = Document::open(&outcome.docx.unwrap()).unwrap();
        let xml = doc.document_xml().to_owned();
        assert_eq!(
            doc.equations().len(),
            1,
            "{source} did not become an object: {xml}"
        );
        let lowering =
            picture_lowering(&xml).unwrap_or_else(|| panic!("{source} is not lowered: {xml}"));
        assert_eq!(
            lowering,
            -expected_lowering(source, &options),
            "{source} is lowered by the wrong amount"
        );
        seen.push(lowering);
        drop(dir);
    }
    // Each formula's depth is its own, so one constant cannot serve all three.
    assert!(
        seen.iter().collect::<std::collections::HashSet<_>>().len() == seen.len(),
        "the formulas share a lowering: {seen:?}"
    );
}

/// An object's stream declares the sizes the run laid its preview out with, so MathType and the
/// cached picture agree at any size, and the picture scales with the table.
#[test]
fn an_objects_stream_declares_the_run_size() {
    let mut widths = Vec::new();
    for (size, expected) in [
        (12.0, ["12", "7", "5", "18"]),
        (18.0, ["18", "10.5", "7.5", "27"]),
    ] {
        let bytes = inline_formula_fixture("x_0");
        let dir = temp_dir("object-sizes");
        let options = Options {
            size,
            ..options(TargetFormat::Ole, Mode::Replace, &dir)
        };
        let outcome = run(&bytes, &options, &mut keep_going).unwrap();
        let docx = outcome.docx.unwrap();
        assert_eq!(
            first_ole_sizes(&docx),
            expected,
            "size {size}: the object's typesize table"
        );
        // The picture is the frame MathType gives the equation at that size, up to the rounding
        // of the frame to whole points and of the picture to whole pixels.
        let width = first_picture_size(&docx).0;
        let frame = crate::compat::object_box(&mt_tex::parse("x_0").unwrap(), size);
        let pixels = (f64::from(frame.width) / 32.0 * options.dpi / 72.0).ceil() as i32;
        assert!(
            ((width as i32) - pixels).abs() <= 1,
            "size {size}: {width} px wide, the frame is {pixels} px"
        );
        widths.push(width);
        drop(dir);
    }
    assert!(
        widths[1] > widths[0],
        "the preview does not grow with the size: {widths:?}"
    );
}

/// An object alone in its paragraph is a display equation whether an Office Math run or a MathType
/// object carries it, but MathType lowers every object it updates by the frame's depth, display
/// equations included. The run is lowered the same way up front, so an update keeps the position.
#[test]
fn display_objects_are_lowered_by_the_frame_depth() {
    let bytes = two_display_fixture();
    let dir = temp_dir("object-display");
    let options = options(TargetFormat::Ole, Mode::Replace, &dir);
    let outcome = run(&bytes, &options, &mut keep_going).unwrap();
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    let xml = doc.document_xml().to_owned();
    assert_eq!(
        doc.equations().len(),
        2,
        "both formulas became objects: {xml}"
    );
    for (equation, source) in doc.equations().iter().zip(["x^2", "\\frac{a}{b}"]) {
        let mt_docx::Block::Paragraph(paragraph) = &doc.blocks()[equation.block] else {
            panic!("the display paragraph vanished");
        };
        assert!(
            matches!(paragraph.items[equation.item], mt_docx::Item::Object { .. }),
            "{source} is not an object"
        );
        // The lowering is a run property written ahead of the object, so the whole paragraph is
        // the markup to read.
        let markup = &doc.document_xml()[paragraph.range.clone()];
        let lowering = match markup.split_once("<w:position w:val=\"") {
            Some((_, rest)) => rest.split_once('"').unwrap().0,
            None => "0",
        };
        assert_eq!(
            lowering.parse::<i32>().ok(),
            Some(-expected_lowering(source, &options)),
            "{source}: the display object is not lowered by the frame's depth: {markup}"
        );
    }
    drop(dir);
}

/// An existing object keeps its own preview, and the metafile previews MathType writes carry the
/// baseline in a comment Word already honours. Rewriting such an object must not lower it again.
#[test]
fn rewriting_an_existing_object_leaves_its_placement_alone() {
    let bytes = object_with_preview_between("前文 ", " 后文");
    let dir = temp_dir("object-existing-lowering");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    let xml = doc.document_xml().to_owned();
    assert_eq!(doc.equations().len(), 1, "the object vanished: {xml}");
    assert!(
        !xml.contains("w:position"),
        "the rewritten object is lowered: {xml}"
    );
    drop(dir);
}

/// Converting a document this pipeline already converted keeps each object's lowering: the first
/// pass wrote it on the run, and the second pass rewrites that same run.
#[test]
fn a_second_replace_keeps_the_lowering_of_the_first() {
    let bytes = inline_formula_fixture("T");
    let dir = temp_dir("object-lowering-twice");
    let options = options(TargetFormat::Ole, Mode::Replace, &dir);
    let expected = -expected_lowering("T", &options);
    let first = run(&bytes, &options, &mut keep_going)
        .unwrap()
        .docx
        .unwrap();
    let first_xml = Document::open(&first).unwrap().document_xml().to_owned();
    assert_eq!(
        picture_lowering(&first_xml),
        Some(expected),
        "the first pass did not lower the object: {first_xml}"
    );
    let second = run(&first, &options, &mut keep_going)
        .unwrap()
        .docx
        .unwrap();
    let second_xml = Document::open(&second).unwrap().document_xml().to_owned();
    assert_eq!(
        picture_lowering(&second_xml),
        Some(expected),
        "the second pass lost the lowering: {second_xml}"
    );
    drop(dir);
}

#[test]
fn a_failure_is_recorded_and_the_run_continues() {
    // Covered by every fixture test (two broken objects among the readable ones); this one pins
    // the exact bookkeeping: the failures carry their 序号 and the run is not aborted.
    let bytes = fixture(22);
    let dir = temp_dir("failures");
    let outcome = run(
        &bytes,
        &options(TargetFormat::MathMl, Mode::Report, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert!(!outcome.report.aborted);
    assert_eq!(
        outcome
            .report
            .failures
            .iter()
            .map(|f| f.index)
            .collect::<Vec<_>>(),
        vec![23, 24]
    );
    let text = outcome.report.to_text();
    assert!(text.contains("#23"), "{text}");
    assert!(text.contains("无法读取"), "{text}");
    let json = outcome.report.to_json();
    assert!(json.contains("\"succeeded\":22"), "{json}");
    assert!(json.contains("\"failures\":[{\"index\":23"), "{json}");
    drop(dir);
}

#[test]
fn returning_false_from_the_callback_stops_the_run_and_keeps_the_rest() {
    let bytes = fixture(22);
    let dir = temp_dir("abort");
    let mut seen = 0;
    let outcome = run(
        &bytes,
        &options(TargetFormat::Latex, Mode::Replace, &dir),
        &mut |_progress| {
            seen += 1;
            seen < 8 // seven calls go through; the eighth stops the run
        },
    )
    .unwrap();
    assert!(outcome.report.aborted);
    // The reverse-order run handles the two broken objects first, so the seven calls that go
    // through are the two failures plus five replacements — and those five are kept.
    assert_eq!(outcome.report.succeeded, 5);
    assert_eq!(outcome.report.entries.len(), 5);
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    // The five replacements (in reverse order: the last five readable formulas) are kept.
    let texts = doc
        .blocks()
        .iter()
        .filter_map(|block| match block {
            mt_docx::Block::Paragraph(paragraph) => Some(paragraph),
            _ => None,
        })
        .filter(|paragraph| !paragraph.text().is_empty())
        .count();
    assert_eq!(texts, 5);
    drop(dir);
}

#[test]
fn scope_limits_the_run_to_formulas_inside_it() {
    let bytes = fixture(4);
    let doc = Document::open(&bytes).unwrap();
    // The byte range of the second paragraph's formula.
    let range = {
        let mt_docx::Block::Paragraph(paragraph) = &doc.blocks()[1] else {
            panic!()
        };
        paragraph.items[0].edit_range()
    };
    let dir = temp_dir("scope");
    let options = Options {
        scope: Some((range.start, range.end)),
        ..options(TargetFormat::Latex, Mode::Report, &dir)
    };
    let outcome = run(&bytes, &options, &mut keep_going).unwrap();
    assert_eq!(outcome.report.total, 1);
    assert_eq!(outcome.report.succeeded, 1);
    drop(dir);
}

#[test]
fn replace_mode_turns_every_formula_into_an_embedded_object() {
    let bytes = fixture(22);
    let dir = temp_dir("replace-ole");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert!(!outcome.report.aborted);
    assert_eq!(outcome.report.succeeded, 22);
    assert_eq!(outcome.report.failures.len(), 2);
    let rewritten = outcome.docx.expect("replace mode returns the container");
    let doc = Document::open(&rewritten).unwrap();
    let equations = doc.equations();
    assert_eq!(
        equations.len(),
        24,
        "22 new objects plus the two broken ones"
    );
    for (position, equation) in equations.iter().take(22).enumerate() {
        let mt_docx::EquationKind::Ole { prog_id, .. } = &equation.kind else {
            panic!("equation {position} is not an object");
        };
        assert_eq!(prog_id.as_deref(), Some("Equation.DSMT4"));
        let expected = mt_tex::to_latex(&mt_tex::parse(formulas()[position]).unwrap()).value;
        let actual = mt_tex::to_latex(equation.math.as_ref().unwrap()).value;
        assert_eq!(actual, expected, "equation {position} changed meaning");
    }
    // Every new object part holds an Equation Native stream the reader turns back into a tree.
    let mut objects = 0;
    for (name, part) in embedding_parts(&rewritten) {
        let Ok(Some(stream)) = mt_mtef::read_from_ole(&part) else {
            assert!(
                name.ends_with("bad1.bin") || name.ends_with("bad2.bin"),
                "{name}"
            );
            continue;
        };
        let math = mt_mtef::read(&stream).unwrap().math;
        let _ = mt_tex::to_latex(&math).value;
        objects += 1;
    }
    assert_eq!(objects, 22);
    drop(dir);
}

fn contains_bytes(bytes: &[u8], record: &[u8]) -> bool {
    bytes.windows(record.len()).any(|window| window == record)
}

fn collect_text(node: &Node, out: &mut String) {
    match node {
        Node::Char(ch) => out.push(ch.ch),
        Node::Text(text) => out.push_str(&text.text),
        Node::Error(text) => out.push_str(text),
        _ => {
            for index in 0..node.slot_count() {
                if let Some(slot) = node.slot(index) {
                    collect_text(slot, out);
                }
            }
        }
    }
}

#[test]
fn named_operators_avoid_empty_limits_templates_in_every_form() {
    let names = [
        "lim", "max", "min", "sup", "inf", "det", "gcd", "limsup", "liminf",
    ];
    for name in names {
        let cases = [
            (format!("\\{name}(0, 1)"), None),
            (format!("\\{name}_{{k=1}}"), Some(0x10)),
            (format!("\\{name}^{{25}}"), Some(0x20)),
            (format!("\\{name}_{{k=1}}^{{25}}"), Some(0x30)),
            (format!("\\{name}\\left(0, 1\\right)"), None),
            (format!("C_{{p,\\{name}}}"), None),
        ];
        for (source, variation) in cases {
            let tree = mt_tex::parse(&source).unwrap_or_else(|error| panic!("{source}: {error}"));
            let omml = mt_omml::write(&tree).value;
            let read = mt_omml::parse(&omml).unwrap_or_else(|error| panic!("{source}: {error}"));
            let stream = mt_mtef::write(&read).value;
            assert!(
                !contains_bytes(&stream, &[0x03, 0x00, 0x17, 0x00, 0x00]),
                "{source} wrote an empty limits template: {stream:02x?}"
            );
            if let Some(variation) = variation {
                let record = [0x03, 0x00, 0x17, variation, 0x00];
                assert!(
                    contains_bytes(&stream, &record),
                    "{source} did not write limits variation {variation:#x}: {stream:02x?}"
                );
            }
        }
    }
}

#[test]
fn batch_convert_turns_named_operators_without_limits_into_openable_objects() {
    let names = [
        "lim", "max", "min", "sup", "inf", "det", "gcd", "limsup", "liminf",
    ];
    let mut sources: Vec<(String, &str)> = Vec::new();
    for name in names {
        for source in [
            format!("\\{name}(0, 1)"),
            format!("\\{name}_{{k=1}}"),
            format!("\\{name}^{{25}}"),
            format!("\\{name}_{{k=1}}^{{25}}"),
            format!("\\{name}\\left(0, 1\\right)"),
            format!("C_{{p,\\{name}}}"),
        ] {
            sources.push((source, name));
        }
    }
    let mut xml = documents_open();
    for (source, _) in &sources {
        xml.push_str("<w:p>");
        xml.push_str(&mt_omml::write(&mt_tex::parse(source).unwrap()).value);
        xml.push_str("</w:p>");
    }
    xml.push_str("</w:body></w:document>");
    let bytes = pack(&xml, empty_rels(), &[]);
    let dir = temp_dir("named-operator-limits");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.total, sources.len());
    assert_eq!(outcome.report.succeeded, sources.len());
    assert!(outcome.report.failures.is_empty());
    let rewritten = outcome.docx.expect("replace mode returns the container");
    let doc = Document::open(&rewritten).unwrap();
    let equations = doc.equations();
    assert_eq!(equations.len(), sources.len());
    for (equation, (source, name)) in equations.iter().zip(sources.iter()) {
        let math = equation.math.as_ref().expect("the object reads back");
        let mut text = String::new();
        collect_text(&math.body, &mut text);
        assert!(text.contains(name), "{source} read back as {text}");
    }
    let parts = embedding_parts(&rewritten);
    assert_eq!(parts.len(), sources.len());
    for (part_name, part) in parts {
        let stream = mt_mtef::read_from_ole(&part)
            .expect("the compound file reads")
            .expect("an equation stream");
        assert!(
            !contains_bytes(&stream, &[0x03, 0x00, 0x17, 0x00, 0x00]),
            "{part_name} holds an empty limits template: {stream:02x?}"
        );
    }
    drop(dir);
}

#[test]
fn an_overline_character_becomes_a_single_rule_object() {
    // Pandoc writes `\bar` as an `m:acc` over U+203E; the object it becomes must draw one line,
    // which is MTEF's plain bar template, not the doubled one.
    let mut xml = documents_open();
    xml.push_str("<w:p><m:oMath>");
    xml.push_str(
        "<m:acc><m:accPr><m:chr m:val=\"\u{203E}\"/></m:accPr>\
         <m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc>",
    );
    xml.push_str("</m:oMath></w:p></w:body></w:document>");
    let bytes = pack(&xml, empty_rels(), &[]);
    let dir = temp_dir("replace-ole-overline");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 1);
    let rewritten = outcome.docx.expect("replace mode returns the container");
    let doc = Document::open(&rewritten).unwrap();
    let equation = doc.equations().into_iter().next().expect("one formula");
    let math = equation.math.as_ref().expect("the object holds a tree");
    let Node::Row(body) = &math.body else {
        panic!("expected a row, got {:?}", math.body);
    };
    let [Node::Accent(accent)] = body.as_slice() else {
        panic!("expected one accent, got {body:?}");
    };
    assert_eq!(accent.kind, AccentKind::Bar);
    assert!(!accent.under);
    drop(dir);
}

#[test]
fn ole_replace_keeps_inline_and_display_placement() {
    let bytes = display_fixture();
    let dir = temp_dir("replace-ole-display");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 2);
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    let mt_docx::Block::Paragraph(inline) = &doc.blocks()[0] else {
        panic!("the inline paragraph vanished");
    };
    let kinds: Vec<&'static str> = inline.items.iter().map(mt_docx::Item::kind).collect();
    assert_eq!(kinds, vec!["text", "object", "text"]);
    assert_eq!(inline.text(), "before  after");
    let mt_docx::Block::Paragraph(display) = &doc.blocks()[1] else {
        panic!("the display paragraph vanished");
    };
    let objects = display
        .items
        .iter()
        .filter(|item| item.kind() == "object")
        .count();
    assert_eq!(objects, 1);
    assert_eq!(display.text(), "");
    let paragraph = &doc.document_xml()[display.range.clone()];
    assert!(paragraph.contains("w:jc"), "{paragraph}");
    assert!(paragraph.contains("w:val=\"center\""), "{paragraph}");
    drop(dir);
}

#[test]
fn ole_replace_rewrites_an_existing_object_in_place() {
    let bytes = object_fixture();
    let dir = temp_dir("replace-ole-existing");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 1);
    let rewritten = outcome.docx.unwrap();
    let doc = Document::open(&rewritten).unwrap();
    let equations = doc.equations();
    assert_eq!(equations.len(), 1);
    let mt_docx::EquationKind::Ole { prog_id, .. } = &equations[0].kind else {
        panic!("the object did not stay an object");
    };
    assert_eq!(prog_id.as_deref(), Some("MathTypeRs.Equation.1"));
    let expected = mt_tex::to_latex(&mt_tex::parse("\\sqrt{2}").unwrap()).value;
    assert_eq!(
        mt_tex::to_latex(equations[0].math.as_ref().unwrap()).value,
        expected
    );
    // The stream was rewritten inside the existing part, not added as a second one.
    assert_eq!(embedding_parts(&rewritten).len(), 1);
    drop(dir);
}

#[test]
fn ole_centring_respects_paragraph_property_order() {
    let bytes = display_fixture_with(
        "<w:pPr><w:pStyle w:val=\"Normal\"/><w:spacing w:after=\"120\"/>\
         <w:rPr><w:sz w:val=\"20\"/></w:rPr></w:pPr>",
    );
    let dir = temp_dir("replace-ole-properties");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 2);
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    let mt_docx::Block::Paragraph(display) = &doc.blocks()[1] else {
        panic!("the display paragraph vanished");
    };
    let paragraph = &doc.document_xml()[display.range.clone()];
    let style = paragraph.find("w:pStyle").unwrap();
    let spacing = paragraph.find("w:spacing").unwrap();
    let justification = paragraph.find("w:jc").unwrap();
    let run_properties = paragraph.find("<w:rPr>").unwrap();
    assert!(
        style < spacing && spacing < justification && justification < run_properties,
        "w:jc is not between w:spacing and w:rPr: {paragraph}"
    );
    drop(dir);
}

#[test]
fn ole_centring_appends_before_the_property_close() {
    let bytes = display_fixture_with("<w:pPr><w:spacing w:after=\"120\"/></w:pPr>");
    let dir = temp_dir("replace-ole-properties-tail");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    let mt_docx::Block::Paragraph(display) = &doc.blocks()[1] else {
        panic!("the display paragraph vanished");
    };
    let paragraph = &doc.document_xml()[display.range.clone()];
    let spacing = paragraph.find("w:spacing").unwrap();
    let justification = paragraph.find("w:jc").unwrap();
    let close = paragraph.find("</w:pPr>").unwrap();
    assert!(
        spacing < justification && justification < close,
        "w:jc is not the last property before the close tag: {paragraph}"
    );
    drop(dir);
}

#[test]
fn ole_centring_keeps_an_existing_alignment() {
    let bytes = display_fixture_with("<w:pPr><w:jc w:val=\"left\"/></w:pPr>");
    let dir = temp_dir("replace-ole-alignment");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    let mt_docx::Block::Paragraph(display) = &doc.blocks()[1] else {
        panic!("the display paragraph vanished");
    };
    let paragraph = &doc.document_xml()[display.range.clone()];
    assert_eq!(paragraph.matches("w:jc").count(), 1, "{paragraph}");
    assert!(paragraph.contains("w:val=\"left\""), "{paragraph}");
    drop(dir);
}

#[test]
fn ole_centring_does_not_invalidate_a_scope() {
    let bytes = two_display_fixture();
    let doc = Document::open(&bytes).unwrap();
    let range = {
        let mt_docx::Block::Paragraph(paragraph) = &doc.blocks()[1] else {
            panic!("the second paragraph vanished");
        };
        paragraph.items[0].edit_range()
    };
    let dir = temp_dir("replace-ole-scope");
    let scoped = Options {
        scope: Some((range.start, range.end)),
        ..options(TargetFormat::Ole, Mode::Replace, &dir)
    };
    let outcome = run(&bytes, &scoped, &mut keep_going).unwrap();
    assert_eq!(outcome.report.total, 1);
    assert_eq!(outcome.report.succeeded, 1);
    let doc = Document::open(&outcome.docx.unwrap()).unwrap();
    let mt_docx::Block::Paragraph(first) = &doc.blocks()[0] else {
        panic!("the first paragraph vanished");
    };
    assert_eq!(first.items[0].kind(), "omath", "outside the scope");
    let mt_docx::Block::Paragraph(second) = &doc.blocks()[1] else {
        panic!("the second paragraph vanished");
    };
    assert!(
        second.items.iter().any(|item| item.kind() == "object"),
        "the scoped formula was skipped"
    );
    let paragraph = &doc.document_xml()[second.range.clone()];
    assert!(paragraph.contains("w:jc"), "{paragraph}");
    assert!(paragraph.contains("w:val=\"center\""), "{paragraph}");
    drop(dir);
}

#[test]
fn ole_report_names_the_progid_of_an_existing_object() {
    let dir = temp_dir("report-ole-object");
    let outcome = run(
        &object_fixture(),
        &options(TargetFormat::Ole, Mode::Report, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 1);
    let output = &outcome.report.entries[0].output;
    assert!(output.contains("改写"), "{output}");
    assert!(output.contains("MathTypeRs.Equation.1"), "{output}");
    drop(dir);
}

#[test]
fn ole_report_lists_the_object_without_rewriting() {
    let bytes = display_fixture();
    let dir = temp_dir("report-ole");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Report, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert!(outcome.docx.is_none());
    assert_eq!(outcome.report.succeeded, 2);
    assert!(
        outcome
            .report
            .entries
            .iter()
            .all(|entry| entry.output.contains("Equation.DSMT4")),
        "{:?}",
        outcome.report.entries
    );
    drop(dir);
}

#[test]
fn ole_export_is_rejected_before_the_document_is_read() {
    let mut seen = false;
    let error = match run(
        b"not a document",
        &options(
            TargetFormat::Ole,
            Mode::Export,
            std::path::Path::new("/tmp"),
        ),
        &mut |_progress| {
            seen = true;
            true
        },
    ) {
        Ok(_) => panic!("export mode accepted the ole target"),
        Err(error) => error,
    };
    assert!(error.contains("report or replace"), "{error}");
    assert!(!seen);
}

/// The bytes of every embedding part, by part name.
fn embedding_parts(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    let mut parts = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().unwrap().into_owned();
        if name.starts_with("word/embeddings/") {
            let mut contents = Vec::new();
            file.read_to_end(&mut contents).unwrap();
            parts.push((name, contents));
        }
    }
    parts.sort_by(|left, right| left.0.cmp(&right.0));
    parts
}

#[test]
fn json_report_escapes_and_lists_everything() {
    let mut report = Report {
        format: TargetFormat::Png,
        mode: Mode::Export,
        total: 1,
        succeeded: 0,
        failures: vec![Failure {
            index: 1,
            location: "block 0, item 0 (Office Math)".to_owned(),
            error: "quote \" and newline\nend".to_owned(),
        }],
        entries: Vec::new(),
        aborted: false,
    };
    report.entries.push(Entry {
        index: 2,
        location: "block 1".to_owned(),
        output: "eq002.png".to_owned(),
        losses: Vec::new(),
    });
    let json = report.to_json();
    assert!(json.contains("\\\""), "{json}");
    assert!(json.contains("\\n"), "{json}");
    let _ = (report.format, report.mode);
}

#[test]
fn a_conversion_warns_about_the_fields_the_target_format_drops() {
    let math = mt_core::Math::new(mt_core::Node::Styled(Box::new(
        mt_core::Styled::new(mt_core::Node::variable('x')).with_size(mt_core::Size::delta(2.0)),
    )));
    let ole = mt_mtef::create_ole(&mt_mtef::write(&math).value).expect("the compound file");
    let bytes = objects_fixture(
        &[("rIdSized", "Equation.DSMT4")],
        &[("word/embeddings/rIdSized.bin", &ole)],
        &[],
    );
    let dir = temp_dir("loss-warning");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Latex, Mode::Report, &dir),
        &mut keep_going,
    )
    .expect("the report runs");
    assert_eq!(outcome.report.succeeded, 1);
    let entry = &outcome.report.entries[0];
    assert!(
        entry.losses.iter().any(|loss| loss.field == "Styled.size"),
        "{:?}",
        entry.losses
    );
    let text = outcome.report.to_text();
    assert!(text.contains("警告"), "{text}");
    assert!(text.contains("Styled.size"), "{text}");
    let json = outcome.report.to_json();
    assert!(json.contains("\"losses\":["), "{json}");
    assert!(json.contains("\"field\":\"Styled.size\""), "{json}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A 1×1 transparent PNG.
const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x62, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

/// A container holding one equation object with a preview picture and an explicit size.
fn object_with_preview_fixture() -> Vec<u8> {
    object_with_preview_between("", "")
}

/// The same object, alone in its paragraph or between text runs.
fn object_with_preview_between(before: &str, after: &str) -> Vec<u8> {
    let math = mt_tex::parse("\\sqrt{2}").unwrap();
    let ole = mt_mtef::create_ole(&mt_mtef::write(&math).value).unwrap();
    let mut xml = documents_open();
    xml.push_str("<w:p>");
    if !before.is_empty() {
        xml.push_str(&format!("<w:r><w:t>{before}</w:t></w:r>"));
    }
    xml.push_str(
        "<w:r><w:object w:dxaOrig=\"240\" w:dyaOrig=\"120\">\
         <v:shape xmlns:v=\"urn:schemas-microsoft-com:vml\" \
         xmlns:o=\"urn:schemas-microsoft-com:office:office\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
         id=\"_s1\" type=\"#_x0000_t75\" style=\"width:12.0pt;height:6.0pt\">\
         <v:imagedata r:id=\"rIdImg\" o:title=\"\"/></v:shape>\
         <o:OLEObject Type=\"Embed\" ProgID=\"MathTypeRs.Equation.1\" ShapeID=\"_s1\" \
         DrawAspect=\"Content\" ObjectID=\"_o1\" r:id=\"rIdObj1\"/></w:object></w:r>",
    );
    if !after.is_empty() {
        xml.push_str(&format!("<w:r><w:t>{after}</w:t></w:r>"));
    }
    xml.push_str("</w:p></w:body></w:document>");
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rIdObj1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject\" Target=\"embeddings/oleObject1.bin\"/>\
        <Relationship Id=\"rIdImg\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image1.png\"/>\
        </Relationships>";
    pack(
        &xml,
        rels,
        &[
            ("word/embeddings/oleObject1.bin", &ole),
            ("word/media/image1.png", TINY_PNG),
        ],
    )
}

/// Every media part's bytes, by part name.
fn media_parts(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    let mut parts = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().unwrap().into_owned();
        if name.starts_with("word/media/") {
            let mut contents = Vec::new();
            file.read_to_end(&mut contents).unwrap();
            parts.push((name, contents));
        }
    }
    parts.sort_by(|left, right| left.0.cmp(&right.0));
    parts
}

/// The value of `attribute` in `markup`, the first occurrence.
fn attribute_in(markup: &str, attribute: &str) -> String {
    let opener = format!("{attribute}=\"");
    let at = markup.find(&opener).expect("the attribute is present") + opener.len();
    let rest = &markup[at..];
    let end = rest.find('"').expect("the attribute closes");
    rest[..end].to_owned()
}

/// A main part whose root declares no VML still gets bound prefixes: the shape type carries the
/// declarations its own name and attributes use, instead of relying on a sibling shape.
#[test]
fn a_new_preview_shape_type_declares_the_namespaces_it_uses() {
    let bytes = fixture(2);
    let dir = temp_dir("ole-preview-namespaces");
    let options = options(TargetFormat::Ole, Mode::Replace, &dir);
    let outcome = run(&bytes, &options, &mut keep_going).unwrap();
    let rewritten = outcome.docx.expect("replace mode returns the container");
    let doc = Document::open(&rewritten).unwrap();
    let after = doc
        .document_xml()
        .split_once("<v:shapetype")
        .expect("a shape type")
        .1;
    let tag = &after[..after.find('>').expect("a closed tag")];
    assert!(
        tag.contains("xmlns:v="),
        "the VML namespace is declared: {tag}"
    );
    assert!(
        tag.contains("xmlns:o="),
        "the Office namespace is declared: {tag}"
    );
}

/// New objects carry a PNG the size of the frame MathType gives the equation, and the shape
/// and the object take their size from that frame, not from the picture's pixels.
#[test]
fn ole_replace_writes_a_preview_with_a_matching_size() {
    let bytes = fixture(2);
    let dir = temp_dir("replace-ole-preview");
    let options = options(TargetFormat::Ole, Mode::Replace, &dir);
    let outcome = run(&bytes, &options, &mut keep_going).unwrap();
    assert_eq!(outcome.report.succeeded, 2);
    let rewritten = outcome.docx.expect("replace mode returns the container");

    let media = media_parts(&rewritten);
    assert_eq!(media.len(), 2, "one picture per new object");
    let doc = Document::open(&rewritten).unwrap();
    let equations = doc.equations();
    for (position, equation) in equations.iter().take(2).enumerate() {
        let mt_docx::Block::Paragraph(paragraph) = &doc.blocks()[equation.block] else {
            panic!("not a paragraph");
        };
        let mt_docx::Item::Object {
            range,
            preview_rel_id,
            ..
        } = &paragraph.items[equation.item]
        else {
            panic!("equation {position} is not an object");
        };
        let markup = &doc.document_xml()[range.clone()];
        let relationship = preview_rel_id.as_deref().expect("a preview relationship");
        let part = doc
            .relationship_part(relationship)
            .expect("the part resolves");
        let picture = doc.part(&part).expect("the part reads").expect("the part");
        assert_eq!(&picture[..4], b"\x89PNG", "the preview is a PNG");
        let width = u32::from_be_bytes(picture[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(picture[20..24].try_into().unwrap());
        let source = formulas()[position];
        let frame = crate::compat::object_box(&mt_tex::parse(source).unwrap(), options.size);
        // The frame is in whole points; the picture is that size at the run's resolution, give or
        // take the rounding to whole pixels.
        let pixels = |points: i32| (f64::from(points) / 32.0 * options.dpi / 72.0).round() as i32;
        assert!(
            ((width as i32) - pixels(frame.width)).abs() <= 1,
            "{source}: {width} px wide, the frame is {} px",
            pixels(frame.width)
        );
        assert!(
            ((height as i32) - pixels(frame.height)).abs() <= 1,
            "{source}: {height} px tall, the frame is {} px",
            pixels(frame.height)
        );
        assert_eq!(
            attribute_in(markup, "w:dxaOrig"),
            (frame.width / 32 * 20).to_string(),
            "{source}: the object width is not the frame's"
        );
        assert_eq!(
            attribute_in(markup, "w:dyaOrig"),
            (frame.height / 32 * 20).to_string(),
            "{source}: the object height is not the frame's"
        );
        let points = |value: i32| f64::from(value) / 32.0;
        assert!(
            markup.contains(&format!("width:{:.1}pt;", points(frame.width))),
            "{source}: the shape width is not the frame's: {markup}"
        );
        assert!(
            markup.contains(&format!("height:{:.1}pt", points(frame.height))),
            "{source}: the shape height is not the frame's: {markup}"
        );
    }
    drop(dir);
}
/// Rewriting an existing object keeps its preview picture and original size.
#[test]
fn ole_replace_preserves_an_existing_object_preview() {
    let bytes = object_with_preview_fixture();
    let dir = temp_dir("replace-ole-preview-existing");
    let outcome = run(
        &bytes,
        &options(TargetFormat::Ole, Mode::Replace, &dir),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 1);
    let rewritten = outcome.docx.expect("replace mode returns the container");
    let media = media_parts(&rewritten);
    assert_eq!(media.len(), 1, "no second picture was added");
    assert_eq!(media[0].1, TINY_PNG, "the original picture is untouched");

    let doc = Document::open(&rewritten).unwrap();
    let xml = doc.document_xml();
    assert!(xml.contains("w:dxaOrig=\"240\""), "{xml}");
    assert!(xml.contains("w:dyaOrig=\"120\""), "{xml}");
    assert!(xml.contains("id=\"_s1\""), "{xml}");
    assert!(xml.contains("ShapeID=\"_s1\""), "{xml}");
    assert!(xml.contains("r:id=\"rIdImg\""), "{xml}");
    assert!(!xml.contains("_mt_shape_"), "no generated shape is added");
    drop(dir);
}

/// The pixel size a preview of `source` gets from the renderer's default padding.
fn default_preview_size(source: &str, options: &Options) -> (u32, u32) {
    let math = mt_tex::parse(source).unwrap();
    let metrics = mt_render::metrics::FaceMetrics::load();
    let preferences = mt_mtef::default_preferences_at(options.size);
    let style = mt_style_preset::layout_style_from_sizes(&preferences);
    let tree = mt_layout::layout(&math, &metrics, &style);
    let render = mt_render::RenderOptions::default().with_scale(options.dpi / 72.0);
    let picture = mt_render::image_metrics(&tree, &style, metrics.faces(), &render);
    (picture.width, picture.height)
}

/// Width, height and the outermost inked columns of the first PNG embedded in `docx`. A preview
/// whose ink starts at column 0 and ends at `width - 1` carries no transparent side band.
fn first_picture_ink(docx: &[u8]) -> (u32, u32, u32, u32) {
    let mut picture = Vec::new();
    {
        let mut archive =
            zip::ZipArchive::new(std::io::Cursor::new(docx)).expect("the document is a zip");
        let name = (0..archive.len())
            .map(|index| {
                archive
                    .by_index(index)
                    .unwrap()
                    .name()
                    .map(|name| name.to_string())
            })
            .collect::<Result<Vec<_>, _>>()
            .expect("the entries have names")
            .into_iter()
            .find(|name| name.starts_with("word/media/") && name.ends_with(".png"))
            .expect("a picture is embedded");
        archive
            .by_name(&name)
            .expect("the picture opens")
            .read_to_end(&mut picture)
            .expect("the picture reads");
    }
    let mut reader = png::Decoder::new(std::io::Cursor::new(&picture))
        .read_info()
        .expect("the picture decodes");
    let mut buffer = vec![0; reader.output_buffer_size().expect("a buffer size")];
    let info = reader.next_frame(&mut buffer).expect("the frame decodes");
    assert_eq!(info.color_type, png::ColorType::Rgba);
    let (width, height) = (info.width, info.height);
    let alpha = |x: u32, y: u32| buffer[((y * width + x) * 4 + 3) as usize];
    let mut left = width;
    let mut right = 0;
    for y in 0..height {
        for x in 0..width {
            if alpha(x, y) > 0 {
                left = left.min(x);
                right = right.max(x);
            }
        }
    }
    (width, height, left, right)
}

/// A new object's preview is a picture the size of the frame MathType gives the equation, with
/// the editor's rendering of the formula centred in it: the formula sits where MathType draws
/// it, and the frame, not the picture's pixels, decides the object's size and its lowering.
#[test]
fn object_previews_fill_the_frame_mathtype_gives() {
    for source in ["x", "g", "x_0", "T"] {
        let bytes = inline_formula_fixture(source);
        let dir = temp_dir("inline-preview-frame");
        let options = options(TargetFormat::Ole, Mode::Replace, &dir);
        let outcome = run(&bytes, &options, &mut keep_going).unwrap();
        let docx = outcome.docx.unwrap();
        let (width, height, left, right) = first_picture_ink(&docx);
        let frame = crate::compat::object_box(&mt_tex::parse(source).unwrap(), options.size);
        let pixels = |points: i32| (f64::from(points) / 32.0 * options.dpi / 72.0).round() as i32;
        assert!(
            ((width as i32) - pixels(frame.width)).abs() <= 1,
            "{source}: {width} px wide, the frame is {} px",
            pixels(frame.width)
        );
        assert!(
            ((height as i32) - pixels(frame.height)).abs() <= 1,
            "{source}: {height} px tall, the frame is {} px",
            pixels(frame.height)
        );
        // MathType keeps 2 pt around the ink and the editor's typesetting is the narrower of the
        // two here, so the picture leaves the frame's edge free of ink on every side.
        assert!(
            left >= 1 && right + 1 < width,
            "{source}: the ink reaches the edge of the frame in {width}x{height}"
        );
        let doc = Document::open(&docx).unwrap();
        assert_eq!(
            doc.equations().len(),
            1,
            "{source} is not an object any more"
        );
        let xml = doc.document_xml().to_owned();
        assert!(
            xml.contains("ProgID=\"Equation.DSMT4\""),
            "{source}: the ProgID changed: {xml}"
        );
        assert!(
            xml.contains(&format!("w:dxaOrig=\"{}\"", frame.width / 32 * 20)),
            "{source}: the object width is not the frame's: {xml}"
        );
        assert!(
            xml.contains(&format!("w:dyaOrig=\"{}\"", frame.height / 32 * 20)),
            "{source}: the object height is not the frame's: {xml}"
        );
        assert_eq!(
            picture_lowering(&xml),
            Some(-expected_lowering(source, &options)),
            "{source}: the object is not lowered by the frame's depth: {xml}"
        );
        drop(dir);
    }
}

/// The editor's typesetting of some formulas is wider than MathType's frame; such a picture
/// is rasterised smaller so that it still fills the frame exactly, edge to edge, instead of
/// being cropped or leaving the frame larger than the picture.
#[test]
fn a_preview_wider_than_its_frame_is_shrunk_to_fill_it() {
    let source = "\\sin x";
    let bytes = inline_formula_fixture(source);
    let dir = temp_dir("inline-preview-shrunk");
    let options = options(TargetFormat::Ole, Mode::Replace, &dir);
    let outcome = run(&bytes, &options, &mut keep_going).unwrap();
    let docx = outcome.docx.unwrap();
    let (width, height, left, right) = first_picture_ink(&docx);
    let frame = crate::compat::object_box(&mt_tex::parse(source).unwrap(), options.size);
    let pixels = |points: i32| (f64::from(points) / 32.0 * options.dpi / 72.0).ceil() as i32;
    assert!(
        ((width as i32) - pixels(frame.width)).abs() <= 1,
        "{width} px wide, the frame is {} px",
        pixels(frame.width)
    );
    assert!(
        ((height as i32) - pixels(frame.height)).abs() <= 1,
        "{height} px tall, the frame is {} px",
        pixels(frame.height)
    );
    // The width is what limits the shrink, so the layout fills the frame from edge to edge and
    // only the glyph's own side bearing stays free of ink: less than the 2 pt MathType keeps.
    let margin = 2.0 * options.dpi / 72.0;
    assert!(
        f64::from(left) < margin,
        "the ink starts at column {left} of {width}"
    );
    assert!(
        f64::from(width - right - 1) < margin,
        "the ink ends at column {right} of {width}"
    );
    let doc = Document::open(&docx).unwrap();
    let xml = doc.document_xml().to_owned();
    assert!(
        xml.contains(&format!("w:dxaOrig=\"{}\"", frame.width / 32 * 20)),
        "{xml}"
    );
    drop(dir);
}

/// A formula alone in its paragraph is display maths: its preview fills the frame as well, and
/// centring it is unaffected.
#[test]
fn display_object_previews_fill_their_frame() {
    let bytes = one_display_fixture("\\frac{a}{b}");
    let dir = temp_dir("display-preview-frame");
    let options = options(TargetFormat::Ole, Mode::Replace, &dir);
    let outcome = run(&bytes, &options, &mut keep_going).unwrap();
    let docx = outcome.docx.unwrap();
    let (width, height, left, right) = first_picture_ink(&docx);
    let frame = crate::compat::object_box(&mt_tex::parse("\\frac{a}{b}").unwrap(), options.size);
    let pixels = |points: i32| (f64::from(points) / 32.0 * options.dpi / 72.0).ceil() as i32;
    assert!(
        ((width as i32) - pixels(frame.width)).abs() <= 1,
        "{width} px wide, the frame is {} px",
        pixels(frame.width)
    );
    assert!(
        ((height as i32) - pixels(frame.height)).abs() <= 1,
        "{height} px tall, the frame is {} px",
        pixels(frame.height)
    );
    assert!(left > 5, "the ink reaches the left edge at column {left}");
    assert!(
        right + 6 < width,
        "the ink reaches the right edge at column {right} of {width}"
    );
    drop(dir);
}

/// `--to png --mode replace` embeds the same margin-free preview for an inline formula.
#[test]
fn inline_pictures_carry_no_horizontal_margin() {
    let bytes = inline_formula_fixture("x_0");
    let dir = temp_dir("inline-picture-margin");
    let options = options(TargetFormat::Png, Mode::Replace, &dir);
    let outcome = run(&bytes, &options, &mut keep_going).unwrap();
    let docx = outcome.docx.unwrap();
    let (width, height, left, right) = first_picture_ink(&docx);
    let (padded_width, padded_height) = default_preview_size("x_0", &options);
    assert_eq!(height, padded_height, "the vertical padding changed");
    let pad = 0.3 * options.size * options.dpi / 72.0;
    let band = f64::from(padded_width - width) / 2.0;
    assert!(
        (band - pad).abs() <= 1.0,
        "{band} pixels trimmed per side, expected {pad}"
    );
    let (before, after) = (f64::from(left), f64::from(width - right - 1));
    assert!(
        before < pad / 2.0 && after < pad / 2.0,
        "{before} and {after} transparent columns in {width}x{height}, padding is {pad}"
    );
    drop(dir);
}

// ------------------------------------------------------------------ preference reset

/// The preferences the 紧凑 built-in preset stands for.
fn compact_preferences() -> mt_mtef::Preferences {
    let preset = mt_style_preset::builtins()
        .iter()
        .find(|preset| preset.name == "紧凑")
        .expect("the compact built-in");
    mt_style_preset::to_preferences(preset)
}

/// A container: `objects` are `(rel id, ProgID)` embedded-object paragraphs, `parts` the
/// embedding parts they name, `omath` the Office Math sources in front of them.
fn objects_fixture(objects: &[(&str, &str)], parts: &[(&str, &[u8])], omath: &[&str]) -> Vec<u8> {
    let mut xml = documents_open();
    for source in omath {
        xml.push_str("<w:p>");
        xml.push_str(&mt_omml::write(&mt_tex::parse(source).unwrap()).value);
        xml.push_str("</w:p>");
    }
    for (rel_id, prog_id) in objects {
        xml.push_str(&format!(
            "<w:p><w:r><w:object><o:OLEObject Type=\"Embed\" ProgID=\"{prog_id}\" \
             ShapeID=\"_s{rel_id}\" DrawAspect=\"Content\" ObjectID=\"_o{rel_id}\" \
             r:id=\"{rel_id}\"/></w:object></w:r></w:p>"
        ));
    }
    xml.push_str("</w:body></w:document>");
    let mut rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (rel_id, _) in objects {
        rels.push_str(&format!(
            "<Relationship Id=\"{rel_id}\" \
             Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject\" \
             Target=\"embeddings/{rel_id}.bin\"/>"
        ));
    }
    rels.push_str("</Relationships>");
    pack(&xml, &rels, parts)
}

/// The bytes of one stream in a compound file.
fn stream_contents(compound: &[u8], name: &str) -> Vec<u8> {
    use std::io::Read;
    let mut file =
        cfb::CompoundFile::open(std::io::Cursor::new(compound.to_vec())).expect("a compound file");
    let mut contents = Vec::new();
    file.open_stream(name)
        .expect("the stream")
        .read_to_end(&mut contents)
        .expect("readable");
    contents
}

/// A compound file with no equation stream, as an embedded workbook would be.
fn compound_without_equation() -> Vec<u8> {
    use std::io::Write as _;
    let mut file =
        cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).expect("a fresh compound file");
    file.create_stream("Data")
        .expect("a stream")
        .write_all(b"not an equation")
        .expect("writable");
    file.flush().expect("flushed");
    file.into_inner().into_inner()
}

#[test]
fn formatting_rewrites_each_equation_object_to_the_preset() {
    let math = mt_tex::parse("\\sqrt{2}").unwrap();
    let ole = mt_mtef::create_ole(&mt_mtef::write(&math).value).unwrap();
    let bytes = objects_fixture(
        &[("rIdObj1", "Equation.DSMT4")],
        &[("word/embeddings/rIdObj1.bin", &ole)],
        &["x^2"],
    );
    let outcome = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::All,
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.total, 1);
    assert_eq!(outcome.report.succeeded, 1);
    assert!(outcome.report.failures.is_empty());

    let docx = outcome.docx.expect("a rewritten container");
    // Office Math and the document markup are untouched.
    let before = Document::open(&bytes).unwrap();
    let after = Document::open(&docx).unwrap();
    assert_eq!(after.document_xml(), before.document_xml());

    // The equation stream carries the preset's preferences and the same tree.
    let part = after
        .part("word/embeddings/rIdObj1.bin")
        .expect("the object part")
        .expect("readable");
    let stream = mt_mtef::read_from_ole(&part)
        .expect("readable")
        .expect("a compound file");
    let parsed = mt_mtef::read(&stream).expect("a parseable stream");
    assert_eq!(parsed.math, math);
    assert_eq!(parsed.header.preferences, compact_preferences());
    assert_eq!(
        stream,
        mt_mtef::write_with_preferences(&math, &compact_preferences()).value
    );

    // The object's other streams keep their contents.
    for name in ["\u{1}Ole", "\u{1}CompObj", "\u{3}ObjInfo"] {
        assert_eq!(
            stream_contents(&part, name),
            stream_contents(&ole, name),
            "{name} changed"
        );
    }
}

#[test]
fn formatting_skips_objects_without_an_equation_stream() {
    let math = mt_tex::parse("\\frac{a}{b}").unwrap();
    let ole = mt_mtef::create_ole(&mt_mtef::write(&math).value).unwrap();
    let data = compound_without_equation();
    let raw = b"not a compound file".as_slice();
    let bytes = objects_fixture(
        &[
            ("rIdWorkbook", "Excel.Sheet.12"),
            ("rIdRaw", "Some.Object"),
            ("rIdObj1", "Equation.3"),
        ],
        &[
            ("word/embeddings/rIdWorkbook.bin", &data),
            ("word/embeddings/rIdRaw.bin", raw),
            ("word/embeddings/rIdObj1.bin", &ole),
        ],
        &[],
    );
    let outcome = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::All,
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.total, 1);
    assert_eq!(outcome.report.succeeded, 1);

    let docx = outcome.docx.expect("a rewritten container");
    let after = Document::open(&docx).unwrap();
    for (name, before) in [
        ("word/embeddings/rIdWorkbook.bin", data.as_slice()),
        ("word/embeddings/rIdRaw.bin", raw),
    ] {
        let kept = after
            .part(name)
            .expect("the skipped part")
            .expect("readable");
        assert_eq!(kept, before, "the non-equation object {name} was rewritten");
    }
}

#[test]
fn formatting_records_a_broken_object_and_keeps_going() {
    let broken = mt_mtef::create_ole(&[0xde, 0xad, 0xbe, 0xef]).unwrap();
    let math = mt_tex::parse("x^2").unwrap();
    let ole = mt_mtef::create_ole(&mt_mtef::write(&math).value).unwrap();
    let bytes = objects_fixture(
        &[
            ("rIdBroken", "Equation.DSMT4"),
            ("rIdObj1", "Equation.DSMT4"),
        ],
        &[
            ("word/embeddings/rIdBroken.bin", &broken),
            ("word/embeddings/rIdObj1.bin", &ole),
        ],
        &[],
    );
    let outcome = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::All,
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.total, 2);
    assert_eq!(outcome.report.succeeded, 1);
    assert_eq!(outcome.report.failures.len(), 1);
    let failure = &outcome.report.failures[0];
    assert_eq!(failure.index, 1);
    assert!(
        failure.location.contains("Equation.DSMT4"),
        "{}",
        failure.location
    );

    let report = outcome.report.to_text();
    assert!(report.contains("失败项:"), "{report}");
    assert!(
        report.contains(&format!("  #1 {}: ", failure.location)),
        "{report}"
    );
    let json = outcome.report.to_json();
    assert!(
        json.contains(&format!(
            "\"index\":1,\"location\":\"{}\"",
            failure.location
        )),
        "{json}"
    );

    // The broken part is left as it was.
    let docx = outcome.docx.expect("a rewritten container");
    let after = Document::open(&docx).unwrap();
    assert_eq!(
        after
            .part("word/embeddings/rIdBroken.bin")
            .expect("the broken part")
            .expect("readable"),
        broken
    );
}

#[test]
fn formatting_reports_the_records_the_tree_does_not_keep() {
    let ole = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mt-mtef/tests/data/ruler-line.ole"
    ))
    .expect("the reference object");
    let bytes = objects_fixture(
        &[("rIdRuler", "Equation.DSMT4")],
        &[("word/embeddings/rIdRuler.bin", &ole)],
        &[],
    );
    let outcome = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::All,
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 1);
    let output = &outcome.report.entries[0].output;
    assert!(output.contains("未写回"), "{output}");
    assert!(output.contains("跳过"), "{output}");
}

#[test]
fn formatting_does_not_report_size_records_the_tree_keeps() {
    let math = mt_tex::parse("x^2").expect("the fixture equation parses");
    let ole = mt_mtef::create_ole(&mt_mtef::write(&math).value).expect("the compound file");
    let bytes = objects_fixture(
        &[("rIdScript", "Equation.DSMT4")],
        &[("word/embeddings/rIdScript.bin", &ole)],
        &[],
    );
    let outcome = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::All,
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.succeeded, 1);
    let output = &outcome.report.entries[0].output;
    assert!(
        !output.contains("未写回"),
        "a formula the tree fully represents has no records to report: {output}"
    );
}

#[test]
fn formatting_a_document_without_objects_writes_no_container() {
    let bytes = one_display_fixture("x^2");
    let outcome = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::All,
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.total, 0);
    assert_eq!(outcome.report.succeeded, 0);
    assert!(outcome.docx.is_none());
}

/// Three equation objects in document order, with distinct trees.
fn three_objects_fixture() -> (Vec<u8>, Vec<Vec<u8>>) {
    let mut compounds = Vec::new();
    let mut objects = Vec::new();
    let mut parts = Vec::new();
    for index in 1..=3 {
        let source = match index {
            1 => "x^2",
            2 => "\\frac{a}{b}",
            _ => "\\sqrt{2}",
        };
        let ole =
            mt_mtef::create_ole(&mt_mtef::write(&mt_tex::parse(source).unwrap()).value).unwrap();
        objects.push((format!("rIdObj{index}"), "Equation.DSMT4".to_owned()));
        parts.push((format!("word/embeddings/rIdObj{index}.bin"), ole.clone()));
        compounds.push(ole);
    }
    let object_refs: Vec<(&str, &str)> = objects
        .iter()
        .map(|(id, prog_id)| (id.as_str(), prog_id.as_str()))
        .collect();
    let part_refs: Vec<(&str, &[u8])> = parts
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    (objects_fixture(&object_refs, &part_refs, &[]), compounds)
}

#[test]
fn formatting_an_ordinal_selection_leaves_the_other_objects_alone() {
    let (bytes, compounds) = three_objects_fixture();
    let mut seen = Vec::new();
    let outcome = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::Indices(&[2]),
        &mut |progress| {
            seen.push((progress.index, progress.total));
            true
        },
    )
    .unwrap();
    assert_eq!(seen, [(1, 1)], "progress counts the selected objects");
    assert_eq!(outcome.report.total, 1);
    assert_eq!(outcome.report.succeeded, 1);
    assert_eq!(
        outcome.report.entries[0].index, 2,
        "the report keeps the ordinal"
    );

    let after = Document::open(&outcome.docx.expect("a rewritten container")).unwrap();
    for index in [0, 2] {
        let part = after
            .part(&format!("word/embeddings/rIdObj{}.bin", index + 1))
            .expect("the object part")
            .expect("readable");
        assert_eq!(part, compounds[index], "object {} changed", index + 1);
    }
    let part = after
        .part("word/embeddings/rIdObj2.bin")
        .expect("the selected part")
        .expect("readable");
    let stream = mt_mtef::read_from_ole(&part)
        .expect("readable")
        .expect("a compound file");
    let parsed = mt_mtef::read(&stream).expect("a parseable stream");
    assert_eq!(parsed.header.preferences, compact_preferences());
}

#[test]
fn formatting_a_part_selection_covers_the_named_objects() {
    let (bytes, compounds) = three_objects_fixture();
    let parts = ["word/embeddings/rIdObj3.bin".to_owned()];
    let outcome = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::Parts(&parts),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.total, 1);
    assert_eq!(outcome.report.succeeded, 1);
    assert_eq!(outcome.report.entries[0].index, 3);

    let after = Document::open(&outcome.docx.expect("a rewritten container")).unwrap();
    for (name, before) in [
        ("word/embeddings/rIdObj1.bin", compounds[0].as_slice()),
        ("word/embeddings/rIdObj2.bin", compounds[1].as_slice()),
    ] {
        assert_eq!(
            after.part(name).expect("the part").expect("readable"),
            before,
            "{name} changed"
        );
    }
    let stream = mt_mtef::read_from_ole(
        &after
            .part("word/embeddings/rIdObj3.bin")
            .expect("the selected part")
            .expect("readable"),
    )
    .expect("readable")
    .expect("a compound file");
    let parsed = mt_mtef::read(&stream).expect("a parseable stream");
    assert_eq!(parsed.header.preferences, compact_preferences());
}

#[test]
fn formatting_rejects_a_selection_that_names_no_target() {
    let (bytes, _) = three_objects_fixture();
    let error = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::Indices(&[4]),
        &mut keep_going,
    )
    .expect_err("an ordinal past the last object");
    assert!(error.contains('4'), "{error}");

    let error = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::Indices(&[0]),
        &mut keep_going,
    )
    .expect_err("ordinals are 1-based");
    assert!(error.contains('0'), "{error}");

    let parts = ["word/embeddings/missing.bin".to_owned()];
    let error = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::Parts(&parts),
        &mut keep_going,
    )
    .expect_err("a part that is not a target");
    assert!(error.contains("missing.bin"), "{error}");
}

#[test]
fn formatting_an_empty_selection_writes_no_container() {
    let (bytes, _) = three_objects_fixture();
    let outcome = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::Indices(&[]),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.total, 0);
    assert!(outcome.docx.is_none());
}

#[test]
fn formatting_a_duplicate_nomination_covers_the_object_once() {
    let (bytes, _) = three_objects_fixture();
    let outcome = format_equations_with_scope(
        &bytes,
        &compact_preferences(),
        "紧凑",
        FormatScope::Indices(&[2, 2]),
        &mut keep_going,
    )
    .unwrap();
    assert_eq!(outcome.report.total, 1);
    assert_eq!(outcome.report.succeeded, 1);
}

#[test]
fn the_whole_document_wrapper_still_covers_every_object() {
    let (bytes, _) = three_objects_fixture();
    let outcome =
        format_equations(&bytes, &compact_preferences(), "紧凑", &mut keep_going).unwrap();
    assert_eq!(outcome.report.total, 3);
    assert_eq!(outcome.report.succeeded, 3);
}

/// The `w:object` byte ranges of the embedded objects in document order.
fn object_ranges(bytes: &[u8]) -> Vec<std::ops::Range<usize>> {
    let document = Document::open(bytes).expect("the fixture opens");
    document
        .equations()
        .iter()
        .filter_map(|equation| {
            let Block::Paragraph(paragraph) = &document.blocks()[equation.block] else {
                return None;
            };
            match &paragraph.items[equation.item] {
                Item::Object { range, .. } => Some(range.clone()),
                _ => None,
            }
        })
        .collect()
}

/// A compound file holding one equation, for target-list tests.
fn equation_part(source: &str) -> Vec<u8> {
    mt_mtef::create_ole(&mt_mtef::write(&mt_tex::parse(source).unwrap()).value).unwrap()
}

#[test]
fn the_target_list_skips_objects_without_an_equation_stream() {
    let equation = equation_part("x^2");
    let workbook = compound_without_equation();
    let bytes = objects_fixture(
        &[("rIdObj1", "Equation.DSMT4"), ("rIdWork", "Equation.DSMT4")],
        &[
            ("word/embeddings/rIdObj1.bin", &equation),
            ("word/embeddings/rIdWork.bin", &workbook),
        ],
        &["x^2"],
    );
    let targets = format_targets(&bytes).expect("the document opens");
    assert_eq!(targets.len(), 1, "the workbook is not a format target");
    assert_eq!(targets[0].index, 1);
    assert_eq!(
        targets[0].part.as_deref(),
        Some("word/embeddings/rIdObj1.bin")
    );
}

#[test]
fn a_range_selects_the_objects_wholly_inside_it() {
    let (bytes, _) = three_objects_fixture();
    let ranges = object_ranges(&bytes);
    assert_eq!(ranges.len(), 3);

    assert_eq!(
        format_target_indices_in_range(&bytes, ranges[1].clone()).unwrap(),
        [2]
    );
    let both = ranges[0].start..ranges[1].end;
    assert_eq!(
        format_target_indices_in_range(&bytes, both).unwrap(),
        [1, 2]
    );
    let inside_second = (ranges[1].start + 1)..(ranges[1].end - 1);
    assert!(
        format_target_indices_in_range(&bytes, inside_second)
            .unwrap()
            .is_empty(),
        "a partial overlap is not selected"
    );
    let between = ranges[0].end..ranges[1].start;
    assert!(
        format_target_indices_in_range(&bytes, between)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_range_keeps_the_ordinals_of_the_whole_document_list() {
    // A workbook comes first, so the equation object's ordinal is 1, not 2.
    let equation = equation_part("x^2");
    let workbook = compound_without_equation();
    let bytes = objects_fixture(
        &[("rIdWork", "Equation.DSMT4"), ("rIdObj1", "Equation.DSMT4")],
        &[
            ("word/embeddings/rIdWork.bin", &workbook),
            ("word/embeddings/rIdObj1.bin", &equation),
        ],
        &[],
    );
    let ranges = object_ranges(&bytes);
    assert_eq!(
        format_target_indices_in_range(&bytes, ranges[1].clone()).unwrap(),
        [1]
    );

    // A missing part still counts as a target, as it does for the reset itself.
    let missing = objects_fixture(&[("rIdObj1", "Equation.DSMT4")], &[], &[]);
    let ranges = object_ranges(&missing);
    assert_eq!(
        format_target_indices_in_range(&missing, ranges[0].clone()).unwrap(),
        [1]
    );
    assert_eq!(format_targets(&missing).unwrap().len(), 1);
}
