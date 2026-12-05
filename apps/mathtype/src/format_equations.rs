//! `mathtype-rs format-equations`: embedded equation objects' preferences to a baseline.
//!
//! ```text
//! mathtype-rs format-equations <in.docx> (--preset <id|name|file> | --from <clipboard|new-equation>)
//!     [--only <1,3>] [--out <path>] [--json]
//! ```
//!
//! The document's markup and every part other than each object's `Equation Native` stream are
//! written back unchanged. `--preset` names one of the built-in presets by id or Chinese name,
//! or a preset file. `--from` takes the preferences from the formula on the clipboard or from
//! the editor's `new-equation.ini`. `--only` covers just the listed document-order ordinals.
//! Failures are listed item by item in the same shape `batch-convert` uses.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use mt_mtef::Preferences;
use mt_style_preset::StylePreset;

/// Whether Ctrl-C has been seen; the progress callback turns it into an abort.
static CANCELLED: AtomicBool = AtomicBool::new(false);

/// Runs the subcommand; `Ok` carries the process exit code.
pub fn run(args: &[String]) -> Result<i32, String> {
    let mut input: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut preset: Option<StylePreset> = None;
    let mut source: Option<(Preferences, String)> = None;
    let mut only: Option<Vec<usize>> = None;
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        index += 1;
        let mut value = |name: &str| -> Result<String, String> {
            let value = args
                .get(index)
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))?;
            index += 1;
            Ok(value)
        };
        match argument {
            "--help" | "-h" => {
                println!(
                    "mathtype-rs format-equations <in.docx> \
                     (--preset <id|name|file> | --from <clipboard|new-equation>) \
                     [--only <1,3>] [--out <path>] [--json]\n\
                     \n\
                     --preset  内置预设的 id 或名称（default、classic、compact、large-print，\
                     或默认、经典 MathType、紧凑、大字号），也可给预设文件\n\
                     --from    取剪贴板里公式的偏好（clipboard），或编辑器的新公式偏好\
                     （new-equation）\n\
                     --only    只处理给定序号的对象，1 起，逗号分隔；序号按文档顺序里可格式化的\
                     嵌入对象计数\n\
                     --out     输出 docx 路径（默认 <名>-formatted.docx）\n\
                     --json    同时写出机器可读的 report.json\n\
                     \n\
                     --preset 与 --from 只能给一个。重设每个嵌入公式对象的字号、样式与间距，\
                     不改变承载形式与其他部件。公式树不保存颜色与标尺记录，这类记录重写时不会\
                     写回，逐项结果给出跳过条数。"
                );
                return Ok(0);
            }
            "--preset" => {
                if source.is_some() {
                    return Err("--preset and --from are mutually exclusive".to_owned());
                }
                preset = Some(load_preset(&value("--preset")?)?);
            }
            "--from" => {
                if preset.is_some() {
                    return Err("--preset and --from are mutually exclusive".to_owned());
                }
                let name = value("--from")?;
                source = Some(load_source(&name)?);
            }
            "--only" => only = Some(parse_indices(&value("--only")?, "--only")?),
            "--out" => out = Some(value("--out")?.into()),
            "--json" => json = true,
            name if name.starts_with("--") => return Err(format!("unknown option {name}")),
            name if input.is_none() => input = Some(name.into()),
            name => return Err(format!("unexpected argument {name}")),
        }
    }
    let input = input.ok_or(
        "usage: mathtype-rs format-equations <in.docx> \
         (--preset <id|name|file> | --from <clipboard|new-equation>) [options]",
    )?;
    let (preferences, preset_name) = match (preset, source) {
        (Some(preset), None) => {
            let preferences = mt_style_preset::to_preferences(&preset);
            (preferences, preset.name)
        }
        (None, Some(source)) => source,
        (None, None) => {
            return Err(
                "--preset or --from is required: a built-in id or name, a preset file, \
                 clipboard, or new-equation"
                    .to_owned(),
            );
        }
        (Some(_), Some(_)) => unreachable!("the flags reject each other"),
    };
    let scope = match &only {
        None => mt_batch::FormatScope::All,
        Some(indices) => mt_batch::FormatScope::Indices(indices),
    };
    let bytes = std::fs::read(&input)
        .map_err(|error| format!("cannot read {}: {error}", input.display()))?;
    let stem = file_stem(&input);
    let target = out.unwrap_or_else(|| input.with_file_name(format!("{stem}-formatted.docx")));

    // Ctrl-C flips the flag; the progress callback answers `false` and the run stops, keeping
    // everything already rewritten.
    let _ = ctrlc::set_handler(|| CANCELLED.store(true, Ordering::SeqCst));
    let mut seen_cancel = false;
    let outcome = mt_batch::format_equations_with_scope(
        &bytes,
        &preferences,
        &preset_name,
        scope,
        &mut |progress| {
            let cancelled = CANCELLED.load(Ordering::SeqCst);
            if cancelled {
                if !seen_cancel {
                    eprintln!("已中断，当前项未处理，已完成项保留");
                    seen_cancel = true;
                }
                return false;
            }
            println!(
                "{}/{} {}",
                progress.index, progress.total, progress.location
            );
            true
        },
    )?;
    let report = &outcome.report;

    if let Some(docx) = &outcome.docx {
        std::fs::write(&target, docx)
            .map_err(|error| format!("cannot write {}: {error}", target.display()))?;
        println!("formatted document: {}", target.display());
    }
    let report_dir = target
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let text_path = report_dir.join("report.txt");
    std::fs::write(&text_path, report.to_text())
        .map_err(|error| format!("cannot write {}: {error}", text_path.display()))?;
    let json_path = report_dir.join("report.json");
    if json {
        std::fs::write(&json_path, report.to_json())
            .map_err(|error| format!("cannot write {}: {error}", json_path.display()))?;
        println!("report: {} {}", text_path.display(), json_path.display());
    } else {
        println!("report: {}", text_path.display());
    }

    if report.total == 0 {
        println!("文档里没有公式对象，未写出文档");
    }
    println!(
        "格式化公式{}：共 {} 个，成功 {}，失败 {}{}",
        if report.aborted {
            "已中止"
        } else {
            "完成"
        },
        report.total,
        report.succeeded,
        report.failures.len(),
        if report.failures.is_empty() {
            String::new()
        } else {
            "，失败项:".to_owned()
        }
    );
    for failure in &report.failures {
        println!(
            "  #{} {}: {}",
            failure.index, failure.location, failure.error
        );
    }
    Ok(if report.aborted || !report.failures.is_empty() {
        1
    } else {
        0
    })
}

/// Resolves a built-in preset by id or Chinese name. The bridge accepts only these: a file
/// path in an HTTP request would let a caller read files on the bridge's machine.
pub(crate) fn builtin_preset(value: &str) -> Option<StylePreset> {
    mt_style_preset::builtins()
        .iter()
        .find(|preset| mt_style_preset::builtin_id(preset) == Some(value) || preset.name == value)
        .cloned()
}

/// Resolves `--preset`: a built-in by id or name first, a preset file otherwise.
pub(crate) fn load_preset(value: &str) -> Result<StylePreset, String> {
    if let Some(preset) = builtin_preset(value) {
        return Ok(preset);
    }
    let text = std::fs::read_to_string(value).map_err(|error| {
        format!(
            "{value}: not a built-in preset (default, classic, compact, large-print), \
             and cannot be read as a preset file: {error}"
        )
    })?;
    mt_style_preset::parse(&text).map_err(|error| format!("{value}: {error}"))
}

/// Resolves `--from`: the formula on the clipboard, or the editor's new-equation preferences.
pub(crate) fn load_source(value: &str) -> Result<(Preferences, String), String> {
    match value {
        "clipboard" => Ok((crate::clipboard::preferences()?, "剪贴板公式".to_owned())),
        "new-equation" => Ok((new_equation_preferences()?, "新公式偏好".to_owned())),
        other => Err(format!(
            "unknown --from value {other}: clipboard or new-equation"
        )),
    }
}

/// The preferences new equations start with, read from the editor's `new-equation.ini`.
///
/// A missing file is the factory table, the same one the editor starts from. A file that cannot
/// be read or parsed is an error: applying an unintended table would be worse than stopping.
fn new_equation_preferences() -> Result<Preferences, String> {
    let path = crate::settings::new_equation_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let preset = mt_style_preset::parse(&text)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            Ok(mt_style_preset::to_preferences(&preset))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(mt_style_preset::to_preferences(&crate::factory_preset()))
        }
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

/// Parses `--only` as comma-separated 1-based ordinals.
pub(crate) fn parse_indices(value: &str, name: &str) -> Result<Vec<usize>, String> {
    let message = || format!("{name} must be a comma-separated list of 1-based numbers: {value}");
    let mut indices = Vec::new();
    for part in value.split(',') {
        let index = part.trim().parse::<usize>().map_err(|_| message())?;
        if index == 0 {
            return Err(message());
        }
        indices.push(index);
    }
    if indices.is_empty() {
        return Err(format!("{name} must name at least one object"));
    }
    Ok(indices)
}

/// The file name of `path` without its last extension.
fn file_stem(path: &Path) -> String {
    path.file_stem().map_or_else(
        || "document".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::{load_preset, load_source, parse_indices};

    #[test]
    fn a_builtin_resolves_by_id_and_by_name() {
        let by_id = load_preset("compact").expect("the compact id");
        let by_name = load_preset("紧凑").expect("the compact name");
        assert_eq!(by_id, by_name);
        assert_eq!(by_name.name, "紧凑");
    }

    #[test]
    fn a_preset_file_resolves_by_path() {
        let path =
            std::env::temp_dir().join(format!("mt-format-preset-{}.ini", std::process::id()));
        std::fs::write(&path, "[meta]\nname = 测试\n[sizes]\nfull = 10\n")
            .expect("a writable file");
        let preset = load_preset(path.to_str().expect("a UTF-8 path")).expect("the preset file");
        assert_eq!(preset.name, "测试");
        assert_eq!(preset.sizes.full, 10.0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_unknown_value_names_the_builtins() {
        let error = load_preset("no-such-preset").expect_err("an unknown preset");
        assert!(error.contains("no-such-preset"), "{error}");
        for builtin in ["default", "classic", "compact", "large-print"] {
            assert!(error.contains(builtin), "{error}");
        }
    }

    #[test]
    fn only_parses_a_comma_separated_list_of_one_based_ordinals() {
        assert_eq!(parse_indices("2", "--only").expect("one ordinal"), [2]);
        assert_eq!(
            parse_indices("2, 5,9", "--only").expect("several ordinals"),
            [2, 5, 9]
        );
        for value in ["", "0", "-1", "2,x"] {
            assert!(parse_indices(value, "--only").is_err(), "{value} parsed");
        }
    }

    #[test]
    fn an_unknown_source_names_the_two_values() {
        let error = load_source("no-such-source").expect_err("an unknown source");
        assert!(error.contains("no-such-source"), "{error}");
        assert!(error.contains("clipboard"), "{error}");
        assert!(error.contains("new-equation"), "{error}");
    }
}
