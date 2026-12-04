//! Document-level preference reset: every embedded equation object rewritten to a style preset.
//!
//! Unlike the batch conversion, this operation changes no carrier and no document markup. Each
//! object's `Equation Native` stream is read, its tree is written back with the preset's
//! preferences, and the stream is replaced inside the same compound file. The object's other
//! streams, its preview, size and ProgID, the document XML and every other part stay as they
//! were. Objects that hold no equation stream (an embedded workbook, say) are not formula
//! objects and are skipped. A formula object whose stream cannot be read or written is recorded
//! in [`Failure`] and the run goes on, the same shape the batch report uses.

use std::fmt::Write as _;

use mt_core::Loss;
use mt_docx::{Document, EquationKind};
use mt_mtef::Preferences;

use crate::{Entry, Failure, Progress};

/// What a preference reset produced.
pub struct FormatOutcome {
    /// The per-item summary.
    pub report: FormatReport,
    /// The rewritten container, when at least one object was rewritten.
    pub docx: Option<Vec<u8>>,
}

/// The summary of a finished (or aborted) preference reset.
pub struct FormatReport {
    /// The name of the preset the objects were set to.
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
        let _ = writeln!(out, "重设公式首选项报告");
        let _ = writeln!(out, "预设: {}", self.preset);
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
        });
    }
    targets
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

/// Executes the reset item by item.
///
/// The `progress` callback is invoked before each object; returning `false` aborts the run,
/// keeping everything already rewritten.
pub fn format_equations(
    bytes: &[u8],
    preferences: &Preferences,
    preset_name: &str,
    progress: &mut dyn FnMut(&Progress) -> bool,
) -> Result<FormatOutcome, String> {
    let mut document =
        Document::open(bytes).map_err(|error| format!("cannot open the document: {error}"))?;
    let targets = targets(&document);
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
    for target in &targets {
        let go_on = progress(&Progress {
            index: target.index,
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
