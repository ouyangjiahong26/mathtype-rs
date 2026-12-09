//! A host that owns `word/document.xml` takes a formula object apart and puts it back through the
//! converters alone.
//!
//! Nothing here opens a container: the document is the parts a host with its own container reader
//! holds, by name, so the test links neither `mt-docx` nor `zip`. The host is the only writer of
//! the main part and addresses it by its own coordinates. `mt-mtef` and `mt-omml` move the equation
//! between the object's compound file, the equation tree and the Office Math fragment.

use std::collections::BTreeMap;
use std::ops::Range;

use mt_core::{Class, Font, Frac, Math, Node, Scripts};
use mt_mtef::{
    create_ole, parse as parse_mtef, read_from_ole, write as write_mtef, write_into_ole,
};
use mt_omml::{parse as parse_omml, write as write_omml};

/// The parts of a document, by name, as a host holds them after reading the container.
type Parts = BTreeMap<String, Vec<u8>>;

const CONTENT_TYPES: &str = "[Content_Types].xml";
const ROOT_RELATIONSHIPS: &str = "_rels/.rels";
const DOCUMENT: &str = "word/document.xml";
const RELATIONSHIPS: &str = "word/_rels/document.xml.rels";
const STYLES: &str = "word/styles.xml";
const PREVIEW: &str = "word/media/image1.png";
const EMBEDDING: &str = "word/embeddings/oleObject1.bin";
/// The identity of the formula object in the main part.
const OBJECT_ID: &str = "_1370045832";

/// The namespaces a Word main part carries.
const NAMESPACES: &str = concat!(
    "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" ",
    "xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" ",
    "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
    "xmlns:v=\"urn:schemas-microsoft-com:vml\" ",
    "xmlns:o=\"urn:schemas-microsoft-com:office:office\""
);

/// The document as the host holds it while it edits.
struct Host {
    parts: Parts,
    /// The markup of each object the host took out of the main part, by object id.
    kept: BTreeMap<String, String>,
}

impl Host {
    fn new(parts: Parts) -> Self {
        Self {
            parts,
            kept: BTreeMap::new(),
        }
    }

    /// The main part, as edited so far.
    fn document(&self) -> &str {
        std::str::from_utf8(&self.parts[DOCUMENT]).expect("the main part is text")
    }

    /// The part a relationship of the main part points at, through the host's own relationship
    /// table.
    fn part_named(&self, id: &str) -> String {
        let relationships =
            std::str::from_utf8(&self.parts[RELATIONSHIPS]).expect("the relationships are text");
        let relationship = enclosing(
            relationships,
            only(relationships, &format!("Id=\"{id}\"")),
            "<Relationship",
            "/>",
        );
        format!("word/{}", attribute(&relationships[relationship], "Target"))
    }

    /// Replaces a byte range of the main part. The host is its only writer.
    fn replace(&mut self, range: Range<usize>, with: &str) {
        let mut xml = self.document().to_owned();
        xml.replace_range(range, with);
        self.parts.insert(DOCUMENT.to_owned(), xml.into_bytes());
    }

    /// Turns the object `object_id` names into the Office Math the host can edit, and returns the
    /// equation. `None`, with the document untouched, when the object's part holds no equation.
    fn object_to_office_math(&mut self, object_id: &str) -> Option<Math> {
        let xml = self.document();
        let object = object_range(xml, object_id);
        let run = run_holding(xml, object.clone());
        let markup = xml[object].to_owned();
        let ole = &markup[element(&markup, "<o:OLEObject", "/>")];
        let compound = self.parts[&self.part_named(attribute(ole, "r:id"))].clone();
        let stream = read_from_ole(&compound).expect("the part reads")?;
        let math = parse_mtef(&stream).expect("the equation reads");
        self.replace(run, &write_omml(&math).into_value());
        self.kept.insert(object_id.to_owned(), markup);
        Some(math)
    }

    /// Puts the object `object_id` named back where the Office Math `fragment` is, with the
    /// equation the fragment spells.
    fn office_math_to_object(&mut self, object_id: &str, fragment: &str) {
        let markup = self
            .kept
            .remove(object_id)
            .expect("the host kept this object");
        let math = parse_omml(fragment).expect("the fragment reads");
        let ole = &markup[element(&markup, "<o:OLEObject", "/>")];
        let part = self.part_named(attribute(ole, "r:id"));
        let compound = write_into_ole(&self.parts[&part], &write_mtef(&math).into_value())
            .expect("the equation is replaced");
        self.parts.insert(part, compound);
        let at = only(self.document(), fragment);
        self.replace(at..at + fragment.len(), &format!("<w:r>{markup}</w:r>"));
    }
}

/// The one place `needle` occurs in `haystack`.
fn only(haystack: &str, needle: &str) -> usize {
    let at = haystack
        .find(needle)
        .unwrap_or_else(|| panic!("{needle} is not in {haystack}"));
    assert!(
        !haystack[at + needle.len()..].contains(needle),
        "{needle} occurs more than once"
    );
    at
}

/// The range of the one element in `xml` that opens with `open`.
fn element(xml: &str, open: &str, close: &str) -> Range<usize> {
    let start = only(xml, open);
    let end = start
        + xml[start..]
            .find(close)
            .unwrap_or_else(|| panic!("no {close} after {start}"))
        + close.len();
    start..end
}

/// The range of the element around `at`: from the nearest `open` before `at` to the first
/// `close` after it.
fn enclosing(xml: &str, at: usize, open: &str, close: &str) -> Range<usize> {
    let start = xml[..at]
        .rfind(open)
        .unwrap_or_else(|| panic!("no {open} before {at}"));
    let end = at
        + xml[at..]
            .find(close)
            .unwrap_or_else(|| panic!("no {close} after {at}"))
        + close.len();
    start..end
}

/// The value of `name` on the tag `markup`, which sets it once.
fn attribute<'a>(markup: &'a str, name: &str) -> &'a str {
    let needle = format!("{name}=\"");
    let start = only(markup, &needle) + needle.len();
    let end = start + markup[start..].find('"').expect("the value closes");
    &markup[start..end]
}

/// The range of the object `object_id` names in the main part.
fn object_range(xml: &str, object_id: &str) -> Range<usize> {
    enclosing(
        xml,
        only(xml, &format!("ObjectID=\"{object_id}\"")),
        "<w:object",
        "</w:object>",
    )
}

/// The run holding the object at `object`, which must be alone in it.
fn run_holding(xml: &str, object: Range<usize>) -> Range<usize> {
    let start = xml[..object.start]
        .rfind("<w:r>")
        .expect("the object sits in a run");
    assert_eq!(
        start + "<w:r>".len(),
        object.start,
        "the run holds the object alone"
    );
    let end =
        object.end + xml[object.end..].find("</w:r>").expect("the run closes") + "</w:r>".len();
    start..end
}

/// A document with one MathType object between text, a native formula and the parts around them.
fn document() -> Parts {
    let parts: [(&str, Vec<u8>); 7] = [
        (CONTENT_TYPES, content_types().into_bytes()),
        (ROOT_RELATIONSHIPS, root_relationships().into_bytes()),
        (DOCUMENT, main_part().into_bytes()),
        (RELATIONSHIPS, relationships().into_bytes()),
        (STYLES, satellite("styles")),
        (
            PREVIEW,
            b"the preview picture, as the host read it".to_vec(),
        ),
        (
            EMBEDDING,
            create_ole(&write_mtef(&object_equation()).into_value()).expect("a compound file"),
        ),
    ];
    parts
        .into_iter()
        .map(|(name, bytes)| (name.to_owned(), bytes))
        .collect()
}

/// The equation the object holds: a over b, plus c.
fn object_equation() -> Math {
    Math::new(Node::row([
        Node::Frac(Box::new(Frac::new(
            Node::variable('a'),
            Node::variable('b'),
        ))),
        Node::symbol('+', Class::Bin),
        Node::variable('c'),
    ]))
}

/// What the host's editor makes of it: x squared, plus one.
fn edited_equation() -> Math {
    Math::new(Node::row([
        Node::Scripts(Box::new(Scripts::attach(
            Node::variable('x'),
            None,
            Some(Node::char_with('2', Class::Ord, Font::Upright)),
        ))),
        Node::symbol('+', Class::Bin),
        Node::char_with('1', Class::Ord, Font::Upright),
    ]))
}

/// The main part: text around the object, a native formula in its own paragraph, and a section.
fn main_part() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <w:document {NAMESPACES}><w:body>\
         <w:p><w:r><w:t xml:space=\"preserve\">The ratio of two lengths, </w:t></w:r>{}\
         <w:r><w:t xml:space=\"preserve\"> is what the object holds.</w:t></w:r></w:p>\
         <w:p><m:oMath><m:r><m:t>y</m:t></m:r></m:oMath></w:p>\
         <w:p><w:r><w:t>Plain text.</w:t></w:r></w:p>\
         <w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/></w:sectPr>\
         </w:body></w:document>",
        object_run(),
    )
}

/// The run holding the formula object, the way Word writes a MathType object with its preview.
fn object_run() -> String {
    format!(
        "<w:r><w:object w:dxaOrig=\"1440\" w:dyaOrig=\"288\">\
         <v:shapetype id=\"_x0000_t75\" coordsize=\"21600,21600\" o:spt=\"75\" o:preferrelative=\"1\"\
         path=\"m@4@5l@4@11@9@11@9@5xe\" filled=\"f\" stroked=\"f\"/>\
         <v:shape id=\"_x0000_i1025\" type=\"#_x0000_t75\" style=\"width:72pt;height:28.8pt\">\
         <v:imagedata r:id=\"rId4\" o:title=\"\"/></v:shape>\
         <o:OLEObject Type=\"Embed\" ProgID=\"Equation.DSMT4\" ShapeID=\"_x0000_i1025\"\
         DrawAspect=\"Content\" ObjectID=\"{OBJECT_ID}\" r:id=\"rId5\"/></w:object></w:r>"
    )
}

/// The main part's relationships: the styles, the object's preview picture and its compound file.
fn relationships() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
     <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
     <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
     <Relationship Id=\"rId4\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image1.png\"/>\
     <Relationship Id=\"rId5\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject\" Target=\"embeddings/oleObject1.bin\"/>\
     </Relationships>"
        .to_owned()
}

/// The content types of the parts the document is made of.
fn content_types() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
     <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
     <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
     <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
     <Default Extension=\"bin\" ContentType=\"application/vnd.openxmlformats-officedocument.oleObject\"/>\
     <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
     </Types>"
        .to_owned()
}

/// The relationships of the package, which name the main part.
fn root_relationships() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
     <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
     <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
     </Relationships>"
        .to_owned()
}

/// A part the document needs and no edit touches, empty but for its root element.
fn satellite(name: &str) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:{name} xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>"
    )
    .into_bytes()
}

/// A host that edits Office Math but not MathType objects turns the object into the `m:oMath` of
/// its equation. The main part changes where the object's run was and nowhere else, and every
/// other part keeps its bytes.
#[test]
fn an_object_becomes_office_math_through_the_converters_alone() {
    let fixture = document();
    let mut host = Host::new(fixture.clone());
    let before = host.document().to_owned();
    let run = run_holding(&before, object_range(&before, OBJECT_ID));

    let math = host
        .object_to_office_math(OBJECT_ID)
        .expect("the object holds an equation");

    assert_eq!(math, object_equation(), "the equation the host now edits");
    let after = host.document();
    let fragment = &after[element(after, "<m:oMath xmlns:m=", "</m:oMath>")];
    assert_eq!(
        parse_omml(fragment).expect("the fragment reads back"),
        object_equation(),
        "the main part carries the equation"
    );
    assert_eq!(
        &after[..run.start],
        &before[..run.start],
        "the text before the object"
    );
    assert_eq!(
        &after[run.start + fragment.len()..],
        &before[run.end..],
        "the text after the object"
    );
    for (name, bytes) in &fixture {
        if name != DOCUMENT {
            assert_eq!(&host.parts[name], bytes, "{name} changed");
        }
    }
}

/// The host edits the equation and hands the document back. The `m:oMath` becomes the object
/// again, with the edited equation in its compound file and the preview relationship it had, and
/// only the main part's run and the embedding part differ from the document the host read.
#[test]
fn an_edited_equation_goes_back_into_its_object_with_its_preview() {
    let fixture = document();
    let mut host = Host::new(fixture.clone());
    host.object_to_office_math(OBJECT_ID)
        .expect("the object holds an equation");
    let before = host.document().to_owned();
    let formula = element(&before, "<m:oMath xmlns:m=", "</m:oMath>");

    // The host's editor replaces the equation and writes its fragment into the host's tree.
    let edited = write_omml(&edited_equation()).into_value();
    host.replace(formula.clone(), &edited);
    host.office_math_to_object(OBJECT_ID, &edited);

    let after = host.document();
    let object = object_range(after, OBJECT_ID);
    let run = run_holding(after, object.clone());
    assert_eq!(
        &after[..run.start],
        &before[..formula.start],
        "the text before the formula"
    );
    assert_eq!(
        &after[run.end..],
        &before[formula.end..],
        "the text after the formula"
    );

    let markup = &after[object];
    let ole = &markup[element(markup, "<o:OLEObject", "/>")];
    assert_eq!(
        attribute(ole, "ProgID"),
        "Equation.DSMT4",
        "the object is still MathType's"
    );
    let shape = &markup[element(markup, "<v:shape ", ">")];
    assert_eq!(
        attribute(ole, "ShapeID"),
        attribute(shape, "id"),
        "the preview shape"
    );

    let imagedata = &markup[element(markup, "<v:imagedata", "/>")];
    assert_eq!(
        host.part_named(attribute(imagedata, "r:id")),
        PREVIEW,
        "the preview relationship"
    );
    assert_eq!(
        host.part_named(attribute(ole, "r:id")),
        EMBEDDING,
        "the object relationship"
    );

    let stream = read_from_ole(&host.parts[EMBEDDING])
        .expect("the part reads")
        .expect("it holds an equation");
    assert_eq!(
        parse_mtef(&stream).expect("the equation reads"),
        edited_equation(),
        "the object holds what the host's editor made"
    );

    for name in [
        CONTENT_TYPES,
        ROOT_RELATIONSHIPS,
        RELATIONSHIPS,
        STYLES,
        PREVIEW,
    ] {
        assert_eq!(host.parts[name], fixture[name], "{name} changed");
    }
}

/// An object whose part holds no equation, an embedded workbook for instance, is not a formula the
/// host can take over: nothing changes.
#[test]
fn an_object_without_an_equation_is_left_alone() {
    let mut host = Host::new(document());
    host.parts
        .insert(EMBEDDING.to_owned(), b"not a compound file".to_vec());
    let before = host.parts.clone();

    assert_eq!(
        host.object_to_office_math(OBJECT_ID),
        None,
        "the object holds no equation"
    );

    assert_eq!(host.parts, before, "the document is as the host read it");
}
