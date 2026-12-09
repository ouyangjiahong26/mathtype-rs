//! Locating, replacing, and inserting: the editing API against the realistic fixture.

mod util;

use mt_docx::{
    Block, Document, EquationKind, ImageData, Item, Position, Replacement, RunStyle, VertAlign,
};
use mt_tex::{parse as parse_tex, to_latex};
use util::{minimal_docx, open, parts_of, realistic_docx};

/// Kinds of the items of a block, for asserting sequences.
fn kinds(document: &Document, block: usize) -> Vec<&'static str> {
    match &document.blocks()[block] {
        Block::Paragraph(paragraph) => paragraph.items.iter().map(|item| item.kind()).collect(),
        Block::Table(_) => vec!["table"],
    }
}

/// The LaTeX both sides are compared through, so spelling never matters.
fn same_tree(one: &mt_core::Math, other: &mt_core::Math) -> bool {
    to_latex(one) == to_latex(other)
}

/// The index reads the fixture's structure: styles, list flags, table size, item kinds.
#[test]
fn the_index_reads_the_document() {
    let document = open(&realistic_docx());
    let blocks = document.blocks();
    // heading, text+formula, display formula, table, its four cell paragraphs, list, object,
    // plain.
    assert_eq!(blocks.len(), 11);
    let heading = match &blocks[0] {
        Block::Paragraph(paragraph) => paragraph,
        _ => panic!("block 0 is not a paragraph"),
    };
    assert_eq!(heading.style.as_deref(), Some("Heading1"));
    assert_eq!(heading.text(), "A heading");

    let second = match &blocks[1] {
        Block::Paragraph(paragraph) => paragraph,
        _ => panic!("block 1 is not a paragraph"),
    };
    assert_eq!(
        kinds(&document, 1),
        vec!["text", "other", "omath", "other", "text"]
    );
    match &second.items[0] {
        Item::Text { text, style, .. } => {
            assert_eq!(text, "bold text & more ");
            assert_eq!(style.bold, Some(true));
            assert_eq!(style.size_half_points, Some(28));
        }
        _ => panic!("first item is not text"),
    }

    let table = match &blocks[3] {
        Block::Table(table) => table,
        _ => panic!("block 3 is not a table"),
    };
    assert_eq!((table.rows, table.columns), (2, 2));
    // Cell paragraphs follow their table, one depth in.
    for (index, block) in blocks.iter().enumerate().take(8).skip(4) {
        match block {
            Block::Paragraph(paragraph) => assert_eq!(paragraph.table_depth, 1),
            _ => panic!("block {index} is not a cell paragraph"),
        }
    }
    // The superscript run of the list item.
    let list = match &blocks[8] {
        Block::Paragraph(paragraph) => paragraph,
        _ => panic!("block 8 is not the list paragraph"),
    };
    assert!(list.numbered);
    match &list.items[2] {
        Item::Text { style, .. } => assert_eq!(style.vert_align, Some(VertAlign::Superscript)),
        _ => panic!("third item is not the superscript run"),
    }
    // The picture run.
    match &blocks[7] {
        Block::Paragraph(paragraph) => match &paragraph.items[0] {
            Item::Image { rel_id, name, .. } => {
                assert_eq!(rel_id.as_deref(), Some("rId4"));
                assert_eq!(name.as_deref(), Some("fixture picture"));
            }
            _ => panic!("first item of the picture cell is not an image"),
        },
        _ => panic!("block 7 is not the picture cell"),
    }
}

/// An object preview whose relationship is spelled `o:relid`: older producers and some
/// converters write it that way instead of `r:id`, and both name the same kind of relationship.
#[test]
fn an_object_preview_is_read_from_its_o_relid() {
    let body = "<w:p><w:r><w:object w:dxaOrig=\"240\" w:dyaOrig=\"120\">\
        <v:shape id=\"preview-shape\" type=\"#_x0000_t75\" style=\"width:12.0pt;height:6.0pt\">\
        <v:imagedata o:relid=\"rIdPreview\" o:title=\"\"/></v:shape>\
        <o:OLEObject Type=\"Embed\" ProgID=\"Equation.3\" ShapeID=\"preview-shape\" \
        DrawAspect=\"Content\" ObjectID=\"_fixture\" r:id=\"rIdData\"/></w:object></w:r></w:p>";
    let document = open(&minimal_docx(body));
    let Block::Paragraph(paragraph) = &document.blocks()[0] else {
        panic!("the body holds one paragraph");
    };
    let Item::Object { preview_rel_id, .. } = &paragraph.items[0] else {
        panic!("the run holds an object");
    };
    assert_eq!(preview_rel_id.as_deref(), Some("rIdPreview"));
}

/// The same spelling on a VML picture: `w:pict` carries its image relationship on `v:imagedata`
/// too, so both carriers have to read `o:relid`.
#[test]
fn a_vml_picture_is_read_from_its_o_relid() {
    let body = "<w:p><w:r><w:pict><v:shape id=\"vml-picture\" style=\"width:12.0pt;height:6.0pt\">\
        <v:imagedata o:relid=\"rIdPicture\" o:title=\"\"/></v:shape></w:pict></w:r></w:p>";
    let document = open(&minimal_docx(body));
    let Block::Paragraph(paragraph) = &document.blocks()[0] else {
        panic!("the body holds one paragraph");
    };
    let Item::Image { rel_id, .. } = &paragraph.items[0] else {
        panic!("the run holds a picture");
    };
    assert_eq!(rel_id.as_deref(), Some("rIdPicture"));
}

/// Both spellings at once: they name the same relationship, so the one Word writes wins.
#[test]
fn a_preview_with_both_spellings_takes_its_r_id() {
    let body = "<w:p><w:r><w:pict><v:shape id=\"both\" style=\"width:12.0pt;height:6.0pt\">\
        <v:imagedata r:id=\"rIdFresh\" o:relid=\"rIdStale\" o:title=\"\"/></v:shape></w:pict></w:r></w:p>";
    let document = open(&minimal_docx(body));
    let Block::Paragraph(paragraph) = &document.blocks()[0] else {
        panic!("the body holds one paragraph");
    };
    let Item::Image { rel_id, .. } = &paragraph.items[0] else {
        panic!("the run holds a picture");
    };
    assert_eq!(rel_id.as_deref(), Some("rIdFresh"));
}

/// Neither spelling at all: both carriers are still recognised, their relationships are simply
/// unknown, and nothing fails.
#[test]
fn a_preview_naming_no_relationship_keeps_an_empty_id() {
    let body = "<w:p><w:r><w:object w:dxaOrig=\"240\" w:dyaOrig=\"120\">\
        <v:shape id=\"bare-shape\" type=\"#_x0000_t75\" style=\"width:12.0pt;height:6.0pt\">\
        <v:imagedata o:title=\"\"/></v:shape>\
        <o:OLEObject Type=\"Embed\" ProgID=\"Equation.3\" ShapeID=\"bare-shape\" \
        DrawAspect=\"Content\" ObjectID=\"_fixture\" r:id=\"rIdData\"/></w:object></w:r></w:p>\
        <w:p><w:r><w:pict><v:shape id=\"bare-picture\" style=\"width:12.0pt;height:6.0pt\">\
        <v:imagedata o:title=\"\"/></v:shape></w:pict></w:r></w:p>";
    let document = open(&minimal_docx(body));
    let Block::Paragraph(object) = &document.blocks()[0] else {
        panic!("block 0 is not a paragraph");
    };
    let Item::Object { preview_rel_id, .. } = &object.items[0] else {
        panic!("the run holds an object");
    };
    assert_eq!(preview_rel_id.as_deref(), None);
    let Block::Paragraph(picture) = &document.blocks()[1] else {
        panic!("block 1 is not a paragraph");
    };
    let Item::Image { rel_id, .. } = &picture.items[0] else {
        panic!("the run holds a picture");
    };
    assert_eq!(rel_id.as_deref(), None);
    assert_eq!(
        document.equations().len(),
        1,
        "the object is still found, with no readable tree"
    );
}

/// Every formula is found — inline, display, in a table cell, as an object — with its tree.
#[test]
fn every_formula_is_located_with_its_tree() {
    let document = open(&realistic_docx());
    let equations = document.equations();
    assert_eq!(equations.len(), 5, "three OMML and two OLE formulas");
    assert!(same_tree(
        equations[0].math.as_ref().unwrap(),
        &parse_tex("a^2+b_2").unwrap()
    ));
    assert!(same_tree(
        equations[1].math.as_ref().unwrap(),
        &parse_tex("\\int_0^1 x\\,dx").unwrap()
    ));
    assert!(matches!(
        equations[1].kind,
        EquationKind::Omath { display: true }
    ));
    assert!(same_tree(
        equations[2].math.as_ref().unwrap(),
        &parse_tex("\\sqrt{2}").unwrap()
    ));
    for equation in &equations[3..] {
        let EquationKind::Ole { prog_id, part } = &equation.kind else {
            panic!("expected an object formula");
        };
        assert_eq!(prog_id.as_deref(), Some("Equation.3"));
        assert_eq!(part.as_deref(), Some("word/embeddings/oleObject1.bin"));
        assert!(same_tree(
            equation.math.as_ref().unwrap(),
            &parse_tex("\\frac{a}{b}").unwrap()
        ));
    }
}

/// Replacing an Office Math formula with another one: tree in, tree out, position kept.
#[test]
fn an_omath_formula_is_replaced_by_a_tree() {
    let mut document = open(&realistic_docx());
    let equation = document.equations().into_iter().next().expect("a formula");
    let replacement = parse_tex("\\frac{p}{q}+r").unwrap();
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::OMath {
                math: replacement,
                display: false,
            },
        )
        .expect("replaced");

    // The neighbouring text runs are untouched; the slot still holds a formula.
    assert_eq!(
        kinds(&document, equation.block),
        vec!["text", "other", "omath", "other", "text"]
    );
    let after = document
        .equations()
        .into_iter()
        .next()
        .expect("still a formula");
    assert!(same_tree(
        after.math.as_ref().unwrap(),
        &parse_tex("\\frac{p}{q}+r").unwrap()
    ));

    // And it survives a write and a reopen.
    let written = document.into_bytes().expect("written");
    let reopened = open(&written);
    let again = reopened
        .equations()
        .into_iter()
        .next()
        .expect("still a formula");
    assert!(same_tree(
        again.math.as_ref().unwrap(),
        &parse_tex("\\frac{p}{q}+r").unwrap()
    ));
}

/// Replacing a formula with text: a styled run takes the formula's place.
#[test]
fn a_formula_is_replaced_by_text() {
    let mut document = open(&realistic_docx());
    let equation = document.equations().into_iter().next().expect("a formula");
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Text {
                text: "x < y".to_owned(),
                style: RunStyle {
                    bold: Some(true),
                    italic: Some(false),
                    ..RunStyle::default()
                },
            },
        )
        .expect("replaced");
    assert_eq!(
        kinds(&document, equation.block),
        vec!["text", "other", "text", "other", "text"]
    );
    match &document.blocks()[equation.block] {
        Block::Paragraph(paragraph) => match &paragraph.items[2] {
            Item::Text { text, style, .. } => {
                assert_eq!(text, "x < y");
                assert_eq!(style.bold, Some(true));
                assert_eq!(style.italic, Some(false));
            }
            _ => panic!("the slot is not text"),
        },
        _ => panic!("not a paragraph"),
    }
    let written = document.into_bytes().expect("written");
    let document_xml = String::from_utf8_lossy(
        &parts_of(&written)
            .into_iter()
            .find(|(name, _)| name == "word/document.xml")
            .unwrap()
            .1,
    )
    .into_owned();
    assert!(document_xml.contains("x &lt; y"));
}

/// Replacing a formula with a picture: a media part and a relationship appear.
#[test]
fn a_formula_is_replaced_by_an_image() {
    let mut document = open(&realistic_docx());
    let equation = document.equations().into_iter().next().expect("a formula");
    let before = document.part_names().count();
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Image(ImageData {
                bytes: util::PNG.to_vec(),
                extension: "png".to_owned(),
                content_type: "image/png".to_owned(),
                name: "replacement".to_owned(),
                extent_emu: (9525, 9525),
                baseline_emu: 0,
            }),
        )
        .expect("replaced");
    assert_eq!(
        kinds(&document, equation.block),
        vec!["text", "other", "image", "other", "text"]
    );
    let written = document.into_bytes().expect("written");
    let parts = parts_of(&written);
    let media = parts
        .iter()
        .find(|(name, _)| name == "word/media/image2.png");
    assert!(media.is_some(), "a new media part appears");
    assert_eq!(media.unwrap().1, util::PNG);
    assert_eq!(parts.len(), before + 1, "exactly one part was added");
    let rels = String::from_utf8_lossy(
        &parts
            .iter()
            .find(|(name, _)| name == "word/_rels/document.xml.rels")
            .unwrap()
            .1,
    )
    .into_owned();
    assert!(rels.contains("Target=\"media/image2.png\""));
}

/// An inline picture is lowered by its baseline offset, so the equation's own baseline lands on
/// the paragraph's. A picture without an offset is placed by its box and carries no lowering.
#[test]
fn an_inline_picture_is_lowered_by_its_baseline_offset() {
    let mut document = open(&realistic_docx());
    let equation = document.equations().into_iter().next().expect("a formula");
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Image(ImageData {
                bytes: util::PNG.to_vec(),
                extension: "png".to_owned(),
                content_type: "image/png".to_owned(),
                name: "lowered".to_owned(),
                extent_emu: (9525, 9525),
                baseline_emu: 45_720,
            }),
        )
        .expect("replaced");
    // 45720 EMU is 3.6 pt, written in the half-points `w:position` takes: -7 lowers the picture.
    let xml = document.document_xml().to_owned();
    assert!(
        xml.contains("<w:rPr><w:position w:val=\"-7\"/></w:rPr><w:drawing>"),
        "{xml}"
    );

    let mut document = open(&realistic_docx());
    let equation = document.equations().into_iter().next().expect("a formula");
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Image(ImageData {
                bytes: util::PNG.to_vec(),
                extension: "png".to_owned(),
                content_type: "image/png".to_owned(),
                name: "unplaced".to_owned(),
                extent_emu: (9525, 9525),
                baseline_emu: 0,
            }),
        )
        .expect("replaced");
    let xml = document.document_xml().to_owned();
    assert!(!xml.contains("w:position"), "{xml}");
}

/// Replacing a formula with an object: a fresh compound file, a bin default, a relationship.
#[test]
fn a_formula_is_replaced_by_an_ole_object() {
    let mut document = open(&realistic_docx());
    let equation = document.equations().into_iter().next().expect("a formula");
    let math = parse_tex("\\sum_i i^2").unwrap();
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Ole {
                math,
                preferences: mt_mtef::default_preferences(),
                prog_id: None,
                preview: None,
            },
        )
        .expect("replaced");
    assert_eq!(
        kinds(&document, equation.block),
        vec!["text", "other", "object", "other", "text"]
    );

    let written = document.into_bytes().expect("written");
    let parts = parts_of(&written);
    assert!(
        parts
            .iter()
            .any(|(name, _)| name == "word/embeddings/oleObject2.bin"),
        "a new embedding part appears"
    );

    let reopened = open(&written);
    let after = reopened
        .equations()
        .into_iter()
        .next()
        .expect("still a formula");
    let EquationKind::Ole { part, .. } = &after.kind else {
        panic!("the slot now holds an object");
    };
    assert_eq!(part.as_deref(), Some("word/embeddings/oleObject2.bin"));
    assert!(same_tree(
        after.math.as_ref().unwrap(),
        &parse_tex("\\sum_i i^2").unwrap()
    ));
}

/// The stream of a replaced object declares the typesizes the caller laid its preview out with.
#[test]
fn an_object_stream_declares_the_given_typesizes() {
    let mut document = open(&realistic_docx());
    let equation = document.equations().into_iter().next().expect("a formula");
    let preferences = mt_mtef::default_preferences_at(18.0);
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Ole {
                math: parse_tex("x+1").unwrap(),
                preferences,
                prog_id: None,
                preview: None,
            },
        )
        .expect("the formula becomes an object");

    let written = document.into_bytes().expect("written");
    let parts = parts_of(&written);
    let object = parts
        .iter()
        .find(|(name, _)| name == "word/embeddings/oleObject2.bin")
        .map(|(_, bytes)| bytes)
        .expect("the new object part");
    let stream = mt_mtef::read_from_ole(object)
        .expect("the compound file reads")
        .expect("an equation stream");
    let parsed = mt_mtef::read(&stream).expect("the stream reads");
    let sizes = &parsed.header.preferences.sizes;
    assert_eq!(
        [
            sizes[0].value.as_str(),
            sizes[1].value.as_str(),
            sizes[2].value.as_str(),
            sizes[3].value.as_str()
        ],
        ["18", "10.5", "7.5", "27"],
        "the object declares the sizes its preview was laid out with"
    );
}

/// Rewriting an object's equation: the stream inside the existing compound file changes, the part
/// keeps its name, and the preview markup survives.
#[test]
fn an_ole_equation_is_rewritten_in_place() {
    let mut document = open(&realistic_docx());
    let equations = document.equations();
    // The object in the table cell, which carries a preview picture.
    let object = equations
        .iter()
        .find(|equation| matches!(equation.kind, EquationKind::Ole { .. }))
        .expect("an object formula");
    let math = parse_tex("\\sqrt[n]{x}").unwrap();
    document
        .replace(
            object.block,
            object.item,
            Replacement::Ole {
                math,
                // New objects would declare 18 pt; an existing one keeps its own table.
                preferences: mt_mtef::default_preferences_at(18.0),
                prog_id: None,
                preview: None,
            },
        )
        .expect("rewritten");

    // No new part: the existing one was rewritten.
    assert_eq!(
        document
            .part_names()
            .filter(|name| name.contains("embeddings"))
            .count(),
        1
    );
    let written = document.into_bytes().expect("written");
    let parts = parts_of(&written);
    assert!(
        parts
            .iter()
            .any(|(name, _)| name == "word/embeddings/oleObject1.bin")
    );
    // The preview markup is still there, pointing at the same picture.
    let document_xml = String::from_utf8_lossy(
        &parts
            .iter()
            .find(|(name, _)| name == "word/document.xml")
            .unwrap()
            .1,
    )
    .into_owned();
    assert!(document_xml.contains("v:shapetype"));
    assert!(document_xml.contains("r:id=\"rId4\""));

    let reopened = open(&written);
    let after = reopened
        .equations()
        .into_iter()
        .find(|equation| matches!(equation.kind, EquationKind::Ole { .. }))
        .expect("an object formula");
    assert!(same_tree(
        after.math.as_ref().unwrap(),
        &parse_tex("\\sqrt[n]{x}").unwrap()
    ));

    // The stream keeps the sizes the object declared, not the ones given for a new object.
    let object = parts
        .iter()
        .find(|(name, _)| name == "word/embeddings/oleObject1.bin")
        .map(|(_, bytes)| bytes)
        .expect("the object part");
    let stream = mt_mtef::read_from_ole(object)
        .expect("the compound file reads")
        .expect("an equation stream");
    let parsed = mt_mtef::read(&stream).expect("the stream reads");
    let sizes = &parsed.header.preferences.sizes;
    assert_eq!(
        [
            sizes[0].value.as_str(),
            sizes[1].value.as_str(),
            sizes[3].value.as_str()
        ],
        ["12", "7", "18"],
        "an existing object keeps its own typesize table"
    );
}

/// Replacing every object with a formula retires the objects' relationship once nothing uses it,
/// but leaves the part in the container for whoever else may point at it.
#[test]
fn ole_formulas_are_replaced_by_omath() {
    let mut document = open(&realistic_docx());
    while let Some(object) = document
        .equations()
        .into_iter()
        .find(|equation| matches!(equation.kind, EquationKind::Ole { .. }))
    {
        let math = parse_tex("e^{i\\pi}").unwrap();
        document
            .replace(
                object.block,
                object.item,
                Replacement::OMath {
                    math,
                    display: false,
                },
            )
            .expect("replaced");
    }
    assert!(
        document
            .equations()
            .iter()
            .all(|equation| matches!(equation.kind, EquationKind::Omath { .. }))
    );

    let written = document.into_bytes().expect("written");
    let parts = parts_of(&written);
    let rels = String::from_utf8_lossy(
        &parts
            .iter()
            .find(|(name, _)| name == "word/_rels/document.xml.rels")
            .unwrap()
            .1,
    )
    .into_owned();
    assert!(
        !rels.contains("oleObject1.bin"),
        "the object's relationship is retired"
    );
    assert!(
        parts
            .iter()
            .any(|(name, _)| name == "word/embeddings/oleObject1.bin"),
        "the part itself stays"
    );
    let reopened = open(&written);
    assert!(
        reopened
            .equations()
            .iter()
            .all(|equation| matches!(equation.kind, EquationKind::Omath { .. }))
    );
}

/// Insertion: a formula after a display formula, a field at a paragraph's end, raw XML before an
/// item, and a new paragraph at the body's end.
#[test]
fn formulas_and_fields_are_inserted() {
    let mut document = open(&minimal_docx(
        "<w:p><m:oMathPara><m:oMath><m:r><m:t>E</m:t></m:r></m:oMath></m:oMathPara></w:p>\
         <w:p><w:r><w:t>tail</w:t></w:r></w:p>",
    ));
    assert_eq!(document.equations().len(), 1);

    // A field right after the display formula, raw XML as the caller sees fit.
    let field = "<w:r xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
                 <w:fldChar w:fldCharType=\"begin\"/></w:r>";
    document
        .insert_field(Position::AfterItem { block: 0, item: 0 }, field)
        .expect("field inserted");
    assert_eq!(kinds(&document, 0), vec!["omath", "other"]);
    assert!(document.document_xml().contains("fldCharType=\"begin\""));

    // An inline formula at the end of the second paragraph.
    let math = parse_tex("a+b").unwrap();
    document
        .insert_omath(Position::ParagraphEnd { block: 1 }, &math, false)
        .expect("inserted");
    assert_eq!(kinds(&document, 1), vec!["text", "omath"]);
    assert_eq!(document.equations().len(), 2);

    // A new display paragraph at the end of the body.
    let math = parse_tex("c").unwrap();
    document
        .insert_omath(Position::BodyEnd, &math, true)
        .expect("inserted");
    assert_eq!(document.blocks().len(), 3);
    assert_eq!(document.equations().len(), 3);

    // Raw XML before an item lands exactly there and folds into the index as other content.
    document
        .insert_fragment(
            Position::BeforeItem { block: 1, item: 0 },
            "<w:bookmarkStart w:id=\"9\" w:name=\"x\"/>",
        )
        .expect("inserted");
    assert!(document.document_xml().contains("w:name=\"x\""));
    let written = document.into_bytes().expect("written");
    let reopened = open(&written);
    assert_eq!(reopened.equations().len(), 3);
    assert_eq!(reopened.blocks().len(), 3);
}

/// Batch conversion shape: coordinates collected up front, edited back to front so earlier ones
/// stay valid — exactly the document-level converter's shape.
#[test]
fn a_whole_document_of_formulas_is_rewritten_in_turn() {
    let mut document = open(&realistic_docx());
    let targets: Vec<_> = document
        .equations()
        .into_iter()
        .filter(|equation| matches!(equation.kind, EquationKind::Omath { .. }))
        .map(|equation| {
            (
                equation.block,
                equation.item,
                equation.math.expect("a tree"),
            )
        })
        .collect();
    assert_eq!(targets.len(), 3);
    for (block, item, math) in targets.into_iter().rev() {
        // Whatever the tree says, square it.
        let rewritten = parse_tex(&format!("({})^2", to_latex(&math).value)).expect("parses");
        document
            .replace(
                block,
                item,
                Replacement::OMath {
                    math: rewritten,
                    display: false,
                },
            )
            .expect("replaced");
    }
    let equations = document.equations();
    assert_eq!(equations.len(), 5);
    assert!(equations.iter().all(|equation| equation.math.is_some()));
    assert!(
        equations
            .iter()
            .filter(|equation| matches!(equation.kind, EquationKind::Omath { .. }))
            .all(|equation| to_latex(equation.math.as_ref().unwrap())
                .value
                .contains("^2"))
    );
}

#[test]
fn resizing_an_object_preview_rewrites_shape_and_extent() {
    let mut document = open(&realistic_docx());
    let equations = document.equations();
    let equation = &equations[3]; // the first of the two OLE formulas, whose shape has a preview
    document
        .resize_object_preview(equation.block, equation.item, 90.0, 40.0)
        .expect("the shape resizes");
    let xml = document.document_xml();
    assert!(
        xml.contains("width:90.0pt;height:40.0pt"),
        "the shape style carries the natural size"
    );
    assert!(
        xml.contains("dxaOrig=\"1800\""),
        "dxaOrig is 20 twips per point"
    );
    assert!(
        xml.contains("dyaOrig=\"800\""),
        "dyaOrig is 20 twips per point"
    );
}

/// The quoted value of `attribute` in the first tag of `xml` starting with `anchor`.
fn attribute_after(xml: &str, anchor: &str, attribute: &str) -> String {
    let start = xml.find(anchor).expect("the element is present");
    let tag = &xml[start..];
    let opener = format!("{attribute}=\"");
    let at = tag.find(&opener).expect("the attribute is present") + opener.len();
    let rest = &tag[at..];
    let end = rest.find('"').expect("the attribute closes");
    rest[..end].to_owned()
}

/// A new object with a preview: size markup on both carriers, a bound shape, the picture part.
#[test]
fn a_new_object_with_a_preview_carries_its_size_and_a_bound_shape() {
    let mut document = open(&realistic_docx());
    let equation = document.equations().into_iter().next().expect("a formula");
    let picture: &[u8] = b"\x01\x00\x00\x00EMF preview";
    let preview = ImageData {
        bytes: picture.to_vec(),
        extension: "emf".to_owned(),
        content_type: "image/x-emf".to_owned(),
        name: "equation.emf".to_owned(),
        extent_emu: (1_143_000, 508_000),
        baseline_emu: 0,
    };
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Ole {
                math: parse_tex("x+1").unwrap(),
                preferences: mt_mtef::default_preferences(),
                prog_id: None,
                preview: Some(preview),
            },
        )
        .expect("the formula becomes an object");

    let xml = document.document_xml().to_owned();
    assert!(
        xml.contains("w:dxaOrig=\"1800\""),
        "dxaOrig is 20 twips per point: {xml}"
    );
    assert!(
        xml.contains("w:dyaOrig=\"800\""),
        "dyaOrig is 20 twips per point: {xml}"
    );
    assert!(
        xml.contains("width:90.0pt;height:40.0pt"),
        "the shape has the natural size: {xml}"
    );
    let shape_id = attribute_after(&xml, "<v:shape", "id");
    assert_eq!(
        attribute_after(&xml, "<o:OLEObject", "ShapeID"),
        shape_id,
        "the object is bound to its preview shape"
    );
    let preview_rel = attribute_after(&xml, "<v:imagedata", "r:id");
    let part = document
        .relationship_part(&preview_rel)
        .expect("the preview relationship resolves");
    assert_eq!(
        document
            .part(&part)
            .expect("the part reads")
            .expect("the part"),
        picture,
        "the media part holds the given bytes"
    );

    let written = document.into_bytes().expect("written");
    let parts = parts_of(&written);
    let content_types = String::from_utf8_lossy(
        &parts
            .iter()
            .find(|(name, _)| name == "[Content_Types].xml")
            .expect("the content types part")
            .1,
    )
    .into_owned();
    assert!(
        content_types.contains("Extension=\"emf\"") && content_types.contains("image/x-emf"),
        "the preview extension is registered"
    );

    let reopened = open(&written);
    let after = reopened
        .equations()
        .into_iter()
        .next()
        .expect("still a formula");
    assert!(same_tree(
        after.math.as_ref().expect("the stream reads"),
        &parse_tex("x+1").unwrap()
    ));
}

/// An object's preview lowers its run by the preview's baseline, the same way an inline picture
/// does: a preview picture carries no baseline of its own, so the host would otherwise place the
/// object by its box and raise the formula above the text.
#[test]
fn a_new_objects_run_is_lowered_by_its_preview_baseline() {
    let mut document = open(&realistic_docx());
    let equation = document.equations().into_iter().next().expect("a formula");
    let preview = ImageData {
        bytes: util::PNG.to_vec(),
        extension: "png".to_owned(),
        content_type: "image/png".to_owned(),
        name: "lowered.png".to_owned(),
        extent_emu: (9525, 9525),
        // 45720 EMU is 3.6 pt, written in the half-points `w:position` takes: -7 lowers the run.
        baseline_emu: 45_720,
    };
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Ole {
                math: parse_tex("x+1").unwrap(),
                preferences: mt_mtef::default_preferences(),
                prog_id: None,
                preview: Some(preview),
            },
        )
        .expect("the formula becomes an object");
    let xml = document.document_xml().to_owned();
    assert!(
        xml.contains("<w:rPr><w:position w:val=\"-7\"/></w:rPr><w:object"),
        "{xml}"
    );
}

/// A new object without a preview: no shape, no size, still a readable object.
#[test]
fn a_new_object_without_a_preview_writes_no_preview_markup() {
    let body = format!("<w:p>{}</w:p>", util::omml("x+1", false));
    let mut document = open(&minimal_docx(&body));
    let equation = document.equations().into_iter().next().expect("a formula");
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Ole {
                math: parse_tex("x+1").unwrap(),
                preferences: mt_mtef::default_preferences(),
                prog_id: None,
                preview: None,
            },
        )
        .expect("the formula becomes an object");

    let xml = document.document_xml().to_owned();
    assert!(xml.contains("<o:OLEObject"), "the object is written: {xml}");
    assert!(!xml.contains("dxaOrig"), "no size without a preview");
    assert!(!xml.contains("imagedata"), "no preview shape");
    assert!(
        !xml.contains("ShapeID="),
        "no binding to a shape that does not exist"
    );
    let written = document.into_bytes().expect("written");
    let reopened = open(&written);
    let after = reopened
        .equations()
        .into_iter()
        .next()
        .expect("still a formula");
    assert_eq!(
        after.math.as_ref().map(to_latex),
        Some(to_latex(&parse_tex("x+1").unwrap()))
    );
}

/// Rewriting an existing object keeps its shape binding and the object's original size.
#[test]
fn rewriting_an_object_keeps_its_preview_binding_and_size() {
    let mut document = open(&realistic_docx());
    let object = document
        .equations()
        .into_iter()
        .find(|equation| matches!(equation.kind, EquationKind::Ole { .. }))
        .expect("an object formula");
    let before = document.document_xml().to_owned();
    let sizes_before = before.matches("w:dxaOrig=\"1440\"").count();
    let bindings_before = before.matches("ShapeID=\"ole-shape\"").count();
    document
        .replace(
            object.block,
            object.item,
            Replacement::Ole {
                math: parse_tex("x+1").unwrap(),
                preferences: mt_mtef::default_preferences(),
                prog_id: None,
                preview: None,
            },
        )
        .expect("the object is rewritten");

    let xml = document.document_xml().to_owned();
    assert_eq!(
        xml.matches("w:dxaOrig=\"1440\"").count(),
        sizes_before,
        "the object keeps its size"
    );
    assert_eq!(
        xml.matches("ShapeID=\"ole-shape\"").count(),
        bindings_before,
        "the object keeps its preview binding"
    );
    assert!(
        xml.contains("<v:imagedata r:id=\"rId4\""),
        "the preview stays"
    );
    // The preview is the object's own, so its alignment is too: lowering it again would double
    // the shift a metafile preview already carries.
    assert!(!xml.contains("w:position"), "{xml}");
}

/// Rewriting an object keeps the placement its run already carries: the run is what the edit
/// cuts, so an earlier replacement's `w:position` would otherwise be lost and the equation would
/// go back above the text baseline on the second pass.
#[test]
fn rewriting_an_object_keeps_the_placement_of_its_run() {
    let mut document = open(&realistic_docx());
    let object = document
        .equations()
        .into_iter()
        .find(|equation| matches!(equation.kind, EquationKind::Ole { .. }))
        .expect("an object formula");
    let range = {
        let mt_docx::Block::Paragraph(paragraph) = &document.blocks()[object.block] else {
            panic!("not a paragraph");
        };
        paragraph.items[object.item].edit_range()
    };
    // Give the run the placement an earlier pass would have written.
    let run = document.document_xml()[range.clone()].to_owned();
    let open_tag_end = run.find('>').expect("the run opens") + 1;
    let placed = format!(
        "{}<w:rPr><w:position w:val=\"-9\"/></w:rPr>{}",
        &run[..open_tag_end],
        &run[open_tag_end..]
    );
    document
        .splice_range(range, &placed)
        .expect("the document accepts the edit");

    let object = document
        .equations()
        .into_iter()
        .find(|equation| matches!(equation.kind, EquationKind::Ole { .. }))
        .expect("the object is still there");
    document
        .replace(
            object.block,
            object.item,
            Replacement::Ole {
                math: parse_tex("x+1").unwrap(),
                preferences: mt_mtef::default_preferences(),
                prog_id: None,
                preview: None,
            },
        )
        .expect("the object is rewritten");
    let xml = document.document_xml().to_owned();
    assert!(
        xml.contains("<w:rPr><w:position w:val=\"-9\"/></w:rPr><w:object"),
        "{xml}"
    );
}

/// An object whose `ShapeID` is missing still binds to the shape its preview markup names.
#[test]
fn rewriting_an_object_without_a_shape_id_uses_the_preview_shape() {
    let mut document = open(&realistic_docx());
    let xml = document.document_xml().to_owned();
    let broken = xml.replacen(" ShapeID=\"ole-shape\"", "", 1);
    document
        .splice_range(0..xml.len(), &broken)
        .expect("the document accepts the edit");
    let object = document
        .equations()
        .into_iter()
        .find(|equation| matches!(equation.kind, EquationKind::Ole { .. }))
        .expect("an object formula");
    document
        .replace(
            object.block,
            object.item,
            Replacement::Ole {
                math: parse_tex("x+1").unwrap(),
                preferences: mt_mtef::default_preferences(),
                prog_id: None,
                preview: None,
            },
        )
        .expect("the object is rewritten");

    let xml = document.document_xml().to_owned();
    assert_eq!(
        xml.matches("ShapeID=\"ole-shape\"").count(),
        2,
        "the object picks up the preview's shape id: {xml}"
    );
    assert!(
        !xml.contains("_mt_shape_"),
        "no generated shape id is invented"
    );
}

/// New objects stay clear of ids the document already spells.
#[test]
fn generated_shape_ids_avoid_existing_ones() {
    let body = format!(
        "<w:p><w:r><w:t>_mt_shape_1000</w:t></w:r></w:p><w:p>{}</w:p>",
        util::omml("x+1", false)
    );
    let mut document = open(&minimal_docx(&body));
    let equation = document.equations().into_iter().next().expect("a formula");
    let preview = ImageData {
        bytes: util::PNG.to_vec(),
        extension: "png".to_owned(),
        content_type: "image/png".to_owned(),
        name: "equation.png".to_owned(),
        extent_emu: (114_300, 50_800),
        baseline_emu: 0,
    };
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Ole {
                math: parse_tex("x+1").unwrap(),
                preferences: mt_mtef::default_preferences(),
                prog_id: None,
                preview: Some(preview),
            },
        )
        .expect("the formula becomes an object");

    let shape_id = attribute_after(document.document_xml(), "<v:shape", "id");
    assert_ne!(shape_id, "_mt_shape_1000", "the taken id is skipped");
}

/// A document whose object names a preview and an embedding part that is not in the package.
fn object_with_a_missing_part() -> Vec<u8> {
    let document = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
        xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
        xmlns:o=\"urn:schemas-microsoft-com:office:office\"><w:body><w:p><w:r>\
        <w:object w:dxaOrig=\"240\" w:dyaOrig=\"120\">\
        <v:shape xmlns:v=\"urn:schemas-microsoft-com:vml\" id=\"keep-shape\" \
        type=\"#_x0000_t75\" style=\"width:12.0pt;height:6.0pt\">\
        <v:imagedata r:id=\"rIdImg\" o:title=\"\"/></v:shape>\
        <o:OLEObject Type=\"Embed\" ProgID=\"Equation.3\" ShapeID=\"keep-shape\" \
        DrawAspect=\"Content\" ObjectID=\"_old\" r:id=\"rIdOle\"/></w:object>\
        </w:r></w:p></w:body></w:document>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rIdOle\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject\" Target=\"embeddings/missing.bin\"/>\
        <Relationship Id=\"rIdImg\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image1.png\"/>\
        </Relationships>";
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
        <Default Extension=\"png\" ContentType=\"image/png\"/>\
        <Default Extension=\"bin\" ContentType=\"application/vnd.openxmlformats-officedocument.oleObject\"/>\
        <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>";
    util::build_docx(&[
        ("[Content_Types].xml", content_types.as_bytes().to_vec()),
        (
            "_rels/.rels",
            b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
              <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
              <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
                .to_vec(),
        ),
        ("word/document.xml", document.as_bytes().to_vec()),
        ("word/_rels/document.xml.rels", rels.as_bytes().to_vec()),
        ("word/media/image1.png", util::PNG.to_vec()),
    ])
}

/// An object whose data part is missing falls back to a new object and keeps its preview.
#[test]
fn an_unrewritable_object_keeps_its_preview() {
    let mut document = open(&object_with_a_missing_part());
    let equation = document.equations().into_iter().next().expect("an object");
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::Ole {
                math: parse_tex("x+1").unwrap(),
                preferences: mt_mtef::default_preferences(),
                prog_id: None,
                preview: None,
            },
        )
        .expect("the object is replaced");

    let xml = document.document_xml().to_owned();
    assert!(xml.contains("v:imagedata r:id=\"rIdImg\""), "{xml}");
    assert!(xml.contains("id=\"keep-shape\""), "{xml}");
    assert!(xml.contains("ShapeID=\"keep-shape\""), "{xml}");
    assert!(xml.contains("w:dxaOrig=\"240\""), "{xml}");
    assert!(xml.contains("w:dyaOrig=\"120\""), "{xml}");

    let written = document.into_bytes().expect("written");
    let parts = parts_of(&written);
    assert!(
        parts
            .iter()
            .any(|(name, _)| name.starts_with("word/embeddings/oleObject")),
        "a new object part was created"
    );
    assert_eq!(
        parts
            .iter()
            .find(|(name, _)| name == "word/media/image1.png")
            .expect("the preview part")
            .1,
        util::PNG,
        "the original picture is untouched"
    );
}

/// Every preview shape says it stands in for the OLE object beside it, and the shape type those
/// shapes point at is defined once per document however many objects arrive.
#[test]
fn new_object_previews_share_one_shape_type_definition() {
    let body = format!(
        "<w:p>{}</w:p><w:p>{}</w:p>",
        util::omml("a+b", false),
        util::omml("c+d", false)
    );
    let mut document = open(&minimal_docx(&body));
    let preview = || ImageData {
        bytes: util::PNG.to_vec(),
        extension: "png".to_owned(),
        content_type: "image/png".to_owned(),
        name: "equation.png".to_owned(),
        extent_emu: (635_000, 317_500),
        baseline_emu: 0,
    };
    let formulas = document.equations();
    assert_eq!(formulas.len(), 2, "the fixture holds two formulas");
    for equation in formulas.iter().rev() {
        document
            .replace(
                equation.block,
                equation.item,
                Replacement::Ole {
                    math: parse_tex("x+1").unwrap(),
                    preferences: mt_mtef::default_preferences(),
                    prog_id: None,
                    preview: Some(preview()),
                },
            )
            .expect("the formula becomes an object");
    }

    let xml = document.document_xml().to_owned();
    assert_eq!(
        xml.matches("<v:shapetype").count(),
        1,
        "one definition serves every object: {xml}"
    );
    assert_eq!(
        xml.matches("<v:shape ").count(),
        2,
        "each object keeps its own preview shape"
    );
    assert_eq!(
        xml.matches("o:ole=\"\"").count(),
        2,
        "each preview shape is an OLE shape: {xml}"
    );
}

#[test]
fn replacing_with_office_math_reports_the_fields_it_cannot_carry() {
    let mut document = open(&realistic_docx());
    let equation = document
        .equations()
        .into_iter()
        .find(|equation| matches!(equation.kind, EquationKind::Omath { .. }))
        .expect("the fixture has an Office Math formula");
    let math = mt_core::Math::new(mt_core::Node::Styled(Box::new(
        mt_core::Styled::new(mt_core::Node::variable('x')).with_size(mt_core::Size::delta(2.0)),
    )));
    document
        .replace(
            equation.block,
            equation.item,
            Replacement::OMath {
                math,
                display: false,
            },
        )
        .expect("the replacement writes");
    assert!(
        document
            .losses()
            .iter()
            .any(|loss| loss.field == "Styled.size"),
        "{:?}",
        document.losses()
    );
}
