//! Document-level preference reset: embedded equation objects rewritten to equation preferences.
//!
//! Unlike the batch conversion, this operation changes no carrier and no document markup. Each
//! object's `Equation Native` stream is read, its tree is written back with the new preferences,
//! and the stream is replaced inside the same compound file. The object's other streams, its
//! preview, size and ProgID, the document XML and every other part stay as they were. Objects
//! that hold no equation stream (an embedded workbook, say) are not formula objects and are
//! skipped. A formula object whose stream cannot be read or written is recorded in [`Failure`]
//! and the run goes on, the same shape the batch report uses.
//!
//! A run covers every formula object or the caller's selection. A selection is given as
//! document-order ordinals within the whole-document list, or as the data parts of the selected
//! objects. The latter is what a host sends: it knows which objects are selected but not how to
//! number them among the objects whose streams a reader can open.

use std::fmt::Write as _;
use std::ops::Range;

use mt_core::Loss;
use mt_docx::{Document, EquationKind};
use mt_mtef::Preferences;

use crate::{Entry, Failure, Progress};

/// The objects a preference reset covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatScope<'a> {
    /// Every embedded equation object of the document.
    All,
    /// The objects at these 1-based ordinals, counted in document order among the objects a
    /// whole-document run would cover.
    Indices(&'a [usize]),
    /// The objects whose data part is one of these names.
    Parts(&'a [String]),
}

/// What a preference reset produced.
#[derive(Debug)]
pub struct FormatOutcome {
    /// The per-item summary.
    pub report: FormatReport,
    /// The rewritten container, when at least one object was rewritten.
    pub docx: Option<Vec<u8>>,
}

/// The summary of a finished (or aborted) preference reset.
#[derive(Debug)]
pub struct FormatReport {
    /// The name of the baseline the objects were set to.
    pub preset: String,
    /// Formula objects the run covered.
    pub total: usize,
    /// Objects rewritten without error.
    pub succeeded: usize,
    /// Objects that failed, in document order.
    pub failures: Vec<Failure>,
    /// Objects rewritten, in document order.
    pub entries: Vec<Entry>,
    /// Whether the run stopped early.
    pub aborted: bool,
}

impl FormatReport {
    /// The human-readable report.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "格式化公式报告");
        let _ = writeln!(out, "基准: {}", self.preset);
        let _ = writeln!(
            out,
            "公式总数: {}，成功: {}，失败: {}，中止: {}",
            self.total,
            self.succeeded,
            self.failures.len(),
            if self.aborted { "是" } else { "否" }
        );
        crate::append_failures_text(&mut out, &self.failures);
        crate::append_entries_text(&mut out, &self.entries);
        out
    }

    /// The machine-readable report (`--json`), with the failure and entry arrays the batch
    /// report uses.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        let _ = write!(
            out,
            "{{\"preset\":\"{}\",\"total\":{},\"succeeded\":{},\"aborted\":{}",
            crate::json_escape(&self.preset),
            self.total,
            self.succeeded,
            self.aborted
        );
        crate::append_failures_json(&mut out, &self.failures);
        crate::append_entries_json(&mut out, &self.entries);
        out.push('}');
        out
    }
}

/// One embedded formula object the run will rewrite.
struct Target {
    /// The 1-based position in document order, the 序号 every failure is reported under.
    index: usize,
    /// Where the object is, for humans.
    location: String,
    /// The relationship target of the object's data part.
    part: Option<String>,
    /// The `w:object` element's bytes in `word/document.xml`.
    range: Option<Range<usize>>,
}

/// Locates every embedded equation object. Objects that hold no equation stream are skipped
/// before they are counted, so a report never lists an embedded workbook as a failed formula.
fn targets(document: &Document) -> Vec<Target> {
    let mut targets = Vec::new();
    for equation in document.equations() {
        let EquationKind::Ole { prog_id, part } = &equation.kind else {
            continue;
        };
        if !holds_an_equation(document, part) {
            continue;
        }
        let label = prog_id.as_deref().unwrap_or("嵌入式对象");
        targets.push(Target {
            index: targets.len() + 1,
            location: format!(
                "block {}, item {} ({})",
                equation.block, equation.item, label
            ),
            part: part.clone(),
            range: object_range(document, equation.block, equation.item),
        });
    }
    targets
}

/// The `w:object` bytes of the object at `block` and `item`, when the index still points at one.
fn object_range(document: &Document, block: usize, item: usize) -> Option<Range<usize>> {
    let Some(mt_docx::Block::Paragraph(paragraph)) = document.blocks().get(block) else {
        return None;
    };
    match paragraph.items.get(item) {
        Some(mt_docx::Item::Object { range, .. }) => Some(range.clone()),
        _ => None,
    }
}

/// One object a whole-document preference reset would cover.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FormatTarget {
    /// The 1-based position in document order, the 序号 every failure is reported under.
    pub index: usize,
    /// The relationship target of the object's data part, when it has one.
    pub part: Option<String>,
}

/// The objects a whole-document preference reset would cover, in document order.
///
/// The filter is the one [`format_equations_with_scope`] uses: an OLE object whose part holds an
/// equation stream, or whose part is missing, unreadable or broken. Objects without an equation
/// stream (an embedded workbook, say) are not listed.
pub fn format_targets(bytes: &[u8]) -> Result<Vec<FormatTarget>, String> {
    let document =
        Document::open(bytes).map_err(|error| format!("cannot open the document: {error}"))?;
    Ok(targets(&document)
        .into_iter()
        .map(|target| FormatTarget {
            index: target.index,
            part: target.part,
        })
        .collect())
}

/// The ordinals of the format targets whose `w:object` element lies wholly inside `range`.
///
/// `range` is a byte range of `word/document.xml`, as a bookmark's content range is. An object
/// that only overlaps the range's edge is not selected: a host's selection contains whole
/// objects, so a partial overlap means the range and this document disagree, and rewriting a
/// neighbouring object would be worse than leaving it out.
pub fn format_target_indices_in_range(
    bytes: &[u8],
    range: Range<usize>,
) -> Result<Vec<usize>, String> {
    let document =
        Document::open(bytes).map_err(|error| format!("cannot open the document: {error}"))?;
    Ok(targets(&document)
        .into_iter()
        .filter(|target| {
            target
                .range
                .as_ref()
                .is_some_and(|object| range.start <= object.start && object.end <= range.end)
        })
        .map(|target| target.index)
        .collect())
}

/// Whether an object's data part holds an equation stream. A part that is a compound file
/// without the stream, or not a compound file at all, is not a formula object. A missing,
/// unreadable or corrupt compound file counts, so it is reported as a failure rather than
/// dropped silently.
fn holds_an_equation(document: &Document, part: &Option<String>) -> bool {
    let Some(name) = part.as_deref() else {
        return true;
    };
    match document.part(name) {
        Some(Ok(contents)) => match mt_mtef::read_from_ole(&contents) {
            Ok(Some(_)) => true,
            Ok(None) | Err(mt_mtef::MtefError::NoEquationStream) => false,
            Err(_) => true,
        },
        _ => true,
    }
}

/// Narrows the whole-document targets to the caller's selection, keeping document order.
///
/// An empty selection covers nothing. An ordinal or part that names no target is an error: the
/// caller's idea of the document does not match this one, and rewriting a neighbouring object
/// would be worse than stopping.
fn select_targets<'a>(
    all: &'a [Target],
    scope: FormatScope<'_>,
) -> Result<Vec<&'a Target>, String> {
    let chosen = match scope {
        FormatScope::All => return Ok(all.iter().collect()),
        FormatScope::Indices(indices) => {
            let mut chosen = vec![false; all.len()];
            for &index in indices {
                let position = index
                    .checked_sub(1)
                    .filter(|position| *position < all.len())
                    .ok_or_else(|| {
                        format!(
                            "formula object {index} is not among the {} format target(s)",
                            all.len()
                        )
                    })?;
                chosen[position] = true;
            }
            chosen
        }
        FormatScope::Parts(parts) => {
            let mut chosen = vec![false; all.len()];
            for part in parts {
                let position = all
                    .iter()
                    .position(|target| target.part.as_deref() == Some(part.as_str()))
                    .ok_or_else(|| format!("{part} is not a format target in this document"))?;
                chosen[position] = true;
            }
            chosen
        }
    };
    Ok(all
        .iter()
        .enumerate()
        .filter(|(position, _)| chosen[*position])
        .map(|(_, target)| target)
        .collect())
}

/// Executes the reset over every embedded equation object.
///
/// This is the whole-document form of [`format_equations_with_scope`], kept with the original
/// public signature for callers that do not select objects.
pub fn format_equations(
    bytes: &[u8],
    preferences: &Preferences,
    preset_name: &str,
    progress: &mut dyn FnMut(&Progress) -> bool,
) -> Result<FormatOutcome, String> {
    format_equations_with_scope(bytes, preferences, preset_name, FormatScope::All, progress)
}

/// Executes the reset item by item.
///
/// The `progress` callback is invoked before each object; returning `false` aborts the run,
/// keeping everything already rewritten. Its `index` counts the objects this run covers, so a
/// selection reports `1/2`, `2/2` even when the selected objects are the third and fifth of the
/// document. The report's entries and failures keep the document-order ordinal.
pub fn format_equations_with_scope(
    bytes: &[u8],
    preferences: &Preferences,
    preset_name: &str,
    scope: FormatScope<'_>,
    progress: &mut dyn FnMut(&Progress) -> bool,
) -> Result<FormatOutcome, String> {
    let mut document =
        Document::open(bytes).map_err(|error| format!("cannot open the document: {error}"))?;
    let all = targets(&document);
    let targets = select_targets(&all, scope)?;
    let total = targets.len();
    let mut report = FormatReport {
        preset: preset_name.to_owned(),
        total,
        succeeded: 0,
        failures: Vec::new(),
        entries: Vec::new(),
        aborted: false,
    };
    if total == 0 {
        return Ok(FormatOutcome { report, docx: None });
    }
    for (position, target) in targets.iter().enumerate() {
        let go_on = progress(&Progress {
            index: position + 1,
            total,
            location: target.location.clone(),
        });
        if !go_on {
            report.aborted = true;
            break;
        }
        match rewrite(&mut document, target, preferences, preset_name) {
            Ok((output, losses)) => {
                report.succeeded += 1;
                report.entries.push(Entry {
                    index: target.index,
                    location: target.location.clone(),
                    output,
                    losses,
                });
            }
            Err(error) => report.failures.push(Failure {
                index: target.index,
                location: target.location.clone(),
                error,
            }),
        }
    }
    let docx = if report.succeeded > 0 {
        Some(
            document
                .into_bytes()
                .map_err(|error| format!("cannot write the rewritten document: {error}"))?,
        )
    } else {
        None
    };
    Ok(FormatOutcome { report, docx })
}

/// Rewrites one object's equation stream with `preferences`; `Ok` carries the note the report
/// lists for it and what the writer could not carry.
fn rewrite(
    document: &mut Document,
    target: &Target,
    preferences: &Preferences,
    preset_name: &str,
) -> Result<(String, Vec<Loss>), String> {
    let part = target
        .part
        .as_deref()
        .ok_or_else(|| "对象没有可读的数据部件".to_owned())?;
    let contents = document
        .part(part)
        .ok_or_else(|| format!("找不到对象部件 {part}"))?
        .map_err(|error| format!("读取对象部件 {part} 失败: {error}"))?;
    let stream = mt_mtef::read_from_ole(&contents)
        .map_err(|error| format!("读取公式流失败: {error}"))?
        .ok_or_else(|| "对象部件不是复合文件".to_owned())?;
    let parsed = mt_mtef::read(&stream).map_err(|error| format!("解析公式流失败: {error}"))?;
    let rewritten = mt_mtef::write_with_preferences(&parsed.math, preferences);
    let compound = mt_mtef::write_into_ole(&contents, &rewritten.value)
        .map_err(|error| format!("写回公式流失败: {error}"))?;
    document.set_part(part, compound);
    let mut note = format!("首选项重设为“{preset_name}”");
    if !parsed.report.losses.is_empty() {
        note.push_str(&format!(
            "，未写回 {} 条读取器跳过的记录，涉及字段 {}",
            parsed.report.lost(),
            Loss::fields(&parsed.report.losses).join("、")
        ));
    }
    Ok((note, rewritten.report.losses))
}
