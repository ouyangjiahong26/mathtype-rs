//! The pure fragment builders compile and work without the editor feature.

use crate::*;

#[test]
fn fragments_render_without_the_editor_feature() {
    let bookmark = bookmark_name(100_001);
    let paragraph =
        numbered_paragraph("<m:oMath/>", NumberStyle::Chapter, Side::Left, &bookmark, 1);
    assert!(paragraph.contains("SEQ MTChap"));
    assert!(paragraph.contains("w:name=\"ZEqnNum100001\""));
    assert_eq!(numbered_in_xml(&paragraph).len(), 1);

    let reference = reference_runs(&bookmark, 1);
    assert!(reference.contains("REF ZEqnNum100001"));
    assert!(break_paragraph(BreakKind::Chapter, 2).contains("SEQ MTChap \\r 2"));
    assert_eq!(
        parse_settings("<w:t>MTNumberStyle=section;MTNumberSide=left</w:t>"),
        (NumberStyle::Section, Side::Left)
    );
}
