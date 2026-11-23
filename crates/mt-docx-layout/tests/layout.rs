//! The layout applied to a pandoc-shaped document, observed as structure.

use std::io::Write;

use mt_docx_layout::apply;
use mt_docx_layout::preset::builtin;
use mt_docx_layout::xml::{self, Element};
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

const NAMESPACES: &str = concat!(
    "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" ",
    "xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" ",
    "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\""
);

fn document_body() -> String {
    "<w:body>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"FirstParagraph\"/></w:pPr><w:r><w:rPr><w:rFonts w:hint=\"eastAsia\"/><w:highlight w:val=\"yellow\"/></w:rPr><w:t>正文。</w:t></w:r></w:p>\
<w:p><w:r><w:rPr><w:b/><w:i/><w:color w:val=\"FF0000\"/></w:rPr><w:t>强调</w:t></w:r></w:p>\
<w:p><w:hyperlink w:anchor=\"missing\"><w:r><w:t>链接</w:t></w:r></w:hyperlink></w:p>\
<w:p/>\
<w:p><w:pPr><w:pStyle w:val=\"BodyText\"/></w:pPr><m:oMathPara><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"ImageCaption\"/></w:pPr><w:r><w:t>图示</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"ImageCaption\"/></w:pPr><w:r><w:t>带</w:t></w:r>\
<m:oMath><m:r><m:t>B</m:t></m:r></m:oMath><w:r><w:t>的图</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"TableCaption\"/></w:pPr><w:r><w:t>数据</w:t></w:r></w:p>\
<w:tbl><w:tblPr><w:tblStyle w:val=\"Table\"/><w:tblW w:type=\"auto\" w:w=\"0\"/><w:tblLook w:val=\"0000\"/></w:tblPr>\
<w:tblGrid><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/><w:gridCol w:w=\"2000\"/></w:tblGrid>\
<w:tr><w:tc><w:tcPr/><w:p><w:pPr><w:pStyle w:val=\"Compact\"/><w:jc w:val=\"left\"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>甲</w:t></w:r></w:p><w:p/></w:tc>\
<w:tc><w:tcPr/><w:p><w:pPr><w:pStyle w:val=\"Compact\"/></w:pPr><w:r><w:t>乙</w:t></w:r></w:p></w:tc>\
<w:tc><w:tcPr/><w:p><w:pPr><w:pStyle w:val=\"Compact\"/></w:pPr><w:r><w:t>丙</w:t></w:r></w:p></w:tc></w:tr>\
<w:tr><w:tc><w:tcPr/><w:p><w:pPr><w:pStyle w:val=\"Compact\"/></w:pPr><w:r><w:t>1</w:t></w:r></w:p></w:tc>\
<w:tc><w:tcPr/><w:p><w:pPr><w:pStyle w:val=\"Compact\"/></w:pPr><w:r><w:t>2</w:t></w:r></w:p></w:tc>\
<w:tc><w:tcPr/><w:p><w:pPr><w:pStyle w:val=\"Compact\"/></w:pPr><w:r><w:t>3</w:t></w:r></w:p></w:tc></w:tr></w:tbl>\
<w:p><w:pPr><w:pStyle w:val=\"Compact\"/><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr>\
<w:r><w:rPr><w:rStyle w:val=\"VerbatimChar\"/></w:rPr><w:t>代码</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading2\"/></w:pPr><w:r><w:t>二级</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading3\"/></w:pPr><w:r><w:t>三级</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading4\"/></w:pPr><w:r><w:t>四级</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading5\"/></w:pPr><w:r><w:t>五级</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading2\"/></w:pPr><w:r><w:t>矩阵</w:t></w:r>\
<m:oMath><m:r><m:t>A</m:t></m:r></m:oMath><w:r><w:t>的性质</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading3\"/></w:pPr>\
<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath><w:r><w:t>3. 引言</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading2\"/></w:pPr><w:r><w:t>（二）已编号</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>国内外研究概况和水平</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"FirstParagraph\"/></w:pPr><w:r><w:t>末段。</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Bibliography\"/><w:ind w:left=\"720\" w:hanging=\"720\"/></w:pPr>\
<w:r><w:t xml:space=\"preserve\">[1]</w:t></w:r><w:r><w:tab/></w:r><w:r><w:t>Doe, John.</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Bibliography\"/></w:pPr>\
<w:r><w:t xml:space=\"preserve\">[2]  Same run.</w:t></w:r></w:p>\
<w:sectPr><w:footnotePr><w:numRestart w:val=\"eachSect\"/></w:footnotePr>\
<w:pgSz w:w=\"12240\" w:h=\"15840\"/></w:sectPr>\
</w:body>"
        .to_owned()
}

fn settings() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:settings {NAMESPACES}><w:zoom w:percent=\"100\"/><w:rsids></w:rsids>\
<w:decimalSymbol w:val=\".\"/><w:listSeparator w:val=\",\"/></w:settings>"
    )
}

fn docx(body: &str) -> Vec<u8> {
    docx_with_settings(body, &settings())
}

fn docx_with_settings(body: &str, settings: &str) -> Vec<u8> {
    docx_entries(body, Some(settings))
}

fn docx_without_settings(body: &str) -> Vec<u8> {
    docx_entries(body, None)
}

fn docx_with_styles(body: &str, styles: &str) -> Vec<u8> {
    docx_parts(body, Some(&settings()), Some(styles))
}

fn docx_entries(body: &str, settings: Option<&str>) -> Vec<u8> {
    docx_parts(body, settings, None)
}

fn docx_parts(body: &str, settings: Option<&str>, styles: Option<&str>) -> Vec<u8> {
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:document {NAMESPACES}>{body}</w:document>"
    );
    let types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
</Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>";
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buffer);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let mut entries = vec![
            ("[Content_Types].xml", types.to_owned()),
            ("word/document.xml", document),
            ("word/_rels/document.xml.rels", rels.to_owned()),
        ];
        if let Some(settings) = settings {
            entries.push(("word/settings.xml", settings.to_owned()));
        }
        if let Some(styles) = styles {
            entries.push(("word/styles.xml", styles.to_owned()));
        }
        for (name, data) in entries {
            zip.start_file(name, options).expect("a zip entry");
            zip.write_all(data.as_bytes()).expect("written");
        }
        zip.finish().expect("finished");
    }
    buffer.into_inner()
}

fn laid_out() -> (mt_docx::Document, String) {
    let preset = builtin("school-thesis").expect("built-in");
    let mut document = mt_docx::Document::open(&docx(&document_body())).expect("opened");
    apply(&mut document, preset).expect("applied");
    let bytes = document.into_bytes().expect("written");
    let document = mt_docx::Document::open(&bytes).expect("reopened");
    let xml = document.document_xml().to_owned();
    (document, xml)
}

fn body_children(root: &Element) -> Vec<&Element> {
    let body = root.child("body").expect("a body");
    body.children
        .iter()
        .filter(|child| matches!(child.name.as_str(), "p" | "tbl"))
        .collect()
}

fn descendant_text(element: &Element, xml: &str) -> String {
    element.text(xml)
}

#[test]
fn each_chapter_becomes_a_two_row_one_column_table() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    assert_eq!(children.len(), 3, "two tables and one page break");
    assert_eq!(children[0].name, "tbl");
    assert_eq!(children[1].name, "p");
    assert_eq!(children[2].name, "tbl");
    for table in [children[0], children[2]] {
        let rows: Vec<_> = table.children_named("tr").collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].children_named("tc").count(), 1);
        assert_eq!(rows[1].children_named("tc").count(), 1);
        let grid: Vec<_> = table
            .child("tblGrid")
            .expect("a grid")
            .children_named("gridCol")
            .collect();
        assert_eq!(grid.len(), 1);
    }
    let titles: Vec<_> = [children[0], children[2]]
        .into_iter()
        .map(|table| {
            descendant_text(
                table
                    .children_named("tr")
                    .next()
                    .unwrap()
                    .children_named("tc")
                    .next()
                    .unwrap(),
                &xml,
            )
        })
        .collect();
    assert_eq!(titles, ["三、第一章", "四、国内外研究概况和水平"]);
    assert!(children[1].slice(&xml).contains("w:type=\"page\""));
}

#[test]
fn chapter_and_content_table_borders_match_the_sample() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    for table in [children[0], children[2]] {
        let borders = table
            .child("tblPr")
            .and_then(|properties| properties.child("tblBorders"))
            .expect("borders");
        for side in ["top", "left", "bottom", "right"] {
            let border = borders.child(side).expect("an outer side");
            assert!(border.slice(&xml).contains("w:sz=\"12\""), "{side}");
        }
        for side in ["insideH", "insideV"] {
            assert!(
                borders
                    .child(side)
                    .expect("an inner side")
                    .slice(&xml)
                    .contains("w:val=\"none\"")
            );
        }
        let title_borders = children[0]
            .children_named("tr")
            .next()
            .unwrap()
            .children_named("tc")
            .next()
            .unwrap()
            .child("tcPr")
            .and_then(|properties| properties.child("tcBorders"))
            .expect("title borders");
        assert!(
            title_borders
                .child("bottom")
                .unwrap()
                .slice(&xml)
                .contains("w:sz=\"8\"")
        );
    }
    // The content table, nested in the first chapter, uses the 0.5 pt border.
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap()
        .child("tbl")
        .expect("the nested content table");
    let borders = content
        .child("tblPr")
        .and_then(|properties| properties.child("tblBorders"))
        .expect("content borders");
    for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
        assert!(
            borders
                .child(side)
                .expect("a side")
                .slice(&xml)
                .contains("w:sz=\"4\""),
            "{side}"
        );
    }
    assert!(
        content
            .child("tblPr")
            .and_then(|properties| properties.child("jc"))
            .expect("centred")
            .slice(&xml)
            .contains("center")
    );
}

#[test]
fn headings_get_fonts_and_hierarchical_numbers() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let expected = [
        ("（一）二级", "楷体", false),
        ("1. 三级", "宋体", true),
        ("（1）四级", "宋体", true),
        ("1）五级", "宋体", false),
    ];
    for (text, font, bold) in expected {
        let paragraph = content
            .children_named("p")
            .find(|paragraph| paragraph.text(&xml).contains(text))
            .unwrap_or_else(|| panic!("missing {text}"));
        let run = paragraph.child("r").expect("a run");
        let properties = run.child("rPr").expect("run properties");
        let fonts = properties.child("rFonts").expect("fonts");
        assert!(
            fonts
                .slice(&xml)
                .contains(&format!("w:eastAsia=\"{font}\"")),
            "{text}"
        );
        assert!(
            properties
                .child("sz")
                .unwrap()
                .slice(&xml)
                .contains("w:val=\"24\"")
        );
        let is_bold = properties
            .child("b")
            .map(|bold| !bold.slice(&xml).contains("w:val=\"0\""))
            .unwrap_or(false);
        assert_eq!(is_bold, bold, "{text}");
        assert!(
            properties
                .child("i")
                .unwrap()
                .slice(&xml)
                .contains("w:val=\"0\"")
        );
        let indent = paragraph
            .child("pPr")
            .and_then(|properties| properties.child("ind"))
            .expect("an indent");
        assert!(
            indent.slice(&xml).contains("w:firstLineChars=\"200\""),
            "{text}"
        );
    }
}

#[test]
fn body_paragraphs_get_the_sample_typography() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let paragraph = content
        .children_named("p")
        .find(|paragraph| paragraph.text(&xml) == "正文。")
        .expect("the body paragraph");
    let properties = paragraph.child("pPr").expect("paragraph properties");
    assert!(properties.child("jc").unwrap().slice(&xml).contains("both"));
    assert!(
        properties
            .child("spacing")
            .unwrap()
            .slice(&xml)
            .contains("w:line=\"360\"")
    );
    let indent = properties.child("ind").expect("indent");
    assert!(indent.slice(&xml).contains("w:firstLine=\"480\""));
    assert!(indent.slice(&xml).contains("w:firstLineChars=\"200\""));
    let run_properties = paragraph
        .child("r")
        .unwrap()
        .child("rPr")
        .expect("run properties");
    assert!(
        run_properties
            .child("rFonts")
            .unwrap()
            .slice(&xml)
            .contains("w:eastAsia=\"宋体\"")
    );
    assert!(
        run_properties
            .child("rFonts")
            .unwrap()
            .slice(&xml)
            .contains("w:ascii=\"Times New Roman\"")
    );
    assert!(
        run_properties
            .child("sz")
            .unwrap()
            .slice(&xml)
            .contains("w:val=\"24\"")
    );
    assert!(
        run_properties.child("highlight").is_some(),
        "the yellow highlight survives"
    );
}

#[test]
fn display_equations_get_centre_and_right_tabs_and_numbers() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let paragraph = content
        .children_named("p")
        .find(|paragraph| paragraph.slice(&xml).contains("m:oMathPara"))
        .expect("the display equation");
    let tabs = paragraph
        .child("pPr")
        .and_then(|properties| properties.child("tabs"))
        .expect("tab stops");
    let stops: Vec<_> = tabs.children_named("tab").collect();
    assert_eq!(stops.len(), 2);
    assert!(stops[0].slice(&xml).contains("w:val=\"center\""));
    assert!(stops[0].slice(&xml).contains("w:pos=\"4156\""));
    assert!(stops[1].slice(&xml).contains("w:val=\"right\""));
    assert!(stops[1].slice(&xml).contains("w:pos=\"8312\""));
    assert!(paragraph.slice(&xml).contains("<w:tab/>"));
    assert_eq!(
        paragraph.slice(&xml).matches("<w:tab/>").count(),
        2,
        "one tab reaches the centre stop and one the right stop: {}",
        paragraph.slice(&xml)
    );
    assert!(
        paragraph.slice(&xml).contains("<w:r><w:rPr><w:rFonts"),
        "the visible number carries the body font: {}",
        paragraph.slice(&xml)
    );
    assert!(
        !paragraph.slice(&xml).contains("<w:r><w:rFonts"),
        "run properties are wrapped in w:rPr: {}",
        paragraph.slice(&xml)
    );
    assert!(
        paragraph.text(&xml).ends_with("(1)"),
        "{}",
        paragraph.text(&xml)
    );
    assert!(paragraph.slice(&xml).contains("MACROBUTTON MTPlaceRef"));
}

#[test]
fn captions_use_seq_fields_and_are_upright() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let text = root.text(&xml);
    assert!(text.contains("图 1 图示"), "{text}");
    assert!(text.contains("表 1 数据"), "{text}");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let paragraph = content
        .children_named("p")
        .find(|paragraph| paragraph.text(&xml).contains("图 1 图示"))
        .expect("the figure caption");
    let slice = paragraph.slice(&xml);
    assert!(slice.contains("SEQ 图"));
    assert!(slice.contains("\\* ARABIC"));
    assert_eq!(slice.matches("w:fldCharType=\"begin\"").count(), 1);
    assert_eq!(slice.matches("w:fldCharType=\"separate\"").count(), 1);
    assert_eq!(slice.matches("w:fldCharType=\"end\"").count(), 1);
    for run in paragraph.children_named("r") {
        let properties = run.child("rPr").expect("run properties");
        let italic = properties.child("i").expect("an italic flag");
        assert!(italic.slice(&xml).contains("w:val=\"0\""));
        assert!(
            properties
                .child("iCs")
                .expect("a complex-script italic flag")
                .slice(&xml)
                .contains("w:val=\"0\"")
        );
    }
}

#[test]
fn content_tables_are_bordered_centred_and_compact() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap()
        .child("tbl")
        .expect("the content table");
    let rows: Vec<_> = content.children_named("tr").collect();
    assert!(rows[0].child("trPr").unwrap().child("tblHeader").is_some());
    for (row_index, row) in rows.iter().enumerate() {
        for (column_index, cell) in row.children_named("tc").enumerate() {
            assert!(
                cell.child("tcPr")
                    .unwrap()
                    .child("vAlign")
                    .unwrap()
                    .slice(&xml)
                    .contains("center")
            );
            let paragraph = cell.child("p").expect("a cell paragraph");
            let alignment = if row_index == 0 || column_index != 1 {
                "center"
            } else {
                "left"
            };
            assert!(
                paragraph
                    .child("pPr")
                    .unwrap()
                    .child("jc")
                    .unwrap()
                    .slice(&xml)
                    .contains(alignment),
                "row {row_index} column {column_index}"
            );
            let run = paragraph.child("r").expect("a run");
            let run_properties = run.child("rPr").unwrap();
            assert!(
                run_properties
                    .child("sz")
                    .unwrap()
                    .slice(&xml)
                    .contains("w:val=\"21\"")
            );
            if row_index == 0 && column_index == 0 {
                assert!(
                    run_properties.child("b").is_some(),
                    "the header keeps its bold: {}",
                    paragraph.slice(&xml)
                );
            }
        }
    }
}

#[test]
fn bibliography_moves_into_the_named_chapter_and_hangs() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[2]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let text = content.text(&xml);
    assert!(text.contains("参考文献"), "{text}");
    let paragraph = content
        .children_named("p")
        .find(|paragraph| paragraph.text(&xml).contains("Doe, John."))
        .expect("the bibliography entry");
    assert!(paragraph.text(&xml).starts_with("[1] Doe, John."));
    assert!(!paragraph.slice(&xml).contains("<w:tab/>"));
    let indent = paragraph
        .child("pPr")
        .and_then(|properties| properties.child("ind"))
        .expect("the hanging indent");
    assert!(indent.slice(&xml).contains("w:left=\"480\""));
    assert!(indent.slice(&xml).contains("w:hanging=\"480\""));
    assert!(!indent.slice(&xml).contains("w:firstLine"));
    let same_run = content
        .children_named("p")
        .find(|paragraph| paragraph.text(&xml).contains("Same run."))
        .expect("the second bibliography entry");
    assert_eq!(same_run.text(&xml), "[2] Same run.");
    assert!(!same_run.slice(&xml).contains("<w:tab/>"));
}

#[test]
fn page_setup_footer_and_compatibility_are_written() {
    let (document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let section = root
        .child("body")
        .and_then(|body| body.child("sectPr"))
        .expect("section properties");
    let size = section.child("pgSz").expect("page size");
    assert!(size.slice(&xml).contains("w:w=\"11906\""));
    assert!(size.slice(&xml).contains("w:h=\"16838\""));
    let margins = section.child("pgMar").expect("margins");
    assert!(margins.slice(&xml).contains("w:top=\"1440\""));
    assert!(margins.slice(&xml).contains("w:left=\"1797\""));
    assert!(margins.slice(&xml).contains("w:right=\"1797\""));
    let footer = section
        .child("footerReference")
        .expect("a footer reference");
    let id = footer
        .slice(&xml)
        .split("r:id=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("a relationship id");
    let part = document
        .relationship_part(id)
        .expect("the relationship resolves");
    let bytes = document
        .part(&part)
        .expect("the part is there")
        .expect("readable");
    let text = String::from_utf8(bytes).expect("utf-8");
    assert!(text.contains("PAGE"), "{text}");
    let settings = document
        .part("word/settings.xml")
        .expect("settings")
        .expect("readable");
    let settings = String::from_utf8(settings).expect("utf-8");
    assert!(
        settings.contains("w:name=\"compatibilityMode\"") && settings.contains("w:val=\"15\""),
        "{settings}"
    );
    assert!(
        settings.find("compatibilityMode").unwrap() < settings.find("rsids").unwrap(),
        "compat sits where the schema expects it: {settings}"
    );
}

#[test]
fn a_missing_settings_part_is_created_with_the_compatibility_mode() {
    let preset = builtin("school-thesis").expect("built-in");
    let mut document =
        mt_docx::Document::open(&docx_without_settings(&document_body())).expect("opened");
    apply(&mut document, preset).expect("applied");
    let bytes = document.into_bytes().expect("written");
    let reopened = mt_docx::Document::open(&bytes).expect("reopened");
    let settings = reopened
        .part("word/settings.xml")
        .expect("settings were added")
        .expect("readable");
    let settings = String::from_utf8(settings).expect("utf-8");
    assert!(settings.contains("compatibilityMode"), "{settings}");
    assert!(settings.contains("w:val=\"15\""), "{settings}");
}

#[test]
fn a_document_without_a_chapter_is_rejected() {
    let preset = builtin("school-thesis").expect("built-in");
    let mut document = mt_docx::Document::open(&docx(
        "<w:body><w:p><w:r><w:t>没有标题</w:t></w:r></w:p></w:body>",
    ))
    .expect("opened");
    let error = apply(&mut document, preset).expect_err("rejected");
    assert!(error.to_string().contains("章标题"), "{error}");
}

#[test]
fn font_names_are_escaped_in_attributes() {
    let mut preset = builtin("school-thesis").expect("built-in").clone();
    preset.text.west = "A&B\"C".to_owned();
    let mut document = mt_docx::Document::open(&docx(&document_body())).expect("opened");
    apply(&mut document, &preset).expect("applied");
    let xml = document.document_xml().to_owned();
    assert!(xml.contains("w:ascii=\"A&amp;B&quot;C\""), "{xml}");
    xml::parse(&xml).expect("the document is still well formed");
}

#[test]
fn retained_properties_keep_the_schema_order() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let paragraph = content
        .children_named("p")
        .find(|paragraph| paragraph.text(&xml).contains("代码"))
        .expect("the list paragraph");
    let slice = paragraph.slice(&xml);
    let at = |needle: &str| {
        slice
            .find(needle)
            .unwrap_or_else(|| panic!("{needle}\n{slice}"))
    };
    assert!(at("numPr") < at("spacing"), "{slice}");
    assert!(at("numPr") < at("jc"), "{slice}");
    assert!(at("rStyle") < at("rFonts"), "{slice}");

    let section = root
        .child("body")
        .and_then(|body| body.child("sectPr"))
        .expect("section properties");
    let section = section.slice(&xml);
    assert!(
        section.find("footnotePr").unwrap() < section.find("pgSz").unwrap(),
        "{section}"
    );

    let table = content.child("tbl").expect("the content table");
    let table = table.child("tblPr").expect("table properties").slice(&xml);
    let at = |needle: &str| table.find(needle).unwrap();
    assert!(at("tblStyle") < at("tblW"));
    assert!(at("tblW") < at("jc"));
    assert!(at("jc") < at("tblBorders"));
    assert!(at("tblBorders") < at("tblLook"));
}

#[test]
fn compatibility_mode_is_updated_in_place() {
    let custom = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:settings {NAMESPACES}><w:compat><w:compatSetting w:name=\"compatibilityMode\" \
w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"14\"/></w:compat>\
<w:rsids></w:rsids></w:settings>"
    );
    let preset = builtin("school-thesis").expect("built-in");
    let mut document =
        mt_docx::Document::open(&docx_with_settings(&document_body(), &custom)).expect("opened");
    apply(&mut document, preset).expect("applied");
    let settings = document
        .part("word/settings.xml")
        .expect("settings")
        .expect("readable");
    let settings = String::from_utf8(settings).expect("utf-8");
    assert!(settings.contains("w:val=\"15\""), "{settings}");
    assert_eq!(
        settings.matches("compatibilityMode").count(),
        1,
        "{settings}"
    );
    assert!(
        settings.find("compatibilityMode").unwrap() < settings.find("rsids").unwrap(),
        "{settings}"
    );
}

#[test]
fn front_and_back_matter_survive() {
    let body = concat!(
        "<w:body>",
        "<w:p><w:pPr><w:pStyle w:val=\"AbstractTitle\"/></w:pPr><w:r><w:t>摘要</w:t></w:r></w:p>",
        "<w:p><w:pPr><w:pStyle w:val=\"Abstract\"/></w:pPr><w:r><w:t>摘要正文。</w:t></w:r></w:p>",
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>",
        "<w:p><w:pPr><w:pStyle w:val=\"FirstParagraph\"/></w:pPr><w:r><w:t>正文。</w:t></w:r></w:p>",
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>国内外研究概况和水平</w:t></w:r></w:p>",
        "<w:p><w:pPr><w:pStyle w:val=\"Bibliography\"/></w:pPr><w:r><w:t>[1] Doe.</w:t></w:r></w:p>",
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"2000\"/></w:tblGrid>",
        "<w:tr><w:tc><w:tcPr/><w:p><w:r><w:t>附录</w:t></w:r></w:p></w:tc></w:tr></w:tbl>",
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>致谢</w:t></w:r></w:p>",
        "<w:p><w:pPr><w:pStyle w:val=\"FirstParagraph\"/></w:pPr><w:r><w:t>感谢。</w:t></w:r></w:p>",
        "<w:sectPr><w:footnotePr><w:numRestart w:val=\"eachSect\"/></w:footnotePr>\
<w:pgSz w:w=\"12240\" w:h=\"15840\"/></w:sectPr>",
        "</w:body>"
    );
    let preset = builtin("school-thesis").expect("built-in");
    let mut document = mt_docx::Document::open(&docx(body)).expect("opened");
    apply(&mut document, preset).expect("applied");
    let xml = document.document_xml().to_owned();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let text = root.text(&xml);
    assert!(text.contains("摘要正文。"), "{text}");
    assert!(text.contains("附录"), "{text}");
    assert!(text.contains("感谢。"), "{text}");
    assert!(text.contains("五、致谢"), "{text}");
    assert_eq!(
        children[0].name, "p",
        "the abstract comes before the first table"
    );
    let table_titles: Vec<_> = children
        .iter()
        .filter(|child| child.name == "tbl")
        .filter(|table| table.children_named("tr").count() == 2)
        .filter_map(|table| {
            table
                .children_named("tr")
                .next()
                .and_then(|row| row.children_named("tc").next())
                .map(|cell| cell.text(&xml))
        })
        .collect();
    assert_eq!(
        table_titles,
        ["三、第一章", "四、国内外研究概况和水平", "五、致谢"]
    );
    let appendix = children
        .iter()
        .position(|child| child.name == "tbl" && child.text(&xml).contains("附录"))
        .expect("the appendix table");
    let thanks = children
        .iter()
        .position(|child| child.name == "tbl" && child.text(&xml).contains("五、致谢"))
        .expect("the thanks chapter");
    assert!(appendix < thanks, "back matter stays before its chapter");
}

#[test]
fn empty_paragraphs_are_expanded_before_properties_are_added() {
    let (_document, xml) = laid_out();
    assert!(!xml.contains("<w:p/><w:pPr"), "{xml}");
    assert!(!xml.contains("<w:p /><w:pPr"), "{xml}");
    xml::parse(&xml).expect("the document is well formed");
}

#[test]
fn headings_and_captions_keep_inline_math() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let heading = content
        .children_named("p")
        .find(|paragraph| paragraph.text(&xml).contains("矩阵"))
        .expect("the heading with a formula");
    assert!(heading.slice(&xml).contains("<m:oMath>"), "{xml}");
    assert!(heading.text(&xml).starts_with("（二）矩阵"));
    assert!(heading.text(&xml).contains("的性质"));

    let caption = content
        .children_named("p")
        .find(|paragraph| {
            paragraph.text(&xml).starts_with("图 2") && paragraph.slice(&xml).contains("<m:oMath>")
        })
        .expect("the caption with a formula");
    assert!(caption.slice(&xml).contains("<m:oMath>"), "{xml}");
    assert!(caption.text(&xml).starts_with("图 2 带"));
    assert!(caption.text(&xml).contains("的图"));
}

#[test]
fn a_numbered_chapter_title_is_not_numbered_twice() {
    let body = concat!(
        "<w:body>",
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>三、研究现状</w:t></w:r></w:p>",
        "<w:p><w:pPr><w:pStyle w:val=\"FirstParagraph\"/></w:pPr><w:r><w:t>正文。</w:t></w:r></w:p>",
        "<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/></w:sectPr>",
        "</w:body>"
    );
    let preset = builtin("school-thesis").expect("built-in");
    let mut document = mt_docx::Document::open(&docx(body)).expect("opened");
    apply(&mut document, preset).expect("applied");
    let xml = document.document_xml().to_owned();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let title = children[0]
        .children_named("tr")
        .next()
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    assert_eq!(title.text(&xml), "三、研究现状");
}

#[test]
fn existing_heading_numbers_are_stripped_without_touching_math() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let math_first = content
        .children_named("p")
        .find(|paragraph| paragraph.text(&xml).contains("引言"))
        .expect("the heading that starts with a formula");
    assert_eq!(math_first.text(&xml), "1. 引言");
    assert!(math_first.slice(&xml).contains("<m:oMath>"), "{xml}");

    let numbered = content
        .children_named("p")
        .find(|paragraph| paragraph.text(&xml).contains("已编号"))
        .expect("the heading with an existing number");
    assert_eq!(numbered.text(&xml), "（三）已编号");
}

#[test]
fn body_runs_keep_bold_italic_and_color() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let paragraph = content
        .children_named("p")
        .find(|paragraph| paragraph.text(&xml) == "强调")
        .expect("the emphasised paragraph");
    let properties = paragraph
        .child("r")
        .unwrap()
        .child("rPr")
        .expect("run properties");
    assert!(properties.child("b").is_some(), "{}", paragraph.slice(&xml));
    assert!(properties.child("i").is_some(), "{}", paragraph.slice(&xml));
    assert!(
        properties
            .child("color")
            .unwrap()
            .slice(&xml)
            .contains("FF0000")
    );
    assert!(properties.child("rFonts").is_some());
    assert!(properties.child("sz").is_some());
}

#[test]
fn chapter_titles_keep_content_style_and_bookmarks() {
    let body = concat!(
        "<w:body>",
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr>",
        "<w:bookmarkStart w:id=\"1\" w:name=\"c1\"/>",
        "<m:oMath><m:r><m:t>H</m:t></m:r></m:oMath>",
        "<w:r><w:t>控制</w:t></w:r>",
        "<w:bookmarkEnd w:id=\"1\"/></w:p>",
        "<w:p><w:pPr><w:pStyle w:val=\"FirstParagraph\"/></w:pPr><w:r><w:t>正文。</w:t></w:r></w:p>",
        "<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/></w:sectPr>",
        "</w:body>"
    );
    let preset = builtin("school-thesis").expect("built-in");
    let mut document = mt_docx::Document::open(&docx(body)).expect("opened");
    apply(&mut document, preset).expect("applied");
    let xml = document.document_xml().to_owned();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let title = children[0]
        .children_named("tr")
        .next()
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let slice = title.slice(&xml);
    assert!(slice.contains("w:pStyle w:val=\"Heading1\""), "{slice}");
    assert!(slice.contains("<m:oMath>"), "{slice}");
    assert!(slice.contains("w:bookmarkStart"), "{slice}");
    assert!(slice.contains("w:bookmarkEnd"), "{slice}");
    assert_eq!(title.text(&xml), "三、控制");
}

#[test]
fn hyperlink_runs_get_the_body_typography() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    let paragraph = content
        .children_named("p")
        .find(|paragraph| paragraph.text(&xml) == "链接")
        .expect("the hyperlink paragraph");
    let run = paragraph
        .child("hyperlink")
        .and_then(|link| link.child("r"))
        .expect("a run inside the hyperlink");
    let properties = run.child("rPr").expect("run properties");
    assert!(
        properties
            .child("rFonts")
            .unwrap()
            .slice(&xml)
            .contains("w:eastAsia=\"宋体\"")
    );
    assert!(
        properties
            .child("sz")
            .unwrap()
            .slice(&xml)
            .contains("w:val=\"24\"")
    );
}

#[test]
fn a_chapter_ending_with_a_table_gets_a_trailing_paragraph() {
    let body = concat!(
        "<w:body>",
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>",
        "<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w=\"2000\"/></w:tblGrid>",
        "<w:tr><w:tc><w:tcPr/><w:p><w:r><w:t>表</w:t></w:r></w:p></w:tc></w:tr></w:tbl>",
        "<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/></w:sectPr>",
        "</w:body>"
    );
    let preset = builtin("school-thesis").expect("built-in");
    let mut document = mt_docx::Document::open(&docx(body)).expect("opened");
    apply(&mut document, preset).expect("applied");
    let xml = document.document_xml().to_owned();
    let root = xml::parse(&xml).expect("a document");
    let children = body_children(&root);
    let content = children[0]
        .children_named("tr")
        .nth(1)
        .unwrap()
        .children_named("tc")
        .next()
        .unwrap();
    assert_eq!(
        content.children.last().map(|child| child.name.as_str()),
        Some("p"),
        "a cell cannot end with a table"
    );
}

// ------------------------------------------------------------------ native equation numbering

/// Two chapters with one display equation each, plus a marker referring to a labeled equation.
fn numbered_body() -> String {
    let marker = mt_docx_layout::reference_marker("eq:one");
    format!(
        "<w:body>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:p><w:r><w:t xml:space=\"preserve\">见 {marker} 式。</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第二章</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>b</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:sectPr/>\
</w:body>"
    )
}

fn laid_out_with(
    preset: &mt_docx_layout::DocumentPreset,
    body: &str,
    equations: &[mt_docx_layout::EquationSpec],
) -> (mt_docx::Document, String) {
    let mut document = mt_docx::Document::open(&docx(body)).expect("opened");
    mt_docx_layout::apply_with_equations(&mut document, preset, equations)
        .expect("equations numbered");
    let bytes = document.into_bytes().expect("written");
    let document = mt_docx::Document::open(&bytes).expect("reopened");
    let xml = document.document_xml().to_owned();
    (document, xml)
}

/// The equation paragraphs of a laid-out document, in document order.
fn equation_paragraphs<'a>(root: &'a Element, xml: &'a str) -> Vec<&'a Element> {
    let mut paragraphs = Vec::new();
    let mut all = Vec::new();
    root.descendants("w", "p", &mut all);
    for paragraph in all {
        if paragraph.slice(xml).contains("m:oMathPara") {
            paragraphs.push(paragraph);
        }
    }
    paragraphs
}

fn preset_with(
    numbering: mt_docx_layout::preset::EquationNumbering,
    start: usize,
) -> mt_docx_layout::DocumentPreset {
    let mut preset = builtin("school-thesis").expect("built-in").clone();
    preset.equation.numbering = numbering;
    preset.equation.start = start;
    preset
}

#[test]
fn display_equations_carry_native_numbering_fields() {
    let (_document, xml) = laid_out();
    let root = xml::parse(&xml).expect("a document");
    let paragraph = equation_paragraphs(&root, &xml)
        .into_iter()
        .next()
        .expect("the display equation");
    let slice = paragraph.slice(&xml);
    assert!(slice.contains("MACROBUTTON MTPlaceRef"), "{slice}");
    assert!(slice.contains("SEQ MTEqn"), "{slice}");
    assert!(slice.contains("ZEqnNum100000"), "{slice}");
    assert!(slice.contains("w:bookmarkStart"), "{slice}");
}

#[test]
fn layout_bookmarks_wrap_inside_math_types_range() {
    let preset = preset_with(mt_docx_layout::preset::EquationNumbering::Plain, 1);
    let body = "<w:body>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>\
<w:p><w:bookmarkStart w:id=\"3\" w:name=\"ZEqnNum999999\"/><w:bookmarkEnd w:id=\"3\"/></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:sectPr/>\
</w:body>";
    let (_document, xml) = laid_out_with(&preset, body, &[]);
    assert!(xml.contains("ZEqnNum100000"), "{xml}");
    assert!(
        !xml.contains("ZEqnNum1000000"),
        "the number wraps instead of growing a seventh digit: {xml}"
    );
}

#[test]
fn chapter_numbering_restarts_at_each_chapter() {
    let preset = preset_with(mt_docx_layout::preset::EquationNumbering::Chapter, 1);
    let (_document, xml) = laid_out_with(&preset, &numbered_body(), &[]);
    let root = xml::parse(&xml).expect("a document");
    let equations = equation_paragraphs(&root, &xml);
    assert_eq!(equations.len(), 2);
    assert!(xml.contains(" SEQ MTChap \\r 3 "), "{xml}");
    assert!(equations[0].slice(&xml).contains("ZEqnNum100000"));
    assert!(
        equations[0].text(&xml).contains("(3.1)"),
        "{}",
        equations[0].text(&xml)
    );
    assert!(xml.contains(" SEQ MTChap \\r 4 "), "{xml}");
    assert!(equations[1].slice(&xml).contains("ZEqnNum100001"));
    assert!(
        equations[1].text(&xml).contains("(4.1)"),
        "{}",
        equations[1].text(&xml)
    );
    assert!(
        xml.contains("<w:pPr><w:rPr><w:vanish/></w:rPr></w:pPr>"),
        "hidden break marks"
    );
}

#[test]
fn each_chapter_carries_mathtypes_own_equation_section() {
    let preset = preset_with(mt_docx_layout::preset::EquationNumbering::Chapter, 1);
    let (_document, xml) = laid_out_with(&preset, &numbered_body(), &[]);
    assert_eq!(
        xml.matches("MACROBUTTON MTEditEquationSection2").count(),
        2,
        "one section per chapter"
    );
    assert!(xml.contains("SEQ MTChap \\r 3 \\h"), "{xml}");
    assert!(
        xml.contains("SEQ MTSec \\r 3 \\h"),
        "the chapter number also feeds MathType's section counter: {xml}"
    );
    assert!(xml.contains("SEQ MTChap \\r 4 \\h"), "{xml}");
    assert!(xml.contains("SEQ MTSec \\r 4 \\h"), "{xml}");
    assert!(xml.contains("SEQ MTEqn \\r 0 \\h"), "{xml}");
    assert!(
        xml.contains("w:rStyle w:val=\"MTEquationSection\""),
        "the section runs are hidden by MathType's own style: {xml}"
    );
}

#[test]
fn section_breaks_carry_the_chapter_as_well() {
    let preset = preset_with(mt_docx_layout::preset::EquationNumbering::Section, 1);
    let body = "<w:body>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading2\"/></w:pPr><w:r><w:t>第一节</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>b</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:sectPr/>\
</w:body>";
    let (_document, xml) = laid_out_with(&preset, body, &[]);
    assert!(xml.contains("SEQ MTChap \\r 3 \\h"), "{xml}");
    assert!(xml.contains("SEQ MTSec \\r 0 \\h"), "{xml}");
    assert!(xml.contains("SEQ MTSec \\r 1 \\h"), "{xml}");
    assert!(
        xml.matches("MACROBUTTON MTEditEquationSection2").count() == 2,
        "the chapter break and the heading-two break: {xml}"
    );
}

#[test]
fn a_pandoc_document_gains_mathtypes_equation_section_style() {
    let preset = preset_with(mt_docx_layout::preset::EquationNumbering::Chapter, 1);
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
</w:styles>";
    let mut document =
        mt_docx::Document::open(&docx_with_styles(&numbered_body(), styles)).expect("opened");
    mt_docx_layout::apply_with_equations(&mut document, &preset, &[]).expect("applied");
    let bytes = document.into_bytes().expect("written");
    let document = mt_docx::Document::open(&bytes).expect("reopened");
    let styles = String::from_utf8(
        document
            .part("word/styles.xml")
            .expect("a style table")
            .expect("read"),
    )
    .expect("utf-8");
    assert_eq!(
        styles.matches("w:styleId=\"MTEquationSection\"").count(),
        1,
        "{styles}"
    );
    assert!(styles.contains("<w:vanish/>"), "{styles}");
}

/// The style table a preset lays out, read back from the written document.
fn styles_after_layout(styles: &str) -> String {
    let preset = preset_with(mt_docx_layout::preset::EquationNumbering::Chapter, 1);
    let mut document =
        mt_docx::Document::open(&docx_with_styles(&numbered_body(), styles)).expect("opened");
    mt_docx_layout::apply_with_equations(&mut document, &preset, &[]).expect("applied");
    let bytes = document.into_bytes().expect("written");
    let document = mt_docx::Document::open(&bytes).expect("reopened");
    String::from_utf8(
        document
            .part("word/styles.xml")
            .expect("a style table")
            .expect("read"),
    )
    .expect("utf-8")
}

#[test]
fn preset_fonts_replace_the_theme_defaults() {
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" \
xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" \
xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\" mc:Ignorable=\"w14 w15\">\
<w:docDefaults><w:rPrDefault><w:rPr>\
<w:rFonts w:asciiTheme=\"minorHAnsi\" w:eastAsiaTheme=\"minorEastAsia\" \
w:hAnsiTheme=\"minorHAnsi\" w:cstheme=\"minorBidi\"/>\
<w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/><w:lang w:val=\"en-US\"/>\
</w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults>\
<w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
</w:styles>";
    let styles = styles_after_layout(styles);
    assert!(
        styles.contains("xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\""),
        "{styles}"
    );
    assert!(
        styles.contains("xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\""),
        "{styles}"
    );
    assert!(styles.contains("mc:Ignorable=\"w14 w15\""), "{styles}");
    let root = xml::parse(&styles).expect("a style table");
    let defaults = root.child("docDefaults").expect("document defaults");
    assert_eq!(
        styles.matches("<w:docDefaults>").count(),
        1,
        "no second defaults block: {styles}"
    );
    let properties = defaults
        .child("rPrDefault")
        .and_then(|default| default.child("rPr"))
        .expect("default run properties");
    let fonts = properties.child("rFonts").expect("fonts");
    let fonts = fonts.slice(&styles);
    assert!(fonts.contains("w:ascii=\"Times New Roman\""), "{fonts}");
    assert!(fonts.contains("w:hAnsi=\"Times New Roman\""), "{fonts}");
    assert!(fonts.contains("w:cs=\"Times New Roman\""), "{fonts}");
    assert!(fonts.contains("w:eastAsia=\"宋体\""), "{fonts}");
    assert!(!fonts.contains("Theme"), "theme fonts are gone: {fonts}");
    assert!(!fonts.contains("minorHAnsi"), "{fonts}");
    assert!(
        properties
            .child("sz")
            .expect("size")
            .slice(&styles)
            .contains("w:val=\"24\""),
        "{styles}"
    );
    assert!(
        properties
            .child("szCs")
            .expect("complex script size")
            .slice(&styles)
            .contains("w:val=\"24\""),
        "{styles}"
    );
    assert!(
        properties
            .child("lang")
            .expect("other properties stay")
            .slice(&styles)
            .contains("w:val=\"en-US\""),
        "{styles}"
    );
}

#[test]
fn a_style_table_without_defaults_gains_them_first() {
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
</w:styles>";
    let styles = styles_after_layout(styles);
    let root = xml::parse(&styles).expect("a style table");
    let defaults = root.child("docDefaults").expect("document defaults");
    assert_eq!(
        root.children.first().map(|child| child.name.as_str()),
        Some("docDefaults"),
        "defaults come before every style: {styles}"
    );
    assert_eq!(root.children_named("docDefaults").count(), 1, "{styles}");
    let properties = defaults
        .child("rPrDefault")
        .and_then(|default| default.child("rPr"))
        .expect("default run properties");
    let fonts = properties.child("rFonts").expect("fonts").slice(&styles);
    assert!(fonts.contains("w:ascii=\"Times New Roman\""), "{fonts}");
    assert!(fonts.contains("w:eastAsia=\"宋体\""), "{fonts}");
}

#[test]
fn defaults_without_a_run_properties_block_gain_one() {
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:docDefaults><w:pPrDefault/></w:docDefaults>\
<w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
</w:styles>";
    let styles = styles_after_layout(styles);
    let root = xml::parse(&styles).expect("a style table");
    let defaults = root.child("docDefaults").expect("document defaults");
    assert_eq!(
        defaults.children.first().map(|child| child.name.as_str()),
        Some("rPrDefault"),
        "run properties come before paragraph properties: {styles}"
    );
    let properties = defaults
        .child("rPrDefault")
        .and_then(|default| default.child("rPr"))
        .expect("default run properties");
    assert!(
        properties
            .child("rFonts")
            .expect("fonts")
            .slice(&styles)
            .contains("w:eastAsia=\"宋体\""),
        "{styles}"
    );
    assert!(
        defaults.child("pPrDefault").is_some(),
        "the paragraph defaults stay: {styles}"
    );
}

#[test]
fn a_run_properties_block_without_properties_gains_them() {
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:docDefaults><w:rPrDefault></w:rPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
</w:styles>";
    let styles = styles_after_layout(styles);
    let root = xml::parse(&styles).expect("a style table");
    let properties = root
        .child("docDefaults")
        .and_then(|defaults| defaults.child("rPrDefault"))
        .and_then(|default| default.child("rPr"))
        .expect("default run properties");
    assert!(
        properties
            .child("rFonts")
            .expect("fonts")
            .slice(&styles)
            .contains("w:ascii=\"Times New Roman\""),
        "{styles}"
    );
    assert!(
        properties
            .child("sz")
            .expect("size")
            .slice(&styles)
            .contains("w:val=\"24\""),
        "{styles}"
    );
}

#[test]
fn an_empty_defaults_element_is_opened_for_the_fonts() {
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:docDefaults/>\
<w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
</w:styles>";
    let styles = styles_after_layout(styles);
    assert!(!styles.contains("<w:docDefaults/>"), "{styles}");
    let root = xml::parse(&styles).expect("a style table");
    let defaults = root.child("docDefaults").expect("document defaults");
    assert_eq!(
        defaults.children.first().map(|child| child.name.as_str()),
        Some("rPrDefault"),
        "{styles}"
    );
    let properties = defaults
        .child("rPrDefault")
        .and_then(|default| default.child("rPr"))
        .expect("default run properties");
    assert!(
        properties
            .child("rFonts")
            .expect("fonts")
            .slice(&styles)
            .contains("w:eastAsia=\"宋体\""),
        "{styles}"
    );
}

#[test]
fn section_numbering_resets_at_each_heading_two() {
    let preset = preset_with(mt_docx_layout::preset::EquationNumbering::Section, 1);
    let body = "<w:body>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading2\"/></w:pPr><w:r><w:t>第一节</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>b</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading2\"/></w:pPr><w:r><w:t>第二节</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>c</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:sectPr/>\
</w:body>";
    let (_document, xml) = laid_out_with(&preset, body, &[]);
    let root = xml::parse(&xml).expect("a document");
    let equations = equation_paragraphs(&root, &xml);
    assert_eq!(equations.len(), 3);
    let texts: Vec<_> = equations
        .iter()
        .map(|paragraph| paragraph.text(&xml))
        .collect();
    assert!(texts[0].contains("(3.0.1)"), "{}", texts[0]);
    assert!(texts[1].contains("(3.1.1)"), "{}", texts[1]);
    assert!(texts[2].contains("(3.2.1)"), "{}", texts[2]);
    assert!(xml.contains(" SEQ MTSec \\r 1 "), "{xml}");
    assert!(xml.contains(" SEQ MTSec \\r 2 "), "{xml}");
}

#[test]
fn an_explicit_tag_stays_literal_and_does_not_advance_the_counter() {
    let body = "<w:body>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>b</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:sectPr/>\
</w:body>";
    let tagged = mt_docx_layout::EquationSpec {
        numbered: true,
        tag: Some("5".to_owned()),
        label: Some("eq:tag".to_owned()),
    };
    let automatic = mt_docx_layout::EquationSpec {
        numbered: true,
        tag: None,
        label: None,
    };
    let preset = builtin("school-thesis").expect("built-in");
    let (_document, xml) = laid_out_with(preset, body, &[tagged, automatic]);
    let root = xml::parse(&xml).expect("a document");
    let equations = equation_paragraphs(&root, &xml);
    assert_eq!(
        equations[0].text(&xml),
        "(5)",
        "{}",
        equations[0].text(&xml)
    );
    assert!(
        !equations[0].slice(&xml).contains("MACROBUTTON"),
        "{}",
        equations[0].slice(&xml)
    );
    assert!(equations[0].slice(&xml).contains("ZEqnNum100000"));
    assert!(
        equations[1].text(&xml).ends_with("(1)"),
        "{}",
        equations[1].text(&xml)
    );
    assert!(equations[1].slice(&xml).contains("ZEqnNum100001"));
}

#[test]
fn unnumbered_equations_keep_their_centre_and_get_no_number() {
    let body = "<w:body>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:sectPr/>\
</w:body>";
    let spec = mt_docx_layout::EquationSpec {
        numbered: false,
        tag: None,
        label: Some("eq:star".to_owned()),
    };
    let preset = builtin("school-thesis").expect("built-in");
    let (_document, xml) = laid_out_with(preset, body, &[spec]);
    let root = xml::parse(&xml).expect("a document");
    let paragraph = equation_paragraphs(&root, &xml)
        .into_iter()
        .next()
        .expect("the display equation");
    let slice = paragraph.slice(&xml);
    assert!(!slice.contains("MACROBUTTON"), "{slice}");
    assert!(!slice.contains("ZEqnNum"), "{slice}");
    assert!(!slice.contains("<w:tabs>"), "{slice}");
    assert!(paragraph.text(&xml).is_empty(), "{}", paragraph.text(&xml));
}

#[test]
fn a_reference_marker_becomes_a_ref_field_to_the_number() {
    let spec = mt_docx_layout::EquationSpec {
        numbered: true,
        tag: None,
        label: Some("eq:one".to_owned()),
    };
    let preset = builtin("school-thesis").expect("built-in");
    let (_document, xml) = laid_out_with(preset, &numbered_body(), &[spec]);
    let root = xml::parse(&xml).expect("a document");
    let mut paragraphs = Vec::new();
    root.descendants("w", "p", &mut paragraphs);
    let reference = paragraphs
        .into_iter()
        .find(|paragraph| paragraph.text(&xml).contains("见"))
        .expect("the paragraph holding the reference");
    let slice = reference.slice(&xml);
    assert!(slice.contains("REF ZEqnNum100000 \\h"), "{slice}");
    assert!(!slice.contains("[[MTREF:"), "{slice}");
    assert_eq!(reference.text(&xml), "见 (1) 式。");
}

#[test]
fn a_plain_start_value_moves_the_first_number() {
    let preset = preset_with(mt_docx_layout::preset::EquationNumbering::Plain, 3);
    let (_document, xml) = laid_out_with(&preset, &numbered_body(), &[]);
    let root = xml::parse(&xml).expect("a document");
    let equations = equation_paragraphs(&root, &xml);
    assert!(
        equations[0].text(&xml).contains("(3)"),
        "{}",
        equations[0].text(&xml)
    );
    assert!(
        equations[1].text(&xml).contains("(4)"),
        "{}",
        equations[1].text(&xml)
    );
    assert!(xml.contains(" SEQ MTEqn \\r 2 "), "{xml}");
}

#[test]
fn a_starred_equation_keeps_an_explicit_tag() {
    let body = "<w:body>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:sectPr/>\
</w:body>";
    let spec = mt_docx_layout::EquationSpec {
        numbered: false,
        tag: Some("A".to_owned()),
        label: Some("eq:star".to_owned()),
    };
    let preset = builtin("school-thesis").expect("built-in");
    let (_document, xml) = laid_out_with(preset, body, &[spec]);
    let root = xml::parse(&xml).expect("a document");
    let paragraph = equation_paragraphs(&root, &xml)
        .into_iter()
        .next()
        .expect("the display equation");
    assert_eq!(paragraph.text(&xml), "(A)", "{}", paragraph.text(&xml));
    assert!(paragraph.slice(&xml).contains("ZEqnNum100000"));
    assert!(!paragraph.slice(&xml).contains("MACROBUTTON"));
}

#[test]
fn a_reference_to_unnumbered_front_matter_falls_back_to_its_label() {
    let front = mt_docx_layout::reference_marker("eq:front");
    let main = mt_docx_layout::reference_marker("eq:main");
    let body = format!(
        "<w:body>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:p><w:r><w:t xml:space=\"preserve\">见 {front} 与 {main}。</w:t></w:r></w:p>\
<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>第一章</w:t></w:r></w:p>\
<w:p><m:oMathPara><m:oMath><m:r><m:t>b</m:t></m:r></m:oMath></m:oMathPara></w:p>\
<w:sectPr/>\
</w:body>"
    );
    let specs = [
        mt_docx_layout::EquationSpec {
            numbered: true,
            tag: None,
            label: Some("eq:front".to_owned()),
        },
        mt_docx_layout::EquationSpec {
            numbered: true,
            tag: None,
            label: Some("eq:main".to_owned()),
        },
    ];
    let preset = preset_with(mt_docx_layout::preset::EquationNumbering::Chapter, 1);
    let (_document, xml) = laid_out_with(&preset, &body, &specs);
    let root = xml::parse(&xml).expect("a document");
    let mut paragraphs = Vec::new();
    root.descendants("w", "p", &mut paragraphs);
    let reference = paragraphs
        .into_iter()
        .find(|paragraph| paragraph.text(&xml).contains("见"))
        .expect("the paragraph holding the references");
    assert_eq!(reference.text(&xml), "见 [eq:front] 与 (3.1)。");
    assert!(reference.slice(&xml).contains(" REF ZEqnNum100000 \\h "));
    assert!(
        !reference.slice(&xml).contains("[[MTREF:"),
        "{}",
        reference.slice(&xml)
    );
}
