//! Field spelling, document round-trip, and persistence coverage for #11.

use std::io::Write;

use crate::*;
use mt_core::Math;
use mt_docx::{Document, Position};
use quick_xml::Reader;

// ------------------------------------------------------------------ fixtures

/// The LaTeX sources of the fixture's equations; five of them.
fn sources() -> Vec<&'static str> {
    vec!["x^2", "\\frac{a}{b}", "\\sqrt{2}", "e^{i\\pi}+1", "a+b"]
}

fn math(source: &str) -> Math {
    mt_tex::parse(source).unwrap()
}

/// Builds a .docx container holding `count` Office Math paragraphs.
fn fixture(count: usize) -> Vec<u8> {
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><w:body>",
    );
    for source in sources().into_iter().take(count) {
        xml.push_str("<w:p>");
        xml.push_str(&mt_omml::write(&math(source)).value);
        xml.push_str("</w:p>");
    }
    xml.push_str("</w:body></w:document>");
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    writer.start_file("word/document.xml", options).unwrap();
    writer.write_all(xml.as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

/// The same container with a style table.
fn fixture_with_styles(styles: &str) -> Vec<u8> {
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;
    let document = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><w:body><w:p/></w:body></w:document>";
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    writer.start_file("word/document.xml", options).unwrap();
    writer.write_all(document.as_bytes()).unwrap();
    writer.start_file("word/styles.xml", options).unwrap();
    writer.write_all(styles.as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

/// The character data of every `w:t` in a fragment, in document order.
fn text_of(fragment: &str) -> String {
    let wrapped = format!(
        "<root xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{fragment}</root>"
    );
    let mut reader = Reader::from_str(&wrapped);
    reader.config_mut().check_end_names = true;
    let mut out = String::new();
    let mut in_text = false;
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(quick_xml::events::Event::Start(element)) => {
                in_text = element.local_name().as_ref() == "t";
            }
            Ok(quick_xml::events::Event::End(element)) => {
                if element.local_name().as_ref() == "t" {
                    in_text = false;
                }
            }
            Ok(quick_xml::events::Event::Text(text)) if in_text => {
                out.push_str(&text.xml10_content());
            }
            Ok(_) => {}
            Err(error) => panic!("fragment is not well-formed: {error}: {fragment}"),
        }
    }
    out
}

/// Re-parses a fragment as XML: names must balance and entities resolve.
fn well_formed(fragment: &str) {
    let wrapped = format!(
        "<root xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">{fragment}</root>"
    );
    let mut reader = Reader::from_str(&wrapped);
    reader.config_mut().check_end_names = true;
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(_) => {}
            Err(error) => panic!("fragment is not well-formed: {error}: {fragment}"),
        }
    }
}

/// The document re-opened from its own bytes: the "close and reopen" of the issue, with the
/// save/load of the container standing in for the host application.
fn reopened(document: Document) -> Document {
    Document::open(&document.into_bytes().unwrap()).unwrap()
}

/// The byte range of the numbered field carrying `bookmark`: its opening field character
/// through the matching close.
fn field_span(xml: &str, bookmark: &str) -> std::ops::Range<usize> {
    let tag = xml
        .find(&format!("w:name=\"{bookmark}\""))
        .expect("the bookmark is in the document");
    let instr = xml[..tag]
        .rfind(" MACROBUTTON MTPlaceRef ")
        .expect("the bookmark sits in a numbering field");
    let start = xml[..instr]
        .rfind("<w:fldChar w:fldCharType=\"begin\"/>")
        .expect("the field opens before its instruction");
    let mut depth = 0usize;
    let mut at = start;
    while let Some(relative) = xml[at..].find("w:fldCharType=\"") {
        let kind = at + relative + "w:fldCharType=\"".len();
        if xml[kind..].starts_with("begin") {
            depth += 1;
        } else if xml[kind..].starts_with("end") {
            depth -= 1;
        }
        let close = xml[kind..].find("\"/>").expect("a closed field character") + kind + 3;
        if depth == 0 {
            return start..close;
        }
        at = close;
    }
    panic!("the field never closes");
}

// ------------------------------------------------------------------ field XML

#[test]
fn plain_numbering_is_one_arabic_seq_inside_the_macrobutton() {
    let runs = numbering_field_runs(NumberStyle::Plain);
    assert!(
        runs.contains(" MACROBUTTON MTPlaceRef "),
        "the wrapper: {runs}"
    );
    assert!(runs.contains(" SEQ MTEqn \\h "), "the hidden index: {runs}");
    assert!(
        runs.contains(" SEQ MTEqn \\c \\* ARABIC "),
        "the visible number repeats the hidden index: {runs}"
    );
    assert!(!runs.contains("MTChap") && !runs.contains("MTSec"));
    well_formed(&runs);
}

#[test]
fn chapter_numbering_reads_the_chapter_counter_without_incrementing() {
    let runs = numbering_field_runs(NumberStyle::Chapter);
    assert!(runs.contains(" SEQ MTChap \\c \\* ARABIC "), "{runs}");
    assert!(runs.contains(" SEQ MTEqn \\c \\* ARABIC "), "{runs}");
    assert!(!runs.contains("MTSec"));
    well_formed(&runs);
}

#[test]
fn section_numbering_is_the_full_triple_of_the_issue() {
    let runs = numbering_field_runs(NumberStyle::Section);
    assert!(runs.contains(" SEQ MTChap \\c \\* ARABIC "), "{runs}");
    assert!(runs.contains(" SEQ MTSec \\c \\* ARABIC "), "{runs}");
    let equation = runs.matches(" SEQ MTEqn ").count();
    assert_eq!(
        equation, 2,
        "the hidden index and the visible number: {runs}"
    );
    well_formed(&runs);
}

#[test]
fn paragraph_numbering_restarts_at_heading_one() {
    let runs = numbering_field_runs(NumberStyle::Paragraph);
    assert!(runs.contains(" SEQ MTEqn \\s 1 \\h "), "{runs}");
    assert!(runs.contains(" SEQ MTEqn \\c \\* ARABIC "), "{runs}");
    well_formed(&runs);
}

#[test]
fn the_simple_spelling_covers_single_seq_styles_only() {
    let plain = numbering_field_simple(NumberStyle::Plain).unwrap();
    assert!(
        plain.starts_with("<w:fldSimple w:instr=\" SEQ MTEqn \\* ARABIC \">"),
        "{plain}"
    );
    assert!(plain.contains("(1)"));
    well_formed(&plain);
    let paragraph = numbering_field_simple(NumberStyle::Paragraph).unwrap();
    assert!(paragraph.contains(" SEQ MTEqn \\s 1 \\* ARABIC "));
    assert!(numbering_field_simple(NumberStyle::Chapter).is_none());
    assert!(numbering_field_simple(NumberStyle::Section).is_none());
}

#[test]
fn both_sides_place_the_number_against_the_tab() {
    let equation = "<m:oMath xmlns:m=\"urn:m\"/>";
    let right = numbered_inline(
        equation,
        NumberStyle::Plain,
        Side::Right,
        "ZEqnNum100000",
        1,
    );
    let first_tab = right.find("<w:tab/>").unwrap();
    let equation_at = right.find(equation).unwrap();
    let second_tab = equation_at + right[equation_at..].find("<w:tab/>").unwrap();
    let number = right.find("MACROBUTTON").unwrap();
    assert!(
        first_tab < equation_at,
        "right side: a tab leads the equation to the center stop: {right}"
    );
    assert!(
        equation_at < second_tab && second_tab < number,
        "right side: the second tab comes between equation and number: {right}"
    );
    let left = numbered_inline(equation, NumberStyle::Plain, Side::Left, "ZEqnNum100000", 1);
    let tab = left.find("<w:tab/>").unwrap();
    let equation_at = left.find(equation).unwrap();
    let number = left.find("MACROBUTTON").unwrap();
    assert!(
        number < tab && tab < equation_at,
        "left side: the number comes before the tab, the equation after it: {left}"
    );
    let paragraph = numbered_paragraph(
        equation,
        NumberStyle::Plain,
        Side::Right,
        "ZEqnNum100000",
        1,
    );
    assert!(
        paragraph.contains("<w:tab w:val=\"center\" w:pos=\"4148\"/>"),
        "{paragraph}"
    );
    assert!(
        paragraph.contains("<w:tab w:val=\"right\" w:pos=\"8296\"/>"),
        "{paragraph}"
    );
    let left_paragraph =
        numbered_paragraph_standalone(equation, NumberStyle::Plain, Side::Left, "ZEqnNum100000", 1);
    assert!(
        left_paragraph.contains("<w:tab w:val=\"center\" w:pos=\"4148\"/>"),
        "{left_paragraph}"
    );
    assert!(
        !left_paragraph.contains("w:val=\"left\""),
        "{left_paragraph}"
    );
    well_formed(&paragraph);
    well_formed(&left_paragraph);
}

#[test]
fn the_bookmark_sits_inside_the_macrobutton_display_around_the_label() {
    let runs = bookmarked_numbering_field_runs_at(NumberStyle::Plain, 0, 0, 3, "ZEqnNum100000", 4);
    let instruction = runs.find(" MACROBUTTON MTPlaceRef ").unwrap();
    let index = runs.find(" SEQ MTEqn \\h ").unwrap();
    let start = runs.find("<w:bookmarkStart").unwrap();
    let end = runs.find("<w:bookmarkEnd").unwrap();
    let field_end = runs.rfind("<w:fldChar w:fldCharType=\"end\"/>").unwrap();
    assert!(
        instruction < start,
        "the bookmark is inside the field, not around it: {runs}"
    );
    assert!(index < start, "the hidden index stays outside: {runs}");
    assert!(
        start < end && end < field_end,
        "the bookmark closes before the field does: {runs}"
    );
    let inner = &runs[start..end];
    assert!(
        !inner.contains("MACROBUTTON"),
        "the wrapper's instruction stays outside: {runs}"
    );
    assert!(
        inner.contains(" SEQ MTEqn \\c \\* ARABIC "),
        "the visible label is inside: {runs}"
    );
    assert_eq!(text_of(inner), "(3)", "parentheses included: {runs}");
    well_formed(&runs);
}

#[test]
fn bookmark_numbers_are_mathtype_six_digit_names() {
    assert_eq!(bookmark_name(BOOKMARK_NUMBER_MIN), "ZEqnNum100000");
    assert_eq!(bookmark_name(420_189), "ZEqnNum420189");
    assert_eq!(unique_bookmark_in_xml("<w:document/>").0, "ZEqnNum100000");
    assert_eq!(
        unique_bookmark_in_xml(
            "<w:document><w:bookmarkStart w:id=\"7\" w:name=\"ZEqnNum420189\"/></w:document>"
        )
        .0,
        "ZEqnNum420190"
    );
    // The end of MathType's range wraps to the first free number, not past it.
    assert_eq!(
        unique_bookmark_in_xml(
            "<w:document><w:bookmarkStart w:id=\"1\" w:name=\"ZEqnNum999999\"/>\
             <w:bookmarkStart w:id=\"2\" w:name=\"ZEqnNum100000\"/></w:document>"
        )
        .0,
        "ZEqnNum100001"
    );
    let name = unique_bookmark_in_xml("<w:document/>").0;
    assert_eq!(name.len(), BOOKMARK_PREFIX.len() + 6, "{name}");
    let number: usize = name[BOOKMARK_PREFIX.len()..].parse().unwrap();
    assert!((BOOKMARK_NUMBER_MIN..=BOOKMARK_NUMBER_MAX).contains(&number));
}

#[test]
fn chapter_breaks_reset_the_counters_the_break_sets() {
    let paragraph = break_paragraph(BreakKind::Chapter, 2);
    assert!(paragraph.contains(" SEQ MTChap \\r 2 "), "{paragraph}");
    assert!(paragraph.contains(" SEQ MTEqn \\r 0 "), "{paragraph}");
    assert!(
        paragraph.contains("<w:vanish/>"),
        "the reset runs are hidden: {paragraph}"
    );
    let section = break_paragraph(BreakKind::Section, 3);
    assert!(section.contains(" SEQ MTSec \\r 3 "), "{section}");
    assert!(section.contains(" SEQ MTEqn \\r 0 "));
    well_formed(&paragraph);
    well_formed(&section);
    well_formed(&break_paragraph_standalone(BreakKind::Chapter, 1));
}

#[test]
fn a_reference_is_a_hyperlinked_ref_field_on_the_bookmark() {
    let runs = reference_runs("ZEqnNum100007", 7);
    assert!(runs.contains(" REF ZEqnNum100007 \\h "), "{runs}");
    assert!(
        runs.contains("(7)"),
        "the cached text shows the number: {runs}"
    );
    well_formed(&runs);
}

#[test]
fn the_bookmark_wraps_what_it_marks() {
    let runs = bookmark_runs("ZEqnNum100000", 3, "inner");
    assert_eq!(
        runs,
        "<w:bookmarkStart w:id=\"3\" w:name=\"ZEqnNum100000\"/>inner<w:bookmarkEnd w:id=\"3\"/>"
    );
}

// ------------------------------------------------------------------ end to end

#[test]
fn five_inserted_numbers_enumerate_back_after_reopening() {
    let mut document = Document::open(&fixture(0)).unwrap();
    for source in sources() {
        insert_numbered(
            &mut document,
            Position::BodyEnd,
            &math(source),
            NumberStyle::Plain,
            Side::Right,
        )
        .unwrap();
    }
    let document = reopened(document);
    let numbered = enumerate(&document);
    assert_eq!(numbered.len(), 5, "{numbered:?}");
    assert_eq!(
        numbered
            .iter()
            .map(|found| found.number)
            .collect::<Vec<_>>(),
        [1, 2, 3, 4, 5]
    );
    for (index, found) in numbered.iter().enumerate() {
        assert_eq!(
            found.bookmark,
            bookmark_name(BOOKMARK_NUMBER_MIN + index),
            "the bookmark is MathType's ZEqnNum name: {found:?}"
        );
    }
    let xml = document.document_xml();
    assert_eq!(xml.matches("MACROBUTTON MTPlaceRef").count(), 5);
    assert_eq!(
        xml.matches("w:bookmarkStart").count(),
        5,
        "every number keeps its bookmark through the save and reopen"
    );
}

#[test]
fn an_outer_bookmark_of_an_older_document_still_names_the_number() {
    // Before the native position, the bookmark wrapped the whole field.
    let outer = "<w:document><w:body><w:p>\
        <w:bookmarkStart w:id=\"3\" w:name=\"ZEqnNum420189\"/>\
        <w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
        <w:r><w:instrText xml:space=\"preserve\"> MACROBUTTON MTPlaceRef </w:instrText></w:r>\
        <w:r><w:fldChar w:fldCharType=\"end\"/></w:r>\
        <w:bookmarkEnd w:id=\"3\"/></w:p></w:body></w:document>";
    assert_eq!(
        numbered_in_xml(outer),
        vec![(1, "ZEqnNum420189".to_owned())]
    );

    // A bookmark inside the display wins over one around the field.
    let both = "<w:document><w:body><w:p>\
        <w:bookmarkStart w:id=\"5\" w:name=\"ZEqnNum420189\"/>\
        <w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
        <w:r><w:instrText xml:space=\"preserve\"> MACROBUTTON MTPlaceRef </w:instrText></w:r>\
        <w:bookmarkStart w:id=\"6\" w:name=\"ZEqnNum100000\"/>\
        <w:r><w:t xml:space=\"preserve\">(1)</w:t></w:r>\
        <w:bookmarkEnd w:id=\"6\"/>\
        <w:r><w:fldChar w:fldCharType=\"end\"/></w:r>\
        <w:bookmarkEnd w:id=\"5\"/></w:p></w:body></w:document>";
    assert_eq!(numbered_in_xml(both), vec![(1, "ZEqnNum100000".to_owned())]);
}

#[test]
fn numbering_existing_equations_appends_fields_that_survive_reopening() {
    let mut document = Document::open(&fixture(5)).unwrap();
    let count = number_existing(&mut document, NumberStyle::Chapter, Side::Right, None).unwrap();
    assert_eq!(count, 5);
    let document = reopened(document);
    let numbered = enumerate(&document);
    assert_eq!(numbered.len(), 5);
    // The numbers join the equations' own paragraphs, one per paragraph of the fixture.
    let blocks: Vec<_> = numbered.iter().map(|found| found.block).collect();
    assert_eq!(blocks, [0, 1, 2, 3, 4], "each in its equation's paragraph");
    let xml = document.document_xml();
    assert!(
        xml.contains("<w:tab w:val=\"center\" w:pos=\"4148\"/>"),
        "{xml}"
    );
    assert!(
        xml.contains("<w:tab w:val=\"right\" w:pos=\"8296\"/>"),
        "{xml}"
    );
    let equation_at = xml.find("<m:oMath").unwrap();
    let leading = xml[..equation_at].rfind("<w:tab/>").unwrap();
    let trailing = equation_at + xml[equation_at..].find("<w:tab/>").unwrap();
    let number = equation_at + xml[equation_at..].find("MACROBUTTON").unwrap();
    assert!(
        leading < equation_at && equation_at < trailing && trailing < number,
        "right side: tab, equation, tab, number: {xml}"
    );
}

#[test]
fn ensure_tab_stop_adds_the_center_stop_to_old_tabs() {
    let mut document = Document::open(&fixture(1)).unwrap();
    document
        .insert_fragment(
            Position::ParagraphPropertiesStart { block: 0 },
            "<w:pPr><w:tabs><w:tab w:val=\"right\" w:pos=\"8296\"/></w:tabs></w:pPr>",
        )
        .unwrap();
    ensure_tab_stop(&mut document, 0, Side::Right).unwrap();
    let xml = document.document_xml();
    assert!(
        xml.contains("<w:tab w:val=\"center\" w:pos=\"4148\"/>"),
        "{xml}"
    );
    assert!(
        xml.contains("<w:tab w:val=\"right\" w:pos=\"8296\"/>"),
        "{xml}"
    );
}

#[test]
fn next_numbers_continue_after_the_equations_already_numbered() {
    let mut document = Document::open(&fixture(2)).unwrap();
    number_existing(&mut document, NumberStyle::Plain, Side::Right, None).unwrap();
    let last = document
        .paragraphs()
        .last()
        .map(|(block, _)| block)
        .unwrap();
    assert_eq!(next_numbers(&document, last, NumberStyle::Plain), (1, 1, 3));
}

#[test]
fn next_numbers_restart_plain_after_a_break() {
    let mut document = Document::open(&fixture(2)).unwrap();
    number_existing(&mut document, NumberStyle::Plain, Side::Right, None).unwrap();
    insert_break(&mut document, BreakKind::Chapter).unwrap();
    let last = document
        .paragraphs()
        .last()
        .map(|(block, _)| block)
        .unwrap();
    assert_eq!(next_numbers(&document, last, NumberStyle::Plain), (1, 1, 1));
}

#[test]
fn next_numbers_restart_paragraph_at_a_heading() {
    let mut document = Document::open(&fixture(2)).unwrap();
    number_existing(&mut document, NumberStyle::Plain, Side::Right, None).unwrap();
    document
        .insert_fragment(
            Position::AfterParagraph { block: 0 },
            "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr></w:p>",
        )
        .unwrap();
    let last = document
        .paragraphs()
        .last()
        .map(|(block, _)| block)
        .unwrap();
    assert_eq!(next_numbers(&document, last, NumberStyle::Paragraph).2, 2);
}

#[test]
fn numbering_only_one_equation_caches_the_first_segment_number() {
    let mut document = Document::open(&fixture(5)).unwrap();
    number_existing(&mut document, NumberStyle::Plain, Side::Right, Some(2)).unwrap();
    let xml = document.document_xml();
    let at = xml.find("SEQ MTEqn \\c").expect("the label field");
    let tail = &xml[at..];
    let text_at = tail.find("<w:t").expect("a cached result");
    let result = &tail[text_at..];
    assert!(
        result.starts_with("<w:t xml:space=\"preserve\">1</w:t>"),
        "{result}"
    );
}

#[test]
fn next_numbers_count_from_the_last_break_for_composite_styles() {
    let mut document = Document::open(&fixture(2)).unwrap();
    insert_break(&mut document, BreakKind::Chapter).unwrap();
    let last = document
        .paragraphs()
        .last()
        .map(|(block, _)| block)
        .unwrap();
    assert_eq!(
        next_numbers(&document, last, NumberStyle::Chapter),
        (1, 1, 1)
    );
}

#[test]
fn numbering_one_equation_leaves_the_rest_alone() {
    let mut document = Document::open(&fixture(5)).unwrap();
    let count = number_existing(&mut document, NumberStyle::Plain, Side::Right, Some(2)).unwrap();
    assert_eq!(count, 1);
    let numbered = enumerate(&document);
    assert_eq!(numbered.len(), 1);
}

#[test]
fn deleting_a_number_resequences_the_rest() {
    let mut document = Document::open(&fixture(0)).unwrap();
    for source in &sources() {
        insert_numbered(
            &mut document,
            Position::BodyEnd,
            &math(source),
            NumberStyle::Plain,
            Side::Right,
        )
        .unwrap();
    }
    // Delete the third number: its whole field, bookmark included.
    let numbered = enumerate(&document);
    let span = field_span(document.document_xml(), &numbered[2].bookmark);
    document.splice_range(span, "").unwrap();

    let document = reopened(document);
    let numbered = enumerate(&document);
    assert_eq!(numbered.len(), 4);
    assert_eq!(
        numbered
            .iter()
            .map(|found| found.number)
            .collect::<Vec<_>>(),
        [1, 2, 3, 4],
        "the numbers resequence in document order"
    );

    // A number added afterwards takes the next free bookmark, not a deleted one's slot.
    let mut document = document;
    insert_numbered(
        &mut document,
        Position::BodyEnd,
        &math("z"),
        NumberStyle::Plain,
        Side::Right,
    )
    .unwrap();
    let numbered = enumerate(&document);
    assert_eq!(numbered.len(), 5);
    assert_eq!(numbered[4].bookmark, "ZEqnNum100005");
}

#[test]
fn adding_an_equation_after_numbers_extends_the_sequence() {
    let mut document = Document::open(&fixture(0)).unwrap();
    for source in &sources()[..3] {
        insert_numbered(
            &mut document,
            Position::BodyEnd,
            &math(source),
            NumberStyle::Plain,
            Side::Right,
        )
        .unwrap();
    }
    let mut document = reopened(document);
    insert_numbered(
        &mut document,
        Position::BodyEnd,
        &math("q"),
        NumberStyle::Plain,
        Side::Right,
    )
    .unwrap();
    assert_eq!(enumerate(&document).len(), 4);
    assert_eq!(enumerate(&document)[3].number, 4);
}

#[test]
fn breaks_land_between_the_numbers_and_carry_their_index() {
    let mut document = Document::open(&fixture(0)).unwrap();
    insert_numbered(
        &mut document,
        Position::BodyEnd,
        &math("a"),
        NumberStyle::Chapter,
        Side::Right,
    )
    .unwrap();
    insert_numbered(
        &mut document,
        Position::BodyEnd,
        &math("b"),
        NumberStyle::Chapter,
        Side::Right,
    )
    .unwrap();
    let first = insert_break(&mut document, BreakKind::Chapter).unwrap();
    assert_eq!(first, 1);
    insert_numbered(
        &mut document,
        Position::BodyEnd,
        &math("c"),
        NumberStyle::Chapter,
        Side::Right,
    )
    .unwrap();
    let second = insert_break(&mut document, BreakKind::Chapter).unwrap();
    assert_eq!(second, 2, "the second break counts the first");
    let section = insert_break(&mut document, BreakKind::Section).unwrap();
    assert_eq!(section, 1, "section breaks count separately");

    let document = reopened(document);
    let xml = document.document_xml();
    // The resets sit after the second number and before the third: chapter 2 restarts there.
    let second_number = xml.match_indices("MACROBUTTON").nth(1).unwrap().0;
    let reset = xml.find(" SEQ MTChap \\r 1 ").unwrap();
    let third_number = xml.match_indices("MACROBUTTON").nth(2).unwrap().0;
    assert!(second_number < reset && reset < third_number);
    assert!(xml.contains(" SEQ MTChap \\r 2 "));
    assert!(xml.contains(" SEQ MTSec \\r 1 "));
}

#[test]
fn a_cross_reference_points_at_the_bookmark_of_its_target() {
    let mut document = Document::open(&fixture(0)).unwrap();
    for source in &sources()[..3] {
        insert_numbered(
            &mut document,
            Position::BodyEnd,
            &math(source),
            NumberStyle::Plain,
            Side::Right,
        )
        .unwrap();
    }
    let bookmark =
        insert_reference(&mut document, Position::BodyEnd, ReferenceTarget::Number(2)).unwrap();
    assert_eq!(bookmark, "ZEqnNum100001");
    let document = reopened(document);
    let xml = document.document_xml();
    assert!(xml.contains(" REF ZEqnNum100001 \\h "));
    assert!(
        xml.contains("w:name=\"ZEqnNum100001\""),
        "the bookmark is still there"
    );

    let mut document = document;
    let latest =
        insert_reference(&mut document, Position::BodyEnd, ReferenceTarget::Latest).unwrap();
    assert_eq!(latest, "ZEqnNum100002");
}

#[test]
fn a_reference_without_a_target_is_refused() {
    let document = Document::open(&fixture(2)).unwrap();
    let mut document = document;
    assert!(insert_reference(&mut document, Position::BodyEnd, ReferenceTarget::Latest).is_err());
}

// ------------------------------------------------------------------ settings

#[test]
fn settings_round_trip_through_save_and_reopen() {
    let mut document = Document::open(&fixture(3)).unwrap();
    assert_eq!(read_settings(&document), (NumberStyle::Plain, Side::Right));
    write_settings(&mut document, NumberStyle::Chapter, Side::Left).unwrap();
    let document = reopened(document);
    assert_eq!(read_settings(&document), (NumberStyle::Chapter, Side::Left));

    // Updating the marker replaces it rather than adding a second one.
    let mut document = document;
    write_settings(&mut document, NumberStyle::Section, Side::Right).unwrap();
    let document = reopened(document);
    assert_eq!(
        read_settings(&document),
        (NumberStyle::Section, Side::Right)
    );
    assert_eq!(document.document_xml().matches("MTNumberStyle=").count(), 1);
}

#[test]
fn settings_land_in_the_first_paragraph_and_never_break_it() {
    let mut document = Document::open(&fixture(0)).unwrap();
    write_settings(&mut document, NumberStyle::Paragraph, Side::Left).unwrap();
    insert_numbered(
        &mut document,
        Position::BodyEnd,
        &math("a"),
        NumberStyle::Paragraph,
        Side::Right,
    )
    .unwrap();
    let document = reopened(document);
    assert_eq!(
        read_settings(&document),
        (NumberStyle::Paragraph, Side::Left)
    );
    assert_eq!(enumerate(&document).len(), 1);
}

// ------------------------------------------------------------------ parsing edge

#[test]
fn numbering_a_paragraph_that_already_has_properties_keeps_them() {
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><w:body>\
         <w:p><w:pPr><w:pStyle w:val=\"Normal\"/></w:pPr>",
    );
    xml.push_str(&mt_omml::write(&math("x")).value);
    xml.push_str("</w:p></w:body></w:document>");
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    writer
        .start_file("word/document.xml", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(xml.as_bytes()).unwrap();
    let bytes = writer.finish().unwrap().into_inner();

    let mut document = Document::open(&bytes).unwrap();
    number_existing(&mut document, NumberStyle::Plain, Side::Right, None).unwrap();
    let xml = document.document_xml();
    assert!(
        xml.contains("<w:pPr><w:tabs>"),
        "the tab stop joins the existing properties: {xml}"
    );
    assert!(
        xml.contains("<w:pStyle w:val=\"Normal\"/>"),
        "the style survives: {xml}"
    );
    assert_eq!(enumerate(&document).len(), 1);
    // And the whole document still re-opens, which re-parses every spliced byte.
    let _ = reopened(document);
}

#[test]
fn style_and_side_words_parse() {
    assert_eq!(NumberStyle::parse("chapter"), Some(NumberStyle::Chapter));
    assert_eq!(NumberStyle::parse("Section"), Some(NumberStyle::Section));
    assert_eq!(
        NumberStyle::parse("paragraph"),
        Some(NumberStyle::Paragraph)
    );
    assert_eq!(NumberStyle::parse("plain"), Some(NumberStyle::Plain));
    assert_eq!(NumberStyle::parse("roman"), None);
    assert_eq!(Side::parse("left"), Some(Side::Left));
    assert_eq!(Side::parse("RIGHT"), Some(Side::Right));
    assert_eq!(Side::parse("middle"), None);
}

#[test]
fn replacing_a_number_with_text_leaves_the_rest_numbered() {
    let mut document = Document::open(&fixture(0)).unwrap();
    for source in &sources()[..3] {
        insert_numbered(
            &mut document,
            Position::BodyEnd,
            &math(source),
            NumberStyle::Plain,
            Side::Right,
        )
        .unwrap();
    }
    // Replace the whole numbered field with plain text.
    let numbered = enumerate(&document);
    let span = field_span(document.document_xml(), &numbered[1].bookmark);
    document
        .splice_range(span, "<w:r><w:t>(固定)</w:t></w:r>")
        .unwrap();
    let numbered = enumerate(&document);
    assert_eq!(
        numbered.len(),
        2,
        "the replaced field no longer counts: {numbered:?}"
    );
    assert!(document.document_xml().contains("(固定)"));
}

// ------------------------------------------------------------------ field codes

#[test]
fn the_label_codes_are_one_per_counter_the_style_shows() {
    assert_eq!(
        label_field_codes(NumberStyle::Plain),
        vec!["SEQ MTEqn \\* ARABIC"]
    );
    assert_eq!(
        label_field_codes(NumberStyle::Chapter),
        vec!["SEQ MTChap \\c \\* ARABIC", "SEQ MTEqn \\* ARABIC"]
    );
    assert_eq!(
        label_field_codes(NumberStyle::Section),
        vec![
            "SEQ MTChap \\c \\* ARABIC",
            "SEQ MTSec \\c \\* ARABIC",
            "SEQ MTEqn \\* ARABIC"
        ]
    );
    assert_eq!(
        label_field_codes(NumberStyle::Paragraph),
        vec!["SEQ MTEqn \\s 1 \\* ARABIC"]
    );
}

/// The run markup repeats every counter, so the hidden index is the only increment; the host
/// field path keeps its incrementing equation code because it has no index.
#[test]
fn the_runs_repeat_the_counters_the_index_advanced() {
    for style in [
        NumberStyle::Plain,
        NumberStyle::Chapter,
        NumberStyle::Section,
        NumberStyle::Paragraph,
    ] {
        let runs = numbering_field_runs(style);
        for code in label_field_codes(style) {
            let expected = if code.starts_with("SEQ MTEqn ") {
                "SEQ MTEqn \\c \\* ARABIC"
            } else {
                code.as_str()
            };
            assert!(
                runs.contains(&format!(" {expected} ")),
                "{style:?} misses `{expected}` in {runs}"
            );
        }
        well_formed(&runs);
    }

    let paragraph = break_paragraph(BreakKind::Chapter, 2);
    for code in break_field_codes(BreakKind::Chapter, 2) {
        assert!(paragraph.contains(&format!(" {code} ")), "{paragraph}");
    }
    well_formed(&paragraph);

    let runs = reference_runs("ZEqnNum100007", 7);
    assert!(
        runs.contains(&format!(" {} ", reference_code("ZEqnNum100007"))),
        "{runs}"
    );
    well_formed(&runs);
}

#[test]
fn the_number_tab_sits_at_the_side_edge() {
    assert_eq!(tab_alignment(Side::Right), TabAlignment::Right);
    assert_eq!(tab_alignment(Side::Left), TabAlignment::Left);
    assert_eq!(tab_alignment(Side::Right).word_value(), 2);
    assert_eq!(tab_alignment(Side::Left).word_value(), 0);
    assert_eq!(tab_position_twips(Side::Right), 8296);
    assert_eq!(tab_position_twips(Side::Left), 0);
    assert!(tabs_paragraph_properties(Side::Right).contains("w:val=\"center\""));
    assert!(tabs_paragraph_properties(Side::Right).contains("w:val=\"right\""));
    assert!(tabs_paragraph_properties(Side::Left).contains("w:val=\"center\""));
    assert!(!tabs_paragraph_properties(Side::Left).contains("w:val=\"left\""));
}

// ------------------------------------------------------------------ cached labels and starts

#[test]
fn a_number_field_shows_the_numbers_the_document_will_have() {
    let plain = text_of(&numbering_field_runs_at(NumberStyle::Plain, 0, 0, 5));
    assert!(plain.ends_with("(5)"), "{plain}");
    let chapter = text_of(&numbering_field_runs_at(NumberStyle::Chapter, 3, 0, 2));
    assert!(chapter.ends_with("(3.2)"), "{chapter}");
    let section_runs = numbering_field_runs_at(NumberStyle::Section, 3, 2, 7);
    assert!(text_of(&section_runs).ends_with("(3.2.7)"));
    assert!(
        section_runs.contains(" SEQ MTChap \\c \\* ARABIC "),
        "{section_runs}"
    );
    for style in [
        NumberStyle::Plain,
        NumberStyle::Chapter,
        NumberStyle::Section,
        NumberStyle::Paragraph,
    ] {
        for code in label_field_codes(style) {
            let expected = if code.starts_with("SEQ MTEqn ") {
                "SEQ MTEqn \\c \\* ARABIC"
            } else {
                code.as_str()
            };
            assert!(
                numbering_field_runs_at(style, 1, 1, 1).contains(&format!(" {expected} ")),
                "{style:?} misses `{expected}`"
            );
        }
    }
    well_formed(&section_runs);
}

#[test]
fn a_start_paragraph_moves_the_equation_counter() {
    let paragraph = equation_start_paragraph(4);
    assert!(
        paragraph.contains(" SEQ MTEqn \\r 3 "),
        "the counter lands one below the first number: {paragraph}"
    );
    assert!(paragraph.contains("<w:vanish/>"), "{paragraph}");
    well_formed(&paragraph);
}

#[test]
fn break_and_start_paragraphs_hide_their_paragraph_marks() {
    for paragraph in [
        break_paragraph(BreakKind::Chapter, 2),
        equation_start_paragraph(3),
    ] {
        assert!(
            paragraph.contains("<w:pPr><w:rPr><w:vanish/></w:rPr></w:pPr>"),
            "the paragraph mark is hidden so the break takes no line: {paragraph}"
        );
        well_formed(&paragraph);
    }
}

// ------------------------------------------------------------------ MathType equation sections

#[test]
fn the_visible_number_repeats_the_hidden_index() {
    for style in [
        NumberStyle::Plain,
        NumberStyle::Chapter,
        NumberStyle::Section,
        NumberStyle::Paragraph,
    ] {
        let runs = numbering_field_runs(style);
        assert!(
            runs.contains(" SEQ MTEqn \\c \\* ARABIC "),
            "{style:?} repeats the counter the hidden index advanced: {runs}"
        );
        assert!(
            !runs.contains(" SEQ MTEqn \\* ARABIC "),
            "{style:?} must not advance the counter twice: {runs}"
        );
    }
    assert!(
        numbering_field_runs(NumberStyle::Paragraph).contains(" SEQ MTEqn \\s 1 \\h "),
        "the paragraph style keeps its per-heading restart in the index"
    );
}

#[test]
fn an_equation_section_is_mathtypes_own_field() {
    let chapter = equation_section_paragraph(5, 5);
    assert!(
        chapter.contains(" MACROBUTTON MTEditEquationSection2 "),
        "{chapter}"
    );
    assert!(chapter.contains("SEQ MTEqn \\r 0"), "{chapter}");
    assert!(chapter.contains("SEQ MTSec \\r 5"), "{chapter}");
    assert!(chapter.contains("SEQ MTChap \\r 5"), "{chapter}");
    assert!(
        chapter.contains("w:rStyle w:val=\"MTEquationSection\""),
        "{chapter}"
    );
    assert!(
        chapter.contains("<w:pPr><w:rPr><w:vanish/></w:rPr></w:pPr>"),
        "the break takes no line: {chapter}"
    );
    well_formed(&chapter);

    let section = equation_section_paragraph(5, 2);
    assert!(section.contains("SEQ MTSec \\r 2"), "{section}");
    assert!(section.contains("SEQ MTChap \\r 5"), "{section}");
    well_formed(&section);
}

#[test]
fn the_equation_section_style_is_added_once() {
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
</w:styles>";
    let mut document = Document::open(&fixture_with_styles(styles)).unwrap();
    ensure_equation_section_style(&mut document).unwrap();
    fn read(document: &Document) -> String {
        String::from_utf8(
            document
                .part("word/styles.xml")
                .expect("a style table")
                .unwrap(),
        )
        .unwrap()
    }
    let added = read(&document);
    assert_eq!(added.matches("w:styleId=\"MTEquationSection\"").count(), 1);
    assert!(added.contains("<w:vanish/>"), "{added}");
    ensure_equation_section_style(&mut document).unwrap();
    assert_eq!(
        read(&document)
            .matches("w:styleId=\"MTEquationSection\"")
            .count(),
        1,
        "a second call finds the style in place"
    );
}

#[test]
fn a_document_without_a_style_table_still_takes_an_equation_section() {
    let mut document = Document::open(&fixture(1)).unwrap();
    ensure_equation_section_style(&mut document).unwrap();
    let document = reopened(document);
    let paragraph = equation_section_paragraph(1, 1);
    assert!(paragraph.contains("MACROBUTTON MTEditEquationSection2"));
    well_formed(&paragraph);
    assert!(
        document.part("word/styles.xml").is_none(),
        "no style table is invented"
    );
}

#[test]
fn a_visible_number_is_told_from_the_resets_of_its_paragraph() {
    for code in label_field_codes(NumberStyle::Plain)
        .into_iter()
        .chain(label_field_codes(NumberStyle::Chapter))
        .chain(label_field_codes(NumberStyle::Section))
        .chain(label_field_codes(NumberStyle::Paragraph))
    {
        if code.contains("SEQ MTEqn") && !code.contains("\\r") {
            assert_eq!(field_kind(&code), Some(FieldKind::Number), "{code}");
        }
    }
    assert_eq!(field_kind(" SEQ MTEqn \\h \\* MERGEFORMAT "), None);
    assert_eq!(field_kind(" SEQ MTEqn \\r 0 \\* MERGEFORMAT "), None);
    assert_eq!(
        field_kind(" SEQ MTChap \\c \\* ARABIC "),
        None,
        "a chapter counter repeated inside a label is not a break"
    );
    assert_eq!(
        field_kind(" MACROBUTTON MTPlaceRef \\* MERGEFORMAT "),
        Some(FieldKind::Number)
    );
}

#[test]
fn break_fields_carry_the_value_they_reset_to() {
    for code in break_field_codes(BreakKind::Chapter, 5) {
        if code.contains("MTChap") {
            assert_eq!(field_kind(&code), Some(FieldKind::ChapterBreak(5)));
        } else {
            assert_eq!(field_kind(&code), None, "the equation reset is not a break");
        }
    }
    for code in break_field_codes(BreakKind::Section, 2) {
        if code.contains("MTSec") {
            assert_eq!(field_kind(&code), Some(FieldKind::SectionBreak(2)));
        } else {
            assert_eq!(field_kind(&code), None);
        }
    }
    assert_eq!(
        field_kind(" SEQ MTEqn \\* ARABIC "),
        Some(FieldKind::Number)
    );
    assert_eq!(field_kind(" PAGE "), None);
}

#[test]
fn an_equation_section_is_recognised_before_the_resets_inside_it() {
    let code = " MACROBUTTON MTEditEquationSection2 Equation Chapter 3 Section 2 \
                SEQ MTChap \\r 3 SEQ MTSec \\r 2 SEQ MTEqn \\r 0 ";
    assert_eq!(field_kind(code), Some(FieldKind::EquationSection));
    assert_eq!(equation_section_numbers(code), Some((3, 2)));
    assert_eq!(
        equation_section_numbers(" MACROBUTTON MTEditEquationSection2 "),
        None,
        "without the chapter and section there is nothing to show"
    );
}

// ------------------------------------------------------------------ break locating and editing

/// A document whose body is exactly `body`.
fn document_with_body(body: &str) -> Document {
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><w:body>{body}</w:body></w:document>"
    );
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    writer.start_file("word/document.xml", options).unwrap();
    writer.write_all(xml.as_bytes()).unwrap();
    let bytes = writer.finish().unwrap().into_inner();
    Document::open(&bytes).unwrap()
}

/// One paragraph of plain text.
fn text_paragraph(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

#[test]
fn breaks_report_both_spellings_in_document_order() {
    let body = format!(
        "{}{}{}{}",
        text_paragraph("a"),
        break_paragraph(BreakKind::Chapter, 1),
        text_paragraph("b"),
        equation_section_paragraph(2, 3),
    );
    let mut document = document_with_body(&body);
    document
        .insert_fragment(Position::BodyEnd, &break_paragraph(BreakKind::Section, 4))
        .unwrap();
    let document = reopened(document);
    let found = breaks(&document);
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!(found[0].number, 1);
    assert_eq!(found[0].chapter, Some(1));
    assert_eq!(found[0].section, None);
    assert_eq!(found[1].number, 2);
    assert_eq!(found[1].chapter, Some(2));
    assert_eq!(found[1].section, Some(3));
    assert_eq!(found[2].number, 3);
    assert_eq!(found[2].chapter, None);
    assert_eq!(found[2].section, Some(4));
    assert!(found[0].block < found[1].block, "{found:?}");
    assert!(found[1].block < found[2].block, "{found:?}");
}

#[test]
fn modifying_a_break_leaves_the_later_breaks_alone() {
    let body = format!(
        "{}{}{}{}{}{}",
        break_paragraph(BreakKind::Chapter, 1),
        text_paragraph("a"),
        break_paragraph(BreakKind::Chapter, 2),
        text_paragraph("b"),
        break_paragraph(BreakKind::Chapter, 3),
        text_paragraph("c"),
    );
    let mut document = document_with_body(&body);
    let changed = modify_break(&mut document, 2, Some(5), None).unwrap();
    assert_eq!(changed.number, 2);
    assert_eq!(changed.chapter, Some(5));
    let document = reopened(document);
    let found = breaks(&document);
    assert_eq!(
        found
            .iter()
            .map(|found: &Break| found.chapter)
            .collect::<Vec<_>>(),
        [Some(1), Some(5), Some(3)],
        "{found:?}"
    );
    let xml = document.document_xml();
    assert_eq!(xml.matches("SEQ MTChap \\r 5").count(), 1, "{xml}");
    assert_eq!(xml.matches("SEQ MTChap \\r 1").count(), 1, "{xml}");
    assert_eq!(xml.matches("SEQ MTChap \\r 3").count(), 1, "{xml}");
}

#[test]
fn modifying_an_equation_section_rewrites_its_instruction_and_fields() {
    let mut document = document_with_body(&equation_section_paragraph(1, 1));
    let changed = modify_break(&mut document, 1, Some(5), Some(2)).unwrap();
    assert_eq!(changed.chapter, Some(5));
    assert_eq!(changed.section, Some(2));
    let document = reopened(document);
    let xml = document.document_xml();
    assert!(xml.contains("Equation Chapter 5 Section 2"), "{xml}");
    assert!(xml.contains("SEQ MTChap \\r 5"), "{xml}");
    assert!(xml.contains("SEQ MTSec \\r 2"), "{xml}");
    assert!(!xml.contains("Equation Chapter 1 Section 1"), "{xml}");
    let found = breaks(&document);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].chapter, Some(5));
    assert_eq!(found[0].section, Some(2));
}

#[test]
fn a_break_rejects_a_value_it_does_not_carry() {
    let mut document = document_with_body(&break_paragraph(BreakKind::Section, 2));
    let error = modify_break(&mut document, 1, Some(4), None).unwrap_err();
    assert!(format!("{error}").contains("chapter"), "{error}");
    let error = modify_break(&mut document, 1, None, None).unwrap_err();
    assert!(format!("{error}").contains("nothing"), "{error}");
    let error = modify_break(&mut document, 2, Some(4), None).unwrap_err();
    assert!(format!("{error}").contains("break 2"), "{error}");
}

#[test]
fn deleting_a_break_removes_only_its_paragraph() {
    let body = format!(
        "{}{}{}{}{}{}",
        break_paragraph(BreakKind::Chapter, 1),
        text_paragraph("a"),
        break_paragraph(BreakKind::Chapter, 2),
        text_paragraph("b"),
        break_paragraph(BreakKind::Chapter, 3),
        text_paragraph("c"),
    );
    let mut document = document_with_body(&body);
    let removed = delete_break(&mut document, 2).unwrap();
    assert_eq!(removed.chapter, Some(2));
    let document = reopened(document);
    let found = breaks(&document);
    assert_eq!(
        found
            .iter()
            .map(|found: &Break| found.chapter)
            .collect::<Vec<_>>(),
        [Some(1), Some(3)],
        "{found:?}"
    );
    let text: String = document
        .paragraphs()
        .map(|(_, paragraph)| paragraph.text())
        .collect::<Vec<_>>()
        .join("|");
    assert!(
        text.contains('a') && text.contains('b') && text.contains('c'),
        "{text}"
    );
    let xml = document.document_xml();
    assert_eq!(xml.matches("SEQ MTChap \\r 2").count(), 0, "{xml}");
    assert_eq!(xml.matches("SEQ MTChap \\r 3").count(), 1, "{xml}");
}

#[test]
fn deleting_a_break_rejects_a_missing_number() {
    let mut document = document_with_body(&break_paragraph(BreakKind::Chapter, 1));
    let error = delete_break(&mut document, 2).unwrap_err();
    assert!(format!("{error}").contains("break 2"), "{error}");
}

#[test]
fn the_next_break_value_follows_the_preceding_break() {
    let body = format!(
        "{}{}{}{}{}{}{}",
        text_paragraph("start"),
        break_paragraph(BreakKind::Chapter, 1),
        text_paragraph("a"),
        break_paragraph(BreakKind::Chapter, 5),
        text_paragraph("b"),
        break_paragraph(BreakKind::Chapter, 3),
        text_paragraph("c"),
    );
    let document = document_with_body(&body);
    let found = breaks(&document);
    assert_eq!(
        next_break_value(&document, BreakKind::Chapter, None),
        4,
        "the last break holds 3"
    );
    assert_eq!(
        next_break_value(&document, BreakKind::Chapter, Some(found[1].block)),
        6,
        "the preceding break holds 5"
    );
    assert_eq!(
        next_break_value(&document, BreakKind::Chapter, Some(found[0].block - 1)),
        1,
        "no break precedes the first paragraph"
    );
}

#[test]
fn inserting_a_break_numbers_from_the_preceding_break() {
    let body = format!(
        "{}{}{}",
        break_paragraph(BreakKind::Chapter, 1),
        text_paragraph("a"),
        break_paragraph(BreakKind::Chapter, 5),
    );
    let mut document = document_with_body(&body);
    let inserted = insert_break(&mut document, BreakKind::Chapter).unwrap();
    assert_eq!(inserted, 6);
    let document = reopened(document);
    let found = breaks(&document);
    assert_eq!(
        found
            .iter()
            .map(|found: &Break| found.chapter)
            .collect::<Vec<_>>(),
        [Some(1), Some(5), Some(6)]
    );
}

#[test]
fn inserting_in_the_middle_takes_the_value_before_the_caret() {
    let body = format!(
        "{}{}{}{}",
        break_paragraph(BreakKind::Chapter, 1),
        text_paragraph("a"),
        break_paragraph(BreakKind::Chapter, 5),
        text_paragraph("b"),
    );
    let mut document = document_with_body(&body);
    let inserted = insert_break_after(&mut document, BreakKind::Chapter, 1).unwrap();
    assert_eq!(inserted, 2);
    let document = reopened(document);
    let found = breaks(&document);
    assert_eq!(
        found
            .iter()
            .map(|found: &Break| found.chapter)
            .collect::<Vec<_>>(),
        [Some(1), Some(2), Some(5)]
    );
}

#[test]
fn a_break_paragraph_yields_and_rewrites_its_values() {
    let paragraph = equation_section_paragraph(1, 1);
    assert_eq!(break_values_in_xml(&paragraph), Some((Some(1), Some(1))));
    let rewritten = rewrite_break_paragraph(&paragraph, Some(5), Some(2)).unwrap();
    assert!(
        rewritten.contains("Equation Chapter 5 Section 2"),
        "{rewritten}"
    );
    assert_eq!(break_values_in_xml(&rewritten), Some((Some(5), Some(2))));

    let only_chapter = break_paragraph(BreakKind::Chapter, 3);
    assert_eq!(break_values_in_xml(&only_chapter), Some((Some(3), None)));
    let error = rewrite_break_paragraph(&only_chapter, None, Some(2)).unwrap_err();
    assert!(format!("{error}").contains("section"), "{error}");
    assert_eq!(
        break_values_in_xml("<w:p><w:r><w:t>x</w:t></w:r></w:p>"),
        None
    );
}

#[test]
fn a_break_split_across_instr_text_runs_keeps_its_values() {
    let split = "<w:p><w:r><w:rPr><w:vanish/></w:rPr><w:instrText xml:space=\"preserve\"> SEQ MTChap \\r </w:instrText></w:r>\
                <w:r><w:rPr><w:vanish/></w:rPr><w:instrText>3</w:instrText></w:r>\
                <w:r><w:rPr><w:vanish/></w:rPr><w:instrText xml:space=\"preserve\"> \\* MERGEFORMAT </w:instrText></w:r>\
                <w:r><w:instrText> SEQ MTEqn \\r 0 </w:instrText></w:r></w:p>";
    assert_eq!(break_values_in_xml(split), Some((Some(3), None)));

    let split_marker = "<w:p><w:r><w:instrText xml:space=\"preserve\"> SEQ MTSec </w:instrText></w:r>\
                        <w:r><w:instrText>\\r </w:instrText></w:r>\
                        <w:r><w:instrText>4</w:instrText></w:r></w:p>";
    assert_eq!(break_values_in_xml(split_marker), Some((None, Some(4))));
}

#[test]
fn a_split_break_paragraph_rewrites_its_values() {
    let split_digits = "<w:p><w:r><w:instrText xml:space=\"preserve\"> SEQ MTChap \\r </w:instrText></w:r>\
        <w:r><w:instrText>1</w:instrText></w:r>\
        <w:r><w:instrText>2</w:instrText></w:r>\
        <w:r><w:instrText xml:space=\"preserve\"> \\* MERGEFORMAT </w:instrText></w:r>\
        <w:r><w:instrText xml:space=\"preserve\"> SEQ MTSec \\r 4 \\* MERGEFORMAT </w:instrText></w:r></w:p>";
    assert_eq!(break_values_in_xml(split_digits), Some((Some(12), Some(4))));
    let rewritten = rewrite_break_paragraph(split_digits, Some(7), Some(2)).unwrap();
    assert_eq!(break_values_in_xml(&rewritten), Some((Some(7), Some(2))));
    assert!(
        rewritten.contains("<w:instrText>7</w:instrText>"),
        "{rewritten}"
    );
    assert!(
        !rewritten.contains("<w:instrText>1</w:instrText>"),
        "{rewritten}"
    );

    let split_marker = "<w:p><w:r><w:instrText xml:space=\"preserve\"> SEQ MTSec </w:instrText></w:r>\
        <w:r><w:instrText>\\r </w:instrText></w:r>\
        <w:r><w:instrText>4</w:instrText></w:r></w:p>";
    let rewritten = rewrite_break_paragraph(split_marker, None, Some(6)).unwrap();
    assert_eq!(break_values_in_xml(&rewritten), Some((None, Some(6))));
}

#[test]
fn a_reset_field_code_carries_the_new_counter() {
    let chapter = " SEQ MTChap \\r 2 \\h \\* MERGEFORMAT ";
    assert_eq!(
        edited(chapter, Some(5), None),
        " SEQ MTChap \\r 5 \\h \\* MERGEFORMAT "
    );
    assert_eq!(
        edited(chapter, None, Some(3)),
        chapter,
        "a section value does not touch a chapter field"
    );
    assert_eq!(
        edited(chapter, Some(2), None),
        chapter,
        "no change is no edit"
    );
    assert_eq!(edited(" PAGE ", Some(5), Some(3)), " PAGE ");
}

#[test]
fn an_equation_section_code_carries_both_counters() {
    let code = " MACROBUTTON MTEditEquationSection2 Equation Chapter 1 Section 1 ";
    assert_eq!(
        edited(code, Some(5), Some(2)),
        " MACROBUTTON MTEditEquationSection2 Equation Chapter 5 Section 2 "
    );
    assert_eq!(
        edited(code, None, Some(4)),
        " MACROBUTTON MTEditEquationSection2 Equation Chapter 1 Section 4 ",
        "a section alone keeps the chapter"
    );
    assert_eq!(
        edited(code, Some(1), Some(1)),
        code,
        "a code already holding the values takes no edit"
    );
}

/// Applies a field code's edits the way a host does: from the last one, so offsets hold.
fn edited(code: &str, chapter: Option<usize>, section: Option<usize>) -> String {
    let mut out = code.to_owned();
    for edit in break_field_edits(code, chapter, section).iter().rev() {
        out.replace_range(edit.start..edit.end, &edit.text);
    }
    out
}

#[test]
fn the_last_reset_field_before_the_caret_sets_the_next_value() {
    let xml = format!(
        "<w:body><w:p>{}</w:p><w:p>{}</w:p><w:p><w:r><w:t>x</w:t></w:r></w:p></w:body>",
        break_paragraph(BreakKind::Chapter, 1),
        break_paragraph(BreakKind::Chapter, 4)
    );
    assert_eq!(last_break_value_in_xml(&xml, BreakKind::Chapter), Some(4));
    assert_eq!(last_break_value_in_xml(&xml, BreakKind::Section), None);
    assert_eq!(
        last_break_value_in_xml("<w:body/>", BreakKind::Section),
        None
    );

    let equation_section = format!("<w:body>{}</w:body>", equation_section_paragraph(3, 2));
    assert_eq!(
        last_break_value_in_xml(&equation_section, BreakKind::Chapter),
        Some(3)
    );
    assert_eq!(
        last_break_value_in_xml(&equation_section, BreakKind::Section),
        Some(2)
    );
}

#[test]
fn the_last_value_reads_break_fields_split_across_runs() {
    let xml = "<w:body><w:p><w:r><w:instrText xml:space=\"preserve\"> SEQ MTChap \\r </w:instrText></w:r>\
        <w:r><w:instrText>4</w:instrText></w:r></w:p>\
        <w:p><w:r><w:instrText xml:space=\"preserve\"> SEQ MTChap </w:instrText></w:r>\
        <w:r><w:instrText>\\r </w:instrText></w:r>\
        <w:r><w:instrText>9</w:instrText></w:r></w:p>\
        <w:p><w:r><w:instrText xml:space=\"preserve\"> SEQ MTSec \\r 2 </w:instrText></w:r></w:p></w:body>";
    assert_eq!(last_break_value_in_xml(xml, BreakKind::Chapter), Some(9));
    assert_eq!(last_break_value_in_xml(xml, BreakKind::Section), Some(2));
}
