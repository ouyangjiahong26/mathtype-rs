//! Document-level batch conversion: every formula of a Word document to another form at once.
//!
//! The pipeline serves #13 (文档级批量转换) and has two halves:
//!
//! * [`plan`] reads a [`mt_docx::Document`], locates every formula with [`Document::equations`],
//!   and produces the per-item plan (position, carrier kind, target action) plus the preview
//!   statistics a `--dry-run` prints: how many formulas there are, split by carrier, and how many
//!   would be acted on.
//! * [`run`] executes the plan item by item. Replacement mode rewrites the document **in reverse
//!   document order**, so the coordinates of the items still pending are never invalidated by an
//!   edit (the same trick the `mt-docx` edit tests use); a failure is recorded (序号, 位置, 原因)
//!   and the run continues; the progress callback returning `false` aborts, keeping everything
//!   already done.
//!
//! # Modes
//!
//! * [`Mode::Report`] — the document is not modified at all; the report lists every formula with
//!   its converted text (LaTeX/MathML/OMML) inline, the 清单 of a dry inspection.
//! * [`Mode::Export`] — the document is not modified; one product file per formula
//!   (`eq001.tex` / `.mml` / `.omml` / `.png`) is written into the export directory.
//! * [`Mode::Replace`] — the document is rewritten: every formula item becomes the target form
//!   (LaTeX/MathML text run, Office Math, an embedded picture, or an embedded equation object).
//!
//! # Scope
//!
//! CLI and bridge callers convert whole documents. A host that knows a selection (the Word
//! add-in) can pass [`Options::scope`] — a byte range of `word/document.xml` — and only formulas
//! whose markup lies inside it are converted.

use std::fmt::Write as _;
use std::path::Path;

use mt_core::{Loss, Math};
use mt_docx::{Document, Equation, EquationKind, Replacement, RunStyle};
use mt_layout::layout;
use mt_render::RenderOptions;
use mt_render::metrics::FaceMetrics;

mod compat;
mod compat_glyphs;
mod format;

pub use format::{
    FormatOutcome, FormatReport, FormatScope, FormatTarget, format_equations,
    format_equations_with_scope, format_target_indices_in_range, format_targets,
};

/// The form every formula is converted into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetFormat {
    /// LaTeX source text.
    Latex,
    /// MathML markup.
    MathMl,
    /// Office Math (the native Word equation), as markup or as a replacement item.
    OMath,
    /// A rendered PNG picture.
    Png,
    /// An embedded equation object (an OLE compound file holding the `Equation Native` stream).
    Ole,
}

impl TargetFormat {
    /// The name the CLI and the bridge accept.
    pub const NAMES: [&'static str; 5] = ["latex", "mathml", "omath", "png", "ole"];

    /// Parses a `--to` / `?to=` value.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "latex" => Some(Self::Latex),
            "mathml" => Some(Self::MathMl),
            "omath" => Some(Self::OMath),
            "png" => Some(Self::Png),
            "ole" => Some(Self::Ole),
            _ => None,
        }
    }

    /// The name, for reports.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Latex => "latex",
            Self::MathMl => "mathml",
            Self::OMath => "omath",
            Self::Png => "png",
            Self::Ole => "ole",
        }
    }

    /// The human label, for reports.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Latex => "LaTeX 文本",
            Self::MathMl => "MathML 文本",
            Self::OMath => "Office 原生公式",
            Self::Png => "PNG 图片",
            Self::Ole => "MathType 嵌入对象",
        }
    }

    /// The extension of an exported product file.
    const fn extension(self) -> &'static str {
        match self {
            Self::Latex => "tex",
            Self::MathMl => "mml",
            Self::OMath => "omml",
            Self::Png => "png",
            Self::Ole => "bin",
        }
    }
}

/// What happens to the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Convert nothing in the document; list every formula with its converted text.
    Report,
    /// Convert nothing in the document; write one product file per formula.
    Export,
    /// Rewrite the document, replacing every formula with its target form.
    Replace,
}

impl Mode {
    /// Parses a `--mode` / `?mode=` value.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "report" => Some(Self::Report),
            "export" => Some(Self::Export),
            "replace" => Some(Self::Replace),
            _ => None,
        }
    }

    /// The name, for reports.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Report => "report",
            Self::Export => "export",
            Self::Replace => "replace",
        }
    }

    /// The human label, for reports.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Report => "清单（不修改文档）",
            Self::Export => "导出（不修改文档）",
            Self::Replace => "替换（重写文档）",
        }
    }
}

/// Smallest and largest accepted image resolution, in dots per inch.
pub const MIN_DPI: f64 = 36.0;
/// Default image resolution, in dots per inch.
pub const DEFAULT_DPI: f64 = 300.0;
/// Smallest and largest layout size, in points.
pub const MIN_SIZE: f64 = 4.0;
/// Default layout size for pictures, in points (matches Word's inline 12 pt equation).
pub const DEFAULT_SIZE: f64 = 12.0;

/// What a run converts and where its products go.
#[derive(Clone, Debug)]
pub struct Options {
    /// The form every formula becomes.
    pub format: TargetFormat,
    /// Whether the document is rewritten, products are exported, or only listed.
    pub mode: Mode,
    /// Image resolution in dots per inch; the layout scale is `dpi / 72`.
    pub dpi: f64,
    /// Layout size in points, the size a replaced picture claims in the document and the full
    /// size an embedded object declares in its stream.
    pub size: f64,
    /// Where `Mode::Export` writes its product files (and callers may drop reports).
    pub export_dir: std::path::PathBuf,
    /// A byte range of `word/document.xml`: only formulas whose markup lies inside it are
    /// converted. `None` converts the whole document.
    pub scope: Option<(usize, usize)>,
}

impl Options {
    /// Checks the numeric bounds the callers cannot be trusted with.
    pub fn validate(&self) -> Result<(), String> {
        if !(MIN_DPI..=1200.0).contains(&self.dpi) || !self.dpi.is_finite() {
            return Err(format!("dpi must lie between {MIN_DPI} and 1200"));
        }
        if !(MIN_SIZE..=200.0).contains(&self.size) || !self.size.is_finite() {
            return Err(format!("size must lie between {MIN_SIZE} and 200 points"));
        }
        if self.format == TargetFormat::Ole && self.mode == Mode::Export {
            return Err(
                "ole is a document object, not a product file. Use report or replace mode."
                    .to_owned(),
            );
        }
        Ok(())
    }
}

/// One formula the plan will act on.
#[derive(Clone, Debug)]
pub struct PlanItem {
    /// The 1-based position in document order, the 序号 every failure is reported under.
    pub index: usize,
    /// The block the formula sits in.
    pub block: usize,
    /// The item inside that block.
    pub item: usize,
    /// The carrier: `omath` or `ole`.
    pub kind: &'static str,
    /// Where the formula is, for humans: `block 3, item 0 (Office Math)`.
    pub location: String,
    /// The display form, when the carrier is Office Math.
    pub display: bool,
    /// Whether the carrier's bytes could be read into a tree; unreadable items will fail.
    pub readable: bool,
}

/// The preview statistics of a plan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlanStats {
    /// Formulas in scope, whatever carries them.
    pub total: usize,
    /// Of them, the Office Math ones.
    pub omath: usize,
    /// Of them, the embedded OLE objects.
    pub ole: usize,
    /// Of them, the ones whose tree could not be read; they are expected to fail.
    pub unreadable: usize,
    /// How many items the mode would act on: everything in scope, for every mode counts.
    pub planned: usize,
}

/// The enumerated formulas and their statistics.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The items, in document order.
    pub items: Vec<PlanItem>,
    /// The counts a preview prints.
    pub stats: PlanStats,
}

impl Plan {
    /// The human preview a `--dry-run` prints.
    pub fn preview_text(&self) -> String {
        let stats = &self.stats;
        let mut out = String::new();
        let _ = writeln!(
            out,
            "找到公式 {} 个：Office Math {} 个，嵌入式对象 {} 个",
            stats.total, stats.omath, stats.ole
        );
        if stats.unreadable > 0 {
            let _ = writeln!(
                out,
                "其中 {} 个无法解析为公式树（转换时将计为失败）",
                stats.unreadable
            );
        }
        let _ = write!(out, "预计处理 {} 个", stats.planned);
        out
    }
}

/// Locates every formula in scope, with the plan facts of each.
fn enumerate(doc: &Document, options: &Options) -> (Vec<(Equation, PlanItem)>, PlanStats) {
    let mut pairs = Vec::new();
    for equation in doc.equations() {
        let Some(entry) = doc.blocks().get(equation.block) else {
            continue;
        };
        let mt_docx::Block::Paragraph(paragraph) = entry else {
            continue;
        };
        let range = paragraph
            .items
            .get(equation.item)
            .map(|item| item.edit_range())
            .unwrap_or_default();
        if let Some((start, end)) = options.scope {
            if range.start < start || range.end > end {
                continue;
            }
        }
        let (kind, label, display) = match &equation.kind {
            EquationKind::Omath { display } => ("omath", "Office Math", *display),
            EquationKind::Ole { prog_id, .. } => {
                ("ole", prog_id.as_deref().unwrap_or("嵌入式对象"), false)
            }
        };
        let readable = equation.math.is_some();
        let location = format!(
            "block {}, item {} ({})",
            equation.block, equation.item, label
        );
        let index = pairs.len() + 1;
        let (block, item) = (equation.block, equation.item);
        let plan_item = PlanItem {
            index,
            block,
            item,
            kind,
            location,
            display,
            readable,
        };
        pairs.push((equation, plan_item));
    }
    let stats = PlanStats {
        total: pairs.len(),
        omath: pairs
            .iter()
            .filter(|(equation, _)| matches!(equation.kind, EquationKind::Omath { .. }))
            .count(),
        ole: pairs
            .iter()
            .filter(|(equation, _)| matches!(equation.kind, EquationKind::Ole { .. }))
            .count(),
        unreadable: pairs.iter().filter(|(_, item)| !item.readable).count(),
        planned: pairs.len(),
    };
    (pairs, stats)
}

/// Produces the plan and its preview statistics; nothing is executed.
pub fn plan(doc: &Document, options: &Options) -> Plan {
    let (pairs, stats) = enumerate(doc, options);
    Plan {
        items: pairs.into_iter().map(|(_, item)| item).collect(),
        stats,
    }
}

/// Where a run is, announced before each item.
#[derive(Clone, Debug)]
pub struct Progress {
    /// The 1-based position of the item about to be processed.
    pub index: usize,
    /// How many items the run covers.
    pub total: usize,
    /// Where the item is, for humans.
    pub location: String,
}

/// One item that failed: its 序号, its position, and why.
#[derive(Clone, Debug)]
pub struct Failure {
    /// The 1-based position in document order.
    pub index: usize,
    /// Where the formula was.
    pub location: String,
    /// The human-readable reason.
    pub error: String,
}

/// One item that was converted: its 序号, its position, and what came out.
#[derive(Clone, Debug)]
pub struct Entry {
    /// The 1-based position in document order.
    pub index: usize,
    /// Where the formula was.
    pub location: String,
    /// The converted text (report mode) or the product file name (export mode); for replacements,
    /// a short note of what replaced the formula.
    pub output: String,
    /// What the target format could not carry, in the order the writer met it.
    pub losses: Vec<Loss>,
}

/// The summary of a finished (or aborted) run.
#[derive(Clone, Debug)]
pub struct Report {
    /// The form that was requested.
    pub format: TargetFormat,
    /// The mode that ran.
    pub mode: Mode,
    /// Items the run covered.
    pub total: usize,
    /// Items converted without error.
    pub succeeded: usize,
    /// Items that failed, in document order.
    pub failures: Vec<Failure>,
    /// Items converted, in document order.
    pub entries: Vec<Entry>,
    /// Whether the run stopped early; everything done before then is kept.
    pub aborted: bool,
}

impl Report {
    /// The human-readable report file.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "批量转换报告");
        let _ = writeln!(
            out,
            "目标格式: {}；模式: {}",
            self.format.label(),
            self.mode.label()
        );
        let _ = writeln!(
            out,
            "公式总数: {}；成功: {}；失败: {}；中止: {}",
            self.total,
            self.succeeded,
            self.failures.len(),
            if self.aborted { "是" } else { "否" }
        );
        append_failures_text(&mut out, &self.failures);
        append_entries_text(&mut out, &self.entries);
        out
    }

    /// The machine-readable report (`--json`).
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        let _ = write!(
            out,
            "{{\"format\":\"{}\",\"mode\":\"{}\",\"total\":{},\"succeeded\":{},\"aborted\":{}",
            self.format.name(),
            self.mode.name(),
            self.total,
            self.succeeded,
            self.aborted
        );
        append_failures_json(&mut out, &self.failures);
        append_entries_json(&mut out, &self.entries);
        out.push('}');
        out
    }
}

/// Appends the failure section of a text report, when there are failures.
pub(crate) fn append_failures_text(out: &mut String, failures: &[Failure]) {
    if failures.is_empty() {
        return;
    }
    let _ = writeln!(out, "失败项:");
    for failure in failures {
        let _ = writeln!(
            out,
            "  #{} {}: {}",
            failure.index, failure.location, failure.error
        );
    }
}

/// Appends the entry section of a text report, when there are entries.
pub(crate) fn append_entries_text(out: &mut String, entries: &[Entry]) {
    if entries.is_empty() {
        return;
    }
    let _ = writeln!(out, "逐项结果:");
    for entry in entries {
        let _ = writeln!(
            out,
            "  #{} {}: {}",
            entry.index, entry.location, entry.output
        );
        if !entry.losses.is_empty() {
            let _ = writeln!(
                out,
                "    警告: 目标格式未携带 {} 条信息，涉及字段 {}",
                entry.losses.len(),
                Loss::fields(&entry.losses).join("、")
            );
        }
    }
}

/// Appends the `failures` array of a JSON report.
pub(crate) fn append_failures_json(out: &mut String, failures: &[Failure]) {
    out.push_str(",\"failures\":[");
    for (position, failure) in failures.iter().enumerate() {
        if position > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"index\":{},\"location\":\"{}\",\"error\":\"{}\"}}",
            failure.index,
            json_escape(&failure.location),
            json_escape(&failure.error)
        );
    }
    out.push(']');
}

/// Appends the `entries` array of a JSON report.
pub(crate) fn append_entries_json(out: &mut String, entries: &[Entry]) {
    out.push_str(",\"entries\":[");
    for (position, entry) in entries.iter().enumerate() {
        if position > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"index\":{},\"location\":\"{}\",\"output\":\"{}\",\"losses\":[",
            entry.index,
            json_escape(&entry.location),
            json_escape(&entry.output)
        );
        for (loss_index, loss) in entry.losses.iter().enumerate() {
            if loss_index > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"path\":\"{}\",\"field\":\"{}\",\"detail\":\"{}\"}}",
                json_escape(&loss.path),
                json_escape(loss.field),
                json_escape(&loss.detail)
            );
        }
        out.push_str("]}");
    }
    out.push(']');
}

/// What a run produced.
pub struct Outcome {
    /// The per-item summary.
    pub report: Report,
    /// The rewritten container, in replace mode only.
    pub docx: Option<Vec<u8>>,
}

/// Largest PNG a batch will allocate, matching the single-conversion CLI's guard.
const MAX_RENDER_PIXELS: u64 = 1 << 27;

/// The ProgID of a newly created equation object: MathType's own, so MathType opens it too
/// (ADR 0003). An object that already exists keeps its own ProgID.
const MATHTYPE_PROG_ID: &str = "Equation.DSMT4";

/// The WordprocessingML namespace, declared on property elements spliced into a paragraph.
const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// What a paragraph's properties already say about justification, or where justification goes
/// when they say nothing.
enum Justification {
    /// The properties already carry a `jc` element.
    Present,
    /// Justification belongs at this offset: after the properties the schema orders before it,
    /// and before the first one it orders after it.
    Insert(usize),
}

/// Property elements the schema orders after justification.
const AFTER_JUSTIFICATION: [&str; 9] = [
    "textDirection",
    "textAlignment",
    "textboxTightWrap",
    "outlineLvl",
    "divId",
    "cnfStyle",
    "rPr",
    "sectPr",
    "pPrChange",
];

/// Reads a paragraph's property children from just past the `w:pPr` start tag and reports
/// whether justification is already set, or the offset where it belongs.
fn justification_slot(xml: &str, properties_start: usize) -> Option<Justification> {
    let mut index = properties_start;
    let mut depth = 0usize;
    while let Some(relative) = xml[index..].find('<') {
        let start = index + relative;
        let rest = &xml[start..];
        if rest.starts_with("<!--") {
            index = start + rest.find("-->")? + 3;
            continue;
        }
        let close = start + rest.find('>')?;
        let tag = xml[start + 1..close].trim();
        index = close + 1;
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        if tag.starts_with('/') {
            // The closing tag of `w:pPr` itself: justification goes at the end.
            if depth == 0 {
                return Some(Justification::Insert(start));
            }
            depth -= 1;
            continue;
        }
        let self_closing = tag.ends_with('/');
        let name = tag
            .trim_end_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or("");
        let local = name.rsplit(':').next().unwrap_or(name);
        if depth == 0 {
            if local == "jc" {
                return Some(Justification::Present);
            }
            if AFTER_JUSTIFICATION.contains(&local) {
                return Some(Justification::Insert(start));
            }
        }
        if !self_closing {
            depth += 1;
        }
    }
    None
}

/// Centres the paragraphs that held a display equation, after their contents were replaced.
///
/// The display form carries its centring inside the element the replacement cuts, so the
/// paragraph has to carry it instead. A paragraph without properties gets a fresh `w:pPr`, a
/// paragraph with properties gets `w:jc` at its schema position. Doing this after the run leaves
/// every item coordinate and any caller-supplied `scope` untouched.
fn centre_display_paragraphs(doc: &mut Document, blocks: &[usize]) -> Result<(), String> {
    let mut blocks = blocks.to_vec();
    blocks.sort_unstable();
    blocks.dedup();
    for block in blocks.into_iter().rev() {
        let (open_tag_end, properties_start, empty) = {
            let Some(mt_docx::Block::Paragraph(paragraph)) = doc.blocks().get(block) else {
                return Err(format!("block {block} is not a paragraph"));
            };
            (
                paragraph.open_tag_end,
                paragraph.properties_open_end,
                paragraph.text().trim().is_empty(),
            )
        };
        // Centring a paragraph that also holds visible text would move that text.
        if !empty {
            continue;
        }
        let xml = format!("<w:jc xmlns:w=\"{W_NS}\" w:val=\"center\"/>");
        match properties_start {
            Some(properties_start) => {
                let Some(slot) = justification_slot(doc.document_xml(), properties_start) else {
                    return Err(format!("cannot place the alignment of block {block}"));
                };
                let Justification::Insert(offset) = slot else {
                    continue;
                };
                doc.splice_range(offset..offset, &xml)
                    .map_err(|error| format!("cannot centre block {block}: {error}"))?;
            }
            None => {
                let properties = format!("<w:pPr xmlns:w=\"{W_NS}\">{xml}</w:pPr>");
                doc.splice_range(open_tag_end..open_tag_end, &properties)
                    .map_err(|error| format!("cannot centre block {block}: {error}"))?;
            }
        }
    }
    Ok(())
}

/// Executes the plan item by item.
///
/// The `progress` callback is invoked before each item; returning `false` aborts the run, keeping
/// every item already processed (and, in replace mode, the edits already made — the returned
/// container still contains them).
pub fn run(
    bytes: &[u8],
    options: &Options,
    progress: &mut dyn FnMut(&Progress) -> bool,
) -> Result<Outcome, String> {
    options.validate()?;
    let mut doc =
        Document::open(bytes).map_err(|error| format!("cannot open the document: {error}"))?;
    let (mut pairs, stats) = enumerate(&doc, options);
    let centre = options.mode == Mode::Replace && options.format == TargetFormat::Ole;
    let mut display_blocks: Vec<usize> = Vec::new();
    let mut report = Report {
        format: options.format,
        mode: options.mode,
        total: stats.total,
        succeeded: 0,
        failures: Vec::new(),
        entries: Vec::new(),
        aborted: false,
    };
    if report.total == 0 {
        return Ok(Outcome { report, docx: None });
    }
    if options.mode == Mode::Replace {
        // Reverse document order: an edit never shifts the coordinates of the items still pending.
        pairs.reverse();
    }
    for (equation, item) in pairs {
        let go_on = progress(&Progress {
            index: item.index,
            total: report.total,
            location: item.location.clone(),
        });
        if !go_on {
            report.aborted = true;
            break;
        }
        match convert_item(&mut doc, &equation, &item, options) {
            Ok(conversion) => {
                report.succeeded += 1;
                if centre && item.display {
                    display_blocks.push(item.block);
                }
                report.entries.push(Entry {
                    index: item.index,
                    location: item.location.clone(),
                    output: conversion.note,
                    losses: conversion.losses,
                });
            }
            Err(error) => {
                report.failures.push(Failure {
                    index: item.index,
                    location: item.location.clone(),
                    error,
                });
            }
        }
    }
    // Reports read in document order whatever order the work ran in.
    report.entries.sort_by_key(|entry| entry.index);
    report.failures.sort_by_key(|failure| failure.index);
    if centre {
        centre_display_paragraphs(&mut doc, &display_blocks)?;
    }
    let docx = if options.mode == Mode::Replace {
        Some(
            doc.into_bytes()
                .map_err(|error| format!("cannot write the converted document: {error}"))?,
        )
    } else {
        None
    };
    Ok(Outcome { report, docx })
}

/// One converted formula: the note the report lists for it and what the target format dropped.
struct Conversion {
    note: String,
    losses: Vec<Loss>,
}

impl Conversion {
    /// A conversion whose writer reported no losses.
    fn plain(note: impl Into<String>) -> Self {
        Self {
            note: note.into(),
            losses: Vec::new(),
        }
    }
}

/// Converts one located formula.
fn convert_item(
    doc: &mut Document,
    equation: &Equation,
    item: &PlanItem,
    options: &Options,
) -> Result<Conversion, String> {
    let math = equation
        .math
        .clone()
        .ok_or_else(|| "无法读取公式树（Office Math 解析失败或对象流损坏）".to_string())?;
    match options.format {
        TargetFormat::Latex => {
            let written = mt_tex::to_latex(&math);
            let note = match options.mode {
                Mode::Report => written.value,
                Mode::Export => export_text(doc, item, &written.value, options)?,
                Mode::Replace => replace_text(doc, equation, item, &written.value)?,
            };
            Ok(Conversion {
                note,
                losses: written.report.losses,
            })
        }
        TargetFormat::MathMl => {
            let written = mt_mathml::write(&math);
            let note = match options.mode {
                Mode::Report => written.value,
                Mode::Export => export_text(doc, item, &written.value, options)?,
                Mode::Replace => replace_text(doc, equation, item, &written.value)?,
            };
            Ok(Conversion {
                note,
                losses: written.report.losses,
            })
        }
        TargetFormat::OMath => match options.mode {
            Mode::Report => {
                let written = mt_omml::write(&math);
                Ok(Conversion {
                    note: written.value,
                    losses: written.report.losses,
                })
            }
            Mode::Export => {
                let written = mt_omml::write(&math);
                Ok(Conversion {
                    note: export_text(doc, item, &written.value, options)?,
                    losses: written.report.losses,
                })
            }
            Mode::Replace => {
                doc.replace(
                    equation.block,
                    equation.item,
                    Replacement::OMath {
                        math,
                        display: item.display,
                    },
                )
                .map_err(|error| format!("替换失败: {error}"))?;
                // The document's own writer recorded what the OMML could not carry.
                Ok(Conversion {
                    note: "已替换为 Office 原生公式".to_string(),
                    losses: doc.take_losses(),
                })
            }
        },
        TargetFormat::Png => {
            let preferences = mt_mtef::default_preferences_at(options.size);
            match options.mode {
                Mode::Report => {
                    let preview = render_png(&math, options, &preferences, false)?;
                    Ok(Conversion::plain(format!(
                        "{}×{} px（清单模式不写出文件；用 --mode export 导出图片）",
                        preview.width, preview.height
                    )))
                }
                Mode::Export => {
                    let preview = render_png(&math, options, &preferences, false)?;
                    let name = product_name(item, options.format.extension());
                    let path = options.export_dir.join(&name);
                    std::fs::write(&path, &preview.bytes)
                        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
                    Ok(Conversion::plain(name))
                }
                Mode::Replace => {
                    let inline = block_is_inline(doc, equation.block);
                    let preview = render_png(&math, options, &preferences, inline)?;
                    let (width, height) = (preview.width, preview.height);
                    let data = image_data(placed_preview(inline, preview), item, options);
                    doc.replace(equation.block, equation.item, Replacement::Image(data))
                        .map_err(|error| format!("替换失败: {error}"))?;
                    Ok(Conversion::plain(format!(
                        "已替换为图片 {width}×{height} px"
                    )))
                }
            }
        }
        TargetFormat::Ole => match options.mode {
            Mode::Report => Ok(Conversion::plain(match &equation.kind {
                EquationKind::Ole { prog_id, .. } => format!(
                    "改写原嵌入对象（ProgID {}，保留预览）",
                    prog_id.as_deref().unwrap_or("未知")
                ),
                EquationKind::Omath { .. } => format!(
                    "{MATHTYPE_PROG_ID} 嵌入对象（清单模式不写出对象，用 --mode replace 写入文档）"
                ),
            })),
            Mode::Export => Err("ole 目标不支持 export 模式".to_owned()),
            Mode::Replace => {
                let preferences = mt_mtef::default_preferences_at(options.size);
                // A new object needs a picture for hosts to show before activation. An existing
                // object keeps its own preview and size when its part is rewritten, so no picture
                // is rendered for it.
                let (preview, note) = match &equation.kind {
                    EquationKind::Omath { .. } => {
                        // The frame MathType gives the object when it typesets the equation itself,
                        // so an update that saves the equation unchanged keeps the object in place.
                        // MathType lowers every object it updates by the frame's depth, display
                        // equations included, so the run is lowered the same way whatever the
                        // paragraph holds.
                        let frame = compat::object_box(&math, options.size);
                        let preview = render_object_preview(&math, options, &preferences, frame)?;
                        let (width, height) = (preview.width, preview.height);
                        (
                            Some(object_image_data(preview, item, frame)),
                            format!("，预览 {width}×{height} px"),
                        )
                    }
                    EquationKind::Ole { .. } => (None, String::new()),
                };
                doc.replace(
                    equation.block,
                    equation.item,
                    Replacement::Ole {
                        math,
                        preferences,
                        prog_id: Some(MATHTYPE_PROG_ID.to_owned()),
                        preview,
                    },
                )
                .map_err(|error| format!("替换失败: {error}"))?;
                Ok(Conversion {
                    note: format!("已替换为 MathType 嵌入对象{note}"),
                    losses: doc.take_losses(),
                })
            }
        },
    }
}

/// Whether the paragraph around `block` carries text. A formula meets the text baseline, and
/// shares the line with its neighbours, only then: a formula alone in its paragraph is a display
/// equation whether an Office Math run or a MathType object carries it, so the paragraph decides,
/// not the carrier's display flag.
fn block_is_inline(doc: &Document, block: usize) -> bool {
    match doc.blocks().get(block) {
        Some(mt_docx::Block::Paragraph(paragraph)) => !paragraph.text().trim().is_empty(),
        _ => false,
    }
}

/// The preview a replacement embeds or places. Only an inline preview carries the lowering: a
/// display one is placed by its box.
fn placed_preview(inline: bool, preview: Preview) -> Preview {
    if inline {
        preview
    } else {
        Preview {
            baseline_emu: 0,
            ..preview
        }
    }
}

/// Replaces one formula with a text run holding `text`.
fn replace_text(
    doc: &mut Document,
    equation: &Equation,
    _item: &PlanItem,
    text: &str,
) -> Result<String, String> {
    doc.replace(
        equation.block,
        equation.item,
        Replacement::Text {
            text: text.to_owned(),
            style: RunStyle::default(),
        },
    )
    .map_err(|error| format!("替换失败: {error}"))?;
    Ok(format!("已替换为文本: {text}"))
}

/// Writes one text product file; `Ok` carries its name.
fn export_text(
    _doc: &Document,
    item: &PlanItem,
    text: &str,
    options: &Options,
) -> Result<String, String> {
    let name = product_name(item, options.format.extension());
    let path = options.export_dir.join(&name);
    std::fs::write(&path, text)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(name)
}

/// `eq001.tex`, zero-padded so the files sort in document order.
fn product_name(item: &PlanItem, extension: &str) -> String {
    format!("eq{:03}.{extension}", item.index)
}

/// A rendered preview: the PNG bytes, the pixel size its extent is computed from, and where the
/// equation's baseline sits inside the picture.
struct Preview {
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    /// Distance from the picture's bottom edge up to the equation's baseline, in English Metric
    /// Units. It is the layout depth plus the padding the renderer leaves below the ink.
    baseline_emu: u32,
}

/// The picture a replaced formula becomes: PNG bytes, its extent in EMUs, its name, and the
/// baseline offset the host is told to lower it by. The name is used by picture replacement; an
/// object replacement uses the bytes, the extent and the baseline.
fn image_data(preview: Preview, item: &PlanItem, options: &Options) -> mt_docx::ImageData {
    let Preview {
        bytes,
        width,
        height,
        baseline_emu,
    } = preview;
    mt_docx::ImageData {
        bytes,
        extension: "png".to_owned(),
        content_type: "image/png".to_owned(),
        name: format!("equation-{}", item.index),
        extent_emu: pixels_to_emu(width, height, options.dpi),
        baseline_emu,
    }
}

/// English Metric Units per typographic point: 914400 per inch, 72 points per inch.
const EMU_PER_POINT: f64 = 12700.0;

/// Renders the preview of a new MathType object into the frame MathType gives the equation.
///
/// The editor's rendering of the equation is padded to the frame's size, with the equation's
/// baseline where the frame puts it, so the picture shows the formula where MathType draws it.
/// The editor's typesetting differs from MathType's, so a rendering that would not fit the frame
/// is rasterised smaller until it does rather than cropped.
fn render_object_preview(
    math: &Math,
    options: &Options,
    preferences: &mt_mtef::Preferences,
    frame: compat::ObjectBox,
) -> Result<Preview, String> {
    let metrics = FaceMetrics::load();
    // The stream written beside this picture declares these sizes, so the cached preview and
    // MathType's typesetting of the same object agree. The faces stay the preview's own.
    let style = mt_style_preset::layout_style_from_sizes(preferences);
    let boxes = layout(math, &metrics, &style);
    let width = f64::from(frame.width) / 32.0;
    let height = f64::from(frame.height) / 32.0;
    let depth = f64::from(frame.depth) / 32.0;
    let scale = options.dpi / 72.0;
    let tight = mt_render::Padding::new(0.0, 0.0);
    let ink = mt_render::image_bounds_with_padding(&boxes, &style, metrics.faces(), tight);
    let (ink_width, ink_top, ink_depth) = (ink.2 - ink.0, -ink.1, ink.3);
    // The editor's typesetting is shrunk when it is larger than the frame, each side on its own:
    // the ink has to stay inside the width, above the frame's baseline share and below it.
    let ratio = |frame: f64, ink: f64| {
        if ink > 0.0 {
            frame / ink
        } else {
            f64::INFINITY
        }
    };
    let fit = ratio(width, ink_width)
        .min(ratio(height - depth, ink_top))
        .min(ratio(depth, ink_depth))
        .min(1.0);
    // Padding is laid out in the layout's points, where the picture covers the frame enlarged
    // by the shrink, so each side gets the frame's share of that enlarged box less its ink.
    let em = style.size;
    let padding = mt_render::Padding::sides(
        ((width / fit - ink_width) / 2.0 / em).max(0.0),
        ((height - depth) / fit - ink_top).max(0.0) / em,
        ((width / fit - ink_width) / 2.0 / em).max(0.0),
        (depth / fit - ink_depth).max(0.0) / em,
    );
    let render = RenderOptions::default().with_scale(scale * fit);
    let picture =
        mt_render::image_metrics_with_padding(&boxes, &style, metrics.faces(), &render, padding);
    let (width, height) = (picture.width, picture.height);
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_RENDER_PIXELS {
        return Err(format!(
            "图片会渲染为 {width}×{height} 像素（{pixels} 总量），超过 {MAX_RENDER_PIXELS} 像素上限；降低 --dpi 或缩短公式"
        ));
    }
    let bytes =
        mt_render::render_png_with_padding(&boxes, &style, metrics.faces(), &render, padding)
            .map_err(|error| format!("cannot rasterise: {error}"))?;
    // The frame's depth is where the host puts the text baseline, so that is the distance the
    // host is told to lower the object by.
    let baseline_emu = (depth * EMU_PER_POINT).round() as u32;
    Ok(Preview {
        bytes,
        width,
        height,
        baseline_emu,
    })
}

/// The picture a new MathType object carries: the PNG on a canvas the size of the frame, with the
/// extent and the baseline MathType's own typesetting gives the equation.
fn object_image_data(
    preview: Preview,
    item: &PlanItem,
    frame: compat::ObjectBox,
) -> mt_docx::ImageData {
    let Preview {
        bytes,
        baseline_emu,
        ..
    } = preview;
    mt_docx::ImageData {
        bytes,
        extension: "png".to_owned(),
        content_type: "image/png".to_owned(),
        name: format!("equation-{}", item.index),
        extent_emu: (
            (f64::from(frame.width) / 32.0 * EMU_PER_POINT).round() as u32,
            (f64::from(frame.height) / 32.0 * EMU_PER_POINT).round() as u32,
        ),
        baseline_emu,
    }
}

/// Renders one tree to a PNG preview. An inline `preview` is part of the text line, so its width
/// must be the equation's own width; the side padding would show as a gap between the text and
/// the formula.
fn render_png(
    math: &Math,
    options: &Options,
    preferences: &mt_mtef::Preferences,
    inline: bool,
) -> Result<Preview, String> {
    let metrics = FaceMetrics::load();
    // The stream written beside this picture declares these sizes, so the cached preview and
    // MathType's typesetting of the same object agree. The faces stay the preview's own.
    let style = mt_style_preset::layout_style_from_sizes(preferences);
    let boxes = layout(math, &metrics, &style);
    let render = RenderOptions::default().with_scale(options.dpi / 72.0);
    // An inline preview is part of the text line, so its width must be the equation's own width
    // and the side padding is dropped. The vertical padding stays, because the baseline offset
    // the host is told depends on it.
    let padding = if inline {
        mt_render::Padding::new(0.0, render.padding_em)
    } else {
        render.padding()
    };
    let picture =
        mt_render::image_metrics_with_padding(&boxes, &style, metrics.faces(), &render, padding);
    let (width, height) = (picture.width, picture.height);
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_RENDER_PIXELS {
        return Err(format!(
            "图片会渲染为 {width}×{height} 像素（{pixels} 总量），超过 {MAX_RENDER_PIXELS} 像素上限；降低 --dpi 或缩短公式"
        ));
    }
    let bytes =
        mt_render::render_png_with_padding(&boxes, &style, metrics.faces(), &render, padding)
            .map_err(|error| format!("cannot rasterise: {error}"))?;
    // The picture's bottom edge is where the host puts the text baseline, so the distance from
    // that edge up to the equation's baseline is what the host must be told to lower it by. The
    // bounds' lower edge already includes the padding, and points map to EMUs at any resolution.
    let baseline_emu = (picture.baseline * EMU_PER_POINT).round() as u32;
    Ok(Preview {
        bytes,
        width,
        height,
        baseline_emu,
    })
}

/// Pixel size to English Metric Units at the run's resolution.
fn pixels_to_emu(width: u32, height: u32, dpi: f64) -> (u32, u32) {
    let factor = 914400.0 / dpi;
    (
        (f64::from(width) * factor).round() as u32,
        (f64::from(height) * factor).round() as u32,
    )
}

/// Escapes a string for the hand-written JSON report.
pub(crate) fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            character if (character as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", character as u32);
            }
            character => out.push(character),
        }
    }
    out
}

/// Creates the directory products are written into.
pub fn ensure_export_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path)
        .map_err(|error| format!("cannot create {}: {error}", path.display()))
}

#[cfg(test)]
mod tests;
