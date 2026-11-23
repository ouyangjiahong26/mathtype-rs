//! Equation editor: palette toolbar, canvas editing, format conversion.
//!
//! Three ways in:
//! - no arguments: the graphical editor (palettes, canvas, caret, LaTeX/MathML/OMML import);
//! - `--to <format> [--from <format>] [--in file] [--out file] <text>`: one conversion, for
//!   scripts and for host add-ins that can launch a process;
//! - `--serve [port]`: the same conversions over loopback HTTP, for host add-ins that cannot
//!   (WPS loads its add-ins as web pages).

mod batch;
mod clipboard;
mod docx;
mod equation_source;
mod library;
mod numbering;
mod serve;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{
    self, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Sense,
    Stroke, Vec2, ViewportCommand,
};
use mt_core::{Font, MathStyle, Side};
use mt_edit::{Cursor, Editor, Palette, PaletteItem, category_palettes, palettes};
use mt_layout::{Box as LayoutBox, LayoutStyle, RowAnchor, layout, layout_with_anchors};
use mt_render::metrics::{FaceMetrics, MATH_FONT};
use mt_render::{RenderOptions, image_bounds, render as render_image};
use mt_style_preset::StylePreset;

const MATH_FAMILY: &str = "math";

/// System faces that can supply the CJK glyphs of the interface labels, best first.
///
/// The list spans the three desktop platforms; when none of the paths exists (an unusual
/// Linux setup), fontconfig is asked for a Chinese face before giving up.
const UI_FONT_CANDIDATES: [&str; 11] = [
    // Windows
    r"C:\Windows\Fonts\simhei.ttf",
    r"C:\Windows\Fonts\msyh.ttc",
    r"C:\Windows\Fonts\simsun.ttc",
    r"C:\Windows\Fonts\Deng.ttf",
    // Linux, in coverage order
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Medium.ttc",
    "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/arphic/uming.ttc",
    // macOS
    "/System/Library/Fonts/PingFang.ttc",
];

/// Input and output formats the command line converts between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Latex,
    MathMl,
    Omml,
    Mtef,
    Svg,
    Png,
    Eps,
}

impl Format {
    fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "latex" | "tex" => Some(Format::Latex),
            "mathml" | "mml" => Some(Format::MathMl),
            "omml" | "omath" => Some(Format::Omml),
            "mtef" | "eqn" => Some(Format::Mtef),
            "svg" => Some(Format::Svg),
            "png" => Some(Format::Png),
            "eps" => Some(Format::Eps),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Format::Latex => "latex",
            Format::MathMl => "mathml",
            Format::Omml => "omml",
            Format::Mtef => "mtef",
            Format::Svg => "svg",
            Format::Png => "png",
            Format::Eps => "eps",
        }
    }

    /// Whether the format's bytes are not text, so a text clipboard cannot carry it.
    fn is_binary(self) -> bool {
        matches!(self, Format::Mtef | Format::Png)
    }
}

/// What the command line was asked to do.
struct Job {
    from: Option<Format>,
    to: Format,
    input: Option<String>,
    input_file: Option<std::path::PathBuf>,
    out: Option<std::path::PathBuf>,
    size: f64,
    /// Device pixels per point when rasterising.
    scale: f64,
}

/// Smallest and largest layout size, in points, accepted by the command line and the HTTP API.
pub(crate) const MIN_SIZE: f64 = 4.0;
pub(crate) const MAX_SIZE: f64 = 200.0;

/// Smallest and largest device-pixel scale accepted by the command line and the HTTP API.
pub(crate) const MIN_SCALE: f64 = 1.0;
pub(crate) const MAX_SCALE: f64 = 16.0;

/// Reject sizes that are not finite or outside [`MIN_SIZE`]..=[`MAX_SIZE`].
///
/// A layout size is turned into a device buffer directly, so an unbounded value such as
/// `9999999` would ask for an impossible allocation and abort the process.
pub(crate) fn validate_size(size: f64) -> Result<f64, String> {
    if size.is_finite() && (MIN_SIZE..=MAX_SIZE).contains(&size) {
        Ok(size)
    } else {
        Err(format!(
            "size must be between {MIN_SIZE} and {MAX_SIZE} points"
        ))
    }
}

/// Reject scales that are not finite or outside [`MIN_SCALE`]..=[`MAX_SCALE`].
pub(crate) fn validate_scale(scale: f64) -> Result<f64, String> {
    if scale.is_finite() && (MIN_SCALE..=MAX_SCALE).contains(&scale) {
        Ok(scale)
    } else {
        Err(format!("scale must be between {MIN_SCALE} and {MAX_SCALE}"))
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--serve") {
        let port = args
            .get(1)
            .and_then(|value| value.parse().ok())
            .unwrap_or(8760);
        if let Err(error) = serve::serve(port) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("batch-convert") {
        let code = match batch::run(&args[1..]) {
            Ok(code) => code,
            Err(message) => {
                eprintln!("{message}");
                2
            }
        };
        std::process::exit(code);
    }
    if args.first().map(String::as_str) == Some("number") {
        let code = match numbering::run_number(&args[1..]) {
            Ok(code) => code,
            Err(message) => {
                eprintln!("{message}");
                2
            }
        };
        std::process::exit(code);
    }
    if args.first().map(String::as_str) == Some("crossref") {
        let code = match numbering::run_crossref(&args[1..]) {
            Ok(code) => code,
            Err(message) => {
                eprintln!("{message}");
                2
            }
        };
        std::process::exit(code);
    }
    if args.first().map(String::as_str) == Some("docx") {
        let code = match docx::run(&args[1..]) {
            Ok(code) => code,
            Err(message) => {
                eprintln!("{message}");
                2
            }
        };
        std::process::exit(code);
    }
    if args.first().map(String::as_str) == Some("export-html") {
        return match export_html(&args[1..]) {
            Ok(()) => Ok(()),
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(1);
            }
        };
    }
    if args.first().map(String::as_str) == Some("clip-copy") {
        let latex = args.get(1).cloned().unwrap_or_default();
        let math = match mt_tex::parse(&latex) {
            Ok(math) => math,
            Err(error) => {
                eprintln!("公式解析失败：{}", error.message);
                std::process::exit(2);
            }
        };
        if let Err(error) = clipboard::copy(&math) {
            eprintln!("{error}");
            std::process::exit(2);
        }
        println!("已复制到剪贴板（MTEF、HTML、LaTeX、PNG）");
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("clip-paste") {
        match clipboard::paste() {
            Ok(math) => println!("{}", mt_tex::to_latex(&math)),
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("--edit") {
        let path = args
            .get(1)
            .cloned()
            .unwrap_or_else(|| "equation.tex".to_owned());
        let code = run_editor(std::path::PathBuf::from(path))?;
        std::process::exit(code);
    }
    if let Some(code) = run_cli(&args) {
        std::process::exit(code);
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "mathtype-rs",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

/// `mathtype-rs export-html <in.docx> <outdir> [--script=...] [--math=...]`: the document to a
/// web page directory, formulas as MathML unless pictures are asked for.
fn export_html(args: &[String]) -> Result<(), String> {
    let mut input: Option<std::path::PathBuf> = None;
    let mut outdir: Option<std::path::PathBuf> = None;
    let mut options = mt_html::Options::default();
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        index += 1;
        match argument {
            "--help" | "-h" => {
                println!(
                    "mathtype-rs export-html <in.docx> <outdir> [--script=none|mathjax|katex] [--math=mathml|image]"
                );
                return Ok(());
            }
            "--script" => {
                let value = read_value(args, &mut index, "--script")?;
                options.script = mt_html::Script::parse(&value)
                    .ok_or_else(|| format!("unknown --script {value}: none, mathjax, or katex"))?;
            }
            "--math" => {
                let value = read_value(args, &mut index, "--math")?;
                options.math = mt_html::MathMode::parse(&value)
                    .ok_or_else(|| format!("unknown --math {value}: mathml or image"))?;
            }
            name if let Some(value) = name.strip_prefix("--script=") => {
                options.script = mt_html::Script::parse(value)
                    .ok_or_else(|| format!("unknown --script {value}: none, mathjax, or katex"))?;
            }
            name if let Some(value) = name.strip_prefix("--math=") => {
                options.math = mt_html::MathMode::parse(value)
                    .ok_or_else(|| format!("unknown --math {value}: mathml or image"))?;
            }
            name if name.starts_with("--") => return Err(format!("unknown option {name}")),
            name if input.is_none() => input = Some(name.into()),
            name if outdir.is_none() => outdir = Some(name.into()),
            name => return Err(format!("unexpected argument {name}")),
        }
    }
    let input = input.ok_or("usage: mathtype-rs export-html <in.docx> <outdir>")?;
    let outdir = outdir.ok_or("usage: mathtype-rs export-html <in.docx> <outdir>")?;
    let bytes = std::fs::read(&input)
        .map_err(|error| format!("cannot read {}: {error}", input.display()))?;
    let document = mt_docx::Document::open(&bytes)
        .map_err(|error| format!("cannot open {}: {error}", input.display()))?;
    let page = mt_html::export_files(&document, &options, &outdir)?;
    println!("{} written", page.display());
    Ok(())
}

/// Exit code an `--edit` session reports when the user closed it and threw the changes away. The
/// bridge and the object server read it as "nothing changed" instead of as a failure; any other
/// non-zero code still means the editor broke.
const SESSION_CANCELLED_EXIT_CODE: i32 = 4;

/// Open the editor on an equation stored as text in `path`, writing it back only when the user
/// saves.
///
/// This is the hand-off used when an embedded object is opened from a document: the object server
/// writes the equation out, starts this process, and picks the result up afterwards. A session
/// whose changes the user discarded ends with [`SESSION_CANCELLED_EXIT_CODE`], so the caller
/// leaves the document alone even when an earlier save left something in the file.
fn run_editor(path: std::path::PathBuf) -> eframe::Result<i32> {
    let title = format!(
        "公式编辑器 — {}",
        path.file_name().map_or_else(
            || "equation".into(),
            |name| name.to_string_lossy().into_owned()
        )
    );
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 560.0])
            .with_title(title),
        ..Default::default()
    };
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancelled);
    eframe::run_native(
        "mathtype-rs",
        options,
        Box::new(move |cc| Ok(Box::new(App::editing(cc, path, flag)))),
    )?;
    Ok(if cancelled.load(Ordering::Relaxed) {
        SESSION_CANCELLED_EXIT_CODE
    } else {
        0
    })
}

/// Run a headless conversion when the command line asked for one. `None` starts the editor.
fn run_cli(args: &[String]) -> Option<i32> {
    if args.is_empty() {
        return None;
    }
    let job = match parse_job(args) {
        Ok(Some(job)) => job,
        Ok(None) => return Some(0),
        Err(message) => {
            eprintln!("{message}");
            return Some(2);
        }
    };
    match execute(job) {
        Ok(()) => Some(0),
        Err(message) => {
            eprintln!("{message}");
            Some(1)
        }
    }
}

fn usage() {
    println!(
        "mathtype-rs [options] [<text>]\n\
         \n\
         Formats: latex, mathml, omml, svg, png, eps\n\
         \n\
         --version        print the version and exit\n\
         --from <format>  input format; inferred from the text when omitted\n\
         --to <format>    output format (default: svg)\n\
         --in <file>      read the input from a file instead of the argument\n\
         --out <file>     write the result to a file instead of standard output\n\
         --size <points>  full size used when laying the equation out (default: 18)\n\
         --scale <factor> device pixels per point for png (default: 3)\n\
         --font-report    list the file, family, version and PostScript name of every preview face\n\
         \n\
         MATHTYPE_RS_FONT_DIR  directory holding the preview fonts. A face it lacks falls back\n\
                               to the machine for the text, sans, mono, symbol, extra, fence, CJK\n\
                               and Euclid faces, and to Latin Modern Math for the letter faces.\n\
                               The directory may hold the Euclid letter faces eumat1.ttf,\n\
                               eumat1b.ttf, eumat2.ttf, eufrak.ttf, eufrakb.ttf, the Euclid\n\
                               definitions euclid.ttf, euclidi.ttf, euclidb.ttf, euclidbi.ttf,\n\
                               eucsym.ttf, eucsymi.ttf, eucsymb.ttf, eucsymbi.ttf, euextra.ttf,\n\
                               euextrab.ttf, and times.ttf, timesi.ttf, timesbd.ttf, timesbi.ttf,\n\
                               arial.ttf, ariali.ttf, arialbd.ttf, arialbi.ttf, cour.ttf,\n\
                               symbol.ttf, mtextra.ttf, fences.ttf, simsun.ttc, simsun.ttf (CJK;\n\
                               otherwise the system's SimSun, Noto CJK, Source Han Serif,\n\
                               PingFang or Songti is used). Tiger.ttf, Symbol Tiger.ttf and\n\
                               Mt Extra Tiger.ttf replace the fences, symbol and extra faces.\n\
         \n\
         Examples:\n\
         mathtype-rs '\\frac{{a}}{{b}}' --to omml\n\
         mathtype-rs --from omml --to latex --in equation.xml\n\
         mathtype-rs batch-convert doc.docx --to omath --mode replace --json   # 文档级批量转换\n\
         mathtype-rs docx main.tex -o out.docx --preset school-thesis --bibliography refs.bib   # LaTeX 到 docx（样张版式，公式为嵌入对象）\n\
         mathtype-rs export-html doc.docx web/  # --script=mathjax|katex|none, --math=mathml|image\n\
         mathtype-rs number doc.docx --style chapter --side right   # 公式编号（--at 只编第 N 个）\n\
         mathtype-rs crossref doc.docx --to 2   # 交叉引用（--to latest 为最近一个）\n\
         mathtype-rs --serve 8760   # POST /convert?from=latex&to=omml for host add-ins"
    );
}

fn parse_job(args: &[String]) -> Result<Option<Job>, String> {
    let mut job = Job {
        from: None,
        to: Format::Svg,
        input: None,
        input_file: None,
        out: None,
        size: 18.0,
        scale: 3.0,
    };
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        index += 1;
        match argument {
            "--help" | "-h" => {
                usage();
                return Ok(None);
            }
            "--version" => {
                println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--from" => job.from = Some(read_format(args, &mut index, "--from")?),
            "--to" => job.to = read_format(args, &mut index, "--to")?,
            "--in" => job.input_file = Some(read_value(args, &mut index, "--in")?.into()),
            "--out" => job.out = Some(read_value(args, &mut index, "--out")?.into()),
            "--size" => {
                let value: f64 = read_value(args, &mut index, "--size")?
                    .parse()
                    .map_err(|_| "--size needs a number of points".to_owned())?;
                job.size = validate_size(value).map_err(|message| format!("--size {message}"))?;
            }
            "--scale" => {
                let value: f64 = read_value(args, &mut index, "--scale")?
                    .parse()
                    .map_err(|_| "--scale needs a positive number".to_owned())?;
                job.scale =
                    validate_scale(value).map_err(|message| format!("--scale {message}"))?;
            }
            "--font-report" => {
                print!("{}", mt_render::metrics::Faces::load().report());
                return Ok(None);
            }
            other if other.starts_with("--") => return Err(format!("unknown option: {other}")),
            other => job.input = Some(other.to_owned()),
        }
    }
    Ok(Some(job))
}

fn read_value(args: &[String], index: &mut usize, option: &str) -> Result<String, String> {
    let value = args
        .get(*index)
        .cloned()
        .ok_or_else(|| format!("{option} needs a value"))?;
    *index += 1;
    Ok(value)
}

fn read_format(args: &[String], index: &mut usize, option: &str) -> Result<Format, String> {
    let name = read_value(args, index, option)?;
    Format::parse(&name).ok_or_else(|| format!("unknown format for {option}: {name}"))
}

/// Guess the format of a piece of text: markup starts with `<`, everything else is LaTeX.
fn detect_format(text: &str) -> Format {
    let trimmed = text.trim_start();
    if !trimmed.starts_with('<') {
        return Format::Latex;
    }
    if trimmed.contains("oMath") || trimmed.contains("m:r") || trimmed.contains("m:f") {
        Format::Omml
    } else {
        Format::MathMl
    }
}

/// The text the input box is holding, and the format to read it as.
///
/// A LaTeX command starts with `\` itself, so that backslash is part of the source and is
/// parsed with it. Markup has no such head, so `\<` marks it: there the `\` says the rest of
/// the line is MathML or OMML and is the only backslash dropped.
fn input_source(line: &str) -> Option<(&str, Format)> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    match line.strip_prefix('\\') {
        Some(rest) if rest.starts_with('<') => Some((rest, detect_format(rest))),
        _ => Some((line, detect_format(line))),
    }
}

/// Id of the LaTeX source box. The canvas keys ask it whether the box holds the keyboard.
fn source_input_id() -> egui::Id {
    egui::Id::new("latex-source-input")
}

/// Draw the LaTeX source box; report whether Enter or the button submitted its line.
///
/// Characters stay in the box. A submit asks for focus back, so the box is ready for the next
/// line; the caller clears the text once the commit succeeds.
fn draw_source_input(ui: &mut egui::Ui, text: &mut String) -> bool {
    let mut submitted = false;
    ui.horizontal(|ui| {
        ui.label("输入");
        let response = ui.add(
            egui::TextEdit::singleline(text)
                .id(source_input_id())
                .desired_width(520.0)
                .hint_text("输入 LaTeX；回车或“插入公式”插入到画布"),
        );
        let commit = ui.button("插入公式").clicked();
        let enter = response.lost_focus() && ui.input(|state| state.key_pressed(egui::Key::Enter));
        if commit || enter {
            response.request_focus();
            submitted = true;
        }
    });
    submitted
}

/// Whether a key event is one the canvas handles and an empty source box has no use for.
fn is_canvas_key(event: &egui::Event) -> bool {
    let egui::Event::Key {
        key,
        pressed: true,
        modifiers,
        ..
    } = event
    else {
        return false;
    };
    match key {
        egui::Key::Backspace
        | egui::Key::Delete
        | egui::Key::ArrowLeft
        | egui::Key::ArrowRight
        | egui::Key::ArrowUp
        | egui::Key::ArrowDown
        | egui::Key::Home
        | egui::Key::End => true,
        egui::Key::Z => modifiers.command,
        _ => false,
    }
}

/// Take the key events an empty source box must leave to the canvas.
///
/// A focused text edit owns the keyboard, but an empty one has nothing to edit: backspace,
/// the arrows, Home/End and undo do nothing there. Taking those events before the box sees
/// them keeps its undo history from restoring a committed line and lets the equation react.
/// Typed text stays with the box.
fn take_canvas_keys(ctx: &egui::Context, text: &str) -> Vec<egui::Event> {
    if !text.is_empty() || !ctx.memory(|memory| memory.has_focus(source_input_id())) {
        return Vec::new();
    }
    ctx.input_mut(|input| {
        let mut taken = Vec::new();
        input.events.retain(|event| {
            if is_canvas_key(event) {
                taken.push(event.clone());
                false
            } else {
                true
            }
        });
        taken
    })
}

/// Take Ctrl+S from the input, wherever the keyboard focus is; saving is the app's shortcut.
fn take_save_shortcut(ctx: &egui::Context) -> bool {
    ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::S))
}

/// Who gets the keyboard this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyboardRoute {
    /// Ctrl+S was answered for the app.
    save: bool,
    /// What is left belongs to the equation rather than to a focused text field.
    equation: bool,
}

/// Decide who gets the keyboard this frame.
///
/// Saving is answered first, so it survives a text field holding the keyboard; the equation
/// takes what is left only when no text field is editing.
fn route_keyboard(ctx: &egui::Context) -> KeyboardRoute {
    KeyboardRoute {
        save: take_save_shortcut(ctx),
        equation: !ctx.egui_wants_keyboard_input(),
    }
}

/// Apply events to the equation, reporting whether it changed.
fn apply_editor_keys(editor: &mut Editor, events: &[egui::Event]) -> bool {
    let mut changed = false;
    for event in events {
        match event {
            egui::Event::Text(text) => {
                for ch in text.chars() {
                    changed |= editor.insert_char(ch);
                }
            }
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => match key {
                egui::Key::Backspace => changed |= editor.backspace(),
                egui::Key::Delete => changed |= editor.delete(),
                egui::Key::ArrowLeft => editor.move_left(),
                egui::Key::ArrowRight => editor.move_right(),
                egui::Key::ArrowUp => editor.move_vertical(true),
                egui::Key::ArrowDown => editor.move_vertical(false),
                egui::Key::Tab => editor.tab(!modifiers.shift),
                egui::Key::Home => editor.move_line_start(),
                egui::Key::End => editor.move_line_end(),
                egui::Key::Z if modifiers.command => {
                    changed |= if modifiers.shift {
                        editor.redo()
                    } else {
                        editor.undo()
                    };
                }
                _ => {}
            },
            _ => {}
        }
    }
    changed
}

/// What committing the held line did.
enum CommitResult {
    /// The box was blank.
    Empty,
    /// The line went into the equation as this format.
    Inserted(Format),
    /// LaTeX did not parse; the line stays in the box.
    LatexError(ParseFailure),
    /// Markup did not read; the line stays in the box.
    MarkupError(String),
}

/// Commit the held line to the equation at the caret, clearing it only when it inserted.
fn commit_source(text: &mut String, editor: &mut Editor) -> CommitResult {
    let Some((source, from)) = input_source(text) else {
        return CommitResult::Empty;
    };
    if from == Format::Latex {
        return match mt_tex::parse(source) {
            Ok(math) => {
                editor.insert_node(math.body);
                text.clear();
                CommitResult::Inserted(from)
            }
            Err(error) => CommitResult::LatexError(ParseFailure {
                message: error.message.clone(),
                offset: error.offset,
            }),
        };
    }
    match read_math(source.as_bytes(), from) {
        Ok(math) => {
            editor.insert_node(math.body);
            text.clear();
            CommitResult::Inserted(from)
        }
        Err(message) => CommitResult::MarkupError(message),
    }
}

/// Read an equation from bytes, reporting parse errors with enough context to fix them.
///
/// Text formats are decoded as UTF-8; the stream format is read as-is.
pub(crate) fn read_math(bytes: &[u8], from: Format) -> Result<mt_core::Math, String> {
    match from {
        Format::Latex => {
            let text = as_text(bytes)?;
            mt_tex::parse(text)
                .map_err(|error| format!("LaTeX error at byte {}: {}", error.offset, error.message))
        }
        Format::MathMl => {
            mt_mathml::parse(as_text(bytes)?).map_err(|error| format!("MathML error: {error}"))
        }
        Format::Omml => {
            mt_omml::parse(as_text(bytes)?).map_err(|error| format!("OMML error: {error}"))
        }
        Format::Mtef => {
            mt_mtef::parse(bytes).map_err(|error| format!("equation stream error: {error}"))
        }
        Format::Svg | Format::Png | Format::Eps => {
            Err(format!("{} cannot be read as an equation", from.name()))
        }
    }
}

fn as_text(bytes: &[u8]) -> Result<&str, String> {
    std::str::from_utf8(bytes).map_err(|error| format!("input is not valid UTF-8 text: {error}"))
}

/// Largest PNG this program will allocate: 128 Mpixels, about 512 MiB of RGBA.
///
/// Without this bound a huge input times a large `?scale=` lays the equation out into a bounds
/// box whose pixel area allocates tens of gigabytes and aborts the process.
const MAX_RENDER_PIXELS: u64 = 1 << 27;

/// Refuse an image whose pixel area would exceed [`MAX_RENDER_PIXELS`].
fn check_render_pixels(width: u32, height: u32) -> Result<(), String> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_RENDER_PIXELS {
        Err(format!(
            "the equation would render as {width}x{height} pixels ({pixels} total), over the {MAX_RENDER_PIXELS}-pixel limit; lower the scale or shorten the equation"
        ))
    } else {
        Ok(())
    }
}

/// Lay the equation out under the full preset `style` and produce one of the image formats.
fn render_image_with_style(
    math: &mt_core::Math,
    to: Format,
    style: &LayoutStyle,
    scale: f64,
    foreground: [u8; 4],
) -> Result<Vec<u8>, String> {
    let metrics = FaceMetrics::load();
    let boxes = layout(math, &metrics, style);
    match to {
        Format::Svg => Ok(mt_render::render_svg(
            &boxes,
            style,
            metrics.faces(),
            &mt_render::RenderOptions {
                foreground,
                ..Default::default()
            },
        )
        .into_bytes()),
        Format::Png => {
            let options = mt_render::RenderOptions {
                scale,
                foreground,
                ..Default::default()
            };
            // The bounds decide the allocation inside `render_png`, so measure them first and
            // refuse the ones that would exhaust the address space.
            let (width, height) = mt_render::image_size(&boxes, style, metrics.faces(), &options);
            check_render_pixels(width, height)?;
            mt_render::render_png(&boxes, style, metrics.faces(), &options)
                .map_err(|error| format!("cannot rasterise: {error}"))
        }
        Format::Eps => {
            let options = mt_render::RenderOptions {
                foreground,
                ..Default::default()
            };
            Ok(mt_render::render_eps(&boxes, style, metrics.faces(), &options).into_bytes())
        }
        _ => Err(format!("{} is not an image format", to.name())),
    }
}

/// The ink of exports that have no colour setting of their own.
const BLACK_INK: [u8; 4] = [0, 0, 0, 255];

/// Write an equation out in the requested format.
fn write_math(math: &mt_core::Math, to: Format, size: f64, scale: f64) -> Result<Vec<u8>, String> {
    write_math_with_style(math, to, &LayoutStyle::display(size), scale, BLACK_INK)
}

/// Write an equation out under the full preset `style`, so exports follow the active preset.
/// `foreground` is the ink the image formats draw with.
pub(crate) fn write_math_with_style(
    math: &mt_core::Math,
    to: Format,
    style: &LayoutStyle,
    scale: f64,
    foreground: [u8; 4],
) -> Result<Vec<u8>, String> {
    Ok(match to {
        Format::Latex => mt_tex::to_latex(math).into_bytes(),
        Format::MathMl => mt_mathml::write(math).into_bytes(),
        Format::Omml => mt_omml::write(math).into_bytes(),
        Format::Mtef => mt_mtef::write(math),
        Format::Svg | Format::Png | Format::Eps => {
            render_image_with_style(math, to, style, scale, foreground)?
        }
    })
}

/// Lay the equation out and serialise it as an Enhanced Metafile, for preview pictures that
/// have to stay vector in their host.
pub(crate) fn write_emf(math: &mt_core::Math, style: &LayoutStyle) -> Vec<u8> {
    let metrics = FaceMetrics::load();
    let boxes = layout(math, &metrics, style);
    mt_render::render_emf(
        &boxes,
        style,
        metrics.faces(),
        &mt_render::RenderOptions::default(),
    )
}

/// The bytes a save writes for `math`: the format it came in, or a MathType object for an
/// equation composed here.
fn equation_save_bytes(
    math: &mt_core::Math,
    shape: &SaveShape,
    original_object: Option<&[u8]>,
) -> Vec<u8> {
    match shape {
        SaveShape::File {
            format: Format::Latex,
            ..
        } => mt_tex::to_latex(math).into_bytes(),
        SaveShape::File {
            format: Format::MathMl,
            ..
        } => mt_mathml::write(math).into_bytes(),
        SaveShape::File {
            format: Format::Omml,
            ..
        } => mt_omml::write(math).into_bytes(),
        SaveShape::File {
            format: Format::Mtef,
            compound,
            preferences,
        } => {
            let stream = mt_mtef::write_with_preferences(
                math,
                preferences
                    .as_ref()
                    .unwrap_or(&mt_mtef::default_preferences()),
            );
            if *compound {
                match original_object {
                    Some(ole) => mt_mtef::ole::write_into_ole(ole, &stream)
                        .unwrap_or_else(|_| mt_mtef::ole::create_ole(&stream).unwrap_or(stream)),
                    None => mt_mtef::ole::create_ole(&stream).unwrap_or(stream),
                }
            } else {
                stream
            }
        }
        // Images are not loadable, so this shape never occurs; a save treats them as new.
        SaveShape::File {
            format: Format::Svg | Format::Png | Format::Eps,
            ..
        }
        | SaveShape::New => {
            let stream = mt_mtef::write(math);
            mt_mtef::ole::create_ole(&stream).unwrap_or(stream)
        }
    }
}

/// How `bytes` (already known to be `format`) should be written back.
fn save_shape_of(bytes: &[u8], format: Format) -> SaveShape {
    match format {
        Format::Mtef => {
            // A real object is a compound file around the stream; both keep the stream's own
            // preferences so a save does not silently reset them.
            match mt_mtef::ole::read_from_ole(bytes) {
                Ok(Some(stream)) => SaveShape::File {
                    format: Format::Mtef,
                    compound: true,
                    preferences: mt_mtef::read(&stream)
                        .ok()
                        .map(|parsed| parsed.header.preferences),
                },
                _ => SaveShape::File {
                    format: Format::Mtef,
                    compound: false,
                    preferences: mt_mtef::read(bytes)
                        .ok()
                        .map(|parsed| parsed.header.preferences),
                },
            }
        }
        format => SaveShape::File {
            format,
            compound: false,
            preferences: None,
        },
    }
}

/// The save format's name, for the status line.
fn save_shape_name(shape: &SaveShape) -> &'static str {
    match shape {
        SaveShape::New => "MathType 公式对象",
        SaveShape::File {
            format: Format::Mtef,
            compound: true,
            ..
        } => "MathType 公式对象",
        SaveShape::File {
            format: Format::Mtef,
            ..
        } => "MathType 公式流",
        SaveShape::File {
            format: Format::Latex,
            ..
        } => "LaTeX",
        SaveShape::File {
            format: Format::MathMl,
            ..
        } => "MathML",
        SaveShape::File {
            format: Format::Omml,
            ..
        } => "OMML",
        SaveShape::File {
            format: Format::Svg | Format::Png | Format::Eps,
            ..
        } => "图片",
    }
}

fn execute(job: Job) -> Result<(), String> {
    let bytes = match (&job.input, &job.input_file) {
        (Some(text), _) => text.clone().into_bytes(),
        (None, Some(path)) => std::fs::read(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?,
        (None, None) => return Err("no input given: pass the text or use --in <file>".to_owned()),
    };
    let from = job
        .from
        .unwrap_or_else(|| detect_format(&String::from_utf8_lossy(&bytes)));
    let math = read_math(&bytes, from)?;
    let produced = write_math(&math, job.to, job.size, job.scale)?;
    match &job.out {
        Some(path) => std::fs::write(path, &produced)
            .map_err(|error| format!("cannot write {}: {error}", path.display())),
        None => {
            use std::io::Write;
            std::io::stdout()
                .write_all(&produced)
                .map_err(|error| format!("cannot write to standard output: {error}"))
        }
    }
}

struct App {
    editor: Editor,
    metrics: FaceMetrics,
    style: LayoutStyle,
    /// The presets on offer: the built-ins plus any imported from files.
    presets: Vec<StylePreset>,
    /// Which entry of `presets` the style comes from.
    preset_index: usize,
    /// Whether the style/library side panel is open; closed by default so the canvas has the room.
    show_side_panel: bool,
    /// The formula library the side panel searches and inserts from.
    library: library::Library,
    /// Name the next library save will use.
    library_name: String,
    /// Substring the library list is filtered by.
    library_query: String,
    /// Path the preset import/export buttons act on.
    preset_path: String,
    /// Path the library import/export buttons act on.
    library_path: String,
    /// Which tabbed category panel is showing.
    category: usize,
    /// Display zoom of the canvas; exports keep the preset size.
    zoom: f32,
    /// Ink colour of the equation, on the canvas and in raster exports.
    ink: Color32,
    /// Text typed into the input box and not yet committed: a LaTeX or markup line that Enter
    /// or the insert button turns into the equation at the caret. Never the equation's source.
    tex_input: String,
    status: String,
    /// LaTeX parse failure to point at inside the input box: message and byte offset.
    parse_error: Option<ParseFailure>,
    /// True while the exit-confirmation prompt is up.
    exit_prompt: bool,
    /// File the equation is read from and written back to, when opened from a document object.
    path: Option<std::path::PathBuf>,
    dirty: bool,
    /// Set when the user closed the session and chose to discard the changes; an `--edit` session
    /// reports it as its exit code so the caller leaves the document alone.
    cancelled: Arc<AtomicBool>,
    /// True while the export-web dialog is up, with its two path fields.
    web_dialog: bool,
    web_docx: String,
    web_out: String,
    /// What a save writes; see [`SaveShape`].
    save_shape: SaveShape,
    /// The compound file the equation came in, when it did, so a save rewrites around it.
    original_object: Option<Vec<u8>>,
    /// True while the save-as dialog (a new equation's first save) is up.
    save_prompt: bool,
    /// The path the save-as dialog is editing.
    save_path_input: String,
}

/// What a save writes: the format the equation came from, or — for an equation composed in
/// this editor — MathType's own object format, so every file MathType-rs produces opens in
/// MathType too.
#[derive(Clone, Debug, Default)]
enum SaveShape {
    /// Composed here: save as a MathType equation object (a compound file holding the stream).
    #[default]
    New,
    /// Loaded from a file: a save writes the same format back.
    File {
        format: Format,
        /// The stream came inside a compound file, which is rewritten around it.
        compound: bool,
        /// Preferences recovered from the stream, written back into it.
        preferences: Option<mt_mtef::Preferences>,
    },
}

/// A parse failure worth showing where it happened: the message and the byte offset.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ParseFailure {
    message: String,
    /// Byte offset into the input the failure came from.
    offset: usize,
}

/// One phase of a canvas pointer gesture, as the editor model understands it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PointerPhase {
    /// Button just went down: place the caret and start a fresh selection from there.
    Press,
    /// Button still down: extend the selection to the pointer.
    Drag,
    /// Button released without a drag: plain click.
    Click,
}

/// Font choices offered in the style panel, with their toolbar labels.
const FONT_CHOICES: [(Font, &str); 6] = [
    (Font::Italic, "变量体"),
    (Font::Upright, "正体"),
    (Font::Bold, "粗体"),
    (Font::BoldItalic, "粗斜体"),
    (Font::Script, "花体"),
    (Font::SansSerif, "无衬线"),
];

/// Size presets offered in the style panel, matching [`MathStyle`]'s four tiers.
const STYLE_CHOICES: [(MathStyle, &str); 4] = [
    (MathStyle::Full, "标准"),
    (MathStyle::Text, "文本"),
    (MathStyle::Script, "一级小"),
    (MathStyle::ScriptScript, "二级小"),
];

fn math_style_name(style: MathStyle) -> &'static str {
    STYLE_CHOICES
        .iter()
        .find(|(s, _)| *s == style)
        .map(|(_, name)| *name)
        .unwrap_or("?")
}

/// Apply a font to the selection (or record it for the next keystroke), reporting a math change.
fn apply_font_choice(editor: &mut Editor, font: Font) -> bool {
    let selected = editor.selection().is_some();
    editor.apply_font(font);
    selected
}

/// Apply a size preset to the selection (or record it for the next insertion), reporting a change.
fn apply_style_choice(editor: &mut Editor, style: MathStyle) -> bool {
    let selected = editor.selection().is_some();
    editor.apply_style(style);
    selected
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        // The canvas paints with egui's Latin Modern stack, so it keeps Latin Modern metrics even
        // though exports and host previews use the MathType letter faces.
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("bundled math font must parse");
        let presets = mt_style_preset::builtins().to_vec();
        let style = presets[0].layout_style();
        let library = library::Library::load_default().unwrap_or_else(|error| {
            let empty = library::Library {
                path: library::default_path(),
                ..Default::default()
            };
            eprintln!("公式库无法读取：{error}");
            empty
        });
        let library_path = library.path.display().to_string();
        Self {
            editor: Editor::new(),
            metrics,
            style,
            presets,
            preset_index: 0,
            show_side_panel: false,
            library,
            library_name: String::new(),
            library_query: String::new(),
            preset_path: "preset.ini".to_owned(),
            library_path,
            category: 0,
            zoom: 1.0,
            ink: cc.egui_ctx.global_style().visuals.text_color(),
            tex_input: String::new(),
            status: "在输入框键入 LaTeX 后回车插入；也可点选面板插入模板".to_owned(),
            path: None,
            dirty: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            parse_error: None,
            exit_prompt: false,
            web_dialog: false,
            web_docx: String::new(),
            web_out: String::new(),
            save_shape: SaveShape::New,
            original_object: None,
            save_prompt: false,
            save_path_input: String::new(),
        }
    }

    /// Open on the equation stored in `path`; the file is rewritten whenever the user saves.
    fn editing(
        cc: &eframe::CreationContext<'_>,
        path: std::path::PathBuf,
        cancelled: Arc<AtomicBool>,
    ) -> Self {
        let mut app = Self::new(cc);
        app.cancelled = cancelled;
        app.status = match std::fs::read(&path) {
            Ok(bytes) => {
                let format = detect_format(&String::from_utf8_lossy(&bytes));
                match read_math(&bytes, format) {
                    Ok(math) => {
                        app.save_shape = save_shape_of(&bytes, format);
                        if matches!(app.save_shape, SaveShape::File { compound: true, .. }) {
                            app.original_object = Some(bytes);
                        }
                        app.editor.set_math(math);
                        format!("已打开 {}", path.display())
                    }
                    Err(message) => format!("{} 无法解析：{message}", path.display()),
                }
            }
            Err(error) => format!("无法读取 {}：{error}", path.display()),
        };
        app.path = Some(path);
        app
    }

    /// Write the equation back where it came from; an equation composed here is saved as a
    /// MathType object, the format every other MathType user opens.
    fn save(&mut self) {
        let Some(path) = self.path.clone() else {
            if self.save_path_input.is_empty() {
                self.save_path_input = "equation.bin".to_owned();
            }
            self.save_prompt = true; // a new equation asks where its MathType object goes
            return;
        };
        let bytes = equation_save_bytes(
            self.editor.math(),
            &self.save_shape,
            self.original_object.as_deref(),
        );
        match std::fs::write(&path, &bytes) {
            Ok(()) => {
                self.dirty = false;
                self.status = format!(
                    "已保存到 {}（{}）",
                    path.display(),
                    save_shape_name(&self.save_shape)
                );
                if matches!(self.save_shape, SaveShape::File { compound: true, .. })
                    && self.original_object.is_none()
                {
                    self.original_object = Some(bytes);
                }
            }
            Err(error) => self.status = format!("保存失败：{error}"),
        }
    }

    /// Switch to `index`-th preset: the layout style is rebuilt, so canvas and exports re-typeset
    /// with the new sizes, spacing and font slots on the next frame.
    fn apply_preset(&mut self, index: usize) {
        let Some(preset) = self.presets.get(index) else {
            return;
        };
        self.preset_index = index;
        self.style = preset.layout_style();
        self.editor.set_typing_font(preset.styles.variable);
        self.status = format!(
            "已切换预设「{}」：全号 {}pt，变量 {}，公式将按新字体与字号重新排版",
            preset.name,
            preset.sizes.full,
            font_name(preset.styles.variable)
        );
    }

    /// Read a preset file into the list and switch to it.
    fn import_preset(&mut self) {
        let path = self.preset_path.trim().to_owned();
        let read = std::fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|text| mt_style_preset::parse(&text).map_err(|error| error.to_string()));
        match read {
            Ok(preset) => {
                self.status = format!("已导入预设「{}」（{}）", preset.name, path);
                self.presets.push(preset);
                self.apply_preset(self.presets.len() - 1);
            }
            Err(message) => self.status = format!("导入预设失败：{message}"),
        }
    }

    /// Write the current preset to the path the panel names.
    fn export_preset(&mut self) {
        let preset = &self.presets[self.preset_index];
        let path = std::path::PathBuf::from(self.preset_path.trim());
        match std::fs::write(&path, preset.to_text()) {
            Ok(()) => self.status = format!("已导出预设「{}」到 {}", preset.name, path.display()),
            Err(error) => self.status = format!("导出预设失败：{error}"),
        }
    }

    /// Save the current equation into the library under the name the panel names.
    fn save_to_library(&mut self) {
        let latex = mt_tex::to_latex(self.editor.math());
        self.library.add(&self.library_name, &latex);
        match self.library.save() {
            Ok(()) => {
                let name = self
                    .library
                    .entries
                    .last()
                    .expect("just added")
                    .name
                    .clone();
                self.status = format!("已保存到公式库：{name}");
                self.library_name.clear();
            }
            Err(message) => self.status = format!("公式库保存失败：{message}"),
        }
    }

    /// Load a whole library file into the panel.
    fn import_library(&mut self) {
        match library::Library::load(self.library_path.trim()) {
            Ok(loaded) => {
                self.status = format!(
                    "已导入公式库（{} 条）：{}",
                    loaded.entries.len(),
                    loaded.path.display()
                );
                self.library = loaded;
            }
            Err(error) => self.status = format!("导入公式库失败：{error}"),
        }
    }

    /// Write the library to the path the panel names.
    fn export_library(&mut self) {
        let path = std::path::PathBuf::from(self.library_path.trim());
        match self.library.save_to(&path) {
            Ok(()) => self.status = format!("公式库已另存到 {}", path.display()),
            Err(message) => self.status = format!("公式库另存失败：{message}"),
        }
    }

    /// Insert one library entry at the caret; used by the list buttons and by canvas drops.
    fn insert_entry(&mut self, entry: &library::LibraryEntry) {
        match library::insert_entry(&mut self.editor, entry) {
            Ok(()) => {
                self.dirty = true;
                self.status = format!("已插入「{}」", entry.name);
            }
            Err(message) => self.status = format!("插入「{}」失败：{message}", entry.name),
        }
    }

    /// The preset and formula-library side panel.
    fn draw_side_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("样式预设");
        let mut selected = self.preset_index;
        egui::ComboBox::from_id_salt("preset-select")
            .selected_text(&self.presets[selected].name)
            .show_ui(ui, |ui| {
                for (index, preset) in self.presets.iter().enumerate() {
                    ui.selectable_value(&mut selected, index, preset.name.clone());
                }
            });
        if selected != self.preset_index {
            self.apply_preset(selected);
        }
        ui.weak(preset_status(&self.presets[self.preset_index]));
        ui.horizontal(|ui| {
            ui.label("预设文件");
            ui.add(egui::TextEdit::singleline(&mut self.preset_path).desired_width(120.0));
        });
        ui.horizontal(|ui| {
            if ui.button("导入预设").clicked() {
                self.import_preset();
            }
            if ui.button("导出预设").clicked() {
                self.export_preset();
            }
        });

        ui.separator();
        ui.heading("公式库");
        ui.horizontal(|ui| {
            ui.label("名称");
            ui.add(egui::TextEdit::singleline(&mut self.library_name).desired_width(120.0));
            if ui.button("保存当前公式").clicked() {
                self.save_to_library();
            }
        });
        ui.horizontal(|ui| {
            ui.label("检索");
            ui.add(
                egui::TextEdit::singleline(&mut self.library_query)
                    .desired_width(120.0)
                    .hint_text("名称或内容"),
            );
        });
        let hits = self.library.search(&self.library_query);
        egui::ScrollArea::vertical().show_rows(ui, 22.0, hits.len(), |ui, range| {
            for index in &hits[range] {
                let entry = self.library.entries[*index].clone();
                ui.horizontal(|ui| {
                    let response = ui
                        .add(egui::Button::new(&entry.name).sense(egui::Sense::click_and_drag()))
                        .on_hover_text(&entry.latex);
                    if response.clicked() {
                        self.insert_entry(&entry);
                    }
                    if response.dragged() {
                        egui::DragAndDrop::set_payload(ui.ctx(), entry.clone());
                    }
                    if ui.small_button("删").clicked() {
                        self.library.remove(*index);
                        let _ = self.library.save();
                    }
                });
                ui.weak(&entry.latex);
            }
        });
        ui.horizontal(|ui| {
            ui.label("库文件");
            ui.add(egui::TextEdit::singleline(&mut self.library_path).desired_width(120.0));
        });
        ui.horizontal(|ui| {
            if ui.button("导入库").clicked() {
                self.import_library();
            }
            if ui.button("另存库").clicked() {
                self.export_library();
            }
        });
    }

    fn apply_palette_item(&mut self, item: PaletteItem) {
        self.dirty = true;
        match item {
            PaletteItem::Symbol { ch, class, font } => self.editor.insert_symbol(ch, class, font),
            PaletteItem::Template(template) => self.editor.insert_template(template),
            PaletteItem::Space(space) => self.editor.insert_space(space),
        }
    }

    /// Commit the line the input box holds, at the caret.
    ///
    /// The line is inserted where the caret is rather than replacing the equation. The format
    /// is recognised from the text itself, so a line of MathML or OMML pasted behind `\<` goes
    /// in the same way. A LaTeX command keeps its leading backslash, which is part of the
    /// source. Failures keep their byte offset so the input area can point at the offending
    /// spot, and leave the line in the box for fixing.
    fn commit_input(&mut self) {
        match commit_source(&mut self.tex_input, &mut self.editor) {
            CommitResult::Empty => {}
            CommitResult::Inserted(from) => {
                self.dirty = true;
                self.parse_error = None;
                self.status = if from == Format::Latex {
                    "已插入公式".to_owned()
                } else {
                    format!("已插入公式（按 {} 解析）", from.name())
                };
            }
            CommitResult::LatexError(failure) => {
                self.status = format!(
                    "LaTeX 解析失败：{}（第 {} 字节处）",
                    failure.message, failure.offset
                );
                self.parse_error = Some(failure);
            }
            CommitResult::MarkupError(message) => {
                self.parse_error = None;
                self.status = format!("插入失败：{message}");
            }
        }
    }

    /// The equation's bytes in `format`, following the active preset.
    ///
    /// A stream export declares the preset as its equation preferences, so a MathType reader
    /// re-typesets the equation with the same sizes and style slots.
    fn preset_bytes(&self, format: Format) -> Result<Vec<u8>, String> {
        if format == Format::Mtef {
            return Ok(mt_mtef::write_with_preferences(
                self.editor.math(),
                &mt_style_preset::to_preferences(&self.presets[self.preset_index]),
            ));
        }
        write_math_with_style(
            self.editor.math(),
            format,
            &self.style,
            3.0,
            ink_rgba(self.ink),
        )
    }

    /// Put the equation on the clipboard in one of the interchange formats.
    fn copy_as(&mut self, ctx: &egui::Context, format: Format) {
        match self.preset_bytes(format) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                ctx.copy_text(text.clone());
                self.status = format!("已复制 {}（{} 字节）", format.name(), text.len());
            }
            Err(message) => self.status = format!("复制失败：{message}"),
        }
    }

    /// Show what the input box currently holds, before it is committed to the canvas.
    ///
    /// The preview reads the same source the commit does, so the two never disagree. LaTeX that
    /// does not parse yet simply shows nothing; the status line carries the error.
    fn draw_preview(&self, ui: &mut egui::Ui) {
        let Some((source, from)) = input_source(&self.tex_input) else {
            return;
        };
        if from != Format::Latex {
            return;
        }
        let Ok(math) = mt_tex::parse(source) else {
            return;
        };
        let mut style = self.style;
        style.size = style.size.min(16.0);
        let boxes = layout(&math, &self.metrics, &style);
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), Sense::hover());
        let painter = ui.painter_at(rect);
        let origin = Pos2::new(rect.left() + 8.0, rect.center().y);
        let font_id = |size: f64| FontId::new(size as f32, FontFamily::Name(MATH_FAMILY.into()));
        draw_boxes(
            &painter,
            &boxes,
            origin,
            &self.metrics,
            ui.visuals().weak_text_color(),
            &font_id,
        );
    }

    /// Write the equation to a file in the requested image format.
    fn export(&mut self, format: Format) {
        match self.preset_bytes(format) {
            Ok(bytes) => {
                let path = format!("equation.{}", format.name());
                match std::fs::write(&path, &bytes) {
                    Ok(()) => self.status = format!("已写出 {path}（{} 字节）", bytes.len()),
                    Err(error) => self.status = format!("写出 {path} 失败：{error}"),
                }
            }
            Err(message) => self.status = format!("导出失败：{message}"),
        }
    }

    /// Apply events to the equation.
    fn apply_events(&mut self, events: &[egui::Event]) {
        self.dirty |= apply_editor_keys(&mut self.editor, events);
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let route = route_keyboard(ctx);
        if route.save {
            self.save();
        }
        // A focused text field owns the rest while it has text to edit. An empty source box
        // hands its shortcuts to the canvas through `take_canvas_keys` before it is drawn.
        if !route.equation {
            return;
        }
        let events = ctx.input(|input| input.events.clone());
        self.apply_events(&events);
    }

    /// Lay the current equation out once per frame; drawing and hit testing share the result.
    fn geometry(&self) -> (LayoutBox, Vec<RowAnchor>) {
        layout_with_anchors(self.editor.math(), &self.metrics, &self.canvas_style())
    }

    /// The layout style the canvas draws with, zoom included.
    fn canvas_style(&self) -> LayoutStyle {
        zoomed_style(&self.style, self.zoom)
    }

    /// Draw the insertion point where the caret currently sits.
    fn draw_caret(
        &self,
        painter: &egui::Painter,
        origin: Pos2,
        anchors: &[RowAnchor],
        color: Color32,
    ) {
        let cursor = self.editor.cursor();
        let Some(anchor) = anchors.iter().find(|anchor| anchor.path == cursor.path) else {
            return;
        };
        let last = anchor.offsets.len().saturating_sub(1);
        let offset = anchor.offsets[cursor.index.min(last)];
        let x = origin.x + (anchor.origin.0 + offset) as f32;
        let baseline = origin.y + anchor.origin.1 as f32;
        let size = self.canvas_style().size as f32;
        let caret = Rect::from_min_max(
            Pos2::new(x, baseline - size * 0.85),
            Pos2::new(x + 1.5, baseline + size * 0.25),
        );
        painter.rect_filled(caret, 0.0, color);
    }

    /// Cover the selected span of the caret's row with a translucent highlight rectangle.
    fn draw_selection(
        &self,
        painter: &egui::Painter,
        origin: Pos2,
        anchors: &[RowAnchor],
        color: Color32,
    ) {
        let Some((start, end)) = self.editor.selection() else {
            return;
        };
        let cursor = self.editor.cursor();
        let Some(anchor) = anchors.iter().find(|anchor| anchor.path == cursor.path) else {
            return;
        };
        let last = anchor.offsets.len().saturating_sub(1);
        let x0 = origin.x + (anchor.origin.0 + anchor.offsets[start.min(last)]) as f32;
        let x1 = origin.x + (anchor.origin.0 + anchor.offsets[end.min(last)]) as f32;
        let baseline = origin.y + anchor.origin.1 as f32;
        let size = self.canvas_style().size as f32;
        let span = Rect::from_min_max(
            Pos2::new(x0, baseline - size * 0.85),
            Pos2::new(x1, baseline + size * 0.25),
        );
        painter.rect_filled(span, 2.0, color);
    }

    /// Modal asking whether to discard unsaved changes; shown when a close was cancelled.
    /// The export-web dialog: a .docx path in, an output directory out. The editor works on one
    /// equation, so the document to export is named here rather than opened.
    fn show_web_dialog(&mut self, ctx: &egui::Context) {
        egui::Window::new("导出网页")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("把整个 Word 文档导出为网页：公式转为 MathML，图片写入 media/ 目录。");
                ui.horizontal(|ui| {
                    ui.label("文档");
                    ui.text_edit_singleline(&mut self.web_docx);
                });
                ui.horizontal(|ui| {
                    ui.label("输出目录");
                    ui.text_edit_singleline(&mut self.web_out);
                });
                ui.horizontal(|ui| {
                    if ui.button("导出").clicked() {
                        self.run_web_export();
                    }
                    if ui.button("取消").clicked() {
                        self.web_dialog = false;
                    }
                });
            });
    }

    /// Runs the export named in the dialog; the status line carries the outcome.
    fn run_web_export(&mut self) {
        let input = std::path::PathBuf::from(self.web_docx.trim());
        let outdir = self.web_out.trim().to_owned();
        let result = (|| -> Result<std::path::PathBuf, String> {
            if input.as_os_str().is_empty() {
                return Err("请先填写文档路径".to_owned());
            }
            let outdir = if outdir.is_empty() {
                input.with_extension("").to_string_lossy().into_owned() + "-web"
            } else {
                outdir
            };
            let outdir = std::path::PathBuf::from(outdir);
            let bytes = std::fs::read(&input)
                .map_err(|error| format!("无法读取 {}: {error}", input.display()))?;
            let document = mt_docx::Document::open(&bytes)
                .map_err(|error| format!("无法打开 {}: {error}", input.display()))?;
            mt_html::export_files(&document, &mt_html::Options::default(), &outdir)
        })();
        match result {
            Ok(page) => {
                self.status = format!("已导出 {}", page.display());
                self.web_dialog = false;
            }
            Err(message) => self.status = format!("导出网页失败：{message}"),
        }
    }

    /// Ask before unsaved work is lost. A hand-off session offers to save and exit, because that
    /// is what writes the equation back; discarding leaves the file as it was, which its caller
    /// reads as a cancellation.
    fn show_exit_prompt(&mut self, ctx: &egui::Context) {
        let hand_off = self.path.is_some();
        let mut save = false;
        let mut discard = false;
        egui::Window::new("未保存的修改")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("公式有未保存的修改，直接退出将丢失这些修改。");
                ui.horizontal(|ui| {
                    if hand_off && ui.button("保存并退出").clicked() {
                        save = true;
                    }
                    if ui
                        .button(if hand_off {
                            "不保存并退出"
                        } else {
                            "放弃修改并退出"
                        })
                        .clicked()
                    {
                        discard = true;
                    }
                    if ui.button("继续编辑").clicked() {
                        self.exit_prompt = false;
                    }
                });
            });
        if save {
            self.save();
            if !self.dirty {
                self.exit_prompt = false;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            // A failed save keeps the prompt up; the status bar says why.
        } else if discard {
            self.discard_changes(ctx);
        }
    }

    /// End the session with the changes thrown away: the file is not written, and an `--edit`
    /// caller is told the edit was cancelled.
    fn discard_changes(&mut self, ctx: &egui::Context) {
        self.exit_prompt = false;
        self.dirty = false;
        self.cancelled.store(true, Ordering::Relaxed);
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    /// First save of a composed equation: where its MathType object should go.
    fn show_save_prompt(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let mut do_save = false;
        egui::Window::new("保存公式（MathType 格式）")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("新公式将保存为 MathType 公式对象（.bin），可直接嵌入文档或交给 MathType 用户。");
                ui.add(
                    egui::TextEdit::singleline(&mut self.save_path_input)
                        .desired_width(420.0)
                        .hint_text("文件路径，如 /tmp/equation.bin"),
                );
                ui.horizontal(|ui| {
                    if ui.button("保存").clicked() {
                        do_save = true;
                    }
                    if ui.button("取消").clicked() {
                        close = true;
                    }
                });
            });
        if do_save && !self.save_path_input.trim().is_empty() {
            self.path = Some(std::path::PathBuf::from(self.save_path_input.trim()));
            self.save_shape = SaveShape::New;
            self.original_object = None;
            close = true;
            self.save();
        } else if do_save {
            self.status = "请填写保存路径。".to_owned();
        }
        if close {
            self.save_prompt = false;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Closing asks before unsaved work is lost, in a standalone session and in a hand-off one
        // alike. The prompt is the only way out while it is up, so another close request cannot
        // skip it.
        if ui.ctx().input(|input| input.viewport().close_requested()) && self.dirty {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            self.exit_prompt = true;
        }
        if self.exit_prompt && !self.dirty {
            // A save while the prompt was up, from Ctrl+S or the menu, answered it.
            self.exit_prompt = false;
        }
        if self.exit_prompt {
            self.show_exit_prompt(ui.ctx());
        }
        if self.save_prompt {
            self.show_save_prompt(ui.ctx());
        }
        if self.web_dialog {
            self.show_web_dialog(ui.ctx());
        }
        egui::Panel::top("toolbar").show(ui, |ui| {
            // Commands are filed the way MathType files them, so a command's place says what it
            // does: the toolbar keeps only the few that are reached for constantly, each with its
            // explanation on hover, and the status bar at the bottom says what is being typed.
            ui.horizontal_wrapped(|ui| {
                ui.menu_button("文件", |ui| {
                    if ui.button("保存").on_hover_text("写入公式文件（Ctrl+S）").clicked() {
                        self.save();
                        ui.close();
                    }
                    ui.separator();
                    for (format, label) in [
                        (Format::Svg, "导出 SVG"),
                        (Format::Png, "导出 PNG"),
                        (Format::Eps, "导出 EPS"),
                    ] {
                        if ui
                            .button(label)
                            .on_hover_text("按当前样式预设渲染成图片文件")
                            .clicked()
                        {
                            self.export(format);
                            ui.close();
                        }
                    }
                    if ui
                        .button("导出网页…")
                        .on_hover_text("把公式排成网页（MathML 或图片）")
                        .clicked()
                    {
                        self.web_dialog = true;
                        ui.close();
                    }
                });
                ui.menu_button("编辑", |ui| {
                    if ui.button("撤销 (Ctrl+Z)").clicked() {
                        self.editor.undo();
                        ui.close();
                    }
                    if ui.button("重做 (Ctrl+Shift+Z)").clicked() {
                        self.editor.redo();
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button("复制")
                        .on_hover_text("整个公式，四种格式同时进剪贴板")
                        .clicked()
                    {
                        match clipboard::payload(self.editor.math()) {
                            Ok(payload) => match clipboard::copy(self.editor.math()) {
                                Ok(()) => self.status = format!("已复制（LaTeX：{}）", payload.latex),
                                Err(message) => self.status = format!("复制失败：{message}"),
                            },
                            Err(message) => self.status = format!("复制失败：{message}"),
                        }
                        ui.close();
                    }
                    if ui
                        .button("粘贴")
                        .on_hover_text("从剪贴板按 MTEF / MathML / 文本顺序识别并替换公式")
                        .clicked()
                    {
                        match clipboard::paste() {
                            Ok(math) => {
                                self.editor.set_math(math);
                                self.dirty = true;
                                self.save_shape = SaveShape::New;
                                self.status = "已从剪贴板粘贴".to_owned();
                            }
                            Err(message) => self.status = format!("粘贴失败：{message}"),
                        }
                        ui.close();
                    }
                    ui.separator();
                    for (format, label) in [
                        (Format::Latex, "复制为 LaTeX"),
                        (Format::MathMl, "复制为 MathML"),
                        (Format::Omml, "复制为 OMML"),
                    ] {
                        if ui
                            .button(label)
                            .on_hover_text("只把这一种源码格式放进剪贴板")
                            .clicked()
                        {
                            self.copy_as(ui.ctx(), format);
                            ui.close();
                        }
                    }
                });
                ui.menu_button("视图", |ui| {
                    if ui
                        .checkbox(&mut self.show_side_panel, "样式与库")
                        .on_hover_text("右侧的样式预设与公式库面板")
                        .clicked()
                    {
                        ui.close();
                    }
                });
                ui.menu_button("样式", |ui| {
                    let shown = current_font(&self.editor);
                    for (font, name) in FONT_CHOICES {
                        if ui
                            .selectable_label(shown == font, name)
                            .on_hover_text("给选中的字母换字体；没有选区则用于下一个输入的字符")
                            .clicked()
                        {
                            self.dirty |= apply_font_choice(&mut self.editor, font);
                            ui.close();
                        }
                    }
                });
                ui.menu_button("大小", |ui| {
                    let shown = self.editor.typing_style();
                    for (style, name) in STYLE_CHOICES {
                        if ui
                            .selectable_label(shown == Some(style), name)
                            .on_hover_text("公式的显示尺寸档：标准 / 文本 / 一级脚本 / 二级脚本")
                            .clicked()
                        {
                            self.dirty |= apply_style_choice(&mut self.editor, style);
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.add(
                        egui::Slider::new(&mut self.style.size, 8.0..=48.0)
                            .text("显示字号")
                            .fixed_decimals(0),
                    )
                    .on_hover_text("编辑区里公式按多少磅排版（也决定导出的字号）");
                });
                ui.menu_button("预置", |ui| {
                    let shown = self.presets[self.preset_index].name.clone();
                    let names: Vec<String> =
                        self.presets.iter().map(|preset| preset.name.clone()).collect();
                    for (index, name) in names.into_iter().enumerate() {
                        if ui
                            .selectable_label(shown == name, name)
                            .on_hover_text("整套排版参数：字号、间距、字体槽与对齐")
                            .clicked()
                        {
                            self.apply_preset(index);
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui
                        .button("导入预置…")
                        .on_hover_text(format!("从 {} 读取样式预设", self.preset_path))
                        .clicked()
                    {
                        self.import_preset();
                        ui.close();
                    }
                    if ui
                        .button("导出预置…")
                        .on_hover_text(format!("把当前预设写到 {}", self.preset_path))
                        .clicked()
                    {
                        self.export_preset();
                        ui.close();
                    }
                });
                ui.menu_button("帮助", |ui| {
                    if ui
                        .button("怎么输入")
                        .on_hover_text("直接敲字符即入公式；\\ 开头写 LaTeX，回车插入")
                        .clicked()
                    {
                        self.status =
                            "直接敲字符即入公式；\\ 开头为 LaTeX，回车或「插入公式」插到光标处"
                                .to_owned();
                        ui.close();
                    }
                    if ui
                        .button("方向键怎么走")
                        .on_hover_text("在槽位（分母、指数、括号内…）之间移动")
                        .clicked()
                    {
                        self.status =
                            "左右键在项间移动并进出槽位，上下键在同一构造的上下槽之间移动，Tab 跳到下一个槽位"
                                .to_owned();
                        ui.close();
                    }
                    if ui
                        .button("面板怎么用")
                        .on_hover_text("点面板按钮展开同类条目")
                        .clicked()
                    {
                        self.status =
                            "工具栏每个按钮是一个面板，点开就是该类的全部符号与模板，点条目即插到光标处"
                                .to_owned();
                        ui.close();
                    }
                });
                ui.separator();
                if ui
                    .button("撤销")
                    .on_hover_text("撤销上一步（Ctrl+Z）")
                    .clicked()
                {
                    self.editor.undo();
                }
                if ui
                    .button("重做")
                    .on_hover_text("重做被撤销的一步（Ctrl+Shift+Z）")
                    .clicked()
                {
                    self.editor.redo();
                }
                ui.separator();
                let shown_font = current_font(&self.editor);
                for (font, name) in FONT_CHOICES {
                    if ui
                        .selectable_label(shown_font == font, name)
                        .on_hover_text("字体：选中则改选区，否则用于下一个字符")
                        .clicked()
                    {
                        self.dirty |= apply_font_choice(&mut self.editor, font);
                    }
                }
                ui.separator();
                let shown_style = self.editor.typing_style();
                for (style, name) in STYLE_CHOICES {
                    if ui
                        .selectable_label(shown_style == Some(style), name)
                        .on_hover_text("尺寸档：标准 / 文本 / 一级脚本 / 二级脚本")
                        .clicked()
                    {
                        self.dirty |= apply_style_choice(&mut self.editor, style);
                    }
                }
                ui.separator();
                ui.add(
                    egui::Slider::new(&mut self.style.size, 8.0..=48.0)
                        .text("显示字号")
                        .fixed_decimals(0),
                )
                .on_hover_text("编辑区与导出使用的字号（磅）");
                if ui
                    .button("保存")
                    .on_hover_text("写入公式文件（Ctrl+S）")
                    .clicked()
                {
                    self.save();
                }
            });
            ui.separator();
            // Every palette keeps its entries on the toolbar: one row per palette, its name at
            // the left and its entries in reading order to the right, so a symbol is one click
            // away and never something to identify from a name. The block gets a fixed height of
            // its own and scrolls, so a short window costs the palette area rather than the
            // canvas. The cap comes from the window height, not from the space left in this
            // panel: asking the panel would feed its own height back into the next frame.
            let width = ui.available_width();
            let rows = palette_rows(palettes(), Pos2::ZERO, width, PALETTE_ROW_GAP);
            let needed = palette_rows_height(&rows);
            let height_cap = ui
                .ctx()
                .input(|state| state.viewport().inner_rect)
                .map_or(560.0, |rect| rect.height() * 0.4)
                .clamp(64.0, 360.0);
            let area_height = needed.min(height_cap);
            let mut chosen = None;
            ui.allocate_ui_with_layout(
                egui::vec2(width, area_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            chosen = draw_palette_rows(ui, &rows, &self.metrics);
                        });
                },
            );
            if let Some(item) = chosen {
                self.apply_palette_item(item);
            }
            ui.separator();
            // The tabbed panels sit under the constant ones the way MathType keeps its category
            // tabs: the strip picks the family, the row below it shows that family's entries.
            ui.horizontal_wrapped(|ui| {
                for (index, palette) in category_palettes().iter().enumerate() {
                    if ui
                        .selectable_label(self.category == index, palette.name)
                        .on_hover_text("切换分类面板")
                        .clicked()
                    {
                        self.category = index;
                    }
                }
            });
            let categories = category_palettes();
            let category = &categories[self.category.min(categories.len().saturating_sub(1))];
            let category_rows =
                palette_rows(std::slice::from_ref(category), Pos2::ZERO, width, PALETTE_ROW_GAP);
            let category_height = palette_rows_height(&category_rows);
            let mut chosen_category = None;
            ui.allocate_ui_with_layout(
                egui::vec2(width, category_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    chosen_category = draw_palette_rows(ui, &category_rows, &self.metrics);
                },
            );
            if let Some(item) = chosen_category {
                self.apply_palette_item(item);
            }
        });
        if self.show_side_panel {
            egui::Panel::right("presets")
                .resizable(true)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.draw_side_panel(ui));
                });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            // Bottom-up: the footer claims its natural height first, the canvas then takes whatever
            // is left, so neither depends on a hand-computed height.
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                // The status bar sits at the very bottom, the way MathType's does: what the next
                // keystroke will be set in, the display size, and the last thing the editor did.
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(style_status(&self.editor));
                    ui.separator();
                    ui.label(format!("显示字号 {:.0} pt", self.style.size));
                    ui.separator();
                    ui.label(&self.status);
                });
                // The bottom bar keeps the three display settings MathType keeps under the
                // canvas: the preset, the zoom, and the ink colour.
                ui.horizontal(|ui| {
                    ui.label("样式");
                    let names: Vec<String> = self
                        .presets
                        .iter()
                        .map(|preset| preset.name.clone())
                        .collect();
                    let mut pick = None;
                    egui::ComboBox::from_id_salt("bottom-preset")
                        .selected_text(names.get(self.preset_index).cloned().unwrap_or_default())
                        .show_ui(ui, |ui| {
                            for (index, name) in names.iter().enumerate() {
                                if ui
                                    .selectable_label(self.preset_index == index, name)
                                    .clicked()
                                {
                                    pick = Some(index);
                                }
                            }
                        });
                    if let Some(index) = pick {
                        self.apply_preset(index);
                    }
                    ui.separator();
                    ui.add(
                        egui::Slider::new(&mut self.zoom, 0.5..=3.0)
                            .text("缩放")
                            .fixed_decimals(2),
                    )
                    .on_hover_text("画布的显示倍率；导出的字号仍取显示字号");
                    ui.separator();
                    ui.label("颜色");
                    ui.color_edit_button_srgba(&mut self.ink)
                        .on_hover_text("公式的颜色；画布与 PNG、EPS 导出跟着变");
                });
                if let Some(failure) = &self.parse_error {
                    let marker = error_marker(&self.tex_input, failure.offset);
                    ui.monospace(
                        egui::RichText::new(marker)
                            .color(ui.visuals().error_fg_color)
                            .family(egui::FontFamily::Monospace),
                    );
                }
                // The box holds its line until it is committed, so what is typed stays visible
                // and editable. While it is empty it has nothing to edit: its shortcuts go to
                // the equation before the widget sees them.
                let keys = take_canvas_keys(ui.ctx(), &self.tex_input);
                self.apply_events(&keys);
                if draw_source_input(ui, &mut self.tex_input) {
                    self.commit_input();
                }
                self.draw_preview(ui);
                ui.separator();

                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                let painter = ui.painter_at(rect);
                painter.rect_stroke(
                    rect,
                    0.0,
                    Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
                    egui::StrokeKind::Inside,
                );
                // The ruler takes the top edge of the canvas; the equation is drawn in what is
                // left, so the two never sit on top of one another.
                let plot =
                    Rect::from_min_max(Pos2::new(rect.left(), rect.top() + RULER_HEIGHT), rect.max);
                draw_ruler(&painter, rect, ui.visuals());
                let color = self.ink;
                let (boxes, anchors) = self.geometry();
                let origin = match self.presets[self.preset_index].alignment {
                    Side::Left => Pos2::new(plot.left() + 24.0, plot.center().y),
                    Side::Center => Pos2::new(
                        plot.center().x - boxes.width() as f32 / 2.0,
                        plot.center().y,
                    ),
                    Side::Right => {
                        Pos2::new(plot.right() - 24.0 - boxes.width() as f32, plot.center().y)
                    }
                };
                let font_id =
                    |size: f64| FontId::new(size as f32, FontFamily::Name(MATH_FAMILY.into()));
                self.draw_selection(&painter, origin, &anchors, ui.visuals().selection.bg_fill);
                draw_boxes(&painter, &boxes, origin, &self.metrics, color, &font_id);
                self.draw_caret(&painter, origin, &anchors, color);

                let phase = if response.drag_started() {
                    Some(PointerPhase::Press)
                } else if response.dragged() {
                    Some(PointerPhase::Drag)
                } else if response.clicked() {
                    Some(PointerPhase::Click)
                } else {
                    None
                };
                if let Some(phase) = phase {
                    if let Some(point) = response.interact_pointer_pos() {
                        apply_pointer(&mut self.editor, &anchors, origin, point, phase);
                    }
                }
                // A library entry dragged onto the canvas inserts where it lands.
                if let Some(entry) = egui::DragAndDrop::payload::<library::LibraryEntry>(ui.ctx()) {
                    if ui.input(|state| state.pointer.any_released()) {
                        if response.hovered() {
                            self.insert_entry(&entry);
                        }
                        egui::DragAndDrop::clear_payload(ui.ctx());
                    }
                }
            });

            self.handle_keys(ui.ctx());
        });
    }
}

/// Beyond this weighted distance a point counts as blank canvas rather than a caret position,
/// so clicking far from the equation drops the selection instead of teleporting the caret.
const MAX_HIT_COST: f32 = 600.0;

/// Height of the ruler the canvas wears along its top edge.
const RULER_HEIGHT: f32 = 18.0;
/// Spaces between two minor ruler ticks, in points.
const RULER_MINOR: f32 = 10.0;
/// Minor ticks between two labelled ticks.
const RULER_MAJOR_EVERY: usize = 5;

/// The style the canvas draws with. Zoom is a display setting: exports keep the preset size.
fn zoomed_style(style: &LayoutStyle, zoom: f32) -> LayoutStyle {
    let mut zoomed = *style;
    zoomed.size = style.size * f64::from(zoom);
    zoomed
}

/// Tick offsets across a ruler `width` points wide, paired with whether the tick carries a label.
fn ruler_ticks(width: f32) -> Vec<(f32, bool)> {
    let count = (width / RULER_MINOR).floor().max(0.0) as usize;
    (0..=count)
        .map(|index| (index as f32 * RULER_MINOR, index % RULER_MAJOR_EVERY == 0))
        .collect()
}

/// The renderer takes straight RGBA.
fn ink_rgba(color: Color32) -> [u8; 4] {
    color.to_srgba_unmultiplied()
}

/// Draw the horizontal ruler along the top of the canvas, marked in points.
fn draw_ruler(painter: &egui::Painter, rect: Rect, visuals: &egui::Visuals) {
    let band = Rect::from_min_size(rect.min, egui::vec2(rect.width(), RULER_HEIGHT));
    painter.rect_filled(band, 0.0, visuals.faint_bg_color);
    let ink = visuals.weak_text_color();
    let stroke = Stroke::new(1.0, ink);
    for (offset, major) in ruler_ticks(rect.width() - 8.0) {
        let x = rect.left() + 4.0 + offset;
        let length = if major { 8.0 } else { 4.0 };
        painter.line_segment(
            [
                Pos2::new(x, band.bottom() - length),
                Pos2::new(x, band.bottom() - 1.0),
            ],
            stroke,
        );
        if major {
            painter.text(
                Pos2::new(x + 2.0, band.top() + 1.0),
                Align2::LEFT_TOP,
                format!("{offset:.0}"),
                FontId::new(9.0, FontFamily::Proportional),
                ink,
            );
        }
    }
}

/// One palette entry drawn inside `cell`: a symbol draws its own glyph, a template is laid out
/// with its empty slots and scaled down to fit, and an explicit space keeps its name.
fn draw_palette_item(
    painter: &egui::Painter,
    cell: egui::Rect,
    item: PaletteItem,
    metrics: &FaceMetrics,
    color: egui::Color32,
) {
    let center = cell.center();
    let math_font = |size: f64| FontId::new(size as f32, FontFamily::Name(MATH_FAMILY.into()));
    match item {
        PaletteItem::Symbol { ch, .. } => {
            let size = f64::from(cell.height()) * 0.62;
            painter.text(center, Align2::CENTER_CENTER, ch, math_font(size), color);
        }
        PaletteItem::Template(template) => {
            let math = mt_core::Math::new(template.build().0);
            // A template is laid out once at a probe size and then again at the size that makes
            // it fit the cell, so narrow cells get a smaller preview instead of a clipped one.
            let probe_size = 12.0;
            let probe = layout(&math, metrics, &LayoutStyle::display(probe_size));
            let ink_width = probe.width().max(0.01);
            let ink_height = (probe.height() + probe.depth()).max(0.01);
            let room = egui::vec2(cell.width() - 4.0, cell.height() - 4.0);
            let scale = f64::min(
                f64::from(room.x) / ink_width,
                f64::from(room.y) / ink_height,
            );
            let size = (probe_size * scale).clamp(3.0, 64.0);
            let boxes = layout(&math, metrics, &LayoutStyle::display(size));
            let origin = Pos2::new(
                center.x - boxes.width() as f32 / 2.0,
                center.y + ((boxes.height() - boxes.depth()) / 2.0) as f32,
            );
            draw_boxes(painter, &boxes, origin, metrics, color, &math_font);
        }
        PaletteItem::Space(_) => {
            painter.text(
                center,
                Align2::CENTER_CENTER,
                item.label(),
                FontId::new(11.0, FontFamily::Proportional),
                color,
            );
        }
    }
}

/// Size of one entry cell in the always-visible palette rows.
const PALETTE_CELL: egui::Vec2 = egui::Vec2::new(36.0, 30.0);
/// Space entries carry a name instead of a glyph, so their cell is wider.
const PALETTE_SPACE_CELL: egui::Vec2 = egui::Vec2::new(72.0, 30.0);
/// Gap between neighbouring entries of one palette.
const PALETTE_GAP: f32 = 3.0;
/// Extra gap that keeps the groups of a palette apart from one another.
const PALETTE_GROUP_GAP: f32 = 14.0;
/// Gap between one palette row and the next.
const PALETTE_ROW_GAP: f32 = 4.0;
/// Room the palette's name takes at the left of its row.
const PALETTE_NAME_WIDTH: f32 = 126.0;

/// One always-visible palette row: the palette's name, its entry cells, and the height it takes.
struct PaletteRow {
    name: &'static str,
    top: f32,
    height: f32,
    cells: Vec<(PaletteItem, egui::Rect)>,
}

/// The cell one entry is drawn in.
fn palette_cell_size(item: PaletteItem) -> egui::Vec2 {
    match item {
        PaletteItem::Space(_) => PALETTE_SPACE_CELL,
        _ => PALETTE_CELL,
    }
}

/// Height the rows take together, from the top of the first row to the bottom of the lowest.
fn palette_rows_height(rows: &[PaletteRow]) -> f32 {
    let top = rows.first().map_or(0.0, |row| row.top);
    rows.iter()
        .map(|row| row.top + row.height)
        .fold(top, f32::max)
        - top
}

/// Lay the palettes out as rows stacked down from `origin.y`. Each row keeps the palette's name
/// at the left and flows its entries, column by column, to the right of the name, wrapping at
/// the available width. Wrapping happens between entries, so a row can be several lines tall.
fn palette_rows(palettes: &[Palette], origin: Pos2, width: f32, row_gap: f32) -> Vec<PaletteRow> {
    let left = origin.x + PALETTE_NAME_WIDTH;
    let right = origin.x + width;
    let mut top = origin.y;
    let mut rows = Vec::new();
    for palette in palettes {
        let mut cells = Vec::new();
        let mut x = left;
        let mut y = top;
        let mut line_height = 0.0f32;
        let mut line_start = true;
        for (column_index, column) in palette.columns.iter().enumerate() {
            for (item_index, item) in column.iter().enumerate() {
                let size = palette_cell_size(*item);
                let mut gap = if line_start {
                    0.0
                } else if item_index == 0 && column_index > 0 {
                    PALETTE_GROUP_GAP
                } else {
                    PALETTE_GAP
                };
                if !line_start && x + gap + size.x > right {
                    y += line_height + PALETTE_GAP;
                    x = left;
                    line_height = 0.0;
                    gap = 0.0;
                }
                let rect = egui::Rect::from_min_size(Pos2::new(x + gap, y), size);
                cells.push((*item, rect));
                x = rect.right();
                line_start = false;
                line_height = line_height.max(size.y);
            }
        }
        let height = (y + line_height - top).max(PALETTE_CELL.y);
        rows.push(PaletteRow {
            name: palette.name,
            top,
            height,
            cells,
        });
        top += height + row_gap;
    }
    rows
}

/// Draw the palette rows into the current toolbar and report the entry a click landed on.
/// Rows carry coordinates relative to the block's top left corner.
fn draw_palette_rows(
    ui: &mut egui::Ui,
    rows: &[PaletteRow],
    metrics: &FaceMetrics,
) -> Option<PaletteItem> {
    let origin = ui.cursor().min;
    let offset = origin.to_vec2();
    let content_width = rows
        .iter()
        .flat_map(|row| row.cells.iter())
        .map(|(_, rect)| rect.right())
        .fold(ui.available_width(), f32::max);
    let content_height = palette_rows_height(rows);
    ui.allocate_exact_size(egui::vec2(content_width, content_height), Sense::hover());
    let theme = ui.visuals().clone();
    let mut chosen = None;
    for (row_index, row) in rows.iter().enumerate() {
        let band = egui::Rect::from_min_size(
            Pos2::new(origin.x, origin.y + row.top),
            egui::vec2(content_width, row.height),
        );
        ui.painter().rect_filled(band, 3.0, theme.faint_bg_color);
        ui.painter().text(
            Pos2::new(band.left() + 6.0, band.top() + 6.0),
            Align2::LEFT_TOP,
            row.name,
            FontId::new(11.0, FontFamily::Proportional),
            theme.text_color(),
        );
        for (cell_index, (item, rect)) in row.cells.iter().enumerate() {
            let rect = rect.translate(offset);
            let response = ui.interact(
                rect,
                ui.id().with(("palette-cell", row_index, cell_index)),
                Sense::click(),
            );
            let visuals = ui.style().interact(&response);
            ui.painter().rect_filled(rect, 2.0, visuals.weak_bg_fill);
            let painter = ui.painter().with_clip_rect(rect.shrink(1.0));
            draw_palette_item(
                &painter,
                rect.shrink(2.0),
                *item,
                metrics,
                visuals.text_color(),
            );
            if response.clicked() {
                chosen = Some(*item);
            }
            response.on_hover_text(item.label());
        }
    }
    chosen
}

/// Nearest insertion position to `point`, weighted so that staying on the caret's own line wins
/// over a slightly smaller horizontal distance on a line further away.
fn caret_at(anchors: &[RowAnchor], origin: Pos2, point: Pos2) -> Option<Cursor> {
    let mut best: Option<(f32, Cursor)> = None;
    for anchor in anchors {
        let baseline = origin.y + anchor.origin.1 as f32;
        for (index, offset) in anchor.offsets.iter().enumerate() {
            let x = origin.x + (anchor.origin.0 + offset) as f32;
            let cost = (point.x - x).abs() + (point.y - baseline).abs() * 8.0;
            if cost <= MAX_HIT_COST && best.as_ref().is_none_or(|(best_cost, _)| cost < *best_cost)
            {
                best = Some((
                    cost,
                    Cursor {
                        path: anchor.path.clone(),
                        index,
                    },
                ));
            }
        }
    }
    best.map(|(_, cursor)| cursor)
}

/// Feed one phase of a canvas pointer gesture to the editor model.
///
/// A press re-anchors the selection where it lands; a drag extends it to the pointer; a plain
/// click just moves the caret. A miss (blank canvas) never moves the caret — it only drops the
/// selection. Returns whether the gesture is still in progress (press or drag).
fn apply_pointer(
    editor: &mut Editor,
    anchors: &[RowAnchor],
    origin: Pos2,
    point: Pos2,
    phase: PointerPhase,
) -> bool {
    match phase {
        PointerPhase::Press => {
            match caret_at(anchors, origin, point) {
                Some(target) => {
                    editor.set_cursor(target.clone());
                    editor.select_to(target);
                }
                None => editor.clear_selection(),
            }
            true
        }
        PointerPhase::Drag => {
            if let Some(target) = caret_at(anchors, origin, point) {
                editor.extend_to(target);
            }
            true
        }
        PointerPhase::Click => {
            match caret_at(anchors, origin, point) {
                Some(target) => editor.set_cursor(target),
                None => editor.clear_selection(),
            }
            false
        }
    }
}

/// The failing line of `text` with a caret under byte `offset`, for the status area.
fn error_marker(text: &str, offset: usize) -> String {
    let mut consumed = 0;
    for line in text.lines() {
        let end = consumed + line.len();
        if offset <= end {
            let column = text[consumed..offset.min(end)].chars().count();
            return format!("{line}\n{:<width$}^", "", width = column);
        }
        consumed = end + 1;
    }
    text.to_owned()
}

/// Explicit font of a node, when it carries one.
fn node_font(node: &mt_core::Node) -> Option<Font> {
    match node {
        mt_core::Node::Char(char) => Some(char.font),
        mt_core::Node::Styled(styled) => styled.font,
        _ => None,
    }
}

/// Font the style panel should highlight: the first selected node's when a selection exists,
/// otherwise the font the next keystroke will use.
fn current_font(editor: &Editor) -> Font {
    if let Some((start, _)) = editor.selection() {
        if let Some(mt_core::Node::Row(row)) = editor.math().node_at(&editor.cursor().path) {
            if let Some(font) = row.get(start).and_then(node_font) {
                return font;
            }
        }
    }
    editor.typing_font()
}

fn font_name(font: Font) -> &'static str {
    FONT_CHOICES
        .iter()
        .find(|(f, _)| *f == font)
        .map(|(_, name)| *name)
        .unwrap_or("其他字体")
}

/// One-line style state for the status area: what a style command will act on.
fn style_status(editor: &Editor) -> String {
    let scope = if editor.selection().is_some() {
        "选区"
    } else {
        "输入"
    };
    let style = editor.typing_style().map(math_style_name).unwrap_or("继承");
    format!(
        "{scope}样式：字体 {}，字号 {style}",
        font_name(current_font(editor))
    )
}

/// One-line preset summary for the side panel.
fn preset_status(preset: &StylePreset) -> String {
    let alignment = match preset.alignment {
        Side::Left => "左对齐",
        Side::Center => "居中",
        Side::Right => "右对齐",
    };
    format!(
        "全号 {}pt · 脚本 {}pt / {}pt · 变量 {} · {}",
        preset.sizes.full,
        preset.sizes.script,
        preset.sizes.script_script,
        font_name(preset.styles.variable),
        alignment
    )
}

/// Register the math face, plus a system face for the CJK interface labels when one loads.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        MATH_FAMILY.to_owned(),
        Arc::new(FontData::from_static(MATH_FONT)),
    );
    fonts
        .families
        .entry(FontFamily::Name(MATH_FAMILY.into()))
        .or_default()
        .push(MATH_FAMILY.to_owned());

    for candidate in UI_FONT_CANDIDATES {
        let Ok(bytes) = std::fs::read(candidate) else {
            continue;
        };
        // Only hand egui font data we know it can parse; a bad face would take the whole UI down.
        if ttf_parser::Face::parse(&bytes, 0).is_err() {
            continue;
        }
        fonts
            .font_data
            .insert("ui-cjk".to_owned(), Arc::new(FontData::from_owned(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("ui-cjk".to_owned());
        }
        ctx.set_fonts(fonts);
        return;
    }
    if let Some(bytes) = cjk_face_from_fontconfig() {
        fonts
            .font_data
            .insert("ui-cjk".to_owned(), Arc::new(FontData::from_owned(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("ui-cjk".to_owned());
        }
    } else {
        eprintln!("warning: no CJK face found; the interface labels may show as boxes");
    }
    ctx.set_fonts(fonts);
}

/// The best Chinese face fontconfig can name, read into memory.
#[cfg(unix)]
fn cjk_face_from_fontconfig() -> Option<Vec<u8>> {
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", ":lang=zh"])
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if path.is_empty() {
        return None;
    }
    std::fs::read(&path).ok()
}

/// Windows and macOS have their CJK faces on fixed paths, covered by the candidate list.
#[cfg(not(unix))]
fn cjk_face_from_fontconfig() -> Option<Vec<u8>> {
    None
}

/// Paint every leaf of a laid-out equation. Coordinates are absolute in points, `y` downwards
/// from the equation's baseline.
fn draw_boxes(
    painter: &egui::Painter,
    node: &LayoutBox,
    origin: Pos2,
    metrics: &FaceMetrics,
    color: Color32,
    font_id: &dyn Fn(f64) -> FontId,
) {
    match node {
        LayoutBox::HBox { items, .. } | LayoutBox::VBox { items, .. } => {
            for item in items {
                draw_boxes(painter, item, origin, metrics, color, font_id);
            }
        }
        LayoutBox::Glyph {
            ch,
            font,
            x,
            y,
            size,
            yscale,
            xscale,
            variant,
        } => {
            if *yscale == 1.0 && *xscale == 1.0 && *variant == 0 {
                let position =
                    origin + Vec2::new(*x as f32, (*y - metrics.ascender() * *size) as f32);
                // The canvas font stack is Latin Modern only; exports take the face from `font`.
                let _ = font;
                painter.text(position, Align2::LEFT_TOP, ch, font_id(*size), color);
            } else {
                draw_grown_glyph(
                    painter, *ch, *font, *x, *y, *size, *yscale, *xscale, *variant, metrics, color,
                    origin,
                );
            }
        }
        // The canvas loads the main face only, so layout never assembles a delimiter from Fences
        // pieces here. The arm stays because the box enum is shared with the export backends.
        LayoutBox::FenceGlyph { .. } => {}
        LayoutBox::Stroke { points, thickness } => {
            draw_strokes(painter, points, *thickness, color, origin);
        }
        LayoutBox::Rule {
            x,
            y,
            width,
            height,
            depth,
            dashed,
        } => {
            let top = origin + Vec2::new(*x as f32, (*y - *height) as f32);
            let bottom = origin + Vec2::new((*x + *width) as f32, (*y + *depth) as f32);
            let rect = Rect::from_min_max(top, bottom);
            if *dashed {
                // An empty argument slot: outline it so the author sees where input goes.
                let stroke = Stroke::new(1.0, color.gamma_multiply(0.35));
                dashed_rect(painter, rect, stroke);
            } else {
                painter.rect_filled(rect, 0.0, color);
            }
        }
        LayoutBox::Kern { .. } => {}
    }
}

/// Paint one glyph that grew past its base shape.
///
/// The canvas font stack cannot ask for an OpenType MATH size variant, and drawing the base
/// shape at a larger size would fatten its strokes. Render the one glyph through `mt-render`,
/// which draws either the chosen variant or the vertical stretch, and keep the texture in the
/// egui context so a frame only uploads it once.
#[allow(clippy::too_many_arguments)]
fn draw_grown_glyph(
    painter: &egui::Painter,
    ch: char,
    font: Font,
    x: f64,
    y: f64,
    size: f64,
    yscale: f64,
    xscale: f64,
    variant: u16,
    metrics: &FaceMetrics,
    color: Color32,
    origin: Pos2,
) {
    let scale = f64::from(painter.ctx().pixels_per_point());
    let key = egui::Id::new((
        "grown-glyph",
        ch,
        font as u8,
        variant,
        (size * 100.0).round() as i64,
        (yscale * 1000.0).round() as i64,
        (xscale * 1000.0).round() as i64,
        color.to_array(),
        (scale * 100.0).round() as i64,
    ));
    let leaf = LayoutBox::HBox {
        items: vec![LayoutBox::Glyph {
            ch,
            font,
            x: 0.0,
            y: 0.0,
            size,
            yscale,
            xscale,
            variant,
        }],
        width: 0.0,
        height: 0.0,
        depth: 0.0,
    };
    draw_rendered_box(
        painter,
        leaf,
        size,
        format!("grown-glyph-{ch:?}-{variant}"),
        key,
        (x, y),
        metrics,
        color,
        origin,
    );
}

/// Draw the stroked polyline a tall angle bracket is drawn with, one quad per segment.
fn draw_strokes(
    painter: &egui::Painter,
    points: &[[f64; 2]],
    thickness: f64,
    color: Color32,
    origin: Pos2,
) {
    let half = (thickness / 2.0) as f32;
    for pair in points.windows(2) {
        let start = origin + Vec2::new(pair[0][0] as f32, pair[0][1] as f32);
        let end = origin + Vec2::new(pair[1][0] as f32, pair[1][1] as f32);
        let along = end - start;
        let length = along.length();
        if length <= 0.0 {
            continue;
        }
        let unit = along / length * half;
        let normal = Vec2::new(-along.y, along.x) / length * half;
        painter.add(egui::Shape::convex_polygon(
            vec![
                start - unit + normal,
                end + unit + normal,
                end + unit - normal,
                start - unit - normal,
            ],
            color,
            egui::Stroke::NONE,
        ));
    }
}

/// Draw one leaf box by rasterizing it with the vector renderer and caching the texture.
#[allow(clippy::too_many_arguments)]
fn draw_rendered_box(
    painter: &egui::Painter,
    leaf: LayoutBox,
    size: f64,
    name: String,
    key: egui::Id,
    at: (f64, f64),
    metrics: &FaceMetrics,
    color: Color32,
    origin: Pos2,
) {
    let scale = f64::from(painter.ctx().pixels_per_point());
    let cached = painter
        .ctx()
        .data_mut(|data| data.get_temp::<(egui::TextureHandle, (f64, f64, f64, f64))>(key));
    let (texture, bounds) = match cached {
        Some(entry) => entry,
        None => {
            let style = LayoutStyle::display(size);
            let options = RenderOptions {
                scale,
                vertical_padding_em: 0.0,
                horizontal_padding_em: 0.0,
                foreground: color.to_srgba_unmultiplied(),
                background: None,
            };
            let bounds = image_bounds(&leaf, &style, metrics.faces(), &options);
            let image = render_image(&leaf, &style, metrics.faces(), &options);
            let color_image = egui::ColorImage::from_rgba_unmultiplied(
                [image.width as usize, image.height as usize],
                &image.rgba,
            );
            let texture =
                painter
                    .ctx()
                    .load_texture(name, color_image, egui::TextureOptions::LINEAR);
            painter
                .ctx()
                .data_mut(|data| data.insert_temp(key, (texture.clone(), bounds)));
            (texture, bounds)
        }
    };
    let (x0, y0, x1, y1) = bounds;
    let rect = Rect::from_min_size(
        origin + Vec2::new((at.0 + x0) as f32, (at.1 + y0) as f32),
        Vec2::new((x1 - x0) as f32, (y1 - y0) as f32),
    );
    painter.image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

fn dashed_rect(painter: &egui::Painter, rect: Rect, stroke: Stroke) {
    const DASH: f32 = 3.0;
    let mut x = rect.left();
    while x < rect.right() {
        let end = (x + DASH).min(rect.right());
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(end, rect.top())],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(x, rect.bottom()), Pos2::new(end, rect.bottom())],
            stroke,
        );
        x += DASH * 2.0;
    }
    let mut y = rect.top();
    while y < rect.bottom() {
        let end = (y + DASH).min(rect.bottom());
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.left(), end)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(rect.right(), y), Pos2::new(rect.right(), end)],
            stroke,
        );
        y += DASH * 2.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::{Math, Node};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn parse_job_applies_defaults() {
        let job = parse_job(&args(&["x"])).expect("parses").expect("is a job");
        assert_eq!(job.to, Format::Svg);
        assert_eq!(job.from, None);
        assert_eq!(job.input.as_deref(), Some("x"));
        assert_eq!(job.size, 18.0);
        assert_eq!(job.scale, 3.0);
    }

    #[test]
    fn parse_job_reads_options() {
        let job = parse_job(&args(&[
            "--from", "mtef", "--to", "latex", "--size", "24", "--scale", "2", "body",
        ]))
        .expect("parses")
        .expect("is a job");
        assert_eq!(job.from, Some(Format::Mtef));
        assert_eq!(job.to, Format::Latex);
        assert_eq!(job.size, 24.0);
        assert_eq!(job.scale, 2.0);
        assert_eq!(job.input.as_deref(), Some("body"));
    }

    #[test]
    fn help_returns_no_job() {
        assert!(parse_job(&args(&["--help"])).expect("parses").is_none());
        assert!(parse_job(&args(&["-h"])).expect("parses").is_none());
    }

    #[test]
    fn font_report_returns_no_job() {
        assert!(
            parse_job(&args(&["--font-report"]))
                .expect("parses")
                .is_none()
        );
    }

    #[test]
    fn parse_job_rejects_bad_arguments() {
        assert!(parse_job(&args(&["--nope"])).is_err());
        assert!(parse_job(&args(&["--from", "bogus", "x"])).is_err());
        assert!(parse_job(&args(&["--size"])).is_err());
        assert!(parse_job(&args(&["--size", "abc"])).is_err());
        assert!(parse_job(&args(&["--scale", "abc"])).is_err());
    }

    #[test]
    fn parse_job_rejects_out_of_range_size_and_scale() {
        assert!(parse_job(&args(&["--size", "9999999", "x"])).is_err());
        assert!(parse_job(&args(&["--size", "0", "x"])).is_err());
        assert!(parse_job(&args(&["--scale", "0", "x"])).is_err());
        assert!(parse_job(&args(&["--scale", "1000", "x"])).is_err());
    }

    #[test]
    fn validate_size_accepts_the_ends_of_the_range() {
        assert_eq!(validate_size(MIN_SIZE).unwrap(), MIN_SIZE);
        assert_eq!(validate_size(MAX_SIZE).unwrap(), MAX_SIZE);
        assert!(validate_size(f64::NAN).is_err());
        assert!(validate_size(f64::INFINITY).is_err());
    }

    #[test]
    fn validate_scale_accepts_the_ends_of_the_range() {
        assert_eq!(validate_scale(MIN_SCALE).unwrap(), MIN_SCALE);
        assert_eq!(validate_scale(MAX_SCALE).unwrap(), MAX_SCALE);
        assert!(validate_scale(f64::NAN).is_err());
        assert!(validate_scale(f64::INFINITY).is_err());
    }

    #[test]
    fn the_pixel_guard_refuses_only_oversized_images() {
        // An ordinary screen-sized image is fine.
        assert!(check_render_pixels(1920, 1080).is_ok());
        // Just at the limit is fine; one pixel more is not.
        let side = (MAX_RENDER_PIXELS as f64).sqrt() as u32;
        assert!(check_render_pixels(side, side).is_ok());
        assert!(check_render_pixels(side + 1, side + 1).is_err());
        let error = check_render_pixels(u32::MAX, u32::MAX).unwrap_err();
        assert!(error.contains("pixel"), "{error}");
    }

    #[test]
    fn an_equation_too_large_to_rasterise_is_refused_not_crashed() {
        // A very wide equation at the largest size and scale would once have been laid out into
        // a bounds box and then allocated as an RGBA buffer of tens of gigabytes, aborting the
        // process; a request this big must now come back as an error (the HTTP front end turns
        // it into a 400) instead.
        let math = Math::new(Node::row((0..200_000).map(|_| Node::variable('x'))));
        let error = write_math(&math, Format::Png, MAX_SIZE, MAX_SCALE).unwrap_err();
        assert!(error.contains("pixel limit"), "{error}");
    }

    #[test]
    fn a_small_equation_still_renders_as_png() {
        let math = Math::new(Node::variable('x'));
        let bytes = write_math(&math, Format::Png, 18.0, 3.0).expect("renders");
        assert!(!bytes.is_empty());
    }

    /// The tuple [`drag_fixture`] returns.
    type DragFixture = (Editor, Vec<RowAnchor>, Box<dyn Fn(usize) -> Pos2>);

    /// A pointer fixture: an editor on `ab+cd`, its layout anchors, and a point in item `i`'s
    /// middle (strictly closer to insertion point `i + 1` than to `i`).
    fn drag_fixture() -> DragFixture {
        let editor = Editor::from_math(mt_tex::parse("ab+cd").expect("parses"));
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let style = LayoutStyle::display(18.0);
        let (_, anchors) = layout_with_anchors(editor.math(), &metrics, &style);
        let root = anchors
            .iter()
            .find(|anchor| anchor.path == mt_core::Path::root())
            .expect("root row anchored")
            .clone();
        let point = move |item: usize| {
            let mid = (root.offsets[item] + root.offsets[item + 1]) / 2.0;
            // Nudge right of the midpoint so the nearest insertion point is unambiguous.
            let x =
                root.origin.0 + mid + (root.offsets[item + 1] - root.offsets[item]).max(2.0) * 0.1;
            Pos2::new(x as f32, root.origin.1 as f32)
        };
        (editor, anchors, Box::new(point))
    }

    #[test]
    fn drag_press_then_move_grows_the_selection() {
        let (mut editor, anchors, point) = drag_fixture();
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(1),
            PointerPhase::Press,
        );
        assert_eq!(editor.selection(), None, "a press alone selects nothing");
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(3),
            PointerPhase::Drag,
        );
        assert_eq!(
            editor.selection(),
            Some((2, 4)),
            "drag covers items 2 and 3"
        );
    }

    #[test]
    fn clicking_blank_canvas_drops_the_selection_without_moving_the_caret() {
        let (mut editor, anchors, point) = drag_fixture();
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(1),
            PointerPhase::Press,
        );
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(3),
            PointerPhase::Drag,
        );
        assert!(editor.selection().is_some());
        let before = editor.cursor().clone();
        assert!(!apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            Pos2::new(9000.0, 9000.0),
            PointerPhase::Click
        ));
        assert_eq!(editor.selection(), None, "blank click clears the selection");
        assert_eq!(
            editor.cursor(),
            &before,
            "blank click leaves the caret alone"
        );
    }

    #[test]
    fn caret_at_reports_blank_canvas_as_a_miss() {
        let (_, anchors, point) = drag_fixture();
        assert!(caret_at(&anchors, Pos2::ZERO, point(0)).is_some());
        assert!(caret_at(&anchors, Pos2::ZERO, Pos2::new(9000.0, 9000.0)).is_none());
    }

    #[test]
    fn font_choice_applies_to_the_selection_and_reports_the_change() {
        let (mut editor, anchors, point) = drag_fixture();
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(0),
            PointerPhase::Press,
        );
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(1),
            PointerPhase::Drag,
        );
        assert_eq!(editor.selection(), Some((1, 2)));
        assert!(apply_font_choice(&mut editor, Font::Bold));
        assert_eq!(
            current_font(&editor),
            Font::Bold,
            "the panel reflects the selection"
        );
        let latex = mt_tex::to_latex(editor.math());
        assert!(latex.contains("\\mathbf"), "{latex}");
        // With no selection the same command only arms the typing font.
        editor.set_cursor(Cursor::start());
        assert!(!apply_font_choice(&mut editor, Font::Script));
        assert_eq!(editor.typing_font(), Font::Script);
        assert!(!mt_tex::to_latex(editor.math()).contains("mathcal"));
    }

    #[test]
    fn style_choice_applies_a_size_preset_to_the_selection() {
        let (mut editor, anchors, point) = drag_fixture();
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(1),
            PointerPhase::Press,
        );
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(2),
            PointerPhase::Drag,
        );
        assert!(apply_style_choice(&mut editor, MathStyle::Script));
        assert_eq!(editor.typing_style(), Some(MathStyle::Script));
        let latex = mt_tex::to_latex(editor.math());
        assert!(latex.contains("scriptstyle"), "{latex}");
    }

    #[test]
    fn style_status_names_the_font_and_scope() {
        let editor = Editor::new();
        assert!(
            style_status(&editor).contains("输入"),
            "{}",
            style_status(&editor)
        );
        assert!(
            style_status(&editor).contains("变量体"),
            "{}",
            style_status(&editor)
        );
    }

    #[test]
    fn error_marker_points_at_the_offending_byte() {
        let marker = error_marker("a + \\bad{", 8);
        let mut lines = marker.lines();
        assert_eq!(lines.next(), Some("a + \\bad{"));
        assert_eq!(lines.next(), Some("        ^"), "caret sits under byte 8");
        // Offsets on later lines indent the caret accordingly.
        let marker = error_marker("x + y\n\\sqrt{", 8);
        assert_eq!(
            marker.lines().nth(1),
            Some("  ^"),
            "byte 8 is column 2 of line 2"
        );
    }

    #[test]
    fn a_command_at_the_head_of_the_input_keeps_its_backslash() {
        let (source, format) = input_source(r"\frac{a}{b}").expect("a held line has a source");
        assert_eq!(source, r"\frac{a}{b}");
        assert_eq!(format, Format::Latex);
        let math = mt_tex::parse(source).expect("parses");
        assert!(
            matches!(&math.body, Node::Row(row) if row.iter().any(|node| matches!(node, Node::Frac(_)))),
            "a fraction, not six letters: {:?}",
            math.body
        );
    }

    #[test]
    fn commands_other_than_frac_keep_their_backslash_too() {
        for line in [r"\sqrt{x}", r"\alpha", r"\sum x"] {
            let (source, format) = input_source(line).expect("a held line has a source");
            assert_eq!(source, line);
            assert_eq!(format, Format::Latex);
            assert!(mt_tex::parse(source).is_ok(), "{line} parses");
        }
    }

    #[test]
    fn a_backslash_before_the_angle_bracket_only_marks_markup() {
        let (source, format) = input_source(r"\<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>")
            .expect("a held line has a source");
        assert_eq!(source, "<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>");
        assert_eq!(format, Format::MathMl);
        assert!(read_math(source.as_bytes(), format).is_ok(), "MathML reads");
        let (source, format) = input_source(r"\<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>")
            .expect("a held line has a source");
        assert_eq!(source, "<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>");
        assert_eq!(format, Format::Omml);
        assert!(read_math(source.as_bytes(), format).is_ok(), "OMML reads");
    }

    #[test]
    fn a_blank_input_holds_no_source() {
        assert!(input_source("   ").is_none());
    }

    /// Run the source box for one frame with the given events, reporting whether it submitted.
    fn run_source_box(
        context: &egui::Context,
        text: &mut String,
        events: Vec<egui::Event>,
    ) -> bool {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut submitted = false;
        let output = context.run_ui(input, |ui| {
            submitted = draw_source_input(ui, text);
        });
        output.drop_without_applying_deltas();
        submitted
    }

    fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn typed_characters_stay_in_the_source_box() {
        let context = egui::Context::default();
        context.memory_mut(|memory| memory.request_focus(source_input_id()));
        let mut text = String::new();
        assert!(!run_source_box(
            &context,
            &mut text,
            vec![egui::Event::Text("abc".to_owned())]
        ));
        assert_eq!(text, "abc", "the line is still in the box");
    }

    #[test]
    fn the_source_box_edits_its_own_text() {
        let context = egui::Context::default();
        context.memory_mut(|memory| memory.request_focus(source_input_id()));
        let mut text = "abc".to_owned();
        run_source_box(&context, &mut text, Vec::new());
        run_source_box(
            &context,
            &mut text,
            vec![key_event(egui::Key::Backspace, egui::Modifiers::NONE)],
        );
        assert_eq!(text, "ab", "backspace edits the line, not the equation");
        run_source_box(
            &context,
            &mut text,
            vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
        );
        assert_eq!(text, "abc", "undo restores the line");
    }

    #[test]
    fn enter_submits_and_the_box_keeps_focus() {
        let context = egui::Context::default();
        context.memory_mut(|memory| memory.request_focus(source_input_id()));
        let mut text = "x+1".to_owned();
        run_source_box(&context, &mut text, Vec::new());
        assert!(run_source_box(
            &context,
            &mut text,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)]
        ));
        let mut editor = Editor::new();
        commit_source(&mut text, &mut editor);
        assert!(text.is_empty(), "a committed line leaves the box");
        assert_eq!(mt_tex::to_latex(editor.math()), "x+1");
        run_source_box(&context, &mut text, Vec::new());
        assert!(
            context.memory(|memory| memory.has_focus(source_input_id())),
            "the box keeps the keyboard for the next line"
        );
        run_source_box(&context, &mut text, vec![egui::Event::Text("y".to_owned())]);
        assert_eq!(text, "y", "the next line lands in the box");
    }

    #[test]
    fn an_empty_box_leaves_canvas_keys_to_the_equation() {
        let context = egui::Context::default();
        context.memory_mut(|memory| memory.request_focus(source_input_id()));
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events: vec![
                key_event(egui::Key::Backspace, egui::Modifiers::NONE),
                key_event(egui::Key::ArrowRight, egui::Modifiers::NONE),
                key_event(egui::Key::Z, egui::Modifiers::COMMAND),
                egui::Event::Text("x".to_owned()),
            ],
            ..Default::default()
        };
        let mut taken = Vec::new();
        let mut left = 0;
        let output = context.run_ui(input, |ui| {
            taken = take_canvas_keys(ui.ctx(), "");
            left = ui.ctx().input(|state| state.events.len());
        });
        output.drop_without_applying_deltas();
        assert_eq!(
            taken.len(),
            3,
            "backspace, the arrows and undo are the canvas's"
        );
        assert_eq!(left, 1, "typed text stays with the box");
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.insert_char('b');
        apply_editor_keys(&mut editor, &taken);
        assert_eq!(
            mt_tex::to_latex(editor.math()),
            "ab",
            "backspace deletes b, the arrow does nothing at the end, undo puts b back"
        );
    }

    #[test]
    fn a_box_holding_text_keeps_its_shortcuts() {
        let context = egui::Context::default();
        context.memory_mut(|memory| memory.request_focus(source_input_id()));
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events: vec![key_event(egui::Key::Backspace, egui::Modifiers::NONE)],
            ..Default::default()
        };
        let mut taken = Vec::new();
        let output = context.run_ui(input, |ui| {
            taken = take_canvas_keys(ui.ctx(), "abc");
        });
        output.drop_without_applying_deltas();
        assert!(
            taken.is_empty(),
            "the line owns backspace while it has text"
        );
    }

    #[test]
    fn save_is_answered_before_a_focused_box_keeps_the_keys() {
        let context = egui::Context::default();
        context.memory_mut(|memory| memory.request_focus(source_input_id()));
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events: vec![key_event(egui::Key::S, egui::Modifiers::COMMAND)],
            ..Default::default()
        };
        let mut route = None;
        let output = context.run_ui(input, |ui| {
            let mut text = String::new();
            draw_source_input(ui, &mut text);
            route = Some(route_keyboard(ui.ctx()));
        });
        output.drop_without_applying_deltas();
        assert_eq!(
            route,
            Some(KeyboardRoute {
                save: true,
                equation: false
            }),
            "the save shortcut wins over the focused box"
        );
        assert_eq!(
            context.input(|state| state.events.len()),
            0,
            "the text field never sees Ctrl+S"
        );
    }

    #[test]
    fn the_equation_takes_keys_only_without_a_focused_text_field() {
        let context = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let mut route = None;
        let output = context.run_ui(input, |ui| {
            route = Some(route_keyboard(ui.ctx()));
        });
        output.drop_without_applying_deltas();
        assert_eq!(
            route,
            Some(KeyboardRoute {
                save: false,
                equation: true
            })
        );
    }

    #[test]
    fn a_failed_commit_keeps_the_line_and_its_offset() {
        let expected = mt_tex::parse(r"\frac{").expect_err("an open group does not parse");
        let mut text = r"\frac{".to_owned();
        let mut editor = Editor::new();
        match commit_source(&mut text, &mut editor) {
            CommitResult::LatexError(failure) => assert_eq!(failure.offset, expected.offset),
            _ => panic!("a broken fraction is a LaTeX error"),
        }
        assert_eq!(text, r"\frac{", "the line stays in the box for fixing");
        assert_eq!(mt_tex::to_latex(editor.math()), "", "nothing was inserted");

        let mut blank = "   ".to_owned();
        assert!(matches!(
            commit_source(&mut blank, &mut editor),
            CommitResult::Empty
        ));

        let mut markup = r"\<math><mfrac>".to_owned();
        assert!(matches!(
            commit_source(&mut markup, &mut editor),
            CommitResult::MarkupError(_)
        ));
        assert_eq!(
            markup, r"\<math><mfrac>",
            "a rejected markup line stays in the box too"
        );
    }

    #[test]
    fn canvas_events_type_backspace_and_undo_the_equation() {
        let mut editor = Editor::new();
        assert!(apply_editor_keys(
            &mut editor,
            &[egui::Event::Text("ab".to_owned())]
        ));
        assert_eq!(mt_tex::to_latex(editor.math()), "ab");
        assert!(apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::Backspace, egui::Modifiers::NONE)]
        ));
        assert_eq!(mt_tex::to_latex(editor.math()), "a");
        assert!(apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::Z, egui::Modifiers::COMMAND)]
        ));
        assert_eq!(mt_tex::to_latex(editor.math()), "ab");
        apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::ArrowLeft, egui::Modifiers::NONE)],
        );
        apply_editor_keys(&mut editor, &[egui::Event::Text("c".to_owned())]);
        assert_eq!(
            mt_tex::to_latex(editor.math()),
            "acb",
            "the arrow moved the caret before the last character"
        );
    }

    #[test]
    fn acceptance_drag_bold_template_undo_redo_keeps_every_step() {
        let (mut editor, anchors, point) = drag_fixture();
        // 1. drag-select `b`.
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(0),
            PointerPhase::Press,
        );
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(0),
            PointerPhase::Drag,
        );
        assert_eq!(
            editor.selection(),
            None,
            "dragging within one item selects nothing"
        );
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point(1),
            PointerPhase::Drag,
        );
        // 2. apply bold to the selection.
        assert!(apply_font_choice(&mut editor, Font::Bold));
        let bolded = mt_tex::to_latex(editor.math());
        assert!(bolded.contains("\\mathbf"), "{bolded}");
        // 3. insert a template at the caret.
        editor.insert_template(mt_edit::Template::Fraction);
        let with_template = mt_tex::to_latex(editor.math());
        assert!(with_template.contains("\\frac"), "{with_template}");
        // 4. undo returns to the bolded text; redo restores the template.
        assert!(editor.undo());
        assert_eq!(mt_tex::to_latex(editor.math()), bolded);
        assert!(editor.redo());
        assert_eq!(mt_tex::to_latex(editor.math()), with_template);
    }

    #[test]
    fn switching_presets_retypesets_the_same_tree() {
        let math = mt_tex::parse(r"\frac{a}{b} + \sqrt{x_i^2}").expect("fixture parses");
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("bundled font parses");
        let presets = mt_style_preset::builtins();
        let width = |index: usize| layout(&math, &metrics, &presets[index].layout_style()).width();
        let (default, compact, large) = (width(0), width(2), width(3));
        assert!(
            compact < default,
            "the compact preset must tighten the same tree"
        );
        assert!(
            large > default * 1.05,
            "the large-print preset must enlarge the same tree"
        );
    }

    #[test]
    fn preset_status_names_sizes_and_alignment() {
        let status = preset_status(&mt_style_preset::builtins()[0]);
        assert!(status.contains("18pt"), "{status}");
        assert!(status.contains("变量体"), "{}", status);
        assert!(status.contains("居中"), "{status}");
    }

    #[test]
    fn a_stream_export_embeds_the_active_preset() {
        // The editor has no cheap constructor outside eframe, so exercise the same wiring the
        // copy path uses: the preset's preferences travel inside a written stream.
        let math = mt_tex::parse("x^2").unwrap();
        let preset = &mt_style_preset::builtins()[2];
        let stream =
            mt_mtef::write_with_preferences(&math, &mt_style_preset::to_preferences(preset));
        let read = mt_mtef::read(&stream).expect("the stream reads back");
        assert_eq!(
            read.header.preferences.sizes[0].value, "12",
            "compact preset full size"
        );
    }

    #[test]
    fn clipboard_payload_carries_all_four_formats() {
        let math = mt_tex::parse("a+\\frac{b}{c}").unwrap();
        let payload = clipboard::payload(&math).expect("payload builds");
        assert_eq!(payload.latex, "a+\\frac{b}{c}");
        assert!(
            payload.html.contains("<math"),
            "MathML is in the HTML: {}",
            payload.html
        );
        assert!(
            payload.html.contains("oMath"),
            "OMML is in the HTML: {}",
            payload.html
        );
        assert!(
            payload.html.contains("StartFragment"),
            "Word fragment markers are in"
        );
        assert_eq!(
            &payload.png[..4],
            b"\x89PNG",
            "the bitmap fallback is a PNG"
        );
        let parsed = mt_mtef::read(&payload.mtef).expect("the own format re-parses");
        assert_eq!(mt_tex::to_latex(&parsed.math), "a+\\frac{b}{c}");
    }

    #[test]
    fn a_new_equation_saves_as_a_mathtype_object() {
        let math = mt_tex::parse("a+b").unwrap();
        let bytes = equation_save_bytes(&math, &SaveShape::New, None);
        let stream = mt_mtef::ole::read_from_ole(&bytes)
            .ok()
            .flatten()
            .expect("a compound file");
        assert_eq!(
            mt_tex::to_latex(&mt_mtef::read(&stream).unwrap().math),
            "a+b"
        );
    }

    #[test]
    fn a_loaded_object_round_trips_its_compound() {
        let math = mt_tex::parse("c^2").unwrap();
        let ole = mt_mtef::ole::create_ole(&mt_mtef::write(&math)).unwrap();
        let shape = save_shape_of(&ole, Format::Mtef);
        assert!(matches!(shape, SaveShape::File { compound: true, .. }));
        let edited = mt_tex::parse("d^3").unwrap();
        let bytes = equation_save_bytes(&edited, &shape, Some(&ole));
        let stream = mt_mtef::ole::read_from_ole(&bytes)
            .ok()
            .flatten()
            .expect("still a compound file");
        assert_eq!(
            mt_tex::to_latex(&mt_mtef::read(&stream).unwrap().math),
            "d^3"
        );
    }

    #[test]
    fn a_latex_handoff_file_stays_latex() {
        let shape = save_shape_of(b"x", Format::Latex);
        let math = mt_tex::parse("y").unwrap();
        let bytes = equation_save_bytes(&math, &shape, None);
        assert_eq!(bytes, b"y");
    }

    /// Draw a palette block for a few frames and click at `at`, which is relative to the block's
    /// top left corner, then report the entry the rows handed back.
    fn click_palette_block(rows: &[PaletteRow], at: Pos2) -> Option<PaletteItem> {
        let context = egui::Context::default();
        install_fonts(&context);
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let mut click = None;
        let mut chosen = None;
        for frame in 0..4 {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
                ..Default::default()
            };
            if let Some(point) = click {
                input.events.push(egui::Event::PointerMoved(point));
                if frame >= 2 {
                    input.events.push(egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed: frame == 2,
                        modifiers: Default::default(),
                    });
                }
            }
            let output = context.run_ui(input, |ui| {
                if click.is_none() {
                    click = Some(ui.cursor().min + at.to_vec2());
                }
                if let Some(item) = draw_palette_rows(ui, rows, &metrics) {
                    chosen = Some(item);
                }
            });
            output.drop_without_applying_deltas();
        }
        chosen
    }

    #[test]
    fn clicking_a_palette_cell_reports_its_entry() {
        let rows = palette_rows(palettes(), Pos2::ZERO, 900.0, PALETTE_ROW_GAP);
        let (wanted, cell) = rows[0].cells[0];
        assert_eq!(click_palette_block(&rows, cell.center()), Some(wanted));
    }

    #[test]
    fn category_rows_lay_out_like_the_constant_ones() {
        let rows = palette_rows(category_palettes(), Pos2::ZERO, 900.0, PALETTE_ROW_GAP);
        assert_eq!(rows.len(), category_palettes().len());
        for (row, palette) in rows.iter().zip(category_palettes()) {
            assert_eq!(row.name, palette.name);
            assert_eq!(row_items(row), palette_items(palette));
            assert!(row.height >= PALETTE_CELL.y);
        }
    }

    #[test]
    fn a_category_row_reports_clicks_from_its_own_area() {
        // The toolbar draws the selected category in a fixed-height area of its own, the same
        // way it draws the scrolling block; a click there must still name the entry.
        let context = egui::Context::default();
        install_fonts(&context);
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let rows = palette_rows(
            &category_palettes()[3..4],
            Pos2::ZERO,
            900.0,
            PALETTE_ROW_GAP,
        );
        let (wanted, cell) = rows[0].cells[0];
        let area = palette_rows_height(&rows);
        let mut click = None;
        let mut chosen = None;
        for frame in 0..4 {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
                ..Default::default()
            };
            if let Some(point) = click {
                input.events.push(egui::Event::PointerMoved(point));
                if frame >= 2 {
                    input.events.push(egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed: frame == 2,
                        modifiers: Default::default(),
                    });
                }
            }
            let output = context.run_ui(input, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(900.0, area),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        if click.is_none() {
                            click = Some(ui.cursor().min + cell.center().to_vec2());
                        }
                        if let Some(item) = draw_palette_rows(ui, &rows, &metrics) {
                            chosen = Some(item);
                        }
                    },
                );
            });
            output.drop_without_applying_deltas();
        }
        assert_eq!(chosen, Some(wanted));
    }

    #[test]
    fn zoom_scales_the_canvas_size_only() {
        let style = LayoutStyle::display(18.0);
        let zoomed = zoomed_style(&style, 1.5);
        assert!((zoomed.size - 27.0).abs() < f64::EPSILON);
        assert_eq!(zoomed.spacing, style.spacing);
        assert_eq!(zoomed.fonts, style.fonts);
        assert_eq!(zoomed.script_scale, style.script_scale);
    }

    #[test]
    fn ruler_ticks_step_in_points_and_label_every_fifth() {
        let ticks = ruler_ticks(100.0);
        assert_eq!(ticks.len(), 11);
        assert_eq!(ticks[0], (0.0, true));
        assert_eq!(ticks[1], (10.0, false));
        assert_eq!(ticks[5], (50.0, true));
        assert_eq!(ticks[10], (100.0, true));
        assert_eq!(ruler_ticks(0.0), vec![(0.0, true)]);
        assert_eq!(ruler_ticks(-4.0), vec![(0.0, true)]);
    }

    #[test]
    fn ink_reaches_the_image_exports() {
        let math = mt_tex::parse("x").unwrap();
        let style = LayoutStyle::display(18.0);
        let red = [255, 0, 0, 255];
        for format in [Format::Png, Format::Eps] {
            let black = write_math_with_style(&math, format, &style, 3.0, BLACK_INK).unwrap();
            let tinted = write_math_with_style(&math, format, &style, 3.0, red).unwrap();
            assert_ne!(black, tinted, "{} 没有用上给定的颜色", format.name());
        }
    }

    #[test]
    fn ink_rgba_keeps_the_alpha() {
        assert_eq!(ink_rgba(Color32::from_rgb(255, 0, 0)), [255, 0, 0, 255]);
        assert_eq!(
            ink_rgba(Color32::from_rgba_unmultiplied(0, 0, 0, 128)),
            [0, 0, 0, 128]
        );
    }

    #[test]
    fn clicking_a_palette_name_reports_nothing() {
        let rows = palette_rows(palettes(), Pos2::ZERO, 900.0, PALETTE_ROW_GAP);
        let name = Pos2::new(4.0, rows[0].cells[0].1.center().y);
        assert_eq!(click_palette_block(&rows, name), None);
    }

    #[test]
    fn the_palette_block_scrolls_when_it_is_taller_than_its_area() {
        let context = egui::Context::default();
        install_fonts(&context);
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let width = 900.0;
        let area = 200.0;
        let rows = palette_rows(palettes(), Pos2::ZERO, width, PALETTE_ROW_GAP);
        let mut content = 0.0;
        let mut offset = 0.0;
        for frame in 0..3 {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 600.0))),
                ..Default::default()
            };
            if frame >= 1 {
                input
                    .events
                    .push(egui::Event::PointerMoved(egui::pos2(400.0, 100.0)));
                input.events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -120.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: Default::default(),
                });
            }
            let output = context.run_ui(input, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(width, area),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let out =
                            egui::ScrollArea::both()
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    draw_palette_rows(ui, &rows, &metrics);
                                });
                        content = out.content_size.y;
                        offset = out.state.offset.y;
                    },
                );
            });
            output.drop_without_applying_deltas();
        }
        assert!(content > area, "内容比面板区高才谈得上滚动：{content}");
        assert!(offset > 0.0, "滚轮没有移动面板区：{offset}");
    }

    /// The entries of one row, in the order it lays them out.
    fn row_items(row: &PaletteRow) -> Vec<PaletteItem> {
        row.cells.iter().map(|(item, _)| *item).collect()
    }

    /// The entries of a palette in reading order, columns left to right.
    fn palette_items(palette: &Palette) -> Vec<PaletteItem> {
        palette
            .columns
            .iter()
            .flat_map(|column| column.iter().copied())
            .collect()
    }

    #[test]
    fn each_palette_gets_its_own_row_in_toolbar_order() {
        let origin = Pos2::new(10.0, 20.0);
        let rows = palette_rows(palettes(), origin, 1600.0, PALETTE_ROW_GAP);
        assert_eq!(rows.len(), palettes().len());
        for (row, palette) in rows.iter().zip(palettes()) {
            assert_eq!(row.name, palette.name);
            assert_eq!(
                row_items(row),
                palette_items(palette),
                "{} 的条目顺序",
                palette.name
            );
        }
        assert_eq!(rows[0].top, origin.y);
        for pair in rows.windows(2) {
            assert!(
                pair[1].top >= pair[0].top + pair[0].height,
                "行与行不得重叠：{} 与 {}",
                pair[0].name,
                pair[1].name
            );
        }
    }

    #[test]
    fn a_wide_row_keeps_its_entries_on_one_line() {
        let rows = palette_rows(palettes(), Pos2::ZERO, 20_000.0, PALETTE_ROW_GAP);
        for row in &rows {
            assert!(
                row.cells.iter().all(|(_, rect)| rect.top() == row.top),
                "{} 在宽窗口里折了行",
                row.name
            );
            assert_eq!(row.height, PALETTE_CELL.y);
        }
    }

    #[test]
    fn a_narrow_row_wraps_inside_the_available_width() {
        let origin = Pos2::new(4.0, 6.0);
        let width = PALETTE_NAME_WIDTH + 180.0;
        let rows = palette_rows(palettes(), origin, width, PALETTE_ROW_GAP);
        let row = rows.first().expect("a row");
        assert!(row.height > PALETTE_CELL.y, "宽度不足时应折行");
        for (item, rect) in &row.cells {
            assert!(
                rect.left() >= origin.x + PALETTE_NAME_WIDTH,
                "{item:?} 压到面板名上"
            );
            assert!(
                rect.right() <= origin.x + width,
                "{item:?} 超出可用宽度：{} > {}",
                rect.right(),
                origin.x + width
            );
        }
    }

    #[test]
    fn space_entries_get_a_wider_cell() {
        let rows = palette_rows(palettes(), Pos2::ZERO, 20_000.0, PALETTE_ROW_GAP);
        let mut saw_space = false;
        for row in &rows {
            for (item, rect) in &row.cells {
                match item {
                    PaletteItem::Space(_) => {
                        assert_eq!(rect.width(), PALETTE_SPACE_CELL.x);
                        saw_space = true;
                    }
                    _ => assert_eq!(rect.width(), PALETTE_CELL.x),
                }
            }
        }
        assert!(saw_space, "面板里至少有一个间距条目");
    }

    #[test]
    fn a_row_reports_the_height_its_entries_use() {
        let origin = Pos2::ZERO;
        let rows = palette_rows(palettes(), origin, 700.0, PALETTE_ROW_GAP);
        for row in &rows {
            let bottom = row
                .cells
                .iter()
                .map(|(_, rect)| rect.bottom())
                .fold(row.top, f32::max);
            assert_eq!(row.height, bottom - row.top);
        }
    }

    #[test]
    fn a_lone_marker_has_nothing_to_preview() {
        // The preview draws the line `input_source` hands back, and skips LaTeX that does not
        // parse. A lone `\` is exactly that: the box holds it, but no formula comes of it, so the
        // preview box must not appear while the command is still being written.
        let (source, format) = input_source("\\").expect("the marker is a held line");
        assert_eq!(format, Format::Latex);
        assert!(
            mt_tex::parse(source).is_err(),
            "a lone marker parses to nothing"
        );
    }

    #[test]
    fn row_entries_start_to_the_right_of_the_palette_name() {
        let rows = palette_rows(palettes(), Pos2::ZERO, 1200.0, PALETTE_ROW_GAP);
        for row in &rows {
            for (_, rect) in &row.cells {
                assert!(
                    rect.left() >= PALETTE_NAME_WIDTH,
                    "{} 的条目压到面板名上",
                    row.name
                );
            }
        }
    }
}
