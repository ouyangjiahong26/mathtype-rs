#![cfg_attr(not(test), windows_subsystem = "windows")]

//! Equation editor: palette toolbar, canvas editing, format conversion.
//!
//! Three ways in:
//! - no arguments: the graphical editor (palettes, canvas, caret, LaTeX/MathML/OMML import);
//! - `--to <format> [--from <format>] [--in file] [--out file] <text>`: one conversion, for
//!   scripts and for host add-ins that can launch a process;
//! - `--serve [port] [--allow-origin ORIGIN] [--idle SECONDS]`: the same conversions over
//!   loopback HTTP, for host add-ins that cannot start processes (WPS loads its add-ins as web
//!   pages); a missing port or 0 asks for a temporary one, published with the bearer token in
//!   the per-user discovery file; `--print-routes` prints the bridge's route table as JSON, the
//!   contract its clients post against.

mod batch;
mod clipboard;
#[cfg(windows)]
mod console;
mod define_spacing;
mod docx;
mod equation_source;
mod format_equations;
mod help;
mod i18n;
mod library;
mod numbering;
mod palette_sheet;
mod palette_text;
mod recent;
mod serve;
mod settings;
mod shortcuts;
mod small_bar;
mod spacing_sheet;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Sense, Stroke, Vec2,
    ViewportCommand,
};
use i18n::{Text, t};
use mt_core::{Class, Font, LineStyle, Loss, MathStyle, Side, Space, StyleRef, VerticalAlign};
use mt_edit::{Cursor, Editor, Palette, PaletteItem, PaletteKind, category_palettes, palettes};
use mt_layout::{
    Box as LayoutBox, LayoutStyle, RowAnchor, layout, layout_with_anchors, math_variant,
};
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
    Emf,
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
            "emf" => Some(Format::Emf),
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
            Format::Emf => "emf",
            Format::Eps => "eps",
        }
    }

    /// The format's name, as the menus and the status bar spell it.
    fn label(self) -> &'static str {
        match self {
            Format::Latex => "LaTeX",
            Format::MathMl => "MathML",
            Format::Omml => "OMML",
            Format::Mtef => "MTEF",
            Format::Svg => "SVG",
            Format::Png => "PNG",
            Format::Emf => "EMF",
            Format::Eps => "EPS",
        }
    }

    /// Whether the format's bytes are not text, so a text clipboard cannot carry it.
    fn is_binary(self) -> bool {
        matches!(self, Format::Mtef | Format::Png | Format::Emf)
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
    i18n::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The graphical subsystem attaches no console. Take the parent's back when there is one,
    // and point the streams at NUL when there is not, before the first line is printed.
    #[cfg(windows)]
    console::attach_parent_console();
    if args.first().map(String::as_str) == Some("--print-routes") {
        println!("{}", serve::routes_json());
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("--serve") {
        // `--serve [port] [--allow-origin ORIGIN] [--idle SECONDS]`: without a port, or with
        // `--serve 0`, the operating system assigns a temporary port and the bridge publishes it
        // in its discovery file. `--serve 8760` is the explicit fixed port an old client uses.
        // With `--idle`, the bridge exits by itself after that many seconds without requests,
        // so an add-in can start it on demand and leave nothing resident.
        let port = match args.get(1).map(String::as_str) {
            Some(value) if !value.starts_with("--") => value.parse().unwrap_or(0),
            _ => 0,
        };
        // `--allow-origin` may repeat; each value is added to the default CORS whitelist.
        let mut allow_origins = Vec::new();
        let mut index = 1;
        while index < args.len() {
            if args[index] == "--allow-origin" {
                match args.get(index + 1) {
                    Some(origin) => {
                        allow_origins.push(origin.clone());
                        index += 2;
                        continue;
                    }
                    None => {
                        eprintln!("--allow-origin needs an origin");
                        std::process::exit(2);
                    }
                }
            }
            index += 1;
        }
        // `--idle SECONDS` must parse; a malformed value is a usage error, not "no idle",
        // because a bridge that silently stays resident is the opposite of what the flag asks.
        let idle = match args.iter().position(|value| value == "--idle") {
            None => None,
            Some(position) => match args
                .get(position + 1)
                .and_then(|value| value.parse::<u64>().ok())
            {
                Some(seconds) => Some(Duration::from_secs(seconds)),
                None => {
                    eprintln!(
                        "--idle needs a whole number of seconds, got {:?}",
                        args.get(position + 1)
                    );
                    std::process::exit(2);
                }
            },
        };
        if let Err(error) = serve::serve(port, idle, allow_origins) {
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
    if args.first().map(String::as_str) == Some("format-equations") {
        let code = match format_equations::run(&args[1..]) {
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
    if args.first().map(String::as_str) == Some("modify-break") {
        let code = match numbering::run_modify_break(&args[1..]) {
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
    if args.first().map(String::as_str) == Some("palette-sheet") {
        if let Err(message) = palette_sheet::run(&args[1..]) {
            eprintln!("{message}");
            std::process::exit(2);
        }
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("spacing-sheet") {
        if let Err(message) = spacing_sheet::run(&args[1..]) {
            eprintln!("{message}");
            std::process::exit(2);
        }
        return Ok(());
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
                eprintln!("{}", t!(Text::CliParseFailed, error = error.message));
                std::process::exit(2);
            }
        };
        if let Err(error) = clipboard::copy(
            &math,
            &mt_mtef::default_preferences(),
            settings::ClipboardTargets::all(),
        ) {
            eprintln!("{error}");
            std::process::exit(2);
        }
        println!("{}", t!(Text::CliCopied));
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("clip-paste") {
        match clipboard::paste() {
            Ok(paste) => println!("{}", mt_tex::to_latex(&paste.into_math()).value),
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(2);
            }
        }
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("--edit") {
        let (path, size) = match edit_request(&args) {
            Ok(request) => request,
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(2);
            }
        };
        let code = run_editor(path, size)?;
        std::process::exit(code);
    }
    if let Some(code) = run_cli(&args) {
        std::process::exit(code);
    }

    let options = eframe::NativeOptions {
        viewport: viewport().with_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "mathtype-rs",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

/// The window's viewport with the product icon attached.
fn viewport() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default().with_icon(window_icon())
}

/// The 64 px product icon decoded once, as egui wants it: unmultiplied RGBA.
fn window_icon() -> Arc<egui::IconData> {
    const PNG: &[u8] = include_bytes!("../../../assets/brand/png/icon-64.png");
    static ICON: std::sync::OnceLock<Arc<egui::IconData>> = std::sync::OnceLock::new();
    Arc::clone(ICON.get_or_init(|| {
        let mut reader = png::Decoder::new(std::io::Cursor::new(PNG))
            .read_info()
            .expect("the bundled icon is a readable png");
        let mut buffer = vec![0; reader.output_buffer_size().expect("icon has a size")];
        let info = reader
            .next_frame(&mut buffer)
            .expect("the bundled icon decodes");
        assert_eq!(info.color_type, png::ColorType::Rgba, "icon must be rgba");
        Arc::new(egui::IconData {
            rgba: buffer,
            width: info.width,
            height: info.height,
        })
    }))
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
    let (page, losses) = mt_html::export_files(&document, &options, &outdir)?;
    println!("{} written", page.display());
    if !losses.is_empty() {
        eprintln!(
            "warning: the page does not carry {} pieces of information, fields: {}",
            losses.len(),
            Loss::fields(&losses).join(", ")
        );
    }
    Ok(())
}

/// Exit code an `--edit` session reports when the user closed it and threw the changes away. The
/// bridge and the object server read it as "nothing changed" instead of as a failure; any other
/// non-zero code still means the editor broke.
const SESSION_CANCELLED_EXIT_CODE: i32 = 4;

/// The file and the optional full size a `--edit` invocation names.
///
/// The size comes from the object that handed the equation over, so the editor lays it out the
/// way the object does. A session started by hand leaves it out and keeps the editor's own preset.
fn edit_request(args: &[String]) -> Result<(std::path::PathBuf, Option<f64>), String> {
    let path = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "equation.tex".to_owned());
    let size = match args.get(2).map(String::as_str) {
        None => None,
        Some("--size") => {
            let value = args
                .get(3)
                .ok_or_else(|| "--size needs a number of points".to_owned())?;
            let points: f64 = value
                .parse()
                .map_err(|_| "--size needs a number of points".to_owned())?;
            if !points.is_finite() || points <= 0.0 {
                return Err("--size needs a positive number of points".to_owned());
            }
            Some(points)
        }
        Some(other) => return Err(format!("unknown argument after --edit: {other}")),
    };
    Ok((std::path::PathBuf::from(path), size))
}

/// The preset a hand-off at `size` points is shown with: MathType's ratios, scaled to that size.
fn handoff_preset(size: f64) -> Option<StylePreset> {
    (size.is_finite() && size > 0.0)
        .then(|| mt_style_preset::from_preferences(&mt_mtef::default_preferences_at(size)))
}

/// Open the editor on an equation stored as text in `path`, writing it back only when the user
/// saves.
///
/// This is the hand-off used when an embedded object is opened from a document: the object server
/// writes the equation out, starts this process, and picks the result up afterwards. A session
/// whose changes the user discarded ends with [`SESSION_CANCELLED_EXIT_CODE`], so the caller
/// leaves the document alone even when an earlier save left something in the file. `size` is the
/// object's full size in points, when the caller knows it.
fn run_editor(path: std::path::PathBuf, size: Option<f64>) -> eframe::Result<i32> {
    let title = t!(
        Text::EditorTitle,
        name = path.file_name().map_or_else(
            || "equation".into(),
            |name| name.to_string_lossy().into_owned()
        )
    );
    let options = eframe::NativeOptions {
        viewport: viewport().with_inner_size([900.0, 560.0]).with_title(title),
        ..Default::default()
    };
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancelled);
    eframe::run_native(
        "mathtype-rs",
        options,
        Box::new(move |cc| Ok(Box::new(App::editing(cc, path, flag, size)))),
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
    println!("{}", t!(Text::CliUsage));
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

/// Who gets the keyboard this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyboardRoute {
    /// Ctrl+S was answered for the app.
    save: bool,
    /// The file shortcuts (new, open, print) were answered for the app.
    file: bool,
    /// What is left belongs to the equation rather than to a focused text field.
    equation: bool,
}

/// Decide who gets the keyboard this frame.
///
/// Saving is answered first, so it survives a text field holding the keyboard; the file shortcuts
/// take the keyboard only when no text field is editing, and the equation takes what is left.
fn route_keyboard(ctx: &egui::Context, keymap: &shortcuts::Keymap) -> KeyboardRoute {
    let save = shortcuts::take_command(ctx, keymap, shortcuts::Command::Save);
    let editing_text = ctx.egui_wants_keyboard_input();
    KeyboardRoute {
        save,
        file: !editing_text,
        equation: !editing_text,
    }
}

/// A clipboard command the keyboard asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClipboardCommand {
    Cut,
    Copy,
    Paste,
}

/// Take this frame's clipboard command from the input.
///
/// The windowing layer turns the platform's clipboard shortcuts into clipboard events and drops
/// the key itself, so the events are read first and the bare key second. One frame yields at most
/// one command either way.
fn clipboard_command(ctx: &egui::Context, keymap: &shortcuts::Keymap) -> Option<ClipboardCommand> {
    let mut from_event = None;
    ctx.input_mut(|input| {
        input.events.retain(|event| match event {
            egui::Event::Cut => {
                from_event.get_or_insert(ClipboardCommand::Cut);
                false
            }
            egui::Event::Copy => {
                from_event.get_or_insert(ClipboardCommand::Copy);
                false
            }
            egui::Event::Paste(_) => {
                from_event.get_or_insert(ClipboardCommand::Paste);
                false
            }
            _ => true,
        });
    });
    if from_event.is_some() {
        return from_event;
    }
    for (key_command, command) in [
        (shortcuts::Command::Cut, ClipboardCommand::Cut),
        (shortcuts::Command::Copy, ClipboardCommand::Copy),
        (shortcuts::Command::Paste, ClipboardCommand::Paste),
    ] {
        if let Some(chord) = keymap.command_chord(key_command)
            && ctx.input_mut(|input| input.consume_key(chord.modifiers(), chord.key))
        {
            return Some(command);
        }
    }
    None
}

/// Apply events to the equation under the factory keys, reporting whether it changed.
#[cfg(test)]
fn apply_editor_keys(editor: &mut Editor, events: &[egui::Event], nudge_step: i32) -> bool {
    shortcuts::apply_events(editor, &shortcuts::Keymap::factory(), events, nudge_step)
}

/// Apply a palette template: replace the selected template, insert a new one otherwise.
fn apply_palette_template(editor: &mut Editor, template: mt_edit::Template) {
    if editor.selection().is_some() && editor.replace_template(template) {
        return;
    }
    editor.insert_template(template);
}

/// How the bytes of an equation file are read: MathType's own data first, since a compound object
/// and an equation stream carry no text marker to guess from, then the text formats.
///
/// A compound object reads back as the equation stream inside it, which is what its caller
/// parses.
fn equation_file(bytes: &[u8]) -> (Format, std::borrow::Cow<'_, [u8]>) {
    if let Ok(Some(stream)) = mt_mtef::read_from_ole(bytes) {
        return (Format::Mtef, std::borrow::Cow::Owned(stream));
    }
    if mt_mtef::read(bytes).is_ok() {
        return (Format::Mtef, std::borrow::Cow::Borrowed(bytes));
    }
    let format = detect_format(&String::from_utf8_lossy(bytes));
    (format, std::borrow::Cow::Borrowed(bytes))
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
        Format::Svg | Format::Png | Format::Emf | Format::Eps => {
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
            &mt_render::RenderOptions::default().with_foreground(foreground),
        )
        .into_bytes()),
        Format::Png => {
            let options = mt_render::RenderOptions::default()
                .with_scale(scale)
                .with_foreground(foreground);
            // The bounds decide the allocation inside `render_png`, so measure them first and
            // refuse the ones that would exhaust the address space.
            let (width, height) = mt_render::image_size(&boxes, style, metrics.faces(), &options);
            check_render_pixels(width, height)?;
            mt_render::render_png(&boxes, style, metrics.faces(), &options)
                .map_err(|error| format!("cannot rasterise: {error}"))
        }
        Format::Emf => {
            let options = mt_render::RenderOptions::default().with_foreground(foreground);
            Ok(mt_render::render_emf(
                &boxes,
                style,
                metrics.faces(),
                &options,
            ))
        }
        Format::Eps => {
            let options = mt_render::RenderOptions::default().with_foreground(foreground);
            Ok(mt_render::render_eps(&boxes, style, metrics.faces(), &options).into_bytes())
        }
        _ => Err(format!("{} is not an image format", to.name())),
    }
}

/// `path` renamed to `extension`, which is what picking a format in the Save As dialog does to the
/// name the dialog holds.
fn with_extension(path: &str, extension: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return path.to_owned();
    }
    let mut file = std::path::PathBuf::from(trimmed);
    file.set_extension(extension);
    file.display().to_string()
}

/// `path` as an absolute path, so the status bar and the recent list name the file a save actually
/// wrote rather than one relative to wherever the editor was started.
fn absolute_path(path: std::path::PathBuf) -> std::path::PathBuf {
    if path.is_absolute() {
        return path;
    }
    std::path::absolute(&path).unwrap_or(path)
}

/// The command the Print command hands the rendered equation to.
const PRINT_COMMAND: &str = "lp";

/// Hand `file` to the print command `program`, reporting what went wrong when it could not print.
fn send_to_printer(program: &str, file: &std::path::Path) -> Result<(), String> {
    match std::process::Command::new(program).arg(file).output() {
        Ok(output) if output.status.success() => Ok(()),
        Ok(output) => {
            let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            Err(if detail.is_empty() {
                t!(
                    Text::PrintExitCode,
                    program = program,
                    status = output.status
                )
            } else {
                detail
            })
        }
        Err(error) => Err(t!(Text::PrintCannotRun, program = program, error = error)),
    }
}

/// The ink of exports that have no colour setting of their own.
pub(crate) const BLACK_INK: [u8; 4] = [0, 0, 0, 255];

/// The equation preferences an inserted equation is written and previewed with: MathType's
/// default typesize table, whose full size is 12 points.
///
/// The bridge's insert endpoints and the clipboard fallback bitmap all take the size from here,
/// so an inserted equation is typeset at the size of the text it lands in.
pub(crate) fn insert_preferences() -> mt_mtef::Preferences {
    mt_mtef::default_preferences()
}

/// Write an equation out in the requested format.
fn write_math(math: &mt_core::Math, to: Format, size: f64, scale: f64) -> Result<Vec<u8>, String> {
    write_math_with_style(math, to, &LayoutStyle::display(size), scale, BLACK_INK)
}

/// The PNG preview of `math` together with the distance in points from the picture's bottom
/// edge up to the equation's baseline. A host that puts the picture's bottom edge on the text
/// baseline lowers it by exactly that distance, and the same picture and measurement come from
/// one layout so they cannot drift apart.
pub(crate) fn write_png_with_baseline(
    math: &mt_core::Math,
    style: &LayoutStyle,
    scale: f64,
    foreground: [u8; 4],
) -> Result<(Vec<u8>, f64), String> {
    let metrics = FaceMetrics::load();
    let boxes = layout(math, &metrics, style);
    let options = mt_render::RenderOptions::default()
        .with_scale(scale)
        .with_foreground(foreground);
    let picture = mt_render::image_metrics(&boxes, style, metrics.faces(), &options);
    check_render_pixels(picture.width, picture.height)?;
    let bytes = mt_render::render_png(&boxes, style, metrics.faces(), &options)
        .map_err(|error| format!("cannot rasterise: {error}"))?;
    let scale = scale.max(f64::EPSILON);
    // A layout box's origin sits on the baseline: the box reaches `height` up and `depth` down,
    // and the picture covers `(x0, y0, x1, y1)` around it. Its bottom edge is `y0` plus the
    // picture's whole raster rows, which rounds outward by up to one row, so measure from that
    // edge rather than from `y1`, the layout bound it was rounded from.
    let (_, y0, _, _) = mt_render::image_bounds(&boxes, style, metrics.faces(), &options);
    Ok((bytes, y0 + f64::from(picture.height) / scale))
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
        Format::Latex => mt_tex::to_latex(math).into_value().into_bytes(),
        Format::MathMl => mt_mathml::write(math).into_value().into_bytes(),
        Format::Omml => mt_omml::write(math).into_value().into_bytes(),
        Format::Mtef => mt_mtef::write(math).into_value(),
        Format::Svg | Format::Png | Format::Emf | Format::Eps => {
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
/// equation composed here. `preferences` is the current equation's preference table, which
/// every MTEF write declares.
fn equation_save_bytes(
    math: &mt_core::Math,
    shape: &SaveShape,
    original_object: Option<&[u8]>,
    preferences: &mt_mtef::Preferences,
) -> (Vec<u8>, Vec<Loss>) {
    match shape {
        SaveShape::File {
            format: Format::Latex,
            ..
        } => {
            let written = mt_tex::to_latex(math);
            (written.value.into_bytes(), written.report.losses)
        }
        SaveShape::File {
            format: Format::MathMl,
            ..
        } => {
            let written = mt_mathml::write(math);
            (written.value.into_bytes(), written.report.losses)
        }
        SaveShape::File {
            format: Format::Omml,
            ..
        } => {
            let written = mt_omml::write(math);
            (written.value.into_bytes(), written.report.losses)
        }
        SaveShape::File {
            format: Format::Mtef,
            compound,
            ..
        } => {
            let stream = mt_mtef::write_with_preferences(math, preferences);
            let losses = stream.report.losses;
            let bytes = if *compound {
                match original_object {
                    Some(ole) => {
                        mt_mtef::ole::write_into_ole(ole, &stream.value).unwrap_or_else(|_| {
                            mt_mtef::ole::create_ole(&stream.value).unwrap_or(stream.value)
                        })
                    }
                    None => mt_mtef::ole::create_ole(&stream.value).unwrap_or(stream.value),
                }
            } else {
                stream.value
            };
            (bytes, losses)
        }
        // Images are not loadable, so this shape never occurs; a save treats them as new.
        SaveShape::File {
            format: Format::Svg | Format::Png | Format::Emf | Format::Eps,
            ..
        }
        | SaveShape::New => {
            let stream = mt_mtef::write_with_preferences(math, preferences);
            let losses = stream.report.losses;
            let bytes = mt_mtef::ole::create_ole(&stream.value).unwrap_or(stream.value);
            (bytes, losses)
        }
    }
}

/// MathType's factory equation preferences: the table "restore factory settings" installs and
/// the one new equations start from when no preference file exists. The built-in 默认 preset is
/// a different table, tuned for this editor's own default.
pub(crate) fn factory_preset() -> StylePreset {
    mt_style_preset::factory()
}

/// The equation preferences new equations start with, read from `path`.
///
/// A missing file gives the factory table, the same one "restore factory settings" installs. A
/// file that cannot be read or parsed gives that table and a message for the status bar.
fn load_new_equation(path: &std::path::Path) -> (StylePreset, Option<String>) {
    match std::fs::read_to_string(path) {
        Ok(text) => match mt_style_preset::parse(&text) {
            Ok(preset) => (preset, None),
            Err(error) => (
                factory_preset(),
                Some(t!(Text::PrefsNewUnreadable, error = error)),
            ),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (factory_preset(), None),
        Err(error) => (
            factory_preset(),
            Some(t!(Text::PrefsNewUnreadable, error = error)),
        ),
    }
}

/// The preferences a stream declares, when it declares any. A stream written before it carried
/// preferences reads back with an empty table, which is not a preference the author set.
pub(crate) fn declared_preferences(parsed: mt_mtef::Parsed) -> Option<mt_mtef::Preferences> {
    parsed.declared_preferences()
}

/// How `bytes` (already known to be `format`) should be written back.
fn save_shape_of(bytes: &[u8], format: Format) -> SaveShape {
    match format {
        Format::Mtef => {
            // A real object is a compound file around the stream.
            let compound = matches!(mt_mtef::ole::read_from_ole(bytes), Ok(Some(_)));
            SaveShape::File {
                format: Format::Mtef,
                compound,
            }
        }
        format => SaveShape::File {
            format,
            compound: false,
        },
    }
}

/// The preferences a stream at `data` declares, for a load to adopt.
fn stream_preferences(data: &[u8]) -> Option<mt_mtef::Preferences> {
    mt_mtef::read(data).ok().and_then(declared_preferences)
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

/// The category tab the editor opens on: Trig, a middle tab with neighbours on both sides.
const DEFAULT_CATEGORY: usize = 5;

/// The three display sizes of the toolbar (manual 6.9, 8.4.30): the same panels at three
/// scales. The default tier keeps the enlarged cells the toolbar shipped with, so switching
/// the size only changes what the user asks to change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DisplaySize {
    Small,
    #[default]
    Medium,
    Large,
}

impl DisplaySize {
    /// The tiers in the order the View menu lists them.
    const ALL: [DisplaySize; 3] = [DisplaySize::Small, DisplaySize::Medium, DisplaySize::Large];

    fn label(self) -> &'static str {
        match self {
            DisplaySize::Small => t!(Text::DisplaySmall),
            DisplaySize::Medium => t!(Text::DisplayMedium),
            DisplaySize::Large => t!(Text::DisplayLarge),
        }
    }

    /// How far the palette cells, buttons and the gaps between them scale.
    fn scale(self) -> f32 {
        match self {
            DisplaySize::Small => 0.75,
            DisplaySize::Medium => 1.0,
            DisplaySize::Large => 1.25,
        }
    }
}

/// One toolbar length at the given display size.
fn scaled(value: f32, display: DisplaySize) -> f32 {
    value * display.scale()
}

struct App {
    editor: Editor,
    metrics: FaceMetrics,
    style: LayoutStyle,
    /// The presets on offer: the built-ins plus any imported from files.
    presets: Vec<StylePreset>,
    /// The current equation's preferences.
    current: StylePreset,
    /// The preferences new equations start with, as last saved.
    new_equation: StylePreset,
    /// The preference table a loaded stream declared, kept whole so an untouched save writes it
    /// back even where a style preset does not model an entry.
    current_stream_preferences: Option<mt_mtef::Preferences>,
    /// True once the current preferences have been changed here, so a save writes them, and
    /// false while a loaded stream's own preferences still stand.
    preferences_changed: bool,
    /// The saved preferences outside the equation itself.
    settings: settings::Settings,
    /// Where `settings` is stored. Empty in tests that do not touch disk.
    settings_path: std::path::PathBuf,
    /// Where the preferences new equations start with are stored. Empty in tests.
    new_equation_path: std::path::PathBuf,
    /// The open page of the settings dialog, when it is up.
    settings_page: Option<SettingsPage>,
    /// The help page window and its update check.
    help: help::Help,
    /// What the shortcuts page shows: the filter, the selected entry and a pending conflict.
    shortcut_page: shortcuts::Page,
    /// The name the Functions Recognized page will add.
    function_input: String,
    /// Why the last function name was refused, if it was.
    function_message: Option<String>,
    /// True while the formula-preference load dialog is up.
    preset_load_dialog: bool,
    preset_load_path: String,
    preset_load_use_for_new: bool,
    /// True while the formula-preference save dialog is up.
    preset_save_dialog: bool,
    preset_save_path: String,
    /// Whether the style/library side panel is open; closed by default so the canvas has the room.
    show_side_panel: bool,
    /// Whether the toolbar shows its two palette button rows.
    show_symbol_row: bool,
    show_template_row: bool,
    /// Whether the toolbar shows the category tabs and the selected category's bar.
    show_category_tabs: bool,
    show_category_bar: bool,
    /// How large the toolbar draws its palette cells and buttons.
    display_size: DisplaySize,
    /// The formula library the side panel searches and inserts from.
    library: library::Library,
    /// The Small bar: expressions dragged off the canvas, inserted by clicking.
    small_bar: small_bar::SmallBar,
    /// Name the next library save will use.
    library_name: String,
    /// Substring the library list is filtered by.
    library_query: String,
    /// Path the preset import/export buttons act on.
    preset_path: String,
    /// Path the library import/export buttons act on.
    library_path: String,
    /// Which category tab is showing, as an index into `category_palettes` (Algebra through
    /// Geometry); the default is Trig, a middle tab, so both neighbours are visible.
    category: usize,
    /// Display zoom of the canvas, from the View menu's Zoom submenu or the Size menu's slider.
    /// Exports keep the preset size.
    zoom: f32,
    /// The level the custom zoom field edits before it is applied to the canvas.
    zoom_custom: f32,
    /// How far the canvas is scrolled, in screen points: the equation's top-left corner sits this
    /// far above and left of its resting place. It is kept to what the equation's overflow allows,
    /// so it is zero wherever the equation fits the canvas.
    canvas_scroll: Vec2,
    /// True while the wheel's travel goes sideways. It is set from the modifiers a wheel notch
    /// arrives with and kept for the frames egui spreads that notch over: Alt may be let go before
    /// the last of them, and the rest of the notch belongs on the axis it started.
    scroll_sideways: bool,
    /// Whether spaces and alignment points are marked on the canvas (View > Show All).
    show_all: bool,
    /// Whether every slot wears a recessed background (View > Show Nesting).
    show_nesting: bool,
    /// Whether the ruler is drawn along the top of the canvas (View > Ruler).
    show_ruler: bool,
    /// The units the ruler's graduations are labelled in.
    ruler_unit: RulerUnit,
    /// Ink colour of the equation, on the canvas and in raster exports.
    ink: Color32,
    /// Admission order of the canvas glyph textures. Interior-mutable because the palette
    /// and the canvas draw from `&self`.
    textures: std::cell::RefCell<GlyphTextureRegistry>,
    /// The last message for the status bar's message area, kept until the next one replaces it.
    message: Option<StatusMessage>,
    /// Label of the palette entry under the pointer, which the message area shows in place of
    /// `message` while the pointer rests on it.
    hover_hint: Option<String>,
    /// True while a toolbar palette button, tab or entry holds the keyboard focus, so the
    /// equation does not also act on the keys.
    toolbar_has_focus: bool,
    /// The toolbar control that held the keyboard focus at the end of the last frame. Egui
    /// clears the focus when Esc is pressed, before the toolbar draws, so the previous frame's
    /// focus is the only way to tell whether the popup had the keyboard.
    last_toolbar_focus: Option<egui::Id>,
    /// True between Ctrl+F10 and the number that names the category tab to focus.
    tab_shortcut: bool,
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
    /// The bytes the equation came in, when it did, so an unedited save writes them back as-is.
    original_object: Option<Vec<u8>>,
    /// Records the MTEF reader cannot write back, such as colours and rulers. A save must not
    /// silently discard them.
    object_lost: Vec<Loss>,
    /// True while the Save As dialog is up, which a new equation's first save also uses.
    save_as_dialog: bool,
    /// The path the save-as dialog is editing.
    save_path_input: String,
    /// The format the save-as dialog writes.
    save_as_format: SaveFormat,
    /// True while the open dialog is up, with its path field.
    open_dialog: bool,
    open_path_input: String,
    /// The files worked on most recently, listed at the bottom of the File menu.
    recent: recent::Recent,
    /// What to do once the user has answered whether to save the equation first.
    pending: Option<Pending>,
    /// True while the prompt asking about unsaved changes is up.
    unsaved_prompt: bool,
    /// True while the change-matrix dialog is up.
    matrix_dialog: bool,
    /// Row and column counts the change-matrix dialog edits before applying them.
    matrix_rows_input: u32,
    matrix_columns_input: u32,
    /// Shape the dialog's counts were last synced with, so a change from elsewhere resyncs them.
    matrix_input_shape: (usize, usize),
    /// Table the dialog's counts belong to, so moving to another table discards a pending edit.
    matrix_input_path: Option<mt_core::Path>,
    /// True while the insert-symbol dialog is up, with the face it browses and its page.
    symbol_dialog: bool,
    symbol_face: Font,
    /// The faces this machine can draw, which the dialog offers to browse.
    symbol_faces: Vec<Font>,
    /// The characters of `symbol_face`, in code point order.
    symbol_chars: Vec<char>,
    symbol_page: usize,
    /// The character last inserted from the dialog, whose code point the dialog names.
    symbol_selected: Option<char>,
    /// True when a document handed the equation to this session, so Save As writes a copy rather
    /// than changing the file the document reads back.
    hand_off: bool,
    /// The open page of the define dialog, when it is up.
    define: Option<DefineTab>,
    /// The absolute point size the other-size page applies.
    other_size_pt: f64,
    /// The Define Spacing dialog, when it is up.
    define_spacing: Option<define_spacing::DefineSpacing>,
    /// Whether the spacing dialog's "use for new equations" box is ticked. It lives here so
    /// reopening the dialog shows the last choice instead of resetting it.
    spacing_use_for_new: bool,
    /// True while the line spacing dialog is up.
    line_dialog: bool,
    /// The line spacing the dialog edits, in points.
    line_spacing_pt: f64,
    /// True while the fence alignment dialog is up.
    fence_dialog: bool,
}

/// What the editor does once the user has answered whether to save the equation first.
#[derive(Clone, Debug)]
enum Pending {
    /// Ask which file to open (Ctrl+O).
    OpenDialog,
    /// Open a known file, e.g. one dropped on the window.
    Open(std::path::PathBuf),
}

/// What Save As writes. Every format reads back into the editor, so a saved equation reopens;
/// the picture formats are the export commands' business.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SaveFormat {
    /// MathType's own object: a compound file around the equation stream.
    #[default]
    Object,
    /// The bare equation stream.
    Stream,
    Latex,
    MathMl,
    Omml,
}

impl SaveFormat {
    fn label(self) -> &'static str {
        match self {
            SaveFormat::Object => t!(Text::SaveFormatObject),
            SaveFormat::Stream => t!(Text::SaveFormatStream),
            SaveFormat::Latex => "LaTeX (.tex)",
            SaveFormat::MathMl => "MathML (.mml)",
            SaveFormat::Omml => "OMML (.omml)",
        }
    }

    /// The extension files of this format are named with.
    fn extension(self) -> &'static str {
        match self {
            SaveFormat::Object => "bin",
            SaveFormat::Stream => "mtef",
            SaveFormat::Latex => "tex",
            SaveFormat::MathMl => "mml",
            SaveFormat::Omml => "omml",
        }
    }

    /// Every format the dialog offers, the default first.
    const ALL: [SaveFormat; 5] = [
        SaveFormat::Object,
        SaveFormat::Stream,
        SaveFormat::Latex,
        SaveFormat::MathMl,
        SaveFormat::Omml,
    ];

    /// How a file written in this format is saved back.
    fn shape(self) -> SaveShape {
        let (format, compound) = match self {
            SaveFormat::Object => (Format::Mtef, true),
            SaveFormat::Stream => (Format::Mtef, false),
            SaveFormat::Latex => (Format::Latex, false),
            SaveFormat::MathMl => (Format::MathMl, false),
            SaveFormat::Omml => (Format::Omml, false),
        };
        SaveShape::File { format, compound }
    }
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
    },
}

/// What the status bar's message area says after an operation.
#[derive(Debug)]
struct StatusMessage {
    text: String,
    kind: MessageKind,
}

/// Tone the status bar shows a message in.
#[derive(Clone, Copy, Debug)]
enum MessageKind {
    /// A success report, read as plain text.
    Report,
    /// A failure, read in the warning colour.
    Failure,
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

/// Faces the editor offers (manual 6.9, 8.4.13 and 8.4.22), named the way the glossary names
/// them: the style slot and explicit face pickers list every one, the insert-symbol dialog
/// browses them.
const FACE_CHOICES: [(Font, Text); 27] = [
    (Font::Italic, Text::FaceItalic),
    (Font::Upright, Text::FaceUpright),
    (Font::Bold, Text::FaceBold),
    (Font::BoldItalic, Text::FaceBoldItalic),
    (Font::SansSerif, Text::FaceSansSerif),
    (Font::SansSerifBold, Text::FaceSansSerifBold),
    (Font::SansSerifItalic, Text::FaceSansSerifItalic),
    (Font::SansSerifBoldItalic, Text::FaceSansSerifBoldItalic),
    (Font::Monospace, Text::FaceMonospace),
    (Font::Symbol, Text::FaceSymbol),
    (Font::Extra, Text::FaceExtra),
    (Font::Fences, Text::FaceFences),
    (Font::Script, Text::FaceScript),
    (Font::BoldScript, Text::FaceBoldScript),
    (Font::Fraktur, Text::FaceFraktur),
    (Font::BoldFraktur, Text::FaceBoldFraktur),
    (Font::DoubleStruck, Text::FaceDoubleStruck),
    (Font::Euclid, Text::FaceEuclid),
    (Font::EuclidItalic, Text::FaceEuclidItalic),
    (Font::EuclidBold, Text::FaceEuclidBold),
    (Font::EuclidBoldItalic, Text::FaceEuclidBoldItalic),
    (Font::EuclidSymbol, Text::FaceEuclidSymbol),
    (Font::EuclidSymbolItalic, Text::FaceEuclidSymbolItalic),
    (Font::EuclidSymbolBold, Text::FaceEuclidSymbolBold),
    (
        Font::EuclidSymbolBoldItalic,
        Text::FaceEuclidSymbolBoldItalic,
    ),
    (Font::EuclidExtra, Text::FaceEuclidExtra),
    (Font::EuclidExtraBold, Text::FaceEuclidExtraBold),
];

/// The glossary name of a face.
fn face_name(font: Font) -> &'static str {
    FACE_CHOICES
        .iter()
        .find_map(|(candidate, name)| (*candidate == font).then_some(t!(*name)))
        .unwrap_or(t!(Text::FaceDefault))
}

/// Column alignment names and their menu hints, shared by the Format menu and the
/// change-matrix dialog so the same value reads the same way in both places. Every row names the
/// command whose key the menu shows, whether or not the factory keymap binds one: a command
/// without a factory key still shows the key the user assigns to it.
const COLUMN_ALIGNMENTS: [(Side, Text, shortcuts::Command, Text); 5] = [
    (
        Side::Left,
        Text::AlignLeft,
        shortcuts::Command::AlignLeft,
        Text::AlignLeftHint,
    ),
    (
        Side::Center,
        Text::AlignCenter,
        shortcuts::Command::AlignCenter,
        Text::AlignCenterHint,
    ),
    (
        Side::Right,
        Text::AlignRight,
        shortcuts::Command::AlignRight,
        Text::AlignRightHint,
    ),
    (
        Side::AtRelation,
        Text::AlignAtRelation,
        shortcuts::Command::AlignAtRelation,
        Text::AlignAtRelationHint,
    ),
    (
        Side::AtDecimal,
        Text::AlignAtDecimal,
        shortcuts::Command::AlignAtDecimal,
        Text::AlignAtDecimalHint,
    ),
];

/// The name of a partition line style.
fn line_style_name(style: LineStyle) -> &'static str {
    match style {
        LineStyle::None => t!(Text::LineNone),
        LineStyle::Solid => t!(Text::LineSolid),
        LineStyle::Dashed => t!(Text::LineDashed),
        LineStyle::Dotted => t!(Text::LineDotted),
        // A line style from a later version has no name here; the label says so rather than
        // pretending the boundary is one of the known styles.
        _ => t!(Text::LineUnknown),
    }
}

/// The style one click on a boundary button moves to.
fn next_line_style(style: LineStyle) -> LineStyle {
    match style {
        LineStyle::None => LineStyle::Solid,
        LineStyle::Solid => LineStyle::Dashed,
        LineStyle::Dashed => LineStyle::Dotted,
        LineStyle::Dotted => LineStyle::None,
        // The cycle is defined over the styles this version draws. A style from a later version
        // has no place in it, so clearing the boundary is the only change the button can make.
        _ => LineStyle::None,
    }
}

/// Label of one row boundary button: the top edge, a gap between two rows, or the bottom edge.
fn row_boundary_label(boundary: usize, rows: usize, style: LineStyle) -> String {
    let name = if boundary == 0 {
        t!(Text::BoundaryTop).to_owned()
    } else if boundary == rows {
        t!(Text::BoundaryBottom).to_owned()
    } else {
        t!(Text::RowBoundary, boundary = boundary)
    };
    t!(
        Text::BoundaryStyle,
        name = name,
        style = line_style_name(style)
    )
}

/// Label of one column boundary button: the left edge, a gap between two columns, or the right
/// edge.
fn column_boundary_label(boundary: usize, columns: usize, style: LineStyle) -> String {
    let name = if boundary == 0 {
        t!(Text::BoundaryLeft).to_owned()
    } else if boundary == columns {
        t!(Text::BoundaryRight).to_owned()
    } else {
        t!(Text::ColumnBoundary, boundary = boundary)
    };
    t!(
        Text::BoundaryStyle,
        name = name,
        style = line_style_name(style)
    )
}

/// One page of the insert-symbol grid: 128 cells in 8 columns, the way MathType lays it out.
const SYMBOL_COLUMNS: usize = 8;
const SYMBOL_CELLS: usize = 128;
const SYMBOL_CELL: f32 = 30.0;

/// Size classes offered in the size menu: MathType's seven typesizes.
const STYLE_CHOICES: [(MathStyle, Text); 7] = [
    (MathStyle::Full, Text::SizeFull),
    (MathStyle::Script, Text::LabelSubscript),
    (MathStyle::ScriptScript, Text::SizeScriptScript),
    (MathStyle::Symbol, Text::LabelSymbol),
    (MathStyle::SubSymbol, Text::SizeSubSymbol),
    (MathStyle::User1, Text::LabelUser1),
    (MathStyle::User2, Text::LabelUser2),
];

/// The style menu's functional styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StyleItem {
    Math,
    Text,
    Function,
    Variable,
    GreekSymbol,
    VectorMatrix,
    User1,
    User2,
    Other,
}

/// Label of each functional style, in menu order.
const STYLE_ITEMS: [(StyleItem, Text); 8] = [
    (StyleItem::Math, Text::StyleMath),
    (StyleItem::Text, Text::StyleTextMode),
    (StyleItem::Function, Text::StyleFunction),
    (StyleItem::Variable, Text::StyleVariable),
    (StyleItem::GreekSymbol, Text::StyleGreekSymbol),
    (StyleItem::VectorMatrix, Text::StyleVectorMatrix),
    (StyleItem::User1, Text::LabelUser1),
    (StyleItem::User2, Text::LabelUser2),
];

/// The pages of the define dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DefineTab {
    Sizes,
    Styles,
    OtherSize,
    OtherStyle,
}

/// The pages of the settings dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsPage {
    Functions,
    Workspace,
    Clipboard,
    Shortcuts,
}

/// A size the define dialog edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SizeField {
    Full,
    Text,
    Script,
    ScriptScript,
    Symbol,
    SubSymbol,
    User1,
    User2,
    Step,
}

/// The sizes the define dialog edits, in page order, with their labels.
const SIZE_FIELDS: [(SizeField, Text); 9] = [
    (SizeField::Full, Text::SizeFull),
    (SizeField::Text, Text::SizeBody),
    (SizeField::Script, Text::LabelSubscript),
    (SizeField::ScriptScript, Text::SizeScriptScript),
    (SizeField::Symbol, Text::LabelSymbol),
    (SizeField::SubSymbol, Text::SizeSubSymbol),
    (SizeField::User1, Text::SizeUser1),
    (SizeField::User2, Text::SizeUser2),
    (SizeField::Step, Text::SizeStep),
];

/// The style slots the define dialog edits, in preset order, with their labels.
const SLOT_FIELDS: [(Text, usize); 9] = [
    (Text::StyleTextMode, 0),
    (Text::StyleFunction, 1),
    (Text::StyleVariable, 2),
    (Text::SlotLowercaseGreek, 3),
    (Text::LabelSymbol, 4),
    (Text::SlotVector, 5),
    (Text::SlotNumber, 6),
    (Text::LabelUser1, 7),
    (Text::LabelUser2, 8),
];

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
        // The editor takes MathType's own look (manual 6.9, toolbar figure): grey panels,
        // raised buttons, navy for the one selected thing, white canvas. Fixed to the light
        // theme whatever the desktop says.
        cc.egui_ctx.set_theme(egui::ThemePreference::Light);
        cc.egui_ctx
            .set_visuals_of(egui::Theme::Light, mathtype_visuals());
        cc.egui_ctx
            .style_mut_of(egui::Theme::Light, mathtype_spacing);
        // Canvas and exports share one face set and one metric source, so both draw the same
        // shapes from the same faces.
        let metrics = FaceMetrics::load();
        let presets = mt_style_preset::builtins().to_vec();
        let mut startup_failures = Vec::new();
        if cfg!(windows) {
            let mut legacy_dirs = Vec::new();
            if let Ok(cwd) = std::env::current_dir() {
                legacy_dirs.push(cwd);
            }
            if let Ok(exe) = std::env::current_exe() {
                if let Some(parent) = exe.parent() {
                    legacy_dirs.push(parent.to_path_buf());
                }
            }
            if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
                .map(std::path::PathBuf::from)
                .filter(|path| path.is_absolute())
            {
                legacy_dirs.push(xdg.join("mathtype-rs"));
            }
            if let Some(home) = std::env::var_os("HOME") {
                legacy_dirs.push(
                    std::path::PathBuf::from(home)
                        .join(".local")
                        .join("share")
                        .join("mathtype-rs"),
                );
            }
            if let Some(data) = library::data_dir() {
                match library::migrate_legacy_files(&data, &legacy_dirs) {
                    Ok(migrated) if !migrated.is_empty() => {
                        eprintln!(
                            "{}",
                            t!(
                                Text::StartupMigrated,
                                files = migrated.join(t!(Text::SepList))
                            )
                        );
                    }
                    Ok(_) => {}
                    Err(error) => {
                        startup_failures.push(t!(Text::StartupMigrationFailed, error = error));
                    }
                }
            }
        }
        let settings_path = settings::default_path();
        let settings = settings::Settings::load(&settings_path).unwrap_or_else(|error| {
            startup_failures.push(t!(Text::StartupSettingsUnreadable, error = error));
            settings::Settings::default()
        });
        let new_equation_path = settings::new_equation_path();
        let (new_equation, new_equation_failure) = load_new_equation(&new_equation_path);
        if let Some(failure) = new_equation_failure {
            startup_failures.push(failure);
        }
        let current = new_equation.clone();
        let style = current.layout_style();
        let mut editor = Editor::new();
        editor.set_recognized_functions(settings.functions.clone());
        editor.set_typing_font(current.styles.variable);
        let library = library::Library::load_default().unwrap_or_else(|error| {
            let empty = library::Library {
                path: library::default_path(),
                ..Default::default()
            };
            eprintln!("{}", t!(Text::StartupLibraryUnreadable, error = error));
            empty
        });
        let library_path = library.path.display().to_string();
        let (small_bar, small_bar_report) = small_bar::SmallBar::load_default();
        let message = if startup_failures.is_empty() {
            small_bar_report.message().map(|text| StatusMessage {
                text,
                kind: MessageKind::Failure,
            })
        } else {
            Some(StatusMessage {
                text: startup_failures.join("\n"),
                kind: MessageKind::Failure,
            })
        };
        Self {
            editor,
            metrics,
            style,
            presets,
            current,
            new_equation,
            current_stream_preferences: None,
            preferences_changed: false,
            settings,
            settings_path,
            new_equation_path,
            settings_page: None,
            help: help::Help::default(),
            shortcut_page: shortcuts::Page::default(),
            function_input: String::new(),
            function_message: None,
            preset_load_dialog: false,
            preset_load_path: String::new(),
            preset_load_use_for_new: true,
            preset_save_dialog: false,
            preset_save_path: String::new(),
            show_side_panel: false,
            show_symbol_row: true,
            show_template_row: true,
            show_category_tabs: true,
            show_category_bar: true,
            display_size: DisplaySize::default(),
            library,
            small_bar,
            library_name: String::new(),
            library_query: String::new(),
            preset_path: "preset.ini".to_owned(),
            library_path,
            // Trig first: a middle tab leaves its neighbours visible.
            category: DEFAULT_CATEGORY,
            zoom: DEFAULT_ZOOM,
            zoom_custom: DEFAULT_ZOOM,
            canvas_scroll: Vec2::ZERO,
            scroll_sideways: false,
            show_all: false,
            show_nesting: false,
            show_ruler: true,
            ruler_unit: RulerUnit::Point,
            ink: cc.egui_ctx.global_style().visuals.text_color(),
            textures: std::cell::RefCell::default(),
            message,
            hover_hint: None,
            toolbar_has_focus: false,
            last_toolbar_focus: None,
            tab_shortcut: false,
            path: None,
            dirty: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            exit_prompt: false,
            web_dialog: false,
            web_docx: String::new(),
            web_out: String::new(),
            save_shape: SaveShape::New,
            original_object: None,
            object_lost: Vec::new(),
            save_as_dialog: false,
            save_path_input: String::new(),
            save_as_format: SaveFormat::default(),
            open_dialog: false,
            open_path_input: String::new(),
            recent: recent::Recent::load_default(),
            pending: None,
            unsaved_prompt: false,
            matrix_dialog: false,
            matrix_rows_input: 1,
            matrix_columns_input: 1,
            matrix_input_shape: (0, 0),
            matrix_input_path: None,
            symbol_dialog: false,
            symbol_face: Font::Upright,
            symbol_faces: Vec::new(),
            symbol_chars: Vec::new(),
            symbol_page: 0,
            symbol_selected: None,
            hand_off: false,
            define: None,
            other_size_pt: 12.0,
            define_spacing: None,
            spacing_use_for_new: false,
            line_dialog: false,
            line_spacing_pt: 12.0,
            fence_dialog: false,
        }
    }

    /// Open on the equation stored in `path`; the file is rewritten whenever the user saves, so
    /// the path stands even when the equation could not be read.
    fn editing(
        cc: &eframe::CreationContext<'_>,
        path: std::path::PathBuf,
        cancelled: Arc<AtomicBool>,
        size: Option<f64>,
    ) -> Self {
        let mut app = Self::new(cc);
        app.cancelled = cancelled;
        app.hand_off = true;
        // A file that cannot be read or parsed is reported by the status bar on the first frame;
        // the editor still opens, empty.
        if let Err(message) = app.load_equation(&path) {
            app.fail(message);
        } else if !app.object_lost.is_empty() {
            app.report(t!(
                Text::LoadKeptRecords,
                count = app.object_lost.len(),
                fields = app.object_lost_fields()
            ));
        }
        // The object this equation lives in lays it out at its own size, which is not whatever
        // this window's new-equation preset happens to be.
        if let Some(preset) = size.and_then(handoff_preset) {
            app.install_current(preset, false);
        }
        app.path = Some(path);
        app
    }

    /// Read the equation stored in `path` into the editor, reporting why it could not. Nothing is
    /// pointed at the file here, so a failed read leaves the open equation and its path alone.
    fn load_equation(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = std::fs::read(path)
            .map_err(|error| t!(Text::LoadCannotRead, path = path.display(), error = error))?;
        let (format, data) = equation_file(&bytes);
        let parsed = (format == Format::Mtef)
            .then(|| {
                mt_mtef::read(&data).map_err(|message| {
                    t!(
                        Text::LoadCannotParse,
                        path = path.display(),
                        message = message
                    )
                })
            })
            .transpose()?;
        let math = match &parsed {
            Some(parsed) => parsed.math.clone(),
            None => read_math(&data, format).map_err(|message| {
                t!(
                    Text::LoadCannotParse,
                    path = path.display(),
                    message = message
                )
            })?,
        };
        // The editor takes the equation first: setting it also resets its typing state, so the
        // adopted preferences below must come after it.
        self.editor.set_math(math);
        self.save_shape = save_shape_of(&bytes, format);
        // The equation's own preferences come with its stream, so the canvas typesets it the
        // way it was saved and an untouched save writes them back unchanged.
        let preferences = (format == Format::Mtef)
            .then(|| stream_preferences(&data))
            .flatten();
        match preferences {
            Some(preferences) => {
                let preset = mt_style_preset::from_preferences(&preferences);
                self.install_current(preset, false);
                self.current_stream_preferences = Some(preferences);
            }
            None => {
                self.current_stream_preferences = None;
                self.preferences_changed = false;
                self.editor.set_typing_font(self.current.styles.variable);
            }
        }
        self.object_lost = parsed
            .as_ref()
            .map_or_else(Vec::new, |parsed| parsed.report.losses.clone());
        self.original_object = (format == Format::Mtef).then_some(bytes);
        Ok(())
    }

    /// Open the equation file at `path` in place of the one being edited (manual 6.9, 8.3.1
    /// Open). The editor holds one equation, so the file replaces it rather than opening a window.
    fn open(&mut self, path: std::path::PathBuf) {
        let path = absolute_path(path);
        if let Err(message) = self.load_equation(&path) {
            self.fail(message);
            return;
        }
        self.path = Some(path.clone());
        self.dirty = false;
        // A scroll offset is a place in the equation that was open, not a view setting like the
        // zoom, so the file that replaces it starts from its top-left corner.
        self.canvas_scroll = Vec2::ZERO;
        self.recent.record(&path);
        if !self.object_lost.is_empty() {
            self.report(t!(
                Text::OpenedWithLoss,
                path = path.display(),
                count = self.object_lost.len(),
                fields = self.object_lost_fields()
            ));
        } else {
            self.report(t!(Text::StatusOpened, path = path.display()));
        }
    }

    /// Open a new, empty equation window (manual 6.9, 8.3.1 New). A window holds one equation, so
    /// a new equation is a new window rather than a cleared one, and the equation being edited
    /// stays where it is, unsaved changes included.
    fn new_window(&mut self) {
        let program = std::env::current_exe();
        self.new_window_to(|| {
            let editor = program
                .as_ref()
                .map_err(|error| std::io::Error::new(error.kind(), error.to_string()))?;
            std::process::Command::new(editor)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map(|_| ())
        });
    }

    /// Start a window through `spawn`, which a test replaces so it can count the windows opened.
    fn new_window_to(&mut self, spawn: impl Fn() -> std::io::Result<()>) {
        match spawn() {
            Ok(()) => self.report(t!(Text::StatusNewWindow).to_owned()),
            Err(error) => self.fail(t!(Text::StatusNewWindowFailed, error = error)),
        }
    }

    /// Run `action`, asking first when the equation has unsaved changes.
    fn guard(&mut self, action: Pending) {
        if self.dirty {
            self.pending = Some(action);
            self.unsaved_prompt = true;
        } else {
            self.run_pending(action);
        }
    }

    fn run_pending(&mut self, action: Pending) {
        match action {
            Pending::OpenDialog => self.open_dialog = true,
            Pending::Open(path) => self.open(path),
        }
    }

    /// Carry the waiting action out with the changes thrown away. The action itself decides the
    /// dirty flag: opening a dialog leaves the equation, and its changes, where they were.
    fn discard_pending(&mut self) {
        self.unsaved_prompt = false;
        if let Some(action) = self.pending.take() {
            self.run_pending(action);
        }
    }

    /// Carry out the action that waited for the unsaved equation, once it is saved or dropped.
    fn resume_pending(&mut self) {
        if self.dirty {
            return;
        }
        if let Some(action) = self.pending.take() {
            self.unsaved_prompt = false;
            self.run_pending(action);
        }
    }

    /// Write the equation back where it came from; an equation composed here is saved as a
    /// MathType object, the format every other MathType user opens. An equation with no file yet
    /// asks for one, the way an untitled equation does (manual 6.9, 8.3.1 Save).
    fn save(&mut self) {
        let Some(path) = self.path.clone() else {
            self.ask_for_save_path();
            return;
        };
        if self.dirty && !self.object_lost.is_empty() {
            self.fail(t!(
                Text::SaveOverwriteLoss,
                count = self.object_lost.len(),
                fields = self.object_lost_fields()
            ));
            return;
        }
        let preferences = self.current_preferences();
        let generated = || {
            equation_save_bytes(
                self.editor.math(),
                &self.save_shape,
                self.original_object.as_deref(),
                &preferences,
            )
        };
        let unedited_mtef = !self.dirty
            && !self.object_lost.is_empty()
            && matches!(
                self.save_shape,
                SaveShape::File {
                    format: Format::Mtef,
                    ..
                }
            );
        let (bytes, losses) = if unedited_mtef {
            (
                self.original_object
                    .clone()
                    .unwrap_or_else(|| generated().0),
                Vec::new(),
            )
        } else {
            generated()
        };
        match std::fs::write(&path, &bytes) {
            Ok(()) => {
                self.dirty = false;
                if matches!(
                    self.save_shape,
                    SaveShape::File {
                        format: Format::Mtef,
                        ..
                    }
                ) {
                    self.original_object = Some(bytes.clone());
                }
                if losses.is_empty() {
                    self.report(t!(Text::StatusSavedTo, path = path.display()));
                } else {
                    self.report(t!(
                        Text::StatusSavedWithLoss,
                        path = path.display(),
                        count = losses.len(),
                        fields = Loss::fields(&losses).join(t!(Text::SepList))
                    ));
                }
                self.resume_pending();
            }
            Err(error) => self.fail(t!(Text::StatusSaveFailed, error = error)),
        }
    }

    /// Open the Save As dialog, seeded from the file the equation came from.
    fn ask_for_save_path(&mut self) {
        if self.save_path_input.trim().is_empty() {
            // A hand-off session's file belongs to the document, so the copy starts from a name
            // of its own rather than from that file.
            self.save_path_input = match &self.path {
                Some(path) if !self.hand_off => path.display().to_string(),
                _ => "equation.bin".to_owned(),
            };
        }
        self.save_as_format = match self.save_shape {
            SaveShape::File {
                format: Format::Latex,
                ..
            } => SaveFormat::Latex,
            SaveShape::File {
                format: Format::MathMl,
                ..
            } => SaveFormat::MathMl,
            SaveShape::File {
                format: Format::Omml,
                ..
            } => SaveFormat::Omml,
            SaveShape::File {
                format: Format::Mtef,
                compound,
                ..
            } => {
                if compound {
                    SaveFormat::Object
                } else {
                    SaveFormat::Stream
                }
            }
            SaveShape::File {
                format: Format::Svg | Format::Png | Format::Emf | Format::Eps,
                ..
            }
            | SaveShape::New => SaveFormat::Object,
        };
        self.save_as_dialog = true;
    }

    /// Save As (manual 6.9, 8.3.1): write the equation to `path` in `format`, which the session
    /// then saves back to. In a hand-off session the copy is all that happens — the file the
    /// document reads back keeps what it had, and the equation stays marked as changed.
    fn save_as(&mut self, path: std::path::PathBuf, format: SaveFormat) {
        let path = absolute_path(path);
        let (bytes, losses) = match self.save_as_bytes(format) {
            Ok(written) => written,
            Err(message) => {
                self.fail(t!(Text::StatusSaveAsFailed, message = message));
                return;
            }
        };
        if let Err(error) = std::fs::write(&path, &bytes) {
            self.fail(t!(
                Text::StatusSaveAsWriteFailed,
                path = path.display(),
                error = error
            ));
            self.pending = None;
            return;
        }
        self.recent.record(&path);
        if losses.is_empty() {
            self.report(t!(Text::StatusSavedAs, path = path.display()));
        } else {
            self.report(t!(
                Text::StatusSavedAsWithLoss,
                path = path.display(),
                count = losses.len(),
                fields = Loss::fields(&losses).join(t!(Text::SepList))
            ));
        }
        if self.hand_off {
            return;
        }
        self.path = Some(path);
        self.save_shape = format.shape();
        self.original_object = (format == SaveFormat::Object).then_some(bytes);
        // The copy was generated from the tree, so it carries no skipped records.
        self.object_lost = Vec::new();
        self.dirty = false;
        self.resume_pending();
    }

    /// The bytes Save As writes for the current equation, with what the format could not carry.
    fn save_as_bytes(&self, format: SaveFormat) -> Result<(Vec<u8>, Vec<Loss>), String> {
        let preferences = self.current_preferences();
        Ok(match format {
            SaveFormat::Object => {
                let stream = mt_mtef::write_with_preferences(self.editor.math(), &preferences);
                let losses = stream.report.losses;
                let bytes = mt_mtef::ole::create_ole(&stream.value).unwrap_or(stream.value);
                (bytes, losses)
            }
            SaveFormat::Stream => {
                let stream = mt_mtef::write_with_preferences(self.editor.math(), &preferences);
                let losses = stream.report.losses;
                (stream.value, losses)
            }
            SaveFormat::Latex => {
                let written = mt_tex::to_latex(self.editor.math());
                (written.value.into_bytes(), written.report.losses)
            }
            SaveFormat::MathMl => {
                let written = mt_mathml::write(self.editor.math());
                (written.value.into_bytes(), written.report.losses)
            }
            SaveFormat::Omml => {
                let written = mt_omml::write(self.editor.math());
                (written.value.into_bytes(), written.report.losses)
            }
        })
    }

    /// Print the equation (manual 6.9, 8.3.1): render it as PostScript and hand that to the
    /// system's print command. The equation and its saved state stay as they were.
    fn print(&mut self) {
        let postscript = match write_math_with_style(
            self.editor.math(),
            Format::Eps,
            &self.style,
            1.0,
            ink_rgba(self.ink),
        ) {
            Ok(bytes) => bytes,
            Err(message) => {
                self.fail(t!(Text::StatusPrintFailed, message = message));
                return;
            }
        };
        let file =
            std::env::temp_dir().join(format!("mathtype-rs-print-{}.ps", std::process::id()));
        if let Err(error) = std::fs::write(&file, &postscript) {
            self.fail(t!(
                Text::StatusPrintWriteFailed,
                path = file.display(),
                error = error
            ));
            return;
        }
        match send_to_printer(PRINT_COMMAND, &file) {
            // The spooler has the file once it accepts it; a failure keeps it for inspection.
            Ok(()) => {
                let _ = std::fs::remove_file(&file);
                self.report(t!(
                    Text::StatusHandedToPrinter,
                    PRINT_COMMAND = PRINT_COMMAND
                ));
            }
            Err(message) => self.fail(t!(Text::StatusPrintFailed, message = message)),
        }
    }

    /// Make `preset` the current equation's preferences. `changed` says whether this is an edit
    /// of the current equation (a save writes the new preferences) or the stream's own
    /// preferences just read back (a save writes them unchanged).
    fn install_current(&mut self, preset: StylePreset, changed: bool) {
        self.style = preset.layout_style();
        self.editor.set_typing_font(preset.styles.variable);
        self.current = preset;
        self.preferences_changed = changed;
        if changed {
            // The stream's own table no longer stands: a save writes the edited preferences.
            self.current_stream_preferences = None;
        }
    }

    /// Make a preset the current equation's preferences, as choosing it in the menu does.
    fn use_preferences(&mut self, preset: StylePreset) {
        self.install_current(preset, true);
        self.dirty = true;
    }

    /// Switch to `index`-th preset: the layout style is rebuilt, so canvas and exports re-typeset
    /// with the new sizes, spacing and font slots on the next frame.
    fn apply_preset(&mut self, index: usize) {
        let Some(preset) = self.presets.get(index).cloned() else {
            return;
        };
        self.use_preferences(preset);
    }

    /// Restore the current equation's preferences to MathType's factory settings.
    fn factory_preferences(&mut self) {
        self.use_preferences(factory_preset());
        self.report(t!(Text::StatusFactoryRestored).to_owned());
    }

    /// Set the current equation's preferences to the saved new-equation preferences.
    fn load_new_equation_preferences(&mut self) {
        self.use_preferences(self.new_equation.clone());
        self.report(t!(
            Text::StatusLoadedNewPrefs,
            name = self.current.name.clone()
        ));
    }

    /// Save the current equation's preferences as the defaults for new equations.
    fn save_new_equation_preferences(&mut self) {
        let previous = self.new_equation.clone();
        self.new_equation = self.current.clone();
        match self.store_new_equation() {
            Ok(()) => self.report(t!(
                Text::StatusSavedNewPrefs,
                name = self.new_equation.name.clone()
            )),
            Err(message) => {
                // The file the next window reads still holds the old preferences.
                self.new_equation = previous;
                self.fail(t!(Text::StatusNewPrefsSaveFailed, message = message));
            }
        }
    }

    /// Write the new-equation preferences to disk. An empty path, which a test's app carries,
    /// writes nothing.
    fn store_new_equation(&self) -> Result<(), String> {
        if self.new_equation_path.as_os_str().is_empty() {
            return Ok(());
        }
        if let Some(parent) = self.new_equation_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        std::fs::write(&self.new_equation_path, self.new_equation.to_text())
            .map_err(|error| format!("{}: {error}", self.new_equation_path.display()))
    }

    /// Load a preset file into the current equation. With `use_for_new`, it also becomes the
    /// saved preference for new equations.
    fn load_preset_from_file(&mut self, path: &str, use_for_new: bool) {
        let path = path.trim();
        let read = std::fs::read_to_string(path)
            .map_err(|error| error.to_string())
            .and_then(|text| mt_style_preset::parse(&text).map_err(|error| error.to_string()));
        match read {
            Ok(preset) => {
                let name = preset.name.clone();
                self.use_preferences(preset);
                if use_for_new {
                    let previous = self.new_equation.clone();
                    self.new_equation = self.current.clone();
                    if let Err(message) = self.store_new_equation() {
                        self.new_equation = previous;
                        self.fail(t!(Text::StatusNewPrefsSaveFailed, message = message));
                        return;
                    }
                }
                self.report(t!(Text::StatusLoadedPrefs, path = path, name = name));
            }
            Err(message) => self.fail(t!(Text::StatusLoadPrefsFailed, message = message)),
        }
    }

    /// Write the current equation's preferences to a preset file.
    fn save_preset_to_file(&mut self, path: &str) {
        let path = path.trim();
        let preset = self.current.clone();
        match std::fs::write(path, preset.to_text()) {
            Ok(()) => self.report(t!(Text::StatusWrotePrefs, name = preset.name, path = path)),
            Err(error) => self.fail(t!(Text::StatusSavePrefsFailed, error = error)),
        }
    }

    /// The preferences a save or a clipboard payload declares: the loaded stream's own while
    /// the user has not touched them, the stream's with the edits laid over it after a change
    /// to a loaded equation, the current preset's after any change to a new one.
    fn current_preferences(&self) -> mt_mtef::Preferences {
        match &self.current_stream_preferences {
            Some(stream) if !self.preferences_changed => stream.clone(),
            Some(stream) => mt_style_preset::merge_preferences(stream, &self.current),
            None => mt_style_preset::to_preferences(&self.current),
        }
    }

    /// Apply one item of the style menu to the selection or the next keystrokes.
    fn apply_style_item(&mut self, item: StyleItem) {
        let selected = self.editor.selection().is_some();
        match item {
            StyleItem::Math => self.editor.apply_math_style(),
            StyleItem::Text => self.editor.apply_font(Font::Upright),
            StyleItem::Function => self.editor.apply_function_style(),
            StyleItem::Variable => self.editor.apply_font(Font::Italic),
            StyleItem::GreekSymbol => self.editor.apply_greek_style(),
            StyleItem::VectorMatrix => self.editor.apply_font(Font::Bold),
            StyleItem::User1 => self.editor.apply_style_ref(StyleRef::User1),
            StyleItem::User2 => self.editor.apply_style_ref(StyleRef::User2),
            StyleItem::Other => {}
        }
        self.dirty |= selected;
    }

    /// The value of one size the define dialog edits.
    fn size_field(&self, field: SizeField) -> f64 {
        let sizes = self.current.sizes;
        match field {
            SizeField::Full => sizes.full,
            SizeField::Text => sizes.text,
            SizeField::Script => sizes.script,
            SizeField::ScriptScript => sizes.script_script,
            SizeField::Symbol => sizes.symbol,
            SizeField::SubSymbol => sizes.sub_symbol,
            SizeField::User1 => sizes.user1,
            SizeField::User2 => sizes.user2,
            SizeField::Step => sizes.step,
        }
    }

    /// Change one size of the current preset and lay the equation out with it.
    fn set_size_field(&mut self, field: SizeField, value: f64) {
        if !value.is_finite() || value <= 0.0 {
            return;
        }
        let sizes = &mut self.current.sizes;
        match field {
            SizeField::Full => sizes.full = value,
            SizeField::Text => sizes.text = value,
            SizeField::Script => sizes.script = value,
            SizeField::ScriptScript => sizes.script_script = value,
            SizeField::Symbol => sizes.symbol = value,
            SizeField::SubSymbol => sizes.sub_symbol = value,
            SizeField::User1 => sizes.user1 = value,
            SizeField::User2 => sizes.user2 = value,
            SizeField::Step => sizes.step = value,
        }
        self.recompute_style();
    }

    /// Restore the current preset's sizes to the factory table.
    fn factory_sizes(&mut self) {
        self.current.sizes = mt_style_preset::PresetSizes::default();
        self.recompute_style();
    }

    /// Set one style slot of the current preset, by its position in the preset's slot order.
    fn set_slot_font(&mut self, slot: usize, font: Font) {
        if let Some(target) = self.current.styles.slot_mut(slot) {
            *target = font;
            self.recompute_style();
        }
    }

    /// Lay the equation out with the current preset's sizes and slots.
    fn recompute_style(&mut self) {
        self.style = self.current.layout_style();
        self.dirty = true;
        self.preferences_changed = true;
    }

    /// Read a preset file into the list and switch to it.
    fn import_preset(&mut self) {
        let path = self.preset_path.trim().to_owned();
        let read = std::fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|text| mt_style_preset::parse(&text).map_err(|error| error.to_string()));
        match read {
            Ok(preset) => {
                let name = preset.name.clone();
                self.presets.push(preset.clone());
                self.use_preferences(preset);
                self.report(t!(Text::StatusImportedPreset, name = name));
            }
            Err(message) => self.fail(t!(Text::StatusImportPresetFailed, message = message)),
        }
    }

    /// Write the current preset to the path the panel names.
    fn export_preset(&mut self) {
        let preset = &self.current;
        let path = std::path::PathBuf::from(self.preset_path.trim());
        match std::fs::write(&path, preset.to_text()) {
            Ok(()) => self.report(t!(
                Text::StatusExportedPreset,
                name = preset.name,
                path = path.display()
            )),
            Err(error) => self.fail(t!(Text::StatusExportPresetFailed, error = error)),
        }
    }

    /// Save the current equation into the library under the name the panel names.
    fn save_to_library(&mut self) {
        let latex = mt_tex::to_latex(self.editor.math()).value;
        let name = self.library_name.clone();
        self.library.add(&name, &latex);
        match self.library.save() {
            Ok(()) => {
                self.library_name.clear();
                self.report(t!(Text::StatusStoredInLibrary, name = name));
            }
            Err(message) => self.fail(t!(Text::StatusLibrarySaveFailed, message = message)),
        }
    }

    /// Load a whole library file into the panel.
    fn import_library(&mut self) {
        match library::Library::load(self.library_path.trim()) {
            Ok(loaded) => {
                let count = loaded.entries.len();
                self.library = loaded;
                self.report(t!(Text::StatusImportedLibrary, count = count));
            }
            Err(error) => self.fail(t!(Text::StatusImportLibraryFailed, error = error)),
        }
    }

    /// Write the library to the path the panel names.
    fn export_library(&mut self) {
        let path = std::path::PathBuf::from(self.library_path.trim());
        match self.library.save_to(&path) {
            Ok(()) => self.report(t!(Text::StatusWroteLibrary, path = path.display())),
            Err(message) => self.fail(t!(Text::StatusSaveLibraryFailed, message = message)),
        }
    }

    /// Insert one library entry at the caret; used by the list buttons and by canvas drops.
    fn insert_entry(&mut self, entry: &library::LibraryEntry) {
        match library::insert_entry(&mut self.editor, entry) {
            Ok(()) => {
                self.dirty = true;
                self.report(t!(Text::StatusInserted, name = entry.name));
            }
            Err(message) => self.fail(t!(
                Text::StatusInsertFailed,
                name = entry.name,
                message = message
            )),
        }
    }

    /// The preset and formula-library side panel.
    fn draw_side_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading(t!(Text::PanelStylePresets));
        let names: Vec<String> = self
            .presets
            .iter()
            .map(|preset| preset.name.clone())
            .collect();
        let mut selected: Option<usize> = None;
        egui::ComboBox::from_id_salt("preset-select")
            .selected_text(&self.current.name)
            .show_ui(ui, |ui| {
                for (index, name) in names.iter().enumerate() {
                    if ui
                        .selectable_label(self.current.name == *name, name)
                        .clicked()
                    {
                        selected = Some(index);
                    }
                }
            });
        if let Some(index) = selected {
            self.apply_preset(index);
        }
        ui.weak(preset_status(&self.current));
        ui.horizontal(|ui| {
            ui.label(t!(Text::PanelPresetFile));
            ui.add(egui::TextEdit::singleline(&mut self.preset_path).desired_width(120.0));
        });
        ui.horizontal(|ui| {
            if ui.button(t!(Text::PanelImportPreset)).clicked() {
                self.import_preset();
            }
            if ui.button(t!(Text::PanelExportPreset)).clicked() {
                self.export_preset();
            }
        });

        ui.separator();
        ui.heading(t!(Text::PanelFormulaLibrary));
        ui.horizontal(|ui| {
            ui.label(t!(Text::LabelName));
            ui.add(egui::TextEdit::singleline(&mut self.library_name).desired_width(120.0));
            if ui.button(t!(Text::PanelSaveEquation)).clicked() {
                self.save_to_library();
            }
        });
        ui.horizontal(|ui| {
            ui.label(t!(Text::PanelSearchLibrary));
            ui.add(
                egui::TextEdit::singleline(&mut self.library_query)
                    .desired_width(120.0)
                    .hint_text(t!(Text::PanelSearchHint)),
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
                    if ui.small_button(t!(Text::ButtonDelete)).clicked() {
                        self.library.remove(*index);
                        let _ = self.library.save();
                    }
                });
                ui.weak(&entry.latex);
            }
        });
        ui.horizontal(|ui| {
            ui.label(t!(Text::PanelLibraryFile));
            ui.add(egui::TextEdit::singleline(&mut self.library_path).desired_width(120.0));
        });
        ui.horizontal(|ui| {
            if ui.button(t!(Text::PanelImportLibrary)).clicked() {
                self.import_library();
            }
            if ui.button(t!(Text::PanelSaveLibrary)).clicked() {
                self.export_library();
            }
        });
    }

    fn apply_palette_item(&mut self, item: PaletteItem) {
        self.dirty = true;
        shortcuts::apply_item(&mut self.editor, item);
    }

    /// The equation's bytes in `format`, following the active preset.
    ///
    /// A stream export declares the preset as its equation preferences, so a MathType reader
    /// re-typesets the equation with the same sizes and style slots.
    fn preset_bytes(&self, format: Format) -> Result<Vec<u8>, String> {
        if format == Format::Mtef {
            return Ok(mt_mtef::write_with_preferences(
                self.editor.math(),
                &self.current_preferences(),
            )
            .value);
        }
        write_math_with_style(
            self.editor.math(),
            format,
            &self.style,
            3.0,
            ink_rgba(self.ink),
        )
    }

    /// Put the selection on the clipboard in the format the preferences select, or the whole
    /// equation when nothing is selected (manual 6.9, 8.3.2).
    fn copy(&mut self) {
        let preferences = self.current_preferences();
        let formats = settings::ClipboardTargets::only(self.settings.clipboard);
        self.copy_to(|math| clipboard::copy(math, &preferences, formats));
    }

    /// Copy through `copy`, the clipboard handed in so a test can say what reached it.
    fn copy_to(&mut self, copy: impl Fn(&mt_core::Math) -> Result<(), String>) {
        let selection = self.editor.selected_math();
        let whole = selection.is_none();
        let math = selection.unwrap_or_else(|| self.editor.math().clone());
        match copy(&math) {
            Ok(()) if whole => self.report(t!(Text::StatusCopiedAll).to_owned()),
            Ok(()) => self.report(t!(Text::StatusCopiedSelection).to_owned()),
            Err(message) => self.fail(t!(Text::StatusCopyFailed, message = message)),
        }
    }

    /// Copy the selection and delete it. A clipboard that refuses leaves the equation alone.
    fn cut(&mut self) {
        let preferences = self.current_preferences();
        let formats = settings::ClipboardTargets::only(self.settings.clipboard);
        self.cut_to(|math| clipboard::copy(math, &preferences, formats));
    }

    /// Cut through `copy`, the clipboard handed in so a test can say what reached it.
    fn cut_to(&mut self, copy: impl Fn(&mt_core::Math) -> Result<(), String>) {
        let Some(math) = self.editor.selected_math() else {
            return;
        };
        match copy(&math) {
            Ok(()) => {
                self.dirty |= self.editor.delete_selection();
                self.report(t!(Text::StatusCutSelection).to_owned());
            }
            Err(message) => self.fail(t!(Text::StatusCutFailed, message = message)),
        }
    }

    /// Insert what the clipboard carries at the insertion point, identifying its format.
    fn paste(&mut self) {
        self.paste_from(clipboard::paste);
    }

    /// Paste what `load` reports, the clipboard handed in so a test can say what it holds.
    ///
    /// The equation goes in at the insertion point (manual 6.9, 8.3.2), so pasting again adds a
    /// second copy rather than replacing the equation.
    fn paste_from(&mut self, load: impl Fn() -> Result<clipboard::Paste, String>) {
        match load() {
            Ok(clipboard::Paste::Equation(math)) => {
                if self.editor.insert_math(&math) {
                    self.dirty = true;
                    self.report(t!(Text::StatusPasted).to_owned());
                }
            }
            Ok(clipboard::Paste::Table(rows)) => {
                self.editor.insert_matrix(rows);
                self.dirty = true;
                self.report(t!(Text::StatusPastedMatrix).to_owned());
            }
            Err(message) => self.fail(t!(Text::StatusPasteFailed, message = message)),
        }
    }

    /// Delete the selection without touching the clipboard, as the Delete key does.
    fn clear(&mut self) {
        if self.editor.delete_selection() {
            self.dirty = true;
            self.report(t!(Text::StatusDeletedSelection).to_owned());
        }
    }

    /// Put the caret at the start of the equation and select all of it.
    fn select_all(&mut self) {
        self.editor.select_all();
    }

    /// Put the equation on the clipboard in one of the interchange formats.
    fn copy_as(&mut self, ctx: &egui::Context, format: Format) {
        match self.preset_bytes(format) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                ctx.copy_text(text.clone());
                self.report(t!(Text::StatusCopiedSource, format = format.label()));
            }
            Err(message) => self.fail(t!(Text::StatusCopyFailed, message = message)),
        }
    }

    /// Write the equation to a file in the requested image format.
    fn export(&mut self, format: Format) {
        match self.preset_bytes(format) {
            Ok(bytes) => {
                let path = format!("equation.{}", format.name());
                match std::fs::write(&path, &bytes) {
                    Ok(()) => self.report(t!(
                        Text::StatusExported,
                        format = format.label(),
                        path = path
                    )),
                    Err(error) => self.fail(t!(
                        Text::StatusExportWriteFailed,
                        path = path,
                        error = error
                    )),
                }
            }
            Err(message) => self.fail(t!(Text::StatusExportFailed, message = message)),
        }
    }

    /// Apply events to the equation.
    fn apply_events(&mut self, events: &[egui::Event]) {
        let step = self.nudge_step();
        self.dirty |=
            shortcuts::apply_events(&mut self.editor, &self.settings.shortcuts, events, step);
    }

    /// One micro adjustment in 32nds of a point: a screen pixel at the canvas zoom.
    ///
    /// MathType nudges by one pixel, which is a point at 100% and an eighth of a point at 800%
    /// (manual 5.2, 4.2.3).
    fn nudge_step(&self) -> i32 {
        (32.0 / self.zoom).round().max(1.0) as i32
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let route = route_keyboard(ctx, &self.settings.shortcuts);
        if route.save {
            self.save();
        }
        if route.file {
            for command in
                shortcuts::take_commands(ctx, &self.settings.shortcuts, shortcuts::Scope::Window)
            {
                self.run_window_command(command);
            }
        }
        if !route.equation || self.toolbar_has_focus {
            return;
        }
        // The clipboard and selection shortcuts belong to the equation, so a text field that holds
        // the keyboard keeps its own.
        for command in
            shortcuts::take_commands(ctx, &self.settings.shortcuts, shortcuts::Scope::Canvas)
        {
            self.run_canvas_command(command);
        }
        match clipboard_command(ctx, &self.settings.shortcuts) {
            Some(ClipboardCommand::Cut) => self.cut(),
            Some(ClipboardCommand::Copy) => self.copy(),
            Some(ClipboardCommand::Paste) => self.paste(),
            None => {}
        }
        let events = ctx.input(|input| input.events.clone());
        self.apply_events(&events);
    }

    /// Give the keyboard to the toolbar: the manual's focus shortcuts, then the arrow keys and
    /// Enter while one of its controls holds the focus (manual 6.9, 8.5.5 and 8.6.2).
    fn handle_toolbar_keys(&mut self, ctx: &egui::Context, targets: &ToolbarTargets) {
        if ctx.egui_wants_keyboard_input() {
            self.tab_shortcut = false;
        } else {
            self.toolbar_focus_shortcuts(ctx, targets);
        }
        if let Some(id) = ctx.memory(|memory| memory.focused())
            && let Some((area, index)) = targets.area_of(id)
        {
            self.move_toolbar_focus(ctx, targets, id, area, index);
        }
        self.last_toolbar_focus = ctx.memory(|memory| memory.focused());
        self.toolbar_has_focus = self
            .last_toolbar_focus
            .is_some_and(|id| targets.area_of(id).is_some());
    }

    /// The manual's focus shortcuts: F2 or F5 to the symbol buttons, F6 to the template
    /// buttons, F7 to the Small bar, F8 to the category bar, and Ctrl+F10 followed by a digit
    /// to a category tab.
    fn toolbar_focus_shortcuts(&mut self, ctx: &egui::Context, targets: &ToolbarTargets) {
        let focus_first = |targets: &[ToolbarTarget]| {
            if let Some(target) = targets.first() {
                ctx.memory_mut(|memory| memory.request_focus(target.id));
            }
        };
        let keymap = &self.settings.shortcuts;
        let mut tab_shortcut = self.tab_shortcut;
        for command in shortcuts::take_commands(ctx, keymap, shortcuts::Scope::Toolbar) {
            let bar = match command {
                shortcuts::Command::FocusSymbols | shortcuts::Command::FocusSymbolsAlt => {
                    Some(&targets.symbols)
                }
                shortcuts::Command::FocusTemplates => Some(&targets.templates),
                shortcuts::Command::FocusSmallBar => Some(&targets.small_bar),
                shortcuts::Command::FocusCategoryBar => Some(&targets.category),
                _ => None,
            };
            match bar {
                Some(bar) => {
                    focus_first(bar);
                    // A bar shortcut cancels a half-finished Ctrl+F10.
                    tab_shortcut = false;
                }
                None => tab_shortcut = true,
            }
        }
        self.tab_shortcut = tab_shortcut;
        if self.tab_shortcut {
            let digits = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
            ];
            if let Some(index) = digits.iter().position(|key| consume_plain_key(ctx, *key)) {
                if let Some(target) = targets.tabs.get(index) {
                    ctx.memory_mut(|memory| memory.request_focus(target.id));
                }
                self.tab_shortcut = false;
            } else if any_key_pressed(ctx) || ctx.input(|input| input.pointer.any_click()) {
                // Any other key or click cancels the half-finished Ctrl+F10.
                self.tab_shortcut = false;
            }
        }
    }

    /// Move the focus inside the bar holding it, and act on Enter.
    fn move_toolbar_focus(
        &mut self,
        ctx: &egui::Context,
        targets: &ToolbarTargets,
        focused: egui::Id,
        area: ToolbarArea<'_>,
        index: usize,
    ) {
        // egui turns Enter on a focused control into a click, which already opened a palette
        // popup, inserted an entry or switched a category while the toolbar drew. The key is
        // taken here so nothing else acts on it, and the focus moves where the click left off.
        let activated = consume_plain_key(ctx, egui::Key::Enter);
        // Enter on a palette button opens its popup. Once the popup is open, its first cell
        // takes the focus, whether the popup was opened by key or taken over from the pointer.
        if let Some(popup) = targets
            .popup
            .as_ref()
            .filter(|popup| popup.button_id == focused)
            && let Some(first) = popup.cells.first()
        {
            ctx.memory_mut(|memory| memory.request_focus(first.id));
            // The focus moves into the popup here; an arrow pressed on the same frame must not
            // also move it by egui's own geometric search.
            for key in [
                egui::Key::ArrowLeft,
                egui::Key::ArrowRight,
                egui::Key::ArrowUp,
                egui::Key::ArrowDown,
            ] {
                consume_plain_key(ctx, key);
            }
            ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
            return;
        }
        let direction = if consume_plain_key(ctx, egui::Key::ArrowLeft) {
            Some(FocusStep::Left)
        } else if consume_plain_key(ctx, egui::Key::ArrowRight) {
            Some(FocusStep::Right)
        } else if consume_plain_key(ctx, egui::Key::ArrowUp) {
            Some(FocusStep::Up)
        } else if consume_plain_key(ctx, egui::Key::ArrowDown) {
            Some(FocusStep::Down)
        } else {
            None
        };
        if let Some(direction) = direction {
            let next = match area {
                ToolbarArea::Buttons(targets) | ToolbarArea::Tabs(targets) => {
                    step_index(targets, index, direction)
                }
                ToolbarArea::Cells(targets) => neighbour_cell(targets, index, direction),
            };
            if let Some(next) = next {
                ctx.memory_mut(|memory| memory.request_focus(next));
            }
            // The move is settled here; egui must not also move the focus by its own
            // geometric search.
            ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
        if activated {
            let action = match area {
                ToolbarArea::Buttons(targets) | ToolbarArea::Tabs(targets) => targets[index].action,
                ToolbarArea::Cells(targets) => targets[index].action,
            };
            match action {
                // The click toggled the popup; the rule above or the next frame moves the
                // focus into it.
                ToolbarAction::Palette => {}
                // The click inserted the entry; the keyboard goes back to the equation.
                ToolbarAction::Item => {
                    if let Some(popup) = targets.popup_of(focused) {
                        egui::Popup::close_id(ctx, popup.popup_id);
                    }
                    clear_keyboard_focus(ctx);
                }
                // The click switched the category; the tab keeps the focus.
                ToolbarAction::Category => {}
            }
        }
    }

    /// Lay the current equation out once per frame; drawing and hit testing share the result.
    fn geometry(&self) -> (LayoutBox, Vec<RowAnchor>) {
        layout_with_anchors(self.editor.math(), &self.metrics, &self.canvas_style())
    }

    /// The layout style the canvas draws with, zoom included.
    fn canvas_style(&self) -> LayoutStyle {
        zoomed_style(&self.style, self.zoom)
    }

    /// Set the canvas zoom, keeping it inside the range the View menu's custom level accepts.
    fn set_zoom(&mut self, zoom: f32) {
        let clamped = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        if (clamped - zoom).abs() > f32::EPSILON {
            self.report(t!(
                Text::ZoomClamped,
                ZOOM_MIN = format!("{value:.2}", value = ZOOM_MIN),
                ZOOM_MAX = format!("{value:.2}", value = ZOOM_MAX),
                clamped = format!("{value:.2}", value = clamped)
            ));
        }
        self.zoom = clamped;
        self.zoom_custom = clamped;
    }

    /// Record a failure for the status bar's message area.
    fn fail(&mut self, message: String) {
        self.message = Some(StatusMessage {
            text: message,
            kind: MessageKind::Failure,
        });
    }

    /// Set the whole-table alignment of the table around the caret.
    fn align_matrix(&mut self, side: Side) {
        if self.editor.set_align(side) {
            self.dirty = true;
        } else {
            self.report(t!(Text::StatusNotInTable).to_owned());
        }
    }

    /// Set whether the equation sits inline in the host document rather than on a line of its
    /// own.
    fn set_inline(&mut self, inline: bool) {
        if self.editor.set_inline(inline) {
            self.dirty = true;
        }
    }

    /// Clear the position offsets of the selected items, as Reset Nudge does (manual 8.3.5).
    fn reset_nudge_selection(&mut self) {
        if self.editor.reset_nudge() {
            self.dirty = true;
        }
    }

    /// The Format menu: table and stack alignment, then the inline placement checkbox.
    fn format_choices(&mut self, ui: &mut egui::Ui) {
        let current = self.editor.table_alignment();
        for (side, label, command, hint) in COLUMN_ALIGNMENTS {
            let text = self.settings.shortcuts.labelled(t!(label), command);
            let active = current.is_some_and(|(align, _)| align == side);
            if ui
                .selectable_label(active, text)
                .on_hover_text(t!(hint))
                .clicked()
            {
                self.align_matrix(side);
                ui.close();
            }
        }
        ui.separator();
        for (label, hint, vertical) in [
            (
                t!(Text::StackAlignTop),
                t!(Text::StackAlignTopHint),
                VerticalAlign::Top,
            ),
            (
                t!(Text::StackAlignMiddle),
                t!(Text::StackAlignMiddleHint),
                VerticalAlign::Center,
            ),
            (
                t!(Text::StackAlignBottom),
                t!(Text::StackAlignBottomHint),
                VerticalAlign::Bottom,
            ),
        ] {
            let active = current.is_some_and(|(_, align)| align == vertical);
            if ui
                .selectable_label(active, label)
                .on_hover_text(hint)
                .clicked()
            {
                self.stack_align_matrix(vertical);
                ui.close();
            }
        }
        ui.separator();
        let in_table = self.editor.table().is_some();
        ui.add_enabled_ui(in_table, |ui| {
            ui.menu_button(t!(Text::CategoryMatrices), |ui| {
                for (label, hint, above) in [
                    (
                        t!(Text::MatrixInsertRowAbove),
                        t!(Text::MatrixInsertRowAboveHint),
                        true,
                    ),
                    (
                        t!(Text::MatrixInsertRowBelow),
                        t!(Text::MatrixInsertRowBelowHint),
                        false,
                    ),
                ] {
                    if ui.button(label).on_hover_text(hint).clicked() {
                        self.insert_matrix_row(above);
                        ui.close();
                    }
                }
                for (label, hint, left) in [
                    (
                        t!(Text::MatrixInsertColumnLeft),
                        t!(Text::MatrixInsertColumnLeftHint),
                        true,
                    ),
                    (
                        t!(Text::MatrixInsertColumnRight),
                        t!(Text::MatrixInsertColumnRightHint),
                        false,
                    ),
                ] {
                    if ui.button(label).on_hover_text(hint).clicked() {
                        self.insert_matrix_column(left);
                        ui.close();
                    }
                }
                ui.separator();
                if ui
                    .button(t!(Text::MatrixDeleteRow))
                    .on_hover_text(t!(Text::MatrixDeleteRowHint))
                    .clicked()
                {
                    self.delete_matrix_row();
                    ui.close();
                }
                if ui
                    .button(t!(Text::MatrixDeleteColumn))
                    .on_hover_text(t!(Text::MatrixDeleteColumnHint))
                    .clicked()
                {
                    self.delete_matrix_column();
                    ui.close();
                }
                ui.separator();
                if ui
                    .button(t!(Text::MatrixModify))
                    .on_hover_text(t!(Text::MatrixModifyHint))
                    .clicked()
                {
                    self.open_matrix_dialog();
                    ui.close();
                }
            });
        });
        ui.separator();
        if ui
            .button(t!(Text::MenuLineSpacing))
            .on_hover_text(t!(Text::MenuLineSpacingHint))
            .clicked()
        {
            self.open_line_dialog();
            ui.close();
        }
        if ui
            .button(t!(Text::MenuDefineSpacing))
            .on_hover_text(t!(Text::MenuDefineSpacingHint))
            .clicked()
        {
            self.open_define_spacing();
            ui.close();
        }
        if ui
            .button(t!(Text::MenuFenceAlignment))
            .on_hover_text(t!(Text::MenuFenceAlignmentHint))
            .clicked()
        {
            self.open_fence_dialog();
            ui.close();
        }
        ui.separator();
        let mut inline = self.editor.inline();
        if ui
            .checkbox(&mut inline, t!(Text::FormatInline))
            .on_hover_text(t!(Text::FormatInlineHint))
            .changed()
        {
            self.set_inline(inline);
        }
        ui.separator();
        let has_selection = self.editor.selection().is_some();
        ui.add_enabled_ui(has_selection, |ui| {
            if ui
                .button(
                    self.settings
                        .shortcuts
                        .labelled(t!(Text::MenuResetNudge), shortcuts::Command::ResetNudge),
                )
                .on_hover_text(t!(Text::MenuResetNudgeHint))
                .clicked()
            {
                self.reset_nudge_selection();
                ui.close();
            }
        });
    }

    /// Set how the table around the caret sits on its line.
    fn stack_align_matrix(&mut self, vertical: VerticalAlign) {
        if self.editor.set_stack_align(vertical) {
            self.dirty = true;
        } else {
            self.report(t!(Text::StatusNotInTable).to_owned());
        }
    }

    /// Insert an empty row above or below the row holding the caret.
    fn insert_matrix_row(&mut self, above: bool) {
        if self.editor.insert_row(above) {
            self.dirty = true;
        } else {
            self.report(t!(Text::StatusNotInMatrix).to_owned());
        }
    }

    /// Insert an empty column left or right of the column holding the caret.
    fn insert_matrix_column(&mut self, left: bool) {
        if self.editor.insert_column(left) {
            self.dirty = true;
        } else {
            self.report(t!(Text::StatusNotInMatrix).to_owned());
        }
    }

    /// Delete the row holding the caret.
    fn delete_matrix_row(&mut self) {
        if self.editor.delete_row() {
            self.dirty = true;
        } else if self.editor.table().is_none() {
            self.report(t!(Text::StatusNotInMatrix).to_owned());
        } else {
            self.report(t!(Text::StatusMatrixOneRow).to_owned());
        }
    }

    /// Delete the column holding the caret.
    fn delete_matrix_column(&mut self) {
        if self.editor.delete_column() {
            self.dirty = true;
        } else if self.editor.table().is_none() {
            self.report(t!(Text::StatusNotInMatrix).to_owned());
        } else {
            self.report(t!(Text::StatusMatrixOneColumn).to_owned());
        }
    }

    /// Bring up the change-matrix dialog for the table around the caret.
    fn open_matrix_dialog(&mut self) {
        let Some(matrix) = self.editor.table() else {
            self.report(t!(Text::StatusNotInMatrix).to_owned());
            return;
        };
        let rows = matrix.row_count();
        let columns = matrix.col_count();
        self.matrix_rows_input = rows as u32;
        self.matrix_columns_input = columns as u32;
        self.matrix_input_shape = (rows, columns);
        self.matrix_input_path = self.editor.table_path();
        self.matrix_dialog = true;
    }

    /// Apply a row and column count chosen in the change-matrix dialog.
    fn resize_matrix(&mut self, rows: usize, columns: usize) {
        let before = self
            .editor
            .table()
            .map(|matrix| (matrix.row_count(), matrix.col_count()));
        if self.editor.set_matrix_size(rows, columns) {
            if before != Some((rows, columns)) {
                self.dirty = true;
            }
        } else {
            self.report(t!(Text::StatusMatrixOneEach).to_owned());
        }
    }

    /// The field categories of the records the MTEF reader could not keep, for status messages.
    fn object_lost_fields(&self) -> String {
        Loss::fields(&self.object_lost).join(t!(Text::SepList))
    }

    /// Record a success for the status bar's message area.
    fn report(&mut self, message: String) {
        self.message = Some(StatusMessage {
            text: message,
            kind: MessageKind::Report,
        });
    }

    /// The bar along the bottom of the window: the message area where successes, failures and
    /// the palette entry under the pointer speak, then the version at the right end.
    fn draw_status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(env!("CARGO_PKG_VERSION")).color(ui.visuals().text_color()),
                );
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let (message, color) = self.status_line(ui.visuals().text_color());
                    ui.add(egui::Label::new(egui::RichText::new(message).color(color)).truncate());
                });
            });
        });
    }

    /// The line the message area shows: the palette entry under the pointer, else the last
    /// message, else nothing.
    fn status_line(&self, plain: Color32) -> (String, Color32) {
        if let Some(hint) = &self.hover_hint {
            return (hint.clone(), plain);
        }
        match &self.message {
            Some(message) => (
                message.text.clone(),
                match message.kind {
                    MessageKind::Report => plain,
                    MessageKind::Failure => MT_FAILURE,
                },
            ),
            None => (String::new(), plain),
        }
    }

    /// The functional styles the Style menu offers, the current one marked, followed by the two
    /// entries that open the define dialog and the ink picker.
    fn style_choices(&mut self, ui: &mut egui::Ui) {
        let shown = current_style(&self.editor);
        for (item, name) in STYLE_ITEMS {
            let hover = match item {
                StyleItem::Math => t!(Text::StyleMathHint),
                StyleItem::Text => t!(Text::StyleTextHint),
                StyleItem::Function => t!(Text::StyleFunctionHint),
                StyleItem::Variable => t!(Text::StyleVariableHint),
                StyleItem::GreekSymbol => t!(Text::StyleGreekSymbolHint),
                StyleItem::VectorMatrix => t!(Text::StyleVectorMatrixHint),
                StyleItem::User1 => t!(Text::StyleUser1Hint),
                StyleItem::User2 => t!(Text::StyleUser2Hint),
                StyleItem::Other => "",
            };
            let response = ui.selectable_label(shown == Some(item), t!(name));
            let response = if hover.is_empty() {
                response
            } else {
                response.on_hover_text(hover)
            };
            if response.clicked() {
                self.apply_style_item(item);
                ui.close();
            }
        }
        ui.separator();
        if ui
            .button(t!(Text::StyleOther))
            .on_hover_text(t!(Text::StyleOtherHint))
            .clicked()
        {
            self.define = Some(DefineTab::OtherStyle);
            ui.close();
        }
        if ui
            .button(t!(Text::StyleDefine))
            .on_hover_text(t!(Text::StyleDefineHint))
            .clicked()
        {
            self.define = Some(DefineTab::Styles);
            ui.close();
        }
        ui.separator();
        let mut changed = false;
        let colour = ui.menu_button(t!(Text::MenuColor), |ui| {
            changed = egui::color_picker::color_picker_color32(
                ui,
                &mut self.ink,
                egui::color_picker::Alpha::Opaque,
            );
        });
        if changed {
            let ink = self.ink;
            self.report(t!(
                Text::StatusColorChanged,
                r = format!("{value:02X}", value = ink.r()),
                g = format!("{value:02X}", value = ink.g()),
                b = format!("{value:02X}", value = ink.b())
            ));
        }
        colour.response.on_hover_text(t!(Text::MenuColorHint));
    }

    /// The size classes and the entries around them that the Size menu offers.
    fn size_choices(&mut self, ui: &mut egui::Ui) {
        let shown = self.editor.typing_style();
        for (style, name) in STYLE_CHOICES {
            if ui
                .selectable_label(shown == Some(style), t!(name))
                .on_hover_text(t!(Text::SizeMenuHint))
                .clicked()
            {
                self.dirty |= apply_style_choice(&mut self.editor, style);
                ui.close();
            }
        }
        ui.separator();
        if ui
            .button(t!(Text::StyleOther))
            .on_hover_text(t!(Text::SizeOtherHint))
            .clicked()
        {
            self.define = Some(DefineTab::OtherSize);
            ui.close();
        }
        let step = self.current.sizes.step;
        if ui
            .button(t!(Text::SizeSmaller))
            .on_hover_text(t!(Text::SizeSmallerHint, step = step))
            .clicked()
        {
            self.editor.adjust_size(-step);
            self.dirty = true;
            ui.close();
        }
        if ui
            .button(t!(Text::SizeLarger))
            .on_hover_text(t!(Text::SizeLargerHint, step = step))
            .clicked()
        {
            self.editor.adjust_size(step);
            self.dirty = true;
            ui.close();
        }
        if ui
            .button(t!(Text::SizeRestore))
            .on_hover_text(t!(Text::SizeRestoreHint))
            .clicked()
        {
            self.editor.reset_size();
            self.dirty = true;
            ui.close();
        }
        if ui
            .button(t!(Text::StyleDefine))
            .on_hover_text(t!(Text::SizeDefineHint))
            .clicked()
        {
            self.define = Some(DefineTab::Sizes);
            ui.close();
        }
        ui.separator();
        let mut full = self.current.sizes.full;
        if ui
            .add(
                egui::Slider::new(&mut full, 8.0..=48.0)
                    .text(t!(Text::SizeEquation))
                    .fixed_decimals(0),
            )
            .on_hover_text(t!(Text::SizeEquationHint))
            .changed()
        {
            self.set_size_field(SizeField::Full, full);
        }
    }

    /// The palette toolbar inside the top panel, MathType's own (manual 6.9, 8.6.1): two rows
    /// of palette buttons, each button showing a few of the glyphs its palette holds; under them
    /// a strip of tabs naming the categories; under the selected tab, that category's entries as
    /// one large bar. A palette button opens its grid in a popup. The keyboard reaches every
    /// button, tab and entry, the way the manual's focus shortcuts do (8.5.5 and 8.6.2).
    fn draw_toolbar(&mut self, ui: &mut egui::Ui) {
        let display = self.display_size;
        // Enter is the activation key here, not Space (manual 6.9, 8.6.2). Taking Space before
        // the controls are drawn keeps egui from reading it as a click on the focused one.
        if self.toolbar_has_focus {
            consume_plain_key(ui.ctx(), egui::Key::Space);
        }
        let mut report = PaletteReport::default();
        let mut targets = ToolbarTargets::default();
        let (symbol_palettes, template_palettes) = split_palettes(palettes());
        let mut button_rows = false;
        if self.show_symbol_row {
            ui.horizontal_wrapped(|ui| {
                for palette in symbol_palettes {
                    let (button, grid) = self.palette_popup(ui, palette, display);
                    targets.symbols.push(button_target(&button));
                    collect_popup(&mut targets, &button, &grid, ui.ctx());
                    report.and(grid);
                }
            });
            button_rows = true;
        }
        if self.show_template_row {
            ui.horizontal_wrapped(|ui| {
                for palette in template_palettes {
                    let (button, grid) = self.palette_popup(ui, palette, display);
                    targets.templates.push(button_target(&button));
                    collect_popup(&mut targets, &button, &grid, ui.ctx());
                    report.and(grid);
                }
            });
            button_rows = true;
        }
        if button_rows {
            ui.separator();
        }
        targets.small_bar = self.draw_small_bar(ui, display);
        if self.show_category_tabs || self.show_category_bar {
            ui.separator();
        }
        // Tabs: Algebra, Derivs, Statistics, Matrices, Sets, Trig, Geometry, the seven
        // category palettes. The selected one is navy with white text.
        if self.show_category_tabs {
            ui.horizontal_wrapped(|ui| {
                for (index, palette) in category_palettes().iter().enumerate() {
                    // The category tabs take the short label; the seven categories spell it the
                    // same as the full name today.
                    let label = palette_text::palette_short(palette.id);
                    let response = mathtype_tab(ui, &label, self.category == index);
                    targets.tabs.push(ToolbarTarget {
                        id: response.id,
                        rect: response.rect,
                        action: ToolbarAction::Category,
                    });
                    if response.clicked() {
                        self.category = index;
                    }
                }
            });
        }
        if self.show_category_bar {
            let categories = category_palettes();
            let category = &categories[self.category.min(categories.len() - 1)];
            let category_rows = palette_rows(
                std::slice::from_ref(category),
                Pos2::ZERO,
                ui.available_width(),
                display,
                &self.metrics,
                PaletteGrid::Category,
            );
            let category_height = palette_rows_height(&category_rows);
            let mut category_report = PaletteReport::default();
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), category_height + 4.0),
                egui::Layout::left_to_right(egui::Align::Min),
                |ui| {
                    category_report = draw_palette_rows(
                        ui,
                        &category_rows,
                        &self.metrics,
                        &self.textures,
                        display,
                    );
                },
            );
            targets.category = category_report
                .cells
                .iter()
                .map(|cell| ToolbarTarget {
                    id: cell.id,
                    rect: cell.rect,
                    action: ToolbarAction::Item,
                })
                .collect();
            report.and(category_report);
        }
        // A palette entry under the pointer speaks in the status bar until the pointer leaves.
        self.hover_hint = report.hovered;
        if let Some(item) = report.chosen {
            self.apply_palette_item(item);
        }
        self.handle_toolbar_keys(ui.ctx(), &targets);
    }

    /// The Small bar: a canvas selection dropped on it becomes an entry, and a click inserts
    /// the entry at the caret. Answers the entry cells for the toolbar's keyboard focus.
    fn draw_small_bar(&mut self, ui: &mut egui::Ui, display: DisplaySize) -> Vec<ToolbarTarget> {
        let report = draw_small_bar_contents(
            ui,
            &self.small_bar.entries,
            &self.metrics,
            &self.textures,
            display,
        );
        let targets = report
            .cells
            .iter()
            .map(|cell| ToolbarTarget {
                id: cell.id,
                rect: cell.rect,
                action: ToolbarAction::Item,
            })
            .collect();
        if let Some(math) = report.dropped {
            self.small_bar.add(&math);
            match self.small_bar.save() {
                Ok(()) => self.report(t!(Text::StatusAddedToSmallBar).to_owned()),
                Err(message) => self.fail(t!(Text::StatusSmallBarSaveFailed, message = message)),
            }
        }
        if let Some(index) = report.clicked {
            if let Some(entry) = self.small_bar.entries.get(index) {
                small_bar::insert_entry(&mut self.editor, entry);
                self.dirty = true;
                self.report(t!(Text::StatusInsertedSmallBar).to_owned());
            }
        }
        targets
    }

    /// One palette button with its popup grid, reporting the entry chosen in it and the entry
    /// under the pointer.
    fn palette_popup(
        &self,
        ui: &mut egui::Ui,
        palette: &Palette,
        display: DisplaySize,
    ) -> (egui::Response, PaletteReport) {
        let mut report = PaletteReport::default();
        let response = palette_button(ui, palette, &self.metrics, &self.textures, display);
        if response.hovered() {
            report.hovered = Some(palette_text::palette_name(palette.id));
        }
        let popup = egui::Popup::from_toggle_button_response(&response).gap(4.0);
        let was_open =
            egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
        let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
        // The click's toggle is applied inside `show`, so the popup must be shown every
        // frame: one that never reaches `show` can never open. The closure runs only while
        // the grid is open, so laying the grid out stays an open-only cost.
        let mut grid = PaletteReport::default();
        popup.show(|ui| {
            let width = palette_popup_width(ui.ctx().content_rect().width(), display);
            let rows = palette_rows(
                std::slice::from_ref(palette),
                Pos2::ZERO,
                width,
                display,
                &self.metrics,
                PaletteGrid::Popup,
            );
            grid = draw_palette_rows(ui, &rows, &self.metrics, &self.textures, display);
        });
        // Esc closes an open grid. When the popup had the keyboard, the focus goes back to the
        // button that opened it, so a second Esc can hand it to the equation (manual 6.9,
        // 8.6.2). A popup opened with the pointer never took the keyboard, so closing it leaves
        // the equation the keys.
        let popup_had_focus = self
            .last_toolbar_focus
            .is_some_and(|id| id == response.id || grid.cells.iter().any(|cell| cell.id == id));
        if was_open && escape && popup_had_focus {
            ui.ctx()
                .memory_mut(|memory| memory.request_focus(response.id));
        }
        report.cells = std::mem::take(&mut grid.cells);
        report.and(grid);
        (response, report)
    }

    /// Draw the insertion point where the caret currently sits, blinking on the frame clock.
    fn draw_caret(
        &self,
        painter: &egui::Painter,
        origin: Pos2,
        anchors: &[RowAnchor],
        color: Color32,
    ) {
        paint_caret(
            painter,
            self.editor.cursor(),
            origin,
            anchors,
            self.canvas_style().size as f32,
            color,
        );
    }

    /// 用半透明矩形盖住选区归约后的目标行区间。
    fn draw_selection(
        &self,
        painter: &egui::Painter,
        origin: Pos2,
        anchors: &[RowAnchor],
        color: Color32,
    ) {
        let size = self.canvas_style().size as f32;
        if let Some(span) = selection_span(&self.editor, anchors, origin, size) {
            painter.rect_filled(span, 2.0, color);
        }
    }

    /// Modal asking whether to discard unsaved changes; shown when a close was cancelled.
    /// The export-web dialog: a .docx path in, an output directory out. The editor works on one
    /// equation, so the document to export is named here rather than opened.
    /// The font one style slot of the current preset holds, by slot position.
    fn slot_font(&self, slot: usize) -> Font {
        self.current
            .styles
            .slot(slot)
            .copied()
            .unwrap_or(Font::Upright)
    }

    /// The define dialog: size classes, style slots, an explicit point size and an explicit face.
    fn show_define_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut tab) = self.define else {
            return;
        };
        let mut open = true;
        egui::Window::new(t!(Text::DefineTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (value, label) in [
                        (DefineTab::Sizes, t!(Text::DefineSizes)),
                        (DefineTab::Styles, t!(Text::MenuStyle)),
                        (DefineTab::OtherSize, t!(Text::DefineOtherSize)),
                        (DefineTab::OtherStyle, t!(Text::DefineOtherStyle)),
                    ] {
                        if ui.selectable_label(tab == value, label).clicked() {
                            tab = value;
                        }
                    }
                });
                ui.separator();
                match tab {
                    DefineTab::Sizes => self.define_sizes_page(ui),
                    DefineTab::Styles => self.define_styles_page(ui),
                    DefineTab::OtherSize => self.define_other_size_page(ui),
                    DefineTab::OtherStyle => self.define_other_style_page(ui),
                }
            });
        self.define = open.then_some(tab);
    }

    /// The size classes page: the seven typesizes, the user percentages and the step.
    fn define_sizes_page(&mut self, ui: &mut egui::Ui) {
        ui.label(t!(Text::DefineSizesIntro));
        for (field, label) in SIZE_FIELDS {
            let mut value = self.size_field(field);
            ui.horizontal(|ui| {
                ui.label(t!(label));
                let percent = matches!(field, SizeField::User1 | SizeField::User2);
                let speed = if field == SizeField::Step { 0.1 } else { 0.5 };
                let mut drag = egui::DragValue::new(&mut value)
                    .speed(speed)
                    .range(0.1..=500.0)
                    .fixed_decimals(2);
                if percent {
                    drag = drag.suffix("%");
                } else {
                    drag = drag.suffix(" pt");
                }
                if ui.add(drag).changed() {
                    self.set_size_field(field, value);
                }
            });
        }
        ui.separator();
        if ui
            .button(t!(Text::ButtonFactory))
            .on_hover_text(t!(Text::DefineFactoryHint))
            .clicked()
        {
            self.factory_sizes();
        }
    }

    /// The style slots page: the face each functional style is drawn in.
    fn define_styles_page(&mut self, ui: &mut egui::Ui) {
        ui.label(t!(Text::DefineStylesIntro));
        for (label, slot) in SLOT_FIELDS {
            let current = self.slot_font(slot);
            ui.horizontal(|ui| {
                ui.label(t!(label));
                egui::ComboBox::from_id_salt(format!("style-slot-{slot}"))
                    .selected_text(face_name(current))
                    .show_ui(ui, |ui| {
                        for (font, name) in FACE_CHOICES {
                            if !slot_face(font) {
                                continue;
                            }
                            if ui.selectable_label(current == font, t!(name)).clicked() {
                                self.set_slot_font(slot, font);
                            }
                        }
                    });
            });
        }
    }

    /// The explicit size page.
    fn define_other_size_page(&mut self, ui: &mut egui::Ui) {
        ui.label(t!(Text::DefineOtherSizeIntro));
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.other_size_pt)
                    .speed(0.5)
                    .range(1.0..=200.0)
                    .fixed_decimals(1)
                    .suffix(" pt"),
            );
            if ui.button(t!(Text::ButtonApply)).clicked() {
                let selected = self.editor.selection().is_some();
                self.editor.apply_size(self.other_size_pt);
                self.dirty |= selected;
            }
            if ui
                .button(t!(Text::SizeRestore))
                .on_hover_text(t!(Text::DefineRestoreSizeHint))
                .clicked()
            {
                self.editor.reset_size();
                self.dirty = true;
            }
        });
    }

    /// The explicit face page.
    fn define_other_style_page(&mut self, ui: &mut egui::Ui) {
        ui.label(t!(Text::DefineOtherStyleIntro));
        let shown = current_font(&self.editor);
        let columns = 3;
        egui::Grid::new("other-style-faces")
            .num_columns(columns)
            .spacing([12.0, 3.0])
            .show(ui, |ui| {
                for (index, (font, name)) in FACE_CHOICES.into_iter().enumerate() {
                    if ui.selectable_label(shown == font, t!(name)).clicked() {
                        self.dirty |= apply_font_choice(&mut self.editor, font);
                    }
                    if index % columns == columns - 1 {
                        ui.end_row();
                    }
                }
            });
    }

    /// The settings dialog: functions recognised, workspace appearance, clipboard formats and
    /// custom shortcuts. Each page is reached from its own menu item.
    fn show_settings_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut page) = self.settings_page else {
            return;
        };
        let mut open = true;
        egui::Window::new(t!(Text::SettingsTitle))
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (value, label) in [
                        (SettingsPage::Functions, t!(Text::SettingsFunctions)),
                        (SettingsPage::Workspace, t!(Text::SettingsWorkspace)),
                        (SettingsPage::Clipboard, t!(Text::SettingsClipboard)),
                        (SettingsPage::Shortcuts, t!(Text::SettingsShortcuts)),
                    ] {
                        if ui.selectable_label(page == value, label).clicked() {
                            page = value;
                        }
                    }
                });
                ui.separator();
                match page {
                    SettingsPage::Functions => self.settings_functions_page(ui),
                    SettingsPage::Workspace => self.settings_workspace_page(ui),
                    SettingsPage::Clipboard => self.settings_clipboard_page(ui),
                    SettingsPage::Shortcuts => self.settings_shortcuts_page(ui),
                }
            });
        self.settings_page = open.then_some(page);
    }

    /// The Functions Recognized page: the list, adding and removing names, and the factory list.
    fn settings_functions_page(&mut self, ui: &mut egui::Ui) {
        ui.label(t!(Text::SettingsFunctionsIntro));
        let mut remove = None;
        egui::ScrollArea::vertical()
            .max_height(180.0)
            .show(ui, |ui| {
                for (index, name) in self.settings.functions.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(name);
                        if ui.small_button(t!(Text::CmdDelete)).clicked() {
                            remove = Some(index);
                        }
                    });
                }
            });
        if let Some(index) = remove {
            self.settings.functions.remove(index);
            self.function_message = None;
            self.functions_changed();
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(t!(Text::SettingsNewFunction));
            ui.add(
                egui::TextEdit::singleline(&mut self.function_input)
                    .desired_width(140.0)
                    .hint_text(t!(Text::SettingsFunctionHint)),
            );
            if ui.button(t!(Text::ButtonAdd)).clicked() {
                match settings::validate_function_name(&self.function_input) {
                    Ok(()) => {
                        let name = self.function_input.trim().to_owned();
                        if self.settings.functions.contains(&name) {
                            self.function_message =
                                Some(t!(Text::SettingsFunctionPresent, name = name));
                        } else {
                            self.settings.functions.push(name);
                            self.function_input.clear();
                            self.function_message = None;
                            self.functions_changed();
                        }
                    }
                    Err(message) => self.function_message = Some(message),
                }
            }
            if ui
                .button(t!(Text::SettingsRestoreFunctions))
                .on_hover_text(t!(Text::SettingsRestoreFunctionsHint))
                .clicked()
            {
                self.settings.functions = settings::factory_functions();
                self.function_message = None;
                self.functions_changed();
            }
        });
        if let Some(message) = &self.function_message {
            ui.colored_label(MT_FAILURE, message);
        }
        ui.weak(t!(
            Text::SettingsFunctionCount,
            count = self.settings.functions.len()
        ));
    }

    /// The workspace colours and the empty-slot outline.
    fn settings_workspace_page(&mut self, ui: &mut egui::Ui) {
        ui.label(t!(Text::SettingsWorkspaceIntro));
        let changed = {
            let workspace = &mut self.settings.workspace;
            let mut changed = false;
            for (label, color) in [
                (t!(Text::WorkspaceBackground), &mut workspace.background),
                (t!(Text::WorkspaceSpaces), &mut workspace.spaces),
                (t!(Text::WorkspaceAlignment), &mut workspace.alignment),
                (t!(Text::WorkspaceEmptySlot), &mut workspace.empty_slot),
            ] {
                ui.horizontal(|ui| {
                    ui.label(label);
                    changed |= ui.color_edit_button_srgb(color).changed();
                });
            }
            ui.horizontal(|ui| {
                ui.label(t!(Text::WorkspaceEmptySlotWidth));
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut workspace.empty_slot_width)
                            .speed(0.1)
                            .range(settings::EMPTY_SLOT_WIDTH)
                            .fixed_decimals(1)
                            .suffix(" pt"),
                    )
                    .on_hover_text(t!(Text::WorkspaceEmptySlotWidthHint))
                    .changed();
            });
            changed
        };
        if changed {
            self.store_settings();
        }
    }

    /// The clipboard format Cut and Copy write.
    fn settings_clipboard_page(&mut self, ui: &mut egui::Ui) {
        ui.label(t!(Text::SettingsClipboardIntro));
        let previous = self.settings.clipboard;
        let mut chosen = previous;
        for (format, label) in [
            (settings::ClipboardFormat::Mtef, t!(Text::ClipboardMtef)),
            (settings::ClipboardFormat::Html, t!(Text::ClipboardHtml)),
            (settings::ClipboardFormat::Latex, t!(Text::ClipboardLatex)),
            (settings::ClipboardFormat::Png, t!(Text::ClipboardPng)),
        ] {
            ui.radio_value(&mut chosen, format, label);
        }
        if chosen != previous {
            self.settings.clipboard = chosen;
            self.store_settings();
        }
    }

    /// Push the function list into the editor and save the settings.
    fn functions_changed(&mut self) {
        self.editor
            .set_recognized_functions(self.settings.functions.clone());
        self.store_settings();
    }

    /// Save the settings, reporting a file that cannot be written.
    fn store_settings(&mut self) {
        if let Err(message) = self.settings.save(&self.settings_path) {
            self.fail(t!(Text::StatusSettingsSaveFailed, message = message));
        }
    }

    /// The formula-preference load dialog: a preset file, and whether it also serves new
    /// equations.
    fn show_preset_load_dialog(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut close = false;
        egui::Window::new(t!(Text::PrefsLoadTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(t!(Text::LabelFile));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.preset_load_path).desired_width(260.0),
                    );
                });
                ui.checkbox(&mut self.preset_load_use_for_new, t!(Text::PrefsUseForNew));
                ui.horizontal(|ui| {
                    if ui.button(t!(Text::ButtonLoad)).clicked() {
                        let path = self.preset_load_path.clone();
                        let use_for_new = self.preset_load_use_for_new;
                        self.load_preset_from_file(&path, use_for_new);
                        close = true;
                    }
                    if ui.button(t!(Text::ButtonCancel)).clicked() {
                        close = true;
                    }
                });
            });
        self.preset_load_dialog = open && !close;
    }

    /// The formula-preference save dialog: where the current preferences are written.
    fn show_preset_save_dialog(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut close = false;
        egui::Window::new(t!(Text::PrefsSaveTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(t!(Text::LabelFile));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.preset_save_path).desired_width(260.0),
                    );
                });
                ui.horizontal(|ui| {
                    if ui.button(t!(Text::ButtonSave)).clicked() {
                        let path = self.preset_save_path.clone();
                        self.save_preset_to_file(&path);
                        close = true;
                    }
                    if ui.button(t!(Text::ButtonCancel)).clicked() {
                        close = true;
                    }
                });
            });
        self.preset_save_dialog = open && !close;
    }

    /// The default line spacing the row holding the caret lays out with, in points.
    fn line_spacing_default_pt(&self) -> f64 {
        let spacing = if self.editor.row_uses_matrix_row_spacing() == Some(true) {
            self.style.spacing.matrix_row_spacing
        } else {
            self.style.spacing.line_spacing
        };
        spacing / 100.0 * self.style.size
    }

    /// Open the line spacing dialog on the row holding the caret.
    fn open_line_dialog(&mut self) {
        let Some(current) = self.editor.line_spacing() else {
            self.report(t!(Text::StatusNotInTable).to_owned());
            return;
        };
        self.line_spacing_pt = current.unwrap_or(self.line_spacing_default_pt());
        self.line_dialog = true;
    }

    /// The line spacing dialog: one value for the line holding the caret, applied as it changes.
    fn show_line_dialog(&mut self, ctx: &egui::Context) {
        let mut open = true;
        egui::Window::new(t!(Text::LineSpacingTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(t!(Text::LineSpacingIntro));
                ui.horizontal(|ui| {
                    let changed = ui
                        .add(
                            egui::DragValue::new(&mut self.line_spacing_pt)
                                .speed(0.5)
                                .range(0.1..=500.0)
                                .fixed_decimals(2)
                                .suffix(" pt"),
                        )
                        .on_hover_text(t!(Text::LineSpacingHint))
                        .changed();
                    if changed {
                        self.dirty |= self.editor.set_line_spacing(Some(self.line_spacing_pt));
                    }
                });
                if ui
                    .button(t!(Text::ButtonFactory))
                    .on_hover_text(t!(Text::LineSpacingFactoryHint))
                    .clicked()
                {
                    self.restore_line_spacing_default();
                }
                ui.separator();
                ui.label(match self.editor.line_spacing().flatten() {
                    Some(points) => t!(
                        Text::LineSpacingCurrent,
                        points = format!("{value:.2}", value = points)
                    ),
                    None => t!(Text::LineSpacingDefault).to_owned(),
                });
            });
        self.line_dialog = open;
    }

    /// Clear the row's own line spacing and put the dialog back on the default it now uses.
    fn restore_line_spacing_default(&mut self) {
        self.dirty |= self.editor.set_line_spacing(None);
        self.line_spacing_pt = self.line_spacing_default_pt();
    }

    /// Open the fence alignment dialog on the fence at the caret or in the selection.
    fn open_fence_dialog(&mut self) {
        if self.editor.fence_align().is_none() {
            self.report(t!(Text::StatusNotInFence).to_owned());
            return;
        }
        self.fence_dialog = true;
    }

    /// The fence alignment dialog: three ways to place the delimiters against the line.
    fn show_fence_dialog(&mut self, ctx: &egui::Context) {
        let mut open = true;
        egui::Window::new(t!(Text::FenceAlignTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(t!(Text::FenceAlignIntro));
                let current = self.editor.fence_align();
                for (align, label, hint) in [
                    (
                        mt_core::FenceAlign::Axis,
                        t!(Text::FenceAlignAxisHint),
                        t!(Text::FenceAlignAxisTip),
                    ),
                    (
                        mt_core::FenceAlign::Contents,
                        t!(Text::FenceAlignContentHint),
                        t!(Text::FenceAlignContentTip),
                    ),
                    (
                        mt_core::FenceAlign::Centered,
                        t!(Text::FenceAlignBothHint),
                        t!(Text::FenceAlignBothTip),
                    ),
                ] {
                    if ui
                        .radio(current == Some(align), label)
                        .on_hover_text(hint)
                        .clicked()
                        && self.editor.set_fence_align(align)
                    {
                        self.dirty = true;
                    }
                }
            });
        self.fence_dialog = open;
    }

    fn show_web_dialog(&mut self, ctx: &egui::Context) {
        egui::Window::new(t!(Text::ExportWebTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(t!(Text::ExportWebIntro));
                ui.horizontal(|ui| {
                    ui.label(t!(Text::LabelDocument));
                    ui.text_edit_singleline(&mut self.web_docx);
                });
                ui.horizontal(|ui| {
                    ui.label(t!(Text::ExportWebOutDir));
                    ui.text_edit_singleline(&mut self.web_out);
                });
                ui.horizontal(|ui| {
                    if ui.button(t!(Text::ButtonExport)).clicked() {
                        self.run_web_export();
                    }
                    if ui.button(t!(Text::ButtonCancel)).clicked() {
                        self.web_dialog = false;
                    }
                });
            });
    }

    /// Runs the export named in the dialog; the outcome is reported in the status bar.
    fn run_web_export(&mut self) {
        let input = std::path::PathBuf::from(self.web_docx.trim());
        let outdir = self.web_out.trim().to_owned();
        let result = (|| -> Result<(std::path::PathBuf, Vec<Loss>), String> {
            if input.as_os_str().is_empty() {
                return Err(t!(Text::ExportWebNeedDocument).to_owned());
            }
            let outdir = if outdir.is_empty() {
                input.with_extension("").to_string_lossy().into_owned() + "-web"
            } else {
                outdir
            };
            let outdir = std::path::PathBuf::from(outdir);
            let bytes = std::fs::read(&input).map_err(|error| {
                t!(
                    Text::ExportWebCannotRead,
                    path = input.display(),
                    error = error
                )
            })?;
            let document = mt_docx::Document::open(&bytes).map_err(|error| {
                t!(
                    Text::ExportWebCannotOpen,
                    path = input.display(),
                    error = error
                )
            })?;
            mt_html::export_files(&document, &mt_html::Options::default(), &outdir)
        })();
        match result {
            Ok((page, losses)) => {
                self.web_dialog = false;
                if losses.is_empty() {
                    self.report(t!(Text::StatusExportedWeb, path = page.display()));
                } else {
                    self.report(t!(
                        Text::StatusExportedWebLoss,
                        path = page.display(),
                        count = losses.len(),
                        fields = Loss::fields(&losses).join(t!(Text::SepList))
                    ));
                }
            }
            Err(message) => self.fail(t!(Text::StatusExportWebFailed, message = message)),
        }
    }

    /// Ask before unsaved work is lost. A hand-off session offers to save and exit, because that
    /// is what writes the equation back; discarding leaves the file as it was, which its caller
    /// reads as a cancellation.
    fn show_exit_prompt(&mut self, ctx: &egui::Context) {
        let hand_off = self.path.is_some();
        let mut save = false;
        let mut discard = false;
        egui::Window::new(t!(Text::UnsavedTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(t!(Text::UnsavedExitPrompt));
                ui.horizontal(|ui| {
                    if hand_off && ui.button(t!(Text::UnsavedSaveAndExit)).clicked() {
                        save = true;
                    }
                    if ui
                        .button(if hand_off {
                            t!(Text::UnsavedQuitWithoutSaving)
                        } else {
                            t!(Text::UnsavedDiscard)
                        })
                        .clicked()
                    {
                        discard = true;
                    }
                    if ui.button(t!(Text::UnsavedKeepEditing)).clicked() {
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

    /// Open the insert-symbol dialog (manual 6.9, 8.4.13) on a face this machine can draw.
    fn open_symbol_dialog(&mut self) {
        let available: Vec<Font> = {
            let faces = self.metrics.faces();
            FACE_CHOICES
                .iter()
                .map(|(font, _)| *font)
                .filter(|font| !faces.characters(*font).is_empty())
                .collect()
        };
        self.symbol_faces = available;
        if !self.symbol_faces.contains(&self.symbol_face) {
            self.symbol_face = self.symbol_faces.first().copied().unwrap_or(Font::Upright);
        }
        self.symbol_selected = None;
        self.load_symbol_chars();
        self.symbol_dialog = true;
    }

    /// Read the characters of the browsed face and start at the first page.
    fn load_symbol_chars(&mut self) {
        let chars = self
            .metrics
            .faces()
            .characters(self.symbol_face)
            .into_iter()
            .filter(|ch| !ch.is_whitespace() && !ch.is_control())
            .collect();
        self.symbol_chars = chars;
        self.symbol_page = 0;
    }

    /// Insert `ch` in the browsed face, classified the way typing that character would be.
    fn insert_browsed_symbol(&mut self, ch: char) {
        let class = mt_edit::classify(ch, self.symbol_face).and_then(|node| match node {
            mt_core::Node::Char(symbol) => Some(symbol.class),
            _ => None,
        });
        let Some(class) = class else {
            return;
        };
        self.editor.insert_symbol(ch, class, self.symbol_face);
        self.dirty = true;
        self.symbol_selected = Some(ch);
        self.report(t!(
            Text::StatusInsertedSymbol,
            code = format!("{value:04X}", value = u32::from(ch))
        ));
    }

    /// Draw one grid cell with the face the character will be inserted in, the same way the
    /// canvas draws it.
    fn draw_symbol_cell(&self, painter: &egui::Painter, cell: egui::Rect, ch: char) {
        let math = mt_core::Math::new(mt_core::Node::Char(mt_core::Char::new(
            ch,
            mt_core::Class::Ord,
            self.symbol_face,
        )));
        // Lay the character out at a probe size first, then at the size that fills the cell, so a
        // wide glyph shrinks instead of being clipped.
        let probe = layout(&math, &self.metrics, &LayoutStyle::display(12.0));
        let ink_width = probe.width().max(0.01);
        let ink_height = (probe.height() + probe.depth()).max(0.01);
        let scale = f64::min(
            f64::from(cell.width() - 4.0) / ink_width,
            f64::from(cell.height() - 4.0) / ink_height,
        );
        let size = (12.0 * scale).clamp(3.0, 64.0);
        let boxes = layout(&math, &self.metrics, &LayoutStyle::display(size));
        let origin = Pos2::new(
            cell.center().x - boxes.width() as f32 / 2.0,
            cell.center().y + ((boxes.height() - boxes.depth()) / 2.0) as f32,
        );
        draw_boxes(
            painter,
            &boxes,
            origin,
            &self.metrics,
            DrawStyle::from_ink(self.ink),
            &self.textures,
        );
    }

    /// The Insert Symbol dialog: a face to browse at the top, a page of its characters in the
    /// middle, and what the last inserted character was underneath.
    fn show_symbol_dialog(&mut self, ctx: &egui::Context) {
        let pages = self.symbol_chars.len().div_ceil(SYMBOL_CELLS).max(1);
        let page = self.symbol_page.min(pages - 1);
        let start = page * SYMBOL_CELLS;
        let end = (start + SYMBOL_CELLS).min(self.symbol_chars.len());
        let shown: Vec<char> = self.symbol_chars[start..end].to_vec();
        let mut chosen_face = self.symbol_face;
        let mut clicked: Option<char> = None;
        let mut turned: Option<usize> = None;
        let mut close = false;
        egui::Window::new(t!(Text::SymbolTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(t!(Text::SymbolFace));
                    egui::ComboBox::from_id_salt("symbol-face")
                        .selected_text(face_name(self.symbol_face))
                        .show_ui(ui, |ui| {
                            for font in &self.symbol_faces {
                                ui.selectable_value(&mut chosen_face, *font, face_name(*font));
                            }
                        });
                });
                ui.separator();
                if shown.is_empty() {
                    ui.label(t!(Text::SymbolNoGlyph));
                } else {
                    for row in shown.chunks(SYMBOL_COLUMNS) {
                        ui.horizontal(|ui| {
                            for ch in row {
                                let (cell, response) = ui.allocate_exact_size(
                                    egui::vec2(SYMBOL_CELL, SYMBOL_CELL),
                                    Sense::click(),
                                );
                                let painter = ui.painter();
                                let fill = if self.symbol_selected == Some(*ch) {
                                    MT_NAVY
                                } else {
                                    MT_PAPER
                                };
                                painter.rect_filled(cell, 0.0, fill);
                                paint_bevel(painter, cell, MT_LIGHT, MT_SHADOW);
                                self.draw_symbol_cell(painter, cell, *ch);
                                if response.clicked() {
                                    clicked = Some(*ch);
                                }
                            }
                        });
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(page > 0, egui::Button::new(t!(Text::ButtonPreviousPage)))
                        .clicked()
                    {
                        turned = Some(page - 1);
                    }
                    if ui
                        .add_enabled(
                            page + 1 < pages,
                            egui::Button::new(t!(Text::ButtonNextPage)),
                        )
                        .clicked()
                    {
                        turned = Some(page + 1);
                    }
                    ui.label(t!(
                        Text::SymbolPage,
                        page = page + 1,
                        pages = pages,
                        total = self.symbol_chars.len()
                    ));
                });
                match self.symbol_selected {
                    Some(ch) => {
                        ui.label(t!(
                            Text::SymbolSelected,
                            code = format!("{value:04X}", value = u32::from(ch)),
                            face = face_name(self.symbol_face)
                        ));
                    }
                    None => {
                        ui.label(t!(Text::SymbolHint));
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button(t!(Text::ButtonClose)).clicked() {
                        close = true;
                    }
                });
            });
        if chosen_face != self.symbol_face {
            self.symbol_face = chosen_face;
            self.symbol_selected = None;
            self.load_symbol_chars();
        }
        if let Some(page) = turned {
            self.symbol_page = page;
        }
        if let Some(ch) = clicked {
            self.insert_browsed_symbol(ch);
        }
        if close {
            self.symbol_dialog = false;
        }
    }

    /// The change-matrix dialog: column alignment, row and column counts, cell alignment and
    /// the partition line of every boundary.
    fn show_matrix_dialog(&mut self, ctx: &egui::Context) {
        let Some(matrix) = self.editor.table() else {
            let mut close = false;
            egui::Window::new(t!(Text::MatrixTitle))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(t!(Text::MatrixNoCursor));
                    if ui.button(t!(Text::ButtonClose)).clicked() {
                        close = true;
                    }
                });
            if close {
                self.matrix_dialog = false;
            }
            return;
        };
        let rows = matrix.row_count();
        let columns = matrix.col_count();
        let align = matrix.align;
        let cell_align = matrix.cell_align;
        let single_line_stack = matches!(
            matrix.kind,
            mt_core::MatrixKind::Aligned | mt_core::MatrixKind::Pile
        ) && columns <= 1;
        let row_lines: Vec<LineStyle> = (0..=rows)
            .map(|boundary| matrix.row_lines.get(boundary).copied().unwrap_or_default())
            .collect();
        let col_lines: Vec<LineStyle> = (0..=columns)
            .map(|boundary| matrix.col_lines.get(boundary).copied().unwrap_or_default())
            .collect();
        // A structural change from outside the dialog, or the caret moving to another table,
        // resyncs the counts. A pending edit belongs to the table it was typed in, so it is
        // dropped rather than applied to the table now under the caret.
        let table_path = self.editor.table_path();
        let mut pending_discarded = false;
        if self.matrix_input_path != table_path || self.matrix_input_shape != (rows, columns) {
            self.matrix_rows_input = rows as u32;
            self.matrix_columns_input = columns as u32;
            self.matrix_input_shape = (rows, columns);
            self.matrix_input_path = table_path;
            pending_discarded = true;
        }
        let mut chosen_align = align;
        let mut align_clicked = false;
        let mut chosen_cell_align = cell_align;
        let mut commit_size = false;
        let mut close = false;
        egui::Window::new(t!(Text::MatrixTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(t!(Text::MatrixColumnAlignment));
                    for (side, label, _, _) in COLUMN_ALIGNMENTS {
                        if ui
                            .selectable_label(chosen_align == side, t!(label))
                            .clicked()
                        {
                            chosen_align = side;
                            align_clicked = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!single_line_stack, |ui| {
                        ui.label(t!(Text::MatrixCellAlignment));
                        for (label, vertical) in [
                            (t!(Text::CellTop), VerticalAlign::Top),
                            (t!(Text::CellBaseline), VerticalAlign::Center),
                            (t!(Text::CellBottom), VerticalAlign::Bottom),
                        ] {
                            ui.selectable_value(&mut chosen_cell_align, vertical, label);
                        }
                    });
                    if single_line_stack {
                        ui.label(t!(Text::MatrixCellAlignmentNotForPiles));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(t!(Text::MatrixRows));
                    let rows_field = ui.add(
                        egui::DragValue::new(&mut self.matrix_rows_input)
                            .range(1..=255)
                            .clamp_existing_to_range(false),
                    );
                    ui.label(t!(Text::MatrixColumns));
                    let columns_field = ui.add(
                        egui::DragValue::new(&mut self.matrix_columns_input)
                            .range(1..=255)
                            .clamp_existing_to_range(false),
                    );
                    // Typing commits on Enter or focus loss, dragging on release, a scroll or an
                    // arrow step at once; shrinking the table on every intermediate value would
                    // discard cells and fill the history with steps.
                    let released = |response: &egui::Response| {
                        response.drag_stopped()
                            || response.lost_focus()
                            || (response.changed() && !response.has_focus() && !response.dragged())
                    };
                    if released(&rows_field) || released(&columns_field) {
                        commit_size = true;
                    }
                });
                ui.separator();
                ui.label(t!(Text::MatrixRowLines));
                ui.horizontal_wrapped(|ui| {
                    for (boundary, style) in row_lines.iter().copied().enumerate() {
                        if ui
                            .button(row_boundary_label(boundary, rows, style))
                            .clicked()
                        {
                            self.editor.set_row_line(boundary, next_line_style(style));
                            self.dirty = true;
                        }
                    }
                });
                ui.label(t!(Text::MatrixColumnLines));
                ui.horizontal_wrapped(|ui| {
                    for (boundary, style) in col_lines.iter().copied().enumerate() {
                        if ui
                            .button(column_boundary_label(boundary, columns, style))
                            .clicked()
                        {
                            self.editor.set_col_line(boundary, next_line_style(style));
                            self.dirty = true;
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(t!(Text::ButtonClose)).clicked() {
                        close = true;
                    }
                    ui.label(t!(Text::MatrixLinesHint));
                });
            });
        if align_clicked {
            // Choosing a whole-table alignment also drops the per-column rules, even when the
            // chosen value is the one already shown.
            self.editor.set_align(chosen_align);
            self.dirty = true;
        }
        if chosen_cell_align != cell_align {
            self.editor.set_cell_align(chosen_cell_align);
            self.dirty = true;
        }
        if (commit_size || close) && !pending_discarded {
            let new_rows = self.matrix_rows_input as usize;
            let new_columns = self.matrix_columns_input as usize;
            if new_rows != rows || new_columns != columns {
                self.resize_matrix(new_rows, new_columns);
            }
            // The resize may have been clamped or refused, so the fields follow the table.
            if let Some(matrix) = self.editor.table() {
                let rows = matrix.row_count();
                let columns = matrix.col_count();
                self.matrix_rows_input = rows as u32;
                self.matrix_columns_input = columns as u32;
                self.matrix_input_shape = (rows, columns);
                self.matrix_input_path = self.editor.table_path();
            }
        }
        if close {
            self.matrix_dialog = false;
        }
    }

    /// Save As: where the equation goes and in which format. The first save of a composed
    /// equation comes here too, the way an untitled equation does.
    fn show_save_as_dialog(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let mut do_save = false;
        let format_before = self.save_as_format;
        egui::Window::new(t!(Text::SaveAsTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(t!(Text::SaveAsIntro));
                ui.add(
                    egui::TextEdit::singleline(&mut self.save_path_input)
                        .desired_width(420.0)
                        .hint_text(t!(Text::SaveAsPathHint)),
                );
                egui::ComboBox::from_label(t!(Text::LabelFormat))
                    .selected_text(self.save_as_format.label())
                    .show_ui(ui, |ui| {
                        for format in SaveFormat::ALL {
                            ui.selectable_value(&mut self.save_as_format, format, format.label());
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.button(t!(Text::CmdSave)).clicked() {
                        do_save = true;
                    }
                    if ui.button(t!(Text::ButtonCancel)).clicked() {
                        close = true;
                    }
                });
            });
        if self.save_as_format != format_before {
            // 换格式就换后缀，路径里写的名字跟着格式走。
            self.save_path_input =
                with_extension(&self.save_path_input, self.save_as_format.extension());
        }
        if do_save && !self.save_path_input.trim().is_empty() {
            close = true;
            let path = std::path::PathBuf::from(self.save_path_input.trim());
            self.save_as(path, self.save_as_format);
        } else if do_save {
            self.fail(t!(Text::SaveAsNeedPath).to_owned());
        } else if close {
            // 取消另存为就是取消先前那个等着的动作，别让它在下一次保存时突然执行。
            self.pending = None;
        }
        if close {
            self.save_as_dialog = false;
        }
    }

    /// Open: which equation file to read (manual 6.9, 8.3.1). The path is typed the way the other
    /// dialogs take one, so the editor needs no file chooser of the desktop's.
    fn show_open_dialog(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let mut do_open = false;
        egui::Window::new(t!(Text::CmdOpen))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(t!(Text::OpenIntro));
                ui.add(
                    egui::TextEdit::singleline(&mut self.open_path_input)
                        .desired_width(420.0)
                        .hint_text(t!(Text::OpenPathHint)),
                );
                ui.horizontal(|ui| {
                    if ui.button(t!(Text::CmdOpen)).clicked() {
                        do_open = true;
                    }
                    if ui.button(t!(Text::ButtonCancel)).clicked() {
                        close = true;
                    }
                });
            });
        if do_open && !self.open_path_input.trim().is_empty() {
            close = true;
            let path = std::path::PathBuf::from(self.open_path_input.trim());
            self.open(path);
        } else if do_open {
            self.fail(t!(Text::OpenNeedPath).to_owned());
        }
        if close {
            self.open_dialog = false;
        }
    }

    /// Ask before an unsaved equation is replaced by New, Open or a dropped file.
    fn show_unsaved_prompt(&mut self, ctx: &egui::Context) {
        let mut save = false;
        let mut discard = false;
        let mut cancel = false;
        egui::Window::new(t!(Text::UnsavedTitle))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(t!(Text::UnsavedContinuePrompt));
                ui.horizontal(|ui| {
                    if ui.button(t!(Text::CmdSave)).clicked() {
                        save = true;
                    }
                    if ui.button(t!(Text::UnsavedDontSave)).clicked() {
                        discard = true;
                    }
                    if ui.button(t!(Text::ButtonCancel)).clicked() {
                        cancel = true;
                    }
                });
            });
        if save {
            self.unsaved_prompt = false;
            self.save();
            self.resume_pending();
            // A save that had to ask for a path leaves the action waiting, see `resume_pending`.
        } else if discard {
            self.discard_pending();
        } else if cancel {
            self.unsaved_prompt = false;
            self.pending = None;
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
        if self.save_as_dialog {
            self.show_save_as_dialog(ui.ctx());
        }
        if self.open_dialog {
            self.show_open_dialog(ui.ctx());
        }
        if self.unsaved_prompt {
            self.show_unsaved_prompt(ui.ctx());
        }
        if self.matrix_dialog {
            self.show_matrix_dialog(ui.ctx());
        }
        if self.symbol_dialog {
            self.show_symbol_dialog(ui.ctx());
        }
        if self.web_dialog {
            self.show_web_dialog(ui.ctx());
        }
        if self.define.is_some() {
            self.show_define_dialog(ui.ctx());
        }
        if self.settings_page.is_some() {
            self.show_settings_dialog(ui.ctx());
        }
        if self.help.is_open() {
            self.help.show(ui.ctx());
        }
        if self.preset_load_dialog {
            self.show_preset_load_dialog(ui.ctx());
        }
        if self.preset_save_dialog {
            self.show_preset_save_dialog(ui.ctx());
        }
        if self.define_spacing.is_some() {
            self.show_define_spacing(ui.ctx());
        }
        if self.line_dialog {
            self.show_line_dialog(ui.ctx());
        }
        if self.fence_dialog {
            self.show_fence_dialog(ui.ctx());
        }
        // A file dropped on the window opens the way the Open command does (manual 6.9, 5.7.1).
        // Only the first file of a multiple drop is taken, because the window holds one equation.
        let dropped = ui.ctx().input(|input| {
            input
                .raw
                .dropped_files
                .first()
                .map(|file| file.path().to_path_buf())
        });
        if let Some(path) = dropped {
            self.guard(Pending::Open(path));
        }
        egui::Panel::top("toolbar").show(ui, |ui| {
            // Commands are filed the way MathType files them, so a command's place says what it
            // does: the toolbar keeps only the few that are reached for constantly, each with
            // its explanation on hover.
            ui.horizontal_wrapped(|ui| {
                ui.menu_button(t!(Text::MenuFile), |ui| {
                    if ui
                        .button(
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::CmdNew), shortcuts::Command::New),
                        )
                        .on_hover_text(t!(Text::MenuNewHint))
                        .clicked()
                    {
                        self.new_window();
                        ui.close();
                    }
                    if ui
                        .button(
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::MenuOpen), shortcuts::Command::Open),
                        )
                        .on_hover_text(t!(Text::MenuOpenHint))
                        .clicked()
                    {
                        self.guard(Pending::OpenDialog);
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::CmdSave), shortcuts::Command::Save),
                        )
                        .on_hover_text(
                            self.settings
                                .shortcuts
                                .noted(t!(Text::MenuSaveNoted), shortcuts::Command::Save),
                        )
                        .clicked()
                    {
                        self.save();
                        ui.close();
                    }
                    if ui
                        .button(
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::MenuSaveAs), shortcuts::Command::SaveAs),
                        )
                        .on_hover_text(t!(Text::MenuSaveAsHint))
                        .clicked()
                    {
                        self.ask_for_save_path();
                        ui.close();
                    }
                    if ui
                        .button(
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::CmdPrint), shortcuts::Command::Print),
                        )
                        .on_hover_text(t!(Text::MenuPrintHint))
                        .clicked()
                    {
                        self.print();
                        ui.close();
                    }
                    ui.separator();
                    for format in [Format::Svg, Format::Png, Format::Emf, Format::Eps] {
                        if ui
                            .button(t!(Text::MenuExport, format = format.label()))
                            .on_hover_text(t!(Text::MenuExportHint))
                            .clicked()
                        {
                            self.export(format);
                            ui.close();
                        }
                    }
                    if ui
                        .button(t!(Text::MenuExportWeb))
                        .on_hover_text(t!(Text::MenuExportWebHint))
                        .clicked()
                    {
                        self.web_dialog = true;
                        ui.close();
                    }
                    // Most recently used files, the way MathType lists them at the foot of the
                    // File menu (manual 6.9, 8.3.1). Alt-clicking a name forgets it.
                    let listed = self.recent.files().to_vec();
                    if !listed.is_empty() {
                        ui.separator();
                        let forget_with_alt = ui.input(|input| input.modifiers.alt);
                        let mut open: Option<std::path::PathBuf> = None;
                        let mut forget: Option<std::path::PathBuf> = None;
                        for path in &listed {
                            let name = path.file_name().map_or_else(
                                || path.display().to_string(),
                                |name| name.to_string_lossy().into_owned(),
                            );
                            if ui
                                .button(name)
                                .on_hover_text(t!(Text::RecentRemoveHint, path = path.display()))
                                .clicked()
                            {
                                if forget_with_alt {
                                    forget = Some(path.clone());
                                } else {
                                    open = Some(path.clone());
                                }
                            }
                        }
                        if let Some(path) = forget {
                            self.recent.remove(&path);
                        }
                        if let Some(path) = open {
                            self.guard(Pending::Open(path));
                            ui.close();
                        }
                    }
                });
                ui.menu_button(t!(Text::MenuEdit), |ui| {
                    if ui
                        .button(
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::CmdUndo), shortcuts::Command::Undo),
                        )
                        .clicked()
                    {
                        self.editor.undo();
                        ui.close();
                    }
                    if ui
                        .button(
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::CmdRedo), shortcuts::Command::Redo),
                        )
                        .clicked()
                    {
                        self.editor.redo();
                        ui.close();
                    }
                    ui.separator();
                    let has_selection = self.editor.selection().is_some();
                    if ui
                        .add_enabled(
                            has_selection,
                            egui::Button::new(
                                self.settings
                                    .shortcuts
                                    .labelled(t!(Text::CmdCut), shortcuts::Command::Cut),
                            ),
                        )
                        .on_hover_text(t!(Text::MenuCutHint))
                        .clicked()
                    {
                        self.cut();
                        ui.close();
                    }
                    if ui
                        .button(
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::CmdCopy), shortcuts::Command::Copy),
                        )
                        .on_hover_text(t!(Text::MenuCopyHint))
                        .clicked()
                    {
                        self.copy();
                        ui.close();
                    }
                    if ui
                        .button(
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::CmdPaste), shortcuts::Command::Paste),
                        )
                        .on_hover_text(t!(Text::MenuPasteHint))
                        .clicked()
                    {
                        self.paste();
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            has_selection,
                            egui::Button::new(
                                self.settings
                                    .shortcuts
                                    .labelled(t!(Text::CmdClear), shortcuts::Command::Clear),
                            ),
                        )
                        .on_hover_text(t!(Text::MenuClearHint))
                        .clicked()
                    {
                        self.clear();
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(self.settings.shortcuts.labelled(
                            t!(Text::MenuInsertSymbols),
                            shortcuts::Command::InsertSymbols,
                        ))
                        .on_hover_text(t!(Text::MenuInsertSymbolsHint))
                        .clicked()
                    {
                        self.open_symbol_dialog();
                        ui.close();
                    }
                    if ui
                        .button(
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::CmdSelectAll), shortcuts::Command::SelectAll),
                        )
                        .on_hover_text(t!(Text::MenuSelectAllHint))
                        .clicked()
                    {
                        self.select_all();
                        ui.close();
                    }
                    ui.separator();
                    for format in [Format::Latex, Format::MathMl, Format::Omml] {
                        if ui
                            .button(t!(Text::MenuCopyAs, format = format.label()))
                            .on_hover_text(t!(Text::MenuCopyAsHint))
                            .clicked()
                        {
                            self.copy_as(ui.ctx(), format);
                            ui.close();
                        }
                    }
                });
                ui.menu_button(t!(Text::MenuView), |ui| {
                    ui.menu_button(t!(Text::MenuZoom), |ui| {
                        for (zoom, name, command) in ZOOM_PRESETS {
                            let active = (self.zoom - zoom).abs() < 1e-4;
                            let text = self.settings.shortcuts.labelled(name, command);
                            if ui
                                .selectable_label(active, text)
                                .on_hover_text(t!(Text::MenuZoomHint))
                                .clicked()
                            {
                                self.set_zoom(zoom);
                                ui.close();
                            }
                        }
                        ui.separator();
                        ui.label(t!(Text::ZoomCustom));
                        // The field takes any number: `set_zoom` puts it back in range and
                        // says so, which a widget-clamped value never gets to do.
                        let custom = ui.add(
                            egui::DragValue::new(&mut self.zoom_custom)
                                .speed(0.05)
                                .max_decimals(2),
                        );
                        if custom.changed() {
                            self.set_zoom(self.zoom_custom);
                        }
                        ui.label(t!(
                            Text::ZoomRange,
                            ZOOM_MIN = format!("{value:.2}", value = ZOOM_MIN),
                            ZOOM_MAX = format!("{value:.2}", value = ZOOM_MAX)
                        ));
                    });
                    ui.separator();
                    if ui
                        .checkbox(
                            &mut self.show_all,
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::CmdShowAll), shortcuts::Command::ToggleShowAll),
                        )
                        .on_hover_text(t!(Text::MenuShowAllHint))
                        .clicked()
                    {
                        ui.close();
                    }
                    if ui
                        .checkbox(
                            &mut self.show_nesting,
                            self.settings.shortcuts.labelled(
                                t!(Text::CmdShowNesting),
                                shortcuts::Command::ToggleNesting,
                            ),
                        )
                        .on_hover_text(t!(Text::MenuShowNestingHint))
                        .clicked()
                    {
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .checkbox(
                            &mut self.show_ruler,
                            self.settings
                                .shortcuts
                                .labelled(t!(Text::CmdRuler), shortcuts::Command::ToggleRuler),
                        )
                        .on_hover_text(t!(Text::MenuRulerHint))
                        .clicked()
                    {
                        ui.close();
                    }
                    ui.menu_button(t!(Text::MenuRulerUnit), |ui| {
                        for unit in [
                            RulerUnit::Point,
                            RulerUnit::Inch,
                            RulerUnit::Centimetre,
                            RulerUnit::Pica,
                        ] {
                            if ui
                                .selectable_label(self.ruler_unit == unit, unit.name())
                                .clicked()
                            {
                                self.ruler_unit = unit;
                                ui.close();
                            }
                        }
                    });
                    ui.separator();
                    if ui
                        .checkbox(&mut self.show_side_panel, t!(Text::MenuStylePanel))
                        .on_hover_text(t!(Text::MenuStylePanelHint))
                        .clicked()
                    {
                        ui.close();
                    }
                    ui.separator();
                    for (shown, label, hint) in [
                        (
                            &mut self.show_symbol_row,
                            t!(Text::ViewSymbolRow),
                            t!(Text::ViewSymbolRowHint),
                        ),
                        (
                            &mut self.show_template_row,
                            t!(Text::ViewTemplateRow),
                            t!(Text::ViewTemplateRowHint),
                        ),
                        (
                            &mut self.show_category_tabs,
                            t!(Text::ViewCategoryTabs),
                            t!(Text::ViewCategoryTabsHint),
                        ),
                        (
                            &mut self.show_category_bar,
                            t!(Text::ViewCategoryBar),
                            t!(Text::ViewCategoryBarHint),
                        ),
                    ] {
                        if ui.checkbox(shown, label).on_hover_text(hint).clicked() {
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.menu_button(t!(Text::MenuDisplaySize), |ui| {
                        for size in DisplaySize::ALL {
                            if ui
                                .selectable_label(self.display_size == size, size.label())
                                .on_hover_text(t!(Text::MenuDisplaySizeHint))
                                .clicked()
                            {
                                self.display_size = size;
                                ui.close();
                            }
                        }
                    });
                });
                ui.menu_button(t!(Text::LabelFormat), |ui| {
                    self.format_choices(ui);
                });
                // The ink picker is a submenu. Clicks inside it must not close the style menu,
                // so the menu closes only on clicks outside; entries close it themselves.
                egui::containers::menu::MenuButton::new(t!(Text::MenuStyle))
                    .config(
                        egui::containers::menu::MenuConfig::new()
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
                    )
                    .ui(ui, |ui| {
                        self.style_choices(ui);
                    });
                ui.menu_button(t!(Text::MenuSize), |ui| {
                    self.size_choices(ui);
                    ui.separator();
                    ui.label(t!(Text::ZoomEquation));
                    let slider = ui.add(
                        egui::Slider::new(&mut self.zoom, ZOOM_MIN..=ZOOM_MAX)
                            .text(t!(Text::ZoomCanvasFactor))
                            .fixed_decimals(2),
                    );
                    if slider.changed() {
                        self.zoom_custom = self.zoom;
                    }
                    slider.on_hover_text(t!(Text::ZoomCanvasFactorHint));
                    if ui
                        .button(t!(Text::ZoomRestore))
                        .on_hover_text(t!(Text::ZoomRestoreHint))
                        .clicked()
                    {
                        self.set_zoom(1.0);
                    }
                });
                ui.menu_button(t!(Text::MenuSettings), |ui| {
                    ui.menu_button(t!(Text::MenuPreferences), |ui| {
                        let shown = self.current.name.clone();
                        let names: Vec<String> = self
                            .presets
                            .iter()
                            .map(|preset| preset.name.clone())
                            .collect();
                        let mut chosen = None;
                        for (index, name) in names.into_iter().enumerate() {
                            if ui
                                .selectable_label(shown == name, name)
                                .on_hover_text(t!(Text::MenuPreferencesHint))
                                .clicked()
                            {
                                chosen = Some(index);
                                ui.close();
                            }
                        }
                        if let Some(index) = chosen {
                            self.apply_preset(index);
                        }
                        ui.separator();
                        if ui
                            .button(t!(Text::MenuRestoreFactory))
                            .on_hover_text(t!(Text::MenuRestoreFactoryHint))
                            .clicked()
                        {
                            self.factory_preferences();
                            ui.close();
                        }
                        if ui
                            .button(t!(Text::MenuLoadNewPrefs))
                            .on_hover_text(t!(Text::MenuLoadNewPrefsHint))
                            .clicked()
                        {
                            self.load_new_equation_preferences();
                            ui.close();
                        }
                        if ui
                            .button(t!(Text::MenuLoadFromFile))
                            .on_hover_text(t!(Text::MenuLoadFromFileHint))
                            .clicked()
                        {
                            self.preset_load_path = self.preset_path.clone();
                            self.preset_load_dialog = true;
                            ui.close();
                        }
                        if ui
                            .button(t!(Text::MenuSaveAsNewPrefs))
                            .on_hover_text(t!(Text::MenuSaveAsNewPrefsHint))
                            .clicked()
                        {
                            self.save_new_equation_preferences();
                            ui.close();
                        }
                        if ui
                            .button(t!(Text::MenuSaveToFile))
                            .on_hover_text(t!(Text::MenuSaveToFileHint))
                            .clicked()
                        {
                            self.preset_save_path = self.preset_path.clone();
                            self.preset_save_dialog = true;
                            ui.close();
                        }
                    });
                    ui.separator();
                    if ui
                        .button(t!(Text::MenuFunctions))
                        .on_hover_text(t!(Text::MenuFunctionsHint))
                        .clicked()
                    {
                        self.settings_page = Some(SettingsPage::Functions);
                        ui.close();
                    }
                    if ui
                        .button(t!(Text::MenuWorkspace))
                        .on_hover_text(t!(Text::MenuWorkspaceHint))
                        .clicked()
                    {
                        self.settings_page = Some(SettingsPage::Workspace);
                        ui.close();
                    }
                    if ui
                        .button(t!(Text::MenuClipboard))
                        .on_hover_text(t!(Text::MenuClipboardHint))
                        .clicked()
                    {
                        self.settings_page = Some(SettingsPage::Clipboard);
                        ui.close();
                    }
                    if ui
                        .button(t!(Text::MenuShortcuts))
                        .on_hover_text(t!(Text::MenuShortcutsHint))
                        .clicked()
                    {
                        self.settings_page = Some(SettingsPage::Shortcuts);
                        ui.close();
                    }
                });
                ui.menu_button(t!(Text::MenuHelp), |ui| {
                    if ui
                        .button(t!(Text::HelpHowToType))
                        .on_hover_text(t!(Text::HelpHowToTypeHint))
                        .clicked()
                    {
                        self.report(t!(Text::HelpTyping).to_owned());
                        ui.close();
                    }
                    if ui
                        .button(t!(Text::HelpArrowKeys))
                        .on_hover_text(t!(Text::HelpArrowKeysHint))
                        .clicked()
                    {
                        self.report(t!(Text::HelpArrowKeysBody).to_owned());
                        ui.close();
                    }
                    if ui
                        .button(t!(Text::HelpPalettes))
                        .on_hover_text(t!(Text::HelpPalettesHint))
                        .clicked()
                    {
                        self.report(t!(Text::HelpPalettesBody).to_owned());
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(t!(Text::MenuHelpPage))
                        .on_hover_text(t!(Text::MenuHelpPageHint))
                        .clicked()
                    {
                        self.help.open();
                        ui.close();
                    }
                });
                ui.separator();
                if ui
                    .button(t!(Text::CmdUndo))
                    .on_hover_text(
                        self.settings
                            .shortcuts
                            .noted(t!(Text::MenuUndoNoted), shortcuts::Command::Undo),
                    )
                    .clicked()
                {
                    self.editor.undo();
                }
                if ui
                    .button(t!(Text::CmdRedo))
                    .on_hover_text(
                        self.settings
                            .shortcuts
                            .noted(t!(Text::MenuRedoNoted), shortcuts::Command::Redo),
                    )
                    .clicked()
                {
                    self.editor.redo();
                }
                // Font and colour live in the Style menu, size in the Size menu; save is
                // File > Save or Ctrl+S. The top bar keeps only the commands.
            });
            ui.separator();
            self.draw_toolbar(ui);
        });
        egui::Panel::bottom("status")
            .exact_size(STATUS_BAR_HEIGHT)
            .show(ui, |ui| self.draw_status_bar(ui));
        if self.show_side_panel {
            egui::Panel::right("presets")
                .resizable(true)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.draw_side_panel(ui));
                });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            self.draw_canvas(ui);
        });
    }
}

impl App {
    /// The canvas: the equation sheet, its pointer gestures and the key handling that goes
    /// with it.
    fn draw_canvas(&mut self, ui: &mut egui::Ui) {
        // The canvas is all this panel holds: the settings are in the Style and Size
        // menus, the LaTeX input is the file hand-off (the add-in) or the clipboard, and
        // failures speak in the status bar.
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            let (rect, response) =
                ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            // The equation area is a sheet set into the grey frame, with a sunken edge: the
            // workspace preference colours the sheet, the frame stays grey.
            painter.rect_filled(
                rect,
                0.0,
                workspace_color(self.settings.workspace.background),
            );
            paint_bevel(&painter, rect, MT_SHADOW, MT_LIGHT);
            // The ruler takes the top edge of the canvas; the equation is drawn in what is
            // left, so the two never sit on top of one another.
            let plot = canvas_plot(rect, self.show_ruler);
            let (boxes, anchors) = self.geometry();
            // The wheel is read ahead of the clamp and the origin, so the frame that receives a
            // notch is the frame that draws the equation moved by it.
            if response.hovered() {
                let (delta, notch) = ui.input(|input| {
                    let notch = input.events.iter().rev().find_map(|event| match event {
                        egui::Event::MouseWheel { modifiers, .. } => Some(modifiers.alt),
                        _ => None,
                    });
                    (input.smooth_scroll_delta(), notch)
                });
                // A wheel has no axis of its own: with Alt held its travel goes sideways. The
                // notch's own modifiers name the axis, not the ones held as its delta comes out.
                if let Some(alt) = notch {
                    self.scroll_sideways = alt;
                }
                let travel = if self.scroll_sideways {
                    egui::vec2(delta.x + delta.y, 0.0)
                } else {
                    delta
                };
                self.canvas_scroll -= travel;
            }
            self.canvas_scroll =
                clamp_scroll(self.canvas_scroll, canvas_content(&boxes), plot.size());
            if self.show_ruler {
                draw_ruler(
                    &painter,
                    rect,
                    ui.visuals(),
                    self.ruler_unit,
                    self.zoom,
                    self.canvas_scroll.x,
                );
            }
            let color = self.ink;
            // Everything that belongs to the equation is clipped to the plot, so a scrolled
            // equation passes under the ruler instead of over it.
            let sheet = ui.painter_at(plot);
            let origin = canvas_origin(plot, boxes.height() as f32) - self.canvas_scroll;
            if self.show_nesting {
                draw_nesting(&sheet, &anchors, origin);
            }
            self.draw_selection(&sheet, origin, &anchors, ui.visuals().selection.bg_fill);
            draw_boxes(
                &sheet,
                &boxes,
                origin,
                &self.metrics,
                DrawStyle {
                    ink: color,
                    empty_slot: workspace_color(self.settings.workspace.empty_slot),
                    empty_slot_width: self.settings.workspace.empty_slot_width,
                },
                &self.textures,
            );
            if self.show_all {
                draw_show_all(
                    &sheet,
                    self.editor.math(),
                    &anchors,
                    origin,
                    self.canvas_style().size as f32,
                    workspace_color(self.settings.workspace.spaces),
                    workspace_color(self.settings.workspace.alignment),
                );
            }
            self.draw_caret(&sheet, origin, &anchors, color);

            let phase = if response.drag_started() {
                Some(PointerPhase::Press)
            } else if response.dragged() {
                Some(PointerPhase::Drag)
            } else if response.clicked() {
                Some(PointerPhase::Click)
            } else {
                None
            };
            // A double-click selects the slot under the pointer, the pointer form of Select
            // Slot (manual 8.5.3). It replaces the plain click that ends the gesture.
            let double_clicked = response.double_clicked();
            if double_clicked {
                if let Some(target) = response
                    .interact_pointer_pos()
                    .and_then(|point| caret_at(&anchors, origin, point))
                {
                    self.editor.set_cursor(target);
                    self.editor.select_slot();
                }
            }
            // A drag that starts on the current selection carries it to the Small bar
            // instead of re-anchoring; until the button comes up, the canvas leaves the
            // selection alone so the carried items are the ones the user saw.
            let carrying = egui::DragAndDrop::has_payload_of_type::<DraggedSelection>(ui.ctx());
            if let Some(phase) = phase.filter(|_| !double_clicked) {
                let carried = phase == PointerPhase::Press
                    && ui
                        .input(|input| input.pointer.press_origin())
                        .and_then(|press| {
                            selection_at_press(
                                &self.editor,
                                &anchors,
                                origin,
                                self.canvas_style().size as f32,
                                press,
                            )
                        })
                        .map(|math| {
                            egui::DragAndDrop::set_payload(ui.ctx(), DraggedSelection { math });
                        })
                        .is_some();
                if !carrying && !carried {
                    if let Some(point) = response.interact_pointer_pos() {
                        apply_pointer(&mut self.editor, &anchors, origin, point, phase);
                    }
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
    }
}

/// Beyond this weighted distance a point counts as blank canvas rather than a caret position,
/// so clicking far from the equation drops the selection instead of teleporting the caret.
const MAX_HIT_COST: f32 = 600.0;

/// Height of the ruler the canvas wears along its top edge.
/// The classic Windows control colour: the grey every MathType panel, button and bar is
/// painted in. Measured from the MathType 6.9 manual's toolbar figure.
const MT_FACE: egui::Color32 = egui::Color32::from_rgb(192, 192, 192);
/// The lit edge of a raised button (top and left).
const MT_LIGHT: egui::Color32 = egui::Color32::from_rgb(255, 255, 255);
/// The dark edge (bottom and right) and the sunken rule between bars.
const MT_SHADOW: egui::Color32 = egui::Color32::from_rgb(128, 128, 128);
/// The one accent: classic navy, for the selected tab and the selection.
const MT_NAVY: egui::Color32 = egui::Color32::from_rgb(0, 0, 128);
/// The equation canvas: a white sheet set into the grey frame.
const MT_PAPER: egui::Color32 = egui::Color32::WHITE;
/// Failure text in the status bar's message area.
const MT_FAILURE: egui::Color32 = egui::Color32::from_rgb(160, 0, 0);
/// Height of the status bar along the bottom of the window: one row of text.
const STATUS_BAR_HEIGHT: f32 = 26.0;

/// The MathType look, taken from the toolbar figure in MathType 6.9 for Windows (manual
/// p. 241): every bar sits on the same #C0C0C0, buttons are lit top-left and shadowed
/// bottom-right, the active tab is navy with white text, and nothing else is coloured.
fn mathtype_visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::light();
    visuals.override_text_color = Some(egui::Color32::BLACK);
    visuals.panel_fill = MT_FACE;
    visuals.window_fill = MT_FACE;
    visuals.window_stroke = egui::Stroke::new(1.0, MT_SHADOW);
    visuals.extreme_bg_color = MT_PAPER;
    visuals.faint_bg_color = MT_FACE;
    visuals.selection.bg_fill = egui::Color32::from_black_alpha(40);
    visuals.selection.stroke.color = MT_NAVY;
    visuals.hyperlink_color = MT_NAVY;
    visuals.error_fg_color = egui::Color32::from_rgb(128, 0, 0);
    visuals.warn_fg_color = egui::Color32::from_rgb(128, 0, 0);

    let template = visuals.widgets.inactive;
    let raised = |fill, edge| {
        let mut widget = template;
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = egui::Stroke::new(1.0, edge);
        widget.fg_stroke = egui::Stroke::new(1.0, egui::Color32::BLACK);
        widget
    };
    // Frames and separators: flat grey with a sunken rule.
    let mut flat = template;
    flat.bg_fill = MT_FACE;
    flat.weak_bg_fill = MT_FACE;
    flat.bg_stroke = egui::Stroke::new(1.0, MT_SHADOW);
    flat.fg_stroke = egui::Stroke::new(1.0, egui::Color32::BLACK);
    visuals.widgets.noninteractive = flat;
    // A button at rest is raised (lit edge); pressed is sunken (shadow edge), the whole
    // feedback a classic button gives; hovered is a touch lighter.
    visuals.widgets.inactive = raised(MT_FACE, MT_LIGHT);
    visuals.widgets.hovered = raised(egui::Color32::from_rgb(208, 208, 208), MT_LIGHT);
    visuals.widgets.active = raised(MT_FACE, MT_SHADOW);
    visuals
}

/// Spacing and shapes to go with the look: square corners, tight spacing, so the bars read
/// as rows of fixed-size buttons the way MathType's do.
fn mathtype_spacing(style: &mut egui::Style) {
    style.spacing.item_spacing = egui::vec2(3.0, 3.0);
    style.spacing.button_padding = egui::vec2(4.0, 2.0);
    style.spacing.menu_margin = egui::Margin::same(2);
    style.spacing.indent = 12.0;
    for radius in [
        &mut style.visuals.window_corner_radius,
        &mut style.visuals.menu_corner_radius,
        &mut style.visuals.widgets.noninteractive.corner_radius,
        &mut style.visuals.widgets.inactive.corner_radius,
        &mut style.visuals.widgets.hovered.corner_radius,
        &mut style.visuals.widgets.active.corner_radius,
        &mut style.visuals.widgets.open.corner_radius,
    ] {
        *radius = egui::CornerRadius::ZERO;
    }
    style.visuals.widgets.open.weak_bg_fill = MT_FACE;
}

/// A tab of the category strip, as MathType draws it: the selected one navy with white text,
/// the rest flat grey with a shadow edge.
fn mathtype_tab(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let (fill, text, edge) = if selected {
        (MT_NAVY, egui::Color32::WHITE, MT_NAVY)
    } else {
        (MT_FACE, egui::Color32::BLACK, MT_SHADOW)
    };
    let response = ui.add(
        egui::Button::new(egui::RichText::new(label).color(text))
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, edge)),
    );
    if response.has_focus() {
        paint_focus_ring(ui.painter(), response.rect);
    }
    response
}

/// A two-tone 1 px bevel: `edge` along the top and left, `opposite` along bottom and right.
fn paint_bevel(
    painter: &egui::Painter,
    rect: egui::Rect,
    edge: egui::Color32,
    opposite: egui::Color32,
) {
    let tl = rect.min;
    let tr = Pos2::new(rect.right(), rect.top());
    let bl = Pos2::new(rect.left(), rect.bottom());
    let br = rect.max;
    painter.line_segment([tl, tr], Stroke::new(1.0, edge));
    painter.line_segment([tl, bl], Stroke::new(1.0, edge));
    painter.line_segment([tr, br], Stroke::new(1.0, opposite));
    painter.line_segment([bl, br], Stroke::new(1.0, opposite));
}

/// The outline a keyboard-focused toolbar control wears. Blue keeps it apart from both the grey
/// chrome and the navy selected tab.
const FOCUS_RING: egui::Color32 = egui::Color32::from_rgb(0, 90, 200);

/// Outline `rect` as the control holding the keyboard focus. The ring stays fully opaque while
/// a popup fades in, so the focus is visible from the first frame.
fn paint_focus_ring(painter: &egui::Painter, rect: egui::Rect) {
    let mut painter = painter.clone();
    painter.set_opacity(1.0);
    painter.rect_stroke(
        rect.shrink(1.0),
        2.0,
        Stroke::new(2.0, FOCUS_RING),
        egui::StrokeKind::Inside,
    );
}

const RULER_HEIGHT: f32 = 18.0;
/// Margin between the canvas edge and where the equation starts, like MathType's own
/// inset. The top margin is measured below the ruler.
const CANVAS_MARGIN: f32 = 12.0;

/// Where the equation's baseline starts on the canvas: top-left. The equation grows to the
/// right and downwards from a fixed point, so what is already typed stays put as more is
/// added, and a short formula sits at the eye's starting point instead of floating in the
/// middle. `ascent` is the laid-out height above the baseline, which puts the equation's
/// top edge (not its baseline) at the margin: a tall formula keeps its top in place rather
/// than pushing the baseline down. The preset's `alignment` is only shown in the side
/// panel's summary (no export reads it today) and plays no part here. This is the resting
/// place of an unscrolled equation; the canvas subtracts its scroll offset from it.
fn canvas_origin(plot: Rect, ascent: f32) -> Pos2 {
    Pos2::new(
        plot.left() + CANVAS_MARGIN,
        plot.top() + CANVAS_MARGIN + ascent,
    )
}

/// The room the laid-out equation takes on the canvas, in screen points at the current zoom:
/// its box with the canvas margin on every side.
fn canvas_content(boxes: &LayoutBox) -> Vec2 {
    Vec2::new(
        boxes.width() as f32 + 2.0 * CANVAS_MARGIN,
        (boxes.height() + boxes.depth()) as f32 + 2.0 * CANVAS_MARGIN,
    )
}

/// `scroll` kept to what an equation of `content` size can travel inside a viewport of
/// `viewport` size. Each axis is on its own: where the equation fits, there is nothing to
/// travel, and the equation stays where it rests.
fn clamp_scroll(scroll: Vec2, content: Vec2, viewport: Vec2) -> Vec2 {
    let keep =
        |offset: f32, content: f32, viewport: f32| offset.clamp(0.0, (content - viewport).max(0.0));
    Vec2::new(
        keep(scroll.x, content.x, viewport.x),
        keep(scroll.y, content.y, viewport.y),
    )
}
/// The zoom levels the View menu jumps to, in percent of the printed size (manual 8.3.4), with the
/// command whose key the menu shows beside each level.
const ZOOM_PRESETS: [(f32, &str, shortcuts::Command); 4] = [
    (1.0, "100%", shortcuts::Command::Zoom100),
    (2.0, "200%", shortcuts::Command::Zoom200),
    (4.0, "400%", shortcuts::Command::Zoom400),
    (8.0, "800%", shortcuts::Command::Zoom800),
];
/// Smallest zoom the custom level accepts, in percent of the printed size.
const ZOOM_MIN: f32 = 0.25;
/// Largest zoom the custom level accepts.
const ZOOM_MAX: f32 = 8.0;
/// The zoom a new editor opens with, in percent of the printed size: at 100% a 12-point
/// equation's thin strokes and scripts are hard to read on screen.
const DEFAULT_ZOOM: f32 = 2.0;

/// The units the ruler's graduations are labelled in (manual 8.4.23). 磅 are points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RulerUnit {
    Point,
    Inch,
    Centimetre,
    Pica,
}

impl RulerUnit {
    /// The label the View menu shows for this unit.
    fn name(self) -> &'static str {
        match self {
            Self::Point => t!(Text::UnitPoint),
            Self::Inch => t!(Text::UnitInch),
            Self::Centimetre => t!(Text::UnitCentimetre),
            Self::Pica => t!(Text::UnitPica),
        }
    }

    /// Points in one of this unit: a pica is 12 points, an inch 72, a centimetre 72/2.54. A point
    /// is the 磅 this repository names the unit of a 12 磅 text in.
    fn points(self) -> f32 {
        match self {
            Self::Point => 1.0,
            Self::Inch => 72.0,
            Self::Centimetre => 72.0 / 2.54,
            Self::Pica => 12.0,
        }
    }

    /// Distance between two minor ticks and between two labelled ticks, in points.
    ///
    /// The minor step keeps neighbouring ticks ten points or so apart whatever the unit, so a
    /// switch of unit changes what the marks mean, not how crowded they are.
    fn steps(self) -> (f32, f32) {
        match self {
            Self::Point => (10.0, 50.0),
            // A tenth of an inch, labelled twice an inch.
            Self::Inch => (7.2, 36.0),
            // A fifth of a centimetre, labelled every centimetre.
            Self::Centimetre => (self.points() / 5.0, self.points()),
            // Half a pica, labelled every pica.
            Self::Pica => (6.0, 12.0),
        }
    }
}

/// One graduation of the ruler: where it sits across the canvas, and its label when it has one.
#[derive(Clone, Debug, PartialEq)]
struct RulerTick {
    /// Distance from the ruler's zero, in screen points.
    x: f32,
    /// The value the tick marks, in `unit`, when it carries one.
    label: Option<String>,
}

/// The style the canvas draws with. Zoom is a display setting: exports keep the preset size.
fn zoomed_style(style: &LayoutStyle, zoom: f32) -> LayoutStyle {
    let mut zoomed = *style;
    zoomed.size = style.size * f64::from(zoom);
    zoomed
}

/// The part of the canvas the equation is drawn in: the ruler takes the top edge when it is on.
fn canvas_plot(rect: Rect, show_ruler: bool) -> Rect {
    let top = if show_ruler {
        rect.top() + RULER_HEIGHT
    } else {
        rect.top()
    };
    Rect::from_min_max(Pos2::new(rect.left(), top), rect.max)
}

/// Graduations from `from` to `to` screen points past the ruler's zero, in `unit`, at canvas
/// `zoom`.
///
/// The canvas draws at `zoom` times the layout size, so a tick marking ten points of the equation
/// sits ten times the zoom apart on screen. The labels count layout points, not screen ones.
/// The range starts at the zero even when asked to start before it: the ruler begins where the
/// equation does.
fn ruler_ticks(unit: RulerUnit, zoom: f32, from: f32, to: f32) -> Vec<RulerTick> {
    let (minor, major) = unit.steps();
    let zoom = zoom.max(f32::EPSILON);
    let step = minor * zoom;
    let first = (from.max(0.0) / step).ceil() as usize;
    let last = (to / step).floor().max(0.0) as usize;
    let labelled_every = ((major / minor).round() as usize).max(1);
    (first..=last)
        .map(|index| RulerTick {
            x: index as f32 * step,
            // The label counts whole major steps, so a centimetre reads 1 rather than 0.9999999.
            label: (index % labelled_every == 0).then(|| {
                format!(
                    "{}",
                    (index / labelled_every) as f32 * major / unit.points()
                )
            }),
        })
        .collect()
}

/// The renderer takes straight RGBA.
fn ink_rgba(color: Color32) -> [u8; 4] {
    color.to_srgba_unmultiplied()
}

/// Draw the horizontal ruler along the top of the canvas, marked in `unit` and following `zoom`.
///
/// The ruler travels `scroll_x` points with the equation, the distance the canvas is scrolled
/// sideways, so a tick keeps naming the same place in the formula.
fn draw_ruler(
    painter: &egui::Painter,
    rect: Rect,
    visuals: &egui::Visuals,
    unit: RulerUnit,
    zoom: f32,
    scroll_x: f32,
) {
    let band = Rect::from_min_size(rect.min, egui::vec2(rect.width(), RULER_HEIGHT));
    painter.rect_filled(band, 0.0, visuals.faint_bg_color);
    let ink = visuals.weak_text_color();
    let stroke = Stroke::new(1.0, ink);
    // The ruler's zero sits where the equation starts (CANVAS_MARGIN), so a tick reads as
    // the distance from the formula's left edge.
    let origin_x = rect.left() + CANVAS_MARGIN - scroll_x;
    // Where the canvas's left edge falls on the ruler: the zero rests CANVAS_MARGIN inside the
    // unscrolled canvas and the scroll carries it left from there.
    let visible_from = scroll_x - CANVAS_MARGIN;
    let visible_to = visible_from + rect.width() - 4.0;
    for tick in ruler_ticks(unit, zoom, visible_from, visible_to) {
        let x = origin_x + tick.x;
        let length = if tick.label.is_some() { 8.0 } else { 4.0 };
        painter.line_segment(
            [
                Pos2::new(x, band.bottom() - length),
                Pos2::new(x, band.bottom() - 1.0),
            ],
            stroke,
        );
        if let Some(label) = tick.label {
            let pos = Pos2::new(x + 2.0, band.top() + 1.0);
            let font = FontId::new(9.0, FontFamily::Proportional);
            let galley = painter.layout_no_wrap(label, font, ink);
            // A label cut off by the canvas's edge reads as a shorter number, so it is left out.
            if pos.x + galley.size().x <= rect.right() {
                painter.galley(pos, galley, ink);
            }
        }
    }
}

/// A workspace colour as an egui colour.
fn workspace_color(color: [u8; 3]) -> Color32 {
    Color32::from_rgb(color[0], color[1], color[2])
}

/// The background a slot wears in nesting view.
const MT_NESTING: Color32 = Color32::from_rgb(224, 224, 224);
/// Narrowest an explicit space's marker gets, so a zero-width or negative space stays visible.
const SPACE_MARK_MIN_WIDTH: f32 = 2.0;

/// One of the normally invisible items Show All makes visible.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DisplayMark {
    /// An explicit space: the horizontal range it occupies, on its row's baseline.
    Space { start: f32, end: f32, baseline: f32 },
    /// An alignment point: the x it sits at, on its row's baseline.
    Align { x: f32, baseline: f32 },
}

/// The marks Show All draws for `math`, in root-box points.
///
/// Every row reports its items' own advances, so a space's range stays exact even in a row that
/// was cut at its alignment points: the column gap is no item's width.
fn display_marks(math: &mt_core::Math, anchors: &[RowAnchor]) -> Vec<DisplayMark> {
    let mut marks = Vec::new();
    for anchor in anchors {
        let Some(mt_core::Node::Row(row)) = math.node_at(&anchor.path) else {
            continue;
        };
        // Rows recorded whole report one advance per item and one insertion point more than
        // that, and so does a row cut into columns. Anything else is not ours to draw.
        if row.len() != anchor.advances.len() || anchor.offsets.len() != row.len() + 1 {
            continue;
        }
        let baseline = anchor.origin.1 as f32;
        for (index, item) in row.iter().enumerate() {
            let start = (anchor.origin.0 + anchor.offsets[index]) as f32;
            match item {
                mt_core::Node::Space(_) => marks.push(DisplayMark::Space {
                    start,
                    end: start + anchor.advances[index] as f32,
                    baseline,
                }),
                mt_core::Node::Align => marks.push(DisplayMark::Align { x: start, baseline }),
                _ => {}
            }
        }
    }
    marks
}

/// Paint the Show All marks: explicit spaces as bands, alignment points as ticks, each in the
/// workspace colour the preferences give it.
fn draw_show_all(
    painter: &egui::Painter,
    math: &mt_core::Math,
    anchors: &[RowAnchor],
    origin: Pos2,
    size: f32,
    space_color: Color32,
    align_color: Color32,
) {
    for mark in display_marks(math, anchors) {
        match mark {
            DisplayMark::Space {
                start,
                end,
                baseline,
            } => {
                let left = origin.x + start;
                let right = (origin.x + end).max(left + SPACE_MARK_MIN_WIDTH);
                let band = Rect::from_min_max(
                    Pos2::new(left, origin.y + baseline - size * 0.3),
                    Pos2::new(right, origin.y + baseline - size * 0.12),
                );
                painter.rect_filled(band, 0.0, space_color);
            }
            DisplayMark::Align { x, baseline } => {
                let x = origin.x + x;
                painter.line_segment(
                    [
                        Pos2::new(x, origin.y + baseline - size * 0.9),
                        Pos2::new(x, origin.y + baseline + size * 0.3),
                    ],
                    Stroke::new(1.0, align_color),
                );
            }
        }
    }
}

/// Paint the nesting view: a recessed grey background behind every slot of the equation.
///
/// The root row is the whole equation rather than one of its slots, so it keeps the paper. The
/// layout reports the geometry of rows: a slot holding a single node, as a parsed `\frac{a}{b}`
/// gives its denominator, has no row of its own and so gets no background.
fn draw_nesting(painter: &egui::Painter, anchors: &[RowAnchor], origin: Pos2) {
    for anchor in anchors {
        if anchor.path.as_slice().is_empty() {
            continue;
        }
        let rect = Rect::from_min_max(
            Pos2::new(
                origin.x + anchor.origin.0 as f32,
                origin.y + (anchor.origin.1 - anchor.height) as f32,
            ),
            Pos2::new(
                origin.x + (anchor.origin.0 + anchor.width) as f32,
                origin.y + (anchor.origin.1 + anchor.depth) as f32,
            ),
        );
        painter.rect_filled(rect, 0.0, MT_NESTING);
        paint_bevel(painter, rect, MT_SHADOW, MT_LIGHT);
    }
}

/// Split the palettes the way MathType's two rows do: the first row holds symbols (single
/// characters a click inserts), the second holds templates (structures with slots). Each palette
/// declares its row, because a symbol panel may hold template entries: the embellishment panel
/// decorates a base exactly as the accent templates do.
fn split_palettes(all: &[Palette]) -> (Vec<&Palette>, Vec<&Palette>) {
    let mut symbols = Vec::new();
    let mut templates = Vec::new();
    for palette in all {
        match palette.kind {
            PaletteKind::Symbols => symbols.push(palette),
            PaletteKind::Templates => templates.push(palette),
        }
    }
    (symbols, templates)
}

/// The keyboard target of a palette button.
fn button_target(response: &egui::Response) -> ToolbarTarget {
    ToolbarTarget {
        id: response.id,
        rect: response.rect,
        action: ToolbarAction::Palette,
    }
}

/// Record the popup a palette button opened, when its grid was laid out this frame.
fn collect_popup(
    targets: &mut ToolbarTargets,
    button: &egui::Response,
    grid: &PaletteReport,
    ctx: &egui::Context,
) {
    let popup_id = egui::Popup::default_response_id(button);
    if egui::Popup::is_id_open(ctx, popup_id) && !grid.cells.is_empty() {
        targets.popup = Some(PopupTargets {
            button_id: button.id,
            popup_id,
            cells: grid
                .cells
                .iter()
                .map(|cell| ToolbarTarget {
                    id: cell.id,
                    rect: cell.rect,
                    action: ToolbarAction::Item,
                })
                .collect(),
        });
    }
}

/// A direction the arrow keys move the toolbar focus in.
#[derive(Clone, Copy)]
enum FocusStep {
    Left,
    Right,
    Up,
    Down,
}

/// Take a bare, unmodified press of `key` from this frame's input.
fn consume_plain_key(ctx: &egui::Context, key: egui::Key) -> bool {
    ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key))
}

/// Whether this frame carries any key press at all.
fn any_key_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|input| {
        input
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))
    })
}

/// Return the keyboard to the equation.
fn clear_keyboard_focus(ctx: &egui::Context) {
    if let Some(id) = ctx.memory(|memory| memory.focused()) {
        ctx.memory_mut(|memory| memory.surrender_focus(id));
    }
}

/// The next button of a row in `direction`, or none at either end.
fn step_index(targets: &[ToolbarTarget], index: usize, direction: FocusStep) -> Option<egui::Id> {
    let next = match direction {
        FocusStep::Left => index.checked_sub(1)?,
        FocusStep::Right => index + 1,
        FocusStep::Up | FocusStep::Down => return None,
    };
    targets.get(next).map(|target| target.id)
}

/// Whether two cells sit on the same line of a wrapped grid.
fn same_line(a: egui::Rect, b: egui::Rect) -> bool {
    a.top() < b.bottom() && b.top() < a.bottom()
}

/// The nearest cell of a wrapped grid in `direction`, or none at its edge.
fn neighbour_cell(
    targets: &[ToolbarTarget],
    index: usize,
    direction: FocusStep,
) -> Option<egui::Id> {
    let current = targets.get(index)?.rect;
    let mut best: Option<(egui::Vec2, egui::Id)> = None;
    for (other_index, target) in targets.iter().enumerate() {
        if other_index == index {
            continue;
        }
        let dx = target.rect.center().x - current.center().x;
        let dy = target.rect.center().y - current.center().y;
        let score = match direction {
            FocusStep::Left if dx < 0.0 && same_line(current, target.rect) => {
                egui::vec2(-dx, dy.abs())
            }
            FocusStep::Right if dx > 0.0 && same_line(current, target.rect) => {
                egui::vec2(dx, dy.abs())
            }
            FocusStep::Up if dy < 0.0 => egui::vec2(dy.abs(), dx.abs()),
            FocusStep::Down if dy > 0.0 => egui::vec2(dy.abs(), dx.abs()),
            _ => continue,
        };
        let closer = best.is_none_or(|(best_score, _)| {
            score.x < best_score.x || (score.x == best_score.x && score.y < best_score.y)
        });
        if closer {
            best = Some((score, target.id));
        }
    }
    best.map(|(_, id)| id)
}

/// A palette button the way MathType draws one: a raised square showing two of the palette's
/// entries side by side in the math font. Hovering names the palette; pressing opens the grid.
fn palette_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    metrics: &FaceMetrics,
    textures: &std::cell::RefCell<GlyphTextureRegistry>,
    display: DisplaySize,
) -> egui::Response {
    // Two entries side by side is what reads at this size; three would crowd.
    const SHOWN: usize = 2;
    let shown: Vec<PaletteItem> = palette
        .columns
        .iter()
        .flat_map(|column| column.iter().copied())
        .take(SHOWN)
        .collect();
    let cell_widths: Vec<f32> = shown
        .iter()
        .map(|item| palette_button_cell_width(*item, metrics, display))
        .collect();
    let width = cell_widths.iter().sum::<f32>() + scaled(8.0, display);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, scaled(PALETTE_BUTTON_CELL, display)),
        egui::Sense::click(),
    );
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        let pressed = response.is_pointer_button_down_on();
        ui.painter().rect_filled(rect, 0.0, MT_FACE);
        // Raised at rest, sunken while pressed: the classic button's only feedback.
        if pressed {
            paint_bevel(ui.painter(), rect, MT_SHADOW, MT_LIGHT);
        } else {
            paint_bevel(ui.painter(), rect, MT_LIGHT, MT_SHADOW);
        }
        let pad = scaled(4.0, display);
        let mut left = rect.left() + pad;
        for (item, cell_width) in shown.iter().zip(&cell_widths) {
            let cell = egui::Rect::from_min_max(
                Pos2::new(left, rect.top() + scaled(3.0, display)),
                Pos2::new(left + cell_width, rect.bottom() - scaled(3.0, display)),
            );
            left += cell_width;
            draw_palette_item(
                &ui.painter().with_clip_rect(rect),
                cell,
                *item,
                metrics,
                visuals.text_color(),
                textures,
                display,
                None,
            );
        }
    }
    let response = response.on_hover_text(palette_text::palette_name(palette.id));
    if response.has_focus() {
        paint_focus_ring(ui.painter(), response.rect);
    }
    response
}

/// Width a palette entry needs in a button preview. Glyphs and icons read at a fixed cell, a
/// template takes more when its preview would otherwise be squeezed.
fn palette_button_cell_width(
    item: PaletteItem,
    metrics: &FaceMetrics,
    display: DisplaySize,
) -> f32 {
    match item {
        PaletteItem::Template(template) => template_button_cell_width(template, metrics, display),
        PaletteItem::Symbol { .. } | PaletteItem::Space(_) | PaletteItem::Align => {
            scaled(PALETTE_BUTTON_CELL, display)
        }
        _ => scaled(PALETTE_BUTTON_CELL, display),
    }
}

/// Width a template preview needs in a palette button. The standard cell holds the preview
/// unless its ink at `PALETTE_TEMPLATE_INK` would be wider, in which case the cell grows so
/// the preview is sized by height rather than squeezed by its width.
fn template_button_cell_width(
    template: mt_edit::Template,
    metrics: &FaceMetrics,
    display: DisplaySize,
) -> f32 {
    let cell_height = scaled(PALETTE_BUTTON_CELL, display) - 2.0 * scaled(3.0, display);
    let math = mt_core::Math::new(template.build().0);
    let (ink_width, ink_height) = probe_ink_extent(&math, metrics);
    let scale = f64::from(cell_height * PALETTE_TEMPLATE_INK) / ink_height;
    // Half a point of slack keeps the rounded cell width from shrinking the preview.
    let needed = (ink_width * scale + 4.5) as f32;
    scaled(PALETTE_BUTTON_CELL, display).max(needed)
}

/// A canvas selection being carried to the Small bar.
#[derive(Clone, Debug)]
struct DraggedSelection {
    math: mt_core::Math,
}

/// What one frame of the Small bar reports.
struct SmallBarReport {
    /// The rectangle the bar occupied this frame; only the frame-level tests read it.
    #[cfg(test)]
    rect: Rect,
    /// A selection is being carried over the bar; the editor paints the highlight from the
    /// same value, and only the frame-level tests read it back.
    #[cfg(test)]
    hovered: bool,
    /// The selection released on the bar.
    dropped: Option<mt_core::Math>,
    /// The entry clicked, as an index into the bar's entries.
    clicked: Option<usize>,
    /// The entry cells, for the toolbar's keyboard focus.
    cells: Vec<PaletteCell>,
}

/// Draw the Small bar: one row of entry cells on a sunken band, empty until a selection is
/// dropped on it. Reports the entry clicked, the selection released on the bar, and whether a
/// carried selection is over it.
fn draw_small_bar_contents(
    ui: &mut egui::Ui,
    entries: &[small_bar::SmallBarEntry],
    metrics: &FaceMetrics,
    textures: &std::cell::RefCell<GlyphTextureRegistry>,
    display: DisplaySize,
) -> SmallBarReport {
    let cell = PALETTE_CELL * display.scale();
    let margin = scaled(4.0, display) as i8;
    let mut clicked = None;
    let mut cells = Vec::new();
    let frame = egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(Stroke::new(1.0, MT_SHADOW))
        .inner_margin(egui::Margin::symmetric(margin, margin))
        .show(ui, |ui| {
            ui.set_min_size(egui::vec2(ui.available_width(), cell.y));
            if entries.is_empty() {
                ui.weak(t!(Text::SmallBarDropHint));
                return;
            }
            ui.horizontal_wrapped(|ui| {
                for (index, entry) in entries.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(cell, Sense::click());
                    let visuals = ui.style().interact(&response);
                    ui.painter().rect_filled(rect, 2.0, visuals.weak_bg_fill);
                    let painter = ui.painter().with_clip_rect(rect.shrink(1.0));
                    draw_math_preview(
                        &painter,
                        rect.shrink(2.0),
                        &entry.math,
                        metrics,
                        visuals.text_color(),
                        textures,
                    );
                    if response.has_focus() {
                        paint_focus_ring(ui.painter(), rect);
                    }
                    if response.clicked() {
                        clicked = Some(index);
                    }
                    cells.push(PaletteCell {
                        id: response.id,
                        rect,
                    });
                }
            });
        });
    let response = frame.response;
    let hovered = response.dnd_hover_payload::<DraggedSelection>().is_some();
    let dropped = response
        .dnd_release_payload::<DraggedSelection>()
        .map(|dragged| dragged.math.clone());
    if hovered {
        ui.painter().rect_stroke(
            response.rect,
            0.0,
            Stroke::new(2.0, MT_NAVY),
            egui::StrokeKind::Inside,
        );
    }
    SmallBarReport {
        #[cfg(test)]
        rect: response.rect,
        #[cfg(test)]
        hovered,
        dropped,
        clicked,
        cells,
    }
}

/// The character a palette preview draws for an entry: the styled variant when the entry names
/// a face.
fn palette_glyph(ch: char, font: Font) -> char {
    math_variant(ch, font)
}

/// A glyph's ink in the math face the palette previews draw with, in em.
struct PaletteInk {
    /// Ink height.
    height: f64,
    /// How far the ink centre sits above the baseline.
    center: f64,
    /// Left edge relative to the glyph's origin.
    left: f64,
    /// Ink width.
    width: f64,
}

/// Measure `ch` in the math face the palette previews draw with. The bounding box carries the
/// ink's real extents, so a prime's ink above the baseline keeps its place instead of being
/// treated as a line box with no depth.
fn palette_preview_ink(metrics: &FaceMetrics, ch: char) -> PaletteInk {
    const FALLBACK: PaletteInk = PaletteInk {
        height: 0.6,
        center: 0.3,
        left: 0.05,
        width: 0.5,
    };
    let face = metrics.faces().main();
    let units = f64::from(face.units_per_em());
    if units <= 0.0 {
        return FALLBACK;
    }
    let Some(bounds) = face
        .glyph_index(ch)
        .and_then(|glyph| face.glyph_bounding_box(glyph))
    else {
        return FALLBACK;
    };
    let top = f64::from(bounds.y_max) / units;
    let bottom = f64::from(bounds.y_min) / units;
    let left = f64::from(bounds.x_min) / units;
    let right = f64::from(bounds.x_max) / units;
    PaletteInk {
        height: (top - bottom).max(0.01),
        center: (top + bottom) / 2.0,
        left,
        width: (right - left).max(0.01),
    }
}

/// Draw one symbol preview. Every symbol's ink stands `PALETTE_SYMBOL_INK` tall, unless the
/// ink would be wider than the cell. A flat glyph is limited by its width instead, so it fills
/// the cell rather than shrinking to a dot. The ink's centre, not the font's line box centre,
/// sits on the cell centre, which keeps a prime and an integral, or the two entries of one
/// button, level and equal in size.
fn draw_palette_symbol(
    painter: &egui::Painter,
    cell: egui::Rect,
    ch: char,
    font: Font,
    metrics: &FaceMetrics,
    color: egui::Color32,
    ink_target: f32,
) {
    let glyph = palette_glyph(ch, font);
    let ink = palette_preview_ink(metrics, glyph);
    let size = palette_symbol_size(&ink, cell, ink_target);
    draw_glyph_ink(painter, glyph, size, cell.center(), metrics, color);
}

/// Draw one glyph at `size` with its ink centred on `center`. The face is the math face the
/// palette previews use, and the ink box rather than the font line box decides the position.
fn draw_glyph_ink(
    painter: &egui::Painter,
    glyph: char,
    size: f64,
    center: Pos2,
    metrics: &FaceMetrics,
    color: egui::Color32,
) {
    let ink = palette_preview_ink(metrics, glyph);
    let font_id = FontId::new(size as f32, FontFamily::Name(MATH_FAMILY.into()));
    let galley = painter.layout_no_wrap(glyph.to_string(), font_id, color);
    let Some((placed, glyph_shape)) = galley
        .rows
        .first()
        .and_then(|row| Some((row, row.row.glyphs.first()?)))
    else {
        return;
    };
    let baseline_from_top = f64::from(placed.pos.y + glyph_shape.pos.y);
    let ink_center_from_left = f64::from(glyph_shape.pos.x) + (ink.left + ink.width / 2.0) * size;
    let top_left = Pos2::new(
        center.x - ink_center_from_left as f32,
        center.y + (ink.center * size - baseline_from_top) as f32,
    );
    painter.galley(top_left, galley, color);
}

/// Font size a symbol preview is drawn at. Without a target the ink stands
/// `PALETTE_SYMBOL_INK` tall. With one it stands that tall. Either way the width caps the size,
/// so a glyph wider than the cell shrinks instead of being clipped.
fn palette_symbol_size(ink: &PaletteInk, cell: egui::Rect, ink_target: f32) -> f64 {
    let mut size = f64::from(ink_target) / ink.height;
    let room = f64::from(cell.width() - 2.0);
    if ink.width * size > room {
        size = room / ink.width;
    }
    size
}

/// Ink height a palette symbol is drawn at, in points at the medium display size.
const PALETTE_SYMBOL_INK: f32 = 14.0;
/// Ink height the space and alignment icons are drawn at in a toolbar button. Ten points keeps
/// their ink within 1.5 of the symbol preview while leaving room for the widest space.
const PALETTE_TOOLBAR_ICON_INK: f32 = 10.0;
/// Ink height every entry of a popup line is drawn at. Twelve points fits two reference letters
/// and the widest space inside one cell, and stays readable at the 2x screenshot scale.
const PALETTE_POPUP_INK: f32 = 12.0;
/// Ink height a template preview is drawn at, as a share of its cell height. A template's
/// shape carries its meaning, so it stands taller than a symbol preview.
const PALETTE_TEMPLATE_INK: f32 = 0.75;

#[allow(clippy::too_many_arguments)]
fn draw_palette_item(
    painter: &egui::Painter,
    cell: egui::Rect,
    item: PaletteItem,
    metrics: &FaceMetrics,
    color: egui::Color32,
    textures: &std::cell::RefCell<GlyphTextureRegistry>,
    display: DisplaySize,
    ink: Option<f32>,
) {
    match item {
        PaletteItem::Symbol { ch, font, .. } => {
            draw_palette_symbol(
                painter,
                cell,
                ch,
                font,
                metrics,
                color,
                ink.unwrap_or_else(|| scaled(PALETTE_SYMBOL_INK, display)),
            );
        }
        PaletteItem::Template(template) => {
            let math = mt_core::Math::new(template.build().0);
            draw_palette_template(painter, cell, &math, metrics, color, textures, ink);
        }
        PaletteItem::Space(space) => draw_space_icon(
            painter,
            cell,
            space,
            metrics,
            color,
            ink.unwrap_or_else(|| scaled(PALETTE_TOOLBAR_ICON_INK, display)),
        ),
        PaletteItem::Align => draw_align_icon(
            painter,
            cell,
            color,
            ink.unwrap_or_else(|| scaled(PALETTE_TOOLBAR_ICON_INK, display)),
        ),
        _ => {}
    }
}

/// Gap between the two reference letters of a space icon, in points at the medium size. The
/// five palette spaces step apart by at least three points so the order reads at a glance.
fn space_icon_gap(space: Space) -> f32 {
    match space {
        Space::ZeroWidth => 0.0,
        Space::OnePoint => 3.0,
        Space::Thin => 6.0,
        Space::Thick => 10.0,
        Space::Quad => 18.0,
        _ => (space.em(12.0) * 16.0).clamp(0.0, 18.0) as f32,
    }
}

/// Draws two reference letters with the gap the space puts between them. Both letters stand
/// `ink` points tall, and the pair shrinks its gap before it overflows the cell.
fn draw_space_icon(
    painter: &egui::Painter,
    cell: egui::Rect,
    space: Space,
    metrics: &FaceMetrics,
    color: egui::Color32,
    ink: f32,
) {
    let left_glyph = palette_glyph('a', Font::Italic);
    let right_glyph = palette_glyph('b', Font::Italic);
    let left_ink = palette_preview_ink(metrics, left_glyph);
    let right_ink = palette_preview_ink(metrics, right_glyph);
    let mut left_size = f64::from(ink) / left_ink.height;
    let mut right_size = f64::from(ink) / right_ink.height;
    let mut left_width = left_ink.width * left_size;
    let mut right_width = right_ink.width * right_size;
    let room = f64::from(cell.width() - 2.0);
    let mut gap = f64::from(space_icon_gap(space)) * f64::from(ink) / 14.0;
    let natural = left_width + gap + right_width;
    if natural > room {
        gap = (room - left_width - right_width).max(0.0);
        if left_width + right_width > room {
            let shrink = room / (left_width + right_width);
            left_size *= shrink;
            right_size *= shrink;
            left_width *= shrink;
            right_width *= shrink;
        }
    }
    let total = left_width + gap + right_width;
    let left_x = f64::from(cell.center().x) - total / 2.0;
    draw_glyph_ink(
        painter,
        left_glyph,
        left_size,
        Pos2::new((left_x + left_width / 2.0) as f32, cell.center().y),
        metrics,
        color,
    );
    draw_glyph_ink(
        painter,
        right_glyph,
        right_size,
        Pos2::new(
            (left_x + left_width + gap + right_width / 2.0) as f32,
            cell.center().y,
        ),
        metrics,
        color,
    );
}

/// Draws the alignment mark: a dashed vertical line standing on a triangular foot, `ink`
/// points tall and centred on the cell.
fn draw_align_icon(painter: &egui::Painter, cell: egui::Rect, color: egui::Color32, ink: f32) {
    let height = ink.max(1.0);
    let center = cell.center();
    let top = center.y - height / 2.0;
    let base = center.y + height / 2.0;
    let foot = (height * 0.3).max(2.0);
    let apex = (base - foot).max(top);
    let dash = (height * 0.18).max(1.0);
    let period = (height * 0.3).max(dash + 1.0);
    let stroke = egui::Stroke::new((height * 0.07).max(1.0), color);
    let mut y = top;
    while y < apex {
        painter.line_segment(
            [
                Pos2::new(center.x, y),
                Pos2::new(center.x, (y + dash).min(apex)),
            ],
            stroke,
        );
        y += period;
    }
    let half = (height * 0.3).max(2.0);
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x - half, base),
            Pos2::new(center.x + half, base),
            Pos2::new(center.x, apex),
        ],
        color,
        egui::Stroke::NONE,
    ));
}

/// Size formula previews are measured at before scaling to their cell.
const PREVIEW_PROBE_SIZE: f64 = 12.0;

/// Ink width and height of `math` at the probe size.
fn probe_ink_extent(math: &mt_core::Math, metrics: &FaceMetrics) -> (f64, f64) {
    let probe = layout(math, metrics, &LayoutStyle::display(PREVIEW_PROBE_SIZE));
    (
        probe.width().max(0.01),
        (probe.height() + probe.depth()).max(0.01),
    )
}

/// Ink width and height of `math` when laid out at `size`. Unlike the probe extent, this is the
/// extent the drawn boxes actually take, so a matrix's minimum rule and delimiter sizes are
/// included.
fn preview_ink_at(math: &mt_core::Math, metrics: &FaceMetrics, size: f64) -> (f64, f64) {
    let boxes = layout(math, metrics, &LayoutStyle::display(size));
    (
        boxes.width().max(0.01),
        (boxes.height() + boxes.depth()).max(0.01),
    )
}

/// Font size that makes `math`'s drawn ink stand `target` points tall, shrinking it when the
/// cell is narrower than the ink. A template's layout is not linear in the font size (minimum
/// rule and delimiter sizes), so the size is refined by laying the formula out again.
fn fit_preview_size(
    math: &mt_core::Math,
    metrics: &FaceMetrics,
    cell: egui::Rect,
    target: f64,
) -> f64 {
    let (ink_width, ink_height) = probe_ink_extent(math, metrics);
    let room_width = f64::from(cell.width() - 4.0);
    let mut size = (PREVIEW_PROBE_SIZE * target / ink_height)
        .min(PREVIEW_PROBE_SIZE * room_width / ink_width)
        .clamp(3.0, 64.0);
    for _ in 0..4 {
        let (width, height) = preview_ink_at(math, metrics, size);
        let scale = (target / height).min(room_width / width);
        if (scale - 1.0).abs() < 0.01 {
            break;
        }
        let next = (size * scale).clamp(3.0, 64.0);
        if (next - size).abs() < 0.01 {
            break;
        }
        size = next;
    }
    size
}

/// Font size a formula preview is laid out at when the ink should fill the cell as far as
/// both dimensions allow.
fn fill_preview_size(math: &mt_core::Math, metrics: &FaceMetrics, cell: egui::Rect) -> f64 {
    let (ink_width, ink_height) = probe_ink_extent(math, metrics);
    let room = egui::vec2(cell.width() - 4.0, cell.height() - 4.0);
    let scale = f64::min(
        f64::from(room.x) / ink_width,
        f64::from(room.y) / ink_height,
    );
    (PREVIEW_PROBE_SIZE * scale).clamp(3.0, 64.0)
}

/// Font size a formula preview is laid out at when its ink should stand `fraction` of the
/// cell height tall, shrunk to the width if the cell is too narrow. Used by the toolbar, where
/// the linear estimate is stable and cheaper than fitting the drawn layout.
fn fraction_preview_size(
    math: &mt_core::Math,
    metrics: &FaceMetrics,
    cell: egui::Rect,
    fraction: f32,
) -> f64 {
    let (ink_width, ink_height) = probe_ink_extent(math, metrics);
    let room_width = f64::from(cell.width() - 4.0);
    let scale = f64::min(
        f64::from(cell.height()) * f64::from(fraction) / ink_height,
        room_width / ink_width,
    );
    (PREVIEW_PROBE_SIZE * scale).clamp(3.0, 64.0)
}

/// Draw `math` centred in `cell`, scaled so its ink fits. A formula is laid out once at a
/// probe size and again at the size that makes it fit, so a wide expression gets a smaller
/// preview instead of a clipped one.
fn draw_math_preview(
    painter: &egui::Painter,
    cell: egui::Rect,
    math: &mt_core::Math,
    metrics: &FaceMetrics,
    color: egui::Color32,
    textures: &std::cell::RefCell<GlyphTextureRegistry>,
) {
    let size = fill_preview_size(math, metrics, cell);
    draw_math_boxes(painter, cell, math, metrics, color, textures, size);
}

/// Draw a template entry's preview. Without a target it stands `PALETTE_TEMPLATE_INK` of the
/// cell height tall, so a flat matrix stands as tall as a tall fraction instead of being
/// squeezed by its width. With a target it stands that many points tall.
fn draw_palette_template(
    painter: &egui::Painter,
    cell: egui::Rect,
    math: &mt_core::Math,
    metrics: &FaceMetrics,
    color: egui::Color32,
    textures: &std::cell::RefCell<GlyphTextureRegistry>,
    ink_target: Option<f32>,
) {
    let size = match ink_target {
        Some(target) => fit_preview_size(math, metrics, cell, f64::from(target)),
        None => fraction_preview_size(math, metrics, cell, PALETTE_TEMPLATE_INK),
    };
    draw_math_boxes(painter, cell, math, metrics, color, textures, size);
}

/// Lay `math` out at `size` and draw it with its ink centred in `cell`.
fn draw_math_boxes(
    painter: &egui::Painter,
    cell: egui::Rect,
    math: &mt_core::Math,
    metrics: &FaceMetrics,
    color: egui::Color32,
    textures: &std::cell::RefCell<GlyphTextureRegistry>,
    size: f64,
) {
    let center = cell.center();
    let boxes = layout(math, metrics, &LayoutStyle::display(size));
    let origin = Pos2::new(
        center.x - boxes.width() as f32 / 2.0,
        center.y + ((boxes.height() - boxes.depth()) / 2.0) as f32,
    );
    draw_boxes(
        painter,
        &boxes,
        origin,
        metrics,
        DrawStyle::from_ink(color),
        textures,
    );
}

/// Room one popup grid wraps at; wide palettes flow onto extra lines inside it. Kept wide
/// enough that the long palettes wrap into as few lines as they did at smaller cells.
const PALETTE_POPUP_WIDTH: f32 = 800.0;
/// Size of one entry cell in the always-visible palette rows. Thin strokes are easy to miss,
/// so the cell is the click target and carries slack in both directions.
const PALETTE_CELL: egui::Vec2 = egui::Vec2::new(48.0, 40.0);
/// Side of one preview cell inside a palette button; the button is as tall as one cell and
/// two cells wide, so its outline keeps the previews in proportion.
const PALETTE_BUTTON_CELL: f32 = 34.0;
/// Gap between neighbouring entries of one palette.
const PALETTE_GAP: f32 = 3.0;
/// Extra gap that keeps the groups of a palette apart from one another.
const PALETTE_GROUP_GAP: f32 = 14.0;
/// Gap between one palette row and the next.
const PALETTE_ROW_GAP: f32 = 4.0;
/// Margin a popup leaves on both sides of the window.
const PALETTE_POPUP_MARGIN: f32 = 16.0;

/// Room a popup grid gets: its own width, capped to the window so a narrow window wraps the
/// grid onto more lines instead of clipping it, and never below one entry.
fn palette_popup_width(screen_width: f32, display: DisplaySize) -> f32 {
    scaled(PALETTE_POPUP_WIDTH, display)
        .min(screen_width - PALETTE_POPUP_MARGIN)
        .max(scaled(PALETTE_CELL.x, display))
}

/// One palette's grid laid out for a popup: the entry cells and the height they take.
struct PaletteRow {
    top: f32,
    height: f32,
    cells: Vec<(PaletteItem, egui::Rect)>,
    /// Ink height each cell is drawn at, parallel to `cells`. `None` keeps the entry's own
    /// default target, as category rows do.
    inks: Vec<Option<f32>>,
}

/// What one frame of a palette block reports: the entry clicked, the entry or palette button
/// under the pointer whose description the status bar shows, and the entry cells painted.
#[derive(Default)]
struct PaletteReport {
    chosen: Option<PaletteItem>,
    hovered: Option<String>,
    cells: Vec<PaletteCell>,
}

impl PaletteReport {
    /// Fold `later`'s chosen entry and hover text in; what this report already knows wins. The
    /// cells stay with the block that painted them, because each bar keeps its own targets.
    fn and(&mut self, later: Self) {
        if self.chosen.is_none() {
            self.chosen = later.chosen;
        }
        if self.hovered.is_none() {
            self.hovered = later.hovered;
        }
    }
}

/// One entry cell a palette block painted, kept so the keyboard can focus it.
#[derive(Clone, Copy)]
struct PaletteCell {
    id: egui::Id,
    rect: egui::Rect,
}

/// A toolbar control the keyboard can focus.
#[derive(Clone, Copy)]
struct ToolbarTarget {
    id: egui::Id,
    rect: egui::Rect,
    action: ToolbarAction,
}

/// The kind of control a toolbar focus target is. egui turns Enter on a focused control into a
/// click, so this only decides what happens to the focus after the click.
#[derive(Clone, Copy)]
enum ToolbarAction {
    /// A palette button, whose click opens or closes its popup.
    Palette,
    /// An entry, whose click inserts it.
    Item,
    /// A category tab, whose click shows its category.
    Category,
}

/// Every keyboard focus target one toolbar frame painted, grouped by the bar it belongs to.
#[derive(Default)]
struct ToolbarTargets {
    symbols: Vec<ToolbarTarget>,
    templates: Vec<ToolbarTarget>,
    tabs: Vec<ToolbarTarget>,
    /// The entries of the shown category bar.
    category: Vec<ToolbarTarget>,
    /// The entries of the Small bar.
    small_bar: Vec<ToolbarTarget>,
    /// The open popup, when one is open.
    popup: Option<PopupTargets>,
}

/// The open palette popup: its button, its popup id, and its entry cells.
struct PopupTargets {
    button_id: egui::Id,
    popup_id: egui::Id,
    cells: Vec<ToolbarTarget>,
}

/// The bar a focus target belongs to, which decides how the arrow keys move between targets.
enum ToolbarArea<'a> {
    /// A row of palette buttons, moved through in index order.
    Buttons(&'a [ToolbarTarget]),
    /// The category tabs, moved through in index order.
    Tabs(&'a [ToolbarTarget]),
    /// A wrapped grid of entries, moved through by their positions.
    Cells(&'a [ToolbarTarget]),
}

impl ToolbarTargets {
    /// The bar holding `id` and the target's index in it.
    fn area_of(&self, id: egui::Id) -> Option<(ToolbarArea<'_>, usize)> {
        let find = |targets: &'_ [ToolbarTarget]| targets.iter().position(|target| target.id == id);
        if let Some(index) = find(&self.symbols) {
            return Some((ToolbarArea::Buttons(&self.symbols), index));
        }
        if let Some(index) = find(&self.templates) {
            return Some((ToolbarArea::Buttons(&self.templates), index));
        }
        if let Some(index) = find(&self.tabs) {
            return Some((ToolbarArea::Tabs(&self.tabs), index));
        }
        if let Some(index) = find(&self.category) {
            return Some((ToolbarArea::Cells(&self.category), index));
        }
        if let Some(index) = find(&self.small_bar) {
            return Some((ToolbarArea::Cells(&self.small_bar), index));
        }
        self.popup.as_ref().and_then(|popup| {
            find(&popup.cells).map(|index| (ToolbarArea::Cells(&popup.cells), index))
        })
    }

    /// The open popup holding `id`.
    fn popup_of(&self, id: egui::Id) -> Option<&PopupTargets> {
        self.popup
            .as_ref()
            .filter(|popup| popup.cells.iter().any(|cell| cell.id == id))
    }
}

/// Which grid a palette block is laid out for. A toolbar category row keeps the fixed cell
/// every entry shares. A popup gives an entry the width its preview needs at one ink height,
/// so a wide matrix or a flat ellipsis stops shrinking to a dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaletteGrid {
    Category,
    Popup,
}

/// The fixed cell of a category row.
#[cfg(test)]
fn palette_cell_size(display: DisplaySize) -> egui::Vec2 {
    PALETTE_CELL * display.scale()
}

/// The cell one entry is drawn in. Popup cells never get narrower or shorter than the fixed
/// category cell, so the click target never shrinks.
fn palette_entry_cell_size(
    item: PaletteItem,
    display: DisplaySize,
    metrics: &FaceMetrics,
    grid: PaletteGrid,
    target: f32,
) -> egui::Vec2 {
    let base = PALETTE_CELL * display.scale();
    if grid == PaletteGrid::Category {
        return base;
    }
    let width = match item {
        PaletteItem::Space(_) | PaletteItem::Align => base.x,
        PaletteItem::Symbol { ch, font, .. } => {
            let ink = palette_preview_ink(metrics, palette_glyph(ch, font));
            (ink.width * f64::from(target) / ink.height) as f32 + scaled(6.0, display)
        }
        PaletteItem::Template(template) => {
            let math = mt_core::Math::new(template.build().0);
            let wide = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(10_000.0, base.y));
            let size = fit_preview_size(&math, metrics, wide, f64::from(target));
            let (ink_width, _) = preview_ink_at(&math, metrics, size);
            ink_width as f32 + scaled(8.0, display)
        }
        _ => base.x,
    };
    egui::vec2(width.max(base.x), base.y)
}

/// Smallest ink height a popup entry can actually reach. A tall matrix cannot shrink below the
/// layout's minimum row and rule sizes, so its line must target that floor rather than a fixed
/// twelve points.
fn palette_item_min_ink(item: PaletteItem, display: DisplaySize, metrics: &FaceMetrics) -> f32 {
    let target = scaled(PALETTE_POPUP_INK, display);
    match item {
        PaletteItem::Template(template) => {
            let math = mt_core::Math::new(template.build().0);
            let floor = preview_ink_at(&math, metrics, 3.0).1 as f32;
            target.max(floor)
        }
        _ => target,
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
/// Every entry on one popup line shares the line's ink height, lowered when a single entry is
/// too wide for the whole row.
fn palette_rows(
    palettes: &[Palette],
    origin: Pos2,
    width: f32,
    display: DisplaySize,
    metrics: &FaceMetrics,
    grid: PaletteGrid,
) -> Vec<PaletteRow> {
    let left = origin.x;
    let right = origin.x + width;
    let gap = scaled(PALETTE_GAP, display);
    let group_gap = scaled(PALETTE_GROUP_GAP, display);
    let row_gap = scaled(PALETTE_ROW_GAP, display);
    let mut top = origin.y;
    let mut rows = Vec::new();
    for palette in palettes {
        let popup_ink = (grid == PaletteGrid::Popup).then(|| {
            let mut target = scaled(PALETTE_POPUP_INK, display);
            for column in palette.columns {
                for item in *column {
                    target = target.max(palette_item_min_ink(*item, display, metrics));
                }
            }
            target
        });
        let mut cells = Vec::new();
        let mut inks: Vec<Option<f32>> = Vec::new();
        let mut line_start_index = 0usize;
        let mut line_ink = popup_ink;
        let mut x = left;
        let mut y = top;
        let mut line_height = 0.0f32;
        let mut line_start = true;
        for (column_index, column) in palette.columns.iter().enumerate() {
            for (item_index, item) in column.iter().enumerate() {
                let mut size = palette_entry_cell_size(
                    *item,
                    display,
                    metrics,
                    grid,
                    popup_ink.unwrap_or(0.0),
                );
                let mut item_ink = popup_ink;
                if let Some(target) = popup_ink {
                    if size.x > width {
                        item_ink = Some(target * width / size.x);
                        size.x = width;
                    }
                }
                let mut step = if line_start {
                    0.0
                } else if item_index == 0 && column_index > 0 {
                    group_gap
                } else {
                    gap
                };
                if !line_start && x + step + size.x > right {
                    for ink in &mut inks[line_start_index..] {
                        *ink = line_ink;
                    }
                    y += line_height + gap;
                    x = left;
                    line_height = 0.0;
                    step = 0.0;
                    line_start_index = cells.len();
                    line_ink = popup_ink;
                }
                let rect = egui::Rect::from_min_size(Pos2::new(x + step, y), size);
                cells.push((*item, rect));
                inks.push(None);
                x = rect.right();
                line_start = false;
                line_height = line_height.max(size.y);
                if let (Some(line), Some(item)) = (line_ink, item_ink) {
                    line_ink = Some(line.min(item));
                }
            }
        }
        for ink in &mut inks[line_start_index..] {
            *ink = line_ink;
        }
        let height = (y + line_height - top).max(scaled(PALETTE_CELL.y, display));
        rows.push(PaletteRow {
            top,
            height,
            cells,
            inks,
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
    textures: &std::cell::RefCell<GlyphTextureRegistry>,
    display: DisplaySize,
) -> PaletteReport {
    let origin = ui.cursor().min;
    let offset = origin.to_vec2();
    // The popup hugs its content: the grid's own cells decide the width, so a
    // narrow palette opens a narrow popup instead of a stretched one.
    let content_width = rows
        .iter()
        .flat_map(|row| row.cells.iter())
        .map(|(_, rect)| rect.right())
        .fold(0.0f32, f32::max);
    let content_height = palette_rows_height(rows);
    ui.allocate_exact_size(
        egui::vec2(
            content_width.max(scaled(PALETTE_CELL.x, display)),
            content_height,
        ),
        Sense::hover(),
    );
    let theme = ui.visuals().clone();
    let mut report = PaletteReport::default();
    for (row_index, row) in rows.iter().enumerate() {
        let band = egui::Rect::from_min_size(
            Pos2::new(origin.x, origin.y + row.top),
            egui::vec2(content_width, row.height),
        );
        ui.painter().rect_filled(band, 3.0, theme.faint_bg_color);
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
                textures,
                display,
                row.inks.get(cell_index).copied().flatten(),
            );
            if response.has_focus() {
                paint_focus_ring(ui.painter(), rect);
            }
            if response.clicked() {
                report.chosen = Some(*item);
            }
            if response.hovered() {
                report.hovered = Some(palette_text::item_tooltip(*item));
            }
            let response = response.on_hover_text(palette_text::item_tooltip(*item));
            report.cells.push(PaletteCell {
                id: response.id,
                rect,
            });
        }
    }
    report
}

/// The insertion point blinks on a one second cycle, lit a bit over half of it.
const CARET_BLINK_PERIOD_SECS: f64 = 1.0;
const CARET_BLINK_DUTY: f64 = 0.54;

/// Whether the insertion point is lit at `phase` seconds into its blink cycle.
fn caret_blink_on(phase: f64) -> bool {
    phase / CARET_BLINK_PERIOD_SECS < CARET_BLINK_DUTY
}

/// Paint the insertion point for `cursor`, blinking on the frame clock.
fn paint_caret(
    painter: &egui::Painter,
    cursor: &Cursor,
    origin: Pos2,
    anchors: &[RowAnchor],
    size: f32,
    color: Color32,
) {
    let time = painter.ctx().input(|input| input.time);
    // Moving the caret restarts the blink, so the insertion point stays visible while typing;
    // an untouched cycle keeps running from where it is.
    let phase = painter.ctx().data_mut(|data| {
        let origin: Option<CaretBlinkOrigin> = data.get_temp(caret_blink_origin_id());
        let (anchor_cursor, epoch) = match origin {
            Some((last_cursor, epoch)) if *cursor == last_cursor => (last_cursor, epoch),
            Some(_) => ((*cursor).clone(), time),
            None => ((*cursor).clone(), 0.0),
        };
        data.insert_temp(caret_blink_origin_id(), (anchor_cursor, epoch));
        (time - epoch).rem_euclid(CARET_BLINK_PERIOD_SECS)
    });
    // Wake up again right at the blink boundary, so the caret toggles while the user is idle.
    let until_toggle = if caret_blink_on(phase) {
        CARET_BLINK_PERIOD_SECS * CARET_BLINK_DUTY - phase
    } else {
        CARET_BLINK_PERIOD_SECS - phase
    };
    painter
        .ctx()
        .request_repaint_after(Duration::from_secs_f64(until_toggle.max(0.008)));
    if !caret_blink_on(phase) {
        return;
    }
    let Some(anchor) = anchors.iter().find(|anchor| anchor.path == cursor.path) else {
        return;
    };
    let last = anchor.offsets.len().saturating_sub(1);
    let offset = anchor.offsets[cursor.index.min(last)];
    let x = origin.x + (anchor.origin.0 + offset) as f32;
    let baseline = origin.y + anchor.origin.1 as f32;
    let caret = Rect::from_min_max(
        Pos2::new(x, baseline - size * 0.85),
        Pos2::new(x + 1.5, baseline + size * 0.25),
    );
    painter.rect_filled(caret, 0.0, color);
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

/// 节点里是否含有模板。
///
/// 模板是自带槽位的构造，行与字符不算。`Styled` 的槽位数也是 1，路径可以穿过它到达里面的节点，
/// 但它只是给里面的节点加样式或偏移：微调过的字符包在里面仍然不是模板，微调过的分式包在里面
/// 仍然是，所以顺着 `Styled` 往里看。
fn holds_template(node: &mt_core::Node) -> bool {
    match node {
        mt_core::Node::Row(row) => row.iter().any(holds_template),
        mt_core::Node::Styled(styled) => holds_template(&styled.body),
        _ => node.slot_count() > 0,
    }
}

/// 画布上选区覆盖的矩形，没有选区时为 `None`。
///
/// 矩形落在选区归约后的目标行上。区间里含模板（分式、矩阵、嵌套槽位）时，竖向取这一行
/// 排版出的真实高度与深度，保证整块模板都在高亮之内，否则取字号推出的行高。
fn selection_span(editor: &Editor, anchors: &[RowAnchor], origin: Pos2, size: f32) -> Option<Rect> {
    let (path, start, end) = editor.selection_target()?;
    let anchor = anchors.iter().find(|anchor| anchor.path == path)?;
    let last = anchor.offsets.len().saturating_sub(1);
    let x0 = origin.x + (anchor.origin.0 + anchor.offsets[start.min(last)]) as f32;
    let x1 = origin.x + (anchor.origin.0 + anchor.offsets[end.min(last)]) as f32;
    let baseline = origin.y + anchor.origin.1 as f32;
    let with_template = matches!(
        editor.math().node_at(&path),
        Some(mt_core::Node::Row(row))
            if row.get(start..end).is_some_and(|nodes| nodes.iter().any(holds_template))
    );
    let (mut above, mut below) = (size * 0.85, size * 0.25);
    if with_template {
        above = above.max(anchor.height as f32);
        below = below.max(anchor.depth as f32);
    }
    Some(Rect::from_min_max(
        Pos2::new(x0, baseline - above),
        Pos2::new(x1, baseline + below),
    ))
}

/// The selection a drag starting at `press` carries to the Small bar, when the press lands
/// on the current selection.
fn selection_at_press(
    editor: &Editor,
    anchors: &[RowAnchor],
    origin: Pos2,
    size: f32,
    press: Pos2,
) -> Option<mt_core::Math> {
    let span = selection_span(editor, anchors, origin, size)?;
    span.contains(press)
        .then(|| editor.selected_math())
        .flatten()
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
    if let Some((path, start, _)) = editor.selection_target() {
        if let Some(mt_core::Node::Row(row)) = editor.math().node_at(&path) {
            if let Some(font) = row.get(start).and_then(node_font) {
                return font;
            }
        }
    }
    editor.typing_font()
}

/// The functional style the caret or the selection is in.
fn current_style(editor: &Editor) -> Option<StyleItem> {
    if let Some((path, start, _)) = editor.selection_target() {
        if let Some(mt_core::Node::Row(row)) = editor.math().node_at(&path) {
            if let Some(item) = row.get(start).and_then(node_style) {
                return Some(item);
            }
        }
    }
    if let Some(style) = editor.typing_style_ref() {
        return match style {
            StyleRef::User1 => Some(StyleItem::User1),
            StyleRef::User2 => Some(StyleItem::User2),
            // A user style from a later version has no toolbar item. The caret keeps the face
            // the style resolves to, so no functional style is reported.
            _ => None,
        };
    }
    if editor.typing_greek() {
        return Some(StyleItem::GreekSymbol);
    }
    Some(match editor.typing_class() {
        Some(Class::Op) => StyleItem::Function,
        // The automatic style keeps the default face, so it reads as the automatic style rather
        // than as the variable style that names the same face.
        _ if editor.typing_font() == Font::Italic => StyleItem::Math,
        _ => font_style(editor.typing_font()),
    })
}

/// The functional style a node is set in, from the first character it reaches.
fn node_style(node: &mt_core::Node) -> Option<StyleItem> {
    match node {
        mt_core::Node::Styled(styled) => match styled.font {
            Some(font) => Some(font_style(font)),
            None => node_style(&styled.body),
        },
        mt_core::Node::Char(character) => Some(match character.style_ref {
            Some(StyleRef::User1) => StyleItem::User1,
            Some(StyleRef::User2) => StyleItem::User2,
            None => {
                if character.class == Class::Op && character.font == Font::Upright {
                    StyleItem::Function
                } else if character.font == automatic_font(character.ch) {
                    StyleItem::Math
                } else {
                    font_style(character.font)
                }
            }
            // A user style from a later version has no toolbar item; the character keeps the
            // face the style resolves to, which `font_style` reports.
            Some(_) => font_style(character.font),
        }),
        mt_core::Node::Row(row) => row.first().and_then(node_style),
        _ => None,
    }
}

/// The face a character is typed in when no style is chosen for it.
fn automatic_font(ch: char) -> Font {
    if ch.is_alphabetic() {
        Font::Italic
    } else {
        Font::Upright
    }
}

/// The style a structural face stands for.
fn font_style(font: Font) -> StyleItem {
    match font {
        Font::Upright => StyleItem::Text,
        Font::Italic => StyleItem::Variable,
        Font::Bold => StyleItem::VectorMatrix,
        _ => StyleItem::Other,
    }
}

/// Whether a preset can name `font` as a style slot.
///
/// Fences and the Euclid faces are named by an equation stream, not by a preset. A slot that
/// held one would be written back as the standard face of its weight and slant, so the style
/// editor does not offer them.
fn slot_face(font: Font) -> bool {
    mt_style_preset::font_of_name(mt_style_preset::font_name(font)) == Some(font)
}

/// One-line preset summary for the side panel.
fn preset_status(preset: &StylePreset) -> String {
    let alignment = match preset.alignment {
        Side::Left => t!(Text::AlignLeft),
        Side::Center => t!(Text::AlignCenter),
        Side::Right => t!(Text::AlignRight),
        Side::AtRelation => t!(Text::AlignAtRelation),
        Side::AtDecimal => t!(Text::AlignAtDecimal),
        // A preset names a column alignment; an alignment from a later version has no column
        // placement this version can describe.
        _ => t!(Text::AlignUnknown),
    };
    t!(
        Text::PresetStatus,
        full = preset.sizes.full,
        script = preset.sizes.script,
        scriptscript = preset.sizes.script_script,
        symbol = preset.sizes.symbol,
        user1 = preset.sizes.user1,
        user2 = preset.sizes.user2,
        variable = face_name(preset.styles.variable),
        alignment = alignment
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

/// How the canvas paints a box tree: the ink and the empty-slot outline.
#[derive(Clone, Copy)]
struct DrawStyle {
    ink: Color32,
    empty_slot: Color32,
    empty_slot_width: f32,
}

impl DrawStyle {
    /// In the ink colour, with the empty-slot outline faintly in the same colour, the way
    /// palette previews draw it.
    fn from_ink(ink: Color32) -> Self {
        Self {
            ink,
            empty_slot: ink.gamma_multiply(0.35),
            empty_slot_width: 1.0,
        }
    }
}

/// Paint every leaf of a laid-out equation. Coordinates are absolute in points, `y` downwards
/// from the equation's baseline.
fn draw_boxes(
    painter: &egui::Painter,
    node: &LayoutBox,
    origin: Pos2,
    metrics: &FaceMetrics,
    style: DrawStyle,
    textures: &std::cell::RefCell<GlyphTextureRegistry>,
) {
    match node {
        LayoutBox::HBox { items, .. } | LayoutBox::VBox { items, .. } => {
            for item in items {
                draw_boxes(painter, item, origin, metrics, style, textures);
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
            // Every formula glyph goes through `mt-render` like the exports do, so the canvas
            // shows the same shapes from the same faces whatever face the layout picked.
            let leaf = LayoutBox::Glyph {
                ch: *ch,
                font: *font,
                x: 0.0,
                y: 0.0,
                size: *size,
                yscale: *yscale,
                xscale: *xscale,
                variant: *variant,
            };
            let scale = f64::from(painter.ctx().pixels_per_point());
            let key = egui::Id::new((
                "canvas-glyph",
                *ch,
                *font as u8,
                *variant,
                (*size * 100.0).round() as i64,
                (*yscale * 1000.0).round() as i64,
                (*xscale * 1000.0).round() as i64,
                style.ink.to_array(),
                (scale * 100.0).round() as i64,
            ));
            draw_rendered_box(
                painter,
                leaf,
                *size,
                format!("canvas-glyph-{ch:?}-{}", *variant),
                key,
                (*x, *y),
                metrics,
                style.ink,
                origin,
                textures,
            );
        }
        LayoutBox::FenceGlyph {
            face,
            ch,
            x,
            y,
            size,
        } => {
            let leaf = LayoutBox::FenceGlyph {
                face: *face,
                ch: *ch,
                x: 0.0,
                y: 0.0,
                size: *size,
            };
            let scale = f64::from(painter.ctx().pixels_per_point());
            let key = egui::Id::new((
                "canvas-fence",
                format!("{face:?}"),
                *ch,
                (*size * 100.0).round() as i64,
                style.ink.to_array(),
                (scale * 100.0).round() as i64,
            ));
            draw_rendered_box(
                painter,
                leaf,
                *size,
                format!("canvas-fence-{face:?}-{ch:?}"),
                key,
                (*x, *y),
                metrics,
                style.ink,
                origin,
                textures,
            );
        }
        LayoutBox::Stroke { points, thickness } => {
            draw_strokes(painter, points, *thickness, style.ink, origin);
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
                let stroke = Stroke::new(style.empty_slot_width, style.empty_slot);
                dashed_rect(painter, rect, stroke);
            } else {
                painter.rect_filled(rect, 0.0, style.ink);
            }
        }
        LayoutBox::Kern { .. } => {}
        // A box kind from a later layout version has no geometry this renderer knows. Skip it
        // rather than painting a guessed shape, and say so once so a preview that differs from
        // the exports can be traced to the version mismatch.
        _ => {
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| {
                eprintln!("mathtype-rs: skipping a layout box this version cannot draw");
            });
        }
    }
}

/// One canvas glyph texture: the uploaded image and the bounds it must be blitted at.
type GlyphTexture = (egui::TextureHandle, (f64, f64, f64, f64));

/// A per-glyph texture slot. The `Option` is what lets an evicted entry be taken out of the
/// egui data store and dropped, which schedules the GPU texture's release.
type GlyphSlot = Option<GlyphTexture>;

/// How many canvas glyph textures to keep around.
const GLYPH_TEXTURE_CACHE_CAP: usize = 256;

/// Where a canvas glyph's texture lives in the egui context data, keyed per glyph.
fn glyph_slot_id(key: egui::Id) -> egui::Id {
    key.with("canvas-glyph-texture")
}

/// Where the caret's blink origin lives in the egui context data: the cursor the clock is
/// anchored to and the frame time it restarted at.
type CaretBlinkOrigin = (Cursor, f64);

/// The egui data key for the caret's blink origin.
fn caret_blink_origin_id() -> egui::Id {
    egui::Id::new("caret-blink-origin")
}

/// The canvas glyph admission registry, bounded so stale zoom levels get freed instead of
/// piling up.
///
/// A texture's key carries the glyph's size and the pixels-per-point, both of which change
/// continuously while the zoom slider drags; egui's data store never evicts on its own, so
/// without a bound every level's uploads would stay on the GPU for the whole session.
///
/// The registry holds only the admission order, never the textures themselves, so a cache
/// hit costs one small value read. Admission is first-rendered-first-admitted: when the cap
/// is exceeded, entries painted in earlier frames are freed oldest first, and a frame that
/// paints more glyphs than the cap holds runs over it and is pruned by the frames after it.
#[derive(Default, Clone)]
struct GlyphTextureRegistry {
    order: std::collections::HashMap<egui::Id, (u64, u64)>,
    seq: u64,
}

impl GlyphTextureRegistry {
    /// Mark `key` freshly admitted in `frame`, so the textures still on screen survive a
    /// flood of new admissions in the same frame.
    fn refresh(&mut self, key: egui::Id, frame: u64) {
        if let Some(admission) = self.order.get_mut(&key) {
            self.seq += 1;
            *admission = (frame, self.seq);
        }
    }

    /// Admit the freshly rendered texture for `key`, naming every entry freed to get back
    /// under the cap. A single admission can prune many entries when a past frame left the
    /// registry over the cap, and each of them must be released, not just the last.
    fn register(&mut self, key: egui::Id, frame: u64) -> Vec<egui::Id> {
        self.seq += 1;
        self.order.insert(key, (frame, self.seq));
        let mut evicted = Vec::new();
        while self.order.len() > GLYPH_TEXTURE_CACHE_CAP {
            let candidate = self
                .order
                .iter()
                .filter(|&(_, (admitted_frame, _))| *admitted_frame < frame)
                .min_by_key(|&(_, (_, seq))| seq)
                .map(|(id, _)| *id);
            match candidate {
                Some(id) => {
                    self.order.remove(&id);
                    evicted.push(id);
                }
                None => break,
            }
        }
        evicted
    }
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
///
/// The cache key carries the glyph's size and the pixels-per-point, both of which change
/// continuously while the zoom slider drags, so the admission registry evicts the oldest
/// entries instead of keeping every level's upload alive for the whole session.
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
    textures: &std::cell::RefCell<GlyphTextureRegistry>,
) {
    let scale = f64::from(painter.ctx().pixels_per_point());
    // Lookup, rendering and admission are three separate data passes: `load_texture` wakes
    // the repaint clock, which takes the same data lock this lookup holds, so the render
    // must not run inside it.
    let cached = painter
        .ctx()
        .data_mut(|data| data.get_temp::<GlyphSlot>(glyph_slot_id(key)).flatten());
    let (texture, bounds) = match cached {
        Some(entry) => {
            // A hit proves the glyph is in use: refresh its admission so a flood in this
            // frame evicts stale zoom levels instead of it.
            let frame = painter.ctx().cumulative_frame_nr();
            textures.borrow_mut().refresh(key, frame);
            entry
        }
        None => {
            let style = LayoutStyle::display(size);
            let options = RenderOptions::default()
                .with_scale(scale)
                .with_padding_em(0.0)
                .with_foreground(color.to_srgba_unmultiplied());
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
            let frame = painter.ctx().cumulative_frame_nr();
            let evicted = textures.borrow_mut().register(key, frame);
            painter.ctx().data_mut(|data| {
                data.insert_temp(glyph_slot_id(key), Some((texture.clone(), bounds)));
                for stale in evicted {
                    // Dropping the stale handle schedules the GPU texture's release.
                    data.remove_temp::<GlyphSlot>(glyph_slot_id(stale));
                }
                (texture.clone(), bounds)
            })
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
    use super::test_support::key_event;

    /// One nudge at 100%: a point, which is 32 thirty-seconds of a point.
    const NUDGE_STEP: i32 = 32;

    /// Draw box trees through `draw_boxes` on a headless context and report the shapes painted.
    fn drawn_shapes(trees: &[super::LayoutBox], metrics: &FaceMetrics) -> Vec<egui::epaint::Shape> {
        let context = egui::Context::default();
        install_fonts(&context);
        let textures = std::cell::RefCell::new(super::GlyphTextureRegistry::default());
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let trees: Vec<super::LayoutBox> = trees.to_vec();
        let mut output = context.run_ui(input, |ui| {
            for tree in &trees {
                draw_boxes(
                    ui.painter(),
                    tree,
                    Pos2::ZERO,
                    metrics,
                    DrawStyle::from_ink(Color32::BLACK),
                    &textures,
                );
            }
        });
        let shapes: Vec<egui::epaint::Shape> = output
            .shapes
            .drain(..)
            .map(|clipped| clipped.shape)
            .collect();
        // The texture uploads of a headless frame have no backend to apply them.
        output.drop_without_applying_deltas();
        shapes
    }

    /// The image draws among the shapes, as `(texture id, drawn rect)` pairs.
    fn blitted_images(shapes: &[egui::epaint::Shape]) -> Vec<(egui::TextureId, egui::Rect)> {
        shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::epaint::Shape::Mesh(mesh) => {
                    let mut min = mesh.vertices[0].pos;
                    let mut max = mesh.vertices[0].pos;
                    for vertex in &mesh.vertices {
                        min = min.min(vertex.pos);
                        max = max.max(vertex.pos);
                    }
                    Some((mesh.texture_id, egui::Rect::from_min_max(min, max)))
                }
                _ => None,
            })
            .collect()
    }

    fn an_italic_letter_box() -> super::LayoutBox {
        super::LayoutBox::Glyph {
            ch: 'x',
            font: Font::Italic,
            x: 5.0,
            y: 20.0,
            size: 20.0,
            yscale: 1.0,
            xscale: 1.0,
            variant: 0,
        }
    }

    /// Draw the caret at `time` on the blink clock; report whether ink was painted and the
    /// context asked to wake up again.
    fn caret_frame(time: f64) -> (bool, std::time::Duration) {
        let context = egui::Context::default();
        let input = egui::RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let anchor = caret_anchor(vec![0.0, 10.0]);
        let output = context.run_ui(input, |ui| {
            paint_caret(
                ui.painter(),
                &mt_edit::Cursor::start(),
                Pos2::ZERO,
                std::slice::from_ref(&anchor),
                20.0,
                Color32::BLACK,
            );
        });
        let painted = output
            .shapes
            .iter()
            .any(|clipped| matches!(clipped.shape, egui::epaint::Shape::Rect(_)));
        let delay = output
            .viewport_output
            .values()
            .next()
            .map(|viewport| viewport.repaint_delay)
            .unwrap_or_default();
        output.drop_without_applying_deltas();
        (painted, delay)
    }

    #[test]
    fn admission_over_the_cap_names_every_old_frame_entry_it_prunes() {
        let mut registry = super::GlyphTextureRegistry::default();
        // An earlier frame left the registry over its cap.
        for step in 0..(super::GLYPH_TEXTURE_CACHE_CAP + 10) as u64 {
            registry.register(egui::Id::new(step), 0);
        }
        // One admission in a newer frame prunes back to the cap; every pruned entry is named
        // for release, not just the last.
        let before = registry.order.len();
        let evicted = registry.register(egui::Id::new(u64::MAX), 1);
        assert_eq!(
            evicted.len(),
            before + 1 - super::GLYPH_TEXTURE_CACHE_CAP,
            "each pruned entry is named for release"
        );
        assert_eq!(registry.order.len(), super::GLYPH_TEXTURE_CACHE_CAP);
    }

    #[test]
    fn a_hit_refreshes_admission_so_in_use_textures_survive_a_flood() {
        let context = egui::Context::default();
        install_fonts(&context);
        let metrics = FaceMetrics::load();
        let textures = std::cell::RefCell::new(super::GlyphTextureRegistry::default());
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let shapes_of = |mut output: egui::FullOutput| {
            let shapes: Vec<egui::epaint::Shape> = output
                .shapes
                .drain(..)
                .map(|clipped| clipped.shape)
                .collect();
            output.drop_without_applying_deltas();
            shapes
        };
        let glyph = |size: f64| super::LayoutBox::Glyph {
            ch: 'x',
            font: Font::Italic,
            x: 5.0,
            y: 20.0,
            size,
            yscale: 1.0,
            xscale: 1.0,
            variant: 0,
        };
        let draw = |ui: &mut egui::Ui, size: f64| {
            draw_boxes(
                ui.painter(),
                &glyph(size),
                Pos2::ZERO,
                &metrics,
                DrawStyle::from_ink(Color32::BLACK),
                &textures,
            );
        };
        // The glyph is admitted first, so without a refresh it is the oldest entry.
        let frame_one = shapes_of(context.run_ui(input(), |ui| {
            draw(ui, 20.0);
            for step in 0..(super::GLYPH_TEXTURE_CACHE_CAP - 1) as u64 {
                draw(ui, 30.0 + step as f64 * 0.01);
            }
        }));
        let id_first = blitted_images(&frame_one)[0].0;
        // A new frame hits it again, then floods the registry with fresh sizes.
        let frame_two = shapes_of(context.run_ui(input(), |ui| {
            draw(ui, 20.0);
            for step in 0..super::GLYPH_TEXTURE_CACHE_CAP as u64 {
                draw(ui, 40.0 + step as f64 * 0.01);
            }
        }));
        let id_hit = blitted_images(&frame_two)[0].0;
        assert_eq!(id_first, id_hit, "the hit reused the texture");
        // The flood must have evicted the stale fillers, not the glyph still in use.
        let frame_three = shapes_of(context.run_ui(input(), |ui| {
            draw(ui, 20.0);
        }));
        let id_again = blitted_images(&frame_three)[0].0;
        assert_eq!(id_hit, id_again, "the in-use texture survived the flood");
    }

    #[test]
    fn one_frame_never_evicts_the_textures_it_painted() {
        let context = egui::Context::default();
        install_fonts(&context);
        let metrics = FaceMetrics::load();
        let textures = std::cell::RefCell::new(super::GlyphTextureRegistry::default());
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let shapes_of = |mut output: egui::FullOutput| {
            let shapes: Vec<egui::epaint::Shape> = output
                .shapes
                .drain(..)
                .map(|clipped| clipped.shape)
                .collect();
            output.drop_without_applying_deltas();
            shapes
        };
        let glyph = |size: f64| super::LayoutBox::Glyph {
            ch: 'x',
            font: Font::Italic,
            x: 5.0,
            y: 20.0,
            size,
            yscale: 1.0,
            xscale: 1.0,
            variant: 0,
        };
        let first_id = |shapes: &[egui::epaint::Shape]| blitted_images(shapes)[0].0;
        // One frame drawing more distinct glyphs than the cache holds: nothing it painted
        // may be evicted under its feet.
        let mut flood = Vec::new();
        for step in 0..super::GLYPH_TEXTURE_CACHE_CAP + 1 {
            flood.push(glyph(20.0 + step as f64 * 0.01));
        }
        let id_before = first_id(&shapes_of(context.run_ui(input(), |ui| {
            for box_tree in &flood {
                draw_boxes(
                    ui.painter(),
                    box_tree,
                    Pos2::ZERO,
                    &metrics,
                    DrawStyle::from_ink(Color32::BLACK),
                    &textures,
                );
            }
        })));
        // The very next frame draws the first glyph again: its texture survived.
        let id_after = first_id(&shapes_of(context.run_ui(input(), |ui| {
            draw_boxes(
                ui.painter(),
                &glyph(20.0),
                Pos2::ZERO,
                &metrics,
                DrawStyle::from_ink(Color32::BLACK),
                &textures,
            );
        })));
        assert_eq!(
            id_before, id_after,
            "the texture painted in the last frame was not evicted mid-frame"
        );
    }

    #[test]
    fn stale_zoom_levels_do_not_keep_their_textures() {
        let context = egui::Context::default();
        install_fonts(&context);
        let metrics = FaceMetrics::load();
        let textures = std::cell::RefCell::new(super::GlyphTextureRegistry::default());
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let glyph = |size: f64| super::LayoutBox::Glyph {
            ch: 'x',
            font: Font::Italic,
            x: 5.0,
            y: 20.0,
            size,
            yscale: 1.0,
            xscale: 1.0,
            variant: 0,
        };
        let shapes_of = |mut output: egui::FullOutput| {
            let shapes: Vec<egui::epaint::Shape> = output
                .shapes
                .drain(..)
                .map(|clipped| clipped.shape)
                .collect();
            output.drop_without_applying_deltas();
            shapes
        };
        let first_id = |shapes: &[egui::epaint::Shape]| blitted_images(shapes)[0].0;
        // The glyph at its first zoom level gets a texture.
        let id_before = first_id(&shapes_of(context.run_ui(input(), |ui| {
            draw_boxes(
                ui.painter(),
                &glyph(20.0),
                Pos2::ZERO,
                &metrics,
                DrawStyle::from_ink(Color32::BLACK),
                &textures,
            );
        })));
        // Dragging the zoom slider floods the cache with distinct sizes.
        let mut flood = Vec::new();
        for step in 0..super::GLYPH_TEXTURE_CACHE_CAP + 10 {
            flood.push(glyph(21.0 + step as f64 * 0.01));
        }
        let flooded = shapes_of(context.run_ui(input(), |ui| {
            for box_tree in &flood {
                draw_boxes(
                    ui.painter(),
                    box_tree,
                    Pos2::ZERO,
                    &metrics,
                    DrawStyle::from_ink(Color32::BLACK),
                    &textures,
                );
            }
        }));
        assert!(
            blitted_images(&flooded).len() >= super::GLYPH_TEXTURE_CACHE_CAP,
            "the flood drew its own textures"
        );
        // Back at the first zoom level: the old texture was evicted, so this is a new one.
        let id_after = first_id(&shapes_of(context.run_ui(input(), |ui| {
            draw_boxes(
                ui.painter(),
                &glyph(20.0),
                Pos2::ZERO,
                &metrics,
                DrawStyle::from_ink(Color32::BLACK),
                &textures,
            );
        })));
        assert_ne!(
            id_before, id_after,
            "the stale zoom level's texture was evicted, not kept"
        );
    }

    #[test]
    fn the_caret_blinks_on_the_frame_clock() {
        let (lit, delay_while_lit) = caret_frame(0.0);
        assert!(lit, "the caret starts the cycle lit");
        assert!(
            delay_while_lit < std::time::Duration::from_secs(1),
            "the frame clock keeps running while lit: {delay_while_lit:?}"
        );
        let (dark, delay_while_dark) = caret_frame(0.6);
        assert!(!dark, "the caret dims for the rest of the cycle");
        assert!(
            delay_while_dark < std::time::Duration::from_secs(1),
            "the frame clock keeps running while dark: {delay_while_dark:?}"
        );
    }

    #[test]
    fn moving_the_caret_restarts_its_blink_lit_phase() {
        let context = egui::Context::default();
        let input = |time: f64| egui::RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let anchor = caret_anchor(vec![0.0, 10.0]);
        let paint = |context: &egui::Context, time: f64, index: usize| {
            let painted = context.run_ui(input(time), |ui| {
                paint_caret(
                    ui.painter(),
                    &mt_edit::Cursor {
                        path: mt_core::Path::root(),
                        index,
                    },
                    Pos2::ZERO,
                    std::slice::from_ref(&anchor),
                    20.0,
                    Color32::BLACK,
                );
            });
            let lit = painted
                .shapes
                .iter()
                .any(|clipped| matches!(clipped.shape, egui::epaint::Shape::Rect(_)));
            painted.drop_without_applying_deltas();
            lit
        };
        // The caret starts lit, dims as the cycle moves on ...
        assert!(paint(&context, 0.0, 0));
        assert!(!paint(&context, 0.6, 0));
        // ... and a cursor move brings it back, however far into the dark phase we are.
        assert!(paint(&context, 0.65, 1));
    }

    #[test]
    fn the_caret_is_lit_for_the_first_part_of_each_blink() {
        // One second cycle, lit a bit over half of it, like a typical editor caret.
        assert!(super::caret_blink_on(0.0));
        assert!(super::caret_blink_on(0.5));
        assert!(!super::caret_blink_on(0.54));
        assert!(!super::caret_blink_on(0.99));
        // The cycle wraps instead of dimming forever.
        assert!(super::caret_blink_on(
            1.1_f64.rem_euclid(super::CARET_BLINK_PERIOD_SECS)
        ));
    }

    #[test]
    fn a_canvas_glyph_is_blitted_not_set_as_text() {
        let metrics = FaceMetrics::load();
        let shapes = drawn_shapes(std::slice::from_ref(&an_italic_letter_box()), &metrics);
        let text = shapes
            .iter()
            .filter(|shape| matches!(shape, egui::epaint::Shape::Text(_)))
            .count();
        assert_eq!(text, 0, "canvas glyphs must not go through the text layer");
        let images = blitted_images(&shapes);
        assert_eq!(images.len(), 1, "one glyph blits one image: {shapes:?}");
        let (_, rect) = images[0];
        assert!(
            rect.left() > 0.0 && rect.width() > 1.0,
            "the glyph's ink is drawn inside the box, not a blank placeholder: {rect:?}"
        );
    }

    #[test]
    fn the_same_canvas_glyph_uploads_one_texture() {
        let metrics = FaceMetrics::load();
        let mut second = an_italic_letter_box();
        if let super::LayoutBox::Glyph { x, .. } = &mut second {
            *x = 40.0;
        }
        let shapes = drawn_shapes(&[an_italic_letter_box(), second], &metrics);
        let images = blitted_images(&shapes);
        assert_eq!(images.len(), 2, "two glyphs blit two images: {shapes:?}");
        assert_eq!(
            images[0].0, images[1].0,
            "the same glyph at two positions shares one texture"
        );
    }

    #[test]
    fn an_assembled_delimiter_piece_is_blitted() {
        let metrics = FaceMetrics::load();
        if metrics
            .faces()
            .piece_glyph(mt_layout::PieceFace::Symbol, '\u{F0E6}')
            .is_none()
        {
            eprintln!("skipping: no Symbol face on this machine");
            return;
        }
        let piece = super::LayoutBox::FenceGlyph {
            face: mt_layout::PieceFace::Symbol,
            ch: '\u{F0E6}',
            x: 2.0,
            y: 24.0,
            size: 20.0,
        };
        let shapes = drawn_shapes(std::slice::from_ref(&piece), &metrics);
        let images = blitted_images(&shapes);
        assert_eq!(
            images.len(),
            1,
            "a delimiter piece blits one image: {shapes:?}"
        );
        let (_, rect) = images[0];
        assert!(
            rect.width() > 2.0 && rect.height() > 2.0,
            "the piece's ink is drawn, not a blank placeholder: {rect:?}"
        );
    }

    #[test]
    fn the_equation_starts_at_the_top_left_of_the_plot() {
        let plot = egui::Rect::from_min_max(egui::pos2(100.0, 50.0), egui::pos2(900.0, 650.0));
        // A 20 pt ascent puts the baseline 20 pt below the top margin; the left edge is the
        // margin, whatever the plot's width.
        let origin = super::canvas_origin(plot, 20.0);
        assert_eq!(origin.x, 100.0 + super::CANVAS_MARGIN);
        assert_eq!(origin.y, 50.0 + super::CANVAS_MARGIN + 20.0);
    }

    #[test]
    fn the_origin_does_not_move_when_the_plot_grows() {
        let small = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(400.0, 300.0));
        let large = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1400.0, 900.0));
        assert_eq!(
            super::canvas_origin(small, 12.0),
            super::canvas_origin(large, 12.0)
        );
    }

    #[test]
    fn a_taller_formula_keeps_its_top_edge_and_lowers_its_baseline() {
        let plot = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(800.0, 600.0));
        let short = super::canvas_origin(plot, 10.0);
        let tall = super::canvas_origin(plot, 40.0);
        assert_eq!(short.x, tall.x);
        assert_eq!(
            tall.y - short.y,
            30.0,
            "the baseline moves down by the extra ascent"
        );
        assert_eq!(
            tall.y - super::CANVAS_MARGIN - 40.0,
            0.0,
            "top edge stays at the margin"
        );
    }

    use super::test_support::{headless_app, headless_context};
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
    fn edit_request_reads_the_path_and_the_handed_over_size() {
        let (path, size) = edit_request(&args(&["--edit", "equation.tex"])).expect("parses");
        assert_eq!(path, std::path::PathBuf::from("equation.tex"));
        assert_eq!(size, None);

        let (path, size) =
            edit_request(&args(&["--edit", "equation.tex", "--size", "10.5"])).expect("parses");
        assert_eq!(path, std::path::PathBuf::from("equation.tex"));
        assert_eq!(size, Some(10.5));
    }

    #[test]
    fn edit_request_refuses_a_missing_or_nonsensical_size() {
        assert!(edit_request(&args(&["--edit", "equation.tex", "--size"])).is_err());
        assert!(edit_request(&args(&["--edit", "equation.tex", "--size", "big"])).is_err());
        assert!(edit_request(&args(&["--edit", "equation.tex", "--size", "0"])).is_err());
        assert!(edit_request(&args(&["--edit", "equation.tex", "--other"])).is_err());
    }

    #[test]
    fn a_handoff_preset_keeps_math_types_ratios_at_the_objects_size() {
        let preset = handoff_preset(10.5).expect("a usable size has a preset");
        assert_eq!(preset.sizes.full, 10.5);
        assert_eq!(preset.sizes.script, 6.125);
        assert_eq!(preset.sizes.script_script, 4.375);
        assert_eq!(preset.sizes.symbol, 15.75);
        assert_eq!(preset.sizes.sub_symbol, 10.5);
        assert_eq!(handoff_preset(0.0), None);
        assert_eq!(handoff_preset(f64::NAN), None);
    }

    #[test]
    fn emf_is_an_output_format_only() {
        let job = parse_job(&args(&["--to", "emf", "x"]))
            .expect("parses")
            .expect("is a job");
        assert_eq!(job.to, Format::Emf);
        assert_eq!(Format::parse("EMF"), Some(Format::Emf));
        assert_eq!(job.to.name(), "emf");
        assert!(job.to.is_binary(), "a text clipboard cannot carry it");
        assert!(read_math(b"\x01\x00\x00\x00", Format::Emf).is_err());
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

    #[test]
    fn an_equation_exports_as_emf() {
        let math = Math::new(Node::variable('x'));
        let bytes = write_math(&math, Format::Emf, 18.0, 3.0).expect("renders");
        assert!(bytes.len() > 100, "the metafile carries the picture");
        assert_eq!(
            &bytes[..4],
            &1u32.to_le_bytes(),
            "the file opens with an EMR_HEADER record"
        );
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
    fn a_press_inside_the_selection_offers_it_for_the_small_bar() {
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
            point(2),
            PointerPhase::Drag,
        );
        let (start, end) = editor.selection().expect("the drag selects");
        let size = 18.0;
        let span =
            selection_span(&editor, &anchors, Pos2::ZERO, size).expect("a selection has a span");
        assert!(
            span.contains(point(start)),
            "the span covers the first item"
        );
        assert!(
            !span.contains(point(end)),
            "the span ends where the selection ends"
        );
        let carried = selection_at_press(&editor, &anchors, Pos2::ZERO, size, point(start))
            .expect("a press on the selection carries it");
        assert_eq!(
            carried.body.slot_count(),
            end - start,
            "the carried formula holds the selected items"
        );
        assert!(
            selection_at_press(
                &editor,
                &anchors,
                Pos2::ZERO,
                size,
                Pos2::new(9000.0, 9000.0)
            )
            .is_none(),
            "a press off the selection carries nothing"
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
        let latex = mt_tex::to_latex(editor.math()).value;
        assert!(latex.contains("\\mathbf"), "{latex}");
        // With no selection the same command only arms the typing font.
        editor.set_cursor(Cursor::start());
        assert!(!apply_font_choice(&mut editor, Font::Script));
        assert_eq!(editor.typing_font(), Font::Script);
        assert!(!mt_tex::to_latex(editor.math()).value.contains("mathcal"));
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
        let latex = mt_tex::to_latex(editor.math()).value;
        assert!(latex.contains("scriptstyle"), "{latex}");
    }

    /// A row anchor of the equation's own row, for the caret and marker tests.
    fn caret_anchor(offsets: Vec<f64>) -> mt_layout::RowAnchor {
        let width = offsets.last().copied().unwrap_or(0.0);
        mt_layout::RowAnchor::new(mt_core::Path::root(), (0.0, 20.0), offsets)
            .with_extent(width, 14.0, 4.0)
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
            route = Some(route_keyboard(ui.ctx(), &shortcuts::Keymap::factory()));
        });
        output.drop_without_applying_deltas();
        assert_eq!(
            route,
            Some(KeyboardRoute {
                save: false,
                file: true,
                equation: true
            })
        );
    }

    #[test]
    fn a_click_inside_an_imported_table_puts_the_caret_in_it() {
        let mut editor = Editor::from_math(
            mt_tex::parse("\\begin{pmatrix}1&2\\\\3&4\\end{pmatrix}").expect("parses"),
        );
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let style = LayoutStyle::display(18.0);
        let (_, anchors) = layout_with_anchors(editor.math(), &metrics, &style);
        let cell = anchors
            .iter()
            .find(|anchor| anchor.path.to_string() == "0.2")
            .expect("the lower left cell is anchored")
            .clone();
        let point = Pos2::new(cell.origin.0 as f32 + 1.0, cell.origin.1 as f32);
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            point,
            PointerPhase::Press,
        );
        assert_eq!(editor.cursor().path.to_string(), "0.2");
        assert!(
            editor.set_stack_align(VerticalAlign::Bottom),
            "the caret is in the table"
        );
    }

    #[test]
    fn the_alignment_shortcuts_reach_the_table_around_the_caret() {
        let mut editor = Editor::new();
        editor.insert_template(mt_edit::Template::Matrix {
            rows: 2,
            cols: 1,
            kind: mt_core::MatrixKind::Pile,
            delims: None,
        });
        let control_shift = egui::Modifiers {
            command: true,
            shift: true,
            ..Default::default()
        };
        assert!(apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::L, control_shift)],
            NUDGE_STEP
        ));
        assert_eq!(matrix_of(&editor).align, Side::Left);
        apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::J, control_shift)],
            NUDGE_STEP,
        );
        assert_eq!(matrix_of(&editor).align, Side::Center);
        apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::R, control_shift)],
            NUDGE_STEP,
        );
        assert_eq!(matrix_of(&editor).align, Side::Right);
    }

    #[test]
    fn an_alignment_shortcut_outside_a_table_changes_nothing() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        let control_shift = egui::Modifiers {
            command: true,
            shift: true,
            ..Default::default()
        };
        assert!(!apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::L, control_shift)],
            NUDGE_STEP
        ));
        assert_eq!(mt_tex::to_latex(editor.math()).value, "a");
    }

    #[test]
    fn the_matrix_commands_reach_the_table_around_the_caret() {
        let mut app = headless_app();
        app.insert_matrix_row(true);
        assert!(
            !app.matrix_dialog && !app.dirty,
            "no table means the commands do nothing"
        );
        assert!(
            app.message
                .as_ref()
                .is_some_and(|message| message.text.contains("光标不在矩阵里"))
        );

        app.editor.insert_template(mt_edit::Template::Matrix {
            rows: 2,
            cols: 2,
            kind: mt_core::MatrixKind::Matrix,
            delims: None,
        });
        app.insert_matrix_row(true);
        assert_eq!(app.editor.table().unwrap().row_count(), 3);
        assert!(app.dirty);
        app.insert_matrix_column(false);
        assert_eq!(app.editor.table().unwrap().col_count(), 3);
        app.delete_matrix_row();
        assert_eq!(app.editor.table().unwrap().row_count(), 2);
        app.delete_matrix_column();
        assert_eq!(app.editor.table().unwrap().col_count(), 2);
        app.resize_matrix(1, 1);
        assert_eq!(app.editor.table().unwrap().row_count(), 1);
        assert_eq!(app.editor.table().unwrap().col_count(), 1);
    }

    #[test]
    fn the_change_matrix_dialog_opens_only_inside_a_table() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.open_matrix_dialog();
        assert!(!app.matrix_dialog, "no table around the caret");

        app.editor.insert_template(mt_edit::Template::Matrix {
            rows: 2,
            cols: 2,
            kind: mt_core::MatrixKind::Matrix,
            delims: None,
        });
        app.open_matrix_dialog();
        assert!(app.matrix_dialog);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| app.show_matrix_dialog(ui.ctx()));
        output.drop_without_applying_deltas();
        assert!(app.matrix_dialog, "the dialog stays up until it is closed");
        assert!(app.editor.table().is_some(), "the equation is untouched");
    }

    /// The table around the caret, which the shortcut tests put at the start of the equation.
    fn matrix_of(editor: &Editor) -> &mt_core::Matrix {
        let Node::Matrix(matrix) = &editor.math().body.slot(0).unwrap() else {
            panic!("the equation starts with a table")
        };
        matrix
    }

    #[test]
    fn canvas_events_type_backspace_and_undo_the_equation() {
        let mut editor = Editor::new();
        assert!(apply_editor_keys(
            &mut editor,
            &[egui::Event::Text("ab".to_owned())],
            NUDGE_STEP
        ));
        assert_eq!(mt_tex::to_latex(editor.math()).value, "ab");
        assert!(apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::Backspace, egui::Modifiers::NONE)],
            NUDGE_STEP
        ));
        assert_eq!(mt_tex::to_latex(editor.math()).value, "a");
        assert!(apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
            NUDGE_STEP
        ));
        assert_eq!(mt_tex::to_latex(editor.math()).value, "ab");
        apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::ArrowLeft, egui::Modifiers::NONE)],
            NUDGE_STEP,
        );
        apply_editor_keys(
            &mut editor,
            &[egui::Event::Text("c".to_owned())],
            NUDGE_STEP,
        );
        assert_eq!(
            mt_tex::to_latex(editor.math()).value,
            "acb",
            "the arrow moved the caret before the last character"
        );
    }

    #[test]
    fn the_keyboard_extends_selections_skips_words_and_selects_the_slot() {
        let mut editor = Editor::new();
        for ch in "sin+1".chars() {
            editor.insert_char(ch);
        }
        let shift = egui::Modifiers {
            shift: true,
            ..Default::default()
        };
        editor.set_cursor(Cursor {
            path: mt_core::Path::root(),
            index: 0,
        });
        apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::ArrowRight, shift)],
            NUDGE_STEP,
        );
        assert_eq!(editor.selection(), Some((0, 1)));

        let control_shift = egui::Modifiers {
            command: true,
            shift: true,
            ..Default::default()
        };
        editor.set_cursor(Cursor {
            path: mt_core::Path::root(),
            index: 0,
        });
        apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::ArrowRight, control_shift)],
            NUDGE_STEP,
        );
        assert_eq!(editor.selection(), Some((0, 3)), "the word is selected");
        apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::S, control_shift)],
            NUDGE_STEP,
        );
        assert_eq!(editor.selection(), Some((0, 5)), "Select Slot takes all");
    }

    #[test]
    fn the_nudge_shortcut_moves_the_selection_by_the_given_step() {
        let mut editor = Editor::new();
        editor.insert_char('a');
        editor.select_slot();
        let control = egui::Modifiers {
            command: true,
            ..Default::default()
        };
        assert!(apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::ArrowRight, control)],
            NUDGE_STEP
        ));
        assert_eq!(nudge_of(&editor), Some((NUDGE_STEP, 0)));
        apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::ArrowUp, control)],
            NUDGE_STEP,
        );
        assert_eq!(nudge_of(&editor), Some((NUDGE_STEP, NUDGE_STEP)));
        apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::ArrowDown, control)],
            NUDGE_STEP,
        );
        assert_eq!(nudge_of(&editor), Some((NUDGE_STEP, 0)));
    }

    #[test]
    fn the_nudge_step_is_one_screen_pixel_at_the_zoom() {
        let mut app = headless_app();
        app.set_zoom(1.0);
        assert_eq!(app.nudge_step(), 32, "a point at 100%");
        app.set_zoom(8.0);
        assert_eq!(app.nudge_step(), 4, "an eighth of a point at 800%");
    }

    /// The position offset of the root row's first item.
    fn nudge_of(editor: &Editor) -> Option<(i32, i32)> {
        let Node::Row(row) = &editor.math().body else {
            panic!("expected a row");
        };
        match &row[0] {
            Node::Styled(styled) => styled.nudge.map(|nudge| (nudge.dx, nudge.dy)),
            _ => None,
        }
    }

    #[test]
    fn the_fence_rotation_shortcut_cycles_the_alignment() {
        let mut editor = Editor::from_math(Math::new(Node::Fence(Box::new(mt_core::Fence {
            open: mt_core::Delim::Paren,
            close: mt_core::Delim::Paren,
            body: Node::row([Node::variable('x')]),
            align: mt_core::FenceAlign::Axis,
        }))));
        editor.set_cursor(Cursor {
            path: mt_core::Path::root().child(0).child(0),
            index: 0,
        });
        let control_shift = egui::Modifiers {
            command: true,
            shift: true,
            ..Default::default()
        };
        assert!(apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::A, control_shift)],
            NUDGE_STEP
        ));
        assert_eq!(editor.fence_align(), Some(mt_core::FenceAlign::Contents));
    }

    #[test]
    fn the_one_shot_shortcuts_style_the_next_character_only() {
        let control = egui::Modifiers {
            command: true,
            ..Default::default()
        };
        let control_alt = egui::Modifiers {
            command: true,
            alt: true,
            ..Default::default()
        };

        let mut editor = Editor::new();
        apply_editor_keys(&mut editor, &[key_event(egui::Key::G, control)], NUDGE_STEP);
        apply_editor_keys(
            &mut editor,
            &[egui::Event::Text("ab".to_owned())],
            NUDGE_STEP,
        );
        assert_eq!(
            mt_tex::to_latex(editor.math()).value,
            "\\alpha b",
            "the Greek one-shot maps the next letter only"
        );

        let mut editor = Editor::new();
        apply_editor_keys(&mut editor, &[key_event(egui::Key::B, control)], NUDGE_STEP);
        apply_editor_keys(
            &mut editor,
            &[egui::Event::Text("xy".to_owned())],
            NUDGE_STEP,
        );
        let Node::Row(row) = &editor.math().body else {
            panic!("expected a row");
        };
        assert_eq!(row[0], Node::char_with('x', Class::Ord, Font::Bold));
        assert_eq!(row[1], Node::variable('y'));

        let mut editor = Editor::new();
        apply_editor_keys(&mut editor, &[key_event(egui::Key::U, control)], NUDGE_STEP);
        apply_editor_keys(
            &mut editor,
            &[egui::Event::Text("u".to_owned())],
            NUDGE_STEP,
        );
        apply_editor_keys(
            &mut editor,
            &[key_event(egui::Key::U, control_alt)],
            NUDGE_STEP,
        );
        apply_editor_keys(
            &mut editor,
            &[egui::Event::Text("v".to_owned())],
            NUDGE_STEP,
        );
        assert!(matches!(
            &editor.math().body,
            Node::Row(row)
                if matches!(&row[0], Node::Char(character) if character.style_ref == Some(StyleRef::User1))
                    && matches!(&row[1], Node::Char(character) if character.style_ref == Some(StyleRef::User2))
        ));
    }

    #[test]
    fn the_save_shortcut_ignores_the_extra_shift_of_select_slot() {
        let ctx = egui::Context::default();
        let control = egui::Modifiers {
            command: true,
            ..Default::default()
        };
        let control_shift = egui::Modifiers {
            command: true,
            shift: true,
            ..Default::default()
        };
        let saved = |modifiers| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
                events: vec![key_event(egui::Key::S, modifiers)],
                ..Default::default()
            };
            let mut answered = false;
            let output = ctx.run_ui(input, |ui| {
                answered = shortcuts::take_command(
                    ui.ctx(),
                    &shortcuts::Keymap::factory(),
                    shortcuts::Command::Save,
                );
            });
            output.drop_without_applying_deltas();
            answered
        };
        assert!(!saved(control_shift), "Ctrl+Shift+S is Select Slot");
        assert!(saved(control), "Ctrl+S still saves");
    }

    #[test]
    fn select_all_ignores_the_extra_shift_of_rotate_fence_alignment() {
        let ctx = egui::Context::default();
        let control = egui::Modifiers {
            command: true,
            ..Default::default()
        };
        let control_shift = egui::Modifiers {
            command: true,
            shift: true,
            ..Default::default()
        };
        let selected = |modifiers| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
                events: vec![key_event(egui::Key::A, modifiers)],
                ..Default::default()
            };
            let mut answered = false;
            let output = ctx.run_ui(input, |ui| {
                answered = shortcuts::take_command(
                    ui.ctx(),
                    &shortcuts::Keymap::factory(),
                    shortcuts::Command::SelectAll,
                );
            });
            output.drop_without_applying_deltas();
            answered
        };
        assert!(
            !selected(control_shift),
            "Ctrl+Shift+A is Rotate Fence Alignment"
        );
        assert!(selected(control), "Ctrl+A still selects all");
    }

    #[test]
    fn a_palette_template_replaces_the_selected_template() {
        let mut editor = Editor::new();
        editor.insert_template(mt_edit::Template::Fraction);
        editor.insert_char('x');
        editor.move_vertical(false);
        editor.insert_char('y');
        editor.set_cursor(Cursor {
            path: mt_core::Path::root(),
            index: 0,
        });
        editor.select_to(Cursor {
            path: mt_core::Path::root(),
            index: 1,
        });
        assert_eq!(editor.selection(), Some((0, 1)));
        apply_palette_template(&mut editor, mt_edit::Template::SlashFraction);
        let Node::Row(row) = editor.math().node_at(&mt_core::Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row.len(), 1, "the template is replaced, not wrapped");
        let Node::Frac(frac) = &row[0] else {
            panic!("expected a fraction, got {:?}", row[0])
        };
        assert_eq!(frac.kind, mt_core::FracKind::Linear);
        assert_eq!(frac.num, Node::row([Node::variable('x')]));
        assert_eq!(frac.den, Node::row([Node::variable('y')]));
    }

    #[test]
    fn a_palette_template_inside_a_slot_still_nests() {
        let mut editor = Editor::new();
        editor.insert_template(mt_edit::Template::Fraction);
        editor.insert_char('x');
        apply_palette_template(&mut editor, mt_edit::Template::SquareRoot);
        let Node::Row(row) = editor.math().node_at(&mt_core::Path::root()).unwrap() else {
            unreachable!()
        };
        let Node::Frac(frac) = &row[0] else {
            panic!("expected a fraction, got {:?}", row[0])
        };
        let Node::Row(numerator) = &frac.num else {
            panic!("expected a numerator row, got {:?}", frac.num)
        };
        assert_eq!(numerator.len(), 2);
        assert!(
            matches!(numerator[1], Node::Sqrt(_)),
            "the new template nests after the typed character"
        );
    }

    #[test]
    fn a_palette_template_wraps_a_text_selection() {
        let mut editor = Editor::new();
        for ch in "ab".chars() {
            editor.insert_char(ch);
        }
        editor.set_cursor(Cursor {
            path: mt_core::Path::root(),
            index: 0,
        });
        editor.select_to(Cursor {
            path: mt_core::Path::root(),
            index: 2,
        });
        apply_palette_template(&mut editor, mt_edit::Template::SquareRoot);
        let Node::Row(row) = editor.math().node_at(&mt_core::Path::root()).unwrap() else {
            unreachable!()
        };
        assert_eq!(row.len(), 1);
        let Node::Sqrt(sqrt) = &row[0] else {
            panic!("expected a radical, got {:?}", row[0])
        };
        assert_eq!(
            sqrt.radicand,
            Node::row([Node::variable('a'), Node::variable('b')])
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
        let bolded = mt_tex::to_latex(editor.math()).value;
        assert!(bolded.contains("\\mathbf"), "{bolded}");
        // 3. insert a template at the caret.
        editor.insert_template(mt_edit::Template::Fraction);
        let with_template = mt_tex::to_latex(editor.math()).value;
        assert!(with_template.contains("\\frac"), "{with_template}");
        // 4. undo returns to the bolded text; redo restores the template.
        assert!(editor.undo());
        assert_eq!(mt_tex::to_latex(editor.math()).value, bolded);
        assert!(editor.redo());
        assert_eq!(mt_tex::to_latex(editor.math()).value, with_template);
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
        assert!(status.contains("全号 12pt"), "{status}");
        assert!(status.contains("脚本 8.4pt / 6pt"), "{status}");
        assert!(status.contains("符号 18pt"), "{status}");
        assert!(status.contains("User 75% / 150%"), "{status}");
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
            mt_mtef::write_with_preferences(&math, &mt_style_preset::to_preferences(preset)).value;
        let read = mt_mtef::read(&stream).expect("the stream reads back");
        assert_eq!(
            read.header.preferences.sizes[0].value, "12",
            "compact preset full size"
        );
    }

    #[test]
    fn clipboard_payload_carries_all_four_formats() {
        let math = mt_tex::parse("a+\\frac{b}{c}").unwrap();
        let preferences = mt_mtef::default_preferences();
        let payload = clipboard::payload(&math, &preferences, settings::ClipboardTargets::all())
            .expect("payload builds");
        assert_eq!(payload.latex.as_deref(), Some("a+\\frac{b}{c}"));
        let html = payload
            .html
            .as_deref()
            .expect("the HTML format is selected");
        assert!(html.contains("<math"), "MathML is in the HTML: {html}");
        assert!(html.contains("oMath"), "OMML is in the HTML: {html}");
        assert!(
            html.contains("StartFragment"),
            "Word fragment markers are in"
        );
        let png = payload.png.as_deref().expect("the PNG format is selected");
        assert_eq!(&png[..4], b"\x89PNG", "the bitmap fallback is a PNG");
        let mtef = payload
            .mtef
            .as_deref()
            .expect("the MTEF format is selected");
        let parsed = mt_mtef::read(mtef).expect("the own format re-parses");
        assert_eq!(mt_tex::to_latex(&parsed.math).value, "a+\\frac{b}{c}");

        // The bitmap fallback is laid out at the same 12 point typesize table the stream
        // declares, so pasting it lands the equation at the size the other formats carry.
        assert_eq!(
            parsed.header.preferences.sizes[0].value, "12",
            "the clipboard stream's full size"
        );
        let twelve = mt_style_preset::layout_style_from_sizes(&preferences);
        let expected =
            write_math_with_style(&math, Format::Png, &twelve, 3.0, BLACK_INK).expect("renders");
        assert_eq!(
            &png[16..24],
            &expected[16..24],
            "the bitmap fallback is laid out at 12 points"
        );
    }

    #[test]
    fn clipboard_payload_carries_only_the_selected_formats() {
        let math = mt_tex::parse("a+b").unwrap();
        let formats = settings::ClipboardTargets {
            mtef: true,
            html: false,
            latex: false,
            png: false,
        };
        let payload =
            clipboard::payload(&math, &mt_mtef::default_preferences(), formats).expect("builds");
        assert!(payload.mtef.is_some(), "the selected format is built");
        assert!(payload.html.is_none(), "an unselected format is skipped");
        assert!(payload.latex.is_none(), "an unselected format is skipped");
        assert!(payload.png.is_none(), "an unselected format is skipped");
    }

    #[test]
    fn a_new_equation_saves_as_a_mathtype_object() {
        let math = mt_tex::parse("a+b").unwrap();
        let (bytes, _) = equation_save_bytes(
            &math,
            &SaveShape::New,
            None,
            &mt_mtef::default_preferences(),
        );
        let stream = mt_mtef::ole::read_from_ole(&bytes)
            .ok()
            .flatten()
            .expect("a compound file");
        assert_eq!(
            mt_tex::to_latex(&mt_mtef::read(&stream).unwrap().math).value,
            "a+b"
        );
    }

    #[test]
    fn a_loaded_object_round_trips_its_compound() {
        let math = mt_tex::parse("c^2").unwrap();
        let ole = mt_mtef::ole::create_ole(&mt_mtef::write(&math).value).unwrap();
        let shape = save_shape_of(&ole, Format::Mtef);
        assert!(matches!(shape, SaveShape::File { compound: true, .. }));
        let edited = mt_tex::parse("d^3").unwrap();
        let (bytes, _) =
            equation_save_bytes(&edited, &shape, Some(&ole), &mt_mtef::default_preferences());
        let stream = mt_mtef::ole::read_from_ole(&bytes)
            .ok()
            .flatten()
            .expect("still a compound file");
        assert_eq!(
            mt_tex::to_latex(&mt_mtef::read(&stream).unwrap().math).value,
            "d^3"
        );
    }

    #[test]
    fn a_latex_handoff_file_stays_latex() {
        let shape = save_shape_of(b"x", Format::Latex);
        let math = mt_tex::parse("y").unwrap();
        let (bytes, _) = equation_save_bytes(&math, &shape, None, &mt_mtef::default_preferences());
        assert_eq!(bytes, b"y");
    }

    /// Draw a palette block for a few frames and click at `at`, which is relative to the block's
    /// top left corner, then report the entry the rows handed back.
    fn click_palette_block(rows: &[PaletteRow], at: Pos2) -> Option<PaletteItem> {
        let context = egui::Context::default();
        install_fonts(&context);
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let textures = std::cell::RefCell::new(super::GlyphTextureRegistry::default());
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
                chosen = chosen.or(draw_palette_rows(
                    ui,
                    rows,
                    &metrics,
                    &textures,
                    DisplaySize::Medium,
                )
                .chosen);
            });
            output.drop_without_applying_deltas();
        }
        chosen
    }

    #[test]
    fn clicking_a_palette_cell_reports_its_entry() {
        let rows = palette_rows(
            palettes(),
            Pos2::ZERO,
            900.0,
            DisplaySize::Medium,
            &test_metrics(),
            PaletteGrid::Category,
        );
        let (wanted, cell) = rows[0].cells[0];
        assert_eq!(click_palette_block(&rows, cell.center()), Some(wanted));
    }

    #[test]
    fn category_rows_lay_out_like_the_constant_ones() {
        let rows = palette_rows(
            category_palettes(),
            Pos2::ZERO,
            900.0,
            DisplaySize::Medium,
            &test_metrics(),
            PaletteGrid::Category,
        );
        assert_eq!(rows.len(), category_palettes().len());
        for (row, palette) in rows.iter().zip(category_palettes()) {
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
            DisplaySize::Medium,
            &metrics,
            PaletteGrid::Category,
        );
        let (wanted, cell) = rows[0].cells[0];
        let area = palette_rows_height(&rows);
        let textures = std::cell::RefCell::new(super::GlyphTextureRegistry::default());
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
                        chosen = chosen.or(draw_palette_rows(
                            ui,
                            &rows,
                            &metrics,
                            &textures,
                            DisplaySize::Medium,
                        )
                        .chosen);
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
        let ticks = ruler_ticks(RulerUnit::Point, 1.0, 0.0, 100.0);
        assert_eq!(ticks.len(), 11);
        assert_eq!(
            ticks[0],
            RulerTick {
                x: 0.0,
                label: Some("0".to_owned())
            }
        );
        assert_eq!(
            ticks[1],
            RulerTick {
                x: 10.0,
                label: None
            }
        );
        assert_eq!(
            ticks[5],
            RulerTick {
                x: 50.0,
                label: Some("50".to_owned())
            }
        );
        assert_eq!(
            ticks[10],
            RulerTick {
                x: 100.0,
                label: Some("100".to_owned())
            }
        );
        assert_eq!(ruler_ticks(RulerUnit::Point, 1.0, 0.0, 0.0).len(), 1);
        assert_eq!(ruler_ticks(RulerUnit::Point, 1.0, -4.0, 6.0).len(), 1);
        // A range past the zero starts at its first whole step, wherever the canvas has scrolled.
        let past = ruler_ticks(RulerUnit::Point, 1.0, 23.0, 99.0);
        assert_eq!(past.first().map(|tick| tick.x), Some(30.0));
        assert_eq!(past.last().map(|tick| tick.x), Some(90.0));
    }

    #[test]
    fn ink_reaches_the_image_exports() {
        let math = mt_tex::parse("x").unwrap();
        let style = LayoutStyle::display(18.0);
        let red = [255, 0, 0, 255];
        for format in [Format::Png, Format::Emf, Format::Eps] {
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

    /// The bundled math face, for layout tests that only need its metrics.
    fn test_metrics() -> FaceMetrics {
        FaceMetrics::parse(MATH_FONT, 0).expect("font parses")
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
        let rows = palette_rows(
            palettes(),
            origin,
            1600.0,
            DisplaySize::Medium,
            &test_metrics(),
            PaletteGrid::Category,
        );
        assert_eq!(rows.len(), palettes().len());
        for (row, palette) in rows.iter().zip(palettes()) {
            assert_eq!(
                row_items(row),
                palette_items(palette),
                "{} 的条目顺序",
                palette.id
            );
        }
        assert_eq!(rows[0].top, origin.y);
        for pair in rows.windows(2) {
            assert!(
                pair[1].top >= pair[0].top + pair[0].height,
                "行与行不得重叠"
            );
        }
    }

    #[test]
    fn palette_cells_offer_a_large_click_target() {
        // Thin strokes are easy to miss; both dimensions need slack, and popup cells only grow.
        let rows = palette_rows(
            palettes(),
            Pos2::ZERO,
            20_000.0,
            DisplaySize::Medium,
            &test_metrics(),
            PaletteGrid::Popup,
        );
        for row in &rows {
            for (item, rect) in &row.cells {
                assert!(
                    rect.width() >= PALETTE_CELL.x - 0.01 && rect.height() == PALETTE_CELL.y,
                    "{item:?} 的格子只有 {}×{}",
                    rect.width(),
                    rect.height()
                );
            }
        }
    }

    /// Ink height an entry is drawn at on a popup line targeting `target` points.
    fn popup_ink_height(item: PaletteItem, cell: Rect, metrics: &FaceMetrics, target: f32) -> f64 {
        match item {
            PaletteItem::Symbol { ch, font, .. } => {
                let ink = palette_preview_ink(metrics, palette_glyph(ch, font));
                ink.height * palette_symbol_size(&ink, cell.shrink(2.0), target)
            }
            PaletteItem::Template(template) => {
                let math = mt_core::Math::new(template.build().0);
                let size = fit_preview_size(&math, metrics, cell.shrink(2.0), f64::from(target));
                preview_ink_at(&math, metrics, size).1
            }
            PaletteItem::Space(_) => {
                let left = palette_preview_ink(metrics, palette_glyph('a', Font::Italic));
                let right = palette_preview_ink(metrics, palette_glyph('b', Font::Italic));
                let left_size = f64::from(target) / left.height;
                let right_size = f64::from(target) / right.height;
                let left_width = left.width * left_size;
                let right_width = right.width * right_size;
                let room = f64::from(cell.width() - 4.0);
                // The icon first drops the gap, then shrinks both letters if even the letters
                // alone are wider than the cell. Only the second step lowers the ink height.
                let shrink = if left_width + right_width > room {
                    room / (left_width + right_width)
                } else {
                    1.0
                };
                left.height * left_size * shrink
            }
            PaletteItem::Align => f64::from(target),
            _ => f64::from(target),
        }
    }

    #[test]
    fn popup_lines_share_one_ink_height() {
        let metrics = test_metrics();
        for palette in palettes() {
            let rows = palette_rows(
                std::slice::from_ref(palette),
                Pos2::ZERO,
                PALETTE_POPUP_WIDTH,
                DisplaySize::Medium,
                &metrics,
                PaletteGrid::Popup,
            );
            let row = &rows[0];
            let mut lines: Vec<(i32, Vec<f64>)> = Vec::new();
            for (index, (item, cell)) in row.cells.iter().enumerate() {
                let line_target = row.inks[index].expect("popup cells carry a line target");
                let height = popup_ink_height(*item, *cell, &metrics, line_target);
                let top = cell.top().round() as i32;
                match lines.last_mut() {
                    Some((line_top, heights)) if *line_top == top => heights.push(height),
                    _ => lines.push((top, vec![height])),
                }
            }
            for (_, heights) in lines {
                let min = heights.iter().cloned().fold(f64::INFINITY, f64::min);
                let max = heights.iter().cloned().fold(0.0, f64::max);
                assert!(
                    max <= min * 1.5,
                    "{} 的弹窗行墨迹高比为 {}：{heights:?}",
                    palette_text::palette_name(palette.id),
                    max / min
                );
                assert!(
                    (max / min - 1.0).abs() < 0.05,
                    "{} 的弹窗行没有落在同一墨迹高：{heights:?}",
                    palette_text::palette_name(palette.id)
                );
            }
        }
    }

    #[test]
    fn popup_matrix_previews_share_one_ink_height() {
        let metrics = test_metrics();
        let matrix = palettes()
            .iter()
            .find(|palette| palette.id == "matrices")
            .expect("the matrix palette");
        let rows = palette_rows(
            std::slice::from_ref(matrix),
            Pos2::ZERO,
            PALETTE_POPUP_WIDTH,
            DisplaySize::Medium,
            &metrics,
            PaletteGrid::Popup,
        );
        let row = &rows[0];
        let mut heights = Vec::new();
        for (index, (item, cell)) in row.cells.iter().enumerate() {
            let line_target = row.inks[index].expect("popup cells carry a line target");
            let height = popup_ink_height(*item, *cell, &metrics, line_target);
            heights.push(height);
            let PaletteItem::Template(template) = item else {
                panic!("the matrix palette holds templates");
            };
            let math = mt_core::Math::new(template.build().0);
            let size = fit_preview_size(&math, &metrics, cell.shrink(2.0), f64::from(line_target));
            let (ink_width, _) = preview_ink_at(&math, &metrics, size);
            assert!(
                ink_width <= f64::from(cell.width() - 8.0),
                "矩阵预览超出格子：{:?}",
                template
            );
        }
        let min = heights.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = heights.iter().cloned().fold(0.0, f64::max);
        assert!(max <= min * 1.2, "矩阵弹窗的墨迹高相差过大：{heights:?}");
        assert!(
            heights
                .iter()
                .all(|height| (height - heights[0]).abs() < 0.5),
            "矩阵弹窗没有落在同一墨迹高：{heights:?}"
        );
    }

    #[test]
    fn a_click_near_a_cell_edge_still_selects_it() {
        // The click target is the cell itself, so a corner of the cell picks the entry.
        let rows = palette_rows(
            palettes(),
            Pos2::ZERO,
            900.0,
            DisplaySize::Medium,
            &test_metrics(),
            PaletteGrid::Category,
        );
        let (wanted, cell) = rows[0].cells[0];
        let near_edge = cell.min + egui::vec2(2.0, 2.0);
        assert_eq!(click_palette_block(&rows, near_edge), Some(wanted));
    }

    #[test]
    fn the_popup_grid_keeps_its_dense_palettes_to_three_lines() {
        // The popup width and the cell width belong together: widening the cells without
        // widening the popup pushes the longest palettes onto more lines.
        for palette in palettes() {
            let rows = palette_rows(
                std::slice::from_ref(palette),
                Pos2::ZERO,
                PALETTE_POPUP_WIDTH,
                DisplaySize::Medium,
                &test_metrics(),
                PaletteGrid::Popup,
            );
            let mut tops: Vec<i32> = rows[0]
                .cells
                .iter()
                .map(|(_, rect)| rect.top().round() as i32)
                .collect();
            tops.sort_unstable();
            tops.dedup();
            assert!(
                tops.len() <= 3,
                "{} 在弹窗里折成 {} 行",
                palette.id,
                tops.len()
            );
        }
    }

    #[test]
    fn a_narrow_window_shrinks_the_popup_instead_of_clipping_it() {
        assert_eq!(
            palette_popup_width(1200.0, DisplaySize::Medium),
            PALETTE_POPUP_WIDTH
        );
        assert_eq!(
            palette_popup_width(900.0, DisplaySize::Medium),
            PALETTE_POPUP_WIDTH
        );
        assert_eq!(
            palette_popup_width(600.0, DisplaySize::Medium),
            600.0 - PALETTE_POPUP_MARGIN
        );
        assert_eq!(
            palette_popup_width(40.0, DisplaySize::Medium),
            PALETTE_CELL.x
        );
    }

    #[test]
    fn the_display_sizes_scale_cells_and_buttons_by_one_factor() {
        assert_eq!(DisplaySize::default(), DisplaySize::Medium);
        assert_eq!(DisplaySize::ALL.map(DisplaySize::label), ["小", "中", "大"]);
        let cell = |display: DisplaySize| palette_cell_size(display);
        let button = |display: DisplaySize| scaled(PALETTE_BUTTON_CELL, display);
        // The default tier is exactly the size the toolbar shipped with.
        assert_eq!(cell(DisplaySize::Medium), PALETTE_CELL);
        assert_eq!(button(DisplaySize::Medium), PALETTE_BUTTON_CELL);
        for pair in DisplaySize::ALL.windows(2) {
            let [smaller, larger] = pair else {
                unreachable!("windows of two");
            };
            assert!(cell(*smaller).x < cell(*larger).x);
            assert!(cell(*smaller).y < cell(*larger).y);
            assert!(button(*smaller) < button(*larger));
        }
        let scale = DisplaySize::Large.scale();
        assert_eq!(cell(DisplaySize::Large), PALETTE_CELL * scale);
        assert_eq!(button(DisplaySize::Large), PALETTE_BUTTON_CELL * scale);
    }

    #[test]
    fn the_popup_grows_with_the_display_size() {
        assert_eq!(
            palette_popup_width(2000.0, DisplaySize::Small),
            PALETTE_POPUP_WIDTH * DisplaySize::Small.scale()
        );
        assert_eq!(
            palette_popup_width(2000.0, DisplaySize::Large),
            PALETTE_POPUP_WIDTH * DisplaySize::Large.scale()
        );
    }

    #[test]
    fn a_wide_row_keeps_its_entries_on_one_line() {
        let rows = palette_rows(
            palettes(),
            Pos2::ZERO,
            20_000.0,
            DisplaySize::Medium,
            &test_metrics(),
            PaletteGrid::Category,
        );
        for (index, row) in rows.iter().enumerate() {
            assert!(
                row.cells.iter().all(|(_, rect)| rect.top() == row.top),
                "面板 {} 在宽窗口里折了行",
                index
            );
            assert_eq!(row.height, PALETTE_CELL.y);
        }
    }

    #[test]
    fn a_narrow_row_wraps_inside_the_available_width() {
        let origin = Pos2::new(4.0, 6.0);
        let width = 180.0;
        let rows = palette_rows(
            palettes(),
            origin,
            width,
            DisplaySize::Medium,
            &test_metrics(),
            PaletteGrid::Category,
        );
        let row = rows.first().expect("a row");
        assert!(row.height > PALETTE_CELL.y, "宽度不足时应折行");
        for (item, rect) in &row.cells {
            assert!(rect.left() >= origin.x, "{item:?} 跑到起点左侧");
            assert!(
                rect.right() <= origin.x + width,
                "{item:?} 超出可用宽度：{} > {}",
                rect.right(),
                origin.x + width
            );
        }
    }

    #[test]
    fn space_entries_use_the_normal_cell() {
        let rows = palette_rows(
            palettes(),
            Pos2::ZERO,
            20_000.0,
            DisplaySize::Medium,
            &test_metrics(),
            PaletteGrid::Category,
        );
        let mut saw_space = false;
        for row in &rows {
            for (item, rect) in &row.cells {
                assert_eq!(rect.size(), PALETTE_CELL, "{item:?}");
                if matches!(item, PaletteItem::Space(_) | PaletteItem::Align) {
                    saw_space = true;
                }
            }
        }
        assert!(saw_space, "面板里至少有一个间距条目");
    }

    #[test]
    fn a_row_reports_the_height_its_entries_use() {
        let origin = Pos2::ZERO;
        let rows = palette_rows(
            palettes(),
            origin,
            700.0,
            DisplaySize::Medium,
            &test_metrics(),
            PaletteGrid::Category,
        );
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
    fn row_entries_start_at_the_row_origin() {
        let rows = palette_rows(
            palettes(),
            Pos2::new(4.0, 6.0),
            900.0,
            DisplaySize::Medium,
            &test_metrics(),
            PaletteGrid::Category,
        );
        for row in &rows {
            for (_, rect) in &row.cells {
                assert!(rect.left() >= 4.0, "条目压到行起点左侧");
            }
        }
    }
}

#[test]
fn palettes_land_on_the_row_they_declare() {
    // The embellishment panel holds template entries and still sits on the symbol row, because
    // it decorates a base the way the accent templates do and MathType groups it with the
    // symbols. The row follows the declaration, not the content.
    let all = palettes();
    let (symbols, templates) = split_palettes(all);
    assert!(
        symbols.iter().all(|p| p.kind == PaletteKind::Symbols),
        "symbol row holds a palette declared for the template row"
    );
    assert!(
        templates.iter().all(|p| p.kind == PaletteKind::Templates),
        "template row holds a palette declared for the symbol row"
    );
    assert_eq!(
        symbols.len() + templates.len(),
        all.len(),
        "every palette is placed"
    );
    let embellishments = all
        .iter()
        .find(|palette| palette.id == "embellishments")
        .expect("装饰符面板存在");
    assert!(
        symbols.iter().any(|palette| palette.id == "embellishments"),
        "装饰符面板在符号行"
    );
    assert!(
        embellishments.columns.iter().any(|column| column
            .iter()
            .any(|item| matches!(item, PaletteItem::Template(_)))),
        "装饰符面板确实带模板条目"
    );
}

#[test]
fn the_default_category_is_a_middle_tab() {
    let categories = category_palettes();
    assert!(
        categories.len() > 2,
        "neighbours should exist around the default"
    );
    // The default (crate::DEFAULT_CATEGORY) is Trig; its neighbours are Sets and Geometry.
    assert_eq!(
        categories[crate::DEFAULT_CATEGORY].id,
        "category:trigonometry"
    );
    assert_eq!(categories[crate::DEFAULT_CATEGORY - 1].id, "category:sets");
    assert_eq!(
        categories[crate::DEFAULT_CATEGORY + 1].id,
        "category:geometry"
    );
}

/// The Greek letters the panels offer: the Greek grid and the statistics palette.
#[test]
fn the_palette_greek_letters_draw_the_glyph_typing_draws() {
    let metrics = FaceMetrics::load();
    let faces = metrics.faces();
    let is_greek = |ch: char| matches!(ch as u32, 0x391..=0x3A9 | 0x3B1..=0x3C9 | 0x3D1 | 0x3D2 | 0x3D5 | 0x3D6);
    let resolved = |editor: &Editor| {
        let math = editor.math();
        let Some(mt_core::Node::Row(row)) = math.node_at(&mt_core::Path::root()) else {
            panic!("the editor holds no root row");
        };
        let mt_core::Node::Char(ch) = &row[0] else {
            panic!("the inserted node is not a character: {:?}", row[0]);
        };
        faces
            .glyph(ch.ch, ch.font)
            .map(|(face, glyph)| (face as *const _, glyph))
    };
    let mut checked = 0;
    for palette in palettes().iter().chain(category_palettes().iter()) {
        if !palette_text::GREEK_PALETTES.contains(&palette.id) {
            continue;
        }
        for column in palette.columns {
            for item in *column {
                let PaletteItem::Symbol { ch, class, font } = item else {
                    continue;
                };
                if !is_greek(*ch) {
                    continue;
                }
                let mut grid = Editor::new();
                grid.insert_symbol(*ch, *class, *font);
                let mut typed = Editor::new();
                typed.insert_char(*ch);
                assert_eq!(
                    resolved(&grid),
                    resolved(&typed),
                    "{ch} from the panel must draw what typing draws"
                );
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 56, "the panels offer 56 Greek letters");
}

/// Helpers shared by the tests that drive the editor's panels frame by frame.
#[cfg(test)]
mod test_support {
    use super::*;

    /// The fonts and theme the editor opens with, on a headless context.
    pub(super) fn headless_context() -> egui::Context {
        let context = egui::Context::default();
        install_fonts(&context);
        context.set_theme(egui::ThemePreference::Light);
        context.set_visuals_of(egui::Theme::Light, mathtype_visuals());
        context.style_mut_of(egui::Theme::Light, mathtype_spacing);
        context
    }

    /// An editor on the presets the real one opens with.
    pub(super) fn headless_app() -> App {
        let presets = mt_style_preset::builtins().to_vec();
        let new_equation = factory_preset();
        let current = new_equation.clone();
        let style = current.layout_style();
        let settings = settings::Settings::default();
        let mut editor = Editor::new();
        editor.set_recognized_functions(settings.functions.clone());
        editor.set_typing_font(current.styles.variable);
        App {
            editor,
            metrics: FaceMetrics::load(),
            style,
            presets,
            current,
            new_equation,
            current_stream_preferences: None,
            preferences_changed: false,
            settings,
            settings_path: std::path::PathBuf::new(),
            new_equation_path: std::path::PathBuf::new(),
            settings_page: None,
            help: help::Help::default(),
            shortcut_page: shortcuts::Page::default(),
            function_input: String::new(),
            function_message: None,
            preset_load_dialog: false,
            preset_load_path: String::new(),
            preset_load_use_for_new: true,
            preset_save_dialog: false,
            preset_save_path: String::new(),
            show_side_panel: false,
            show_symbol_row: true,
            show_template_row: true,
            show_category_tabs: true,
            show_category_bar: true,
            display_size: DisplaySize::default(),
            library: library::Library {
                path: library::default_path(),
                ..Default::default()
            },
            small_bar: small_bar::SmallBar::default(),
            library_name: String::new(),
            library_query: String::new(),
            preset_path: "preset.ini".to_owned(),
            library_path: library::default_path().display().to_string(),
            category: DEFAULT_CATEGORY,
            zoom: DEFAULT_ZOOM,
            zoom_custom: DEFAULT_ZOOM,
            canvas_scroll: Vec2::ZERO,
            scroll_sideways: false,
            show_all: false,
            show_nesting: false,
            show_ruler: true,
            ruler_unit: RulerUnit::Point,
            ink: Color32::BLACK,
            textures: std::cell::RefCell::default(),
            message: None,
            hover_hint: None,
            toolbar_has_focus: false,
            last_toolbar_focus: None,
            tab_shortcut: false,
            path: None,
            dirty: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            exit_prompt: false,
            web_dialog: false,
            web_docx: String::new(),
            web_out: String::new(),
            save_shape: SaveShape::New,
            original_object: None,
            object_lost: Vec::new(),
            save_as_dialog: false,
            save_path_input: String::new(),
            save_as_format: SaveFormat::default(),
            open_dialog: false,
            open_path_input: String::new(),
            recent: recent::Recent::default(),
            pending: None,
            unsaved_prompt: false,
            matrix_dialog: false,
            matrix_rows_input: 1,
            matrix_columns_input: 1,
            matrix_input_shape: (0, 0),
            matrix_input_path: None,
            symbol_dialog: false,
            symbol_face: Font::Upright,
            symbol_faces: Vec::new(),
            symbol_chars: Vec::new(),
            symbol_page: 0,
            symbol_selected: None,
            hand_off: false,
            define: None,
            other_size_pt: 12.0,
            define_spacing: None,
            spacing_use_for_new: false,
            line_dialog: false,
            line_spacing_pt: 12.0,
            fence_dialog: false,
        }
    }

    /// One frame of the whole editor as `eframe::App::ui` lays it out, canvas and menus included.
    pub(super) fn app_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        painted(ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame)))
    }

    /// The shapes a finished frame painted. A headless frame's texture uploads have no backend to
    /// apply them, so they are dropped.
    pub(super) fn painted(output: egui::FullOutput) -> Vec<egui::epaint::ClippedShape> {
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        shapes
    }

    /// A key press event, for the shortcuts.
    pub(super) fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// Whether the status bar shows a failure rather than a report.
    pub(super) fn refused(app: &App) -> bool {
        matches!(
            app.message,
            Some(StatusMessage {
                kind: MessageKind::Failure,
                ..
            })
        )
    }

    /// The centre of the label `text` as `shapes` painted it. Tabs carry no fixed size, so their
    /// labels locate them without guessing at the layout.
    pub(super) fn label_center(shapes: &[egui::epaint::ClippedShape], text: &str) -> Option<Pos2> {
        fn find(shape: &egui::epaint::Shape, text: &str) -> Option<Pos2> {
            match shape {
                egui::epaint::Shape::Text(shape) if shape.galley.text() == text => {
                    Some(shape.galley.rect.translate(shape.pos.to_vec2()).center())
                }
                egui::epaint::Shape::Vec(shapes) => shapes.iter().find_map(|s| find(s, text)),
                _ => None,
            }
        }
        shapes.iter().find_map(|clipped| find(&clipped.shape, text))
    }

    /// The first rectangle filled with `color` at or below `top`, found by walking the painted
    /// shapes.
    pub(super) fn rect_with_fill(
        shapes: &[egui::epaint::ClippedShape],
        color: Color32,
        top: f32,
    ) -> Option<Rect> {
        fn find(shape: &egui::epaint::Shape, color: Color32, top: f32) -> Option<Rect> {
            match shape {
                egui::epaint::Shape::Rect(rect) if rect.fill == color && rect.rect.top() >= top => {
                    Some(rect.rect)
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().find_map(|shape| find(shape, color, top))
                }
                _ => None,
            }
        }
        shapes
            .iter()
            .find_map(|clipped| find(&clipped.shape, color, top))
    }

    /// The centre of the label `text` painted at or below `top`, for labels that appear both in
    /// the panels above and in the bar along the bottom.
    pub(super) fn label_center_below(
        shapes: &[egui::epaint::ClippedShape],
        text: &str,
        top: f32,
    ) -> Option<Pos2> {
        let mut found = None;
        for clipped in shapes {
            if let Some(center) = label_center(std::slice::from_ref(clipped), text) {
                if center.y >= top {
                    found = Some(center);
                }
            }
        }
        found
    }

    /// The rect of the one widget whose rect is exactly `size`, read from the last frame,
    /// looking only at the layers of `order`.
    pub(super) fn widget_rect(
        ctx: &egui::Context,
        size: egui::Vec2,
        order: egui::Order,
    ) -> Option<Rect> {
        ctx.viewport(|v| {
            v.this_pass
                .widgets
                .layers()
                .filter(|(layer, _)| layer.order == order)
                .flat_map(|(_, widgets)| widgets)
                .map(|w| w.rect)
                .find(|rect| rect.size() == size)
        })
    }
}

/// The toolbar as a user drives it: the panel laid out frame by frame on a headless context,
/// the pointer fed synthetic presses and releases.
#[cfg(test)]
mod toolbar_tests {
    use super::test_support::{
        headless_app, headless_context, label_center, rect_with_fill, refused, widget_rect,
    };
    use super::*;

    /// Run one frame of the define dialog.
    fn dialog_frame(ctx: &egui::Context, app: &mut App) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| app.show_define_dialog(ui.ctx()));
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        shapes
    }

    /// Run one frame of the Format menu with `events` fed to the pointer, answering the shapes
    /// it painted.
    fn format_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| app.format_choices(ui));
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        shapes
    }

    /// Press and release the primary button at `pos`, one frame each.
    fn format_click(ctx: &egui::Context, app: &mut App, pos: Pos2) {
        format_frame(
            ctx,
            app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        format_frame(
            ctx,
            app,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
    }

    #[test]
    fn the_format_menu_toggles_the_placement_by_click() {
        let ctx = headless_context();
        let mut app = headless_app();
        let shapes = format_frame(&ctx, &mut app, vec![]);
        let pos = label_center(&shapes, "行内公式").expect("the checkbox is drawn");
        format_click(&ctx, &mut app, pos);
        assert!(app.editor.inline(), "the check turns the equation inline");
        assert!(app.dirty);

        let shapes = format_frame(&ctx, &mut app, vec![]);
        let pos = label_center(&shapes, "行内公式").expect("the checkbox is drawn");
        format_click(&ctx, &mut app, pos);
        assert!(!app.editor.inline(), "clearing the check turns it back");
    }

    #[test]
    fn the_placement_menu_item_sets_the_inline_flag() {
        let mut app = headless_app();
        assert!(!app.editor.inline(), "a new equation is a display equation");
        app.set_inline(true);
        assert!(app.editor.inline());
        assert!(app.dirty, "the change is pending a save");
    }

    #[test]
    fn the_reset_nudge_item_clears_the_selected_offsets() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor.insert_char('a');
        app.editor.select_slot();
        assert!(app.editor.nudge_selection(16, 0));
        let shapes = format_frame(&ctx, &mut app, vec![]);
        let pos = label_center(&shapes, "重置微调").expect("the item is drawn");
        format_click(&ctx, &mut app, pos);
        assert!(
            matches!(&app.editor.math().body, mt_core::Node::Row(row)
                if row.as_slice() == [mt_core::Node::variable('a')]),
            "the offset is cleared and the wrapper is gone: {:?}",
            app.editor.math().body
        );
        assert!(app.dirty);
    }

    #[test]
    fn a_switched_placement_survives_the_stream() {
        let mut app = headless_app();
        app.editor.insert_char('x');
        app.set_inline(true);
        let parsed =
            mt_mtef::read(&mt_mtef::write(app.editor.math()).value).expect("the stream reads");
        assert!(parsed.math.inline);
    }

    #[test]
    fn the_line_spacing_dialog_opens_on_the_caret_row() {
        let mut app = headless_app();
        app.style.spacing.line_spacing = 200.0;
        app.style.spacing.matrix_row_spacing = 120.0;
        app.editor.insert_template(mt_edit::Template::Matrix {
            rows: 2,
            cols: 1,
            kind: mt_core::MatrixKind::Matrix,
            delims: None,
        });
        app.open_line_dialog();
        assert!(app.line_dialog);
        assert_eq!(
            app.line_spacing_pt,
            app.style.spacing.matrix_row_spacing / 100.0 * app.style.size,
            "a table row starts the dialog on the matrix row spacing"
        );
        app.editor.insert_template(mt_edit::Template::Pile);
        app.open_line_dialog();
        assert_eq!(
            app.line_spacing_pt,
            app.style.spacing.line_spacing / 100.0 * app.style.size,
            "a line stack starts the dialog on the line spacing"
        );

        // Factory settings clears the row's value and puts the box back on the default the row
        // actually lays out with.
        app.editor.insert_template(mt_edit::Template::Matrix {
            rows: 2,
            cols: 1,
            kind: mt_core::MatrixKind::Matrix,
            delims: None,
        });
        app.open_line_dialog();
        app.line_spacing_pt = 30.0;
        assert!(app.editor.set_line_spacing(Some(30.0)));
        app.restore_line_spacing_default();
        assert_eq!(app.editor.line_spacing(), Some(None));
        assert_eq!(
            app.line_spacing_pt,
            app.style.spacing.matrix_row_spacing / 100.0 * app.style.size,
            "the factory button puts a table row back on the matrix row spacing"
        );
        let ctx = headless_context();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| app.show_line_dialog(ui.ctx()));
        output.drop_without_applying_deltas();
        assert!(app.line_dialog);
    }

    #[test]
    fn the_fence_alignment_dialog_opens_inside_a_fence() {
        let mut app = headless_app();
        app.editor.insert_template(mt_edit::Template::Fence(
            mt_core::Delim::Paren,
            mt_core::Delim::Paren,
        ));
        app.open_fence_dialog();
        assert!(app.fence_dialog);
        assert_eq!(app.editor.fence_align(), Some(mt_core::FenceAlign::Axis));
    }

    #[test]
    fn the_style_menu_applies_the_function_style() {
        let mut app = headless_app();
        app.editor.insert_char('s');
        app.editor.select_to(Cursor::start());
        app.apply_style_item(StyleItem::Function);
        let Some(mt_core::Node::Row(row)) = app.editor.math().node_at(&mt_core::Path::root())
        else {
            panic!("expected a row");
        };
        let Some(mt_core::Node::Char(character)) = row.first() else {
            panic!("expected a character, got {:?}", row);
        };
        assert_eq!(character.class, Class::Op);
        assert_eq!(character.font, Font::Upright);
    }

    #[test]
    fn the_style_menu_records_a_user_style_for_the_next_character() {
        let mut app = headless_app();
        app.apply_style_item(StyleItem::User1);
        app.editor.insert_char('x');
        let Some(mt_core::Node::Row(row)) = app.editor.math().node_at(&mt_core::Path::root())
        else {
            panic!("expected a row");
        };
        let Some(mt_core::Node::Char(character)) = row.first() else {
            panic!("expected a character, got {:?}", row);
        };
        assert_eq!(character.style_ref, Some(StyleRef::User1));
    }

    #[test]
    fn the_greek_style_menu_item_shares_the_one_shot_mapping() {
        let mut app = headless_app();
        app.apply_style_item(StyleItem::GreekSymbol);
        assert_eq!(current_style(&app.editor), Some(StyleItem::GreekSymbol));
        app.editor.insert_char('a');
        app.editor.insert_char('b');
        let Some(mt_core::Node::Row(row)) = app.editor.math().node_at(&mt_core::Path::root())
        else {
            panic!("expected a row");
        };
        assert_eq!(row[0], mt_core::Node::variable('α'));
        assert_eq!(
            row[1],
            mt_core::Node::variable('β'),
            "the style maps every letter typed while it is active"
        );
    }

    #[test]
    fn the_size_pages_drive_the_preset_and_the_layout() {
        let mut app = headless_app();
        app.set_size_field(SizeField::Full, 20.0);
        assert_eq!(app.current.sizes.full, 20.0);
        assert_eq!(app.style.size, 20.0);
        app.set_size_field(SizeField::User1, 60.0);
        assert!((app.style.user1_scale - 0.6).abs() < 1e-9);
        app.factory_sizes();
        assert_eq!(app.current.sizes, mt_style_preset::PresetSizes::default());
        assert_eq!(app.style.size, mt_style_preset::PresetSizes::default().full);
    }

    #[test]
    fn a_style_slot_change_reaches_the_layout() {
        let mut app = headless_app();
        app.set_slot_font(7, Font::Bold);
        assert_eq!(app.current.styles.user1, Font::Bold);
        assert_eq!(app.style.fonts.user1, Font::Bold);
        app.set_slot_font(8, Font::Script);
        assert_eq!(app.style.fonts.user2, Font::Script);
    }

    #[test]
    fn the_define_dialog_draws_every_page() {
        let ctx = headless_context();
        let mut app = headless_app();
        for tab in [
            DefineTab::Sizes,
            DefineTab::Styles,
            DefineTab::OtherSize,
            DefineTab::OtherStyle,
        ] {
            app.define = Some(tab);
            dialog_frame(&ctx, &mut app);
            assert_eq!(app.define, Some(tab), "the page stays open: {tab:?}");
        }
        app.define = None;
        dialog_frame(&ctx, &mut app);
    }

    #[test]
    fn the_size_menu_offers_math_types_seven_classes() {
        let labels: Vec<&str> = STYLE_CHOICES.iter().map(|(_, name)| t!(*name)).collect();
        assert_eq!(
            labels,
            [
                "标准",
                "下标",
                "二级下标",
                "符号",
                "符号下标",
                "User 1",
                "User 2"
            ]
        );
        let items: Vec<&str> = STYLE_ITEMS.iter().map(|(_, name)| t!(*name)).collect();
        assert_eq!(
            items,
            [
                "数学",
                "文本",
                "函数",
                "变量",
                "希腊符号",
                "向量矩阵",
                "User 1",
                "User 2"
            ]
        );
    }

    /// Run one frame of the toolbar with `events` fed to the pointer, answering the shapes it
    /// painted.
    fn frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            egui::Panel::top("toolbar").show(ui, |ui| app.draw_toolbar(ui));
        });
        let shapes = output.shapes.clone();
        // The texture uploads of a headless frame have no backend to apply them.
        output.drop_without_applying_deltas();
        shapes
    }

    /// Run frames until the toolbar has settled. A top panel clips its contents to the height
    /// it had on the previous frame, so the first frame's rows below the fold are neither
    /// painted nor clickable; the real editor passes through this in a single frame.
    fn settle(ctx: &egui::Context, app: &mut App) {
        for _ in 0..4 {
            frame(ctx, app, vec![]);
        }
    }

    /// Run one frame of the whole editor, the way the window lays it out.
    fn app_frame(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let output = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        output.drop_without_applying_deltas();
    }

    /// How many focus rings the frame painted.
    fn focus_rings(shapes: &[egui::epaint::ClippedShape]) -> usize {
        fn count(shape: &egui::epaint::Shape) -> usize {
            match shape {
                egui::epaint::Shape::Rect(rect) if rect.stroke.color == FOCUS_RING => 1,
                egui::epaint::Shape::Vec(shapes) => shapes.iter().map(count).sum(),
                _ => 0,
            }
        }
        shapes.iter().map(|clipped| count(&clipped.shape)).sum()
    }

    /// Press and release the primary button at `pos`, one frame each.
    fn click(ctx: &egui::Context, app: &mut App, pos: Pos2) {
        frame(
            ctx,
            app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        frame(
            ctx,
            app,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
    }

    /// Run one frame of the Small bar alone and report what it found.
    fn small_bar_frame(
        ctx: &egui::Context,
        entries: &[small_bar::SmallBarEntry],
        metrics: &FaceMetrics,
        textures: &std::cell::RefCell<GlyphTextureRegistry>,
        events: Vec<egui::Event>,
    ) -> SmallBarReport {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut report = None;
        let output = ctx.run_ui(input, |ui| {
            report = Some(draw_small_bar_contents(
                ui,
                entries,
                metrics,
                textures,
                DisplaySize::Medium,
            ));
        });
        output.drop_without_applying_deltas();
        report.expect("the bar reports every frame")
    }

    #[test]
    fn carrying_a_selection_over_the_small_bar_marks_it_as_the_target() {
        let ctx = headless_context();
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let textures = std::cell::RefCell::new(GlyphTextureRegistry::default());
        let entries: Vec<small_bar::SmallBarEntry> = Vec::new();
        let first = small_bar_frame(&ctx, &entries, &metrics, &textures, Vec::new());
        let inside = first.rect.center();
        egui::DragAndDrop::set_payload(
            &ctx,
            DraggedSelection {
                math: mt_tex::parse("x").expect("parses"),
            },
        );
        let over = small_bar_frame(
            &ctx,
            &entries,
            &metrics,
            &textures,
            vec![egui::Event::PointerMoved(inside)],
        );
        assert!(
            over.hovered,
            "a carried selection over the bar marks the target"
        );
        let away = small_bar_frame(
            &ctx,
            &entries,
            &metrics,
            &textures,
            vec![egui::Event::PointerMoved(Pos2::new(
                first.rect.right() + 100.0,
                inside.y,
            ))],
        );
        assert!(
            !away.hovered,
            "the highlight follows the pointer off the bar"
        );
    }

    #[test]
    fn releasing_a_carried_selection_on_the_small_bar_reports_it() {
        let ctx = headless_context();
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let textures = std::cell::RefCell::new(GlyphTextureRegistry::default());
        let entries: Vec<small_bar::SmallBarEntry> = Vec::new();
        let first = small_bar_frame(&ctx, &entries, &metrics, &textures, Vec::new());
        let inside = first.rect.center();
        let math = mt_tex::parse("\\frac{a}{b}").expect("parses");
        egui::DragAndDrop::set_payload(&ctx, DraggedSelection { math: math.clone() });
        small_bar_frame(
            &ctx,
            &entries,
            &metrics,
            &textures,
            vec![
                egui::Event::PointerMoved(inside),
                egui::Event::PointerButton {
                    pos: inside,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        let released = small_bar_frame(
            &ctx,
            &entries,
            &metrics,
            &textures,
            vec![
                egui::Event::PointerMoved(inside),
                egui::Event::PointerButton {
                    pos: inside,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ],
        );
        let dropped = released
            .dropped
            .expect("a release over the bar hands the selection back");
        assert_eq!(
            mt_tex::to_latex(&dropped).value,
            mt_tex::to_latex(&math).value
        );
    }

    #[test]
    fn releasing_a_carried_selection_off_the_small_bar_reports_nothing() {
        let ctx = headless_context();
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let textures = std::cell::RefCell::new(GlyphTextureRegistry::default());
        let entries: Vec<small_bar::SmallBarEntry> = Vec::new();
        let first = small_bar_frame(&ctx, &entries, &metrics, &textures, Vec::new());
        let outside = Pos2::new(first.rect.right() + 100.0, first.rect.center().y);
        egui::DragAndDrop::set_payload(
            &ctx,
            DraggedSelection {
                math: mt_tex::parse("x").expect("parses"),
            },
        );
        small_bar_frame(
            &ctx,
            &entries,
            &metrics,
            &textures,
            vec![
                egui::Event::PointerMoved(outside),
                egui::Event::PointerButton {
                    pos: outside,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        let released = small_bar_frame(
            &ctx,
            &entries,
            &metrics,
            &textures,
            vec![
                egui::Event::PointerMoved(outside),
                egui::Event::PointerButton {
                    pos: outside,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ],
        );
        assert!(
            released.dropped.is_none(),
            "a release off the bar adds nothing"
        );
    }

    #[test]
    fn clicking_a_small_bar_entry_reports_its_index() {
        let ctx = headless_context();
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let textures = std::cell::RefCell::new(GlyphTextureRegistry::default());
        let entries = [small_bar::SmallBarEntry {
            latex: "x".to_owned(),
            math: mt_tex::parse("x").expect("parses"),
        }];
        let first = small_bar_frame(&ctx, &entries, &metrics, &textures, Vec::new());
        let cell =
            first.rect.min + egui::vec2(4.0 + PALETTE_CELL.x / 2.0, first.rect.height() / 2.0);
        small_bar_frame(
            &ctx,
            &entries,
            &metrics,
            &textures,
            vec![
                egui::Event::PointerMoved(cell),
                egui::Event::PointerButton {
                    pos: cell,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        let released = small_bar_frame(
            &ctx,
            &entries,
            &metrics,
            &textures,
            vec![egui::Event::PointerButton {
                pos: cell,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
        assert_eq!(released.clicked, Some(0));
    }

    /// Run one frame of the editor's own Small bar and answer the rect it covered.
    fn small_bar_app_frame(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>) -> Rect {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut rect = Rect::NOTHING;
        let output = ctx.run_ui(input, |ui| {
            let display = app.display_size;
            app.draw_small_bar(ui, display);
            rect = ui.min_rect();
        });
        output.drop_without_applying_deltas();
        rect
    }

    #[test]
    fn a_selection_dropped_on_the_small_bar_is_saved() {
        let ctx = headless_context();
        let mut app = headless_app();
        let path = std::env::temp_dir().join(format!(
            "mathtype-rs-small-bar-drop-{}.txt",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        app.small_bar.path = path.clone();
        let first = small_bar_app_frame(&ctx, &mut app, Vec::new());
        let inside = first.center();
        let math = mt_tex::parse("\\frac{a}{b}").expect("parses");
        egui::DragAndDrop::set_payload(&ctx, DraggedSelection { math: math.clone() });
        small_bar_app_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(inside),
                egui::Event::PointerButton {
                    pos: inside,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        small_bar_app_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(inside),
                egui::Event::PointerButton {
                    pos: inside,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ],
        );
        assert_eq!(app.small_bar.entries.len(), 1, "the drop becomes an entry");
        assert_eq!(
            mt_tex::to_latex(&app.small_bar.entries[0].math).value,
            mt_tex::to_latex(&math).value,
            "the entry carries the dropped selection"
        );
        let saved = std::fs::read_to_string(&path).expect("the bar saved the entry");
        assert!(
            saved.contains("\\frac{a}{b}"),
            "the saved file holds the expression: {saved}"
        );
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn clicking_a_small_bar_entry_inserts_it_and_marks_the_equation_dirty() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.small_bar.entries.push(small_bar::SmallBarEntry {
            latex: "\\frac{a}{b}".to_owned(),
            math: mt_tex::parse("\\frac{a}{b}").expect("parses"),
        });
        let first = small_bar_app_frame(&ctx, &mut app, Vec::new());
        assert!(!app.dirty, "the fresh editor is clean");
        let cell = first.min + egui::vec2(4.0 + PALETTE_CELL.x / 2.0, first.height() / 2.0);
        small_bar_app_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(cell),
                egui::Event::PointerButton {
                    pos: cell,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        small_bar_app_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: cell,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
        let mut found = false;
        app.editor
            .math()
            .body
            .walk(&mut |node| found |= matches!(node, mt_core::Node::Frac(_)));
        assert!(found, "the clicked entry's fraction lands at the caret");
        assert!(app.dirty, "inserting marks the equation as changed");
    }

    /// Run one frame of the whole window's toolbar and canvas, answering the shapes painted
    /// and the rectangle the canvas occupied.
    fn window_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> (Vec<egui::epaint::ClippedShape>, Rect) {
        window_frame_at(ctx, app, events, None)
    }

    /// [`window_frame`] at the wall-clock `time`, which a double click is recognised by. `None`
    /// leaves the time for egui to predict from the frames so far.
    fn window_frame_at(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        time: Option<f64>,
    ) -> (Vec<egui::epaint::ClippedShape>, Rect) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            time,
            events,
            ..Default::default()
        };
        let mut canvas_rect = Rect::NOTHING;
        let output = ctx.run_ui(input, |ui| {
            egui::Panel::top("toolbar").show(ui, |ui| app.draw_toolbar(ui));
            egui::CentralPanel::default().show(ui, |ui| {
                canvas_rect = ui.available_rect_before_wrap();
                app.draw_canvas(ui);
            });
        });
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        (shapes, canvas_rect)
    }

    #[test]
    fn a_canvas_drag_carries_the_selection_onto_a_non_empty_small_bar() {
        let ctx = headless_context();
        let mut app = headless_app();
        let path = std::env::temp_dir().join(format!(
            "mathtype-rs-small-bar-canvas-drag-{}.txt",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        app.small_bar.path = path.clone();
        app.editor = Editor::from_math(mt_tex::parse("ab+cd").expect("parses"));
        app.editor.set_cursor(Cursor {
            path: mt_core::Path::root(),
            index: 0,
        });
        app.editor.select_to(Cursor {
            path: mt_core::Path::root(),
            index: 2,
        });
        assert_eq!(app.editor.selection(), Some((0, 2)));
        // Settle the toolbar while the bar is empty, and locate it by its drop hint.
        let mut shapes = Vec::new();
        let mut canvas_rect = Rect::NOTHING;
        for _ in 0..4 {
            let (painted, rect) = window_frame(&ctx, &mut app, Vec::new());
            shapes = painted;
            canvas_rect = rect;
        }
        let (_, hint) = text_rects(&shapes, |text| text == "把选区拖到这里添加条目")
            .into_iter()
            .next()
            .expect("the empty bar invites a drop");
        let target = Pos2::new(hint.left() + PALETTE_CELL.x / 2.0, hint.center().y);
        app.small_bar.entries.push(small_bar::SmallBarEntry {
            latex: "x^2".to_owned(),
            math: mt_tex::parse("x^2").expect("parses"),
        });
        let (boxes, anchors) = app.geometry();
        let plot = canvas_plot(canvas_rect, app.show_ruler);
        let origin = canvas_origin(plot, boxes.height() as f32);
        let root = anchors
            .iter()
            .find(|anchor| anchor.path == mt_core::Path::root())
            .expect("the equation's root row is anchored")
            .clone();
        let press = Pos2::new(
            origin.x + (root.origin.0 + (root.offsets[0] + root.offsets[1]) / 2.0) as f32,
            origin.y + root.origin.1 as f32,
        );
        // Press on the selection, then move past the click threshold to start the drag.
        window_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(press),
                egui::Event::PointerButton {
                    pos: press,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(Pos2::new(
                press.x + 12.0,
                press.y,
            ))],
        );
        assert!(
            egui::DragAndDrop::has_payload_of_type::<DraggedSelection>(&ctx),
            "a drag that starts inside the selection carries it"
        );
        // Drop on the existing entry's cell, which is an interactive widget inside the bar.
        window_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(target)]);
        window_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(target),
                egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ],
        );
        assert_eq!(
            app.small_bar.entries.len(),
            2,
            "the drop appends after the existing entry"
        );
        assert_eq!(app.small_bar.entries[0].latex, "x^2");
        let expected = mt_tex::to_latex(&mt_tex::parse("ab").expect("parses")).value;
        assert_eq!(app.small_bar.entries[1].latex, expected);
        assert_eq!(
            app.editor.selection(),
            Some((0, 2)),
            "the carried selection keeps its exact range"
        );
        let saved = std::fs::read_to_string(&path).expect("the bar saved the entries");
        let lines: Vec<&str> = saved
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect();
        assert_eq!(lines, ["x^2", expected.as_str()]);
        std::fs::remove_file(&path).ok();
    }

    /// The toolbar palette button under `pos`: the narrowest Background widget one preview
    /// cell tall that contains the point. The row around the buttons is the same height.
    fn palette_button_rect(ctx: &egui::Context, pos: Pos2) -> Option<Rect> {
        ctx.viewport(|v| {
            v.this_pass
                .widgets
                .layers()
                .filter(|(layer, _)| layer.order == egui::Order::Background)
                .flat_map(|(_, widgets)| widgets)
                .map(|widget| widget.rect)
                .filter(|rect| rect.height() == PALETTE_BUTTON_CELL && rect.contains(pos))
                .min_by(|a, b| a.width().total_cmp(&b.width()))
        })
    }

    /// The label the category tab at `index` paints.
    fn category_tab_label(index: usize) -> String {
        palette_text::palette_short(category_palettes()[index].id)
    }

    /// Every palette button painted in the last frame, at the given display size.
    fn palette_buttons(ctx: &egui::Context, display: DisplaySize) -> Vec<Rect> {
        let height = scaled(PALETTE_BUTTON_CELL, display);
        ctx.viewport(|v| {
            v.this_pass
                .widgets
                .layers()
                .filter(|(layer, _)| layer.order == egui::Order::Background)
                .flat_map(|(_, widgets)| widgets)
                .map(|widget| widget.rect)
                // The wrapped rows register themselves full-width at the same height.
                // Buttons are far narrower than the 900 px window.
                .filter(|rect| rect.height() == height && rect.width() < 450.0)
                .collect()
        })
    }

    /// The spacing palette's button: the symbol row's second button, right of the relations one.
    fn spacing_palette_button(ctx: &egui::Context, display: DisplaySize) -> Rect {
        let mut buttons = palette_buttons(ctx, display);
        buttons.sort_by(|a, b| {
            (a.top(), a.left())
                .partial_cmp(&(b.top(), b.left()))
                .expect("layout coordinates compare")
        });
        let relations = buttons.first().expect("the relations button");
        *buttons
            .iter()
            .find(|rect| rect.top() == relations.top() && rect.left() > relations.left())
            .expect("the spacing button follows the relations button")
    }

    /// Every widget of exactly `size` on `order`'s layer.
    fn widgets_of_size(ctx: &egui::Context, size: egui::Vec2, order: egui::Order) -> Vec<Rect> {
        ctx.viewport(|v| {
            v.this_pass
                .widgets
                .layers()
                .filter(|(layer, _)| layer.order == order)
                .flat_map(|(_, widgets)| widgets)
                .map(|widget| widget.rect)
                .filter(|rect| rect.size() == size)
                .collect()
        })
    }

    /// The topmost, then leftmost widget of exactly `size` on `order`'s layer.
    fn first_widget(ctx: &egui::Context, size: egui::Vec2, order: egui::Order) -> Option<Rect> {
        widgets_of_size(ctx, size, order)
            .into_iter()
            .min_by(|a, b| {
                (a.top(), a.left())
                    .partial_cmp(&(b.top(), b.left()))
                    .expect("layout coordinates compare")
            })
    }

    /// The button the toolbar draws first: topmost, then leftmost.
    fn first_palette_button(ctx: &egui::Context, display: DisplaySize) -> Rect {
        palette_buttons(ctx, display)
            .into_iter()
            .min_by(|a, b| {
                (a.top(), a.left())
                    .partial_cmp(&(b.top(), b.left()))
                    .expect("layout coordinates compare")
            })
            .expect("工具栏画出面板按钮")
    }

    /// One frame of the whole window at `screen`, answering the shapes it painted.
    fn app_shapes(
        ctx: &egui::Context,
        app: &mut App,
        screen: egui::Vec2,
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let output = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        let shapes = output.shapes.clone();
        output.drop_without_applying_deltas();
        shapes
    }

    /// One frame of the whole window, answering the white canvas sheet under the toolbar.
    fn canvas_paper(ctx: &egui::Context, app: &mut App) -> Rect {
        let shapes = app_shapes(ctx, app, egui::vec2(900.0, 600.0));
        rect_with_fill(&shapes, MT_PAPER, 0.0).expect("画布的纸面")
    }

    fn settled_canvas(ctx: &egui::Context, app: &mut App) -> Rect {
        for _ in 0..4 {
            canvas_paper(ctx, app);
        }
        canvas_paper(ctx, app)
    }

    /// The rectangles of every text shape whose content matches `keep`, wherever they were
    /// painted in the frame.
    fn text_rects(
        shapes: &[egui::epaint::ClippedShape],
        keep: impl Fn(&str) -> bool,
    ) -> Vec<(String, Rect)> {
        fn collect(
            shape: &egui::epaint::Shape,
            keep: &dyn Fn(&str) -> bool,
            out: &mut Vec<(String, Rect)>,
        ) {
            match shape {
                egui::epaint::Shape::Text(text) if keep(text.galley.text()) => out.push((
                    text.galley.text().to_owned(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| collect(shape, keep, out))
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in shapes {
            collect(&clipped.shape, &keep, &mut out);
        }
        out
    }

    /// The ink rectangle of every one-character math-font text shape in the frame, in window
    /// points. Inks come from the bundled math face, the same face the previews draw with.
    fn math_glyph_inks(shapes: &[egui::epaint::ClippedShape]) -> Vec<Rect> {
        fn collect(
            shape: &egui::epaint::Shape,
            main: &ttf_parser::Face<'static>,
            out: &mut Vec<Rect>,
        ) {
            match shape {
                egui::epaint::Shape::Text(text) => {
                    let mut chars = text.galley.text().chars();
                    let (Some(ch), None) = (chars.next(), chars.next()) else {
                        return;
                    };
                    let Some(section) = text.galley.job.sections.first() else {
                        return;
                    };
                    if section.format.font_id.family != egui::FontFamily::Name(MATH_FAMILY.into()) {
                        return;
                    }
                    let Some(placed) = text.galley.rows.first() else {
                        return;
                    };
                    let Some(glyph) = placed.row.glyphs.first() else {
                        return;
                    };
                    let Some(bounds) = main
                        .glyph_index(ch)
                        .and_then(|glyph| main.glyph_bounding_box(glyph))
                    else {
                        return;
                    };
                    let size = f64::from(section.format.font_id.size);
                    let units = f64::from(main.units_per_em());
                    let top = f64::from(bounds.y_max) / units * size;
                    let bottom = f64::from(bounds.y_min) / units * size;
                    let baseline = f64::from(text.pos.y + placed.pos.y + glyph.pos.y);
                    let center = f64::from(
                        text.pos.x + placed.pos.x + glyph.pos.x + glyph.advance_width / 2.0,
                    );
                    out.push(Rect::from_min_max(
                        Pos2::new(center as f32 - 0.5, (baseline - top) as f32),
                        Pos2::new(center as f32 + 0.5, (baseline - bottom) as f32),
                    ));
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| collect(shape, main, out))
                }
                _ => {}
            }
        }
        let metrics = FaceMetrics::load();
        let mut out = Vec::new();
        for clipped in shapes {
            collect(&clipped.shape, metrics.faces().main(), &mut out);
        }
        out
    }

    #[test]
    fn the_symbol_row_previews_share_one_ink_height_and_center() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        let buttons = palette_buttons(&ctx, DisplaySize::Medium);
        let row_top = buttons
            .iter()
            .map(|rect| rect.top())
            .fold(f32::INFINITY, f32::min);
        let inks = math_glyph_inks(&shapes);
        let spacing = spacing_palette_button(&ctx, DisplaySize::Medium);
        let mut previews = 0;
        for button in buttons.iter().filter(|rect| rect.top() == row_top) {
            // The spacing button previews icons, which stand at their own ten-point target.
            if *button == spacing {
                continue;
            }
            let button_inks: Vec<Rect> = inks
                .iter()
                .copied()
                .filter(|ink| {
                    button.x_range().contains(ink.center().x)
                        && button
                            .y_range()
                            .expand(button.height() / 2.0)
                            .contains(ink.center().y)
                })
                .collect();
            for ink in button_inks {
                previews += 1;
                assert!(
                    (ink.height() - 14.0).abs() <= 1.5,
                    "符号预览的墨迹高应统一为 14 磅，实际 {}（按钮 {button:?}）",
                    ink.height()
                );
                assert!(
                    (ink.center().y - button.center().y).abs() <= 1.0,
                    "符号预览的墨迹中线应落在按钮中心，实际偏移 {}（按钮 {button:?}）",
                    ink.center().y - button.center().y
                );
            }
        }
        assert_eq!(previews, 18, "九个符号按钮各画两个字形预览");
    }

    #[test]
    fn a_wide_symbol_is_sized_by_the_cell_width() {
        let ink = PaletteInk {
            height: 0.25,
            center: 0.125,
            left: 0.0,
            width: 1.5,
        };
        let cell = Rect::from_min_size(Pos2::ZERO, egui::vec2(20.0, 28.0));
        let size = palette_symbol_size(&ink, cell, scaled(PALETTE_SYMBOL_INK, DisplaySize::Medium));
        let target = f64::from(scaled(PALETTE_SYMBOL_INK, DisplaySize::Medium));
        assert!(
            (size - f64::from(cell.width() - 2.0) / ink.width).abs() < 1e-9,
            "宽度受限时字号应由格宽决定，实际 {size}"
        );
        assert!(ink.height * size < target, "墨迹高应低于统一目标");
        assert!(
            ink.width * size <= f64::from(cell.width() - 2.0) + 1e-9,
            "墨迹宽不应超过格子"
        );
    }

    #[test]
    fn a_narrow_symbol_takes_the_ink_height_target() {
        let ink = PaletteInk {
            height: 0.75,
            center: 0.3,
            left: 0.0,
            width: 0.4,
        };
        let cell = Rect::from_min_size(Pos2::ZERO, egui::vec2(40.0, 28.0));
        let size = palette_symbol_size(&ink, cell, scaled(PALETTE_SYMBOL_INK, DisplaySize::Medium));
        let target = f64::from(scaled(PALETTE_SYMBOL_INK, DisplaySize::Medium));
        assert!(
            (ink.height * size - target).abs() < 1e-9,
            "宽度充足时墨迹高应等于统一目标，实际 {}",
            ink.height * size
        );
        assert!(ink.width * size < f64::from(cell.width() - 2.0));
    }

    #[test]
    fn the_template_row_previews_share_one_ink_height() {
        let metrics = FaceMetrics::load();
        let display = DisplaySize::Medium;
        let cell_height = scaled(PALETTE_BUTTON_CELL, display) - 2.0 * scaled(3.0, display);
        let target = f64::from(cell_height * PALETTE_TEMPLATE_INK);
        let mut row = Vec::new();
        for palette in palettes()
            .iter()
            .filter(|palette| palette.kind == PaletteKind::Templates)
        {
            let items: Vec<PaletteItem> = palette
                .columns
                .iter()
                .flat_map(|column| column.iter().copied())
                .take(2)
                .collect();
            let mut button = Vec::new();
            for item in items {
                let PaletteItem::Template(template) = item else {
                    panic!("模板行只放模板条目");
                };
                let width = template_button_cell_width(template, &metrics, display);
                let cell = Rect::from_min_size(Pos2::ZERO, egui::vec2(width, cell_height));
                let math = mt_core::Math::new(template.build().0);
                let size = fraction_preview_size(&math, &metrics, cell, PALETTE_TEMPLATE_INK);
                let boxes = layout(&math, &metrics, &LayoutStyle::display(size));
                button.push(boxes.height() + boxes.depth());
            }
            let min = button.iter().cloned().fold(f64::INFINITY, f64::min);
            let max = button.iter().cloned().fold(0.0, f64::max);
            assert!(
                max <= min * 1.2,
                "{} 按钮内两个模板预览的墨迹高相差过大：{button:?}",
                palette.id
            );
            assert!(
                (max - target).abs() <= 0.5,
                "{} 的模板预览没有达到目标墨迹高 {target}：{button:?}",
                palette.id
            );
            row.extend(button);
        }
        let min = row.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = row.iter().cloned().fold(0.0, f64::max);
        assert!(
            max <= min * 1.5,
            "模板行预览的墨迹高比超过 1.5 倍：最小 {min}，最大 {max}"
        );
    }

    #[test]
    fn a_palette_button_opens_its_grid_and_an_entry_inserts() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        assert!(!egui::Popup::is_any_open(&ctx));
        // A palette button shows two glyph cells, padded by 4 px on each side.
        let button = widget_rect(
            &ctx,
            egui::vec2(2.0 * PALETTE_BUTTON_CELL + 8.0, PALETTE_BUTTON_CELL),
            egui::Order::Background,
        )
        .expect("the symbol row's palette buttons");
        click(&ctx, &mut app, button.center());
        assert!(
            egui::Popup::is_any_open(&ctx),
            "clicking a palette button must open its grid"
        );
        // The popup measures itself on its first frame; the frame after lays the grid out.
        // Its cells are the same size as the category bar's, so the layer tells them apart.
        frame(&ctx, &mut app, vec![]);
        let cell = widget_rect(&ctx, PALETTE_CELL, egui::Order::Foreground)
            .expect("the open grid registers its cells");
        click(&ctx, &mut app, cell.center());
        let body = &app.editor.math().body;
        assert!(
            matches!(body, mt_core::Node::Row(row)
                if matches!(row.as_slice(), [mt_core::Node::Char(c)] if c.ch == '\u{2264}')),
            "the grid's first entry is the relations panel's ≤, and it lands in the equation: {body:?}"
        );
    }

    #[test]
    fn a_category_tab_switches_the_bar() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        let tab =
            label_center(&shapes, &category_tab_label(0)).expect("the tab strip paints its labels");
        click(&ctx, &mut app, tab);
        assert_eq!(app.category, 0, "the Algebra tab is the first category");
    }

    #[test]
    fn the_spacing_palette_preview_draws_icons_at_the_normal_width() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        assert!(
            text_rects(&shapes, |text| {
                text.ends_with(" space") || text == "alignment mark"
            })
            .is_empty(),
            "the spacing palette draws icons, not its entry names"
        );
        let spacing = spacing_palette_button(&ctx, DisplaySize::Medium);
        assert_eq!(
            spacing.size(),
            egui::vec2(2.0 * PALETTE_BUTTON_CELL + 8.0, PALETTE_BUTTON_CELL),
            "the spacing button keeps a symbol button's size"
        );
    }

    /// Press `key` once, as one frame of the toolbar.
    fn press(ctx: &egui::Context, app: &mut App, key: egui::Key, modifiers: egui::Modifiers) {
        frame(
            ctx,
            app,
            vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
        );
    }

    #[test]
    fn f8_then_enter_inserts_the_first_category_entry() {
        let ctx = headless_context();
        let mut app = headless_app();
        // The Algebra bar opens on its stacked fraction, whatever the default tab is.
        app.category = 0;
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F8, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let Some(mt_core::Node::Row(row)) = app.editor.math().node_at(&mt_core::Path::root())
        else {
            panic!("the equation root is a row");
        };
        assert!(
            matches!(row.as_slice(), [mt_core::Node::Frac(frac)] if frac.kind == mt_core::FracKind::Bar),
            "F8 then Enter inserts the Algebra bar once: {row:?}"
        );
    }

    #[test]
    fn f7_then_enter_inserts_the_first_small_bar_entry() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.small_bar.entries.push(small_bar::SmallBarEntry {
            latex: "x^2".to_owned(),
            math: mt_tex::parse("x^2").expect("parses"),
        });
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F7, egui::Modifiers::NONE);
        let shapes = frame(&ctx, &mut app, vec![]);
        assert_eq!(
            focus_rings(&shapes),
            1,
            "F7 puts the focus ring on the first Small bar entry"
        );
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let mut found = false;
        app.editor.math().body.walk(&mut |node| {
            found |= matches!(node, mt_core::Node::Char(ch) if ch.ch == 'x');
        });
        assert!(found, "Enter inserts the focused Small bar entry");
        assert!(
            !app.toolbar_has_focus,
            "inserting hands the keyboard back to the equation"
        );
    }

    #[test]
    fn f2_or_f5_then_enter_opens_the_first_symbol_palette() {
        for key in [egui::Key::F2, egui::Key::F5] {
            let ctx = headless_context();
            let mut app = headless_app();
            settle(&ctx, &mut app);
            press(&ctx, &mut app, key, egui::Modifiers::NONE);
            settle(&ctx, &mut app);
            press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
            settle(&ctx, &mut app);
            assert!(
                egui::Popup::is_any_open(&ctx),
                "Enter after {key:?} opens the first symbol palette"
            );
        }
    }

    #[test]
    fn enter_in_a_symbol_popup_inserts_its_focused_entry() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F2, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let body = &app.editor.math().body;
        assert!(
            matches!(body, mt_core::Node::Row(row)
                if matches!(row.as_slice(), [mt_core::Node::Char(c)] if c.ch == '\u{2264}')),
            "Enter in the relations popup inserts its first entry ≤: {body:?}"
        );
    }

    #[test]
    fn f6_then_enter_inserts_the_first_template_palette_entry() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F6, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let Some(mt_core::Node::Row(row)) = app.editor.math().node_at(&mt_core::Path::root())
        else {
            panic!("the equation root is a row");
        };
        assert!(
            matches!(
                row.as_slice(),
                [mt_core::Node::Fence(fence)]
                    if fence.open == mt_core::Delim::Paren
                        && fence.close == mt_core::Delim::Paren
            ),
            "F6 then Enter inserts the fences palette's first entry once: {row:?}"
        );
    }

    #[test]
    fn arrow_right_in_a_popup_moves_to_the_next_entry() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F2, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let body = &app.editor.math().body;
        assert!(
            matches!(body, mt_core::Node::Row(row)
                if matches!(row.as_slice(), [mt_core::Node::Char(c)] if c.ch == '\u{2265}')),
            "Right moves the popup focus from ≤ to ≥: {body:?}"
        );
    }

    #[test]
    fn escape_closes_the_popup_and_returns_focus_to_its_button() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F2, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        assert!(egui::Popup::is_any_open(&ctx));
        press(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        assert!(
            !egui::Popup::is_any_open(&ctx),
            "Esc closes the open palette"
        );
        assert!(
            app.toolbar_has_focus,
            "the first Esc hands the focus back to the palette button"
        );
        assert!(
            matches!(&app.editor.math().body, mt_core::Node::Row(row) if row.is_empty()),
            "closing the popup inserts nothing"
        );
        press(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        assert!(
            !app.toolbar_has_focus,
            "a second Esc hands the focus back to the equation"
        );
    }

    #[test]
    fn ctrl_f10_then_a_digit_focuses_that_category_tab() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F10, egui::Modifiers::COMMAND);
        press(&ctx, &mut app, egui::Key::Num3, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        assert_eq!(
            app.category, 2,
            "Ctrl+F10 then 3 focuses the third tab, Statistics"
        );
    }

    #[test]
    fn the_arrow_keys_move_between_category_tabs() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F10, egui::Modifiers::COMMAND);
        press(&ctx, &mut app, egui::Key::Num3, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        assert_eq!(
            app.category, 3,
            "Right moves from the third tab to Matrices"
        );
    }

    #[test]
    fn keyboard_focus_wears_a_ring_in_every_bar() {
        // A palette button.
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F2, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        assert_eq!(
            focus_rings(&shapes),
            1,
            "the focused palette button wears a ring"
        );

        // A category bar entry.
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F8, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        assert_eq!(
            focus_rings(&shapes),
            1,
            "the focused category entry wears a ring"
        );

        // A category tab.
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F10, egui::Modifiers::COMMAND);
        press(&ctx, &mut app, egui::Key::Num3, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        assert_eq!(
            focus_rings(&shapes),
            1,
            "the focused category tab wears a ring"
        );

        // A popup entry.
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F2, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        assert_eq!(
            focus_rings(&shapes),
            1,
            "the focused popup entry wears a ring"
        );
    }

    #[test]
    fn right_moves_from_one_palette_button_to_the_next() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F2, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let cell = first_widget(&ctx, PALETTE_CELL, egui::Order::Foreground)
            .expect("the spacing palette opens its grid");
        click(&ctx, &mut app, cell.center());
        assert!(
            matches!(
                &app.editor.math().body,
                mt_core::Node::Row(row) if row.iter().any(|node| matches!(node, mt_core::Node::Align))
            ),
            "Right moves from the relations button to the spacing palette's alignment mark"
        );
    }

    #[test]
    fn right_moves_along_the_category_bar() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.category = 0;
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F8, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let Some(mt_core::Node::Row(row)) = app.editor.math().node_at(&mt_core::Path::root())
        else {
            panic!("the equation root is a row");
        };
        assert!(
            matches!(row.as_slice(), [mt_core::Node::Frac(frac)] if frac.kind == mt_core::FracKind::Linear),
            "Right moves from the bar fraction to the inline fraction: {row:?}"
        );
    }

    #[test]
    fn down_moves_to_the_next_line_of_a_wrapped_popup() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F2, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let body = &app.editor.math().body;
        assert!(
            matches!(body, mt_core::Node::Row(row)
                if matches!(row.as_slice(), [mt_core::Node::Char(c)] if c.ch == '\u{2259}')),
            "Down moves from the first line's ≤ to the second line's ≙: {body:?}"
        );
    }

    #[test]
    fn the_toolbar_holds_the_keyboard_until_escape_gives_it_back() {
        let ctx = headless_context();
        let mut app = headless_app();
        for _ in 0..4 {
            app_frame(&ctx, &mut app, vec![]);
        }
        app.editor.insert_char('a');
        app.editor.insert_char('b');
        app_frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::F2,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        app_frame(&ctx, &mut app, vec![]);
        let before = app.editor.cursor().clone();
        app_frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::ArrowLeft,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(
            app.editor.cursor(),
            &before,
            "the arrow key stays in the toolbar while it holds the focus"
        );
        app_frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        app_frame(&ctx, &mut app, vec![egui::Event::Text("c".to_owned())]);
        let Some(mt_core::Node::Row(row)) = app.editor.math().node_at(&mt_core::Path::root())
        else {
            panic!("the equation root is a row");
        };
        assert!(
            matches!(row.as_slice(), [mt_core::Node::Char(a), mt_core::Node::Char(b), mt_core::Node::Char(c)]
                if a.ch == 'a' && b.ch == 'b' && c.ch == 'c'),
            "typing continues in the equation after Esc: {row:?}"
        );
    }

    #[test]
    fn typing_continues_after_a_keyboard_insert() {
        let ctx = headless_context();
        let mut app = headless_app();
        for _ in 0..4 {
            app_frame(&ctx, &mut app, vec![]);
        }
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        app_frame(&ctx, &mut app, vec![key(egui::Key::F2)]);
        app_frame(&ctx, &mut app, vec![key(egui::Key::Enter)]);
        app_frame(&ctx, &mut app, vec![key(egui::Key::Enter)]);
        app_frame(&ctx, &mut app, vec![egui::Event::Text("x".to_owned())]);
        let Some(mt_core::Node::Row(row)) = app.editor.math().node_at(&mt_core::Path::root())
        else {
            panic!("the equation root is a row");
        };
        assert!(
            matches!(row.as_slice(), [mt_core::Node::Char(a), mt_core::Node::Char(b)]
                if a.ch == '\u{2264}' && b.ch == 'x'),
            "the character after a keyboard insert lands in the equation: {row:?}"
        );
    }

    #[test]
    fn ctrl_f10_reaches_every_category_tab() {
        for (key, category) in [
            (egui::Key::Num1, 0),
            (egui::Key::Num2, 1),
            (egui::Key::Num3, 2),
            (egui::Key::Num4, 3),
            (egui::Key::Num5, 4),
            (egui::Key::Num6, 5),
            (egui::Key::Num7, 6),
        ] {
            let ctx = headless_context();
            let mut app = headless_app();
            settle(&ctx, &mut app);
            press(&ctx, &mut app, egui::Key::F10, egui::Modifiers::COMMAND);
            press(&ctx, &mut app, key, egui::Modifiers::NONE);
            settle(&ctx, &mut app);
            press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
            settle(&ctx, &mut app);
            assert_eq!(
                app.category, category,
                "Ctrl+F10 then {key:?} reaches its category"
            );
        }
    }

    #[test]
    fn left_at_the_start_of_a_row_stays_on_the_first_button() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F2, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        let body = &app.editor.math().body;
        assert!(
            matches!(body, mt_core::Node::Row(row)
                if matches!(row.as_slice(), [mt_core::Node::Char(c)] if c.ch == '\u{2264}')),
            "Left at the first button keeps the relations palette focused: {body:?}"
        );
    }

    #[test]
    fn space_does_not_activate_a_focused_toolbar_entry() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.category = 0;
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F8, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::Space, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        assert!(
            matches!(&app.editor.math().body, mt_core::Node::Row(row) if row.is_empty()),
            "Space is not a toolbar activation key"
        );
    }

    #[test]
    fn escape_on_a_mouse_opened_popup_leaves_the_keyboard_in_the_equation() {
        let ctx = headless_context();
        let mut app = headless_app();
        for _ in 0..4 {
            app_frame(&ctx, &mut app, vec![]);
        }
        let button = palette_buttons(&ctx, DisplaySize::default())
            .into_iter()
            .min_by(|a, b| {
                a.top()
                    .total_cmp(&b.top())
                    .then(a.left().total_cmp(&b.left()))
            })
            .expect("the symbol row's palette buttons");
        let at = button.center();
        app_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        app_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
        assert!(
            egui::Popup::is_any_open(&ctx),
            "the click opens the palette grid"
        );
        assert!(
            ctx.memory(|memory| memory.focused()).is_none(),
            "the pointer does not focus the palette button"
        );
        app_frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(
            !app.toolbar_has_focus,
            "closing a pointer-opened grid leaves the keyboard in the equation"
        );
        app_frame(&ctx, &mut app, vec![egui::Event::Text("x".to_owned())]);
        let body = &app.editor.math().body;
        assert!(
            matches!(body, mt_core::Node::Row(row)
                if matches!(row.as_slice(), [mt_core::Node::Char(c)] if c.ch == 'x')),
            "typing continues after a pointer-opened grid closes: {body:?}"
        );
    }

    #[test]
    fn a_hidden_bar_has_no_keyboard_target() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.show_symbol_row = false;
        app.show_category_bar = false;
        app.show_category_tabs = false;
        settle(&ctx, &mut app);
        press(&ctx, &mut app, egui::Key::F2, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        assert!(!app.toolbar_has_focus, "a hidden symbol row takes no focus");
        press(&ctx, &mut app, egui::Key::F8, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        assert!(
            !app.toolbar_has_focus,
            "a hidden category bar takes no focus"
        );
        press(&ctx, &mut app, egui::Key::F10, egui::Modifiers::COMMAND);
        press(&ctx, &mut app, egui::Key::Num3, egui::Modifiers::NONE);
        settle(&ctx, &mut app);
        assert!(!app.toolbar_has_focus, "hidden tabs take no focus");
    }

    #[test]
    fn the_whole_space_palette_button_opens_its_grid() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        let spacing = spacing_palette_button(&ctx, DisplaySize::Medium);
        // The button's own left padding, left of the first icon.
        let inside_left_edge = Pos2::new(spacing.left() + 2.0, spacing.center().y);
        assert!(!egui::Popup::is_any_open(&ctx));
        click(&ctx, &mut app, inside_left_edge);
        assert!(
            egui::Popup::is_any_open(&ctx),
            "a click left of the icons opens the spacing palette"
        );
        // The popup lays its grid out on the frame after it opens. Its entries draw icons,
        // and the six space and alignment entries keep the normal cell. The first entry is the
        // alignment mark, so inserting it proves this palette opened and not a neighbour.
        let shapes = frame(&ctx, &mut app, vec![]);
        assert!(
            text_rects(&shapes, |text| {
                text.ends_with(" space") || text == "alignment mark"
            })
            .is_empty(),
            "the grid draws icons, not its entry names"
        );
        assert!(
            widgets_of_size(&ctx, PALETTE_CELL, egui::Order::Foreground).len() >= 6,
            "the spacing and alignment entries keep the normal cell"
        );
        let cell = first_widget(&ctx, PALETTE_CELL, egui::Order::Foreground)
            .expect("the spacing palette lays out its grid");
        click(&ctx, &mut app, cell.center());
        assert!(
            matches!(
                &app.editor.math().body,
                mt_core::Node::Row(row) if row.iter().any(|node| matches!(node, mt_core::Node::Align))
            ),
            "the opened grid's first entry is the alignment mark"
        );
    }

    #[test]
    fn each_view_toggle_hides_only_its_own_block() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        assert_eq!(
            palette_buttons(&ctx, DisplaySize::Medium).len(),
            19,
            "两个面板行共 19 个按钮"
        );

        app.show_symbol_row = false;
        settle(&ctx, &mut app);
        assert_eq!(
            palette_buttons(&ctx, DisplaySize::Medium).len(),
            9,
            "隐藏符号面板行后只剩模板行"
        );
        let shapes = frame(&ctx, &mut app, vec![]);
        assert!(
            label_center(&shapes, &category_tab_label(0)).is_some(),
            "分类标签还在"
        );
        assert!(
            widget_rect(&ctx, PALETTE_CELL, egui::Order::Background).is_some(),
            "分类条还在"
        );

        app.show_symbol_row = true;
        app.show_template_row = false;
        settle(&ctx, &mut app);
        assert_eq!(
            palette_buttons(&ctx, DisplaySize::Medium).len(),
            10,
            "隐藏模板面板行后只剩符号行"
        );

        app.show_template_row = true;
        app.show_category_tabs = false;
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        assert!(
            label_center(&shapes, &category_tab_label(0)).is_none(),
            "分类标签隐藏"
        );
        assert!(
            widget_rect(&ctx, PALETTE_CELL, egui::Order::Background).is_some(),
            "分类条仍显示当前分类"
        );

        app.show_category_tabs = true;
        app.show_category_bar = false;
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        let tab = label_center(&shapes, &category_tab_label(0)).expect("分类标签还在");
        assert!(
            widget_rect(&ctx, PALETTE_CELL, egui::Order::Background).is_none(),
            "分类条隐藏"
        );
        click(&ctx, &mut app, tab);
        assert_eq!(app.category, 0, "分类条隐藏时分类标签仍能切换分类");
    }

    #[test]
    fn hiding_every_toolbar_block_leaves_no_widgets() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.show_symbol_row = false;
        app.show_template_row = false;
        app.show_category_tabs = false;
        app.show_category_bar = false;
        settle(&ctx, &mut app);
        assert!(palette_buttons(&ctx, DisplaySize::Medium).is_empty());
        let shapes = frame(&ctx, &mut app, vec![]);
        assert!(label_center(&shapes, &category_tab_label(0)).is_none());
        assert!(widget_rect(&ctx, PALETTE_CELL, egui::Order::Background).is_none());
    }

    #[test]
    fn hiding_the_toolbar_blocks_gives_their_height_to_the_canvas() {
        let ctx = headless_context();
        let mut app = headless_app();
        let full = settled_canvas(&ctx, &mut app);
        app.show_symbol_row = false;
        app.show_template_row = false;
        app.show_category_tabs = false;
        app.show_category_bar = false;
        let hidden = settled_canvas(&ctx, &mut app);
        assert!(
            hidden.top() < full.top(),
            "工具栏变矮后画布上移：{full:?} 到 {hidden:?}"
        );
        assert!(
            hidden.height() > full.height(),
            "画布拿到腾出的高度：{full:?} 到 {hidden:?}"
        );
    }

    #[test]
    fn a_larger_display_size_scales_the_toolbar_and_its_grids() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.display_size = DisplaySize::Large;
        settle(&ctx, &mut app);
        let button_height = scaled(PALETTE_BUTTON_CELL, DisplaySize::Large);
        let buttons = palette_buttons(&ctx, DisplaySize::Large);
        assert_eq!(buttons.len(), 19, "大档仍画出两个面板行的全部按钮");
        assert!(buttons.iter().all(|rect| rect.height() == button_height));
        let cell = palette_cell_size(DisplaySize::Large);
        let category_cell =
            first_widget(&ctx, cell, egui::Order::Background).expect("分类条格子用大档");
        assert!(category_cell.right() <= 900.0, "分类条格子没有超出窗口");

        let button = first_palette_button(&ctx, DisplaySize::Large);
        click(&ctx, &mut app, button.center());
        assert!(egui::Popup::is_any_open(&ctx), "大档下面板按钮仍能打开网格");
        frame(&ctx, &mut app, vec![]);
        let grid_cell =
            first_widget(&ctx, cell, egui::Order::Foreground).expect("弹窗网格格子用大档");
        click(&ctx, &mut app, grid_cell.center());
        let body = &app.editor.math().body;
        assert!(
            matches!(body, mt_core::Node::Row(row)
                if matches!(row.as_slice(), [mt_core::Node::Char(c)] if c.ch == '\u{2264}')),
            "大档下网格条目仍可点入：{body:?}"
        );
    }

    #[test]
    fn the_large_size_fits_the_default_window() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.display_size = DisplaySize::Large;
        let screen = egui::vec2(900.0, 560.0);
        let screen_rect = Rect::from_min_size(Pos2::ZERO, screen);
        for _ in 0..4 {
            app_shapes(&ctx, &mut app, screen);
        }
        app_shapes(&ctx, &mut app, screen);
        let buttons = palette_buttons(&ctx, DisplaySize::Large);
        assert_eq!(buttons.len(), 19);
        assert!(
            buttons.iter().all(|rect| screen_rect.contains_rect(*rect)),
            "大档下面板按钮完整落在默认窗口内"
        );
        let cell = palette_cell_size(DisplaySize::Large);
        let cells = widgets_of_size(&ctx, cell, egui::Order::Background);
        assert!(!cells.is_empty(), "分类条画出了格子");
        assert!(
            cells.iter().all(|rect| screen_rect.contains_rect(*rect)),
            "大档下分类条格子完整落在默认窗口内"
        );
    }

    #[test]
    fn the_face_table_names_every_face() {
        for (font, name) in FACE_CHOICES {
            assert_eq!(face_name(font), t!(name), "{font:?} 的名称");
        }
        assert_eq!(face_name(Font::DoubleStruck), "双线体");
        assert_eq!(face_name(Font::Fraktur), "哥特体");
        assert_eq!(face_name(Font::BoldScript), "花体粗体");
        assert_eq!(face_name(Font::Monospace), "等宽");
        assert_eq!(face_name(Font::SansSerifBoldItalic), "无衬线粗斜体");
    }

    #[test]
    fn the_other_style_page_records_the_chosen_face() {
        let mut app = headless_app();
        app.editor.insert_char('R');
        app.editor.select_to(Cursor::start());
        assert!(apply_font_choice(&mut app.editor, Font::DoubleStruck));
        assert_eq!(current_font(&app.editor), Font::DoubleStruck);
    }

    #[test]
    fn a_style_slot_takes_the_chosen_face() {
        let mut app = headless_app();
        app.set_slot_font(7, Font::DoubleStruck);
        app.apply_style_item(StyleItem::User1);
        app.editor.insert_char('R');
        assert_eq!(app.style.fonts.user1, Font::DoubleStruck);
        assert_eq!(
            app.style.fonts.resolve_ref(StyleRef::User1),
            Font::DoubleStruck
        );
    }

    #[test]
    fn the_style_slots_offer_only_faces_a_preset_can_name() {
        let offered: Vec<Font> = FACE_CHOICES
            .into_iter()
            .map(|(font, _)| font)
            .filter(|font| slot_face(*font))
            .collect();
        assert!(offered.contains(&Font::DoubleStruck));
        assert!(offered.contains(&Font::Fraktur));
        assert!(!offered.contains(&Font::Fences));
        assert!(!offered.contains(&Font::EuclidExtra));
        for font in offered {
            assert_eq!(
                mt_style_preset::font_of_name(mt_style_preset::font_name(font)),
                Some(font),
                "{font:?} 不能由预置命名"
            );
        }
    }

    #[test]
    fn the_other_style_page_shows_every_face_inside_the_window() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.define = Some(DefineTab::OtherStyle);
        dialog_frame(&ctx, &mut app);
        let shapes = dialog_frame(&ctx, &mut app);
        for (_, name) in FACE_CHOICES {
            let name = t!(name);
            let center = label_center(&shapes, name).unwrap_or_else(|| panic!("{name} 没有画出来"));
            assert!(
                center.x >= 0.0 && center.x <= 900.0 && center.y >= 0.0 && center.y <= 600.0,
                "{name} 落在窗口外：{center:?}"
            );
        }
    }

    /// Open the miscellaneous symbol panel and answer the frame that paints its grid.
    fn open_misc_palette(ctx: &egui::Context, app: &mut App) -> Vec<egui::epaint::ClippedShape> {
        settle(ctx, app);
        let shapes = frame(ctx, app, vec![]);
        let preview = text_rects(&shapes, |text| text == "\u{2118}")
            .first()
            .map(|(_, rect)| rect.center())
            .expect("the misc button previews ℘");
        let button = palette_button_rect(ctx, preview).expect("the preview sits in its button");
        click(ctx, app, button.center());
        assert!(
            egui::Popup::is_any_open(ctx),
            "the misc button opens its grid"
        );
        frame(ctx, app, vec![])
    }

    #[test]
    fn the_misc_palette_grid_draws_the_styled_letters() {
        let ctx = headless_context();
        let mut app = headless_app();
        let shapes = open_misc_palette(&ctx, &mut app);
        for glyph in [
            '\u{211D}', '\u{2124}', '\u{2102}', '\u{211A}', '\u{2115}', '\u{2111}', '\u{211C}',
        ] {
            let expected = glyph.to_string();
            assert!(
                !text_rects(&shapes, |text| text == expected.as_str()).is_empty(),
                "弹窗格子画出 {expected}"
            );
        }
        assert!(
            text_rects(&shapes, |text| text == "R").is_empty(),
            "双线体与哥特体的 R 不画成普通字母"
        );
    }

    #[test]
    fn the_popup_symbol_previews_use_one_ink_height() {
        let ctx = headless_context();
        let mut app = headless_app();
        open_misc_palette(&ctx, &mut app);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = frame(&ctx, &mut app, vec![]);
        }
        let cells = widgets_of_size(&ctx, PALETTE_CELL, egui::Order::Foreground);
        assert!(!cells.is_empty(), "the misc grid registers its cells");
        let inks = math_glyph_inks(&shapes);
        let mut checked = 0;
        for ink in inks {
            let Some(cell) = cells.iter().find(|cell| cell.contains(ink.center())) else {
                continue;
            };
            checked += 1;
            assert!(
                (ink.height() - 12.0).abs() <= 1.5,
                "弹窗符号预览的墨迹高应统一为 12 磅，实际 {}（格子 {cell:?}）",
                ink.height()
            );
            assert!(
                (ink.center().y - cell.center().y).abs() <= 1.0,
                "弹窗符号预览的墨迹中线应落在格子中心，实际偏移 {}",
                ink.center().y - cell.center().y
            );
        }
        assert!(checked >= 30, "杂项弹窗画出全部符号条目，实际 {checked}");
    }

    #[test]
    fn the_misc_palette_entry_inserts_the_letter_in_its_face() {
        let ctx = headless_context();
        let mut app = headless_app();
        let shapes = open_misc_palette(&ctx, &mut app);
        let cell = text_rects(&shapes, |text| text == "\u{211D}")
            .first()
            .map(|(_, rect)| rect.center())
            .expect("the grid draws the blackboard-bold R");
        click(&ctx, &mut app, cell);
        let body = &app.editor.math().body;
        assert!(
            matches!(body, mt_core::Node::Row(row)
                if matches!(row.as_slice(), [mt_core::Node::Char(c)]
                    if c.ch == 'R' && c.class == Class::Ord && c.font == Font::DoubleStruck)),
            "面板插入字母加字面：{body:?}"
        );
    }

    #[test]
    fn a_double_click_on_the_canvas_selects_the_slot_under_the_pointer() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(mt_tex::parse("ab").expect("parses"));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let (boxes, anchors) = app.geometry();
        let plot = canvas_plot(canvas, app.show_ruler);
        let origin = canvas_origin(plot, boxes.height() as f32);
        let root = anchors
            .iter()
            .find(|anchor| anchor.path == mt_core::Path::root())
            .expect("the root row is anchored");
        let pos = Pos2::new(
            origin.x + (root.origin.0 + root.offsets[1]) as f32,
            origin.y + root.origin.1 as f32,
        );

        double_click(&ctx, &mut app, pos);
        assert_eq!(
            app.editor.selection(),
            Some((0, 2)),
            "the double click selects the whole slot"
        );
    }

    /// A wheel notch of `delta` screen points, arriving while `modifiers` are held.
    fn wheel(delta: egui::Vec2, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta,
            phase: egui::TouchPhase::Move,
            modifiers,
        }
    }

    /// Run one canvas frame with the pointer resting on `canvas` and `notches` wheel notches of
    /// `delta` arriving while `modifiers` are held. Answers the shapes it painted.
    fn wheel_over(
        ctx: &egui::Context,
        app: &mut App,
        canvas: Rect,
        delta: egui::Vec2,
        modifiers: egui::Modifiers,
        notches: usize,
    ) -> Vec<egui::epaint::ClippedShape> {
        let mut events = vec![
            egui::Event::ModifiersChanged(modifiers),
            egui::Event::PointerMoved(canvas.center()),
        ];
        events.extend(std::iter::repeat_n(wheel(delta, modifiers), notches));
        window_frame(ctx, app, events).0
    }

    /// Turn `notches` notches of the wheel down over `canvas`, five points each. With `alt` the
    /// travel goes sideways. Answers the shapes the frame painted.
    fn wheel_down(
        ctx: &egui::Context,
        app: &mut App,
        canvas: Rect,
        alt: bool,
        notches: usize,
    ) -> Vec<egui::epaint::ClippedShape> {
        let modifiers = if alt {
            egui::Modifiers::ALT
        } else {
            egui::Modifiers::NONE
        };
        wheel_over(ctx, app, canvas, egui::vec2(0.0, -5.0), modifiers, notches)
    }

    /// The primary button pressed or released at `pos`.
    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    /// Two clicks at `pos`, close enough in time for egui to read as one double click.
    fn double_click(ctx: &egui::Context, app: &mut App, pos: Pos2) {
        // The clock starts well past any earlier frame, whose time egui predicted, so that it
        // never runs backwards.
        for (time, pressed) in [
            (100.0, true),
            (100.05, false),
            (100.1, true),
            (100.15, false),
        ] {
            let mut events = Vec::new();
            if pressed {
                events.push(egui::Event::PointerMoved(pos));
            }
            events.push(button(pos, pressed));
            window_frame_at(ctx, app, events, Some(time));
        }
    }

    /// The glyphs of a scrolled [`tall_equation`] that lie whole inside `plot`, top row first.
    /// That equation has one glyph to a row.
    fn visible_rows(shapes: &[egui::epaint::ClippedShape], plot: Rect) -> Vec<Rect> {
        let mut rows: Vec<Rect> = glyph_images(shapes, plot)
            .into_iter()
            .map(|(rect, _)| rect)
            .filter(|rect| plot.contains_rect(*rect))
            .collect();
        rows.sort_by(|a, b| a.top().total_cmp(&b.top()));
        rows
    }

    /// The cell of a scrolled [`tall_equation`] drawn with its baseline just under `glyph`. The
    /// anchors say where each cell sits from `origin`, the corner the equation was drawn at.
    fn cell_under(glyph: Rect, anchors: &[RowAnchor], origin: Pos2, cells: usize) -> mt_core::Path {
        (0..cells)
            .map(|cell| mt_core::Path::root().child(0).child(cell))
            .find(|path| {
                anchors.iter().any(|anchor| {
                    anchor.path == *path
                        && ((origin.y + anchor.origin.1 as f32) - glyph.bottom()).abs() < 4.0
                })
            })
            .unwrap_or_else(|| panic!("no cell is drawn with its baseline under {glyph:?}"))
    }

    /// A matrix of `rows` single-variable rows. Sixty of them stand more than twice the test
    /// canvas's height.
    fn tall_equation(rows: usize) -> mt_core::Math {
        mt_tex::parse(&tall_latex(rows)).expect("parses")
    }

    /// The LaTeX of [`tall_equation`].
    fn tall_latex(rows: usize) -> String {
        let rows = std::iter::repeat_n("x".to_owned(), rows)
            .collect::<Vec<_>>()
            .join(" \\\\ ");
        format!("\\begin{{matrix}} {rows} \\end{{matrix}}")
    }

    /// A sum of `terms` variables. Ninety of them run past the test canvas's width.
    fn wide_equation(terms: usize) -> mt_core::Math {
        let mut latex = "+x".repeat(terms);
        latex.remove(0);
        mt_tex::parse(&latex).expect("parses")
    }

    /// Sixty rows that each trail forty double quads past the canvas's width: taller and wider
    /// than the canvas, with a glyph and spaces to a row.
    fn big_equation() -> mt_core::Math {
        let row = format!("x{}", "\\qquad".repeat(40));
        let rows = std::iter::repeat_n(row, 60)
            .collect::<Vec<_>>()
            .join(" \\\\ ");
        mt_tex::parse(&format!("\\begin{{matrix}} {rows} \\end{{matrix}}")).expect("parses")
    }

    /// Every numbered label in the ruler band along the top of `canvas`: the layout points it
    /// names and the rect it was painted in.
    fn ruler_labels(shapes: &[egui::epaint::ClippedShape], canvas: Rect) -> Vec<(f32, Rect)> {
        let bottom = canvas.top() + RULER_HEIGHT;
        text_rects(shapes, |text| text.parse::<f32>().is_ok())
            .into_iter()
            .map(|(text, rect)| (text.parse::<f32>().expect("a number"), rect))
            .filter(|(_, rect)| (canvas.top()..bottom).contains(&rect.top()))
            .collect()
    }

    /// Every glyph image the frame painted inside `canvas`, each with the top of the clip rect
    /// around it. The canvas draws formula glyphs as textured meshes, not as text.
    fn glyph_images(shapes: &[egui::epaint::ClippedShape], canvas: Rect) -> Vec<(Rect, f32)> {
        fn collect(
            shape: &egui::epaint::Shape,
            clip_top: f32,
            canvas: Rect,
            out: &mut Vec<(Rect, f32)>,
        ) {
            match shape {
                egui::epaint::Shape::Mesh(mesh) => {
                    let rect = mesh.calc_bounds();
                    if canvas.intersects(rect) {
                        out.push((rect, clip_top));
                    }
                }
                egui::epaint::Shape::Vec(shapes) => shapes
                    .iter()
                    .for_each(|shape| collect(shape, clip_top, canvas, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in shapes {
            collect(&clipped.shape, clipped.clip_rect.top(), canvas, &mut out);
        }
        out
    }

    #[test]
    fn canvas_content_adds_the_margin_on_every_side() {
        let sheet = LayoutBox::hbox(Vec::new(), 100.0, 30.0, 10.0);
        assert_eq!(
            canvas_content(&sheet),
            egui::vec2(124.0, 64.0),
            "宽 100 加两侧边距 24 得 124，高 30 加深 10 加边距 24 得 64"
        );
        let empty = LayoutBox::hbox(Vec::new(), 0.0, 0.0, 0.0);
        assert_eq!(
            canvas_content(&empty),
            egui::vec2(24.0, 24.0),
            "空盒子也占一圈边距"
        );
    }

    #[test]
    fn clamp_scroll_keeps_each_axis_to_what_the_content_overflows() {
        let content = egui::vec2(300.0, 100.0);
        let viewport = egui::vec2(120.0, 30.0);
        // Part way along: the offset is kept as it is.
        assert_eq!(
            clamp_scroll(egui::vec2(40.0, 20.0), content, viewport),
            egui::vec2(40.0, 20.0),
            "没到头的偏移原样保留"
        );
        // Past the end: each axis stops where the content's far edge meets the viewport's.
        assert_eq!(
            clamp_scroll(egui::vec2(1000.0, 90.0), content, viewport),
            egui::vec2(180.0, 70.0),
            "两个方向各自停在内容边缘"
        );
        // Before the start: no blank sheet above or left of the equation.
        assert_eq!(
            clamp_scroll(egui::vec2(-4.0, -30.0), content, viewport),
            egui::vec2(0.0, 0.0),
            "起点之前不留空白"
        );
        // A viewport the content fits on one axis only: that axis has nothing to travel.
        assert_eq!(
            clamp_scroll(egui::vec2(50.0, 50.0), content, egui::vec2(300.0, 30.0)),
            egui::vec2(0.0, 50.0),
            "放得下的方向上为零，另一个方向照旧"
        );
    }

    #[test]
    fn the_wheel_scrolls_a_tall_equation_down_and_stops_at_its_bottom() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(tall_equation(60));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let plot = canvas_plot(canvas, app.show_ruler);
        let (boxes, _) = app.geometry();
        let content = canvas_content(&boxes).y;
        assert!(
            content > 2.0 * plot.height(),
            "公式高 {content}，应超过绘图区两倍 {}",
            plot.height()
        );
        let travel = content - plot.height();

        // Eight notches take the sheet forty points down, four back up bring it twenty home.
        wheel_down(&ctx, &mut app, canvas, false, 8);
        assert_eq!(app.canvas_scroll.y, 40.0, "向下滚八格，每格五点");
        wheel_over(
            &ctx,
            &mut app,
            canvas,
            egui::vec2(0.0, 5.0),
            Default::default(),
            4,
        );
        assert_eq!(app.canvas_scroll.y, 20.0, "向上滚四格回到二十点处");

        wheel_down(&ctx, &mut app, canvas, false, 2000);
        assert!(
            (app.canvas_scroll.y - travel).abs() < 1e-3,
            "滚到底后偏移 {} 应停在 {travel}",
            app.canvas_scroll.y
        );
        assert_eq!(app.canvas_scroll.x, 0.0, "纵向滚动不带动横向偏移");
    }

    #[test]
    fn the_wheel_does_not_scroll_past_the_top_of_a_tall_equation() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(tall_equation(60));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        wheel_over(
            &ctx,
            &mut app,
            canvas,
            egui::vec2(0.0, 5.0),
            Default::default(),
            8,
        );
        assert_eq!(
            app.canvas_scroll,
            egui::Vec2::ZERO,
            "公式顶边已在画布顶上，向上滚不留空白"
        );
    }

    #[test]
    fn the_wheel_leaves_an_equation_that_fits_alone() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(mt_tex::parse("ab+cd").expect("parses"));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let (boxes, _) = app.geometry();
        let content = canvas_content(&boxes);
        let plot = canvas_plot(canvas, app.show_ruler);
        assert!(
            content.x < plot.width() && content.y < plot.height(),
            "公式 {content:?} 应在两个方向上都放得进绘图区 {:?}",
            plot.size()
        );

        for (delta, modifiers) in [
            (egui::vec2(0.0, -5.0), egui::Modifiers::NONE),
            (egui::vec2(0.0, 5.0), egui::Modifiers::NONE),
            (egui::vec2(0.0, -5.0), egui::Modifiers::ALT),
        ] {
            wheel_over(&ctx, &mut app, canvas, delta, modifiers, 8);
            assert_eq!(
                app.canvas_scroll,
                egui::Vec2::ZERO,
                "内容放得下时 {delta:?} 与 {modifiers:?} 不改变偏移"
            );
        }
    }

    #[test]
    fn alt_wheel_scrolls_a_wide_equation_to_its_right_edge() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(wide_equation(90));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let plot = canvas_plot(canvas, app.show_ruler);
        let (boxes, _) = app.geometry();
        let content = canvas_content(&boxes).x;
        assert!(
            content > plot.width(),
            "公式宽 {content} 应超过绘图区 {}",
            plot.width()
        );
        let travel = content - plot.width();

        // The equation is not tall, so the plain wheel has nowhere to take it.
        wheel_down(&ctx, &mut app, canvas, false, 8);
        assert_eq!(
            app.canvas_scroll,
            egui::Vec2::ZERO,
            "公式不高，普通滚轮不滚动"
        );

        wheel_down(&ctx, &mut app, canvas, true, 6);
        assert_eq!(
            app.canvas_scroll.x, 30.0,
            "Alt+滚轮向下六格，横向偏移三十点"
        );
        assert_eq!(app.canvas_scroll.y, 0.0, "Alt+滚轮把滚轮整个转到横向");
        wheel_over(
            &ctx,
            &mut app,
            canvas,
            egui::vec2(0.0, 5.0),
            egui::Modifiers::ALT,
            2,
        );
        assert_eq!(
            app.canvas_scroll.x, 20.0,
            "Alt+滚轮向上两格，回到左侧二十点处"
        );

        wheel_down(&ctx, &mut app, canvas, true, 2000);
        assert!(
            (app.canvas_scroll.x - travel).abs() < 1e-3,
            "滚到右缘后偏移 {} 应停在 {travel}",
            app.canvas_scroll.x
        );
    }

    #[test]
    fn a_notch_keeps_going_sideways_after_alt_is_let_go() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(big_equation());
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        // One notch of a notched wheel, taken sideways because Alt is held as it arrives.
        // egui lets a notch like this out over several frames.
        window_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::ModifiersChanged(egui::Modifiers::ALT),
                egui::Event::PointerMoved(canvas.center()),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, -1.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::ALT,
                },
            ],
        );
        let partway = app.canvas_scroll.x;
        assert!(
            partway > 0.0,
            "Alt+滚轮的一格先滚出一部分：{:?}",
            app.canvas_scroll
        );

        // Alt is let go while most of the notch is still to come out.
        window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)],
        );
        for _ in 0..30 {
            window_frame(&ctx, &mut app, Vec::new());
        }
        assert!(
            app.canvas_scroll.x > partway,
            "其余增量在后面的帧里继续到达：{:?}",
            app.canvas_scroll
        );
        assert_eq!(
            app.canvas_scroll.y, 0.0,
            "松开 Alt 后这一格的余下增量仍走横向"
        );
    }

    #[test]
    fn the_wheel_scrolls_the_canvas_only_while_the_pointer_rests_on_it() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(tall_equation(60));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let toolbar = Pos2::new(canvas.left() + 4.0, 4.0);
        let mut events = vec![egui::Event::PointerMoved(toolbar)];
        events.extend(std::iter::repeat_n(
            wheel(egui::vec2(0.0, -5.0), Default::default()),
            8,
        ));
        window_frame(&ctx, &mut app, events);
        assert_eq!(
            app.canvas_scroll,
            egui::Vec2::ZERO,
            "指针在工具栏上时画布不滚动"
        );
    }

    #[test]
    fn the_ruler_travels_with_a_sideways_scrolled_equation() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(wide_equation(90));
        let (plain, canvas) = window_frame(&ctx, &mut app, Vec::new());
        // The ruler counts layout points from the formula's left edge, the zoom's screen points
        // to one. A label sits two points right of its tick.
        let left = canvas.left() + CANVAS_MARGIN;
        let zoom = app.zoom;
        let plain_labels = ruler_labels(&plain, canvas);
        assert!(plain_labels.len() > 3, "标尺标出刻度：{plain_labels:?}");
        for (value, rect) in &plain_labels {
            assert!(
                (rect.left() - (left + value * zoom + 2.0)).abs() < 0.5,
                "未滚动时标签 {value} 应在公式左缘起 {value} 点处，实际 {}",
                rect.left()
            );
        }

        let scrolled = wheel_down(&ctx, &mut app, canvas, true, 3);
        let scroll = app.canvas_scroll.x;
        assert_eq!(scroll, 15.0, "Alt+滚轮向下三格，滚过 15 点");
        let scrolled_labels = ruler_labels(&scrolled, canvas);
        assert!(!scrolled_labels.is_empty(), "滚动后标尺仍有刻度");
        for (value, rect) in &scrolled_labels {
            assert!(
                (rect.left() - (left + value * zoom - scroll + 2.0)).abs() < 0.5,
                "滚动 {scroll} 点后标签 {value} 仍应指向公式左缘起 {value} 点处，实际 {}",
                rect.left()
            );
        }
    }

    #[test]
    fn the_ruler_leaves_out_a_label_that_would_run_off_the_canvas() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(wide_equation(90));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        // Scroll until the label naming 500 layout points starts about ten points short of the
        // canvas's right edge, in whole notches.
        let wanted = canvas.left() + CANVAS_MARGIN + 500.0 * app.zoom - (canvas.right() - 10.0);
        let notches = (wanted / 5.0).round() as usize;
        let scrolled = wheel_down(&ctx, &mut app, canvas, true, notches);
        assert_eq!(app.canvas_scroll.x, 5.0 * notches as f32, "滚到预定位置");
        let labels = ruler_labels(&scrolled, canvas);
        // What is left of the canvas is narrower than a label, so the rule, not a glyph's width,
        // decides that this one does not fit.
        let start = canvas.left() + CANVAS_MARGIN + 500.0 * app.zoom - app.canvas_scroll.x + 2.0;
        let room = canvas.right() - start;
        assert!(
            room > 0.0 && room < 15.0,
            "标签 500 的文字应在画布右缘前约 10 点处开始，实际余 {room} 点"
        );
        let neighbour = labels
            .iter()
            .find(|(value, _)| *value == 450.0)
            .expect("450 处的标签完整画出");
        assert!(
            neighbour.1.width() > room,
            "标签比余下的 {room} 点宽，放不下：{}",
            neighbour.1.width()
        );
        assert!(
            labels
                .iter()
                .all(|(_, rect)| rect.right() <= canvas.right()),
            "标签不出画布右缘 {}：{labels:?}",
            canvas.right()
        );
        assert!(
            !labels.iter().any(|(value, _)| *value == 500.0),
            "放不下的 500 不画，免得截成更短的数：{labels:?}"
        );
    }

    #[test]
    fn an_opened_equation_starts_from_its_top_left_corner() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(tall_equation(60));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        wheel_down(&ctx, &mut app, canvas, false, 2000);
        assert!(app.canvas_scroll.y > 0.0, "先滚到底");

        let path = std::env::temp_dir().join(format!(
            "mathtype-rs-open-scroll-{}.tex",
            std::process::id()
        ));
        std::fs::write(&path, tall_latex(60)).expect("write the equation");
        app.open(path.clone());
        assert!(!refused(&app), "打开成功：{:?}", app.message);
        std::fs::remove_file(&path).ok();
        assert_eq!(app.canvas_scroll, Vec2::ZERO, "打开的公式从左上角看起");

        // The equation is still tall enough to scroll, so the zero is where opening put it,
        // not where a shorter equation would have forced it.
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let (boxes, _) = app.geometry();
        assert!(
            canvas_content(&boxes).y > canvas_plot(canvas, app.show_ruler).height(),
            "打开的公式仍然高过绘图区"
        );
        assert_eq!(app.canvas_scroll, Vec2::ZERO, "下一帧仍停在左上角");
    }

    #[test]
    fn zooming_out_keeps_the_scroll_inside_the_smaller_equation() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(tall_equation(60));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let plot = canvas_plot(canvas, app.show_ruler);
        let (boxes, _) = app.geometry();
        let travel = canvas_content(&boxes).y - plot.height();
        wheel_down(&ctx, &mut app, canvas, false, 2000);
        assert!((app.canvas_scroll.y - travel).abs() < 1e-3, "先滚到底");

        app.set_zoom(0.25);
        window_frame(&ctx, &mut app, Vec::new());
        let (boxes, _) = app.geometry();
        let remaining = (canvas_content(&boxes).y - plot.height()).max(0.0);
        assert!(
            remaining < travel,
            "缩小后可滚距离 {remaining} 应小于原来的 {travel}"
        );
        assert!(
            (app.canvas_scroll.y - remaining).abs() < 1e-3,
            "缩放后偏移 {} 应按新内容夹到 {remaining}",
            app.canvas_scroll.y
        );
    }

    #[test]
    fn a_click_after_scrolling_lands_the_caret_on_the_glyph_under_the_pointer() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(tall_equation(60));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let plot = canvas_plot(canvas, app.show_ruler);
        let shapes = wheel_down(&ctx, &mut app, canvas, false, 2000);
        assert!(app.canvas_scroll.y > 0.0, "公式已滚离原位");

        let ink = glyph_images(&shapes, canvas)
            .into_iter()
            .map(|(rect, _)| rect)
            .find(|rect| plot.contains(rect.center()))
            .expect("绘图区里画着公式的字形");
        for pressed in [true, false] {
            window_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(ink.center()),
                    egui::Event::PointerButton {
                        pos: ink.center(),
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        let (boxes, anchors) = app.geometry();
        let origin = canvas_origin(plot, boxes.height() as f32) - app.canvas_scroll;
        let row = anchors
            .iter()
            .find(|anchor| anchor.path == app.editor.cursor().path)
            .expect("光标落在排版过的行上");
        let baseline = origin.y + row.origin.1 as f32;
        assert!(
            (baseline - ink.bottom()).abs() < 4.0,
            "光标所在行的基线 {baseline} 应落在点中的字形 {} 下面",
            ink.bottom()
        );
    }

    #[test]
    fn scrolled_ink_is_clipped_to_the_area_under_the_ruler() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(tall_equation(60));
        let (plain, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let plot = canvas_plot(canvas, app.show_ruler);
        // Carry the top row half under the ruler: scroll by the margin it starts at and half its
        // height, in whole notches.
        let first = glyph_images(&plain, canvas)
            .into_iter()
            .map(|(rect, _)| rect)
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .expect("画布上画着公式的字形");
        let under = first.top() - plot.top() + first.height() / 2.0;
        let shapes = wheel_down(
            &ctx,
            &mut app,
            canvas,
            false,
            (under / 5.0).round() as usize,
        );
        let glyphs = glyph_images(&shapes, canvas);
        assert!(
            glyphs
                .iter()
                .any(|(rect, _)| rect.top() < plot.top() && rect.bottom() > plot.top()),
            "顶上一行有一半滚到标尺下面：{glyphs:?}"
        );
        assert!(
            glyphs.iter().all(|(_, top)| *top >= plot.top() - 1e-3),
            "滚动后字形的裁剪上沿 {glyphs:?} 不应高过绘图区顶边 {}",
            plot.top()
        );
    }

    #[test]
    fn a_drag_after_scrolling_selects_from_the_row_pressed_to_the_row_reached() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(tall_equation(60));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let plot = canvas_plot(canvas, app.show_ruler);
        let shapes = wheel_down(&ctx, &mut app, canvas, false, 20);
        assert!(app.canvas_scroll.y > 0.0, "公式已滚离原位");
        let rows = visible_rows(&shapes, plot);
        assert!(rows.len() > 4, "绘图区里应有五行以上完整可见：{rows:?}");
        let (pressed, reached) = (rows[1], rows[4]);
        // Press just inside the glyph's left edge, where the caret ahead of the glyph is the
        // nearest one.
        let press = Pos2::new(pressed.left() + 1.0, pressed.center().y);
        window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(press), button(press, true)],
        );
        // egui calls it a drag once the pointer is more than six points from the press, so eight
        // points down starts it while the nearest caret is still in the pressed row: the press
        // lands there, not where the pointer arrives later.
        let held = Pos2::new(press.x, press.y + 8.0);
        window_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(held)]);
        assert_eq!(app.editor.selection(), None, "按下只放下光标");
        window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(reached.center())],
        );
        let (boxes, anchors) = app.geometry();
        let origin = canvas_origin(plot, boxes.height() as f32) - app.canvas_scroll;
        let pressed_cell = cell_under(pressed, &anchors, origin, 60);
        let reached_cell = cell_under(reached, &anchors, origin, 60);
        assert_ne!(pressed_cell, reached_cell, "按下与到达隔着几行");
        assert_eq!(
            app.editor.cursor().path,
            reached_cell,
            "光标跟到指针到达的行"
        );
        assert_eq!(
            app.editor.selection_target(),
            Some((mt_core::Path::root(), 0, 1)),
            "跨单元格的选区归约成整个矩阵"
        );
        // Back over the row the press started on, at its right edge: what stays selected is
        // that row's glyph, so the anchor stayed where the press landed.
        let back = Pos2::new(pressed.right() - 1.0, press.y);
        window_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(back)]);
        assert_eq!(
            app.editor.selection_target(),
            Some((pressed_cell.clone(), 0, 1)),
            "拖回按下的行，选中的是那一格的字形"
        );
        window_frame(&ctx, &mut app, vec![button(back, false)]);
        assert_eq!(
            app.editor.selection_target(),
            Some((pressed_cell, 0, 1)),
            "松开后选区保留"
        );
    }

    #[test]
    fn a_press_on_the_selection_after_scrolling_carries_it() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(tall_equation(60));
        let cell = |index: usize| mt_core::Path::root().child(0).child(index);
        app.editor.set_cursor(Cursor {
            path: cell(31),
            index: 0,
        });
        app.editor.select_to(Cursor {
            path: cell(31),
            index: 1,
        });
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let plot = canvas_plot(canvas, app.show_ruler);
        let (boxes, anchors) = app.geometry();
        // Bring the selected row to the middle of the plot, where the rows on either side of
        // it are whole on screen too.
        let selected = anchors
            .iter()
            .find(|anchor| anchor.path == cell(31))
            .expect("选中的单元格已排版");
        let wanted = canvas_origin(plot, boxes.height() as f32).y + selected.origin.1 as f32
            - plot.center().y;
        assert!(wanted > 0.0, "选中的行起初在绘图区下面：{wanted}");
        let shapes = wheel_down(
            &ctx,
            &mut app,
            canvas,
            false,
            (wanted / 5.0).round() as usize,
        );
        assert!(app.canvas_scroll.y > 0.0, "公式已滚离原位");
        let origin = canvas_origin(plot, boxes.height() as f32) - app.canvas_scroll;
        let glyphs = glyph_images(&shapes, plot);
        let on_row = |index: usize| {
            let baseline = origin.y
                + anchors
                    .iter()
                    .find(|anchor| anchor.path == cell(index))
                    .expect("单元格已排版")
                    .origin
                    .1 as f32;
            glyphs
                .iter()
                .map(|(rect, _)| *rect)
                .find(|rect| (rect.bottom() - baseline).abs() < 4.0)
                .unwrap_or_else(|| panic!("基线 {baseline} 上没有画出字形"))
        };
        let inside = on_row(31).center();
        // Past the six points egui lets a click wander, so the press turns into a drag, and
        // sideways, so it stays on the row it started on.
        let drag = egui::vec2(12.0, 0.0);
        window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(inside), button(inside, true)],
        );
        window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(inside + drag)],
        );
        assert!(
            egui::DragAndDrop::has_payload_of_type::<DraggedSelection>(&ctx),
            "按在选区上拖动，带走选区"
        );
        assert_eq!(
            app.editor.selection_target(),
            Some((cell(31), 0, 1)),
            "带走期间选区不动"
        );
        window_frame(&ctx, &mut app, vec![button(inside + drag, false)]);
        assert!(
            !egui::DragAndDrop::has_payload_of_type::<DraggedSelection>(&ctx),
            "松开后不再带着选区"
        );

        let outside = on_row(29).center();
        window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(outside), button(outside, true)],
        );
        window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(outside + drag)],
        );
        assert!(
            !egui::DragAndDrop::has_payload_of_type::<DraggedSelection>(&ctx),
            "按在选区之外，不带走选区"
        );
        assert_eq!(
            app.editor.cursor().path,
            cell(29),
            "按在选区之外，光标落到按下的行"
        );
    }

    #[test]
    fn a_double_click_after_scrolling_selects_the_slot_under_the_pointer() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(tall_equation(60));
        let (_, canvas) = window_frame(&ctx, &mut app, Vec::new());
        let plot = canvas_plot(canvas, app.show_ruler);
        let shapes = wheel_down(&ctx, &mut app, canvas, false, 20);
        assert!(app.canvas_scroll.y > 0.0, "公式已滚离原位");
        let row = visible_rows(&shapes, plot)[2];
        double_click(&ctx, &mut app, row.center());
        let (boxes, anchors) = app.geometry();
        let origin = canvas_origin(plot, boxes.height() as f32) - app.canvas_scroll;
        let slot = cell_under(row, &anchors, origin, 60);
        assert_eq!(app.editor.cursor().path, slot, "光标落到双击的行");
        assert_eq!(
            app.editor.selection_target(),
            Some((slot, 0, 1)),
            "双击选中指针所在单元格里的字形"
        );
    }
}
/// The preference surface: the equation preferences' two scopes, the saved settings, and how
/// the editor's input and the canvas read them.
#[cfg(test)]
mod preference_tests {
    use super::test_support::{headless_app, headless_context};
    use super::*;

    /// A scratch directory for the preference files, emptied first.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir()
            .join("mathtype-rs-preference-tests")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        dir
    }

    /// The characters of the root row, in order.
    fn root_chars(editor: &Editor) -> Vec<mt_core::Char> {
        match editor.math().node_at(&mt_core::Path::root()) {
            Some(mt_core::Node::Row(row)) => row
                .iter()
                .filter_map(|node| match node {
                    mt_core::Node::Char(character) => Some(*character),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn an_object_with_a_ruler_warns_and_never_silently_drops_it() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/mt-mtef/tests/data/ruler-line.ole");
        let bytes = std::fs::read(&source).expect("the ruler fixture");
        let dir = scratch("object-loss");
        let path = dir.join("object.bin");
        std::fs::write(&path, &bytes).expect("write the fixture");

        let mut app = headless_app();
        app.open(path.clone());
        assert!(!app.object_lost.is_empty(), "the ruler is reported on open");
        let message = app.message.as_ref().expect("opening warning");
        assert!(message.text.contains("ruler"), "{}", message.text);

        app.save();
        assert_eq!(
            std::fs::read(&path).expect("the saved object"),
            bytes,
            "an unedited object is written back as-is"
        );

        app.editor.insert_char('x');
        app.dirty = true;
        app.save();
        assert!(
            matches!(
                app.message.as_ref().map(|message| message.kind),
                Some(MessageKind::Failure)
            ),
            "an edited object with lost records refuses the overwrite"
        );
        let refusal = app.message.as_ref().expect("the refusal");
        assert!(
            refusal.text.contains("ruler"),
            "the refusal names the field category that would be lost: {}",
            refusal.text
        );
        assert_eq!(
            std::fs::read(&path).expect("the untouched object"),
            bytes,
            "the original object stays untouched"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_formula_with_only_dropped_size_records_still_saves_after_an_edit() {
        let math = mt_core::Math::new(mt_core::Node::Scripts(Box::new(mt_core::Scripts::attach(
            mt_core::Node::variable('x'),
            Some(mt_core::Node::variable('i')),
            None,
        ))));
        let original = mt_mtef::write(&math).value;
        let dir = scratch("benign-skips");
        let path = dir.join("equation.bin");
        std::fs::write(&path, &original).expect("write the stream");

        let mut app = headless_app();
        app.open(path.clone());
        assert!(
            app.object_lost.is_empty(),
            "a size record the tree already expresses is not lost content"
        );

        app.editor.insert_char('y');
        app.dirty = true;
        app.save();
        assert!(
            !matches!(
                app.message.as_ref().map(|message| message.kind),
                Some(MessageKind::Failure)
            ),
            "a formula without lost records can be overwritten after an edit"
        );
        assert_ne!(
            std::fs::read(&path).expect("the saved stream"),
            original,
            "the edit reaches the file"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_as_lets_an_edited_object_save_again() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/mt-mtef/tests/data/ruler-line.ole");
        let bytes = std::fs::read(&source).expect("the ruler fixture");
        let dir = scratch("object-save-as");
        let path = dir.join("object.bin");
        let copy = dir.join("copy.bin");
        std::fs::write(&path, &bytes).expect("write the fixture");

        let mut app = headless_app();
        app.open(path);
        assert!(!app.object_lost.is_empty(), "the ruler is reported on open");

        app.save_as(copy.clone(), SaveFormat::Object);
        assert!(
            app.object_lost.is_empty(),
            "a copy generated from the tree carries no lost records"
        );
        assert_eq!(app.path.as_deref(), Some(copy.as_path()));

        app.editor.insert_char('x');
        app.dirty = true;
        app.save();
        assert!(
            !matches!(
                app.message.as_ref().map(|message| message.kind),
                Some(MessageKind::Failure)
            ),
            "the generated copy can be overwritten after an edit"
        );
        assert!(copy.is_file(), "the copy keeps the edit");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_as_reports_the_fields_the_target_format_cannot_carry() {
        let math = mt_core::Math::new(mt_core::Node::Styled(Box::new(
            mt_core::Styled::new(mt_core::Node::variable('x')).with_size(mt_core::Size::delta(2.0)),
        )));
        let mut app = headless_app();
        app.editor.set_math(math);
        app.dirty = true;
        let dir = scratch("save-as-loss");
        let path = dir.join("loss.tex");
        app.save_as(path, SaveFormat::Latex);
        let message = app.message.as_ref().expect("a save message");
        assert!(
            !matches!(message.kind, MessageKind::Failure),
            "the save succeeds: {}",
            message.text
        );
        assert!(
            message.text.contains("未携带") && message.text.contains("Styled.size"),
            "the message names the lost field: {}",
            message.text
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn choosing_a_preset_changes_only_the_current_equation() {
        let mut app = headless_app();
        let new_before = app.new_equation.clone();
        app.apply_preset(2);
        assert_eq!(app.current, app.presets[2]);
        assert_eq!(app.new_equation, new_before, "新公式偏好不变");
        assert!(app.preferences_changed);
        assert!(app.dirty, "首选项改动要进未保存提示");
        assert_eq!(app.style.size, app.presets[2].sizes.full);
    }

    #[test]
    fn factory_preferences_restore_the_whole_factory_table() {
        let mut app = headless_app();
        app.set_size_field(SizeField::Full, 20.0);
        app.apply_preset(2);
        app.factory_preferences();
        assert_eq!(app.current, factory_preset());
        assert_eq!(app.current.sizes.script, 7.0);
        assert_eq!(app.current.sizes.script_script, 5.0);
        assert_eq!(app.style.size, 12.0);
        assert!(app.preferences_changed);
    }

    #[test]
    fn saving_new_equation_preferences_writes_the_file_and_leaves_the_current_one() {
        let dir = scratch("new-equation");
        let path = dir.join("new-equation.ini");
        let mut app = headless_app();
        app.new_equation_path = path.clone();
        app.apply_preset(2);
        let compact = app.current.clone();
        app.save_new_equation_preferences();
        let text = std::fs::read_to_string(&path).expect("the file is written");
        assert_eq!(mt_style_preset::parse(&text).expect("it parses"), compact);
        assert_eq!(app.new_equation, compact);
        app.apply_preset(0);
        assert_eq!(app.new_equation, compact, "保存新公式偏好不改当前公式");
    }

    #[test]
    fn loading_new_equation_preferences_changes_only_the_current_equation() {
        let mut app = headless_app();
        app.new_equation = app.presets[3].clone();
        app.load_new_equation_preferences();
        assert_eq!(app.current, app.presets[3]);
        assert_eq!(app.new_equation, app.presets[3]);
        assert!(app.preferences_changed);
    }

    #[test]
    fn loading_a_preset_file_can_stay_current_only_or_serve_new_equations() {
        let dir = scratch("preset-file");
        let path = dir.join("compact.ini");
        std::fs::write(&path, mt_style_preset::builtins()[2].to_text()).expect("fixture");
        let mut app = headless_app();
        let new_before = app.new_equation.clone();
        app.load_preset_from_file(path.to_str().unwrap(), false);
        assert_eq!(app.current.name, "紧凑");
        assert_eq!(app.new_equation, new_before);

        app.new_equation_path = dir.join("new-equation.ini");
        app.load_preset_from_file(path.to_str().unwrap(), true);
        assert_eq!(app.new_equation.name, "紧凑");
        let saved = std::fs::read_to_string(dir.join("new-equation.ini")).expect("written");
        assert_eq!(
            mt_style_preset::parse(&saved).expect("it parses").name,
            "紧凑"
        );
    }

    #[test]
    fn a_broken_preset_file_leaves_the_current_preferences_alone() {
        let mut app = headless_app();
        let before = app.current.clone();
        app.load_preset_from_file("/nonexistent/preset.ini", false);
        assert_eq!(app.current, before);
        assert!(
            app.message
                .as_ref()
                .is_some_and(|message| message.text.contains("加载公式偏好失败"))
        );
    }

    #[test]
    fn saving_to_a_preset_file_round_trips() {
        let dir = scratch("save-file");
        let path = dir.join("mine.ini");
        let mut app = headless_app();
        app.apply_preset(2);
        app.save_preset_to_file(path.to_str().unwrap());
        let text = std::fs::read_to_string(&path).expect("written");
        assert_eq!(
            mt_style_preset::parse(&text).expect("it parses"),
            app.current
        );
    }

    #[test]
    fn opening_a_stream_adopts_its_preferences_and_an_untouched_save_writes_them_back() {
        let dir = scratch("stream");
        let path = dir.join("compact.mtef");
        let math = mt_tex::parse("x+1").expect("fixture parses");
        let compact = mt_style_preset::builtins()[2].clone();
        let preferences = mt_style_preset::to_preferences(&compact);
        std::fs::write(
            &path,
            mt_mtef::write_with_preferences(&math, &preferences).value,
        )
        .expect("fixture");
        let mut app = headless_app();
        app.open(path.clone());
        assert_eq!(app.current.sizes.script, compact.sizes.script);
        assert!(!app.preferences_changed);
        assert_eq!(app.current_preferences(), preferences);
        app.save();
        let saved = std::fs::read(&path).expect("saved");
        assert_eq!(
            mt_mtef::read(&saved).expect("it reads").header.preferences,
            preferences,
            "未改动保存写回同一首选项"
        );
    }

    #[test]
    fn opening_an_equation_keeps_the_function_list_and_the_adopted_typing_font() {
        let dir = scratch("open-recognition");
        let path = dir.join("bold-variable.mtef");
        let math = mt_tex::parse("x").expect("fixture parses");
        let mut preset = mt_style_preset::builtins()[2].clone();
        preset.styles.variable = Font::Bold;
        std::fs::write(
            &path,
            mt_mtef::write_with_preferences(&math, &mt_style_preset::to_preferences(&preset)).value,
        )
        .expect("fixture");
        let mut app = headless_app();
        let functions = app.settings.functions.clone();
        app.open(path);
        assert_eq!(
            app.editor.recognized_functions(),
            functions.as_slice(),
            "装入公式不丢函数表"
        );
        assert_eq!(app.editor.typing_font(), Font::Bold, "采纳流里的变量字面");
        for ch in "sin".chars() {
            app.editor.insert_char(ch);
        }
        let characters = root_chars(&app.editor);
        assert_eq!(characters.len(), 4);
        // The caret sits at the start of the opened equation, so the typed name comes first.
        assert!(
            characters[..3]
                .iter()
                .all(|character| character.class == Class::Op && character.font == Font::Upright),
            "打开文件后键入的 sin 仍按函数样式排版"
        );
    }

    #[test]
    fn changing_the_preferences_after_opening_writes_the_new_table() {
        let dir = scratch("stream-changed");
        let path = dir.join("compact.mtef");
        let math = mt_tex::parse("x").expect("fixture parses");
        let compact = mt_style_preset::builtins()[2].clone();
        std::fs::write(
            &path,
            mt_mtef::write_with_preferences(&math, &mt_style_preset::to_preferences(&compact))
                .value,
        )
        .expect("fixture");
        let mut app = headless_app();
        app.open(path.clone());
        app.apply_preset(3);
        app.save();
        let saved = mt_mtef::read(&std::fs::read(&path).expect("saved")).expect("it reads");
        assert_eq!(
            saved.header.preferences,
            mt_style_preset::to_preferences(&app.presets[3])
        );
    }

    #[test]
    fn a_save_as_after_opening_keeps_the_stream_s_whole_preference_table() {
        let dir = scratch("save-as");
        let opened = dir.join("opened.mtef");
        let saved = dir.join("saved.mtef");
        let math = mt_tex::parse("x").expect("fixture parses");
        let compact = mt_style_preset::builtins()[2].clone();
        let mut preferences = mt_style_preset::to_preferences(&compact);
        // The stream writes its matrix column spacing in points, which the preset bridge reads
        // as a percentage. A save must keep the stream's own unit and value rather than rebuild
        // the table from the preset.
        preferences.spaces[2] = mt_mtef::Dimension {
            unit: mt_mtef::Unit::Points,
            value: "9.24".to_owned(),
        };
        std::fs::write(
            &opened,
            mt_mtef::write_with_preferences(&math, &preferences).value,
        )
        .expect("fixture");
        let mut app = headless_app();
        app.open(opened);
        app.save_as(saved.clone(), SaveFormat::Stream);
        app.save();
        let after = mt_mtef::read(&std::fs::read(&saved).expect("saved")).expect("it reads");
        assert_eq!(
            after.header.preferences, preferences,
            "另存为之后的保存仍写回打开时的整张表"
        );
    }

    #[test]
    fn a_non_mtef_save_as_keeps_the_stream_preferences_for_a_later_mtef_save_as() {
        let dir = scratch("save-as-formats");
        let opened = dir.join("opened.mtef");
        let tex = dir.join("copy.tex");
        let saved = dir.join("copy.mtef");
        let math = mt_tex::parse("x").expect("fixture parses");
        let compact = mt_style_preset::builtins()[2].clone();
        let mut preferences = mt_style_preset::to_preferences(&compact);
        preferences.spaces[2] = mt_mtef::Dimension {
            unit: mt_mtef::Unit::Points,
            value: "9.24".to_owned(),
        };
        std::fs::write(
            &opened,
            mt_mtef::write_with_preferences(&math, &preferences).value,
        )
        .expect("fixture");
        let mut app = headless_app();
        app.open(opened);
        app.save_as(tex, SaveFormat::Latex);
        app.save_as(saved.clone(), SaveFormat::Stream);
        let after = mt_mtef::read(&std::fs::read(&saved).expect("saved")).expect("it reads");
        assert_eq!(
            after.header.preferences, preferences,
            "换格式另存不丢打开时的首选项"
        );
    }

    #[test]
    fn a_stream_without_preferences_does_not_replace_the_current_ones() {
        let dir = scratch("no-preferences");
        let path = dir.join("bare.mtef");
        let math = mt_tex::parse("y").expect("fixture parses");
        std::fs::write(
            &path,
            mt_mtef::write_with_preferences(&math, &mt_mtef::Preferences::default()).value,
        )
        .expect("fixture");
        let mut app = headless_app();
        let before = app.current.clone();
        app.open(path.clone());
        assert_eq!(app.current, before, "没有首选项的流不改当前偏好");
        assert!(app.current_stream_preferences.is_none());
        assert!(!app.preferences_changed);
        app.save();
        let saved = mt_mtef::read(&std::fs::read(&path).expect("saved")).expect("it reads");
        assert_eq!(
            saved.header.preferences,
            mt_style_preset::to_preferences(&before),
            "保存时声明当前公式的首选项，而不是空表"
        );
    }

    #[test]
    fn save_as_and_the_stream_copy_declare_the_current_preferences() {
        let mut app = headless_app();
        app.apply_preset(3);
        let expected = mt_style_preset::to_preferences(&app.current);
        assert_eq!(app.current_preferences(), expected);
        let (save_as, _) = app.save_as_bytes(SaveFormat::Stream).expect("stream");
        assert_eq!(
            mt_mtef::read(&save_as)
                .expect("it reads")
                .header
                .preferences,
            expected
        );
        let copy = app.preset_bytes(Format::Mtef).expect("mtef");
        assert_eq!(copy, save_as, "两条 MTEF 出口写同一张首选项表");
    }

    #[test]
    fn the_new_equation_file_falls_back_and_reports_bad_files() {
        let dir = scratch("startup");
        let path = dir.join("new-equation.ini");
        let (preset, report) = load_new_equation(&path);
        assert_eq!(preset, factory_preset(), "缺文件回落到工厂表");
        assert_eq!(preset.sizes.script, 7.0);
        assert_eq!(preset.sizes.script_script, 5.0);
        assert!(report.is_none(), "a missing file is silent");

        let compact = mt_style_preset::builtins()[2].clone();
        std::fs::write(&path, compact.to_text()).expect("fixture");
        assert_eq!(load_new_equation(&path).0, compact);

        std::fs::write(&path, "not a preset").expect("fixture");
        let (preset, report) = load_new_equation(&path);
        assert_eq!(preset, factory_preset());
        assert!(report.expect("reported").contains("新公式偏好"));
    }

    #[test]
    fn the_settings_file_keeps_the_function_list_across_a_change() {
        let dir = scratch("settings");
        let path = dir.join("settings.txt");
        let mut app = headless_app();
        app.settings_path = path.clone();
        app.settings.functions.push("Pr".to_owned());
        app.functions_changed();
        let loaded = settings::Settings::load(&path).expect("it loads");
        assert!(loaded.functions.iter().any(|name| name == "Pr"));
        assert_eq!(
            app.editor.recognized_functions(),
            loaded.functions.as_slice()
        );
    }

    #[test]
    fn the_editor_recognises_the_functions_the_settings_hold() {
        let mut app = headless_app();
        for ch in "sin".chars() {
            assert!(app.editor.insert_char(ch));
        }
        assert!(
            root_chars(&app.editor)
                .iter()
                .all(|character| character.class == Class::Op && character.font == Font::Upright),
            "键入的 sin 按函数样式排版"
        );
        let stream = mt_mtef::write(app.editor.math()).value;
        let parsed = mt_mtef::read(&stream).expect("the function stream reads back");
        let mt_core::Node::Row(row) = &parsed.math.body else {
            panic!("the root is a row");
        };
        assert!(
            row.iter().all(|node| matches!(node,
                mt_core::Node::Char(character)
                    if character.class == Class::Op && character.font == Font::Upright)),
            "函数样式写出再读回仍是 Op 类: {:?}",
            parsed.math.body
        );
        app.settings.functions.retain(|name| name != "sin");
        app.functions_changed();
        app.editor = Editor::new();
        app.editor
            .set_recognized_functions(app.settings.functions.clone());
        for ch in "sin".chars() {
            app.editor.insert_char(ch);
        }
        assert!(
            root_chars(&app.editor)
                .iter()
                .all(|character| character.class == Class::Ord),
            "列表移除 sin 后不再识别"
        );
    }

    #[test]
    fn the_settings_and_preset_dialogs_draw_and_close() {
        let ctx = headless_context();
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let mut app = headless_app();
        for page in [
            SettingsPage::Functions,
            SettingsPage::Workspace,
            SettingsPage::Clipboard,
        ] {
            app.settings_page = Some(page);
            let output = ctx.run_ui(input(), |ui| app.show_settings_dialog(ui.ctx()));
            assert!(!output.shapes.is_empty(), "{page:?} draws");
            output.drop_without_applying_deltas();
            assert_eq!(app.settings_page, Some(page), "{page:?} stays open");
        }
        app.preset_load_dialog = true;
        let output = ctx.run_ui(input(), |ui| app.show_preset_load_dialog(ui.ctx()));
        output.drop_without_applying_deltas();
        assert!(app.preset_load_dialog, "the load dialog stays open");
        app.preset_save_dialog = true;
        let output = ctx.run_ui(input(), |ui| app.show_preset_save_dialog(ui.ctx()));
        output.drop_without_applying_deltas();
        assert!(app.preset_save_dialog, "the save dialog stays open");
    }

    #[test]
    fn the_help_page_draws_and_stays_open() {
        let ctx = headless_context();
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            ..Default::default()
        };
        let mut app = headless_app();
        assert!(!app.help.is_open(), "the help page starts closed");
        app.help.open();
        let output = ctx.run_ui(input(), |ui| app.help.show(ui.ctx()));
        assert!(!output.shapes.is_empty(), "the help page draws");
        output.drop_without_applying_deltas();
        assert!(app.help.is_open(), "the help page stays open");
    }
}

/// The shapes the spacing palette's window-layer icons paint.
#[cfg(test)]
mod icon_tests {
    use super::test_support::{headless_context, painted};
    use super::*;

    fn icon_shapes(
        ctx: &egui::Context,
        draw: impl Fn(&egui::Painter),
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(200.0, 100.0))),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| draw(ui.painter()));
        painted(output)
    }

    fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
        fn walk(shape: &egui::epaint::Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                egui::epaint::Shape::Text(text) => out.push((
                    text.galley.text().to_owned(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    fn line_and_path_counts(
        shapes: &[egui::epaint::ClippedShape],
        color: Color32,
    ) -> (usize, usize) {
        fn walk(shape: &egui::epaint::Shape, color: Color32, lines: &mut usize, paths: &mut usize) {
            match shape {
                egui::epaint::Shape::LineSegment { stroke, .. } if stroke.color == color => {
                    *lines += 1;
                }
                egui::epaint::Shape::Path(path) if path.fill == color && path.closed => {
                    *paths += 1;
                }
                egui::epaint::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, color, lines, paths);
                    }
                }
                _ => {}
            }
        }
        let (mut lines, mut paths) = (0, 0);
        for clipped in shapes {
            walk(&clipped.shape, color, &mut lines, &mut paths);
        }
        (lines, paths)
    }

    #[test]
    fn the_alignment_icon_draws_a_dashed_line_and_a_foot() {
        let ctx = headless_context();
        let ink = Color32::BLACK;
        let cell = Rect::from_min_size(Pos2::ZERO, egui::vec2(48.0, 40.0));
        let shapes = icon_shapes(&ctx, |painter| {
            draw_align_icon(
                painter,
                cell,
                ink,
                scaled(PALETTE_TOOLBAR_ICON_INK, DisplaySize::Medium),
            );
        });
        let (lines, paths) = line_and_path_counts(&shapes, ink);
        assert!(lines >= 2, "对齐标记画虚线，当前 {lines} 段");
        assert_eq!(paths, 1, "对齐标记画一个三角底脚");
    }

    #[test]
    fn space_icons_draw_two_letters_and_widen_their_gap() {
        let ctx = headless_context();
        let ink = Color32::BLACK;
        let cell = Rect::from_min_size(Pos2::ZERO, egui::vec2(48.0, 40.0));
        let mut gaps = Vec::new();
        for space in [
            Space::ZeroWidth,
            Space::OnePoint,
            Space::Thin,
            Space::Thick,
            Space::Quad,
        ] {
            let shapes = icon_shapes(&ctx, |painter| {
                draw_space_icon(
                    painter,
                    cell,
                    space,
                    &FaceMetrics::parse(MATH_FONT, 0).expect("font parses"),
                    ink,
                    scaled(PALETTE_TOOLBAR_ICON_INK, DisplaySize::Medium),
                );
            });
            let letter_a = palette_glyph('a', Font::Italic).to_string();
            let letter_b = palette_glyph('b', Font::Italic).to_string();
            let letters: Vec<(String, Rect)> = texts(&shapes)
                .into_iter()
                .filter(|(text, _)| text == &letter_a || text == &letter_b)
                .collect();
            assert_eq!(letters.len(), 2, "{space:?} 画两个参照字母");
            let a = letters
                .iter()
                .find(|(text, _)| text == &letter_a)
                .expect("a");
            let b = letters
                .iter()
                .find(|(text, _)| text == &letter_b)
                .expect("b");
            gaps.push(b.1.left() - a.1.right());
        }
        for pair in gaps.windows(2) {
            assert!(pair[0] < pair[1], "间隙应依次加宽：{gaps:?}");
        }
        assert!(gaps[0] <= 0.5, "零宽空格的字母相接：{gaps:?}");
    }
}

/// The status bar as a user drives it: the bar laid out frame by frame on a headless context,
/// the pointer fed synthetic moves and presses.
#[cfg(test)]
mod status_bar_tests {
    use super::test_support::{
        app_frame, headless_app, headless_context, label_center, label_center_below, painted,
        rect_with_fill, widget_rect,
    };
    use super::*;

    /// Top edge of the bar: the window is 600 px tall and the bar takes its bottom rows.
    const BAR_TOP: f32 = 600.0 - STATUS_BAR_HEIGHT;
    /// The version the bar shows, the one `--version` reports.
    const VERSION: &str = env!("CARGO_PKG_VERSION");

    /// One frame of the bar alone, with `events` fed to the pointer.
    fn frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            egui::Panel::bottom("status")
                .exact_size(STATUS_BAR_HEIGHT)
                .show(ui, |ui| app.draw_status_bar(ui));
        });
        painted(output)
    }

    /// One frame of the bar under the toolbar, the way the window stacks them.
    fn window_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            egui::Panel::top("toolbar").show(ui, |ui| app.draw_toolbar(ui));
            egui::Panel::bottom("status")
                .exact_size(STATUS_BAR_HEIGHT)
                .show(ui, |ui| app.draw_status_bar(ui));
        });
        painted(output)
    }

    /// Run frames until the bar has settled: a panel clips its contents to the height it had on
    /// the previous frame, and popups measure themselves on their first one.
    fn settle(ctx: &egui::Context, app: &mut App) {
        for _ in 0..4 {
            frame(ctx, app, vec![]);
        }
    }

    fn settle_window(ctx: &egui::Context, app: &mut App) {
        for _ in 0..4 {
            window_frame(ctx, app, vec![]);
        }
    }

    /// Press and release the primary button at `pos`, one frame each, driven through `frame`.
    fn click_with(
        frame: fn(&egui::Context, &mut App, Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape>,
        ctx: &egui::Context,
        app: &mut App,
        pos: Pos2,
    ) {
        frame(
            ctx,
            app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        frame(
            ctx,
            app,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
    }

    /// Press and release the primary button at `pos` on the toolbar and the bar.
    fn click_window(ctx: &egui::Context, app: &mut App, pos: Pos2) {
        click_with(window_frame, ctx, app, pos);
    }

    /// The first text shape whose galley starts with `prefix`.
    fn text_shape<'a>(
        shapes: &'a [egui::epaint::ClippedShape],
        prefix: &str,
    ) -> Option<&'a egui::epaint::TextShape> {
        fn find<'a>(
            shape: &'a egui::epaint::Shape,
            prefix: &str,
        ) -> Option<&'a egui::epaint::TextShape> {
            match shape {
                egui::epaint::Shape::Text(text) if text.galley.text().starts_with(prefix) => {
                    Some(text)
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().find_map(|shape| find(shape, prefix))
                }
                _ => None,
            }
        }
        shapes
            .iter()
            .find_map(|clipped| find(&clipped.shape, prefix))
    }

    #[test]
    fn the_bar_starts_with_the_message_area() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.report("已导出 PNG 到 equation.png".to_owned());
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        let message = text_shape(&shapes, "已导出 PNG 到 equation.png").expect("消息区画出消息");
        let rect = message.galley.rect.translate(message.pos.to_vec2());
        assert!(rect.left() < 16.0, "消息从状态栏左缘开始：{rect:?}");
        assert!(
            rect.top() >= BAR_TOP && rect.bottom() <= 600.0,
            "消息落在状态栏内：{rect:?}"
        );
        for label in ["数学", "标准 12 pt"] {
            assert!(
                label_center_below(&shapes, label, BAR_TOP).is_none(),
                "状态栏不再画“{label}”"
            );
        }
        assert!(
            rect_with_fill(&shapes, Color32::BLACK, BAR_TOP).is_none(),
            "状态栏不再画颜色色块"
        );
    }

    /// The rectangle the version label occupies in `shapes`.
    fn version_rect(shapes: &[egui::epaint::ClippedShape]) -> Option<Rect> {
        text_shape(shapes, VERSION).map(|text| text.galley.rect.translate(text.pos.to_vec2()))
    }

    /// One frame of the whole editor at `size`, as `eframe::App::ui` lays it out.
    fn app_frame_at(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        size: egui::Vec2,
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        painted(ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame)))
    }

    #[test]
    fn the_version_sits_at_the_right_end() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        assert_eq!(
            text_shape(&shapes, VERSION).map(|text| text.galley.text()),
            Some(VERSION),
            "版本号就是包版本"
        );
        let version = version_rect(&shapes).expect("状态栏画出版本号");
        assert!(version.right() > 880.0, "版本贴住右端：{version:?}");
        assert!(version.right() <= 900.0, "版本落在窗口内：{version:?}");
        assert!(
            version.top() >= BAR_TOP && version.bottom() <= 600.0,
            "版本落在状态栏内：{version:?}"
        );
    }

    #[test]
    fn the_version_keeps_its_place_under_messages_and_hints() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        let base = version_rect(&frame(&ctx, &mut app, vec![])).expect("无消息时也画版本");

        app.report("已保存到 equation.bin".to_owned());
        settle(&ctx, &mut app);
        assert_eq!(
            version_rect(&frame(&ctx, &mut app, vec![])),
            Some(base),
            "短消息不改版本位置"
        );

        app.report("已导出网页失败：".to_owned() + &"无法写入输出目录".repeat(40));
        let shapes = frame(&ctx, &mut app, vec![]);
        assert_eq!(version_rect(&shapes), Some(base), "长消息不改版本位置");
        let message = text_shape(&shapes, "已导出网页失败：").expect("消息区画出长消息");
        let message = message.galley.rect.translate(message.pos.to_vec2());
        assert!(
            message.right() <= base.left(),
            "长消息在版本左侧截断：消息 {message:?}，版本 {base:?}"
        );

        app.message = None;
        app.hover_hint = Some("悬停提示".repeat(40));
        let shapes = frame(&ctx, &mut app, vec![]);
        assert_eq!(version_rect(&shapes), Some(base), "悬停提示不改版本位置");
    }

    #[test]
    fn the_version_fits_the_default_window() {
        let ctx = headless_context();
        let mut app = headless_app();
        let size = egui::vec2(900.0, 560.0);
        for _ in 0..4 {
            app_frame_at(&ctx, &mut app, vec![], size);
        }
        let shapes = app_frame_at(&ctx, &mut app, vec![], size);
        let version = version_rect(&shapes).expect("默认窗口也画版本");
        assert!(version.right() > 880.0, "版本贴住右端：{version:?}");
        assert!(
            version.bottom() <= 560.0 && version.bottom() > 560.0 - STATUS_BAR_HEIGHT,
            "版本落在底栏：{version:?}"
        );
    }

    #[test]
    fn the_version_stays_at_the_bottom_right_with_the_side_panel() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.show_side_panel = true;
        let size = egui::vec2(900.0, 560.0);
        for _ in 0..4 {
            app_frame_at(&ctx, &mut app, vec![], size);
        }
        let shapes = app_frame_at(&ctx, &mut app, vec![], size);
        let version = version_rect(&shapes).expect("右侧面板打开时仍画版本");
        assert!(version.right() > 880.0, "版本仍在窗口右下角：{version:?}");
        assert!(
            version.bottom() <= 560.0 && version.bottom() > 560.0 - STATUS_BAR_HEIGHT,
            "版本落在底栏：{version:?}"
        );
    }

    #[test]
    fn clicking_the_version_does_nothing() {
        let ctx = headless_context();
        let mut app = headless_app();
        settle(&ctx, &mut app);
        let version = version_rect(&frame(&ctx, &mut app, vec![])).expect("版本");
        assert!(!egui::Popup::is_any_open(&ctx));
        click_with(frame, &ctx, &mut app, version.center());
        assert!(!egui::Popup::is_any_open(&ctx), "版本不打开弹窗");
        assert!(app.message.is_none(), "版本不写消息");
    }

    #[test]
    fn a_failure_speaks_in_the_bar_instead_of_a_dialog() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.report("已复制 LaTeX 源码到剪贴板".to_owned());
        settle(&ctx, &mut app);
        app.fail("保存失败：磁盘已满".to_owned());
        let shapes = frame(&ctx, &mut app, vec![]);
        assert!(
            label_center_below(&shapes, "保存失败：磁盘已满", BAR_TOP).is_some(),
            "失败写进消息区"
        );
        assert!(
            label_center_below(&shapes, "已复制 LaTeX 源码到剪贴板", BAR_TOP).is_none(),
            "新消息替换旧的"
        );
        // The whole window: a failure speaks in the bar, and no dialog with its OK button
        // comes back.
        let shapes = app_frame(&ctx, &mut app, vec![]);
        assert!(
            label_center_below(&shapes, "保存失败：磁盘已满", BAR_TOP).is_some(),
            "整个窗口里失败留在状态栏"
        );
        assert!(
            label_center(&shapes, "确定").is_none(),
            "失败不再弹出带确定按钮的消息框"
        );
        assert_eq!(
            text_shape(&shapes, "保存失败：磁盘已满").map(|text| text
                .galley
                .job
                .sections
                .first()
                .map(|section| section.format.color)),
            Some(Some(MT_FAILURE)),
            "失败用告警色显示"
        );
    }

    #[test]
    fn a_long_message_stays_on_one_row() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.fail(format!("导出网页失败：{}", "无法写入输出目录".repeat(40)));
        settle(&ctx, &mut app);
        let shapes = frame(&ctx, &mut app, vec![]);
        let message = text_shape(&shapes, "导出网页失败：").expect("消息区画出失败原因");
        assert_eq!(message.galley.rows.len(), 1, "长消息不换行");
        assert!(
            message.galley.rect.translate(message.pos.to_vec2()).top() >= BAR_TOP,
            "消息留在状态栏内，不撑高它"
        );
    }

    #[test]
    fn a_successful_save_reports_the_path() {
        let ctx = headless_context();
        let mut app = headless_app();
        let path = std::env::temp_dir().join(format!(
            "mathtype-rs-status-save-{}.bin",
            std::process::id()
        ));
        app.path = Some(path.clone());
        app.save();
        let reported = format!("已保存到 {}", path.display());
        let shapes = {
            settle(&ctx, &mut app);
            frame(&ctx, &mut app, vec![])
        };
        let _ = std::fs::remove_file(&path);
        assert!(
            label_center_below(&shapes, &reported, BAR_TOP).is_some(),
            "保存成功在消息区报出路径"
        );
    }

    #[test]
    fn a_palette_button_under_the_pointer_speaks_in_the_bar() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.report("已导出 PNG 到 equation.png".to_owned());
        settle_window(&ctx, &mut app);
        let button = widget_rect(
            &ctx,
            egui::vec2(2.0 * PALETTE_BUTTON_CELL + 8.0, PALETTE_BUTTON_CELL),
            egui::Order::Background,
        )
        .expect("工具栏第一个面板按钮");
        let shapes = window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(button.center())],
        );
        assert!(
            label_center_below(
                &shapes,
                &palette_text::palette_name(palettes()[0].id),
                BAR_TOP
            )
            .is_some(),
            "悬停面板按钮时状态栏写出面板名"
        );
        assert!(
            label_center_below(&shapes, "已导出 PNG 到 equation.png", BAR_TOP).is_none(),
            "悬停描述顶掉上一条消息"
        );
        let shapes = window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(Pos2::new(880.0, 300.0))],
        );
        assert!(
            label_center_below(&shapes, "已导出 PNG 到 equation.png", BAR_TOP).is_some(),
            "指针移开后恢复上一条消息"
        );
        assert!(
            label_center_below(
                &shapes,
                &palette_text::palette_name(palettes()[0].id),
                BAR_TOP
            )
            .is_none(),
            "指针移开后描述消失"
        );
    }

    #[test]
    fn a_palette_entry_under_the_pointer_speaks_its_description() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.category = 0; // 代数：第一个格是分式模板。
        settle_window(&ctx, &mut app);
        let cell =
            widget_rect(&ctx, PALETTE_CELL, egui::Order::Background).expect("分类条的第一个格子");
        let shapes = window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(cell.center())],
        );
        assert!(
            label_center_below(&shapes, mt_edit::Template::Fraction.name(), BAR_TOP).is_some(),
            "悬停面板条目时状态栏写出条目的描述文本"
        );
    }

    #[test]
    fn a_grid_entry_under_the_pointer_speaks_in_the_bar() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.report("已复制 LaTeX 源码到剪贴板".to_owned());
        settle_window(&ctx, &mut app);
        let button = widget_rect(
            &ctx,
            egui::vec2(2.0 * PALETTE_BUTTON_CELL + 8.0, PALETTE_BUTTON_CELL),
            egui::Order::Background,
        )
        .expect("工具栏第一个面板按钮");
        click_window(&ctx, &mut app, button.center());
        assert!(egui::Popup::is_any_open(&ctx), "点击面板按钮打开网格");
        // The popup lays the grid out on the frame after it opens.
        window_frame(&ctx, &mut app, vec![]);
        let cell =
            widget_rect(&ctx, PALETTE_CELL, egui::Order::Foreground).expect("网格里的第一个格子");
        let shapes = window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(cell.center())],
        );
        assert!(
            label_center_below(&shapes, "\u{2264}", BAR_TOP).is_some(),
            "悬停弹窗网格的条目时状态栏写出条目描述"
        );
        assert!(
            label_center_below(&shapes, "已复制 LaTeX 源码到剪贴板", BAR_TOP).is_none(),
            "网格条目的描述顶掉上一条消息"
        );
        let shapes = window_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(Pos2::new(880.0, 300.0))],
        );
        assert!(
            label_center_below(&shapes, "已复制 LaTeX 源码到剪贴板", BAR_TOP).is_some(),
            "指针移开后恢复上一条消息"
        );
    }
}

/// The file and edit commands as a user runs them: the command methods, and the files they read
/// and write.
#[cfg(test)]
mod command_tests {
    use super::test_support::{headless_app, headless_context, refused};
    use super::*;

    /// The text the status bar shows, whatever its tone.
    fn last_message(app: &App) -> Option<&str> {
        app.message.as_ref().map(|message| message.text.as_str())
    }

    /// A scratch directory for the file commands, emptied of this test's files first.
    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir()
            .join("mathtype-rs-editor-tests")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch directory");
        dir
    }

    #[test]
    fn pasting_puts_the_equation_at_the_caret_and_repeats() {
        let mut app = headless_app();
        app.editor.insert_char('a');
        app.dirty = false;
        let load = || Ok(clipboard::Paste::Equation(mt_tex::parse("x+1").unwrap()));
        app.paste_from(load);
        app.paste_from(load);
        let row = app.editor.row().expect("the caret sits in a row");
        let typed: String = row
            .iter()
            .filter_map(|node| match node {
                mt_core::Node::Char(symbol) => Some(symbol.ch),
                _ => None,
            })
            .collect();
        assert_eq!(typed, "ax+1x+1", "两次粘贴各插入一份");
        assert!(app.dirty);
        assert!(last_message(&app).unwrap().contains("粘贴公式"));
    }

    #[test]
    fn pasting_over_a_selection_replaces_the_selection() {
        let mut app = headless_app();
        for ch in "ab".chars() {
            app.editor.insert_char(ch);
        }
        app.editor.select_all();
        app.paste_from(|| Ok(clipboard::Paste::Equation(mt_tex::parse("z").unwrap())));
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "z");
    }

    #[test]
    fn a_clipboard_that_holds_nothing_reports_the_failure() {
        let mut app = headless_app();
        app.editor.insert_char('a');
        app.paste_from(|| Err("剪贴板里没有可识别的公式格式".to_owned()));
        assert!(refused(&app));
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "a");
    }

    #[test]
    fn a_clipboard_shortcut_arrives_as_an_event_or_as_a_key() {
        let ctx = headless_context();
        let command = |events: Vec<egui::Event>| {
            let mut found = None;
            let output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| found = clipboard_command(ui.ctx(), &shortcuts::Keymap::factory()),
            );
            output.drop_without_applying_deltas();
            found
        };
        let key = |key: egui::Key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        // 平台把组合键折成事件时，键本身不再到达。
        assert_eq!(command(vec![egui::Event::Cut]), Some(ClipboardCommand::Cut));
        assert_eq!(
            command(vec![egui::Event::Copy]),
            Some(ClipboardCommand::Copy)
        );
        assert_eq!(
            command(vec![egui::Event::Paste("x".to_owned())]),
            Some(ClipboardCommand::Paste)
        );
        // 只给键的平台同样认得。
        assert_eq!(
            command(vec![key(egui::Key::X)]),
            Some(ClipboardCommand::Cut)
        );
        assert_eq!(
            command(vec![key(egui::Key::C)]),
            Some(ClipboardCommand::Copy)
        );
        assert_eq!(
            command(vec![key(egui::Key::V)]),
            Some(ClipboardCommand::Paste)
        );
        // 全选不在这条路上。
        assert_eq!(command(vec![key(egui::Key::A)]), None);
    }

    #[test]
    fn the_format_list_renames_the_file() {
        assert_eq!(with_extension("equation.bin", "tex"), "equation.tex");
        assert_eq!(with_extension("/tmp/eq", "omml"), "/tmp/eq.omml");
        assert_eq!(with_extension("  /tmp/eq.mml  ", "bin"), "/tmp/eq.bin");
        assert_eq!(with_extension("", "tex"), "");
    }

    #[test]
    fn a_relative_path_is_named_absolutely() {
        let absolute = absolute_path(std::path::PathBuf::from("equation.tex"));
        assert!(absolute.is_absolute(), "{}", absolute.display());
        assert!(absolute.ends_with("equation.tex"));
        let kept = absolute_path(std::path::PathBuf::from("/tmp/equation.tex"));
        assert_eq!(kept, std::path::PathBuf::from("/tmp/equation.tex"));
    }

    #[test]
    fn copying_takes_the_selection_and_the_whole_equation_without_one() {
        let mut app = headless_app();
        for ch in "a+b".chars() {
            app.editor.insert_char(ch);
        }
        let copied = std::cell::RefCell::new(Vec::new());
        app.copy_to(|math| {
            copied.borrow_mut().push(mt_tex::to_latex(math).value);
            Ok(())
        });
        app.editor.select_all();
        app.editor.set_cursor(Cursor {
            path: mt_core::Path::root(),
            index: 1,
        });
        app.editor.extend_to(Cursor {
            path: mt_core::Path::root(),
            index: 2,
        });
        app.copy_to(|math| {
            copied.borrow_mut().push(mt_tex::to_latex(math).value);
            Ok(())
        });
        assert_eq!(copied.borrow().as_slice(), ["a+b", "+"]);
    }

    #[test]
    fn cutting_empties_the_selection_and_undo_brings_it_back() {
        let mut app = headless_app();
        for ch in "a+b".chars() {
            app.editor.insert_char(ch);
        }
        app.dirty = false;
        app.editor.select_all();
        let cut = std::cell::RefCell::new(String::new());
        app.cut_to(|math| {
            *cut.borrow_mut() = mt_tex::to_latex(math).value;
            Ok(())
        });
        assert_eq!(*cut.borrow(), "a+b");
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "");
        assert!(app.dirty);
        assert!(app.editor.undo());
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "a+b");
    }

    #[test]
    fn a_clipboard_that_refuses_the_cut_leaves_the_equation_alone() {
        let mut app = headless_app();
        for ch in "a+b".chars() {
            app.editor.insert_char(ch);
        }
        app.dirty = false;
        app.editor.select_all();
        app.cut_to(|_| Err("no clipboard".to_owned()));
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "a+b");
        assert!(!app.dirty);
        assert!(last_message(&app).unwrap().contains("no clipboard"));
        assert!(refused(&app));
    }

    #[test]
    fn clearing_deletes_the_selection_without_the_clipboard() {
        let mut app = headless_app();
        for ch in "a+b".chars() {
            app.editor.insert_char(ch);
        }
        app.dirty = false;
        app.editor.select_all();
        app.clear();
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "");
        assert!(app.dirty);
        // Nothing to clear without a selection.
        app.clear();
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "");
    }

    #[test]
    fn new_opens_a_window_and_leaves_this_equation_alone() {
        let mut app = headless_app();
        for ch in "a+b".chars() {
            app.editor.insert_char(ch);
        }
        app.dirty = true;
        let opened = std::cell::Cell::new(0);
        app.new_window_to(|| {
            opened.set(opened.get() + 1);
            Ok(())
        });
        assert_eq!(opened.get(), 1, "新建开一个窗口");
        assert_eq!(
            mt_tex::to_latex(app.editor.math()).value,
            "a+b",
            "当前窗口的公式留在原处"
        );
        assert!(app.dirty, "未保存的修改仍在当前窗口里");
        assert!(last_message(&app).unwrap().contains("新的公式窗口"));
    }

    #[test]
    fn a_window_that_cannot_start_says_why() {
        let mut app = headless_app();
        app.new_window_to(|| Err(std::io::Error::other("no display")));
        assert!(refused(&app));
        assert!(last_message(&app).unwrap().starts_with("新建窗口失败："));
    }

    #[test]
    fn discarding_before_opening_keeps_the_changes_marked() {
        let mut app = headless_app();
        app.editor.insert_char('a');
        app.dirty = true;
        app.guard(Pending::OpenDialog);
        assert!(app.unsaved_prompt);
        app.discard_pending();
        assert!(app.open_dialog, "动作照旧执行");
        // 公式还在编辑器里，脏标记必须还在，关窗口时才会再问。
        assert!(app.dirty);
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "a");
    }

    #[test]
    fn a_failed_open_after_discarding_keeps_the_changes_marked() {
        let dir = scratch_dir("discard-failed-open");
        let mut app = headless_app();
        app.editor.insert_char('a');
        app.dirty = true;
        app.guard(Pending::Open(dir.join("nowhere.tex")));
        app.discard_pending();
        assert!(app.dirty, "文件没读进来，修改仍然是未保存的");
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "a");
        assert!(refused(&app));
    }

    #[test]
    fn opening_a_file_reads_it_and_lists_it_as_recent() {
        let dir = scratch_dir("open");
        let path = dir.join("equation.tex");
        std::fs::write(&path, "x+1").unwrap();
        let mut app = headless_app();
        app.open(path.clone());
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "x+1");
        assert_eq!(app.path.as_deref(), Some(path.as_path()));
        assert!(!app.dirty);
        assert_eq!(app.recent.files().first(), Some(&path));
        assert!(!refused(&app));
    }

    #[test]
    fn a_saved_math_type_object_opens_again() {
        let dir = scratch_dir("open-object");
        let path = dir.join("equation.bin");
        let mut app = headless_app();
        for ch in "x+1".chars() {
            app.editor.insert_char(ch);
        }
        app.save_as(path.clone(), SaveFormat::Object);
        let mut reopened = headless_app();
        reopened.open(path.clone());
        assert_eq!(mt_tex::to_latex(reopened.editor.math()).value, "x+1");
        assert!(matches!(
            reopened.save_shape,
            SaveShape::File {
                format: Format::Mtef,
                compound: true,
                ..
            }
        ));
        assert_eq!(reopened.recent.files().first(), Some(&path));
    }

    #[test]
    fn a_saved_equation_stream_opens_again() {
        let dir = scratch_dir("open-stream");
        let path = dir.join("equation.mtef");
        let mut app = headless_app();
        for ch in "y".chars() {
            app.editor.insert_char(ch);
        }
        app.save_as(path.clone(), SaveFormat::Stream);
        let mut reopened = headless_app();
        reopened.open(path);
        assert_eq!(mt_tex::to_latex(reopened.editor.math()).value, "y");
        assert!(matches!(
            reopened.save_shape,
            SaveShape::File {
                format: Format::Mtef,
                compound: false,
                ..
            }
        ));
    }

    #[test]
    fn an_unreadable_file_leaves_the_equation_and_the_list_alone() {
        let dir = scratch_dir("open-failure");
        let missing = dir.join("nowhere.tex");
        let mut app = headless_app();
        app.editor.insert_char('a');
        app.open(missing);
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "a");
        assert!(app.path.is_none());
        assert!(app.recent.files().is_empty());
        assert!(last_message(&app).unwrap().contains("无法读取"));
        assert!(refused(&app));
    }

    #[test]
    fn a_picture_is_not_an_equation_to_open() {
        let dir = scratch_dir("open-picture");
        let path = dir.join("equation.png");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n").unwrap();
        let mut app = headless_app();
        app.open(path);
        assert!(app.path.is_none());
        assert!(app.recent.files().is_empty());
        assert!(refused(&app));
    }

    #[test]
    fn saving_as_latex_moves_the_save_target() {
        let dir = scratch_dir("save-as");
        let path = dir.join("equation.tex");
        let mut app = headless_app();
        for ch in "x+1".chars() {
            app.editor.insert_char(ch);
        }
        app.dirty = true;
        app.save_as(path.clone(), SaveFormat::Latex);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "x+1");
        assert_eq!(app.path.as_deref(), Some(path.as_path()));
        assert!(!app.dirty);
        assert!(matches!(
            app.save_shape,
            SaveShape::File {
                format: Format::Latex,
                ..
            }
        ));
        // A later save writes the same file again.
        app.editor.insert_char('2');
        app.dirty = true;
        app.save();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "x+12");
        assert!(!app.dirty);
    }

    #[test]
    fn saving_as_from_a_document_writes_a_copy_and_keeps_the_document_target() {
        let dir = scratch_dir("save-as-hand-off");
        let held = dir.join("held.bin");
        let copy = dir.join("copy.tex");
        let mut app = headless_app();
        for ch in "x".chars() {
            app.editor.insert_char(ch);
        }
        app.path = Some(held.clone());
        app.hand_off = true;
        app.dirty = true;
        app.save_as(copy.clone(), SaveFormat::Latex);
        assert!(copy.is_file(), "the copy is written");
        assert_eq!(app.path.as_deref(), Some(held.as_path()));
        assert!(app.dirty, "the equation still has changes to write back");
    }

    #[test]
    fn a_save_without_a_file_asks_where_it_goes() {
        let mut app = headless_app();
        app.editor.insert_char('a');
        app.dirty = true;
        app.save();
        assert!(app.save_as_dialog);
        assert!(app.path.is_none());
    }

    #[test]
    fn the_print_command_reports_what_went_wrong() {
        let dir = scratch_dir("print");
        let file = dir.join("equation.ps");
        std::fs::write(&file, "%!PS").unwrap();
        let missing = send_to_printer("mathtype-rs-no-such-printer", &file).unwrap_err();
        assert!(missing.contains("mathtype-rs-no-such-printer"), "{missing}");
        // `false` exists wherever the test runs and always fails.
        let failed = send_to_printer("false", &file).unwrap_err();
        assert!(failed.contains("退出码"), "{failed}");
    }

    #[test]
    fn printing_leaves_the_equation_and_its_saved_state_alone() {
        let mut app = headless_app();
        app.editor.insert_char('a');
        app.dirty = true;
        app.print();
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "a");
        assert!(app.dirty);
        // 打印要么交给系统打印命令，要么在状态栏里说明原因，两者都不改公式。
        match last_message(&app) {
            Some(text) => assert!(
                text.starts_with("打印失败：") || text.contains("lp"),
                "{text}"
            ),
            None => panic!("打印要留下一句结果"),
        }
    }

    #[test]
    fn browsing_symbols_inserts_in_the_browsed_face() {
        let mut app = headless_app();
        app.symbol_face = Font::Script;
        app.dirty = false;
        app.insert_browsed_symbol('A');
        let row = app.editor.row().expect("the caret sits in a row");
        let mt_core::Node::Char(symbol) = &row[0] else {
            panic!("expected a character, got {:?}", row[0]);
        };
        assert_eq!(symbol.ch, 'A');
        assert_eq!(symbol.font, Font::Script);
        assert!(app.dirty);
        assert_eq!(app.symbol_selected, Some('A'));
    }

    #[test]
    fn the_symbol_dialog_lists_a_face_this_machine_draws() {
        let mut app = headless_app();
        app.open_symbol_dialog();
        assert!(app.symbol_dialog);
        assert_eq!(app.symbol_page, 0);
        assert_eq!(
            app.symbol_faces.contains(&app.symbol_face),
            !app.symbol_faces.is_empty()
        );
        let listed = app.metrics.faces().characters(app.symbol_face);
        for ch in app.symbol_chars.iter().take(8) {
            assert!(listed.contains(ch), "{ch:?} 不在该字面里");
            assert!(!ch.is_whitespace() && !ch.is_control());
        }
    }
}

/// The menus and view options: the File menu's picture exports, zoom levels, Show All,
/// Show Nesting, the ruler and its units.
#[cfg(test)]
mod view_tests {
    use super::test_support::{
        app_frame, headless_app, headless_context, key_event, label_center, refused,
    };
    use super::*;
    use mt_core::{Math, Node, Space};

    /// Press and release the primary button at `pos`, one frame each.
    fn click(ctx: &egui::Context, app: &mut App, pos: Pos2) {
        app_frame(
            ctx,
            app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        app_frame(
            ctx,
            app,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
    }

    /// The colour showing at `point`: the last fill painted over it, which is the row's own
    /// frame and not the menu or panel behind it.
    fn fill_showing_at(shapes: &[egui::epaint::ClippedShape], point: Pos2) -> Option<Color32> {
        fn collect(shape: &egui::epaint::Shape, point: Pos2, showing: &mut Option<Color32>) {
            match shape {
                egui::epaint::Shape::Rect(rect) if rect.rect.contains(point) => {
                    *showing = Some(rect.fill);
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes
                        .iter()
                        .for_each(|shape| collect(shape, point, showing));
                }
                _ => {}
            }
        }
        let mut showing = None;
        for clipped in shapes {
            collect(&clipped.shape, point, &mut showing);
        }
        showing
    }

    /// The colour showing behind row `label` of the View > Zoom submenu once its popup has
    /// faded in. egui fades a popup in over the style's animation time, so its fills are
    /// translucent for the first frames.
    fn zoom_row_fill(ctx: &egui::Context, app: &mut App, label: &str) -> Option<Color32> {
        let shapes = opened_menu(ctx, app, "视图");
        let zoom = label_center(&shapes, "缩放").expect("缩放子菜单");
        click(ctx, app, zoom);
        let mut shapes = app_frame(ctx, app, vec![]);
        // The caption above the custom level is never highlighted, so it shows the popup's own
        // background: the panel grey once the fade is over. Sixty frames is a cap well past
        // that, not a count tuned to the fade.
        for _ in 0..60 {
            let caption = label_center(&shapes, "自定倍率").expect("自定倍率一行");
            if fill_showing_at(&shapes, caption) == Some(MT_FACE) {
                break;
            }
            shapes = app_frame(ctx, app, vec![]);
        }
        let row = label_center(&shapes, label).unwrap_or_else(|| panic!("缩放子菜单缺少“{label}”"));
        fill_showing_at(&shapes, row)
    }

    /// Every rectangle filled with `color`, wherever it was painted.
    fn rects_filled(shapes: &[egui::epaint::ClippedShape], color: Color32) -> Vec<Rect> {
        fn collect(shape: &egui::epaint::Shape, color: Color32, found: &mut Vec<Rect>) {
            match shape {
                egui::epaint::Shape::Rect(rect) if rect.fill == color => found.push(rect.rect),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| collect(shape, color, found));
                }
                _ => {}
            }
        }
        let mut found = Vec::new();
        for clipped in shapes {
            collect(&clipped.shape, color, &mut found);
        }
        found
    }

    /// Every line segment stroked with `color`.
    fn segments_stroked(shapes: &[egui::epaint::ClippedShape], color: Color32) -> Vec<[Pos2; 2]> {
        fn collect(shape: &egui::epaint::Shape, color: Color32, found: &mut Vec<[Pos2; 2]>) {
            match shape {
                egui::epaint::Shape::LineSegment { points, stroke } if stroke.color == color => {
                    found.push(*points);
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| collect(shape, color, found));
                }
                _ => {}
            }
        }
        let mut found = Vec::new();
        for clipped in shapes {
            collect(&clipped.shape, color, &mut found);
        }
        found
    }

    /// Whether any painted text starts with `prefix`.
    fn text_starts_with(shapes: &[egui::epaint::ClippedShape], prefix: &str) -> bool {
        fn find(shape: &egui::epaint::Shape, prefix: &str) -> bool {
            match shape {
                egui::epaint::Shape::Text(text) => text.galley.text().starts_with(prefix),
                egui::epaint::Shape::Vec(shapes) => shapes.iter().any(|shape| find(shape, prefix)),
                _ => false,
            }
        }
        shapes.iter().any(|clipped| find(&clipped.shape, prefix))
    }

    /// A row with an explicit space and an alignment point, for the Show All tests.
    fn marked_row() -> Math {
        let mut matrix = mt_core::Matrix::empty(2, 1);
        matrix.kind = mt_core::MatrixKind::Aligned;
        matrix.delims = Some((mt_core::Delim::None, mt_core::Delim::None));
        for (row, (left, right)) in [('a', 'b'), ('c', 'd')].into_iter().enumerate() {
            matrix.rows[row][0] = Node::row([
                Node::variable(left),
                Node::Space(Space::Thick),
                Node::Align,
                Node::symbol('=', Class::Rel),
                Node::variable(right),
            ]);
        }
        Math::new(Node::Matrix(Box::new(matrix)))
    }

    #[test]
    fn the_zoom_presets_are_the_manual_levels() {
        let labels: Vec<&str> = ZOOM_PRESETS.iter().map(|(_, name, _)| *name).collect();
        assert_eq!(labels, ["100%", "200%", "400%", "800%"]);
        let levels: Vec<f32> = ZOOM_PRESETS.iter().map(|(zoom, _, _)| *zoom).collect();
        assert_eq!(levels, [1.0, 2.0, 4.0, 8.0]);
    }

    #[test]
    fn a_new_editor_opens_at_two_hundred_percent() {
        let app = headless_app();
        assert_eq!(app.zoom, 2.0);
        assert_eq!(app.zoom_custom, 2.0);
        assert!((app.canvas_style().size - app.style.size * 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_zoom_preset_sets_the_canvas_scale() {
        let mut app = headless_app();
        let size = app.style.size;
        for (zoom, _, _) in ZOOM_PRESETS {
            app.set_zoom(zoom);
            assert_eq!(app.zoom, zoom);
            assert!((app.canvas_style().size - size * f64::from(zoom)).abs() < 1e-9);
        }
    }

    #[test]
    fn every_zoom_command_reaches_the_level_its_menu_shows() {
        for (zoom, name, command) in ZOOM_PRESETS {
            let mut app = headless_app();
            app.run_window_command(command);
            assert_eq!(app.zoom, zoom, "{name} 落到菜单所示的那一档");
        }
    }

    #[test]
    fn a_custom_zoom_outside_the_range_is_clamped_and_reported() {
        let mut app = headless_app();
        app.set_zoom(0.1);
        assert_eq!(app.zoom, ZOOM_MIN);
        assert!(!refused(&app), "越界是提示，不是失败");
        assert!(app.status_line(Color32::BLACK).0.contains("0.25"));
        app.set_zoom(12.0);
        assert_eq!(app.zoom, ZOOM_MAX);
        assert!(app.status_line(Color32::BLACK).0.contains("8.00"));
        app.set_zoom(1.5);
        assert_eq!(app.zoom, 1.5);
    }

    #[test]
    fn the_zoom_shortcuts_set_the_canvas_scale() {
        let ctx = headless_context();
        let mut app = headless_app();
        for (key, zoom) in [
            (egui::Key::Num1, 1.0),
            (egui::Key::Num2, 2.0),
            (egui::Key::Num4, 4.0),
            (egui::Key::Num8, 8.0),
        ] {
            app.set_zoom(1.5);
            app_frame(
                &ctx,
                &mut app,
                vec![key_event(key, egui::Modifiers::COMMAND)],
            );
            assert_eq!(app.zoom, zoom, "{key:?} 没有设成 {zoom}");
        }
    }

    #[test]
    fn restoring_the_printed_size_returns_to_one_hundred_percent() {
        let ctx = headless_context();
        let mut app = headless_app();
        let shapes = opened_menu(&ctx, &mut app, "大小");
        let restore = label_center(&shapes, "恢复 1.00").expect("恢复 1.00 菜单项");
        click(&ctx, &mut app, restore);
        assert_eq!(
            app.zoom, 1.0,
            "“恢复 1.00”按印刷尺寸回到 100%，不是默认的 200%"
        );
    }

    #[test]
    fn a_focused_widget_keeps_the_view_shortcuts() {
        let ctx = headless_context();
        let mut app = headless_app();
        ctx.memory_mut(|memory| memory.request_focus(egui::Id::new("probe")));
        app_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Num4, egui::Modifiers::COMMAND)],
        );
        assert_eq!(app.zoom, DEFAULT_ZOOM, "焦点在输入控件上时快捷键不生效");
        ctx.memory_mut(|memory| memory.surrender_focus(egui::Id::new("probe")));
        app_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Num4, egui::Modifiers::COMMAND)],
        );
        assert_eq!(app.zoom, 4.0);
    }

    #[test]
    fn the_view_shortcuts_toggle_the_canvas_flags() {
        let ctx = headless_context();
        let mut app = headless_app();
        assert!(app.show_ruler);
        app_frame(
            &ctx,
            &mut app,
            vec![key_event(
                egui::Key::Y,
                egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
            )],
        );
        assert!(app.show_all);
        app_frame(
            &ctx,
            &mut app,
            vec![key_event(
                egui::Key::N,
                egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
            )],
        );
        assert!(app.show_nesting, "Ctrl+Shift+N 不打开新窗口");
        app_frame(
            &ctx,
            &mut app,
            vec![key_event(
                egui::Key::R,
                egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT),
            )],
        );
        assert!(!app.show_ruler);
        assert!(app.show_all && app.show_nesting, "各开关独立");
    }

    #[test]
    fn show_all_keeps_ctrl_shift_y_away_from_redo() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor.insert_char('a');
        app.editor.undo();
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "");
        app_frame(
            &ctx,
            &mut app,
            vec![key_event(
                egui::Key::Y,
                egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
            )],
        );
        assert!(app.show_all);
        assert_eq!(
            mt_tex::to_latex(app.editor.math()).value,
            "",
            "重做没有跟着发生"
        );
    }

    #[test]
    fn display_marks_cover_spaces_and_alignment_points() {
        let math = marked_row();
        let (_, anchors) = layout_with_anchors(&math, &app_metrics(), &LayoutStyle::display(12.0));
        let marks = display_marks(&math, &anchors);
        assert_eq!(marks.len(), 4, "每行一个空格与一个对齐点");
        let space = marks
            .iter()
            .find(|mark| matches!(mark, DisplayMark::Space { .. }))
            .expect("a space mark");
        let row = anchors
            .iter()
            .find(|anchor| !anchor.path.as_slice().is_empty())
            .expect("a cell row");
        let DisplayMark::Space { start, end, .. } = *space else {
            unreachable!()
        };
        assert!((f64::from(start) - row.origin.0 - row.offsets[1]).abs() < 1e-3);
        assert!((f64::from(end - start) - row.advances[1]).abs() < 1e-3);
        // The alignment marks of both rows sit on the same column cut.
        let xs: Vec<f32> = marks
            .iter()
            .filter_map(|mark| match mark {
                DisplayMark::Align { x, .. } => Some(*x),
                _ => None,
            })
            .collect();
        assert_eq!(xs.len(), 2);
        assert!((xs[0] - xs[1]).abs() < 1e-3);
    }

    /// A root row anchor with the given insertion offsets and item advances.
    fn root_anchor(offsets: Vec<f64>, advances: Vec<f64>) -> RowAnchor {
        RowAnchor::new(mt_core::Path::root(), (0.0, 0.0), offsets)
            .with_advances(advances)
            .with_extent(8.0, 8.0, 2.0)
    }

    #[test]
    fn display_marks_skip_a_row_the_anchor_does_not_describe_whole() {
        let math = Math::new(Node::row([Node::variable('a'), Node::Space(Space::Thick)]));
        // One advance short of the row's two items.
        let anchor = root_anchor(vec![0.0, 5.0, 8.0], vec![5.0]);
        assert!(display_marks(&math, std::slice::from_ref(&anchor)).is_empty());
        // One insertion point short of the two items.
        let anchor = root_anchor(vec![0.0, 5.0], vec![5.0, 3.0]);
        assert!(display_marks(&math, std::slice::from_ref(&anchor)).is_empty());
        // A row described whole gives its one space a mark.
        let anchor = root_anchor(vec![0.0, 5.0, 8.0], vec![5.0, 3.0]);
        assert_eq!(display_marks(&math, std::slice::from_ref(&anchor)).len(), 1);
    }

    #[test]
    fn nesting_view_leaves_the_root_row_on_the_paper() {
        let ctx = headless_context();
        let mut app = headless_app();
        // The body is the root row itself: its anchor is the one the nesting view has to pass
        // over, so dropping that rule would grey the whole canvas and fail here.
        app.editor = Editor::from_math(Math::new(Node::row([
            Node::variable('a'),
            Node::symbol('+', Class::Bin),
            Node::variable('b'),
        ])));
        app.show_nesting = true;
        let shapes = app_frame(&ctx, &mut app, vec![]);
        assert!(
            rects_filled(&shapes, MT_NESTING).is_empty(),
            "根行是整条公式，不画槽位背景"
        );
    }

    #[test]
    fn a_zero_width_space_still_gets_a_visible_mark() {
        let math = Math::new(Node::row([
            Node::variable('a'),
            Node::Space(Space::ZeroWidth),
            Node::variable('b'),
        ]));
        let (_, anchors) = layout_with_anchors(&math, &app_metrics(), &LayoutStyle::display(12.0));
        let marks = display_marks(&math, &anchors);
        assert_eq!(marks.len(), 1);
        let DisplayMark::Space { start, end, .. } = marks[0] else {
            panic!("expected a space mark");
        };
        assert_eq!(start, end, "零宽空格没有推进");

        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(math);
        app.show_all = true;
        let shapes = app_frame(&ctx, &mut app, vec![]);
        let bands = rects_filled(
            &shapes,
            workspace_color(settings::Workspace::default().spaces),
        );
        assert_eq!(bands.len(), 1);
        assert!(bands[0].width() >= SPACE_MARK_MIN_WIDTH, "记号仍可见");
    }

    #[test]
    fn every_kind_of_explicit_space_gets_a_visible_mark() {
        let ctx = headless_context();
        for space in [
            Space::ZeroWidth,
            Space::NegativeThin,
            Space::OnePoint,
            Space::Thick,
        ] {
            let math = Math::new(Node::row([
                Node::variable('a'),
                Node::Space(space),
                Node::variable('b'),
            ]));
            let mut app = headless_app();
            app.editor = Editor::from_math(math);
            app.show_all = true;
            let shapes = app_frame(&ctx, &mut app, vec![]);
            let bands = rects_filled(
                &shapes,
                workspace_color(settings::Workspace::default().spaces),
            );
            assert_eq!(bands.len(), 1, "{space:?} 应有且只有一个标记");
            assert!(
                bands[0].width() >= SPACE_MARK_MIN_WIDTH,
                "{space:?} 的标记不可见"
            );
        }
    }

    fn app_metrics() -> FaceMetrics {
        headless_app().metrics
    }

    #[test]
    fn the_canvas_paints_the_show_all_marks_only_when_asked() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(marked_row());
        app.show_all = true;
        let shapes = app_frame(&ctx, &mut app, vec![]);
        assert_eq!(
            rects_filled(
                &shapes,
                workspace_color(settings::Workspace::default().spaces)
            )
            .len(),
            2
        );
        assert_eq!(
            segments_stroked(
                &shapes,
                workspace_color(settings::Workspace::default().alignment)
            )
            .len(),
            2
        );

        app.show_all = false;
        let shapes = app_frame(&ctx, &mut app, vec![]);
        assert!(
            rects_filled(
                &shapes,
                workspace_color(settings::Workspace::default().spaces)
            )
            .is_empty()
        );
        assert!(
            segments_stroked(
                &shapes,
                workspace_color(settings::Workspace::default().alignment)
            )
            .is_empty()
        );
    }

    #[test]
    fn the_workspace_colours_reach_the_canvas() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.settings.workspace.background = [10, 20, 30];
        app.settings.workspace.spaces = [1, 2, 3];
        app.settings.workspace.alignment = [4, 5, 6];
        app.editor = Editor::from_math(marked_row());
        app.show_all = true;
        let shapes = app_frame(&ctx, &mut app, vec![]);
        assert!(
            !rects_filled(&shapes, Color32::from_rgb(10, 20, 30)).is_empty(),
            "the sheet takes the background preference"
        );
        assert_eq!(rects_filled(&shapes, Color32::from_rgb(1, 2, 3)).len(), 2);
        assert_eq!(
            segments_stroked(&shapes, Color32::from_rgb(4, 5, 6)).len(),
            2
        );
    }

    #[test]
    fn the_empty_slot_outline_takes_its_colour_and_width() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.settings.workspace.empty_slot = [7, 8, 9];
        app.settings.workspace.empty_slot_width = 3.0;
        app.editor = Editor::new();
        app.editor.insert_template(mt_edit::Template::Fraction);
        let shapes = app_frame(&ctx, &mut app, vec![]);
        let mut widths = Vec::new();
        for clipped in &shapes {
            collect_strokes(&clipped.shape, Color32::from_rgb(7, 8, 9), &mut widths);
        }
        assert!(!widths.is_empty(), "空槽轮廓用工作区颜色");
        assert!(
            widths.iter().all(|width| (*width - 3.0).abs() < 1e-6),
            "空槽轮廓用工作区线宽: {widths:?}"
        );
    }

    fn collect_strokes(shape: &egui::epaint::Shape, color: Color32, widths: &mut Vec<f32>) {
        match shape {
            egui::epaint::Shape::LineSegment { stroke, .. } if stroke.color == color => {
                widths.push(stroke.width);
            }
            egui::epaint::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_strokes(shape, color, widths);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn the_canvas_paints_a_background_for_every_slot_in_nesting_view() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(mt_tex::parse("\\frac{a+b}{c+d}").expect("parses"));
        app.show_nesting = true;
        let shapes = app_frame(&ctx, &mut app, vec![]);
        assert_eq!(
            rects_filled(&shapes, MT_NESTING).len(),
            2,
            "分子行与分母行各一块背景"
        );

        app.show_nesting = false;
        let shapes = app_frame(&ctx, &mut app, vec![]);
        assert!(rects_filled(&shapes, MT_NESTING).is_empty());
    }

    #[test]
    fn turning_the_ruler_off_gives_the_canvas_the_band_back() {
        let rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 600.0));
        assert_eq!(canvas_plot(rect, true).top(), RULER_HEIGHT);
        assert_eq!(canvas_plot(rect, false).top(), 0.0);
        // The equation keeps its inset from the canvas's own top edge.
        let plotted = canvas_plot(rect, false);
        assert_eq!(
            canvas_origin(plotted, 20.0).y,
            plotted.top() + CANVAS_MARGIN + 20.0
        );
    }

    #[test]
    fn the_ruler_labels_count_its_unit() {
        let names: Vec<&str> = [
            RulerUnit::Point,
            RulerUnit::Inch,
            RulerUnit::Centimetre,
            RulerUnit::Pica,
        ]
        .into_iter()
        .map(RulerUnit::name)
        .collect();
        assert_eq!(names, ["磅", "英寸", "厘米", "派卡"]);

        let points = ruler_ticks(RulerUnit::Point, 1.0, 0.0, 100.0);
        assert_eq!(points[5].label.as_deref(), Some("50"));

        let inches = ruler_ticks(RulerUnit::Inch, 1.0, 0.0, 200.0);
        assert!((inches[5].x - 36.0).abs() < 1e-3);
        assert_eq!(inches[5].label.as_deref(), Some("0.5"));
        assert!((inches[10].x - 72.0).abs() < 1e-3);
        assert_eq!(inches[10].label.as_deref(), Some("1"));

        let centimetres = ruler_ticks(RulerUnit::Centimetre, 1.0, 0.0, 100.0);
        let one = centimetres
            .iter()
            .find(|tick| tick.label.as_deref() == Some("1"))
            .expect("1 厘米处有标签");
        assert!((one.x - 72.0 / 2.54).abs() < 1e-3);

        let picas = ruler_ticks(RulerUnit::Pica, 1.0, 0.0, 100.0);
        let one = picas
            .iter()
            .find(|tick| tick.label.as_deref() == Some("1"))
            .expect("1 派卡处有标签");
        assert!((one.x - 12.0).abs() < 1e-3);
    }

    #[test]
    fn the_ruler_follows_the_canvas_zoom() {
        let plain = ruler_ticks(RulerUnit::Point, 1.0, 0.0, 200.0);
        let doubled = ruler_ticks(RulerUnit::Point, 2.0, 0.0, 200.0);
        assert!((doubled[1].x - plain[1].x * 2.0).abs() < 1e-3);
        assert_eq!(doubled[1].x, 20.0);
        // The labels count layout points, so doubling the zoom leaves them alone.
        assert_eq!(doubled[5].label.as_deref(), Some("50"));
        assert_eq!(plain[5].label.as_deref(), Some("50"));
    }

    #[test]
    fn nesting_view_shades_empty_slots_too() {
        let ctx = headless_context();
        let mut app = headless_app();
        app.editor = Editor::from_math(mt_tex::parse("\\frac{}{}").expect("parses"));
        app.show_nesting = true;
        let shapes = app_frame(&ctx, &mut app, vec![]);
        assert_eq!(rects_filled(&shapes, MT_NESTING).len(), 2, "空槽位也画背景");
    }

    #[test]
    fn show_all_reaches_the_slots_of_a_template() {
        let math = mt_tex::parse("\\frac{a\\quad b}{c}").expect("parses");
        let (_, anchors) = layout_with_anchors(&math, &app_metrics(), &LayoutStyle::display(12.0));
        let marks = display_marks(&math, &anchors);
        assert_eq!(marks.len(), 1, "分子行里的 quad 空格");
        let DisplayMark::Space { baseline, .. } = marks[0] else {
            panic!("expected a space mark");
        };
        assert!(baseline < 0.0, "分子的基線在根行基线之上");
    }

    #[test]
    fn the_view_settings_stay_out_of_the_exports() {
        let mut app = headless_app();
        app.editor = Editor::from_math(marked_row());
        let svg = app.preset_bytes(Format::Svg).expect("svg");
        let png = app.preset_bytes(Format::Png).expect("png");
        app.show_all = true;
        app.show_nesting = true;
        app.set_zoom(4.0);
        assert_eq!(app.preset_bytes(Format::Svg).expect("svg"), svg);
        assert_eq!(app.preset_bytes(Format::Png).expect("png"), png);
    }

    #[test]
    fn the_view_menu_toggles_show_all() {
        let ctx = headless_context();
        let mut app = headless_app();
        app_frame(&ctx, &mut app, vec![]);
        let menu = label_center(&app_frame(&ctx, &mut app, vec![]), "视图").expect("视图菜单");
        click(&ctx, &mut app, menu);
        let item = label_center(
            &app_frame(&ctx, &mut app, vec![]),
            "显示全部 (Ctrl+Shift+Y)",
        )
        .expect("显示全部菜单项");
        click(&ctx, &mut app, item);
        assert!(app.show_all);
        let _ = app_frame(&ctx, &mut app, vec![]);
    }

    #[test]
    fn the_file_menu_offers_every_picture_export() {
        let ctx = headless_context();
        let mut app = headless_app();
        app_frame(&ctx, &mut app, vec![]);
        let menu = label_center(&app_frame(&ctx, &mut app, vec![]), "文件").expect("文件菜单");
        click(&ctx, &mut app, menu);
        let shapes = app_frame(&ctx, &mut app, vec![]);
        for label in ["导出 SVG", "导出 PNG", "导出 EMF", "导出 EPS"] {
            assert!(
                label_center(&shapes, label).is_some(),
                "缺少 {label} 菜单项"
            );
        }
    }

    /// The shapes of the menu named `title`, opened by clicking its button.
    ///
    /// A menu stays open until it is closed, so an earlier frame's menu is put away with Escape
    /// first, or clicking this frame's button would only close that one.
    fn opened_menu(
        ctx: &egui::Context,
        app: &mut App,
        title: &str,
    ) -> Vec<egui::epaint::ClippedShape> {
        app_frame(ctx, app, vec![]);
        app_frame(
            ctx,
            app,
            vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        let menu = label_center(&app_frame(ctx, app, vec![]), title)
            .unwrap_or_else(|| panic!("{title}菜单"));
        click(ctx, app, menu);
        app_frame(ctx, app, vec![])
    }

    #[test]
    fn the_style_menu_keeps_the_ink_picker() {
        let ctx = headless_context();
        let mut app = headless_app();
        let shapes = opened_menu(&ctx, &mut app, "样式");
        let colour = label_center(&shapes, "颜色…").expect("样式菜单的颜色项");
        click(&ctx, &mut app, colour);
        let shapes = app_frame(&ctx, &mut app, vec![]);
        assert!(text_starts_with(&shapes, "R "), "颜色项打开拾色器");
    }

    #[test]
    fn each_help_item_reports_its_explanation() {
        let ctx = headless_context();
        let mut app = headless_app();
        for (item, explanation) in [
            ("怎么输入", "直接敲字符即入公式"),
            ("方向键怎么走", "左右键在项间移动并进出槽位"),
            ("面板怎么用", "工具栏每个按钮是一个面板"),
        ] {
            let shapes = opened_menu(&ctx, &mut app, "帮助");
            let pos = label_center(&shapes, item).unwrap_or_else(|| panic!("帮助菜单缺少“{item}”"));
            click(&ctx, &mut app, pos);
            let message = app
                .message
                .as_ref()
                .unwrap_or_else(|| panic!("点击“{item}”没有写下说明"));
            assert!(
                matches!(message.kind, MessageKind::Report),
                "“{item}”按普通消息显示"
            );
            assert!(
                message.text.contains(explanation),
                "“{item}”的说明是 {}",
                message.text
            );
            let shown = message.text.clone();
            let shapes = app_frame(&ctx, &mut app, vec![]);
            assert!(
                label_center(&shapes, &shown).is_some(),
                "“{item}”的说明没有显示在状态栏"
            );
            app_frame(&ctx, &mut app, vec![]);
            assert_eq!(
                app.message.as_ref().map(|message| message.text.as_str()),
                Some(shown.as_str()),
                "“{item}”的说明应保持到下一条消息"
            );
        }
    }

    #[test]
    fn the_zoom_menu_shows_the_keys_from_the_table() {
        let ctx = headless_context();
        let mut app = headless_app();
        let shapes = opened_menu(&ctx, &mut app, "视图");
        let zoom = label_center(&shapes, "缩放").expect("缩放子菜单");
        click(&ctx, &mut app, zoom);
        let shapes = app_frame(&ctx, &mut app, vec![]);
        for level in [
            "100% (Ctrl+1)",
            "200% (Ctrl+2)",
            "400% (Ctrl+4)",
            "800% (Ctrl+8)",
        ] {
            assert!(label_center(&shapes, level).is_some(), "缺少“{level}”");
        }
        app.settings
            .shortcuts
            .set(
                shortcuts::entries()
                    .iter()
                    .position(|entry| entry.id == "zoom.200")
                    .expect("zoom.200 在表里"),
                Some(shortcuts::Chord::parse("Ctrl+K").expect("a chord")),
                false,
            )
            .expect("the chord is free");
        let shapes = opened_menu(&ctx, &mut app, "视图");
        let zoom = label_center(&shapes, "缩放").expect("缩放子菜单");
        click(&ctx, &mut app, zoom);
        let shapes = app_frame(&ctx, &mut app, vec![]);
        assert!(
            label_center(&shapes, "200% (Ctrl+K)").is_some(),
            "改键位后缩放菜单跟着变"
        );
        assert!(label_center(&shapes, "200% (Ctrl+2)").is_none());
    }

    #[test]
    fn the_zoom_menu_starts_on_two_hundred_percent() {
        let ctx = headless_context();
        let mut app = headless_app();
        let selection = ctx.global_style().visuals.selection.bg_fill;
        assert_eq!(
            zoom_row_fill(&ctx, &mut app, "200% (Ctrl+2)"),
            Some(selection),
            "启动时 200% 带选中底色"
        );
        assert_ne!(
            zoom_row_fill(&ctx, &mut app, "100% (Ctrl+1)"),
            Some(selection),
            "启动时 100% 不带选中底色"
        );
        app.run_window_command(shortcuts::Command::Zoom100);
        assert_eq!(
            zoom_row_fill(&ctx, &mut app, "100% (Ctrl+1)"),
            Some(selection),
            "切到 100% 后选中底色跟到 100%"
        );
        assert_ne!(
            zoom_row_fill(&ctx, &mut app, "200% (Ctrl+2)"),
            Some(selection)
        );
    }

    #[test]
    fn the_menus_hint_the_keys_assigned_to_commands_without_a_factory_key() {
        let ctx = headless_context();
        let mut app = headless_app();
        // (menu, item, ID, chord assigned to it)
        let items = [
            ("文件", "另存为…", "file.save-as", "Ctrl+Alt+S"),
            ("编辑", "清空", "edit.clear", "Ctrl+Alt+E"),
            ("编辑", "插入符号…", "edit.insert-symbols", "Ctrl+Alt+I"),
            (
                "格式",
                "在等号处对齐",
                "format.align-at-relation",
                "Ctrl+Alt+Q",
            ),
            (
                "格式",
                "在小数点处对齐",
                "format.align-at-decimal",
                "Ctrl+Alt+D",
            ),
            ("格式", "重置微调", "nudge.reset", "Ctrl+Alt+N"),
        ];
        for menu in ["文件", "编辑", "格式"] {
            let shapes = opened_menu(&ctx, &mut app, menu);
            for (item_menu, item, ..) in items {
                if item_menu == menu {
                    assert!(
                        label_center(&shapes, item).is_some(),
                        "{item} 不带键位时只有名称"
                    );
                }
            }
        }
        let entry = |id: &str| {
            shortcuts::entries()
                .iter()
                .position(|entry| entry.id == id)
                .unwrap_or_else(|| panic!("{id} 在表里"))
        };
        for (.., id, chord) in items {
            let chord = shortcuts::Chord::parse(chord).expect("a chord");
            app.settings
                .shortcuts
                .set(entry(id), Some(chord), false)
                .expect("the chord is free");
        }
        for menu in ["文件", "编辑", "格式"] {
            let shapes = opened_menu(&ctx, &mut app, menu);
            for (item_menu, item, _, chord) in items {
                if item_menu != menu {
                    continue;
                }
                let hint = format!("{item} ({chord})");
                assert!(
                    label_center(&shapes, &hint).is_some(),
                    "分配后 {menu} 菜单应显示“{hint}”"
                );
                assert!(
                    label_center(&shapes, item).is_none(),
                    "不该再有裸名称“{item}”"
                );
            }
        }
        app.settings
            .shortcuts
            .set(entry("nudge.reset"), None, false)
            .expect("removing is free");
        let shapes = opened_menu(&ctx, &mut app, "格式");
        assert!(
            label_center(&shapes, "重置微调").is_some(),
            "移除键位后只剩名称"
        );
    }
}

#[cfg(test)]
mod cross_slot_tests {
    use super::test_support::{headless_app, key_event};
    use super::*;
    use mt_core::{Node, Path};

    const SIZE: f32 = 18.0;
    const NUDGE_STEP: i32 = 32;

    fn shift() -> egui::Modifiers {
        egui::Modifiers::SHIFT
    }

    fn anchors_of(editor: &Editor) -> Vec<RowAnchor> {
        let metrics = FaceMetrics::parse(MATH_FONT, 0).expect("font parses");
        let style = LayoutStyle::display(f64::from(SIZE));
        layout_with_anchors(editor.math(), &metrics, &style).1
    }

    fn anchor_at<'a>(anchors: &'a [RowAnchor], path: &Path) -> &'a RowAnchor {
        anchors
            .iter()
            .find(|anchor| anchor.path == *path)
            .unwrap_or_else(|| {
                panic!(
                    "{path} is not anchored among {:?}",
                    anchors
                        .iter()
                        .map(|a| a.path.to_string())
                        .collect::<Vec<_>>()
                )
            })
    }

    /// 根行是 `x`、分式（分子 `ab`，分母 `cd`）、`y`，光标在分子行尾。
    fn fraction_editor() -> Editor {
        let mut editor = Editor::from_math(mt_tex::parse("x\\frac{ab}{cd}y").expect("parses"));
        editor.set_cursor(Cursor {
            path: Path::root().child(1).child(0),
            index: 2,
        });
        editor
    }

    fn press(editor: &mut Editor, key: egui::Key, modifiers: egui::Modifiers) -> bool {
        apply_editor_keys(editor, &[key_event(key, modifiers)], NUDGE_STEP)
    }

    #[test]
    fn shift_down_and_up_grow_and_shrink_the_selection_across_a_fraction() {
        let mut editor = fraction_editor();
        press(&mut editor, egui::Key::ArrowDown, shift());
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        press(&mut editor, egui::Key::ArrowUp, shift());
        assert_eq!(editor.selection(), None);
    }

    #[test]
    fn the_plain_and_control_bindings_of_the_arrows_keep_their_meaning() {
        let mut editor = fraction_editor();
        press(&mut editor, egui::Key::ArrowDown, egui::Modifiers::NONE);
        assert_eq!(editor.cursor().path, Path::root().child(1).child(1));
        assert_eq!(editor.selection(), None, "a plain arrow clears the anchor");

        let mut editor = fraction_editor();
        press(&mut editor, egui::Key::ArrowDown, shift());
        assert!(press(
            &mut editor,
            egui::Key::ArrowDown,
            egui::Modifiers::COMMAND
        ));
        let Some(Node::Row(root)) = editor.math().node_at(&Path::root()) else {
            panic!("expected a row");
        };
        assert!(
            matches!(&root[1], Node::Styled(styled) if styled.nudge.is_some()),
            "Ctrl+Down nudges the selected fraction"
        );
    }

    #[test]
    fn the_highlight_covers_the_whole_tall_fraction() {
        let mut editor = fraction_editor();
        press(&mut editor, egui::Key::ArrowDown, shift());
        let anchors = anchors_of(&editor);
        let span = selection_span(&editor, &anchors, Pos2::ZERO, SIZE).expect("a span");
        let root = anchor_at(&anchors, &Path::root());
        assert!(span.width() > 0.0 && span.height() > 0.0);
        let baseline = root.origin.1 as f32;
        assert!(
            span.top() <= baseline - root.height as f32 + 0.01,
            "{span:?} {root:?}"
        );
        assert!(
            span.bottom() >= baseline + root.depth as f32 - 0.01,
            "{span:?} {root:?}"
        );
        let (left, right) = (
            (root.origin.0 + root.offsets[1]) as f32,
            (root.origin.0 + root.offsets[2]) as f32,
        );
        assert!((span.left() - left).abs() < 0.01 && (span.right() - right).abs() < 0.01);
        assert!(
            span.height() > SIZE * 1.1,
            "taller than a line of text: {}",
            span.height()
        );
    }

    #[test]
    fn an_in_row_selection_keeps_the_text_line_highlight() {
        let mut editor = fraction_editor();
        editor.set_cursor(Cursor {
            path: Path::root(),
            index: 2,
        });
        editor.extend_to(Cursor {
            path: Path::root(),
            index: 3,
        });
        let anchors = anchors_of(&editor);
        let span = selection_span(&editor, &anchors, Pos2::ZERO, SIZE).expect("a span");
        let root = anchor_at(&anchors, &Path::root());
        let baseline = root.origin.1 as f32;
        assert_eq!(span.top(), baseline - SIZE * 0.85);
        assert_eq!(span.bottom(), baseline + SIZE * 0.25);
    }

    /// `x` 加一个分式加 `y`，在根行里选中 `start..end` 并用 Ctrl 加下方向键微调它。
    fn nudged_in_row(start: usize, end: usize) -> Editor {
        let mut editor = Editor::from_math(mt_tex::parse("x\\frac{ab}{cd}y").expect("parses"));
        editor.set_cursor(Cursor {
            path: Path::root(),
            index: start,
        });
        editor.extend_to(Cursor {
            path: Path::root(),
            index: end,
        });
        assert!(press(
            &mut editor,
            egui::Key::ArrowDown,
            egui::Modifiers::COMMAND
        ));
        assert_eq!(editor.selection(), Some((start, end)));
        editor
    }

    #[test]
    fn an_in_row_selection_of_a_nudged_character_keeps_the_text_line_highlight() {
        let editor = nudged_in_row(0, 1);
        let anchors = anchors_of(&editor);
        let span = selection_span(&editor, &anchors, Pos2::ZERO, SIZE).expect("a span");
        let root = anchor_at(&anchors, &Path::root());
        let baseline = root.origin.1 as f32;
        assert_eq!(span.top(), baseline - SIZE * 0.85);
        assert_eq!(span.bottom(), baseline + SIZE * 0.25);
    }

    #[test]
    fn the_highlight_of_a_nudged_fraction_still_covers_it() {
        let editor = nudged_in_row(1, 2);
        let anchors = anchors_of(&editor);
        let span = selection_span(&editor, &anchors, Pos2::ZERO, SIZE).expect("a span");
        let root = anchor_at(&anchors, &Path::root());
        let baseline = root.origin.1 as f32;
        assert!(span.top() <= baseline - root.height as f32 + 0.01);
        assert!(span.bottom() >= baseline + root.depth as f32 - 0.01);
    }

    /// 某一行的第 `index` 个插入点在画布上的位置。
    fn caret_point(anchors: &[RowAnchor], path: &Path, index: usize) -> Pos2 {
        let anchor = anchor_at(anchors, path);
        Pos2::new(
            (anchor.origin.0 + anchor.offsets[index]) as f32,
            anchor.origin.1 as f32,
        )
    }

    #[test]
    fn dragging_from_a_numerator_into_the_denominator_selects_the_fraction() {
        let mut editor = fraction_editor();
        let anchors = anchors_of(&editor);
        let numerator = Path::root().child(1).child(0);
        let denominator = Path::root().child(1).child(1);
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            caret_point(&anchors, &numerator, 1),
            PointerPhase::Press,
        );
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            caret_point(&anchors, &denominator, 2),
            PointerPhase::Drag,
        );
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        assert!(selection_span(&editor, &anchors, Pos2::ZERO, SIZE).is_some());

        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            caret_point(&anchors, &numerator, 2),
            PointerPhase::Drag,
        );
        assert_eq!(
            editor.selection(),
            Some((1, 2)),
            "back inside the numerator"
        );
        assert_eq!(editor.selection_target().unwrap().0, numerator);
    }

    #[test]
    fn a_cross_slot_selection_can_be_carried_to_the_small_bar() {
        let mut editor = fraction_editor();
        let anchors = anchors_of(&editor);
        let numerator = Path::root().child(1).child(0);
        let denominator = Path::root().child(1).child(1);
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            caret_point(&anchors, &numerator, 0),
            PointerPhase::Press,
        );
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            caret_point(&anchors, &denominator, 2),
            PointerPhase::Drag,
        );
        let span = selection_span(&editor, &anchors, Pos2::ZERO, SIZE).expect("a span");
        let carried = selection_at_press(&editor, &anchors, Pos2::ZERO, SIZE, span.center())
            .expect("a press on the highlight carries the selection");
        assert_eq!(mt_tex::to_latex(&carried).value, "\\frac{ab}{cd}");
        assert!(
            selection_at_press(
                &editor,
                &anchors,
                Pos2::ZERO,
                SIZE,
                Pos2::new(9000.0, 9000.0)
            )
            .is_none()
        );
    }

    #[test]
    fn a_drag_between_matrix_cells_highlights_the_whole_matrix() {
        let mut editor = Editor::from_math(
            mt_tex::parse("p\\begin{matrix}a&b\\\\c&d\\end{matrix}").expect("parses"),
        );
        let anchors = anchors_of(&editor);
        let first = Path::root().child(1).child(0);
        let last = Path::root().child(1).child(3);
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            caret_point(&anchors, &first, 0),
            PointerPhase::Press,
        );
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            caret_point(&anchors, &last, 1),
            PointerPhase::Drag,
        );
        assert_eq!(editor.selection_target(), Some((Path::root(), 1, 2)));
        let span = selection_span(&editor, &anchors, Pos2::ZERO, SIZE).expect("a span");
        let root = anchor_at(&anchors, &Path::root());
        assert!(span.width() > 0.0);
        assert!(span.top() <= root.origin.1 as f32 - root.height as f32 + 0.01);
        assert!(span.bottom() >= root.origin.1 as f32 + root.depth as f32 - 0.01);
        // 两行单元格的内容都在高亮之内。
        for cell in 0..4 {
            let path = Path::root().child(1).child(cell);
            assert!(span.contains(caret_point(&anchors, &path, 0) + egui::vec2(0.5, 0.0)));
        }
    }

    #[test]
    fn a_drag_between_nested_slots_highlights_the_row_that_holds_both() {
        let mut editor =
            Editor::from_math(mt_tex::parse("\\frac{a\\frac{bb}{cc}}{dd}").expect("parses"));
        let anchors = anchors_of(&editor);
        let outer_numerator = Path::root().child(0).child(0);
        let inner_numerator = outer_numerator.child(1).child(0);
        let outer_denominator = Path::root().child(0).child(1);
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            caret_point(&anchors, &inner_numerator, 0),
            PointerPhase::Press,
        );
        let inner_denominator = outer_numerator.child(1).child(1);
        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            caret_point(&anchors, &inner_denominator, 1),
            PointerPhase::Drag,
        );
        assert_eq!(
            editor.selection_target(),
            Some((outer_numerator.clone(), 1, 2))
        );
        let span = selection_span(&editor, &anchors, Pos2::ZERO, SIZE).expect("a span");
        let row = anchor_at(&anchors, &outer_numerator);
        assert!(span.top() <= row.origin.1 as f32 - row.height as f32 + 0.01);
        assert!(span.bottom() >= row.origin.1 as f32 + row.depth as f32 - 0.01);

        apply_pointer(
            &mut editor,
            &anchors,
            Pos2::ZERO,
            caret_point(&anchors, &outer_denominator, 1),
            PointerPhase::Drag,
        );
        assert_eq!(editor.selection_target(), Some((Path::root(), 0, 1)));
        assert!(selection_span(&editor, &anchors, Pos2::ZERO, SIZE).is_some());
    }

    fn selected_app() -> App {
        let mut app = headless_app();
        app.editor = fraction_editor();
        press(&mut app.editor, egui::Key::ArrowDown, shift());
        app.dirty = false;
        app
    }

    #[test]
    fn copying_a_cross_slot_selection_takes_the_whole_template() {
        let mut app = selected_app();
        let copied = std::cell::RefCell::new(String::new());
        app.copy_to(|math| {
            *copied.borrow_mut() = mt_tex::to_latex(math).value;
            Ok(())
        });
        assert_eq!(*copied.borrow(), "\\frac{ab}{cd}");
        assert!(!app.dirty);
    }

    #[test]
    fn cutting_a_cross_slot_selection_leaves_the_text_around_it() {
        let mut app = selected_app();
        let cut = std::cell::RefCell::new(String::new());
        app.cut_to(|math| {
            *cut.borrow_mut() = mt_tex::to_latex(math).value;
            Ok(())
        });
        assert_eq!(*cut.borrow(), "\\frac{ab}{cd}");
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "xy");
        assert!(app.dirty);
        assert!(app.editor.undo());
        assert_eq!(
            mt_tex::to_latex(app.editor.math()).value,
            "x\\frac{ab}{cd}y"
        );
        assert!(app.editor.redo());
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "xy");
    }

    #[test]
    fn clearing_a_cross_slot_selection_deletes_it_without_the_clipboard() {
        let mut app = selected_app();
        app.clear();
        assert_eq!(mt_tex::to_latex(app.editor.math()).value, "xy");
        assert!(app.dirty);
    }

    #[test]
    fn the_style_size_and_nudge_commands_act_on_a_cross_slot_selection() {
        let mut app = selected_app();
        app.apply_style_item(StyleItem::VectorMatrix);
        assert!(app.dirty, "a selection makes the style a document change");
        assert_eq!(current_font(&app.editor), Font::Bold);
        assert!(apply_font_choice(&mut app.editor, Font::Upright));
        assert_eq!(current_font(&app.editor), Font::Upright);
        assert!(apply_style_choice(&mut app.editor, MathStyle::Script));

        app.dirty = false;
        assert!(app.editor.nudge_selection(4, 2));
        app.reset_nudge_selection();
        assert!(app.dirty);
        assert!(app.editor.selection().is_some(), "the selection survives");
    }
}
