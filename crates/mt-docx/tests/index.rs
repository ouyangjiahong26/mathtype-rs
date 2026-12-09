//! The light index built straight from `word/document.xml`, without a container.

use mt_docx::{Item, Scan, scan};

const NAMESPACES: &str = concat!(
    "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" ",
    "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
    "xmlns:v=\"urn:schemas-microsoft-com:vml\" ",
    "xmlns:o=\"urn:schemas-microsoft-com:office:office\""
);

/// A main part carrying the given body.
fn document(body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document {NAMESPACES}><w:body>{body}</w:body></w:document>"
    )
}

/// The object items of a scan, in document order.
fn objects(scanned: &Scan) -> Vec<&Item> {
    scanned
        .blocks
        .iter()
        .flat_map(|block| match block {
            mt_docx::Block::Paragraph(paragraph) => paragraph.items.as_slice(),
            mt_docx::Block::Table(_) => &[],
        })
        .filter(|item| matches!(item, Item::Object { .. }))
        .collect()
}

#[test]
fn an_object_carries_its_preview_geometry() {
    let xml = document(concat!(
        "<w:p><w:r><w:object w:dxaOrig=\"1440\" w:dyaOrig=\"288\">",
        "<v:shapetype id=\"_x0000_t75\" coordsize=\"21600,21600\" o:spt=\"75\" \
         path=\"m@4@5l@4@11@9@11@9@5xe\" filled=\"f\" stroked=\"f\"/>",
        "<v:shape id=\"ole-shape\" type=\"#_x0000_t75\" style=\"width:72pt;height:14.4pt\">",
        "<v:imagedata r:id=\"rId4\" o:title=\"\"/></v:shape>",
        "<o:OLEObject Type=\"Embed\" ProgID=\"Equation.3\" ShapeID=\"ole-shape\" \
         DrawAspect=\"Content\" ObjectID=\"_1\" r:id=\"rId5\"/>",
        "</w:object></w:r></w:p>"
    ));
    let scanned = scan(&xml).expect("the main part scans");
    assert_eq!(
        scanned.body_close,
        xml.find("</w:body>").expect("a body close")
    );
    let found = objects(&scanned);
    assert_eq!(found.len(), 1);
    let Item::Object {
        range,
        preview_range,
        prog_id,
        data_rel_id,
        preview_rel_id,
        shape_id,
        extent_twips,
        ..
    } = found[0]
    else {
        panic!("the item is an object");
    };
    assert!(xml[range.clone()].starts_with("<w:object"));
    assert!(xml[range.clone()].ends_with("</w:object>"));
    let preview = preview_range.clone().expect("the object has a preview");
    assert!(xml[preview.clone()].starts_with("<v:shapetype"));
    assert!(xml[preview.clone()].ends_with("</v:shape>"));
    assert!(xml[preview].contains("<v:imagedata r:id=\"rId4\""));
    assert_eq!(preview_rel_id.as_deref(), Some("rId4"));
    assert_eq!(data_rel_id.as_deref(), Some("rId5"));
    assert_eq!(prog_id.as_deref(), Some("Equation.3"));
    assert_eq!(shape_id.as_deref(), Some("ole-shape"));
    assert_eq!(*extent_twips, Some((1440, 288)));
}

#[test]
fn an_object_without_a_preview_reports_no_picture() {
    let xml = document(concat!(
        "<w:p><w:r><w:object>",
        "<o:OLEObject Type=\"Embed\" ProgID=\"Equation.3\" r:id=\"rId5\"/>",
        "</w:object></w:r></w:p>"
    ));
    let scanned = scan(&xml).expect("the main part scans");
    let found = objects(&scanned);
    assert_eq!(found.len(), 1);
    let Item::Object {
        preview_range,
        preview_rel_id,
        extent_twips,
        ..
    } = found[0]
    else {
        panic!("the item is an object");
    };
    assert_eq!(preview_rel_id.as_deref(), None);
    assert_eq!(
        *extent_twips, None,
        "no size without the original attributes"
    );
    let preview = preview_range.clone().expect("the markup before the object");
    assert!(xml[preview].is_empty());
}

#[test]
fn several_objects_come_back_in_document_order() {
    let xml = document(concat!(
        "<w:p><w:r><w:object w:dxaOrig=\"1440\" w:dyaOrig=\"288\">",
        "<v:shape id=\"first\"><v:imagedata r:id=\"rId4\"/></v:shape>",
        "<o:OLEObject Type=\"Embed\" ProgID=\"Equation.3\" r:id=\"rId5\"/>",
        "</w:object></w:r></w:p>",
        "<w:p><w:r><w:t>between</w:t></w:r></w:p>",
        "<w:p><w:r><w:object w:dxaOrig=\"720\" w:dyaOrig=\"144\">",
        "<o:OLEObject Type=\"Embed\" ProgID=\"Equation.DSMT4\" r:id=\"rId7\"/>",
        "</w:object></w:r></w:p>"
    ));
    let scanned = scan(&xml).expect("the main part scans");
    let found = objects(&scanned);
    assert_eq!(found.len(), 2);
    let ranges: Vec<_> = found
        .iter()
        .map(|item| match item {
            Item::Object { range, .. } => range.clone(),
            _ => unreachable!("filtered to objects"),
        })
        .collect();
    assert!(
        ranges[0].end < ranges[1].start,
        "the ranges are absolute and ordered"
    );
    assert!(xml[ranges[0].clone()].contains("rId5"));
    assert!(xml[ranges[1].clone()].contains("rId7"));
    assert_eq!(
        match found[1] {
            Item::Object { extent_twips, .. } => *extent_twips,
            _ => unreachable!("filtered to objects"),
        },
        Some((720, 144))
    );
}

#[test]
fn attribute_entities_are_resolved() {
    let xml = document(concat!(
        "<w:p><w:r><w:object>",
        "<o:OLEObject Type=\"Embed\" ProgID=\"Equation.3&amp;X\" r:id=\"rId5\"/>",
        "</w:object></w:r></w:p>"
    ));
    let scanned = scan(&xml).expect("the main part scans");
    let found = objects(&scanned);
    let Item::Object { prog_id, .. } = found[0] else {
        panic!("the item is an object");
    };
    assert_eq!(prog_id.as_deref(), Some("Equation.3&X"));
}

#[test]
fn a_main_part_without_objects_has_none() {
    let xml = document("<w:p><w:r><w:t>plain</w:t></w:r></w:p>");
    let scanned = scan(&xml).expect("the main part scans");
    assert!(objects(&scanned).is_empty());
}

#[test]
fn malformed_xml_is_an_error() {
    let error = scan("<w:document><w:body><w:p><w:r></w:object></w:r></w:p></w:body></w:document>");
    assert!(error.is_err(), "a mismatched end tag is not an index");
}
