//! Applies a preset to a document opened with `mt-docx`.
//!
//! The rewrite is one pass over the main part. Every top-level paragraph or table is copied
//! out of its byte range, formatted according to its style, and put back inside a one-column,
//! two-row chapter table. The container's other parts are untouched except for the footer, the
//! compatibility setting, and MathType's equation section character style.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

use mt_docx::{Block, Document, DocxError, Paragraph};
use mt_numbering::{
    NumberStyle, bookmark_name, bookmark_runs, bookmark_watermarks,
    bookmarked_numbering_field_runs_at, ensure_equation_section_style, equation_section_paragraph,
    equation_start_paragraph, next_bookmark_number, reference_code,
};

use crate::preset::{
    Alignment, DocumentPreset, EquationNumbering, HeadingStyle, Length, Numbering,
};
use crate::xml::{self, Element};

/// Content type of a footer part.
const FOOTER_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml";
/// Content type of the settings part.
const SETTINGS_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml";
/// Relationship type of the settings part.
const SETTINGS_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings";
/// A single line at the body size, in twips, used when a preset says one line.
const LINE: f64 = 240.0;

/// Why a document could not be laid out.
#[derive(Debug)]
pub enum LayoutError {
    /// The container or its main part could not be read or written.
    Docx(DocxError),
    /// The markup does not have the shape the layout needs.
    Xml(String),
}

impl fmt::Display for LayoutError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Docx(error) => write!(formatter, "{error}"),
            Self::Xml(message) => write!(formatter, "{message}"),
        }
    }
}

impl std::error::Error for LayoutError {}

impl From<DocxError> for LayoutError {
    fn from(error: DocxError) -> Self {
        Self::Docx(error)
    }
}

impl From<String> for LayoutError {
    fn from(message: String) -> Self {
        Self::Xml(message)
    }
}

/// What the LaTeX source says about one display equation, in document order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EquationSpec {
    /// Whether the equation takes an automatic number.
    pub numbered: bool,
    /// The explicit tag of `\tag{...}`, written literally instead of a field.
    pub tag: Option<String>,
    /// The `\label{...}` of the equation, the name cross-references use.
    pub label: Option<String>,
}

/// The text marker a rewritten `\eqref` or `\ref` leaves for the layout to turn into a field.
///
/// The label is hex-encoded so the marker a reader never sees contains no `_`, `{` or other
/// character pandoc would typeset: an underscore in a label would otherwise split the marker
/// across runs, and the layout would not find it.
pub fn reference_marker(label: &str) -> String {
    let mut encoded = String::with_capacity(label.len() * 2);
    for byte in label.as_bytes() {
        use std::fmt::Write;
        let _ = write!(encoded, "{byte:02x}");
    }
    format!("{REFERENCE_PREFIX}{encoded}]]")
}

/// The label a marker's hex text names, when it is well formed.
fn decode_marker(text: &str) -> Option<String> {
    if text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 2);
    for index in (0..text.len()).step_by(2) {
        bytes.push(u8::from_str_radix(&text[index..index + 2], 16).ok()?);
    }
    String::from_utf8(bytes).ok()
}

/// The opening of [`reference_marker`]; the layout looks for it in text runs.
const REFERENCE_PREFIX: &str = "[[MTREF:";

/// Applies `preset` to `document`, numbering every display equation automatically.
pub fn apply(document: &mut Document, preset: &DocumentPreset) -> Result<(), LayoutError> {
    apply_with_equations(document, preset, &[])
}

/// Applies `preset` to `document`, numbering display equations as `equations` says.
///
/// `equations` lists the display equations in document order. A missing entry is a numbered
/// equation with no explicit tag or label, the automatic numbering every document had before
/// the source was consulted.
pub fn apply_with_equations(
    document: &mut Document,
    preset: &DocumentPreset,
    equations: &[EquationSpec],
) -> Result<(), LayoutError> {
    let xml = document.document_xml().to_owned();
    let plan = plan_document(document, &xml, preset)?;
    let footer_id = if preset.page.footer {
        Some(add_footer(document)?)
    } else {
        None
    };
    let (max_id, last_bookmark) = bookmark_watermarks(&xml);
    if preset.equation.numbering != EquationNumbering::Plain {
        ensure_equation_section_style(document)?;
    }
    let mut numbering = NumberingState::new(preset, equations, &xml, max_id + 1, last_bookmark);
    let body = build_body(&plan, preset, &mut numbering)?;
    let body = rewrite_references(&body, &numbering.references)?;
    let (content_start, content_end, sect_pr) = body_ranges(&xml)?;
    let mut replacement = body;
    replacement.push_str(&build_sect_pr(
        sect_pr.as_ref().map(|range| &xml[range.clone()]),
        preset,
        footer_id.as_deref(),
    )?);
    document.splice_range(content_start..content_end, &replacement)?;
    apply_compatibility(document, preset)?;
    apply_default_typography(document, preset)?;
    Ok(())
}

/// A paragraph taken out of the document for the rebuild.
struct ParagraphData {
    style: Option<String>,
    text: String,
    xml: String,
    display_equation: bool,
}

/// A top-level child of the body.
enum ChildData {
    Paragraph(ParagraphData),
    Table(String),
}

/// One chapter: its title and its content, in document order. `before` holds back matter that
/// sat between the bibliography and this chapter, so it stays ahead of the chapter table.
struct ChapterData {
    title: ParagraphData,
    before: Vec<ChildData>,
    content: Vec<ChildData>,
}

/// Everything the rebuild needs.
struct Plan {
    front: Vec<ChildData>,
    chapters: Vec<ChapterData>,
    back: Vec<ChildData>,
    bibliography: Vec<ParagraphData>,
    target: Option<usize>,
}

/// Reads the body into chapters and bibliography entries.
fn plan_document(
    document: &Document,
    xml: &str,
    preset: &DocumentPreset,
) -> Result<Plan, LayoutError> {
    let mut top: Vec<usize> = Vec::new();
    let mut top_tables: Vec<Range<usize>> = Vec::new();
    for (index, block) in document.blocks().iter().enumerate() {
        match block {
            Block::Paragraph(paragraph) if paragraph.table_depth == 0 => top.push(index),
            Block::Table(table)
                if !top_tables.iter().any(|range| {
                    range.start <= table.range.start && table.range.end <= range.end
                }) =>
            {
                top_tables.push(table.range.clone());
                top.push(index);
            }
            _ => {}
        }
    }

    let mut front: Vec<ChildData> = Vec::new();
    let mut chapters: Vec<ChapterData> = Vec::new();
    let mut tail: Vec<ChildData> = Vec::new();
    let mut bibliography: Vec<ParagraphData> = Vec::new();
    let mut in_bibliography = false;
    for index in top {
        match &document.blocks()[index] {
            Block::Paragraph(paragraph) => {
                let data = paragraph_data(paragraph, xml);
                if data.style.as_deref() == Some("Heading1") {
                    in_bibliography = false;
                    chapters.push(ChapterData {
                        title: data,
                        before: std::mem::take(&mut tail),
                        content: Vec::new(),
                    });
                } else if data.style.as_deref() == Some("Bibliography") {
                    in_bibliography = true;
                    bibliography.push(data);
                } else if in_bibliography {
                    tail.push(ChildData::Paragraph(data));
                } else if let Some(chapter) = chapters.last_mut() {
                    chapter.content.push(ChildData::Paragraph(data));
                } else {
                    front.push(ChildData::Paragraph(data));
                }
            }
            Block::Table(table) => {
                let child = ChildData::Table(xml[table.range.clone()].to_owned());
                if in_bibliography {
                    tail.push(child);
                } else if let Some(chapter) = chapters.last_mut() {
                    chapter.content.push(child);
                } else {
                    front.push(child);
                }
            }
        }
    }
    if chapters.is_empty() {
        return Err(LayoutError::Xml(
            "没有找到章标题，未生成章节表格".to_owned(),
        ));
    }
    let bibliography: Vec<_> = bibliography
        .into_iter()
        .filter(|data| data.style.as_deref() == Some("Bibliography"))
        .collect();
    let target = chapters
        .iter()
        .position(|chapter| chapter.title.text.contains(&preset.bibliography.chapter));
    if target.is_none() && !bibliography.is_empty() {
        return Err(LayoutError::Xml(format!(
            "没有找到含“{}”的章标题，无法放置参考文献",
            preset.bibliography.chapter
        )));
    }
    Ok(Plan {
        front,
        chapters,
        back: tail,
        bibliography,
        target,
    })
}

fn paragraph_data(paragraph: &Paragraph, xml: &str) -> ParagraphData {
    ParagraphData {
        style: paragraph.style.clone(),
        text: paragraph.text().trim().to_owned(),
        xml: xml[paragraph.range.clone()].to_owned(),
        display_equation: paragraph
            .items
            .iter()
            .any(|item| matches!(item, mt_docx::Item::OMath { display: true, .. })),
    }
}

/// One equation's number as the layout writes it.
struct NumberedDisplay {
    /// The field or literal that shows the number, bookmark included.
    markup: String,
}

/// Where a cross-reference marker points.
struct ReferenceTarget {
    /// The bookmark around the number.
    bookmark: String,
    /// The number the bookmark shows, cached in the REF field.
    cached: String,
}

/// The numbering state carried through the body, in document order.
struct NumberingState<'a> {
    /// The scheme.
    style: NumberStyle,
    /// The first number of each sequence.
    start: usize,
    /// The source's description of each display equation.
    equations: &'a [EquationSpec],
    /// The document's XML before the rebuild, read for the names its bookmarks already use.
    xml: &'a str,
    /// How many descriptions have been consumed.
    index: usize,
    /// The next `ZEqnNum` number.
    bookmark_index: usize,
    /// The next free bookmark id.
    next_id: i32,
    /// The current chapter number, zero outside chapters.
    chapter: usize,
    /// The current section number within the chapter, zero before the first section.
    section: usize,
    /// The next automatic equation number.
    equation: usize,
    /// The references found while numbering, by label.
    references: BTreeMap<String, ReferenceTarget>,
}

impl<'a> NumberingState<'a> {
    fn new(
        preset: &DocumentPreset,
        equations: &'a [EquationSpec],
        xml: &'a str,
        next_id: i32,
        bookmark_index: usize,
    ) -> Self {
        let start = preset.equation.start.max(1);
        Self {
            style: number_style(preset.equation.numbering),
            start,
            equations,
            xml,
            index: 0,
            bookmark_index,
            next_id,
            chapter: 0,
            section: 0,
            equation: start,
            references: BTreeMap::new(),
        }
    }

    /// The next equation description; a missing one is an automatic number.
    fn take_spec(&mut self) -> EquationSpec {
        let spec = self.equations.get(self.index).cloned();
        self.index += 1;
        spec.unwrap_or(EquationSpec {
            numbered: true,
            tag: None,
            label: None,
        })
    }

    /// Enters a chapter: section and equation counters restart for composite schemes.
    fn enter_chapter(&mut self, chapter: usize) {
        self.chapter = chapter;
        if self.style != NumberStyle::Plain {
            self.section = 0;
            self.equation = self.start;
        }
    }

    /// The number to write for one equation, or nothing when it stays unnumbered.
    fn placement(
        &mut self,
        spec: &EquationSpec,
        chapter: Option<usize>,
    ) -> Option<NumberedDisplay> {
        if spec.tag.is_none() {
            if !spec.numbered {
                return None;
            }
            if self.style != NumberStyle::Plain && chapter.is_none() {
                return None;
            }
        }
        self.bookmark_index = next_bookmark_number(self.xml, self.bookmark_index);
        let bookmark = bookmark_name(self.bookmark_index);
        let id = self.next_id;
        self.next_id += 1;
        let (markup, cached) = match &spec.tag {
            Some(tag) => {
                let number = format!("({tag})");
                let text = xml::escape_text(&number);
                let run = format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>");
                (bookmark_runs(&bookmark, id, &run), number)
            }
            None => {
                let equation = self.equation;
                self.equation += 1;
                let (chapter_number, section_number) = match self.style {
                    NumberStyle::Plain | NumberStyle::Paragraph => (0, 0),
                    NumberStyle::Chapter => (self.chapter, 0),
                    NumberStyle::Section => (self.chapter, self.section),
                };
                let cached = match self.style {
                    NumberStyle::Plain | NumberStyle::Paragraph => format!("({equation})"),
                    NumberStyle::Chapter => format!("({chapter_number}.{equation})"),
                    NumberStyle::Section => {
                        format!("({chapter_number}.{section_number}.{equation})")
                    }
                };
                let markup = bookmarked_numbering_field_runs_at(
                    self.style,
                    chapter_number,
                    section_number,
                    equation,
                    &bookmark,
                    id,
                );
                (markup, cached)
            }
        };
        if let Some(label) = &spec.label {
            self.references.insert(
                label.clone(),
                ReferenceTarget {
                    bookmark: bookmark.clone(),
                    cached: cached.clone(),
                },
            );
        }
        Some(NumberedDisplay { markup })
    }
}

/// The mt-numbering scheme a preset names.
pub fn number_style(numbering: EquationNumbering) -> NumberStyle {
    match numbering {
        EquationNumbering::Plain => NumberStyle::Plain,
        EquationNumbering::Chapter => NumberStyle::Chapter,
        EquationNumbering::Section => NumberStyle::Section,
    }
}

/// Builds the body with its chapter tables and display-equation numbering.
fn build_body(
    plan: &Plan,
    preset: &DocumentPreset,
    numbering: &mut NumberingState<'_>,
) -> Result<String, LayoutError> {
    let text_width = page_text_width(preset);
    let body_height =
        preset.page.height.twips() - preset.page.top.twips() - preset.page.bottom.twips();
    let body_row = preset.chapter.min_body_row.twips().max(
        body_height
            - preset.chapter.title_row.twips()
            - preset.chapter.page_break_allowance.twips(),
    );

    let mut out = String::new();
    let mut figure = 0usize;
    let mut table = 0usize;
    if numbering.style == NumberStyle::Plain && numbering.start > 1 {
        out.push_str(&equation_start_paragraph(numbering.start));
    }
    if !plan.front.is_empty() {
        let mut counters = [0usize; 5];
        format_children(
            &plan.front,
            preset,
            &mut counters,
            &mut figure,
            &mut table,
            &mut out,
            numbering,
            None,
        )?;
        out.push_str(&page_break());
    }
    for (chapter_index, chapter) in plan.chapters.iter().enumerate() {
        if chapter_index > 0 {
            out.push_str(&page_break());
        }
        if !chapter.before.is_empty() {
            let mut counters = [0usize; 5];
            format_children(
                &chapter.before,
                preset,
                &mut counters,
                &mut figure,
                &mut table,
                &mut out,
                numbering,
                None,
            )?;
            out.push_str(&page_break());
        }
        let chapter_number = preset.chapter.start + chapter_index;
        let title = format_paragraph(
            &chapter.title,
            ParagraphKind::ChapterTitle {
                number: chapter_number,
            },
            preset,
        )?;
        let mut content = String::new();
        if numbering.style != NumberStyle::Plain {
            // MathType's default number shows its section counter, so a chapter scheme puts the
            // chapter number there as well as in the chapter counter.
            let section = match numbering.style {
                NumberStyle::Section => 0,
                _ => chapter_number,
            };
            content.push_str(&equation_section_paragraph(chapter_number, section));
            if numbering.start > 1 {
                content.push_str(&equation_start_paragraph(numbering.start));
            }
            numbering.enter_chapter(chapter_number);
        }
        let mut counters = [0usize; 5];
        format_children(
            &chapter.content,
            preset,
            &mut counters,
            &mut figure,
            &mut table,
            &mut content,
            numbering,
            Some(chapter_number),
        )?;
        if plan.target == Some(chapter_index) && !plan.bibliography.is_empty() {
            content.push_str(&bibliography_heading(preset));
            for entry in &plan.bibliography {
                content.push_str(&format_paragraph(
                    entry,
                    ParagraphKind::Bibliography,
                    preset,
                )?);
            }
        }
        if content.is_empty() || content.ends_with("</w:tbl>") {
            content.push_str("<w:p/>");
        }
        out.push_str(&chapter_table(
            &title, &content, text_width, body_row, preset,
        ));
    }
    if !plan.back.is_empty() {
        out.push_str(&page_break());
        let mut counters = [0usize; 5];
        let back_chapter = plan
            .chapters
            .len()
            .checked_sub(1)
            .map(|last| preset.chapter.start + last);
        format_children(
            &plan.back,
            preset,
            &mut counters,
            &mut figure,
            &mut table,
            &mut out,
            numbering,
            back_chapter,
        )?;
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn format_children(
    children: &[ChildData],
    preset: &DocumentPreset,
    counters: &mut [usize; 5],
    figure: &mut usize,
    table: &mut usize,
    out: &mut String,
    numbering: &mut NumberingState<'_>,
    chapter: Option<usize>,
) -> Result<(), LayoutError> {
    for child in children {
        match child {
            ChildData::Table(raw) => out.push_str(&format_table(raw, preset, numbering)?),
            ChildData::Paragraph(paragraph) => {
                let Some(level) = heading_level(paragraph.style.as_deref()) else {
                    if paragraph.display_equation {
                        let spec = numbering.take_spec();
                        let display = numbering.placement(&spec, chapter);
                        out.push_str(&format_paragraph(
                            paragraph,
                            ParagraphKind::DisplayEquation {
                                number: display.as_ref(),
                            },
                            preset,
                        )?);
                    } else {
                        let kind = match paragraph.style.as_deref() {
                            Some("ImageCaption") => {
                                *figure += 1;
                                ParagraphKind::Caption {
                                    label: &preset.caption.figure,
                                    number: *figure,
                                }
                            }
                            Some("TableCaption") => {
                                *table += 1;
                                ParagraphKind::Caption {
                                    label: &preset.caption.table,
                                    number: *table,
                                }
                            }
                            Some("CaptionedFigure") => ParagraphKind::CaptionedFigure,
                            _ => ParagraphKind::Body,
                        };
                        out.push_str(&format_paragraph(paragraph, kind, preset)?);
                    }
                    continue;
                };
                counters[level - 1] += 1;
                for deeper in counters.iter_mut().skip(level) {
                    *deeper = 0;
                }
                if paragraph.display_equation {
                    // A display equation inside a heading still holds its place in the source's
                    // equation sequence, though the heading itself is not numbered.
                    numbering.take_spec();
                }
                let number = counters[level - 1];
                if level == 2 && numbering.style == NumberStyle::Section && chapter.is_some() {
                    numbering.section = number;
                    out.push_str(&equation_section_paragraph(chapter.unwrap_or(0), number));
                    if numbering.start > 1 {
                        out.push_str(&equation_start_paragraph(numbering.start));
                    }
                    numbering.equation = numbering.start;
                }
                out.push_str(&format_paragraph(
                    paragraph,
                    ParagraphKind::Heading { level, number },
                    preset,
                )?);
            }
        }
    }
    Ok(())
}

/// One stretch of a text run: literal text or a cross-reference marker.
enum ReferenceSegment {
    Text(String),
    Reference(String),
}

/// Splits a run's text at its reference markers.
fn reference_segments(text: &str) -> Vec<ReferenceSegment> {
    let mut segments = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(REFERENCE_PREFIX) {
        if at > 0 {
            segments.push(ReferenceSegment::Text(rest[..at].to_owned()));
        }
        let after = &rest[at + REFERENCE_PREFIX.len()..];
        match after.find("]]") {
            Some(end) => {
                let encoded = &after[..end];
                match decode_marker(encoded) {
                    Some(label) => segments.push(ReferenceSegment::Reference(label)),
                    None => segments.push(ReferenceSegment::Text(
                        rest[..at + REFERENCE_PREFIX.len() + end + 2].to_owned(),
                    )),
                }
                rest = &after[end + 2..];
            }
            None => {
                segments.push(ReferenceSegment::Text(rest.to_owned()));
                return segments;
            }
        }
    }
    if !rest.is_empty() {
        segments.push(ReferenceSegment::Text(rest.to_owned()));
    }
    segments
}

/// Turns the reference markers the source left in text runs into `REF` fields.
fn rewrite_references(
    body: &str,
    references: &BTreeMap<String, ReferenceTarget>,
) -> Result<String, LayoutError> {
    const OPEN: &str = "<w:body>";
    const CLOSE: &str = "</w:body>";
    let wrapped = format!("{OPEN}{body}{CLOSE}");
    let root = xml::parse(&wrapped)
        .map_err(|error| LayoutError::Xml(format!("重排后的正文无法解析：{error}")))?;
    let mut runs = Vec::new();
    root.descendants("w", "r", &mut runs);
    let mut edits = Vec::new();
    for run in runs {
        let text = run.text(&wrapped);
        if !text.contains(REFERENCE_PREFIX) {
            continue;
        }
        let properties = run
            .child("rPr")
            .map(|properties| properties.slice(&wrapped).to_owned())
            .unwrap_or_default();
        let mut replacement = String::new();
        for segment in reference_segments(&text) {
            match segment {
                ReferenceSegment::Text(text) if !text.is_empty() => {
                    replacement.push_str(&run_with(
                        &format!(
                            "<w:t xml:space=\"preserve\">{}</w:t>",
                            xml::escape_text(&text)
                        ),
                        &properties,
                    ));
                }
                ReferenceSegment::Text(_) => {}
                ReferenceSegment::Reference(label) => match references.get(&label) {
                    Some(target) => {
                        let instruction =
                            xml::escape_text(&format!(" {} ", reference_code(&target.bookmark)));
                        let cached = xml::escape_text(&target.cached);
                        replacement.push_str(&run_with(
                            "<w:fldChar w:fldCharType=\"begin\"/>",
                            &properties,
                        ));
                        replacement.push_str(&run_with(
                            &format!(
                                "<w:instrText xml:space=\"preserve\">{instruction}</w:instrText>"
                            ),
                            &properties,
                        ));
                        replacement.push_str(&run_with(
                            "<w:fldChar w:fldCharType=\"separate\"/>",
                            &properties,
                        ));
                        replacement.push_str(&run_with(
                            &format!("<w:t xml:space=\"preserve\">{cached}</w:t>"),
                            &properties,
                        ));
                        replacement
                            .push_str(&run_with("<w:fldChar w:fldCharType=\"end\"/>", &properties));
                    }
                    None => replacement.push_str(&run_with(
                        &format!(
                            "<w:t xml:space=\"preserve\">{}</w:t>",
                            xml::escape_text(&format!("[{label}]"))
                        ),
                        &properties,
                    )),
                },
            }
        }
        edits.push((run.range.clone(), replacement));
    }
    let rewritten = xml::apply_edits(&wrapped, edits);
    Ok(rewritten[OPEN.len()..rewritten.len() - CLOSE.len()].to_owned())
}

/// The level of a `Heading2` through `Heading5` style.
fn heading_level(style: Option<&str>) -> Option<usize> {
    let digits = style?.strip_prefix("Heading")?;
    let level: usize = digits.parse().ok()?;
    (2..=5).contains(&level).then_some(level)
}

/// The heading placed above bibliography entries.
fn bibliography_heading(preset: &DocumentPreset) -> String {
    let text = xml::escape_text(&preset.bibliography.heading);
    let run = run_xml(
        &format!("<w:t xml:space=\"preserve\">{text}</w:t>"),
        &body_run(preset, Some(true)),
    );
    let properties = paragraph_properties_from(
        None,
        "",
        &ParagraphSpec {
            align: Some(Alignment::Left),
            line_spacing: Some(preset.text.line_spacing),
            space_before_lines: Some(0),
            space_after_lines: Some(0),
            first_line: Some((0.0, 0)),
            ..ParagraphSpec::default()
        },
    );
    format!("<w:p>{properties}{run}</w:p>")
}

/// How one paragraph is set.
#[derive(Clone, Copy)]
enum ParagraphKind<'a> {
    Body,
    DisplayEquation { number: Option<&'a NumberedDisplay> },
    ChapterTitle { number: usize },
    Heading { level: usize, number: usize },
    Caption { label: &'a str, number: usize },
    CaptionedFigure,
    Bibliography,
    TableCell { align: Alignment },
}

/// Formats one paragraph fragment.
fn format_paragraph(
    paragraph: &ParagraphData,
    kind: ParagraphKind<'_>,
    preset: &DocumentPreset,
) -> Result<String, LayoutError> {
    let source = &paragraph.xml;
    let parsed = xml::parse(source)
        .map_err(|error| LayoutError::Xml(format!("段落“{}”无法解析：{error}", paragraph.text)))?;
    let expanded = parsed.empty.then(|| xml::expand_empty(source, &parsed, ""));
    let fragment = expanded.as_deref().unwrap_or(source);
    let root = if expanded.is_some() {
        xml::parse(fragment)?
    } else {
        parsed
    };
    let mut edits = Vec::new();
    let (spec, heading_text) = match kind {
        ParagraphKind::ChapterTitle { number } => {
            let style = &preset.headings[0];
            (
                ParagraphSpec {
                    align: Some(style.align),
                    line_spacing: Some(style.line_spacing),
                    first_line: Some((style.first_line, chars_twips(style.first_line, style.size))),
                    space_before_lines: Some(style.space_before_lines),
                    space_after_lines: Some(style.space_after_lines),
                    ..ParagraphSpec::default()
                },
                Some(number_prefix(number, style.numbering)),
            )
        }
        ParagraphKind::Heading { level, number } => {
            let style = &preset.headings[level - 1];
            (
                ParagraphSpec {
                    align: Some(style.align),
                    line_spacing: Some(style.line_spacing),
                    first_line: Some((style.first_line, chars_twips(style.first_line, style.size))),
                    space_before_lines: Some(style.space_before_lines),
                    space_after_lines: Some(style.space_after_lines),
                    ..ParagraphSpec::default()
                },
                Some(number_prefix(number, style.numbering)),
            )
        }
        ParagraphKind::Body => (
            ParagraphSpec {
                align: Some(Alignment::Justify),
                line_spacing: Some(preset.text.line_spacing),
                first_line: Some((
                    preset.text.first_line,
                    chars_twips(preset.text.first_line, preset.text.size),
                )),
                space_before_lines: Some(0),
                space_after_lines: Some(0),
                ..ParagraphSpec::default()
            },
            None,
        ),
        ParagraphKind::DisplayEquation { number } => (
            if number.is_some() {
                ParagraphSpec {
                    align: Some(Alignment::Left),
                    line_spacing: Some(preset.text.line_spacing),
                    first_line: Some((0.0, 0)),
                    space_before_lines: Some(0),
                    space_after_lines: Some(0),
                    tabs: Some((page_text_width(preset) / 2, page_text_width(preset))),
                    ..ParagraphSpec::default()
                }
            } else {
                ParagraphSpec {
                    align: Some(Alignment::Center),
                    line_spacing: Some(preset.text.line_spacing),
                    first_line: Some((0.0, 0)),
                    space_before_lines: Some(0),
                    space_after_lines: Some(0),
                    ..ParagraphSpec::default()
                }
            },
            None,
        ),
        ParagraphKind::Caption { .. } => (
            ParagraphSpec {
                align: Some(Alignment::Center),
                first_line: Some((0.0, 0)),
                space_before_lines: Some(0),
                space_after_lines: Some(0),
                ..ParagraphSpec::default()
            },
            None,
        ),
        ParagraphKind::CaptionedFigure => (
            ParagraphSpec {
                align: Some(Alignment::Center),
                first_line: Some((0.0, 0)),
                space_before_lines: Some(0),
                space_after_lines: Some(0),
                ..ParagraphSpec::default()
            },
            None,
        ),
        ParagraphKind::Bibliography => (
            ParagraphSpec {
                line_spacing: Some(preset.text.line_spacing),
                space_before_lines: Some(0),
                space_after_lines: Some(0),
                hanging: Some(chars_twips(preset.bibliography.hanging, preset.text.size)),
                ..ParagraphSpec::default()
            },
            None,
        ),
        ParagraphKind::TableCell { align } => (
            ParagraphSpec {
                align: Some(align),
                line_spacing: Some(1.0),
                first_line: Some((0.0, 0)),
                space_before_lines: Some(0),
                space_after_lines: Some(0),
                ..ParagraphSpec::default()
            },
            None,
        ),
    };
    let properties = paragraph_properties_from(root.child("pPr"), fragment, &spec);
    match root.child("pPr") {
        Some(existing) => edits.push((existing.range.clone(), properties)),
        None => edits.push((root.open_end..root.open_end, properties)),
    }

    let content_start = root
        .child("pPr")
        .map(|existing| existing.range.end)
        .unwrap_or(root.open_end);

    let run_spec = match kind {
        ParagraphKind::ChapterTitle { .. } => heading_run(&preset.headings[0]),
        ParagraphKind::Heading { level, .. } => heading_run(&preset.headings[level - 1]),
        ParagraphKind::Caption { .. } => caption_run(preset),
        ParagraphKind::TableCell { .. } => RunSpec {
            size: Some(preset.chapter.content_size),
            ..RunSpec::default()
        },
        _ => body_run(preset, None),
    };
    let mut runs = Vec::new();
    root.descendants("w", "r", &mut runs);
    for run in runs {
        edits.push(run_properties_edit(run, fragment, &run_spec));
    }

    match kind {
        ParagraphKind::ChapterTitle { .. } => edits.extend(heading_edits(
            &root,
            fragment,
            &paragraph.text,
            &preset.headings[0],
            heading_text,
            content_start,
            &run_spec,
        )),
        ParagraphKind::Heading { level, .. } => edits.extend(heading_edits(
            &root,
            fragment,
            &paragraph.text,
            &preset.headings[level - 1],
            heading_text,
            content_start,
            &run_spec,
        )),
        ParagraphKind::Caption { label, number } => {
            edits.push((
                content_start..content_start,
                caption_prefix(label, number, preset),
            ));
        }
        ParagraphKind::DisplayEquation {
            number: Some(number),
        } => {
            edits.push((content_start..content_start, tab_run(preset)));
            let mut fragment = tab_run(preset);
            fragment.push_str(&styled_runs(&number.markup, preset));
            edits.push((root.close_start..root.close_start, fragment));
        }
        _ => {}
    }

    let formatted = xml::apply_edits(fragment, edits);
    if matches!(kind, ParagraphKind::Bibliography) {
        Ok(rewrite_number_separator(&formatted))
    } else {
        Ok(formatted)
    }
}

/// A generated run with a heading's or body's character properties.
fn run_with(content: &str, properties: &str) -> String {
    format!("<w:r>{properties}{content}</w:r>")
}

fn run_xml(content: &str, spec: &RunSpec) -> String {
    run_with(content, &run_properties_xml(spec))
}

fn run_properties_xml(spec: &RunSpec) -> String {
    format!("<w:rPr>{}</w:rPr>", new_run_properties(spec))
}

fn caption_prefix(label: &str, number: usize, preset: &DocumentPreset) -> String {
    let properties = caption_run(preset);
    let label = xml::escape_text(&format!("{label} "));
    let mut out = run_xml(
        &format!("<w:t xml:space=\"preserve\">{label}</w:t>"),
        &properties,
    );
    let instruction = xml::escape_text(&format!(" SEQ {label} \\* ARABIC "));
    out.push_str(&field_runs(&instruction, &number.to_string(), &properties));
    out.push_str(&run_xml("<w:t xml:space=\"preserve\"> </w:t>", &properties));
    out
}

fn caption_run(preset: &DocumentPreset) -> RunSpec {
    RunSpec {
        west: Some(preset.text.west.clone()),
        east: Some(preset.text.east.clone()),
        size: Some(preset.text.size),
        bold: None,
        italic: Some(false),
        black: false,
    }
}

fn field_runs(instruction: &str, value: &str, properties: &RunSpec) -> String {
    let begin = run_xml("<w:fldChar w:fldCharType=\"begin\"/>", properties);
    let instruction = run_xml(
        &format!("<w:instrText xml:space=\"preserve\">{instruction}</w:instrText>"),
        properties,
    );
    let separate = run_xml("<w:fldChar w:fldCharType=\"separate\"/>", properties);
    let cached = run_xml(
        &format!("<w:t xml:space=\"preserve\">{value}</w:t>"),
        properties,
    );
    let end = run_xml("<w:fldChar w:fldCharType=\"end\"/>", properties);
    format!("{begin}{instruction}{separate}{cached}{end}")
}

fn tab_run(preset: &DocumentPreset) -> String {
    run_xml("<w:tab/>", &body_run(preset, None))
}

/// Gives the visible text runs of generated field markup the body's character properties.
///
/// The fields themselves are mt-numbering's spelling. Its visible number runs carry no
/// properties, so they would take the paragraph style's font instead of the preset's; hidden
/// runs keep their own `w:vanish` and are left alone.
fn styled_runs(fragment: &str, preset: &DocumentPreset) -> String {
    let properties = run_properties_xml(&body_run(preset, None));
    let mut out = String::with_capacity(fragment.len() + properties.len() * 4);
    let mut rest = fragment;
    while let Some(at) = rest.find("<w:r>") {
        out.push_str(&rest[..at + "<w:r>".len()]);
        rest = &rest[at + "<w:r>".len()..];
        if rest.starts_with("<w:t") {
            out.push_str(&properties);
        }
    }
    out.push_str(rest);
    out
}

/// Character properties: only what a run should set, with other properties left in place.
#[derive(Clone, Default)]
struct RunSpec {
    west: Option<String>,
    east: Option<String>,
    size: Option<Length>,
    bold: Option<bool>,
    italic: Option<bool>,
    black: bool,
}

fn body_run(preset: &DocumentPreset, bold: Option<bool>) -> RunSpec {
    RunSpec {
        west: Some(preset.text.west.clone()),
        east: Some(preset.text.east.clone()),
        size: Some(preset.text.size),
        bold,
        italic: None,
        black: false,
    }
}

fn heading_run(style: &HeadingStyle) -> RunSpec {
    RunSpec {
        west: Some(style.west.clone()),
        east: Some(style.east.clone()),
        size: Some(style.size),
        bold: Some(style.bold),
        italic: Some(style.italic),
        black: true,
    }
}

/// The character properties a run spec sets, in schema order.
fn new_run_properties(spec: &RunSpec) -> String {
    ordered(new_run_parts(spec))
}

fn new_run_parts(spec: &RunSpec) -> Vec<(u8, String)> {
    let mut parts = Vec::new();
    if let Some(west) = &spec.west {
        let east = spec.east.as_deref().unwrap_or(west);
        let west = xml::escape_attribute(west);
        let east = xml::escape_attribute(east);
        parts.push((
            rpr_rank("rFonts"),
            format!(
                "<w:rFonts w:ascii=\"{west}\" w:hAnsi=\"{west}\" w:eastAsia=\"{east}\" w:cs=\"{west}\"/>"
            ),
        ));
    }
    if let Some(bold) = spec.bold {
        let value = if bold { "" } else { " w:val=\"0\"" };
        parts.push((rpr_rank("b"), format!("<w:b{value}/>")));
        parts.push((rpr_rank("bCs"), format!("<w:bCs{value}/>")));
    }
    if let Some(italic) = spec.italic {
        let value = if italic { "" } else { " w:val=\"0\"" };
        parts.push((rpr_rank("i"), format!("<w:i{value}/>")));
        parts.push((rpr_rank("iCs"), format!("<w:iCs{value}/>")));
    }
    if spec.black {
        parts.push((rpr_rank("color"), "<w:color w:val=\"000000\"/>".to_owned()));
    }
    if let Some(size) = spec.size {
        let half = size.half_points();
        parts.push((rpr_rank("sz"), format!("<w:sz w:val=\"{half}\"/>")));
        parts.push((rpr_rank("szCs"), format!("<w:szCs w:val=\"{half}\"/>")));
    }
    parts
}

/// The edit that replaces or inserts a run's `w:rPr`.
fn run_properties_edit(run: &Element, xml: &str, spec: &RunSpec) -> (Range<usize>, String) {
    let overridden = |name: &str| match name {
        "rFonts" => spec.west.is_some() || spec.east.is_some(),
        "sz" | "szCs" => spec.size.is_some(),
        "b" | "bCs" => spec.bold.is_some(),
        "i" | "iCs" => spec.italic.is_some(),
        "color" => spec.black,
        _ => false,
    };
    let mut parts = new_run_parts(spec);
    if let Some(existing) = run.child("rPr") {
        for child in &existing.children {
            if overridden(&child.name) {
                continue;
            }
            parts.push((rpr_rank(&child.name), child.slice(xml).to_owned()));
        }
    }
    let properties = format!("<w:rPr>{}</w:rPr>", ordered(parts));
    if run.empty {
        return (run.range.clone(), xml::expand_empty(xml, run, &properties));
    }
    match run.child("rPr") {
        Some(existing) => (existing.range.clone(), properties),
        None => (run.open_end..run.open_end, properties),
    }
}

/// Places property children in the order the schema declares.
fn ordered(mut parts: Vec<(u8, String)>) -> String {
    parts.sort_by_key(|(rank, _)| *rank);
    parts.into_iter().map(|(_, xml)| xml).collect()
}

fn rpr_rank(name: &str) -> u8 {
    match name {
        "rStyle" => 0,
        "rFonts" => 1,
        "b" => 2,
        "bCs" => 3,
        "i" => 4,
        "iCs" => 5,
        "caps" => 6,
        "smallCaps" => 7,
        "strike" => 8,
        "dstrike" => 9,
        "outline" => 10,
        "shadow" => 11,
        "emboss" => 12,
        "imprint" => 13,
        "noProof" => 14,
        "snapToGrid" => 15,
        "vanish" => 16,
        "webHidden" => 17,
        "color" => 18,
        "spacing" => 19,
        "w" => 20,
        "kern" => 21,
        "position" => 22,
        "sz" => 23,
        "szCs" => 24,
        "highlight" => 25,
        "u" => 26,
        "effect" => 27,
        "bdr" => 28,
        "shd" => 29,
        "fitText" => 30,
        "vertAlign" => 31,
        "rtl" => 32,
        "cs" => 33,
        "em" => 34,
        "lang" => 35,
        "eastAsianLayout" => 36,
        "specVanish" => 37,
        "oMath" => 38,
        "rPrChange" => 39,
        _ => 60,
    }
}

fn ppr_rank(name: &str) -> u8 {
    match name {
        "pStyle" => 0,
        "keepNext" => 1,
        "keepLines" => 2,
        "pageBreakBefore" => 3,
        "framePr" => 4,
        "widowControl" => 5,
        "numPr" => 6,
        "suppressLineNumbers" => 7,
        "pBdr" => 8,
        "shd" => 9,
        "tabs" => 10,
        "suppressAutoHyphens" => 11,
        "kinsoku" => 12,
        "wordWrap" => 13,
        "overflowPunct" => 14,
        "topLinePunct" => 15,
        "autoSpaceDE" => 16,
        "autoSpaceDN" => 17,
        "bidi" => 18,
        "adjustRightInd" => 19,
        "snapToGrid" => 20,
        "spacing" => 21,
        "ind" => 22,
        "contextualSpacing" => 23,
        "mirrorIndents" => 24,
        "suppressOverlap" => 25,
        "jc" => 26,
        "textDirection" => 27,
        "textAlignment" => 28,
        "textboxTightWrap" => 29,
        "outlineLvl" => 30,
        "divId" => 31,
        "cnfStyle" => 32,
        "rPr" => 33,
        "sectPr" => 34,
        "pPrChange" => 35,
        _ => 60,
    }
}

/// Paragraph properties to override, each optional so untouched ones stay as they are.
#[derive(Default)]
struct ParagraphSpec {
    align: Option<Alignment>,
    line_spacing: Option<f64>,
    first_line: Option<(f64, i64)>,
    space_before_lines: Option<u32>,
    space_after_lines: Option<u32>,
    tabs: Option<(i64, i64)>,
    hanging: Option<i64>,
}

/// Builds `w:pPr`, keeping the style reference and any property not overridden.
fn paragraph_properties_from(
    existing: Option<&Element>,
    xml: &str,
    spec: &ParagraphSpec,
) -> String {
    let mut parts = Vec::new();
    if let Some(style) = existing.and_then(|element| element.child("pStyle")) {
        parts.push((ppr_rank("pStyle"), style.slice(xml).to_owned()));
    }
    if let Some((center, right)) = spec.tabs {
        parts.push((
            ppr_rank("tabs"),
            format!(
                "<w:tabs><w:tab w:val=\"center\" w:pos=\"{center}\"/><w:tab w:val=\"right\" w:pos=\"{right}\"/></w:tabs>"
            ),
        ));
    }
    if let Some(line) = spec.line_spacing {
        let before = spec.space_before_lines.unwrap_or(0);
        let after = spec.space_after_lines.unwrap_or(0);
        let line_twips = (line * LINE).round() as i64;
        parts.push((
            ppr_rank("spacing"),
            format!(
                "<w:spacing w:before=\"{}\" w:beforeLines=\"{}\" w:after=\"{}\" w:afterLines=\"{}\" w:line=\"{line_twips}\" w:lineRule=\"auto\"/>",
                before * 240,
                before * 100,
                after * 240,
                after * 100
            ),
        ));
    }
    if let Some(hanging) = spec.hanging {
        parts.push((
            ppr_rank("ind"),
            format!("<w:ind w:left=\"{hanging}\" w:hanging=\"{hanging}\"/>"),
        ));
    } else if let Some((chars, twips)) = spec.first_line {
        let indent = if chars > 0.0 {
            format!(
                "<w:ind w:firstLine=\"{twips}\" w:firstLineChars=\"{}\"/>",
                (chars * 100.0).round() as i64
            )
        } else {
            "<w:ind w:firstLine=\"0\" w:firstLineChars=\"0\"/>".to_owned()
        };
        parts.push((ppr_rank("ind"), indent));
    }
    if let Some(align) = spec.align {
        parts.push((
            ppr_rank("jc"),
            format!("<w:jc w:val=\"{}\"/>", align_text(align)),
        ));
    }
    if let Some(existing) = existing {
        for child in &existing.children {
            if matches!(
                child.name.as_str(),
                "pStyle" | "tabs" | "spacing" | "ind" | "jc"
            ) {
                continue;
            }
            parts.push((ppr_rank(&child.name), child.slice(xml).to_owned()));
        }
    }
    format!("<w:pPr>{}</w:pPr>", ordered(parts))
}

fn align_text(align: Alignment) -> &'static str {
    match align {
        Alignment::Left => "left",
        Alignment::Center => "center",
        Alignment::Right => "right",
        Alignment::Justify => "both",
    }
}

/// The edits that add a heading's number while keeping its runs, formulas and bookmarks.
fn heading_edits(
    root: &Element,
    xml: &str,
    text: &str,
    style: &HeadingStyle,
    prefix: Option<String>,
    content_start: usize,
    run_spec: &RunSpec,
) -> Vec<(Range<usize>, String)> {
    let mut edits = Vec::new();
    let stripped = strip_existing_number(text, style.numbering);
    let removed = text.len() - stripped.len();
    if removed > 0 {
        edits.extend(strip_prefix_edits(root, xml, removed));
    }
    if let Some(prefix) = prefix {
        if !prefix.is_empty() {
            let run = run_xml(
                &format!(
                    "<w:t xml:space=\"preserve\">{}</w:t>",
                    xml::escape_text(&prefix)
                ),
                run_spec,
            );
            edits.push((content_start..content_start, run));
        }
    }
    edits
}

/// The numbering prefix a heading carries.
fn number_prefix(number: usize, numbering: Numbering) -> String {
    match numbering {
        Numbering::None => String::new(),
        Numbering::Chinese => format!("{}、", chinese_number(number)),
        Numbering::ChineseParen => format!("（{}）", chinese_number(number)),
        Numbering::ArabicDot => format!("{number}. "),
        Numbering::ArabicParen => format!("（{number}）"),
        Numbering::ArabicParenClose => format!("{number}）"),
    }
}

/// Removes a number from the first text nodes, keeping the rest of the heading content.
fn strip_prefix_edits(root: &Element, xml: &str, bytes: usize) -> Vec<(Range<usize>, String)> {
    let mut texts = Vec::new();
    root.descendants("w", "t", &mut texts);
    let mut remaining = bytes;
    let mut started = false;
    let mut edits = Vec::new();
    for text in texts {
        if remaining == 0 {
            break;
        }
        let value = text.text(xml);
        let offset = if started {
            0
        } else {
            let trimmed = value.trim_start();
            if trimmed.is_empty() {
                continue;
            }
            started = true;
            value.len() - trimmed.len()
        };
        let mut cut = remaining.min(value.len() - offset);
        while cut > 0 && !value.is_char_boundary(offset + cut) {
            cut -= 1;
        }
        let rest = format!("{}{}", &value[..offset], &value[offset + cut..]);
        edits.push((text.open_end..text.close_start, xml::escape_text(&rest)));
        remaining -= cut;
    }
    edits
}

/// Removes a number at the start only when it is spelled like this heading level's scheme.
fn strip_existing_number(text: &str, numbering: Numbering) -> &str {
    let text = text.trim_start();
    match numbering {
        Numbering::None => text,
        Numbering::Chinese => {
            let (number, rest) = take_chinese(text);
            if number.is_empty() {
                return text;
            }
            if let Some(rest) = rest.strip_prefix('、') {
                return rest.trim_start();
            }
            text
        }
        Numbering::ChineseParen => {
            let Some(rest) = text.strip_prefix('（').or_else(|| text.strip_prefix('(')) else {
                return text;
            };
            let (number, rest) = take_chinese(rest);
            if number.is_empty() {
                return text;
            }
            if let Some(rest) = rest.strip_prefix('）').or_else(|| rest.strip_prefix(')')) {
                return rest.trim_start();
            }
            text
        }
        Numbering::ArabicDot => {
            let (number, rest) = take_digits(text, 2);
            if number.is_empty() {
                return text;
            }
            let Some(rest) = rest.strip_prefix('.') else {
                return text;
            };
            if rest.chars().next().is_some_and(char::is_whitespace) {
                return rest.trim_start();
            }
            text
        }
        Numbering::ArabicParen => {
            let Some(rest) = text.strip_prefix('（').or_else(|| text.strip_prefix('(')) else {
                return text;
            };
            let (number, rest) = take_digits(rest, 3);
            if number.is_empty() {
                return text;
            }
            if let Some(rest) = rest.strip_prefix('）').or_else(|| rest.strip_prefix(')')) {
                return rest.trim_start();
            }
            text
        }
        Numbering::ArabicParenClose => {
            let (number, rest) = take_digits(text, 3);
            if number.is_empty() {
                return text;
            }
            if let Some(rest) = rest.strip_prefix('）').or_else(|| rest.strip_prefix(')')) {
                return rest.trim_start();
            }
            text
        }
    }
}

fn take_digits(text: &str, limit: usize) -> (&str, &str) {
    let mut end = 0;
    let mut count = 0;
    for (index, character) in text.char_indices() {
        if character.is_ascii_digit() && count < limit {
            end = index + character.len_utf8();
            count += 1;
        } else {
            break;
        }
    }
    (&text[..end], &text[end..])
}

fn take_chinese(text: &str) -> (&str, &str) {
    let mut end = 0;
    for (index, character) in text.char_indices() {
        if is_chinese_number(character) {
            end = index + character.len_utf8();
        } else {
            break;
        }
    }
    (&text[..end], &text[end..])
}

fn is_chinese_number(character: char) -> bool {
    matches!(
        character,
        '零' | '一' | '二' | '三' | '四' | '五' | '六' | '七' | '八' | '九' | '十'
    )
}

/// Chinese numerals up to `九千九百九十九`; larger values stay Arabic.
fn chinese_number(value: usize) -> String {
    const DIGITS: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    if value < 100 {
        return chinese_below_hundred(value);
    }
    if value < 1000 {
        return chinese_below_thousand(value);
    }
    if value < 10000 {
        let high = value / 1000;
        let rest = value % 1000;
        let high = DIGITS[high];
        if rest == 0 {
            return format!("{high}千");
        }
        if rest < 10 {
            return format!("{high}千零{}", DIGITS[rest]);
        }
        if rest < 100 {
            return format!("{high}千零{}", chinese_tens(rest));
        }
        return format!("{high}千{}", chinese_below_thousand(rest));
    }
    value.to_string()
}

fn chinese_below_hundred(value: usize) -> String {
    const DIGITS: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    if value < 10 {
        return DIGITS[value].to_string();
    }
    if value < 20 {
        let rest = if value % 10 == 0 {
            String::new()
        } else {
            DIGITS[value % 10].to_string()
        };
        return format!("十{rest}");
    }
    let rest = if value % 10 == 0 {
        String::new()
    } else {
        DIGITS[value % 10].to_string()
    };
    format!("{}十{rest}", DIGITS[value / 10])
}

fn chinese_below_thousand(value: usize) -> String {
    const DIGITS: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    let high = value / 100;
    let rest = value % 100;
    if rest == 0 {
        return format!("{}百", DIGITS[high]);
    }
    if rest < 10 {
        return format!("{}百零{}", DIGITS[high], DIGITS[rest]);
    }
    format!("{}百{}", DIGITS[high], chinese_tens(rest))
}

/// Tens after a higher unit: `一百一十`, not `一百十`.
fn chinese_tens(value: usize) -> String {
    const DIGITS: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    let tens = value / 10;
    let ones = value % 10;
    if ones == 0 {
        format!("{}十", DIGITS[tens])
    } else {
        format!("{}十{}", DIGITS[tens], DIGITS[ones])
    }
}

fn chars_twips(chars: f64, size: Length) -> i64 {
    (chars * size.twips() as f64).round() as i64
}

fn page_text_width(preset: &DocumentPreset) -> i64 {
    preset.page.width.twips() - preset.page.left.twips() - preset.page.right.twips()
}

/// Rewrites `[n]` and the whitespace after it to a single space, without touching the rest.
fn rewrite_number_separator(fragment: &str) -> String {
    let Ok(root) = xml::parse(fragment) else {
        return fragment.to_owned();
    };
    let mut texts = Vec::new();
    root.descendants("w", "t", &mut texts);
    let mut concatenated = String::new();
    let mut bracket_index = None;
    for (index, text) in texts.iter().enumerate() {
        let value = text.text(fragment);
        concatenated.push_str(&value);
        if bracket_index.is_none()
            && concatenated.trim_start().starts_with('[')
            && value.contains(']')
        {
            bracket_index = Some(index);
        }
    }
    let Some(bracket_index) = bracket_index else {
        return fragment.to_owned();
    };
    let bracket = texts[bracket_index];
    let raw = bracket.text(fragment);
    let close = raw.rfind(']').unwrap_or(raw.len().saturating_sub(1));
    let end = (close + 1).min(raw.len());
    let prefix = &raw[..end];
    let tail = raw[end..].trim_start();
    let mut edits = Vec::new();
    if tail.is_empty() {
        edits.push((
            bracket.open_end..bracket.close_start,
            xml::escape_text(prefix),
        ));
    } else {
        edits.push((
            bracket.open_end..bracket.close_start,
            xml::escape_text(&format!("{prefix} {tail}")),
        ));
        return xml::apply_edits(fragment, edits);
    }

    let mut runs = Vec::new();
    root.descendants("w", "r", &mut runs);
    let Some(bracket_run) = runs
        .iter()
        .find(|run| run.range.start <= bracket.range.start && bracket.range.end <= run.range.end)
    else {
        return xml::apply_edits(fragment, edits);
    };
    for tab in bracket_run.children_named("tab") {
        edits.push((tab.range.clone(), String::new()));
    }
    for run in runs
        .iter()
        .filter(|run| run.range.start > bracket_run.range.start)
    {
        let text = run.text(fragment);
        if text.trim().is_empty() {
            edits.push((run.range.clone(), String::new()));
            continue;
        }
        let mut run_texts = Vec::new();
        run.descendants("w", "t", &mut run_texts);
        if let Some(first) = run_texts.first() {
            let value = first.text(fragment);
            edits.push((
                first.open_end..first.close_start,
                xml::escape_text(&format!(" {}", value.trim_start())),
            ));
        }
        for tab in run.children_named("tab") {
            edits.push((tab.range.clone(), String::new()));
        }
        break;
    }
    xml::apply_edits(fragment, edits)
}

// ------------------------------------------------------------------ tables

fn format_table(
    raw: &str,
    preset: &DocumentPreset,
    numbering: &mut NumberingState<'_>,
) -> Result<String, LayoutError> {
    let root = xml::parse(raw)?;
    let mut edits = Vec::new();
    let properties = table_properties(root.child("tblPr"), raw, preset);
    match root.child("tblPr") {
        Some(existing) => edits.push((existing.range.clone(), properties)),
        None => edits.push((root.open_end..root.open_end, properties)),
    }
    for (row_index, row) in root.children_named("tr").enumerate() {
        let row_properties = row_properties(row.child("trPr"), raw, row_index == 0);
        match row.child("trPr") {
            Some(existing) => edits.push((existing.range.clone(), row_properties)),
            None => edits.push((row.open_end..row.open_end, row_properties)),
        }
        for (column_index, cell) in row.children_named("tc").enumerate() {
            let cell_properties = cell_properties(cell.child("tcPr"), raw);
            match cell.child("tcPr") {
                Some(existing) => edits.push((existing.range.clone(), cell_properties)),
                None => edits.push((cell.open_end..cell.open_end, cell_properties)),
            }
            let align = if row_index == 0 || column_index != 1 {
                Alignment::Center
            } else {
                Alignment::Left
            };
            for paragraph in cell.children_named("p") {
                // A display equation inside a table keeps the document's equation sequence in
                // step even though the table cell does not receive a number.
                if paragraph.slice(raw).contains("m:oMathPara") {
                    numbering.take_spec();
                }
                let data = ParagraphData {
                    style: None,
                    text: String::new(),
                    xml: paragraph.slice(raw).to_owned(),
                    display_equation: false,
                };
                let formatted =
                    format_paragraph(&data, ParagraphKind::TableCell { align }, preset)?;
                edits.push((paragraph.range.clone(), formatted));
            }
            for nested in cell.children_named("tbl") {
                let formatted = format_table(nested.slice(raw), preset, numbering)?;
                edits.push((nested.range.clone(), formatted));
            }
        }
    }
    Ok(xml::apply_edits(raw, edits))
}

fn table_properties(existing: Option<&Element>, xml: &str, preset: &DocumentPreset) -> String {
    let mut parts = Vec::new();
    if let Some(style) = existing.and_then(|element| element.child("tblStyle")) {
        parts.push((tblpr_rank("tblStyle"), style.slice(xml).to_owned()));
    }
    if let Some(width) = existing.and_then(|element| element.child("tblW")) {
        parts.push((tblpr_rank("tblW"), width.slice(xml).to_owned()));
    }
    parts.push((tblpr_rank("jc"), "<w:jc w:val=\"center\"/>".to_owned()));
    parts.push((
        tblpr_rank("tblBorders"),
        borders_xml(
            preset.chapter.content_border,
            &[
                ("top", true),
                ("left", true),
                ("bottom", true),
                ("right", true),
                ("insideH", true),
                ("insideV", true),
            ],
        ),
    ));
    if let Some(existing) = existing {
        for child in &existing.children {
            if matches!(
                child.name.as_str(),
                "tblStyle" | "tblW" | "jc" | "tblBorders"
            ) {
                continue;
            }
            parts.push((tblpr_rank(&child.name), child.slice(xml).to_owned()));
        }
    }
    format!("<w:tblPr>{}</w:tblPr>", ordered(parts))
}

fn tblpr_rank(name: &str) -> u8 {
    match name {
        "tblStyle" => 0,
        "tblpPr" => 1,
        "tblOverlap" => 2,
        "bidiVisual" => 3,
        "tblStyleRowBandSize" => 4,
        "tblStyleColBandSize" => 5,
        "tblW" => 6,
        "jc" => 7,
        "tblCellSpacing" => 8,
        "tblInd" => 9,
        "tblBorders" => 10,
        "shd" => 11,
        "tblLayout" => 12,
        "tblCellMar" => 13,
        "tblLook" => 14,
        "tblCaption" => 15,
        "tblDescription" => 16,
        "tblPrChange" => 17,
        _ => 60,
    }
}

fn row_properties(existing: Option<&Element>, xml: &str, header: bool) -> String {
    let mut out = String::from("<w:trPr>");
    let mut written = !header;
    if let Some(existing) = existing {
        for child in &existing.children {
            if child.name == "tblHeader" {
                continue;
            }
            if !written
                && matches!(
                    child.name.as_str(),
                    "tblCellSpacing" | "jc" | "hidden" | "ins" | "del" | "trPrChange"
                )
            {
                out.push_str("<w:tblHeader/>");
                written = true;
            }
            out.push_str(child.slice(xml));
        }
    }
    if !written {
        out.push_str("<w:tblHeader/>");
    }
    out.push_str("</w:trPr>");
    out
}

fn cell_properties(existing: Option<&Element>, xml: &str) -> String {
    let mut out = String::from("<w:tcPr>");
    let mut written = false;
    if let Some(existing) = existing {
        for child in &existing.children {
            if child.name == "vAlign" {
                continue;
            }
            if !written && child.name == "hideMark" {
                out.push_str("<w:vAlign w:val=\"center\"/>");
                written = true;
            }
            out.push_str(child.slice(xml));
        }
    }
    if !written {
        out.push_str("<w:vAlign w:val=\"center\"/>");
    }
    out.push_str("</w:tcPr>");
    out
}

fn borders_xml(width: Length, sides: &[(&str, bool)]) -> String {
    let size = (width.points() * 8.0).round() as i64;
    let mut out = String::from("<w:tblBorders>");
    for (side, on) in sides {
        if *on {
            out.push_str(&format!(
                "<w:{side} w:val=\"single\" w:sz=\"{size}\" w:space=\"0\" w:color=\"auto\"/>"
            ));
        } else {
            out.push_str(&format!(
                "<w:{side} w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>"
            ));
        }
    }
    out.push_str("</w:tblBorders>");
    out
}

/// A chapter's one-column, two-row container table.
fn chapter_table(
    title: &str,
    content: &str,
    text_width: i64,
    body_row: i64,
    preset: &DocumentPreset,
) -> String {
    let outer = preset.chapter.border;
    let separator = preset.chapter.separator;
    let outer_size = (outer.points() * 8.0).round() as i64;
    let separator_size = (separator.points() * 8.0).round() as i64;
    let outer_border = |side: &str, size: i64| {
        format!("<w:{side} w:val=\"single\" w:sz=\"{size}\" w:space=\"0\" w:color=\"auto\"/>")
    };
    let none = |side: &str| {
        format!("<w:{side} w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>")
    };
    format!(
        "<w:tbl>\
<w:tblPr>\
<w:tblW w:w=\"{text_width}\" w:type=\"dxa\"/>\
<w:tblBorders>{}{}{}{}{}{}</w:tblBorders>\
<w:tblLayout w:type=\"fixed\"/>\
<w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"0\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"0\" w:type=\"dxa\"/></w:tblCellMar>\
</w:tblPr>\
<w:tblGrid><w:gridCol w:w=\"{text_width}\"/></w:tblGrid>\
<w:tr><w:tc><w:tcPr><w:tcBorders>{}{}</w:tcBorders></w:tcPr>{title}</w:tc></w:tr>\
<w:tr><w:trPr><w:trHeight w:val=\"{body_row}\" w:hRule=\"atLeast\"/></w:trPr>\
<w:tc><w:tcPr><w:tcBorders>{}</w:tcBorders></w:tcPr>{content}</w:tc></w:tr>\
</w:tbl>",
        outer_border("top", outer_size),
        outer_border("left", outer_size),
        outer_border("bottom", outer_size),
        outer_border("right", outer_size),
        none("insideH"),
        none("insideV"),
        outer_border("top", outer_size),
        outer_border("bottom", separator_size),
        outer_border("top", separator_size),
    )
}

fn page_break() -> String {
    "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/>\
<w:ind w:firstLine=\"0\" w:firstLineChars=\"0\"/><w:jc w:val=\"left\"/></w:pPr>\
<w:r><w:br w:type=\"page\"/></w:r></w:p>"
        .to_owned()
}

// ------------------------------------------------------------------ page, footer, settings

/// The body content range and the existing section properties.
fn body_ranges(xml: &str) -> Result<(usize, usize, Option<Range<usize>>), LayoutError> {
    let body_start = xml
        .find("<w:body")
        .ok_or_else(|| LayoutError::Xml("文档没有 w:body".to_owned()))?;
    let content_start = body_start
        + xml[body_start..]
            .find('>')
            .ok_or_else(|| LayoutError::Xml("w:body 没有结束的 >".to_owned()))?
        + 1;
    let content_end = xml
        .rfind("</w:body>")
        .ok_or_else(|| LayoutError::Xml("文档没有结束的 w:body".to_owned()))?;
    let section = find_sect_pr(xml, content_start, content_end)
        .map(|start| {
            let root = xml::parse(&xml[start..content_end])
                .map_err(|error| LayoutError::Xml(format!("w:sectPr 无法解析：{error}")))?;
            Ok::<_, LayoutError>(start..start + root.range.end)
        })
        .transpose()?;
    Ok((content_start, content_end, section))
}

/// The last real `w:sectPr` in the body, never `w:sectPrChange`.
fn find_sect_pr(xml: &str, from: usize, to: usize) -> Option<usize> {
    let body = &xml[from..to];
    [
        "<w:sectPr>",
        "<w:sectPr ",
        "<w:sectPr\n",
        "<w:sectPr\r",
        "<w:sectPr\t",
    ]
    .into_iter()
    .filter_map(|needle| body.rfind(needle))
    .max()
    .map(|at| from + at)
}

fn build_sect_pr(
    existing: Option<&str>,
    preset: &DocumentPreset,
    footer: Option<&str>,
) -> Result<String, LayoutError> {
    let existing_xml = existing;
    let existing = existing
        .map(xml::parse)
        .transpose()
        .map_err(|error| LayoutError::Xml(format!("w:sectPr 无法解析：{error}")))?;
    let mut parts = Vec::new();
    if let Some(id) = footer {
        parts.push((
            sectpr_rank("footerReference"),
            format!("<w:footerReference w:type=\"default\" r:id=\"{id}\"/>"),
        ));
    }
    parts.push((
        sectpr_rank("pgSz"),
        format!(
            "<w:pgSz w:w=\"{}\" w:h=\"{}\"/>",
            preset.page.width.twips(),
            preset.page.height.twips()
        ),
    ));
    parts.push((
        sectpr_rank("pgMar"),
        format!(
            "<w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:header=\"851\" w:footer=\"992\" w:gutter=\"0\"/>",
            preset.page.top.twips(),
            preset.page.right.twips(),
            preset.page.bottom.twips(),
            preset.page.left.twips()
        ),
    ));
    if let Some(existing) = &existing {
        for child in &existing.children {
            if matches!(child.name.as_str(), "footerReference" | "pgSz" | "pgMar") {
                continue;
            }
            parts.push((
                sectpr_rank(&child.name),
                child.slice(existing_xml.unwrap_or("")).to_owned(),
            ));
        }
    }
    Ok(format!("<w:sectPr>{}</w:sectPr>", ordered(parts)))
}

fn sectpr_rank(name: &str) -> u8 {
    match name {
        "headerReference" | "footerReference" => 0,
        "footnotePr" => 1,
        "endnotePr" => 2,
        "type" => 3,
        "pgSz" => 4,
        "pgMar" => 5,
        "paperSrc" => 6,
        "pgBorders" => 7,
        "lnNumType" => 8,
        "pgNumType" => 9,
        "cols" => 10,
        "formProt" => 11,
        "vAlign" => 12,
        "noEndnote" => 13,
        "titlePg" => 14,
        "textDirection" => 15,
        "bidi" => 16,
        "rtlGutter" => 17,
        "docGrid" => 18,
        "printerSettings" => 19,
        "sectPrChange" => 20,
        _ => 60,
    }
}

fn add_footer(document: &mut Document) -> Result<String, LayoutError> {
    let mut index = 1;
    loop {
        let name = format!("word/footer{index}.xml");
        if document.part(&name).is_none() {
            let id = document.add_part(
                &name,
                footer_xml().into_bytes(),
                FOOTER_TYPE,
                mt_docx::kinds::FOOTER,
            )?;
            return Ok(id);
        }
        index += 1;
    }
}

fn footer_xml() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:ftr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\"/><w:jc w:val=\"center\"/></w:pPr>\
<w:fldSimple w:instr=\" PAGE \"><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p></w:ftr>"
        .to_owned()
}

/// Gives the document's default run properties the preset's body font and type size.
///
/// Runs MathType inserts without their own character properties, such as the number of a
/// manually inserted display equation, inherit `docDefaults`. The reference document's defaults
/// name theme fonts, which resolve to the theme's minor font rather than the preset's body font.
fn apply_default_typography(
    document: &mut Document,
    preset: &DocumentPreset,
) -> Result<(), LayoutError> {
    let bytes = match document.part("word/styles.xml") {
        None => return Ok(()),
        Some(result) => result?,
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| LayoutError::Xml("word/styles.xml 不是 UTF-8".to_owned()))?;
    let updated = ensure_default_typography(&text, preset)?;
    if updated != text {
        document.set_part("word/styles.xml", updated.into_bytes());
    }
    Ok(())
}

/// The style table with its default run properties pointing at the preset's body text.
fn ensure_default_typography(text: &str, preset: &DocumentPreset) -> Result<String, String> {
    let root = xml::parse(text)?;
    let properties = ordered(new_run_parts(&body_run(preset, None)));
    let properties = format!("<w:rPr>{properties}</w:rPr>");
    let Some(defaults) = root.child("docDefaults") else {
        let block =
            format!("<w:docDefaults><w:rPrDefault>{properties}</w:rPrDefault></w:docDefaults>");
        return Ok(xml::apply_edits(
            text,
            vec![child_insertion(text, &root, &block)],
        ));
    };
    let Some(default_properties) = defaults.child("rPrDefault") else {
        let block = format!("<w:rPrDefault>{properties}</w:rPrDefault>");
        return Ok(xml::apply_edits(
            text,
            vec![child_insertion(text, defaults, &block)],
        ));
    };
    let Some(existing) = default_properties.child("rPr") else {
        return Ok(xml::apply_edits(
            text,
            vec![child_insertion(text, default_properties, &properties)],
        ));
    };
    let mut parts = new_run_parts(&body_run(preset, None));
    for child in &existing.children {
        if matches!(child.name.as_str(), "rFonts" | "sz" | "szCs") {
            continue;
        }
        parts.push((rpr_rank(&child.name), child.slice(text).to_owned()));
    }
    let merged = format!("<w:rPr>{}</w:rPr>", ordered(parts));
    Ok(xml::apply_edits(
        text,
        vec![(existing.range.clone(), merged)],
    ))
}

/// An edit placing `inner` as the first child of `parent`, opening an empty element first.
fn child_insertion(text: &str, parent: &Element, inner: &str) -> (Range<usize>, String) {
    if parent.empty {
        (parent.range.clone(), xml::expand_empty(text, parent, inner))
    } else {
        (parent.open_end..parent.open_end, inner.to_owned())
    }
}

fn apply_compatibility(
    document: &mut Document,
    preset: &DocumentPreset,
) -> Result<(), LayoutError> {
    let bytes = match document.part("word/settings.xml") {
        None => {
            let xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:compat>{}</w:compat></w:settings>",
                compatibility_setting(preset.compat)
            );
            document.add_part(
                "word/settings.xml",
                xml.into_bytes(),
                SETTINGS_TYPE,
                SETTINGS_REL,
            )?;
            return Ok(());
        }
        Some(result) => result?,
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| LayoutError::Xml("word/settings.xml 不是 UTF-8".to_owned()))?;
    let updated = ensure_compatibility(&text, preset.compat);
    if updated != text {
        document.set_part("word/settings.xml", updated.into_bytes());
    }
    Ok(())
}

fn compatibility_setting(mode: u8) -> String {
    format!(
        "<w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"{mode}\"/>"
    )
}

/// Sets the compatibility mode, updating an existing setting or inserting one where the schema
/// puts `w:compat`.
fn ensure_compatibility(text: &str, mode: u8) -> String {
    let setting = compatibility_setting(mode);
    if let Some(name_at) = text.find("w:name=\"compatibilityMode\"") {
        let start = text[..name_at].rfind("<w:compatSetting").unwrap_or(name_at);
        let end = text[name_at..]
            .find('>')
            .map(|offset| name_at + offset + 1)
            .unwrap_or(text.len());
        let element = &text[start..end];
        let value = mode.to_string();
        let replaced = replace_attribute(element, "w:val", &value);
        let mut out = text.to_owned();
        out.replace_range(start..end, &replaced);
        return out;
    }
    if let Some(start) = text.find("<w:compat") {
        let tag_end = text[start..]
            .find('>')
            .map(|offset| start + offset + 1)
            .unwrap_or(text.len());
        if text[start..tag_end].ends_with("/>") {
            let mut out = text.to_owned();
            out.replace_range(start..tag_end, &format!("<w:compat>{setting}</w:compat>"));
            return out;
        }
        if let Some(close) = text[start..].find("</w:compat>") {
            let mut out = text.to_owned();
            out.insert_str(start + close, &setting);
            return out;
        }
    }
    let follow = [
        "<w:docVars",
        "<w:rsids",
        "<w:mathPr",
        "<w:themeFontLang",
        "<w:clrSchemeMapping",
        "<w:decimalSymbol",
        "<w:listSeparator",
        "<w:shapeDefaults",
        "<w:doNotEmbedSmartTags",
    ]
    .iter()
    .filter_map(|tag| text.find(tag))
    .min();
    let insert_at = follow
        .or_else(|| text.find("</w:settings>"))
        .unwrap_or(text.len());
    let mut out = text.to_owned();
    out.insert_str(insert_at, &format!("<w:compat>{setting}</w:compat>"));
    out
}

fn replace_attribute(element: &str, name: &str, value: &str) -> String {
    let Some(start) = element.find(&format!("{name}=\"")) else {
        let end = element.rfind("/>").unwrap_or(element.len());
        let mut out = element.to_owned();
        out.insert_str(end, &format!(" {name}=\"{value}\""));
        return out;
    };
    let value_start = start + name.len() + 2;
    let value_end = element[value_start..]
        .find('"')
        .map(|offset| value_start + offset)
        .unwrap_or(element.len());
    let mut out = element.to_owned();
    out.replace_range(value_start..value_end, value);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_numbers_cover_hundreds_and_thousands() {
        assert_eq!(chinese_number(3), "三");
        assert_eq!(chinese_number(10), "十");
        assert_eq!(chinese_number(11), "十一");
        assert_eq!(chinese_number(20), "二十");
        assert_eq!(chinese_number(99), "九十九");
        assert_eq!(chinese_number(100), "一百");
        assert_eq!(chinese_number(101), "一百零一");
        assert_eq!(chinese_number(110), "一百一十");
        assert_eq!(chinese_number(111), "一百一十一");
        assert_eq!(chinese_number(999), "九百九十九");
        assert_eq!(chinese_number(1000), "一千");
        assert_eq!(chinese_number(1001), "一千零一");
        assert_eq!(chinese_number(1010), "一千零一十");
        assert_eq!(chinese_number(1100), "一千一百");
        assert_eq!(chinese_number(9999), "九千九百九十九");
        assert_eq!(chinese_number(10000), "10000");
    }

    #[test]
    fn existing_numbers_are_only_stripped_in_their_own_spelling() {
        assert_eq!(
            strip_existing_number("3. 近似值", Numbering::ArabicDot),
            "近似值"
        );
        assert_eq!(
            strip_existing_number("3.14 的近似值", Numbering::ArabicDot),
            "3.14 的近似值"
        );
        assert_eq!(
            strip_existing_number("（1）方法", Numbering::ArabicParen),
            "方法"
        );
        assert_eq!(
            strip_existing_number("3.14 的近似值", Numbering::ArabicParen),
            "3.14 的近似值"
        );
        assert_eq!(
            strip_existing_number("（一）方法", Numbering::ChineseParen),
            "方法"
        );
        assert_eq!(
            strip_existing_number("三、方法", Numbering::Chinese),
            "方法"
        );
        assert_eq!(
            strip_existing_number("三、方法", Numbering::ArabicParen),
            "三、方法"
        );
        assert_eq!(
            strip_existing_number("1）方法", Numbering::ArabicParenClose),
            "方法"
        );
        assert_eq!(strip_existing_number("1. 方法", Numbering::None), "1. 方法");
    }
}
