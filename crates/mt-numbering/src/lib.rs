//! Equation numbering and cross-references for Word documents, built from Word fields (#11).
//!
//! Numbering is not computed here — it is *asked of Word*. Every number is a SEQ field, every
//! chapter/section label reads counters that chapter/section break fields reset, and every
//! cross-reference is a REF field pointing at the bookmark wrapped around a number. Word (or
//! any host with a field engine, such as `wordcraft-cli`) recomputes the text when fields are
//! updated, so numbers stay correct after the document is closed, reopened, and edited.
//!
//! The field spellings, in OOXML terms:
//!
//! * **Numbering** — the visible part is one or more SEQ fields, one per counter the style
//!   shows, spelled by [`label_field_codes`]: plain `(n)`, `chapter` `(c.n)`, `section`
//!   `(c.s.n)` — the full triple of the issue — and `paragraph` `(n)`, where `\s 1` makes Word
//!   restart the counter at every Heading 1. Every counter the label repeats is read with `\c`
//!   (repeat the most recent number without incrementing): they are advanced only by the break
//!   fields and the hidden index, so the label cannot drift. The codes render two ways, one per
//!   way a host takes content: real fields through `Fields.Add` (what the Word add-in inserts,
//!   where the equation field itself advances the counter) and the run markup of
//!   [`numbered_inline`], whose document-XML spelling wraps the label in a `MACROBUTTON
//!   MTPlaceRef` whose display is `{SEQ MTEqn \h}`, a hidden per-equation index the macro can
//!   read. In that markup the index is what advances the equation counter, so the label repeats
//!   it with `\c`; advancing twice would skip every other number.
//! * **Breaks** — a hidden paragraph MathType reads as an equation section:
//!   `MACROBUTTON MTEditEquationSection2` wraps `SEQ MTChap \r m`, `SEQ MTSec \r k` and
//!   `SEQ MTEqn \r 0`, so the first equation after a break is number 1 of the new
//!   chapter/section, and MathType's own number insertion in the host takes the same counters.
//!   The plain reset paragraph of [`break_paragraph`] carries the same SEQ resets for hosts
//!   that only insert fields.
//! * **Cross-reference** — `REF <bookmark> \h` on the `ZEqnNum` bookmark wrapping each number,
//!   `\h` making it a live hyperlink; updating fields refreshes the text. The bookmark sits
//!   inside the `MACROBUTTON MTPlaceRef` display, around the visible label and its parentheses,
//!   which is where MathType keeps it: its renumbering command deletes and rebuilds the display
//!   and only bookmarks inside that range survive.
//!
//! The style and side choices persist as a hidden run inside the `MTNumberSettings` bookmark at
//! the head of the document — plain Word content, so it survives any host's resave (a custom
//! part or a foreign element in `settings.xml` would not reliably). Reading finds no marker
//! back, the defaults are plain numbering on the right.
//!
//! Enumeration ([`enumerate`]) scans `word/document.xml` for the numbering fields and reports
//! each with its document-order number and bookmark, which is how a caller picks a target for a
//! cross-reference.

#![forbid(unsafe_code)]

#[cfg(all(test, not(feature = "editor")))]
mod fragment_tests;
#[cfg(all(test, feature = "editor"))]
mod tests;

#[cfg(feature = "editor")]
use mt_core::Math;
#[cfg(feature = "editor")]
use mt_docx::{Document, DocxError, Position};

/// The SEQ counter that numbers equations.
const EQN_COUNTER: &str = "MTEqn";
/// The SEQ counter a chapter break advances.
const CHAPTER_COUNTER: &str = "MTChap";
/// The SEQ counter a section break advances.
const SECTION_COUNTER: &str = "MTSec";
/// The macrobutton wrapper that carries each number, as in the issue.
const PLACE_MACRO: &str = "MTPlaceRef";
/// The macrobutton that wraps a MathType equation section's counter resets.
const EQUATION_SECTION_MACRO: &str = "MTEditEquationSection2";
/// Prefix of the bookmark around each number; cross-references point at it. MathType names
/// these `ZEqnNum` followed by six digits.
pub const BOOKMARK_PREFIX: &str = "ZEqnNum";
/// First number MathType gives a `ZEqnNum` bookmark.
pub const BOOKMARK_NUMBER_MIN: usize = 100_000;
/// Last number MathType gives a `ZEqnNum` bookmark.
pub const BOOKMARK_NUMBER_MAX: usize = 999_999;
/// Name of the bookmark that carries the persisted settings.
#[cfg(feature = "editor")]
const SETTINGS_BOOKMARK: &str = "MTNumberSettings";
/// Where the number's tab stop sits: the right margin of an A4 page with 3 cm side margins,
/// in twentieths of a point.
const MARGIN_TAB: i64 = 8296;
/// The center tab of a numbered paragraph: the middle of the text area, where the equation
/// sits. The number keeps its own stop at the side edge.
const CENTER_TAB: i64 = MARGIN_TAB / 2;

/// How the tab stop that carries a number is aligned.
///
/// A right-side number sits at the right margin behind a right-aligned stop. The raw-XML
/// layout also writes a center stop for the equation; the host-field side sets that on the
/// paragraph separately. `tab_alignment` names only the number's stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAlignment {
    /// At the left edge, the tab's own position.
    Left,
    /// At the right margin, the number's right edge on it.
    Right,
}

impl TabAlignment {
    /// Word's `WdTabAlignment` value, for hosts that set the stop through the object model.
    pub fn word_value(self) -> i32 {
        match self {
            TabAlignment::Left => 0,
            TabAlignment::Right => 2,
        }
    }
}

/// How the number's tab stop is aligned, per side.
pub fn tab_alignment(side: Side) -> TabAlignment {
    match side {
        Side::Right => TabAlignment::Right,
        Side::Left => TabAlignment::Left,
    }
}

/// The tab stop's position in twentieths of a point, for a paragraph that carries no page of
/// its own: the right margin for a right-side number, the left edge for a left-side one.
///
/// The raw-XML layout writes a center stop beside the number's stop; this helper still names
/// the number's own stop for hosts that set stops through their object model.
pub fn tab_position_twips(side: Side) -> i64 {
    match side {
        Side::Right => MARGIN_TAB,
        Side::Left => 0,
    }
}

/// How a number is composed. Each style is one spelling of the SEQ fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberStyle {
    /// `(n)` — a single counter over the whole document.
    Plain,
    /// `(c.n)` — chapter counter, a dot, equation counter.
    Chapter,
    /// `(c.s.n)` — the full composite of the issue: chapter, section, equation.
    Section,
    /// `(n)` restarted at every Heading 1, by SEQ's `\s 1`.
    Paragraph,
}

impl NumberStyle {
    /// The style a `plain|chapter|section|paragraph` word names.
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "plain" => Some(Self::Plain),
            "chapter" => Some(Self::Chapter),
            "section" => Some(Self::Section),
            "paragraph" => Some(Self::Paragraph),
            _ => None,
        }
    }

    /// The word that names this style.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Chapter => "chapter",
            Self::Section => "section",
            Self::Paragraph => "paragraph",
        }
    }
}

/// Which side of the equation the number sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The equation, a right tab, the number at the margin.
    Right,
    /// The number at the left margin, a tab, the equation.
    Left,
}

impl Side {
    /// The side a `right|left` word names.
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "right" => Some(Self::Right),
            "left" => Some(Self::Left),
            _ => None,
        }
    }

    /// The word that names this side.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Left => "left",
        }
    }
}

/// A break that resets the counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakKind {
    /// Advance the chapter counter and restart the equation counter.
    Chapter,
    /// Advance the section counter and restart the equation counter.
    Section,
}

impl BreakKind {
    /// The SEQ counter this break advances.
    const fn counter(self) -> &'static str {
        match self {
            Self::Chapter => CHAPTER_COUNTER,
            Self::Section => SECTION_COUNTER,
        }
    }

    /// The word that names this break.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Chapter => "chapter",
            Self::Section => "section",
        }
    }
}

/// One chapter or section break paragraph found in a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Break {
    /// The break's 1-based number in document order, chapter and section breaks counted
    /// together.
    pub number: usize,
    /// The block of the paragraph the break is.
    pub block: usize,
    /// The chapter reset value, when the paragraph carries one.
    pub chapter: Option<usize>,
    /// The section reset value, when the paragraph carries one.
    pub section: Option<usize>,
}

/// One numbered equation found in a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberedEquation {
    /// The number in document order, 1-based: the third numbering field found.
    pub number: usize,
    /// The block of the paragraph the field sits in.
    pub block: usize,
    /// The bookmark wrapped around the number, what a cross-reference points at.
    pub bookmark: String,
}

/// Which numbered equation a cross-reference points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceTarget {
    /// The most recently inserted numbering field.
    Latest,
    /// The field with this document-order number, 1-based.
    Number(usize),
}

// ------------------------------------------------------------------ field XML

/// Escapes the characters that cannot appear in XML character data.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A run of text, hidden when asked.
fn text_run(text: &str, hidden: bool) -> String {
    let properties = if hidden {
        "<w:rPr><w:vanish/></w:rPr>".to_owned()
    } else {
        Default::default()
    };
    format!(
        "<w:r>{properties}<w:t xml:space=\"preserve\">{}</w:t></w:r>",
        escaped(text)
    )
}

/// A run holding a tab character.
fn tab_run() -> String {
    "<w:r><w:tab/></w:r>".to_owned()
}

/// A run holding one piece of field instruction text.
fn instr_run(instr: &str) -> String {
    format!(
        "<w:r><w:instrText xml:space=\"preserve\">{}</w:instrText></w:r>",
        escaped(instr)
    )
}

/// A run holding one field character.
fn fldchar(kind: &str) -> String {
    format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>")
}

/// A whole field as runs: instruction, separator, cached result, end.
fn field_runs(instr: &str, cached: &str, cached_hidden: bool) -> String {
    format!(
        "{}{}{}{}{}",
        fldchar("begin"),
        instr_run(instr),
        fldchar("separate"),
        text_run(cached, cached_hidden),
        fldchar("end")
    )
}

/// The visible label of a numbering field, per style, without the wrapper.
///
/// The codes come from [`repeated_label_field_codes`], because the hidden index of the markup
/// already advanced the equation counter; `numbers` holds the cached result of each code, in
/// the codes' order, and the label's parentheses and dots are text runs.
fn label_runs(style: NumberStyle, numbers: &[usize]) -> String {
    let fields: Vec<String> = repeated_label_field_codes(style)
        .iter()
        .zip(numbers.iter().copied())
        .map(|(code, number)| field_runs(&format!(" {code} "), &number.to_string(), false))
        .collect();
    format!(
        "{}{}{}",
        text_run("(", false),
        fields.join(&text_run(".", false)),
        text_run(")", false)
    )
}

/// The label codes of the run markup: every counter repeats its current value, including the
/// equation one, which [`index_field_code`] advances.
fn repeated_label_field_codes(style: NumberStyle) -> Vec<String> {
    label_field_codes(style)
        .into_iter()
        .map(|code| {
            if code.starts_with(&format!("SEQ {EQN_COUNTER} ")) {
                format!("SEQ {EQN_COUNTER} \\c \\* ARABIC")
            } else {
                code
            }
        })
        .collect()
}

/// The hidden per-equation index field of the run markup: the counter MathType's macro reads
/// and the one the label repeats.
fn index_field_code(style: NumberStyle) -> String {
    match style {
        NumberStyle::Paragraph => format!("SEQ {EQN_COUNTER} \\s 1 \\h"),
        NumberStyle::Plain | NumberStyle::Chapter | NumberStyle::Section => {
            format!("SEQ {EQN_COUNTER} \\h")
        }
    }
}

/// The cached counters a style's label shows, in the order of [`label_field_codes`].
fn cached_numbers(
    style: NumberStyle,
    chapter: usize,
    section: usize,
    equation: usize,
) -> Vec<usize> {
    match style {
        NumberStyle::Plain | NumberStyle::Paragraph => vec![equation],
        NumberStyle::Chapter => vec![chapter, equation],
        NumberStyle::Section => vec![chapter, section, equation],
    }
}

/// The numbering field of the issue, as runs: a `MACROBUTTON MTPlaceRef` wrapper whose display
/// is the hidden equation index `{SEQ MTEqn \h}` followed by the style's label.
pub fn numbering_field_runs(style: NumberStyle) -> String {
    numbering_field_runs_at(style, 1, 1, 1)
}

/// The same field with the numbers it will show before any host updates it.
///
/// A freshly written document has no field engine behind it, so every visible counter carries
/// the value the numbering sequence gives it: `equation` for plain and paragraph styles, and
/// chapter and section values for the composite styles. Word replaces the cached text when it
/// updates the fields; until then the document reads like an updated one.
pub fn numbering_field_runs_at(
    style: NumberStyle,
    chapter: usize,
    section: usize,
    equation: usize,
) -> String {
    field_runs_with(
        style,
        &cached_numbers(style, chapter, section, equation),
        None,
    )
}

/// The same field with the cross-reference bookmark inside the `MACROBUTTON` display, wrapping
/// the visible label and its parentheses.
///
/// This is MathType's own position. Its renumbering command selects the label fields and the
/// character after them, deletes the old number, and restores the bookmarks found in that
/// range, so a bookmark around the whole field is lost on every update.
pub fn bookmarked_numbering_field_runs_at(
    style: NumberStyle,
    chapter: usize,
    section: usize,
    equation: usize,
    bookmark: &str,
    id: i32,
) -> String {
    field_runs_with(
        style,
        &cached_numbers(style, chapter, section, equation),
        Some((bookmark, id)),
    )
}

/// The field runs shared by both spellings; `bookmark` wraps the label when given.
fn field_runs_with(style: NumberStyle, numbers: &[usize], bookmark: Option<(&str, i32)>) -> String {
    let label = label_runs(style, numbers);
    let label = match bookmark {
        Some((name, id)) => bookmark_runs(name, id, &label),
        None => label,
    };
    format!(
        "{}{}{}{}{}",
        fldchar("begin"),
        instr_run(&format!(" MACROBUTTON {PLACE_MACRO} ")),
        field_runs(&format!(" {} ", index_field_code(style)), "1", true),
        label,
        fldchar("end")
    )
}

/// The numbering field as a `w:fldSimple`, the spelling a single SEQ fits.
///
/// Only the plain and paragraph styles are one field; the chapter and section labels nest SEQ
/// inside SEQ, which `fldSimple` cannot express, so they ask for the complex form.
pub fn numbering_field_simple(style: NumberStyle) -> Option<String> {
    let instr = match style {
        NumberStyle::Plain => format!(" SEQ {EQN_COUNTER} \\* ARABIC "),
        NumberStyle::Paragraph => format!(" SEQ {EQN_COUNTER} \\s 1 \\* ARABIC "),
        _ => return None,
    };
    Some(format!(
        "<w:fldSimple w:instr=\"{}\"><w:r><w:t xml:space=\"preserve\">(1)</w:t></w:r></w:fldSimple>",
        escaped(&instr)
    ))
}

/// A bookmark wrapping `inner`.
pub fn bookmark_runs(name: &str, id: i32, inner: &str) -> String {
    format!(
        "<w:bookmarkStart w:id=\"{id}\" w:name=\"{}\"/>{}<w:bookmarkEnd w:id=\"{id}\"/>",
        escaped(name),
        inner
    )
}

/// The paragraph properties of a numbered paragraph: the center stop that holds the equation
/// and, on the right, the stop that holds the number.
fn tabs_properties(side: Side) -> String {
    match side {
        Side::Right => format!(
            "<w:tabs><w:tab w:val=\"center\" w:pos=\"{CENTER_TAB}\"/>\
             <w:tab w:val=\"right\" w:pos=\"{MARGIN_TAB}\"/></w:tabs>"
        ),
        Side::Left => format!("<w:tabs><w:tab w:val=\"center\" w:pos=\"{CENTER_TAB}\"/></w:tabs>"),
    }
}

/// The tab-stop properties alone, for splicing into an existing `w:pPr`.
pub fn tabs_runs(side: Side) -> String {
    tabs_properties(side)
}

/// A whole `w:pPr` with the tab stop, for a paragraph that has no properties.
pub fn tabs_paragraph_properties(side: Side) -> String {
    format!("<w:pPr>{}</w:pPr>", tabs_properties(side))
}

/// Equation, tab, and number as run-level markup, the number carrying its bookmark.
///
/// `math_xml` is a whole `m:oMath` element, as `mt_omml::write` produces.
pub fn numbered_inline(
    math_xml: &str,
    style: NumberStyle,
    side: Side,
    bookmark: &str,
    id: i32,
) -> String {
    let number = bookmarked_numbering_field_runs_at(style, 1, 1, 1, bookmark, id);
    match side {
        Side::Right => format!("{}{math_xml}{}{number}", tab_run(), tab_run()),
        Side::Left => format!("{number}{}{math_xml}", tab_run()),
    }
}

/// The paragraph of a numbered equation, tab stop included, ready to insert at
/// [`Position::BodyEnd`].
pub fn numbered_paragraph(
    math_xml: &str,
    style: NumberStyle,
    side: Side,
    bookmark: &str,
    id: i32,
) -> String {
    format!(
        "<w:p>{}{}</w:p>",
        tabs_paragraph_properties(side),
        numbered_inline(math_xml, style, side, bookmark, id)
    )
}

/// The same paragraph with the tab stop written into its properties — the shape a host that
/// inserts raw XML (`Range.InsertXML` in Word) needs, because there is no paragraph to borrow
/// properties from.
pub fn numbered_paragraph_standalone(
    math_xml: &str,
    style: NumberStyle,
    side: Side,
    bookmark: &str,
    id: i32,
) -> String {
    format!(
        "<w:p xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{}{}</w:p>",
        tabs_paragraph_properties(side),
        numbered_inline(math_xml, style, side, bookmark, id)
    )
}

/// Paragraph properties that hide the paragraph mark, so a paragraph of hidden fields takes no
/// line on the page.
fn hidden_paragraph_properties() -> &'static str {
    "<w:pPr><w:rPr><w:vanish/></w:rPr></w:pPr>"
}

/// The hidden paragraph of reset fields a chapter or section break inserts.
///
/// `value` is the counter value the break resets to. A new break takes one past the preceding
/// break of its kind ([`next_break_value`]), so a break edited or deleted earlier cannot make
/// the next one repeat a value. The equation counter is reset to 0, so the next equation is
/// number 1 of the new chapter or section.
pub fn break_paragraph(kind: BreakKind, value: usize) -> String {
    // The codes come from [`break_field_codes`], so the two renderings cannot drift apart; the
    // cached results are the reset values the paragraph shows while fields are unupdated.
    let cached = [value.to_string(), "0".to_string()];
    let fields: String = break_field_codes(kind, value)
        .iter()
        .zip(cached.iter())
        .map(|(code, cached)| field_runs(&format!(" {code} "), cached, true))
        .collect();
    // The mark is hidden too: the reset fields themselves are hidden runs, and a visible mark
    // would still take a line between the heading and the content that follows.
    format!("<w:p>{}{fields}</w:p>", hidden_paragraph_properties())
}

/// The same break paragraph with namespaces declared, for raw-XML insertion into a host.
pub fn break_paragraph_standalone(kind: BreakKind, value: usize) -> String {
    format!(
        "<w:p xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{}</w:p>",
        break_paragraph(kind, value)
            .trim_start_matches("<w:p>")
            .trim_end_matches("</w:p>")
    )
}

/// The character style of a MathType equation section's runs.
pub const EQUATION_SECTION_STYLE: &str = "MTEquationSection";

/// The style definition this crate adds when the document lacks one: hidden, red, like the
/// style MathType writes.
#[cfg(feature = "editor")]
const EQUATION_SECTION_STYLE_XML: &str = concat!(
    "<w:style w:type=\"character\" w:customStyle=\"1\" w:styleId=\"MTEquationSection\">",
    "<w:name w:val=\"MTEquationSection\"/>",
    "<w:rPr><w:vanish/><w:color w:val=\"FF0000\"/></w:rPr></w:style>"
);

/// One run of an equation section, in MathType's character style and hidden.
fn section_run(inner: &str) -> String {
    format!(
        "<w:r><w:rPr><w:rStyle w:val=\"{EQUATION_SECTION_STYLE}\"/><w:vanish/></w:rPr>{inner}</w:r>"
    )
}

/// A field nested in the section's instruction: its result does not exist, so its reset stays
/// where MathType and Word both read it.
fn nested_section_field(code: &str) -> String {
    format!(
        "{}{}{}",
        section_run("<w:fldChar w:fldCharType=\"begin\"/>"),
        section_run(&format!(
            "<w:instrText xml:space=\"preserve\"> {code} </w:instrText>"
        )),
        section_run("<w:fldChar w:fldCharType=\"end\"/>")
    )
}

/// The hidden paragraph MathType reads as an equation section.
///
/// `MACROBUTTON MTEditEquationSection2` wraps the counter resets, so MathType's own number
/// insertion in a host numbers from the same chapter and section the fields do. `chapter` is
/// the chapter counter the equations belong to; `section` is the section counter. A scheme that
/// numbers by chapter passes the chapter number as both, because MathType's default number
/// shows its section counter.
pub fn equation_section_paragraph(chapter: usize, section: usize) -> String {
    let mut out = String::from("<w:p>");
    out.push_str(hidden_paragraph_properties());
    out.push_str(&section_run("<w:fldChar w:fldCharType=\"begin\"/>"));
    out.push_str(&section_run(
        "<w:instrText xml:space=\"preserve\"> MACROBUTTON MTEditEquationSection2 </w:instrText>",
    ));
    out.push_str(&section_run(&format!(
        "<w:instrText xml:space=\"preserve\">Equation Chapter {chapter} Section {section}</w:instrText>"
    )));
    out.push_str(&nested_section_field(&format!(
        "SEQ {EQN_COUNTER} \\r 0 \\h \\* MERGEFORMAT"
    )));
    out.push_str(&nested_section_field(&format!(
        "SEQ {SECTION_COUNTER} \\r {section} \\h \\* MERGEFORMAT"
    )));
    out.push_str(&nested_section_field(&format!(
        "SEQ {CHAPTER_COUNTER} \\r {chapter} \\h \\* MERGEFORMAT"
    )));
    out.push_str(&section_run("<w:fldChar w:fldCharType=\"end\"/>"));
    out.push_str("</w:p>");
    out
}

/// Adds MathType's equation section character style to the document's style table when it is
/// missing, so the break's label inherits the hidden formatting MathType gives it.
#[cfg(feature = "editor")]
pub fn ensure_equation_section_style(document: &mut Document) -> Result<(), DocxError> {
    let Some(styles) = document.part("word/styles.xml") else {
        return Ok(());
    };
    let text =
        String::from_utf8(styles?).map_err(|_| DocxError::NotUtf8("word/styles.xml".into()))?;
    if text.contains(&format!("w:styleId=\"{EQUATION_SECTION_STYLE}\"")) {
        return Ok(());
    }
    let Some(end) = text.rfind("</w:styles>") else {
        return Ok(());
    };
    let mut updated = text;
    updated.insert_str(end, EQUATION_SECTION_STYLE_XML);
    document.set_part("word/styles.xml", updated.into_bytes());
    Ok(())
}

/// A hidden paragraph that moves the equation counter to one below `start`.
///
/// Break paragraphs reset the counter to 0. When the document's numbering starts at a value
/// other than 1, this paragraph follows each break, so the next automatic number is `start`.
pub fn equation_start_paragraph(start: usize) -> String {
    let reset = start.saturating_sub(1);
    let field = field_runs(
        &format!(" SEQ {EQN_COUNTER} \\r {reset} "),
        &reset.to_string(),
        true,
    );
    format!("<w:p>{}{field}</w:p>", hidden_paragraph_properties())
}

/// The field codes behind the visible label of one equation, one per counter the style shows.
///
/// The host inserts these as real Word fields and joins them with "." inside parentheses -
/// markup insertion (`Range.InsertXML`) is not available on every host, fields are.
pub fn label_field_codes(style: NumberStyle) -> Vec<String> {
    match style {
        NumberStyle::Plain => vec![format!("SEQ {EQN_COUNTER} \\* ARABIC")],
        NumberStyle::Chapter => vec![
            format!("SEQ {CHAPTER_COUNTER} \\c \\* ARABIC"),
            format!("SEQ {EQN_COUNTER} \\* ARABIC"),
        ],
        NumberStyle::Section => vec![
            format!("SEQ {CHAPTER_COUNTER} \\c \\* ARABIC"),
            format!("SEQ {SECTION_COUNTER} \\c \\* ARABIC"),
            format!("SEQ {EQN_COUNTER} \\* ARABIC"),
        ],
        NumberStyle::Paragraph => vec![format!("SEQ {EQN_COUNTER} \\s 1 \\* ARABIC")],
    }
}

/// The fields one break paragraph is made of: the counter reset and the equation restart.
///
/// `value` is the counter value the break resets to; see [`break_paragraph`] for how a new
/// break is numbered.
pub fn break_field_codes(kind: BreakKind, value: usize) -> Vec<String> {
    vec![
        format!("SEQ {} \\r {value}", kind.counter()),
        format!("SEQ {EQN_COUNTER} \\r 0"),
    ]
}

/// The field code of a cross-reference to a numbered equation's bookmark.
pub fn reference_code(bookmark: &str) -> String {
    format!("REF {bookmark} \\h")
}

/// A cross-reference field as runs: [`reference_code`] with the target's number cached.
pub fn reference_runs(bookmark: &str, number: usize) -> String {
    field_runs(
        &format!(" {} ", reference_code(bookmark)),
        &format!("({number})"),
        false,
    )
}

// ------------------------------------------------------------------ scanning

/// A numbering field found while scanning, with where it sits.
struct Found {
    /// Byte offset of the field's instruction text.
    #[cfg_attr(not(feature = "editor"), allow(dead_code))]
    offset: usize,
    /// The bookmark that marks the number. MathType keeps it inside the field display, around
    /// the visible label; older documents wrapped it around the whole field.
    bookmark: Option<String>,
}

/// Whether an instruction text is a numbering field: the composite wrapper, or a SEQ MTEqn
/// that is not the hidden index inside the wrapper (`\h`) and not a reset (`\r`).
fn is_numbering_instr(instr: &str) -> bool {
    if instr.contains(PLACE_MACRO) {
        return true;
    }
    instr.contains("SEQ")
        && instr.contains(EQN_COUNTER)
        && !instr.contains("\\h")
        && !instr.contains("\\r")
}

/// Scans document XML for the numbering fields, in document order.
fn scan_numbered(xml: &str) -> Vec<Found> {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = false;
    let mut found: Vec<Found> = Vec::new();
    // Bookmarks seen but not yet closed, most recent last: a number belongs to the bookmark
    // that wraps it.
    let mut open: Vec<(String, String)> = Vec::new();
    // The character data of the `w:instrText` currently being read, if one is.
    let mut instr: Option<String> = None;
    // One entry per field currently open, holding the index of the numbering field it belongs
    // to when it is the MACROBUTTON wrapper: a SEQ nested inside the wrapper is the label of an
    // already-counted number, not a number of its own.
    let mut fields: Vec<Option<usize>> = Vec::new();
    loop {
        let event = match reader.read_event() {
            Ok(Event::Eof) | Err(_) => break,
            Ok(event) => event,
        };
        let offset = reader.buffer_position() as usize;
        match event {
            Event::Start(element) | Event::Empty(element) => match element.local_name().as_ref() {
                "bookmarkStart" => {
                    let mut name = None;
                    let mut id = None;
                    for attribute in element.attributes().flatten() {
                        let value = attribute.value.clone().into_owned();
                        match attribute.key.local_name().as_ref() {
                            "name" => name = Some(value),
                            "id" => id = Some(value),
                            _ => {}
                        }
                    }
                    if let (Some(name), Some(id)) = (name, id) {
                        // A bookmark inside a numbering field's display marks that number and
                        // takes precedence over one wrapped around the whole field.
                        if let Some(Some(index)) = fields.last() {
                            found[*index].bookmark = Some(name.clone());
                        }
                        open.push((name, id));
                    }
                }
                "bookmarkEnd" => {
                    let id = element
                        .attributes()
                        .flatten()
                        .find(|attribute| attribute.key.local_name().as_ref() == "id")
                        .map(|attribute| attribute.value.clone().into_owned());
                    if let Some(id) = id {
                        open.retain(|(_, open_id)| *open_id != id);
                    }
                }
                "instrText" => instr = Some(String::new()),
                "fldChar" => {
                    let kind = element
                        .attributes()
                        .flatten()
                        .find(|attribute| attribute.key.local_name().as_ref() == "fldCharType")
                        .map(|attribute| attribute.value.clone().into_owned());
                    match kind.as_deref() {
                        Some("begin") => fields.push(None),
                        Some("end") => {
                            fields.pop();
                        }
                        _ => {}
                    }
                }
                "fldSimple" => {
                    let instr = element
                        .attributes()
                        .flatten()
                        .find(|attribute| attribute.key.local_name().as_ref() == "instr")
                        .map(|attribute| attribute.value.clone().into_owned())
                        .unwrap_or_default();
                    if is_numbering_instr(&instr) {
                        found.push(Found {
                            offset,
                            bookmark: open.last().map(|(name, _)| name.clone()),
                        });
                    }
                }
                _ => {}
            },
            Event::Text(text) => {
                if let Some(instr) = instr.as_mut() {
                    instr.push_str(&text.xml10_content());
                }
            }
            Event::End(end) if end.local_name().as_ref() == "instrText" => {
                if let Some(text) = instr.take() {
                    if text.contains(PLACE_MACRO) {
                        found.push(Found {
                            offset,
                            // An older document may wrap the bookmark around the whole field.
                            bookmark: open.last().map(|(name, _)| name.clone()),
                        });
                        let index = found.len() - 1;
                        if let Some(current) = fields.last_mut() {
                            *current = Some(index);
                        }
                    } else if is_numbering_instr(&text) && !fields.iter().any(Option::is_some) {
                        found.push(Found {
                            offset,
                            bookmark: open.last().map(|(name, _)| name.clone()),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    found
}

/// Every numbered equation in the document, in document order, with its block and bookmark.
#[cfg(feature = "editor")]
pub fn enumerate(document: &Document) -> Vec<NumberedEquation> {
    let xml = document.document_xml();
    scan_numbered(xml)
        .into_iter()
        .enumerate()
        .map(|(index, found)| {
            let block = document
                .blocks()
                .iter()
                .enumerate()
                .filter(|(_, block)| {
                    let range = match block {
                        mt_docx::Block::Paragraph(paragraph) => Some(paragraph.range.clone()),
                        // A table's own range is not a place a field sits; its cell paragraphs
                        // are blocks of their own.
                        mt_docx::Block::Table(_) => None,
                    };
                    range.is_some_and(|range| range.contains(&found.offset))
                })
                .map(|(block, _)| block)
                .next()
                .unwrap_or(0);
            NumberedEquation {
                number: index + 1,
                block,
                bookmark: found.bookmark.unwrap_or_default(),
            }
        })
        .collect()
}

/// The bookmark name MathType writes for a number: the prefix and six digits.
pub fn bookmark_name(number: usize) -> String {
    format!("{BOOKMARK_PREFIX}{number:06}")
}

/// The first `ZEqnNum` number after `after` that `xml` has not used, wrapping to
/// [`BOOKMARK_NUMBER_MIN`] when the range past `after` is full.
///
/// A caller writing many numbers passes the previous result back as `after`, so every number
/// clears the document's own bookmarks.
pub fn next_bookmark_number(xml: &str, after: usize) -> usize {
    let start = after.saturating_add(1).max(BOOKMARK_NUMBER_MIN);
    let used = |number: usize| xml.contains(&format!("w:name=\"{}\"", bookmark_name(number)));
    (start..=BOOKMARK_NUMBER_MAX)
        .chain(BOOKMARK_NUMBER_MIN..start)
        .find(|number| !used(*number))
        // A document holding every name in the range cannot take another native one. Keeping the
        // sequence going past the range stays unique, which matters more than the digit count.
        .unwrap_or(BOOKMARK_NUMBER_MAX + 1)
}

/// A bookmark name and id no existing bookmark uses: the next free `ZEqnNum` number.
#[cfg(feature = "editor")]
pub fn unique_bookmark(document: &Document) -> (String, i32) {
    unique_bookmark_in_xml(document.document_xml())
}

/// The highest bookmark id and `ZEqnNum` suffix the document already holds.
///
/// One scan answers both what [`unique_bookmark_in_xml`] needs and what a caller writing many
/// numbers needs: the next id and the next suffix must both clear the document's own bookmarks.
pub fn bookmark_watermarks(xml: &str) -> (i32, usize) {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = false;
    let mut max_id = 0;
    let mut max_number = 0;
    loop {
        let event = match reader.read_event() {
            Ok(Event::Eof) | Err(_) => break,
            Ok(event) => event,
        };
        if let Event::Start(element) | Event::Empty(element) = event {
            if element.local_name().as_ref() == "bookmarkStart" {
                for attribute in element.attributes().flatten() {
                    let value = attribute.value.clone().into_owned();
                    match attribute.key.local_name().as_ref() {
                        "id" => {
                            if let Ok(id) = value.parse::<i32>() {
                                max_id = max_id.max(id);
                            }
                        }
                        "name" => {
                            if let Some(rest) = value.strip_prefix(BOOKMARK_PREFIX) {
                                if let Ok(number) = rest.parse::<usize>() {
                                    max_number = max_number.max(number);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    (max_id, max_number)
}

/// The same against raw document XML, for hosts that hand the markup over as a string.
pub fn unique_bookmark_in_xml(xml: &str) -> (String, i32) {
    let (max_id, max_number) = bookmark_watermarks(xml);
    (
        bookmark_name(next_bookmark_number(xml, max_number)),
        max_id + 1,
    )
}

/// How many reset fields of a kind the raw document XML holds.
///
/// Counting is not how a new break is numbered: its value comes from the nearest preceding
/// break ([`next_break_value`]), so edited or deleted breaks cannot make the next one repeat
/// a value.
pub fn break_count_in_xml(xml: &str, kind: BreakKind) -> usize {
    xml.matches(&format!(" SEQ {} \\r ", kind.counter()))
        .count()
}

/// What a numbering field's instruction text is, for callers that walk a live document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// A visible equation number.
    Number,
    /// A chapter break's counter reset, with the value it sets.
    ChapterBreak(usize),
    /// A section break's counter reset, with the value it sets.
    SectionBreak(usize),
    /// MathType's equation section paragraph, which resets the chapter and section counters.
    EquationSection,
}

/// The numbering field a host field code names, or `None` when it names something else.
///
/// A host hands a field's instruction text over as one string, so the spacing Word stores
/// around and between the words is not significant. A visible number is a `SEQ MTEqn` that is
/// neither the hidden index of the run markup (`\h`) nor a reset (`\r`), or the macrobutton
/// that wraps it. MathType's equation section macro wraps counter resets, so it is recognised
/// before the resets inside it.
pub fn field_kind(code: &str) -> Option<FieldKind> {
    if code.contains(EQUATION_SECTION_MACRO) {
        return Some(FieldKind::EquationSection);
    }
    if code.contains(PLACE_MACRO) {
        return Some(FieldKind::Number);
    }
    let tokens: Vec<&str> = code.split_whitespace().collect();
    for (index, token) in tokens.iter().enumerate() {
        if !token.eq_ignore_ascii_case("SEQ") {
            continue;
        }
        let Some(counter) = tokens.get(index + 1) else {
            continue;
        };
        let switches = &tokens[index + 2..];
        let reset = switches
            .iter()
            .position(|switch| *switch == "\\r")
            .and_then(|at| switches.get(at + 1))
            .and_then(|value| value.parse::<usize>().ok());
        if counter.eq_ignore_ascii_case(CHAPTER_COUNTER) {
            return reset.map(FieldKind::ChapterBreak);
        }
        if counter.eq_ignore_ascii_case(SECTION_COUNTER) {
            return reset.map(FieldKind::SectionBreak);
        }
        if counter.eq_ignore_ascii_case(EQN_COUNTER) {
            if switches
                .iter()
                .any(|switch| *switch == "\\h" || *switch == "\\r")
            {
                return None;
            }
            return Some(FieldKind::Number);
        }
    }
    None
}

/// The chapter and section a MathType equation section names.
///
/// [`equation_section_paragraph`] writes `Equation Chapter {chapter} Section {section}` into the
/// macro's instruction text, so a live field code carries the same words.
pub fn equation_section_numbers(code: &str) -> Option<(usize, usize)> {
    let rest = code.split("Equation Chapter ").nth(1)?;
    let mut words = rest.split_whitespace();
    let chapter = words.next()?.parse().ok()?;
    if words.next()? != "Section" {
        return None;
    }
    let section = words.next()?.parse().ok()?;
    Some((chapter, section))
}

/// The chapter and section reset values a break paragraph's XML carries, when it is one.
///
/// Both spellings answer: the plain reset paragraph and MathType's equation section, whose
/// instruction carries the chapter and section values together.
pub fn break_values_in_xml(paragraph: &str) -> Option<(Option<usize>, Option<usize>)> {
    fn after(xml: &str, prefix: &str) -> Option<usize> {
        let start = xml.find(prefix)? + prefix.len();
        let digits: String = xml[start..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    }
    // Word splits a field instruction across several w:instrText runs once it rewrites the
    // field, so the marker and its counter must be read from the concatenated instruction text.
    let instructions = field_instruction_text(paragraph);
    let search = if instructions.is_empty() {
        paragraph
    } else {
        instructions.as_str()
    };
    let chapter = after(search, "SEQ MTChap \\r ");
    let section = after(search, "SEQ MTSec \\r ");
    (chapter.is_some() || section.is_some()).then_some((chapter, section))
}

/// The text of every w:instrText run in a paragraph, concatenated in document order.
fn field_instruction_text(paragraph: &str) -> String {
    field_instruction_segments(paragraph).0
}

/// The concatenated instruction text together with, for each run's text, its byte span in the
/// concatenated string and the byte offset its text starts at in the paragraph.
fn field_instruction_segments(paragraph: &str) -> (String, Vec<(usize, usize, usize)>) {
    const OPEN: &str = "<w:instrText";
    const CLOSE: &str = "</w:instrText>";
    let mut text = String::new();
    let mut segments = Vec::new();
    let mut rest_at = 0usize;
    while let Some(open) = paragraph[rest_at..].find(OPEN).map(|at| rest_at + at) {
        let after = &paragraph[open + OPEN.len()..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let content_start = open + OPEN.len() + tag_end + 1;
        let Some(close) = paragraph[content_start..].find(CLOSE) else {
            break;
        };
        let content_end = content_start + close;
        let text_start = text.len();
        text.push_str(&paragraph[content_start..content_end]);
        segments.push((text_start, text.len(), content_start));
        rest_at = content_end + CLOSE.len();
    }
    (text, segments)
}

/// The same paragraph with the chapter and/or section values replaced, the rest kept.
///
/// A value the paragraph does not carry is an error, not a reason to change its spelling. An
/// equation section repeats the pair in its `Equation Chapter m Section k` instruction, which
/// is rewritten along with the field codes.
#[cfg(feature = "editor")]
pub fn rewrite_break_paragraph(
    paragraph: &str,
    chapter: Option<usize>,
    section: Option<usize>,
) -> Result<String, DocxError> {
    let Some((old_chapter, old_section)) = break_values_in_xml(paragraph) else {
        return Err(DocxError::Xml(
            "the paragraph is not a chapter or section break".to_owned(),
        ));
    };
    if chapter.is_some() && old_chapter.is_none() {
        return Err(DocxError::Xml(
            "the break carries no chapter value".to_owned(),
        ));
    }
    if section.is_some() && old_section.is_none() {
        return Err(DocxError::Xml(
            "the break carries no section value".to_owned(),
        ));
    }
    let (instructions, segments) = field_instruction_segments(paragraph);
    let (text, segments) = if instructions.is_empty() {
        (paragraph.to_owned(), vec![(0, paragraph.len(), 0)])
    } else {
        (instructions, segments)
    };
    let edits = break_field_edits(&text, chapter, section);
    Ok(apply_instruction_edits(paragraph, &segments, &edits))
}

/// Applies field-code edits read from concatenated instruction text back to the paragraph.
///
/// Word splits a field instruction across several w:instrText runs, so an edit's span may cover
/// more than one run. The replacement text goes into the first run the span touches and the
/// remaining affected runs lose their part of the span, keeping the run boundaries intact.
#[cfg(feature = "editor")]
fn apply_instruction_edits(
    paragraph: &str,
    segments: &[(usize, usize, usize)],
    edits: &[FieldEdit],
) -> String {
    let mut source_edits: Vec<(usize, usize, String)> = Vec::new();
    for edit in edits {
        let mut placed = false;
        for &(text_start, text_end, xml_start) in segments {
            let start = edit.start.max(text_start);
            let end = edit.end.min(text_end);
            if start >= end {
                continue;
            }
            let replacement = if placed {
                String::new()
            } else {
                placed = true;
                edit.text.clone()
            };
            source_edits.push((
                xml_start + (start - text_start),
                xml_start + (end - text_start),
                replacement,
            ));
        }
    }
    source_edits.sort_by_key(|(start, _, _)| *start);
    let mut out = paragraph.to_owned();
    for (start, end, replacement) in source_edits.into_iter().rev() {
        out.replace_range(start..end, &replacement);
    }
    out
}

/// One replacement a break's field code takes: the counter text to swap out.
///
/// The span is a byte range into the code, which is what the host's own offsets are once the
/// code is ASCII; a host counts in UTF-16 units and converts with the text before the span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldEdit {
    /// Byte offset of the text to replace.
    pub start: usize,
    /// Byte offset one past the text to replace.
    pub end: usize,
    /// The counter text to put there.
    pub text: String,
}

/// The edits that give a break's field code new counters, empty when the code is not a break's
/// or already holds the values asked for.
///
/// This is [`rewrite_break_paragraph`] for hosts that hold the document open and reach the
/// paragraph only as fields. The edits touch the counter text alone: a plain reset field carries
/// one counter, and MathType's equation section carries both in its `Equation Chapter m Section k`
/// instruction, where changing the whole code would flatten the reset fields nested in it.
pub fn break_field_edits(
    code: &str,
    chapter: Option<usize>,
    section: Option<usize>,
) -> Vec<FieldEdit> {
    let mut edits = Vec::new();
    for (marker, value) in [("SEQ MTChap \\r ", chapter), ("SEQ MTSec \\r ", section)] {
        let Some(value) = value else { continue };
        edits.extend(counter_edit(code, marker, value));
    }
    if let Some((old_chapter, old_section)) = equation_section_numbers(code) {
        if let Some(value) = chapter.filter(|value| *value != old_chapter) {
            edits.extend(counter_edit(code, "Equation Chapter ", value));
        }
        if let Some(value) = section.filter(|value| *value != old_section) {
            edits.extend(counter_edit(code, " Section ", value));
        }
    }
    edits.sort_by_key(|edit| edit.start);
    edits
}

/// The edit that sets the counter after `marker` to `value`, when the counter differs.
fn counter_edit(code: &str, marker: &str, value: usize) -> Option<FieldEdit> {
    let start = code.find(marker)? + marker.len();
    let digits = code[start..].bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let old: usize = code[start..start + digits].parse().ok()?;
    if old == value {
        return None;
    }
    Some(FieldEdit {
        start,
        end: start + digits,
        text: value.to_string(),
    })
}

/// The value of the last reset field of `kind` in raw document XML, for hosts that hand the
/// markup before their caret over as a string.
///
/// Fields are exported as instruction text, so the markup holds the counters in document order
/// and the last one belongs to the nearest break.
pub fn last_break_value_in_xml(xml: &str, kind: BreakKind) -> Option<usize> {
    let instructions = field_instruction_text(xml);
    let search = if instructions.is_empty() {
        xml
    } else {
        instructions.as_str()
    };
    let marker = format!("SEQ {} \\r ", kind.counter());
    search
        .match_indices(marker.as_str())
        .filter_map(|(at, _)| {
            let start = at + marker.len();
            let digits: String = search[start..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            digits.parse().ok()
        })
        .last()
}

/// Every chapter and section break paragraph in the document, in document order.
///
/// Both spellings count: the plain reset paragraph the add-ins write and MathType's equation
/// section, whose instruction carries the chapter and section values together.
#[cfg(feature = "editor")]
pub fn breaks(document: &Document) -> Vec<Break> {
    let xml = document.document_xml();
    let mut found: Vec<Break> = Vec::new();
    for (block, paragraph) in document.paragraphs() {
        let Some((chapter, section)) = break_values_in_xml(&xml[paragraph.range.clone()]) else {
            continue;
        };
        found.push(Break {
            number: found.len() + 1,
            block,
            chapter,
            section,
        });
    }
    found
}

/// The break governing the portion of the document that contains paragraph `block`: the last
/// break at or before it.
#[cfg(feature = "editor")]
pub fn nearest_break(document: &Document, block: usize) -> Option<Break> {
    breaks(document)
        .into_iter()
        .rfind(|candidate| candidate.block <= block)
}

/// The block that starts the numbering segment `block` falls in: the paragraph after the
/// nearest break, and for paragraph numbering also after the nearest Heading 1. Every break
/// writes `SEQ MTEqn \r 0`, so any kind restarts the equation counter.
#[cfg(feature = "editor")]
fn restart_block(document: &Document, block: usize, style: NumberStyle) -> usize {
    let after_break = breaks(document)
        .into_iter()
        .rev()
        .find(|found| found.block <= block)
        .map_or(0, |found| found.block + 1);
    if style != NumberStyle::Paragraph {
        return after_break;
    }
    let after_heading = document
        .paragraphs()
        .take_while(|(index, _)| *index <= block)
        .filter(|(_, paragraph)| paragraph.style.as_deref().is_some_and(heading_one))
        .map(|(index, _)| index + 1)
        .last()
        .unwrap_or(0);
    after_break.max(after_heading)
}

#[cfg(feature = "editor")]
fn heading_one(style: &str) -> bool {
    let style = style.trim();
    style.eq_ignore_ascii_case("Heading1")
        || style.eq_ignore_ascii_case("heading 1")
        || style.eq_ignore_ascii_case("标题 1")
}

/// The counters the next numbered equation at paragraph `block` will show, from the document's
/// own numbering state: the chapter and section values in force and the equation's sequence
/// number within them. `block` is the paragraph the equation is inserted after; equations in
/// that paragraph and earlier count toward the sequence.
#[cfg(feature = "editor")]
pub fn next_numbers(
    document: &Document,
    block: usize,
    style: NumberStyle,
) -> (usize, usize, usize) {
    let numbered = enumerate(document);
    let breaks = breaks(document);
    let chapter_break = breaks
        .iter()
        .rev()
        .find(|found| found.block <= block && found.chapter.is_some());
    let section_break = breaks
        .iter()
        .rev()
        .find(|found| found.block <= block && found.section.is_some());
    let chapter = chapter_break.and_then(|found| found.chapter).unwrap_or(1);
    let section = section_break.and_then(|found| found.section).unwrap_or(1);
    let restart = restart_block(document, block, style);
    let equation = numbered
        .iter()
        .filter(|numbered| numbered.block >= restart && numbered.block <= block)
        .count()
        + 1;
    (chapter, section, equation)
}

/// Changes the chapter and section values of the break numbered `number`.
///
/// Only the named paragraph changes: the values are absolute resets, so later breaks keep
/// theirs. A value the break does not carry is an error, not a reason to change its spelling.
#[cfg(feature = "editor")]
pub fn modify_break(
    document: &mut Document,
    number: usize,
    chapter: Option<usize>,
    section: Option<usize>,
) -> Result<Break, DocxError> {
    let target = breaks(document)
        .into_iter()
        .find(|found| found.number == number)
        .ok_or_else(|| DocxError::Xml(format!("the document has no break {number}")))?;
    if chapter.is_none() && section.is_none() {
        return Err(DocxError::Xml(format!(
            "break {number} was given nothing to change"
        )));
    }
    let range = match &document.blocks()[target.block] {
        mt_docx::Block::Paragraph(paragraph) => paragraph.range.clone(),
        mt_docx::Block::Table(_) => unreachable!("a break is a paragraph"),
    };
    let paragraph =
        rewrite_break_paragraph(&document.document_xml()[range.clone()], chapter, section)?;
    document.splice_range(range, &paragraph)?;
    breaks(document)
        .into_iter()
        .find(|found| found.number == number)
        .ok_or_else(|| DocxError::Xml(format!("break {number} disappeared while being changed")))
}

/// Deletes the break numbered `number`: its whole hidden paragraph goes away, so the portion
/// it started joins the one before it.
#[cfg(feature = "editor")]
pub fn delete_break(document: &mut Document, number: usize) -> Result<Break, DocxError> {
    let target = breaks(document)
        .into_iter()
        .find(|found| found.number == number)
        .ok_or_else(|| DocxError::Xml(format!("the document has no break {number}")))?;
    let range = match &document.blocks()[target.block] {
        mt_docx::Block::Paragraph(paragraph) => paragraph.range.clone(),
        mt_docx::Block::Table(_) => unreachable!("a break is a paragraph"),
    };
    document.splice_range(range, "")?;
    Ok(target)
}

/// The value a new break of `kind` takes: one past the nearest preceding break carrying that
/// counter, or 1 when none precedes it. `before` is the block the new break goes after; `None`
/// means the end of the body.
#[cfg(feature = "editor")]
pub fn next_break_value(document: &Document, kind: BreakKind, before: Option<usize>) -> usize {
    let value = breaks(document)
        .into_iter()
        .filter(|candidate| before.is_none_or(|block| candidate.block <= block))
        .filter_map(|candidate| match kind {
            BreakKind::Chapter => candidate.chapter,
            BreakKind::Section => candidate.section,
        })
        .next_back();
    value.map_or(1, |value| value + 1)
}

/// The numbered equations of raw document XML: each with its document-order number and the
/// bookmark wrapped around it. Hosts that hold the document open hand `WordOpenXML` over
/// instead of the container, and pick a cross-reference target from this list.
pub fn numbered_in_xml(xml: &str) -> Vec<(usize, String)> {
    scan_numbered(xml)
        .into_iter()
        .enumerate()
        .map(|(index, found)| (index + 1, found.bookmark.unwrap_or_default()))
        .collect()
}

// ------------------------------------------------------------------ settings

/// The settings marker's text: `MTNumberStyle=<style>;MTNumberSide=<side>`.
#[cfg(feature = "editor")]
fn settings_text(style: NumberStyle, side: Side) -> String {
    format!(
        "MTNumberStyle={};MTNumberSide={}",
        style.as_str(),
        side.as_str()
    )
}

/// The settings marker as run-level markup, hidden inside its bookmark.
#[cfg(feature = "editor")]
fn settings_runs(style: NumberStyle, side: Side, id: i32) -> String {
    bookmark_runs(
        SETTINGS_BOOKMARK,
        id,
        &text_run(&settings_text(style, side), true),
    )
}

/// The style and side a document's settings marker records; plain on the right when absent.
///
/// The marker is one hidden run, so one search finds it; a host that split the run would lose
/// the marker, and the defaults answer instead — the worst outcome is renumbering in the
/// default style, never a broken document.
#[cfg(feature = "editor")]
pub fn read_settings(document: &Document) -> (NumberStyle, Side) {
    parse_settings(document.document_xml())
}

/// The same against raw document XML, for hosts that hand the markup over as a string.
pub fn parse_settings(xml: &str) -> (NumberStyle, Side) {
    let Some(start) = xml.find("MTNumberStyle=") else {
        return (NumberStyle::Plain, Side::Right);
    };
    let value = xml[start..].split(['<', ';']).next().unwrap_or_default();
    let style = value
        .strip_prefix("MTNumberStyle=")
        .and_then(NumberStyle::parse);
    let side = xml[start..]
        .find("MTNumberSide=")
        .and_then(|side_at| xml[start + side_at..].split(['<', ';']).next())
        .and_then(|text| text.strip_prefix("MTNumberSide="))
        .and_then(Side::parse);
    (
        style.unwrap_or(NumberStyle::Plain),
        side.unwrap_or(Side::Right),
    )
}

/// Writes the settings marker, replacing an existing one.
#[cfg(feature = "editor")]
pub fn write_settings(
    document: &mut Document,
    style: NumberStyle,
    side: Side,
) -> Result<(), DocxError> {
    let marker = settings_runs(style, side, 0);
    let xml = document.document_xml().to_owned();
    // An existing marker spans its bookmarkStart to its bookmarkEnd; find both by name.
    if let Some(tag) = xml.find(&format!("w:name=\"{SETTINGS_BOOKMARK}\"")) {
        let start = xml[..tag].rfind("<w:bookmarkStart").unwrap_or(tag);
        let id = xml[start..tag]
            .split_once("w:id=\"")
            .map(|(_, rest)| rest.split('"').next().unwrap_or("0").to_owned())
            .unwrap_or_else(|| "0".to_owned());
        let end_marker = format!("w:bookmarkEnd w:id=\"{id}\"");
        if let Some(end_tag) = xml.find(&end_marker) {
            let end = xml[end_tag..]
                .find('/')
                .map(|slash| end_tag + slash + 2)
                .unwrap_or(xml.len());
            let replacement = settings_runs(style, side, id.parse().unwrap_or(0));
            return document.splice_range(start..end, &replacement);
        }
    }
    // No marker yet: before the first paragraph's first item, at its end when it has none, or
    // in a paragraph of its own when the body has none at all.
    let first = document.paragraphs().next().map(|(block, _)| block);
    if let Some(block) = first {
        let paragraph = match &document.blocks()[block] {
            mt_docx::Block::Paragraph(paragraph) => paragraph,
            mt_docx::Block::Table(_) => unreachable!("paragraphs() yields only paragraphs"),
        };
        return if paragraph.items.is_empty() {
            document.insert_fragment(Position::ParagraphEnd { block }, &marker)
        } else {
            document.insert_fragment(Position::BeforeItem { block, item: 0 }, &marker)
        };
    }
    document.insert_fragment(Position::BodyEnd, &format!("<w:p>{marker}</w:p>"))
}

// ------------------------------------------------------------------ high level

/// Inserts a numbered equation: tab stop, equation, tab, and the numbering field in its
/// bookmark, laid out per `side`.
///
/// At [`Position::BodyEnd`] a new paragraph is built with the tab stop in its properties;
/// elsewhere the markup joins the paragraph the position names, whose properties gain the tab
/// stop when they lack one.
#[cfg(feature = "editor")]
pub fn insert_numbered(
    document: &mut Document,
    position: Position,
    math: &Math,
    style: NumberStyle,
    side: Side,
) -> Result<(), DocxError> {
    let (bookmark, id) = unique_bookmark(document);
    match position {
        Position::BodyEnd => {
            let math_xml = mt_omml::write(math);
            document.record_losses(math_xml.report);
            let fragment = numbered_paragraph(&math_xml.value, style, side, &bookmark, id);
            document.insert_fragment(position, &fragment)
        }
        Position::ParagraphEnd { block }
        | Position::BeforeItem { block, .. }
        | Position::AfterItem { block, .. } => {
            ensure_tab_stop(document, block, side)?;
            let math_xml = mt_omml::write(math);
            document.record_losses(math_xml.report);
            let fragment = numbered_inline(&math_xml.value, style, side, &bookmark, id);
            document.insert_fragment(position, &fragment)
        }
        Position::ParagraphPropertiesStart { .. } | Position::AfterParagraph { .. } => {
            Err(DocxError::Xml(
                "numbering is content inside a paragraph; name a content position".to_owned(),
            ))
        }
    }
}

/// Gives a paragraph the tab stop that positions a number, when it lacks one.
///
/// The stop joins the paragraph's properties when there are any, and opens a `w:pPr` when
/// there are none. `w:tabs` sits early in the schema's property order, so it is put first in
/// an existing `w:pPr`; hosts read documents whose properties are out of order all the same,
/// and the tests re-parse every fragment this writes.
#[cfg(feature = "editor")]
pub fn ensure_tab_stop(document: &mut Document, block: usize, side: Side) -> Result<(), DocxError> {
    let paragraph = document.paragraphs().find(|(index, _)| *index == block);
    let Some((_, paragraph)) = paragraph else {
        return Err(DocxError::Xml(format!(
            "the document has no paragraph block {block}"
        )));
    };
    let paragraph_range = paragraph.range.clone();
    let text = &document.document_xml()[paragraph_range.clone()];
    if let Some(open) = text.find("<w:tabs") {
        let Some(close) = text[open..].find("</w:tabs>") else {
            return Ok(());
        };
        let mut missing = String::new();
        for (alignment, position) in required_stops(side) {
            let stop = format!("<w:tab w:val=\"{alignment}\" w:pos=\"{position}\"/>");
            if !text.contains(&stop) {
                missing.push_str(&stop);
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        let offset = paragraph_range.start + open + close;
        return document.splice_range(offset..offset, &missing);
    }
    match paragraph.properties_open_end {
        Some(_) => document.insert_fragment(
            Position::ParagraphPropertiesStart { block },
            &tabs_runs(side),
        ),
        None => document.insert_fragment(
            Position::ParagraphPropertiesStart { block },
            &tabs_paragraph_properties(side),
        ),
    }
}

/// The stops a numbered paragraph needs: the center stop for the equation and, on the
/// right, the stop for the number.
#[cfg(feature = "editor")]
fn required_stops(side: Side) -> &'static [(&'static str, i64)] {
    match side {
        Side::Right => &[("center", CENTER_TAB), ("right", MARGIN_TAB)],
        Side::Left => &[("center", CENTER_TAB)],
    }
}

/// Appends a number to every equation the document already holds — or only the one `only`
/// names, 1-based among equations — in reverse document order, so earlier coordinates stay
/// valid while later ones shift. Returns how many equations were numbered.
#[cfg(feature = "editor")]
pub fn number_existing(
    document: &mut Document,
    style: NumberStyle,
    side: Side,
    only: Option<usize>,
) -> Result<usize, DocxError> {
    let equations = document.equations();
    let existing = enumerate(document);
    let targets: Vec<_> = equations
        .iter()
        .enumerate()
        .filter(|(index, _)| only.is_none_or(|only| *index + 1 == only))
        .map(|(_, equation)| (equation.block, equation.item))
        .collect();
    let count = targets.len();
    // Reverse: splicing into a paragraph adds an item to it, shifting later items of the same
    // paragraph; numbering from the end backwards leaves every remaining target untouched.
    for &(block, item) in targets.iter().rev() {
        ensure_tab_stop(document, block, side)?;
        let (chapter, section, _) = next_numbers(document, block, style);
        let restart = restart_block(document, block, style);
        let before = |found_block: usize, found_item: usize| {
            found_block >= restart
                && (found_block < block || (found_block == block && found_item < item))
        };
        let existing_before = existing
            .iter()
            .filter(|found| found.block >= restart && found.block <= block)
            .count();
        // With `only`, this run writes one field, so it is the first number in its segment.
        let new_before = if only.is_some() {
            0
        } else {
            targets.iter().filter(|(b, i)| before(*b, *i)).count()
        };
        let equation = existing_before + new_before + 1;
        let (bookmark, id) = unique_bookmark(document);
        let number =
            bookmarked_numbering_field_runs_at(style, chapter, section, equation, &bookmark, id);
        match side {
            Side::Right => {
                document.insert_fragment(
                    Position::AfterItem { block, item },
                    &format!("{}{number}", tab_run()),
                )?;
                // The equation reaches the center stop only when a tab precedes it.
                document.insert_fragment(Position::BeforeItem { block, item }, &tab_run())?;
            }
            Side::Left => {
                document.insert_fragment(
                    Position::BeforeItem { block, item },
                    &format!("{number}{}", tab_run()),
                )?;
            }
        }
    }
    Ok(count)
}

/// Inserts a chapter or section break at the end of the body: the hidden paragraph of reset
/// fields, numbered one past the nearest preceding break of its kind.
#[cfg(feature = "editor")]
pub fn insert_break(document: &mut Document, kind: BreakKind) -> Result<usize, DocxError> {
    let index = next_break_value(document, kind, None);
    document.insert_fragment(Position::BodyEnd, &break_paragraph(kind, index))?;
    Ok(index)
}

/// Inserts a chapter or section break after paragraph `block`, numbered one past the nearest
/// preceding break of its kind, so it never reuses a value an edited or deleted break left.
#[cfg(feature = "editor")]
pub fn insert_break_after(
    document: &mut Document,
    kind: BreakKind,
    block: usize,
) -> Result<usize, DocxError> {
    let index = next_break_value(document, kind, Some(block));
    document.insert_fragment(
        Position::AfterParagraph { block },
        &break_paragraph(kind, index),
    )?;
    Ok(index)
}

/// Inserts a cross-reference to a numbered equation: the REF field on the target's bookmark,
/// at the position named. Returns the bookmark the reference points at.
#[cfg(feature = "editor")]
pub fn insert_reference(
    document: &mut Document,
    position: Position,
    target: ReferenceTarget,
) -> Result<String, DocxError> {
    let numbered = enumerate(document);
    let target = match target {
        ReferenceTarget::Latest => numbered.last(),
        ReferenceTarget::Number(number) => numbered.iter().find(|found| found.number == number),
    };
    let Some(target) = target else {
        return Err(DocxError::Xml(
            "the document has no numbered equation to reference".to_owned(),
        ));
    };
    let fragment = reference_runs(&target.bookmark, target.number);
    let fragment = match position {
        Position::BodyEnd => format!("<w:p>{fragment}</w:p>"),
        _ => fragment,
    };
    document.insert_fragment(position, &fragment)?;
    Ok(target.bookmark.clone())
}
