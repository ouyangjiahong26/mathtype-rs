//! `mathtype-rs number`, `mathtype-rs crossref` and `mathtype-rs modify-break`: equation
//! numbering, cross-references (#11) and chapter/section break editing (#199).
//!
//! ```text
//! mathtype-rs number <in.docx> [--style plain|chapter|section|paragraph] [--side right|left]
//!     [--at N] [--out <path>]
//! mathtype-rs crossref <in.docx> [--to N|latest] [--out <path>]
//! mathtype-rs modify-break <in.docx> --at N [--chapter M] [--section K] [--delete]
//!     [--out <path>]
//! ```
//!
//! `number` appends a Word-field number to every equation of the document — or only to equation
//! `N`, 1-based — and records the style and side in the document, so later numbering calls read
//! them back. `crossref` appends a REF field pointing at numbered equation `N` (or the most
//! recent). `modify-break` rewrites the chapter or section value of break `N` (1-based in
//! document order) or deletes the break, leaving the later breaks' values alone. All three
//! write `<名>-numbered.docx`, `<名>-crossref.docx` or `<名>-breaks.docx` next to the input, or
//! `--out` when given; the input is never touched in place, because a host may have it open.

use std::path::{Path, PathBuf};

use mt_numbering::{NumberStyle, ReferenceTarget, Side};

/// Runs `number`; `Ok` carries the process exit code.
pub fn run_number(args: &[String]) -> Result<i32, String> {
    let mut input: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut style = NumberStyle::Plain;
    let mut side = Side::Right;
    let mut at: Option<usize> = None;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        index += 1;
        let mut value = |option: &str| -> Result<String, String> {
            args.get(index)
                .cloned()
                .ok_or_else(|| format!("{option} needs a value"))
                .inspect(|_| index += 1)
        };
        match argument {
            "--help" | "-h" => {
                println!(
                    "mathtype-rs number <in.docx> [--style plain|chapter|section|paragraph] \
                     [--side right|left] [--at N] [--out <path>]"
                );
                return Ok(0);
            }
            "--style" => {
                style = NumberStyle::parse(&value("--style")?).ok_or_else(|| {
                    "unknown --style: plain, chapter, section, or paragraph".to_owned()
                })?;
            }
            "--side" => {
                side = Side::parse(&value("--side")?)
                    .ok_or_else(|| "unknown --side: right or left".to_owned())?;
            }
            "--at" => {
                at = Some(
                    value("--at")?
                        .parse()
                        .map_err(|_| "--at needs a 1-based equation number".to_owned())?,
                );
            }
            "--out" => out = Some(value("--out")?.into()),
            other if other.starts_with("--") => return Err(format!("unknown option: {other}")),
            other if input.is_none() => input = Some(other.into()),
            other => return Err(format!("unexpected argument: {other}")),
        }
    }
    let input = input.ok_or("usage: mathtype-rs number <in.docx> [options]")?;
    let bytes = std::fs::read(&input)
        .map_err(|error| format!("cannot read {}: {error}", input.display()))?;
    let mut document = mt_docx::Document::open(&bytes)
        .map_err(|error| format!("cannot open {}: {error}", input.display()))?;
    let count = mt_numbering::number_existing(&mut document, style, side, at)
        .map_err(|error| format!("numbering failed: {error}"))?;
    mt_numbering::write_settings(&mut document, style, side)
        .map_err(|error| format!("saving the numbering settings failed: {error}"))?;
    let out = out.unwrap_or_else(|| default_out(&input, "numbered"));
    write(document, &out)?;
    println!(
        "{count} equations numbered ({}, {} side); written to {}",
        style.as_str(),
        side.as_str(),
        out.display()
    );
    Ok(0)
}

/// Runs `crossref`; `Ok` carries the process exit code.
pub fn run_crossref(args: &[String]) -> Result<i32, String> {
    let mut input: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut target = ReferenceTarget::Latest;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        index += 1;
        let mut value = |option: &str| -> Result<String, String> {
            args.get(index)
                .cloned()
                .ok_or_else(|| format!("{option} needs a value"))
                .inspect(|_| index += 1)
        };
        match argument {
            "--help" | "-h" => {
                println!("mathtype-rs crossref <in.docx> [--to N|latest] [--out <path>]");
                return Ok(0);
            }
            "--to" => {
                let text = value("--to")?;
                target = if text.eq_ignore_ascii_case("latest") {
                    ReferenceTarget::Latest
                } else {
                    ReferenceTarget::Number(
                        text.parse()
                            .map_err(|_| "--to needs an equation number or latest".to_owned())?,
                    )
                };
            }
            "--out" => out = Some(value("--out")?.into()),
            other if other.starts_with("--") => return Err(format!("unknown option: {other}")),
            other if input.is_none() => input = Some(other.into()),
            other => return Err(format!("unexpected argument: {other}")),
        }
    }
    let input = input.ok_or("usage: mathtype-rs crossref <in.docx> [options]")?;
    let bytes = std::fs::read(&input)
        .map_err(|error| format!("cannot read {}: {error}", input.display()))?;
    let mut document = mt_docx::Document::open(&bytes)
        .map_err(|error| format!("cannot open {}: {error}", input.display()))?;
    let bookmark =
        mt_numbering::insert_reference(&mut document, mt_docx::Position::BodyEnd, target)
            .map_err(|error| format!("inserting the cross-reference failed: {error}"))?;
    let out = out.unwrap_or_else(|| default_out(&input, "crossref"));
    write(document, &out)?;
    println!(
        "cross-reference to {bookmark} inserted; written to {}",
        out.display()
    );
    Ok(0)
}

/// Runs `modify-break`; `Ok` carries the process exit code.
pub fn run_modify_break(args: &[String]) -> Result<i32, String> {
    let mut input: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut at: Option<usize> = None;
    let mut chapter: Option<usize> = None;
    let mut section: Option<usize> = None;
    let mut delete = false;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        index += 1;
        let mut value = |option: &str| -> Result<String, String> {
            args.get(index)
                .cloned()
                .ok_or_else(|| format!("{option} needs a value"))
                .inspect(|_| index += 1)
        };
        match argument {
            "--help" | "-h" => {
                println!(
                    "mathtype-rs modify-break <in.docx> --at N [--chapter M] [--section K] \
                     [--delete] [--out <path>]"
                );
                return Ok(0);
            }
            "--at" => at = Some(positive(&value("--at")?, "--at")?),
            "--chapter" => chapter = Some(positive(&value("--chapter")?, "--chapter")?),
            "--section" => section = Some(positive(&value("--section")?, "--section")?),
            "--delete" => delete = true,
            "--out" => out = Some(value("--out")?.into()),
            other if other.starts_with("--") => return Err(format!("unknown option: {other}")),
            other if input.is_none() => input = Some(other.into()),
            other => return Err(format!("unexpected argument: {other}")),
        }
    }
    let input = input.ok_or(
        "usage: mathtype-rs modify-break <in.docx> --at N [--chapter M] [--section K] [--delete] \
         [--out <path>]",
    )?;
    let at = at.ok_or("--at needs the 1-based number of a break")?;
    if delete && (chapter.is_some() || section.is_some()) {
        return Err("--delete cannot be combined with --chapter or --section".to_owned());
    }
    if !delete && chapter.is_none() && section.is_none() {
        return Err("give --delete, --chapter, or --section".to_owned());
    }
    let bytes = std::fs::read(&input)
        .map_err(|error| format!("cannot read {}: {error}", input.display()))?;
    let mut document = mt_docx::Document::open(&bytes)
        .map_err(|error| format!("cannot open {}: {error}", input.display()))?;
    let result = if delete {
        mt_numbering::delete_break(&mut document, at)
    } else {
        mt_numbering::modify_break(&mut document, at, chapter, section)
    }
    .map_err(|error| format!("changing the break failed: {error}"))?;
    let out = out.unwrap_or_else(|| default_out(&input, "breaks"));
    write(document, &out)?;
    if delete {
        println!(
            "break {} deleted; written to {}; update fields to renumber",
            result.number,
            out.display()
        );
    } else {
        println!(
            "break {} set to chapter {}, section {}; written to {}; update fields to renumber",
            result.number,
            result
                .chapter
                .map_or_else(|| "-".to_owned(), |value| value.to_string()),
            result
                .section
                .map_or_else(|| "-".to_owned(), |value| value.to_string()),
            out.display()
        );
    }
    Ok(0)
}

/// A whole number of 1 or more.
fn positive(text: &str, option: &str) -> Result<usize, String> {
    text.parse::<usize>()
        .ok()
        .filter(|value| *value >= 1)
        .ok_or_else(|| format!("{option} needs a whole number of 1 or more"))
}

/// `<名>-<suffix>.docx` next to the input.
fn default_out(input: &Path, suffix: &str) -> PathBuf {
    let stem = input.file_stem().map_or_else(
        || "document".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    input.with_file_name(format!("{stem}-{suffix}.docx"))
}

fn write(document: mt_docx::Document, out: &Path) -> Result<(), String> {
    let bytes = document
        .into_bytes()
        .map_err(|error| format!("writing the document failed: {error}"))?;
    std::fs::write(out, bytes).map_err(|error| format!("cannot write {}: {error}", out.display()))
}
