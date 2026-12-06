//! `mathtype-rs docx`: a LaTeX source to a Word document whose equations are MathType objects.
//!
//! ```text
//! mathtype-rs docx main.tex -o out.docx [--preset NAME|FILE] [--bibliography refs.bib]
//! ```
//!
//! Four stages: expand `\input` and drop what a Word draft does not keep, let pandoc convert,
//! apply the document preset when one is given, then replace every Office formula with a
//! `Equation.DSMT4` compound object carrying a preview. The preset stage runs before the formula
//! stage so display equations are still Office Math when their numbers are added.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use mt_batch::{Mode, Options, TargetFormat};
use mt_docx_layout::DocumentPreset;
use mt_docx_layout::preset::EquationNumbering;

use crate::equation_source;
use crate::i18n::{Text, t};

/// Preview resolution of the embedded objects.
const PREVIEW_DPI: f64 = 600.0;
/// The equation size the preview is laid out at, in points.
const EQUATION_SIZE: f64 = 12.0;

/// How deep `\input` nesting may go before it is reported as a cycle.
const MAX_INPUT_DEPTH: usize = 64;

fn usage() -> &'static str {
    t!(Text::DocxUsage)
}

/// Runs the subcommand; `Ok` carries the process exit code.
pub fn run(args: &[String]) -> Result<i32, String> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut bibliography: Option<PathBuf> = None;
    let mut csl: Option<PathBuf> = None;
    let mut preset_name: Option<String> = None;
    let mut equation_numbering: Option<EquationNumbering> = None;
    let mut equation_start: Option<usize> = None;
    let mut pandoc = "pandoc".to_owned();
    let mut pandoc_given = false;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        index += 1;
        let mut value = |name: &str| -> Result<String, String> {
            let value = args
                .get(index)
                .cloned()
                .ok_or_else(|| t!(Text::DocxMissingValue, name = name, USAGE = usage()))?;
            index += 1;
            Ok(value)
        };
        match argument {
            "--help" | "-h" => {
                println!("{}", usage());
                return Ok(0);
            }
            "-o" | "--output" => output = Some(PathBuf::from(value("--output")?)),
            "--bibliography" => bibliography = Some(PathBuf::from(value("--bibliography")?)),
            "--csl" => csl = Some(PathBuf::from(value("--csl")?)),
            "--preset" => preset_name = Some(value("--preset")?),
            "--equation-numbering" => {
                let name = value("--equation-numbering")?;
                equation_numbering = Some(
                    EquationNumbering::parse(&name)
                        .ok_or_else(|| t!(Text::DocxBadNumbering, name = name))?,
                );
            }
            "--equation-start" => {
                let text = value("--equation-start")?;
                let start: usize = text
                    .parse()
                    .map_err(|_| t!(Text::DocxBadStart, text = text))?;
                if start == 0 {
                    return Err(t!(Text::DocxZeroStart).to_owned());
                }
                equation_start = Some(start);
            }
            "--pandoc" => {
                pandoc = value("--pandoc")?;
                pandoc_given = true;
            }
            other if other.starts_with('-') => {
                return Err(t!(Text::DocxUnknownOption, other = other, USAGE = usage()));
            }
            name => {
                if input.is_some() {
                    return Err(t!(Text::DocxTooManyInputs, name = name, USAGE = usage()));
                }
                input = Some(PathBuf::from(name));
            }
        }
    }
    let input = input.ok_or_else(|| t!(Text::DocxNoInput, USAGE = usage()))?;
    let output = output.ok_or_else(|| t!(Text::DocxNoOutput, USAGE = usage()))?;
    if (equation_numbering.is_some() || equation_start.is_some()) && preset_name.is_none() {
        return Err(t!(Text::DocxNumberingNeedsPreset).to_owned());
    }
    let mut preset = preset_name.as_deref().map(load_preset).transpose()?;
    if let Some(preset) = &mut preset {
        if let Some(numbering) = equation_numbering {
            preset.equation.numbering = numbering;
        }
        if let Some(start) = equation_start {
            preset.equation.start = start;
        }
        if !pandoc_given {
            pandoc = preset.pandoc.binary.clone();
        }
    }

    let source = std::fs::read_to_string(&input)
        .map_err(|error| t!(Text::DocxCannotRead, path = input.display(), error = error))?;
    let root = input.parent().filter(|path| !path.as_os_str().is_empty());
    let flattened = flatten(&source, root.unwrap_or(Path::new(".")), preset.as_ref())?;
    let equations = if preset.is_some() {
        equation_source::scan(&flattened)
    } else {
        Vec::new()
    };
    let flattened = if preset.is_some() {
        equation_source::rewrite_references(&flattened, &equations)
    } else {
        flattened
    };
    let mut document = pandoc_docx(
        &pandoc,
        preset.as_ref(),
        &flattened,
        root.unwrap_or(Path::new(".")),
        bibliography.as_deref(),
        csl.as_deref(),
    )?;
    if let Some(preset) = &preset {
        let mut opened = mt_docx::Document::open(&document)
            .map_err(|error| t!(Text::DocxNotADocx, error = error))?;
        mt_docx_layout::apply_with_equations(&mut opened, preset, &equations)
            .map_err(|error| t!(Text::DocxLayoutFailed, error = error))?;
        // The numbering style lives in the document, so a host that numbers equations later
        // keeps the preset's shape instead of falling back to plain numbering.
        mt_numbering::write_settings(
            &mut opened,
            mt_docx_layout::number_style(preset.equation.numbering),
            mt_numbering::Side::Right,
        )
        .map_err(|error| t!(Text::DocxNumberingWriteFailed, error = error))?;
        document = opened
            .into_bytes()
            .map_err(|error| t!(Text::DocxWriteFailed, error = error))?;
    }

    let options = Options {
        format: TargetFormat::Ole,
        mode: Mode::Replace,
        dpi: PREVIEW_DPI,
        size: EQUATION_SIZE,
        export_dir: PathBuf::new(),
        scope: None,
    };
    let outcome = mt_batch::run(&document, &options, &mut |_| true)?;
    let report = outcome.report;
    if report.aborted || !report.failures.is_empty() || report.succeeded != report.total {
        let failures = report
            .failures
            .iter()
            .map(|failure| {
                t!(
                    Text::DocxFailureLine,
                    index = failure.index,
                    location = failure.location,
                    error = failure.error
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        return Err(t!(
            Text::DocxNotAllConverted,
            total = report.total,
            succeeded = report.succeeded,
            failures = failures
        ));
    }
    let bytes = outcome.docx.unwrap_or(document);
    std::fs::write(&output, bytes).map_err(|error| {
        t!(
            Text::DocxCannotWrite,
            path = output.display(),
            error = error
        )
    })?;
    if let Some(preset) = &preset {
        println!("{}", t!(Text::DocxAppliedLayout, name = preset.name));
    }
    if report.total == 0 {
        println!("{}", t!(Text::DocxNoEquations));
    } else {
        println!("{}", t!(Text::DocxConverted, count = report.succeeded));
    }
    println!("{}", t!(Text::DocxWrote, path = output.display()));
    Ok(0)
}

/// The document body pandoc reads: `\input` expanded, the parts a Word draft does not keep
/// removed, and the PDF-only markup rewritten to what pandoc knows.
fn flatten(source: &str, root: &Path, preset: Option<&DocumentPreset>) -> Result<String, String> {
    let mut text = expand_inputs(source, root, 0)?;
    if let Some(start) = text.find("\\begin{document}") {
        text = text[start + "\\begin{document}".len()..].to_owned();
    }
    if let Some(end) = text.rfind("\\end{document}") {
        text.truncate(end);
    }
    match preset {
        Some(preset) => {
            for environment in &preset.strip_environments {
                remove_environment(&mut text, environment);
            }
            for command in &preset.strip_commands {
                remove_command(&mut text, command);
            }
            for (name, replacement) in &preset.macros {
                text = text.replace(&format!("\\{name}"), replacement);
            }
            Ok(text)
        }
        None => {
            remove_environment(&mut text, "titlepage");
            for command in ["tableofcontents", "newpage", "printbibliography"] {
                remove_command(&mut text, command);
            }
            Ok(text.replace("\\diffmark", "\\hl"))
        }
    }
}

/// A built-in preset name, or the path of a preset file.
fn load_preset(value: &str) -> Result<DocumentPreset, String> {
    if let Some(preset) = mt_docx_layout::preset::builtin(value) {
        return Ok(preset.clone());
    }
    let text = std::fs::read_to_string(value)
        .map_err(|error| t!(Text::DocxPresetUnreadable, value = value, error = error))?;
    DocumentPreset::parse(&text)
        .map_err(|error| t!(Text::DocxPresetError, value = value, error = error))
}

/// Expands every `\input{...}` with the file it names, relative to the main file's directory.
fn expand_inputs(text: &str, root: &Path, depth: usize) -> Result<String, String> {
    if depth > MAX_INPUT_DEPTH {
        return Err(t!(Text::DocxInputCycle, MAX_INPUT_DEPTH = MAX_INPUT_DEPTH));
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut consumed = 0;
    while let Some(at) = rest.find("\\input{") {
        let absolute = consumed + at;
        if in_comment(text, absolute) {
            // A commented-out include is not read by LaTeX either; keep the line as it is.
            out.push_str(&rest[..at + "\\input{".len()]);
            consumed = absolute + "\\input{".len();
            rest = &text[consumed..];
            continue;
        }
        out.push_str(&rest[..at]);
        let after = &rest[at + "\\input{".len()..];
        let Some(end) = after.find('}') else {
            // A malformed `\input` stays as it is; pandoc reports it.
            out.push_str(&rest[at..]);
            return Ok(out);
        };
        let name = after[..end].trim();
        let relative = if Path::new(name).extension().is_some() {
            PathBuf::from(name)
        } else {
            PathBuf::from(format!("{name}.tex"))
        };
        let path = root.join(&relative);
        let contents = std::fs::read_to_string(&path).map_err(|error| {
            t!(
                Text::DocxInputUnreadable,
                name = name,
                path = path.display(),
                error = error
            )
        })?;
        out.push_str(&expand_inputs(&contents, root, depth + 1)?);
        consumed = absolute + "\\input{".len() + end + 1;
        rest = &text[consumed..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Whether `%` on the line before `at` opens a comment: a percent escaped by an odd number of
/// backslashes is literal.
fn in_comment(text: &str, at: usize) -> bool {
    let line_start = text[..at].rfind('\n').map_or(0, |index| index + 1);
    let line = &text.as_bytes()[line_start..at];
    let mut index = 0;
    while index < line.len() {
        if line[index] == b'%' {
            let mut backslashes = 0;
            let mut back = index;
            while back > 0 && line[back - 1] == b'\\' {
                backslashes += 1;
                back -= 1;
            }
            if backslashes % 2 == 0 {
                return true;
            }
        }
        index += 1;
    }
    false
}

/// Removes every `\begin{name}` to the matching `\end{name}`, both included.
fn remove_environment(text: &mut String, name: &str) {
    let open = format!("\\begin{{{name}}}");
    let close = format!("\\end{{{name}}}");
    while let Some(start) = text.find(&open) {
        let Some(relative) = text[start..].find(&close) else {
            return;
        };
        let end = start + relative + close.len();
        text.replace_range(start..end, "");
    }
}

/// Removes every `\command`, with the bracketed argument right after it when there is one.
fn remove_command(text: &mut String, command: &str) {
    let needle = format!("\\{command}");
    let mut from = 0;
    while let Some(relative) = text[from..].find(&needle) {
        let start = from + relative;
        let mut end = start + needle.len();
        if let Some(rest) = text[end..].strip_prefix('[')
            && let Some(close) = rest.find(']')
        {
            end += 1 + close + 1;
        }
        text.replace_range(start..end, "");
        from = start;
    }
}

/// Converts the flattened source with pandoc and returns the docx bytes.
fn pandoc_docx(
    pandoc: &str,
    preset: Option<&DocumentPreset>,
    source: &str,
    root: &Path,
    bibliography: Option<&Path>,
    csl: Option<&Path>,
) -> Result<Vec<u8>, String> {
    let default_args = ["--from=latex", "--to=docx", "--citeproc"];
    let mut command = Command::new(pandoc);
    command.args(default_args);
    if let Some(preset) = preset {
        for argument in &preset.pandoc.args {
            if !default_args.contains(&argument.as_str()) {
                command.arg(argument);
            }
        }
    }
    command
        .arg("--output=-")
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = bibliography {
        command.arg(format!("--bibliography={}", absolute(path).display()));
    }
    if let Some(path) = csl {
        command.arg(format!("--csl={}", absolute(path).display()));
    }
    let mut child = command.spawn().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            t!(Text::DocxPandocMissing, pandoc = pandoc)
        } else {
            t!(Text::DocxPandocCannotRun, pandoc = pandoc, error = error)
        }
    })?;
    let written = {
        let mut stdin = child.stdin.take().expect("piped stdin");
        stdin.write_all(source.as_bytes())
    };
    let output = child
        .wait_with_output()
        .map_err(|error| t!(Text::DocxPandocWaitFailed, error = error))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let prefix = match &written {
            Ok(()) => t!(Text::DocxPandocFailed).to_owned(),
            Err(error) => t!(Text::DocxHandoffFailed, error = error),
        };
        return Err(t!(
            Text::DocxPandocStderr,
            prefix = prefix,
            stderr = stderr.trim()
        ));
    }
    written.map_err(|error| t!(Text::DocxHandoffFailed, error = error))?;
    if output.stdout.is_empty() {
        return Err(t!(Text::DocxPandocNoOutput).to_owned());
    }
    Ok(output.stdout)
}

/// Resolves a path the user gave against the process's working directory, so pandoc runs in the
/// main file's directory without losing it.
fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .map(|directory| directory.join(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("mathtype-rs-docx-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("a temporary directory");
        directory
    }

    #[test]
    fn input_files_expand_relative_to_the_main_file() {
        let directory = temp_dir("inputs");
        std::fs::create_dir_all(directory.join("sections")).expect("a sections directory");
        std::fs::write(
            directory.join("sections/one.tex"),
            "A\\input{sections/two}B",
        )
        .expect("a section");
        std::fs::write(directory.join("sections/two.tex"), "TWO").expect("a nested section");
        let source = "\\begin{document}start \\input{sections/one} end\\end{document}";
        let flattened = flatten(source, &directory, None).expect("a flattened body");
        assert!(
            flattened.contains("start ATWOB end"),
            "nested inputs expand in place: {flattened}"
        );
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn the_parts_a_word_draft_does_not_keep_are_removed() {
        let source = "preamble\n\\begin{document}\n\
                      \\begin{titlepage}cover\\end{titlepage}\n\
                      \\tableofcontents\n\\newpage\n\
                      body text\n\
                      \\printbibliography[heading=none]\n\
                      \\end{document}\nepilogue";
        let flattened = flatten(source, Path::new("."), None).expect("a flattened body");
        for removed in [
            "preamble",
            "cover",
            "tableofcontents",
            "newpage",
            "printbibliography",
        ] {
            assert!(
                !flattened.contains(removed),
                "{removed} is not in a draft: {flattened}"
            );
        }
        assert!(flattened.contains("body text"), "{flattened}");
        assert!(!flattened.contains("epilogue"), "{flattened}");
    }

    #[test]
    fn diffmark_becomes_a_highlight() {
        let flattened = flatten(
            "\\begin{document}\\diffmark{new} x\\end{document}",
            Path::new("."),
            None,
        )
        .expect("a flattened body");
        assert!(flattened.contains("\\hl{new}"), "{flattened}");
        assert!(!flattened.contains("diffmark"), "{flattened}");
    }

    #[test]
    fn a_commented_input_is_not_read() {
        let directory = temp_dir("commented");
        std::fs::write(directory.join("real.tex"), "REAL").expect("an included file");
        let source = "% \\input{sections/absent}\n\\input{real}";
        let flattened = flatten(source, &directory, None).expect("a flattened body");
        assert!(flattened.contains("REAL"), "{flattened}");
        assert!(
            flattened.contains("\\input{sections/absent}"),
            "the commented include stays as it was: {flattened}"
        );
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn an_escaped_percent_does_not_comment_out_an_input() {
        let directory = temp_dir("escaped-percent");
        std::fs::write(directory.join("real.tex"), "REAL").expect("an included file");
        let flattened = flatten("50\\% \\input{real}", &directory, None).expect("a flattened body");
        assert!(flattened.contains("REAL"), "{flattened}");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_missing_input_names_the_file() {
        let directory = temp_dir("missing");
        let error = flatten("\\input{sections/absent}", &directory, None)
            .expect_err("a missing input is an error");
        assert!(error.contains("sections/absent.tex"), "{error}");
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn numbering_options_need_a_preset() {
        let error = run(&[
            "--equation-numbering".to_owned(),
            "plain".to_owned(),
            "a.tex".to_owned(),
            "-o".to_owned(),
            "b.docx".to_owned(),
        ])
        .expect_err("numbering needs a layout preset");
        assert!(error.contains("--preset"), "{error}");

        let error = run(&[
            "--equation-numbering".to_owned(),
            "roman".to_owned(),
            "a.tex".to_owned(),
            "-o".to_owned(),
            "b.docx".to_owned(),
            "--preset".to_owned(),
            "school-thesis".to_owned(),
        ])
        .expect_err("an unknown scheme is rejected");
        assert!(error.contains("roman"), "{error}");
    }

    #[test]
    fn a_cycle_is_reported_instead_of_looping() {
        let directory = temp_dir("cycle");
        std::fs::write(directory.join("loop.tex"), "\\input{loop}").expect("a self reference");
        let error = flatten("\\input{loop}", &directory, None).expect_err("a cycle is an error");
        assert!(error.contains("循环引用"), "{error}");
        let _ = std::fs::remove_dir_all(&directory);
    }
}
