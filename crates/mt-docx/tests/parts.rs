//! Adding a part with its relationship and content type, the way a footer is added.

mod util;

use util::{minimal_docx, open};

const FOOTER: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:ftr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:p/></w:ftr>";
const FOOTER_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml";

#[test]
fn an_added_part_gets_a_relationship_and_a_content_type() {
    let mut document = open(&minimal_docx("<w:p/>"));
    let id = document
        .add_part(
            "word/footer1.xml",
            FOOTER.as_bytes().to_vec(),
            FOOTER_TYPE,
            mt_docx::kinds::FOOTER,
        )
        .expect("the part is added");

    assert_eq!(
        document.relationship_part(&id).as_deref(),
        Some("word/footer1.xml")
    );
    assert_eq!(
        document
            .part("word/footer1.xml")
            .expect("the part is there")
            .expect("readable"),
        FOOTER.as_bytes()
    );
    let written = document.into_bytes().expect("written back");
    let reopened = open(&written);
    let types = reopened
        .part("[Content_Types].xml")
        .expect("content types")
        .expect("readable");
    let types = String::from_utf8(types).expect("utf-8");
    assert!(
        types.contains("PartName=\"/word/footer1.xml\"") && types.contains(FOOTER_TYPE),
        "{types}"
    );
    assert_eq!(
        reopened
            .part("word/footer1.xml")
            .expect("the part survives")
            .expect("readable"),
        FOOTER.as_bytes()
    );
    assert_eq!(
        reopened.relationship_part(&id).as_deref(),
        Some("word/footer1.xml")
    );
}
