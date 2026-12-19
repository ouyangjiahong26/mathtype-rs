//! The commands the ribbon buttons run.
//!
//! Each command reads the selection, does the conversion with the equation crates, and writes the
//! result back into the selection, returning the message the status bar shows.

use std::path::{Path, PathBuf};

use mt_layout::{LayoutStyle, layout};
use mt_render::metrics::FaceMetrics;
use mt_render::{RenderOptions, render_png};
use windows::Win32::Foundation::{DISP_E_MEMBERNOTFOUND, DISP_E_UNKNOWNNAME, E_FAIL, HWND};
use windows::Win32::System::Com::CLSIDFromProgID;
use windows::core::PCWSTR;

use crate::browse::is_equation_prog_id;
use crate::clipboard;
use crate::com::{Object, Variant};
use crate::format_choice::{FormatChoice, FormatScope, FormatSource};
use crate::format_selection::{
    SelectionKind, WD_SELECTION_INLINE_SHAPE, classify_selection, shared_part,
};
use crate::i18n::{Text, t};
use crate::word;

/// The size used when the host reports no usable font size for the selection.
const DEFAULT_SIZE: f64 = 11.0;

/// The smallest font size, in points, the host is believed about.
const MIN_SIZE: f64 = 4.0;

/// The largest font size, in points, the host is believed about.
const MAX_SIZE: f64 = 200.0;

/// The font size to render at: the host's value when it is a usable size, the default otherwise.
///
/// `Selection.Font.Size` is `wdUndefined` (9999999) when the selection mixes sizes, and that is not
/// a size: handing it to the layout engine asks it to lay an equation out that many points tall
/// and, at that magnitude, to allocate until the process aborts. Anything outside the range a font
/// size can have — including `NaN`, which compares false against every bound — falls back to the
/// default instead.
fn render_size(size: Option<f64>) -> f64 {
    usable_size(size).unwrap_or(DEFAULT_SIZE)
}

/// The host's font size, when it is a size the layout engine can be given.
///
/// An equation object inserted at the selection takes this size, so the object and the body text
/// around it are set in the same points. When the host names no usable size the object keeps its
/// own default.
fn usable_size(size: Option<f64>) -> Option<f64> {
    size.filter(|size| size.is_finite() && (MIN_SIZE..=MAX_SIZE).contains(size))
}

/// The font size the host reports for `object`.
fn font_size(object: &Object) -> Option<f64> {
    object
        .get_object("Font")
        .and_then(|font| font.get("Size"))
        .and_then(|size| size.number())
        .ok()
}

/// What a command reports: the message for the status bar, or why it could not run.
pub type Outcome = Result<String, String>;

/// The editor in `directory`, when the installer put it beside the add-in.
fn editor_in(directory: &Path) -> Option<PathBuf> {
    let path = directory.join("mathtype-rs.exe");
    path.is_file().then_some(path)
}

/// The editor installed beside this add-in.
///
/// The installer stages the DLL and the editor in one directory, so the module path is enough.
/// PATH is not consulted: a same-named program elsewhere must not be run for the host.
fn editor_executable() -> Result<PathBuf, String> {
    let directory = crate::icons::library_directory()
        .map_err(|error| format!("cannot find the Word add-in directory: {error}"))?;
    editor_in(&directory).ok_or_else(|| {
        format!(
            "mathtype-rs.exe is not next to the Word add-in ({}). Build the editor beside the DLL or reinstall mathtype-rs.",
            directory.join("mathtype-rs.exe").display()
        )
    })
}

/// Names the step that failed, for the message the user is shown.
pub(crate) fn failed(operation: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |error| format!("{operation}: {error}")
}

/// Puts the equation on the clipboard and pastes it at the selection, trying a few times.
///
/// The clipboard is a shared resource and the paste is only as good as the formats that survive
/// it: when the HTML fragment loses the race, Word pastes the fallback LaTeX text and reports
/// success all the same. A paste that did not grow the document's equations is undone and the
/// pair is tried again.
fn paste_equation(
    application: &Object,
    selection: &Object,
    omml: &str,
    latex: &str,
) -> Result<(), windows::core::Error> {
    let document = word::active_document(application)?;
    let count = |document: &Object| -> Result<i32, windows::core::Error> {
        let equations = word::equations(document)?;
        word::count(&equations)
    };
    let before = count(&document)?;
    let mut last = None;
    for _ in 0..3 {
        let attempt = clipboard::put_equation(omml, latex, None)
            .and_then(|_| selection.call("Paste", Vec::new()).map(|_| ()))
            .and_then(|_| {
                if count(&document)? == before + 1 {
                    Ok(())
                } else {
                    // The fallback text landed instead of the equation: take the paste back out.
                    let _ = application.call("Undo", Vec::new());
                    Err(windows::core::Error::new(
                        E_FAIL,
                        "the pasted content was the LaTeX fallback text, not an equation",
                    ))
                }
            });
        match attempt {
            Ok(()) => return Ok(()),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(|| {
        windows::core::Error::new(
            E_FAIL,
            "the equation paste did not take after three attempts",
        )
    }))
}

/// What a command appends to its status message when the target format drops fields.
fn loss_warning(report: &mt_core::Report) -> String {
    if report.losses.is_empty() {
        String::new()
    } else {
        format!(
            " (fields not carried: {})",
            mt_core::Loss::fields(&report.losses).join(", ")
        )
    }
}

/// Turns the selected LaTeX into a native Word equation.
pub fn to_equation(application: &Object) -> Outcome {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    if equations_in(&selection)? > 0 {
        return Err("the selection already holds an equation".to_string());
    }
    let latex = selected_latex(&selection)?;
    let math = mt_tex::parse(&latex).map_err(|error| format!("not LaTeX: {error}"))?;
    let markup = mt_omml::write(&math);
    let warning = loss_warning(&markup.report);
    paste_equation(application, &selection, &markup.value, &latex)
        .map_err(failed("the equation could not be pasted"))?;
    Ok(format!("equation inserted: {latex}{warning}"))
}

/// Turns the selected equation back into LaTeX text.
pub fn to_latex(application: &Object) -> Outcome {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    let equation = word::selected_equation(&selection)
        .map_err(failed("the selection could not be read"))?
        .ok_or_else(|| "the selection does not hold an equation".to_string())?;
    let range = equation
        .get_object("Range")
        .map_err(failed("the equation could not be read"))?;
    let xml = range
        .get_string("WordOpenXML")
        .map_err(failed("the equation could not be read"))?;
    let markup = word::extract_math(&xml)
        .ok_or_else(|| "the equation holds no Office Math markup".to_string())?;
    let math = mt_omml::parse(markup).map_err(|error| format!("unreadable equation: {error}"))?;
    let latex = mt_tex::to_latex(&math);
    let warning = loss_warning(&latex.report);
    word::replace_equation(&equation, &latex.value)
        .map_err(failed("the equation could not be replaced"))?;
    Ok(format!("converted to LaTeX: {}{warning}", latex.value))
}

/// Converts whichever way fits the selection.
pub fn toggle(application: &Object) -> Outcome {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    if word::selected_equation(&selection)
        .map_err(failed("the selection could not be read"))?
        .is_some()
    {
        to_latex(application)
    } else {
        to_equation(application)
    }
}

/// Renders the selected LaTeX to a PNG next to the document.
pub fn export_png(application: &Object) -> Outcome {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    let latex = selected_latex(&selection)?;
    let math = mt_tex::parse(&latex).map_err(|error| format!("not LaTeX: {error}"))?;
    let document =
        word::active_document(application).map_err(failed("the document could not be read"))?;
    let directory = document
        .get_string("Path")
        .map_err(failed("the document could not be read"))?;
    let name = document
        .get_string("Name")
        .map_err(failed("the document could not be read"))?;
    let size = render_size(
        selection
            .get_object("Font")
            .and_then(|font| font.get("Size"))
            .and_then(|size| size.number())
            .ok(),
    );

    let metrics = FaceMetrics::load();
    let style = LayoutStyle::display(size);
    let tree = layout(&math, &metrics, &style);
    let image = render_png(&tree, &style, metrics.faces(), &RenderOptions::default())
        .map_err(|error| format!("the image could not be encoded: {error}"))?;
    let target = image_path(&directory, &name);
    std::fs::write(&target, &image)
        .map_err(|error| format!("{} could not be written: {error}", target.display()))?;
    Ok(format!("image written to {}", target.display()))
}

/// Exports the whole document as a web page directory next to it: `index.html` plus `media/`,
/// formulas as inline MathML.
pub fn export_html(application: &Object) -> Outcome {
    let document =
        word::active_document(application).map_err(failed("the document could not be read"))?;
    let directory = document
        .get_string("Path")
        .map_err(failed("the document could not be read"))?;
    let name = document
        .get_string("Name")
        .map_err(failed("the document could not be read"))?;
    let path = document
        .get_string("FullName")
        .map_err(failed("the document could not be read"))?;
    if path.is_empty() || directory.is_empty() {
        return Err("the document has never been saved".to_owned());
    }
    let bytes =
        std::fs::read(&path).map_err(|error| format!("{path} could not be read: {error}"))?;
    let opened = mt_docx::Document::open(&bytes)
        .map_err(|error| format!("{path} could not be opened: {error}"))?;
    let stem = Path::new(&name).file_stem().map_or_else(
        || "document".to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let target = PathBuf::from(&directory).join(format!("{stem}-web"));
    let (page, losses) = mt_html::export_files(&opened, &mt_html::Options::default(), &target)
        .map_err(|error| format!("the web page could not be written: {error}"))?;
    let warning = if losses.is_empty() {
        String::new()
    } else {
        format!(
            " (fields not carried: {})",
            mt_core::Loss::fields(&losses).join(", ")
        )
    };
    Ok(format!("web page written to {}{warning}", page.display()))
}

/// Batch-converts every formula of the whole document (or of the selection, when there is one)
/// to Office Math (#13).
///
/// The document is read from disk (`FullName`) after a save, converted by the shared
/// `mt-batch` pipeline, and the result is **saved next to** the original as
/// `<名>-converted.docx`, never in place — the host keeps the original open. A selection that is
/// neither collapsed nor the whole document is marked with a temporary bookmark
/// (`MTRSBatchScope`), whose byte range in `word/document.xml` becomes the pipeline's scope; the
/// bookmark itself stays in the output and can be deleted there. When no bookmark can be placed
/// or found, the whole document is converted.
pub fn batch_convert(application: &Object) -> Outcome {
    let document =
        word::active_document(application).map_err(failed("the document could not be read"))?;
    let directory = document
        .get_string("Path")
        .map_err(failed("the document could not be read"))?;
    let name = document
        .get_string("Name")
        .map_err(failed("the document could not be read"))?;
    let full_name = document
        .get_string("FullName")
        .map_err(failed("the document could not be read"))?;
    if full_name.is_empty() || directory.is_empty() {
        return Err("the document has never been saved".to_owned());
    }

    // Selection scope, best effort: a real sub-selection is bookmarked so the pipeline can cut
    // its range out of the document's markup. Any failure here falls back to the whole document.
    let mut scoped = false;
    if let Ok(selection) = word::selection(application) {
        let bounds = (selection.get_i32("Start"), selection.get_i32("End"));
        let content = document
            .get_object("Content")
            .map_err(failed("the document could not be read"))?;
        let whole = (content.get_i32("Start"), content.get_i32("End"));
        if let (Ok(start), Ok(end), Ok(content_start), Ok(content_end)) =
            (bounds.0, bounds.1, whole.0, whole.1)
        {
            let partial = start != end && !(start == content_start && end == content_end);
            if partial
                && selection
                    .get_object("Bookmarks")
                    .and_then(|bookmarks| {
                        bookmarks.call_object("Add", vec![Variant::bstr(SCOPE_BOOKMARK)])
                    })
                    .is_ok()
            {
                scoped = true;
            }
        }
    }
    // The bookmark only exists on disk once the document is saved; saving is what a batch run
    // wants anyway. `Saved` being false only means the disk copy is stale.
    let saved = document
        .get("Saved")
        .and_then(|value| value.number())
        .map(|value| value != 0.0)
        .unwrap_or(false);
    if !saved {
        document
            .call("Save", Vec::new())
            .map_err(failed("the document could not be saved"))?;
    }

    let bytes = std::fs::read(&full_name)
        .map_err(|error| format!("{full_name} could not be read: {error}"))?;
    let scope = scope_of(&bytes, scoped);
    let directory = PathBuf::from(&directory);
    let options = mt_batch::Options {
        format: mt_batch::TargetFormat::OMath,
        mode: mt_batch::Mode::Replace,
        dpi: mt_batch::DEFAULT_DPI,
        size: mt_batch::DEFAULT_SIZE,
        export_dir: directory.clone(),
        scope,
    };
    let outcome = mt_batch::run(&bytes, &options, &mut |_| true)
        .map_err(|error| t!(Text::BatchFailed, error = error))?;
    let report = &outcome.report;

    let stem = Path::new(&name).file_stem().map_or_else(
        || "document".to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let target = directory.join(format!("{stem}-converted.docx"));
    if let Some(docx) = &outcome.docx {
        std::fs::write(&target, docx)
            .map_err(|error| format!("{} could not be written: {error}", target.display()))?;
    }
    let report_path = directory.join(format!("{stem}-batch-report.txt"));
    std::fs::write(&report_path, report.to_text())
        .map_err(|error| format!("{} could not be written: {error}", report_path.display()))?;

    let scope_note = if scoped {
        t!(Text::BatchScopeSelection)
    } else {
        t!(Text::BatchScopeDocument)
    };
    Ok(t!(
        Text::BatchSummary,
        scope = scope_note,
        total = report.total,
        succeeded = report.succeeded,
        failed = report.failures.len(),
        docx = target.display(),
        report = report_path.display()
    ))
}

/// The name of the bookmark that marks a selection's scope.
const SCOPE_BOOKMARK: &str = crate::bookmarks::BATCH_SCOPE_BOOKMARK;

/// The byte range of the scope bookmark in `word/document.xml`, when it is there and whole.
///
/// The pipeline works on the file's markup, and a bookmark is the one marker that survives the
/// round trip through the host's save. When anything about it cannot be found, `None` means the
/// whole document; batch conversion keeps that fallback, while the format command does not.
fn scope_of(bytes: &[u8], scoped: bool) -> Option<(usize, usize)> {
    if !scoped {
        return None;
    }
    let document = mt_docx::Document::open(bytes).ok()?;
    let range = crate::bookmarks::batch_scope_range(document.document_xml())?;
    Some((range.start, range.end))
}

/// The class of the object server that provides the embedded equation.
const OBJECT_SERVER: &str = "MathTypeRs.Equation.1";

/// Whether the object server is registered at all.
///
/// The class id is looked up the way any client would, so a server installed for another user or
/// not installed at all is reported before the host is asked to create the object.
fn object_server_registered() -> bool {
    let class: Vec<u16> = OBJECT_SERVER
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: the name is NUL terminated.
    unsafe { CLSIDFromProgID(PCWSTR(class.as_ptr())) }.is_ok()
}

/// What to say when the object server is not there.
fn missing_object_server() -> String {
    format!(
        "the {OBJECT_SERVER} object server is not registered; this is a per-user (lite) install. \
         Re-run the installer and choose all users."
    )
}

/// Inserts the selected LaTeX as an inline equation object (ADR 0007's 内联公式).
///
/// With LaTeX selected, the object takes the selection's place. With nothing selected, an empty
/// object is inserted and activated, so the editor opens on it right away.
pub fn insert_inline_equation(application: &Object) -> Outcome {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    // An inline equation is set in the body text's own size. The size is read before the
    // selection is replaced, because deleting the source takes the font it was set in with it.
    let size = usable_size(font_size(&selection));
    match selected_latex(&selection) {
        Ok(latex) => insert_object_with(&selection, &latex, size)
            .map(|_| format!("equation object inserted: {latex}")),
        Err(error) if error == NOTHING_SELECTED => {
            let shape = insert_object_with(&selection, "", size)?;
            activate(&shape)?;
            Ok("empty equation object inserted and opened in its editor".to_string())
        }
        Err(error) => Err(error),
    }
}

/// Inserts the selected LaTeX as a display equation object (ADR 0007's 行间公式): the object
/// alone in its paragraph, the paragraph centred, the text that shared the paragraph moved into
/// paragraphs of its own above and below. With nothing selected, an empty object is inserted and
/// opened in its editor, the same as the inline command.
pub fn insert_display_equation(application: &Object) -> Outcome {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    match selected_latex(&selection) {
        Ok(latex) => {
            let shape = insert_object_with(&selection, &latex, None)?;
            isolate_paragraph(&shape)?;
            Ok(format!("display equation object inserted: {latex}"))
        }
        Err(error) if error == NOTHING_SELECTED => {
            let shape = insert_object_with(&selection, "", None)?;
            isolate_paragraph(&shape)?;
            activate(&shape)?;
            Ok("empty display equation object inserted and opened in its editor".to_string())
        }
        Err(error) => Err(error),
    }
}

/// Inserts `latex` as an embedded equation object at the selection, returning the shape.
///
/// The document then holds a real OLE object rather than a picture of an equation: double-clicking
/// it opens the editor that owns it, and saving there writes the edited equation back into the
/// object, and so into the document.
fn insert_object_with(
    selection: &Object,
    latex: &str,
    size_points: Option<f64>,
) -> Result<Object, String> {
    // A host asked for an object class that is not registered may show a dialog and wait, so the
    // class is looked up before the host is asked to create anything.
    if !object_server_registered() {
        return Err(missing_object_server());
    }
    // The object is created before anything can be handed to it, so the source is left on the
    // clipboard for its server to pick up as it starts; it is given the source properly below. It
    // is also what puts the source back when a step below fails, so it is filled before the source
    // can be cleared.
    clipboard::put_latex(latex, size_points)
        .map_err(failed("the clipboard could not be filled"))?;
    // The object takes the place of the source text.
    selection
        .call("Delete", Vec::new())
        .map_err(failed("the selection could not be cleared"))?;
    let shapes = selection
        .get_object("InlineShapes")
        .map_err(failed("the selection could not be reached"))?;
    let shape = match shapes.call_object(
        "AddOLEObject",
        vec![
            Variant::bstr(OBJECT_SERVER),
            Variant::missing(),
            Variant::boolean(false),
            Variant::boolean(false),
        ],
    ) {
        Ok(shape) => shape,
        Err(error) => {
            // The source was cleared before the object could be created, so it has to be put back
            // before the error is reported.
            return Err(format!(
                "the {OBJECT_SERVER} object server could not be started: {error}; run install.ps1 in apps/ole-server{}",
                restore_source(selection)
            ));
        }
    };
    // Only an object that took and stored the equation counts as inserted; otherwise the object is
    // removed and the source put back, so the document is not left with an empty object in place of
    // the equation.
    if let Err(error) = hand_over(&shape, latex, size_points) {
        let _ = shape.call("Delete", Vec::new());
        return Err(format!("{error}{}", restore_source(selection)));
    }
    Ok(shape)
}

/// Opens the equation object in the editor that owns it: the same activation a double-click
/// performs, through the object server registered for the class.
fn activate(shape: &Object) -> Result<(), String> {
    shape
        .get_object("OLEFormat")
        .and_then(|format| format.call("Activate", Vec::new()))
        .map(|_| ())
        .map_err(|error| {
            format!(
                "the equation could not be opened in its editor: {error}; run install.ps1 in apps/ole-server"
            )
        })
}

/// Puts `shape` alone in a centred paragraph.
///
/// A paragraph break before the shape's range moves the text in front of it into a paragraph of
/// its own; one after the range moves the text behind it likewise. Each is typed only when there
/// is such text: the paragraph's range ends with its mark, so a shape ending one character before
/// that is the paragraph's last content.
fn isolate_paragraph(shape: &Object) -> Result<(), String> {
    let range = shape
        .get_object("Range")
        .map_err(failed("the equation could not be read"))?;
    let positions = |name: &str| {
        range
            .get(name)
            .and_then(|value| value.number())
            .map_err(failed("the equation could not be read"))
    };
    let (start, end) = (positions("Start")?, positions("End")?);
    let paragraph = range
        .get_object("Paragraphs")
        .and_then(|paragraphs| word::item(&paragraphs, 1))
        .map_err(failed("the paragraph could not be read"))?;
    let paragraph_range = paragraph
        .get_object("Range")
        .map_err(failed("the paragraph could not be read"))?;
    let bounds = |name: &str| {
        paragraph_range
            .get(name)
            .and_then(|value| value.number())
            .map_err(failed("the paragraph could not be read"))
    };
    let (paragraph_start, paragraph_end) = (bounds("Start")?, bounds("End")?);
    if start > paragraph_start {
        range
            .call("InsertParagraphBefore", Vec::new())
            .map_err(failed("the paragraph could not be split"))?;
    }
    if end < paragraph_end - 1.0 {
        range
            .call("InsertParagraphAfter", Vec::new())
            .map_err(failed("the paragraph could not be split"))?;
    }
    // wdAlignParagraphCenter
    paragraph
        .get_object("Format")
        .and_then(|format| format.put("Alignment", Variant::i32(1)))
        .map_err(failed("the paragraph could not be centred"))
}

/// Puts the source text back from the clipboard after a failure, and says what happened.
///
/// The LaTeX was left on the clipboard before the source was cleared, so pasting it restores the
/// user's text. The message records whether that worked, because a failure that could not be undone
/// has to be told apart from one that was.
fn restore_source(selection: &Object) -> String {
    match selection.call("Paste", Vec::new()) {
        Ok(_) => "; the source text was put back".to_string(),
        Err(error) => format!(
            "; the source text could not be put back and is still on the clipboard ({error})"
        ),
    }
}

/// Hands the source to the object server and asks it to store it.
///
/// Until this happens the object holds no equation, so it is part of inserting one rather than a
/// later step. Both steps have to succeed and both members have to exist: an object that cannot
/// take the source, or has nowhere to store it, is not handed the source at all, so a failure here
/// is told apart from a success instead of being reported as one.
fn hand_over(shape: &Object, latex: &str, size_points: Option<f64>) -> Result<(), String> {
    let format = shape
        .get_object("OLEFormat")
        .map_err(failed("the equation object could not be reached"))?;
    let server = format
        .get_object("Object")
        .map_err(failed("the equation object has no server"))?;
    match server.call("SetLatex", vec![Variant::bstr(latex)]) {
        Ok(_) => {}
        Err(error) if absent_member(&error) => {
            return Err(
                "the equation object does not accept LaTeX (no SetLatex member)".to_string(),
            );
        }
        Err(error) => return Err(failed("the equation object did not take the LaTeX")(error)),
    }
    if let Some(points) = size_points {
        match server.call("SetSizePoints", vec![Variant::r8(points)]) {
            Ok(_) => {}
            Err(error) if absent_member(&error) => {
                return Err(
                    "the equation object does not take a size (no SetSizePoints member)"
                        .to_string(),
                );
            }
            Err(error) => {
                return Err(failed("the equation object did not take the size")(error));
            }
        }
    }
    match server.call("Save", Vec::new()) {
        Ok(_) => {}
        Err(error) if absent_member(&error) => {
            return Err(
                "the equation object has nowhere to store the equation (no Save member)"
                    .to_string(),
            );
        }
        Err(error) => return Err(failed("the equation object could not be stored")(error)),
    }
    fit_shape_to_equation(shape, &server)
}

/// Size the host's shape box to the picture the object actually draws, in points.
///
/// Word sizes an embedded object from the extent it read when the object was created. Changing the
/// object's own size afterwards leaves that box alone, and the picture is then stretched to fill
/// it, which is how an equation set at 12 points still looked like 18. Setting the inline shape's
/// width and height makes the host ask the object for its size again.
fn fit_shape_to_equation(shape: &Object, server: &Object) -> Result<(), String> {
    let reported = server
        .call("GetSize", Vec::new())
        .map_err(failed("the equation object did not report its size"))?;
    let reported = reported
        .numbers()
        .map_err(failed("the equation object did not report its size"))?;
    let Some(&width) = reported.first() else {
        return Err("the equation object did not report its size".to_string());
    };
    let Some(&height) = reported.get(1) else {
        return Err("the equation object did not report its size".to_string());
    };
    if width <= 0.0 || height <= 0.0 {
        return Ok(());
    }
    shape
        .put("Width", Variant::r8(width))
        .and_then(|()| shape.put("Height", Variant::r8(height)))
        .map_err(failed(
            "the equation object could not be sized like its picture",
        ))
}

/// Whether an error says that the member is not there at all.
fn absent_member(error: &windows::core::Error) -> bool {
    error.code() == DISP_E_MEMBERNOTFOUND || error.code() == DISP_E_UNKNOWNNAME
}

/// The document's whole markup as Word writes it, the add-in's view of what is already there.
fn document_xml(application: &Object) -> Result<String, String> {
    let document =
        word::active_document(application).map_err(failed("the document could not be read"))?;
    let content = document
        .get_object("Content")
        .map_err(failed("the document could not be read"))?;
    content
        .get_string("WordOpenXML")
        .map_err(failed("the document could not be read"))
}

/// Inserts one Word field at the selection and leaves the selection just past it.
///
/// The type is `wdFieldEmpty`: the code carries the field's own name (`SEQ ...`, `REF ...`).
fn insert_field(document: &Object, selection: &Object, code: &str) -> Result<(), String> {
    let fields = document
        .get_object("Fields")
        .map_err(failed("the fields could not be read"))?;
    let range = selection
        .get_object("Range")
        .map_err(failed("the selection could not be read"))?;
    fields
        .call_object(
            "Add",
            vec![
                Variant::dispatch(range.as_dispatch()),
                Variant::i32(-1),
                Variant::bstr(code),
                Variant::boolean(true),
            ],
        )
        .map_err(failed("the field could not be added"))?;
    // The caret stays in front of the inserted field, and a field counts as one character: one
    // step right puts the selection where the label continues. (The `Field` object `Add` returns
    // answers no names through this dispatch path, so its range is no help.)
    selection
        .call("MoveRight", vec![Variant::i32(1), Variant::i32(1)])
        .map_err(failed("the selection could not be moved"))?;
    Ok(())
}

/// Types an equation's label at the selection: an opening parenthesis, one field per counter
/// the style shows joined by dots, and the closing parenthesis - all wrapped in the bookmark a
/// cross-reference points at.
fn insert_label(
    document: &Object,
    selection: &Object,
    codes: &[String],
    bookmark: &str,
) -> Result<(), String> {
    let start = selection
        .get("Start")
        .and_then(|value| value.number())
        .map_err(failed("step: read start"))? as i32;
    selection
        .call("TypeText", vec![Variant::bstr("(")])
        .map_err(failed("step: open parenthesis"))?;
    for (index, code) in codes.iter().enumerate() {
        if index > 0 {
            selection
                .call("TypeText", vec![Variant::bstr(".")])
                .map_err(failed("step: separator"))?;
        }
        insert_field(document, selection, code).map_err(|error| format!("step: field: {error}"))?;
    }
    selection
        .call("TypeText", vec![Variant::bstr(")")])
        .map_err(failed("step: close parenthesis"))?;
    let end = selection
        .get("End")
        .and_then(|value| value.number())
        .map_err(failed("step: read end"))? as i32;
    // The label's span comes from a range stretched back to where the "(" landed: `Document.Range`
    // is a parameterized property and hosts answer a method dispatch on it with "unknown name".
    let range = selection
        .get_object("Range")
        .map_err(failed("step: label range"))?;
    range
        .put("Start", Variant::i32(start))
        .map_err(failed("step: stretch start"))?;
    range
        .put("End", Variant::i32(end))
        .map_err(failed("step: stretch end"))?;
    document
        .get_object("Bookmarks")
        .and_then(|bookmarks| {
            bookmarks.call_object(
                "Add",
                vec![
                    Variant::bstr(bookmark),
                    Variant::dispatch(range.as_dispatch()),
                ],
            )
        })
        .map_err(failed("step: bookmark"))?;
    Ok(())
}

/// Inserts the selected LaTeX as a numbered equation on the right (ADR 0007's 右编号公式).
pub fn insert_numbered_right_equation(application: &Object) -> Outcome {
    insert_numbered_equation_on(application, None)
}

/// Inserts the selected LaTeX as a numbered equation on the left (ADR 0007's 左编号公式).
pub fn insert_numbered_left_equation(application: &Object) -> Outcome {
    insert_numbered_equation_on(application, Some(mt_numbering::Side::Left))
}

/// Inserts the selected LaTeX as a numbered equation: the equation, a tab, and the number as a
/// Word field, wrapped in the bookmark a cross-reference points at (#11). With nothing selected,
/// an empty Word equation takes the place the pasted markup would, and the number is written the
/// same way.
///
/// The style comes from the document's numbering settings (the hidden `MTNumberSettings` marker),
/// so a document numbered in one shape keeps that shape; the side is `side` when given, the
/// document's otherwise. Nothing here goes through `Range.InsertXML`: hosts reject block markup
/// there ("XML markup cannot be inserted at the specified location", at every position tried), so
/// the equation is pasted the way every other conversion puts one in the document, and the number
/// is built from real fields.
fn insert_numbered_equation_on(application: &Object, side: Option<mt_numbering::Side>) -> Outcome {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    // No selection is an empty numbered equation, the same way the inline and display commands
    // insert an empty object. A selection that cannot be read stays an error.
    let latex = match selected_latex(&selection) {
        Ok(latex) => Some(latex),
        Err(error) if error == NOTHING_SELECTED => None,
        Err(error) => return Err(error),
    };
    let (markup, warning) = match &latex {
        Some(latex) => {
            let math = mt_tex::parse(latex).map_err(|error| format!("not LaTeX: {error}"))?;
            let markup = mt_omml::write(&math);
            let warning = loss_warning(&markup.report);
            (markup.value, warning)
        }
        None => (String::new(), String::new()),
    };
    let xml = document_xml(application)?;
    let (style, document_side) = mt_numbering::parse_settings(&xml);
    let side = side.unwrap_or(document_side);
    let (bookmark, _id) = mt_numbering::unique_bookmark_in_xml(&xml);
    let codes = mt_numbering::label_field_codes(style);
    let document =
        word::active_document(application).map_err(failed("the document could not be read"))?;

    let insert_equation = || -> Result<(), String> {
        match &latex {
            Some(latex) => paste_equation(application, &selection, &markup, latex)
                .map_err(failed("the equation could not be pasted")),
            None => insert_empty_math(&document, &selection),
        }
    };

    match side {
        mt_numbering::Side::Left => {
            insert_label(&document, &selection, &codes, &bookmark)?;
            selection
                .call("TypeText", vec![Variant::bstr("\t")])
                .map_err(failed("the number could not be inserted"))?;
            insert_equation()?;
        }
        mt_numbering::Side::Right => {
            insert_equation()?;
            // One step right leaves the equation: typing that follows an equation otherwise
            // joins its math zone (the label would become part of the formula), and the fields
            // inside a math zone are math runs, not the `w:instrText` a host's XML shows.
            selection
                .call("MoveRight", vec![Variant::i32(1), Variant::i32(1)])
                .map_err(failed("the number could not be inserted"))?;
            selection
                .call("TypeText", vec![Variant::bstr("\t")])
                .map_err(failed("the number could not be inserted"))?;
            insert_label(&document, &selection, &codes, &bookmark)?;
        }
    }

    // The number sits behind a tab stop at its side's edge - the right margin for a right-side
    // number (the default and the shape every paper uses), the left edge for a left-side one.
    // The alignment and both positions come from `mt-numbering`, so the host-field rendering
    // and the raw-XML rendering of a number cannot drift apart.
    let page = document
        .get_object("PageSetup")
        .map_err(failed("the page could not be measured"))?;
    let width = page
        .get("PageWidth")
        .and_then(|value| value.number())
        .map_err(failed("the page could not be measured"))?;
    let margin = page
        .get("RightMargin")
        .and_then(|value| value.number())
        .map_err(failed("the page could not be measured"))?;
    let position = match side {
        mt_numbering::Side::Right => (width - margin).max(0.0),
        mt_numbering::Side::Left => 0.0,
    };
    let stops = selection
        .get_object("ParagraphFormat")
        .and_then(|format| format.get_object("TabStops"))
        .map_err(failed("the number could not be placed"))?;
    stops
        .call("ClearAll", Vec::new())
        .map_err(failed("the number could not be placed"))?;
    stops
        .call(
            "Add",
            vec![
                Variant::r8(position),
                Variant::i32(mt_numbering::tab_alignment(side).word_value()),
            ],
        )
        .map_err(failed("the number could not be placed"))?;

    let inserted = match &latex {
        Some(latex) => format!("{latex}{warning}"),
        None => "an empty equation".to_owned(),
    };
    Ok(format!(
        "numbered equation inserted as {bookmark}: {inserted}"
    ))
}

/// Inserts an empty Word equation at the selection.
///
/// A numbered equation without selected LaTeX has no markup to paste, and Word cannot paste an
/// empty OMML fragment. Its own equation collection can still open an empty math zone at the
/// selection, which is what Insert > Equation does and what the number then labels.
fn insert_empty_math(document: &Object, selection: &Object) -> Result<(), String> {
    let range = selection
        .get_object("Range")
        .map_err(failed("the selection could not be read"))?;
    document
        .get_object("OMaths")
        .and_then(|equations| {
            equations.call_object("Add", vec![Variant::dispatch(range.as_dispatch())])
        })
        .map(|_| ())
        .map_err(failed("the empty equation could not be inserted"))
}

/// Inserts the paragraph of reset fields that starts a new numbering chapter (#11).
pub fn insert_chapter_break(application: &Object) -> Outcome {
    insert_break(application, mt_numbering::BreakKind::Chapter)
}

/// Inserts the paragraph of reset fields that starts a new numbering section (#11).
pub fn insert_section_break(application: &Object) -> Outcome {
    insert_break(application, mt_numbering::BreakKind::Section)
}

fn insert_break(application: &Object, kind: mt_numbering::BreakKind) -> Outcome {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    let document =
        word::active_document(application).map_err(failed("the document could not be read"))?;
    // One past the nearest preceding break of this kind; counting all breaks would reuse a
    // value an edited or deleted break left behind.
    let index = preceding_break_value(&selection, kind)?.map_or(1, |value| value + 1);
    // The break is a line of hidden reset fields: it restarts the counters and shows nothing.
    // A line of its own also keeps the typing off the numbered line the caret may sit at the
    // end of, where it would land inside that equation's bookmark.
    selection
        .call("TypeParagraph", Vec::new())
        .map_err(failed("the break line could not be started"))?;
    for code in mt_numbering::break_field_codes(kind, index) {
        insert_field(&document, &selection, &code)?;
        selection
            .call("TypeText", vec![Variant::bstr(" ")])
            .map_err(failed("the reset field could not be inserted"))?;
    }
    let paragraph = selection
        .get_object("Paragraphs")
        .and_then(|paragraphs| paragraphs.call_object("Item", vec![Variant::i32(1)]))
        .and_then(|paragraph| paragraph.get_object("Range"))
        .and_then(|range| range.get_object("Font"))
        .map_err(failed("the break line could not be read"))?;
    paragraph
        .put("Hidden", Variant::boolean(true))
        .map_err(failed("the break line could not be hidden"))?;
    Ok(format!(
        "{} break {} inserted; update fields to renumber",
        kind.as_str(),
        index
    ))
}

/// Rewrites or deletes the chapter/section break before the selection (#199).
///
/// The break is the nearest paragraph carrying a `SEQ MTChap \r` or `SEQ MTSec \r` field, or
/// MathType's `MTEditEquationSection2` wrapper. The values go into the fields themselves: hosts
/// reject block markup on `Range.InsertXML` ("XML markup cannot be inserted at the specified
/// location", at every position tried), so the paragraph stays and only the counter text in its
/// codes changes, the wrapper's `Equation Chapter m Section k` instruction along with the reset
/// fields in it. Deleting removes the paragraph, its mark included. Updating the fields is left
/// to Word.
pub fn modify_break(application: &Object) -> Outcome {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    let selection_start = selection
        .get("Start")
        .and_then(|value| value.number())
        .map_err(failed("the selection could not be read"))? as i32;
    let document =
        word::active_document(application).map_err(failed("the document could not be read"))?;
    let Some(found) = nearest_break(&document, selection_start)? else {
        return Err(t!(Text::BreakNoneToModify).to_string());
    };
    let (range, chapter, section) = (found.range, found.chapter, found.section);
    let Some(choice) = crate::dialog::ask_break_edit(parent_window(application), chapter, section)
    else {
        return Ok(t!(Text::BreakUnchanged).to_string());
    };
    if choice.delete {
        range
            .call("Delete", Vec::new())
            .map_err(failed("the break could not be deleted"))?;
        return Ok(t!(Text::BreakDeleted).to_string());
    }
    if (choice.chapter, choice.section) == (chapter, section) {
        return Ok(t!(Text::BreakUnchanged).to_string());
    }
    if !rewrite_break_fields(&range, choice.chapter, choice.section)? {
        return Err(t!(Text::BreakNoResetField).to_string());
    }
    // The values are read back from the paragraph, so a host that did not take them reports an
    // error instead of success.
    let written = range
        .get_string("WordOpenXML")
        .map_err(failed("the break could not be read back"))?;
    if mt_numbering::break_values_in_xml(&written) != Some((choice.chapter, choice.section)) {
        return Err(t!(Text::BreakFieldNotSet).to_string());
    }
    Ok(t!(Text::BreakModified).to_string())
}

/// A break paragraph the add-in reached, with the counters its fields carry.
struct FoundBreak {
    range: Object,
    chapter: Option<usize>,
    section: Option<usize>,
}

/// The nearest break paragraph at or before `selection_start`.
fn nearest_break(document: &Object, selection_start: i32) -> Result<Option<FoundBreak>, String> {
    let paragraphs = document
        .get_object("Paragraphs")
        .map_err(failed("the document could not be read"))?;
    let count = word::count(&paragraphs).map_err(failed("the document could not be read"))?;
    for index in (1..=count).rev() {
        let paragraph =
            word::item(&paragraphs, index).map_err(failed("the paragraph could not be read"))?;
        let range = paragraph
            .get_object("Range")
            .map_err(failed("the paragraph could not be read"))?;
        let start = range
            .get("Start")
            .and_then(|value| value.number())
            .map_err(failed("the paragraph could not be read"))? as i32;
        if start > selection_start {
            continue;
        }
        let xml = range
            .get_string("WordOpenXML")
            .map_err(failed("the break could not be read"))?;
        let Some((chapter, section)) = mt_numbering::break_values_in_xml(&xml) else {
            continue;
        };
        return Ok(Some(FoundBreak {
            range,
            chapter,
            section,
        }));
    }
    Ok(None)
}

/// Writes the new counters into a break paragraph's fields, reporting whether one changed.
///
/// Only the counter text is replaced, in place: an equation section keeps the reset fields
/// nested in its wrapper's instruction, which writing a whole code back would flatten into text.
/// A field's result range is walked as well, for a host that reaches the nested fields only
/// through the field wrapping them.
fn rewrite_break_fields(
    range: &Object,
    chapter: Option<usize>,
    section: Option<usize>,
) -> Result<bool, String> {
    let fields = range
        .get_object("Fields")
        .map_err(failed("the fields could not be read"))?;
    let count = word::count(&fields).map_err(failed("the fields could not be read"))?;
    let mut changed = false;
    for index in 1..=count {
        let field = word::item(&fields, index).map_err(failed("the fields could not be read"))?;
        if let Ok(result) = field.get_object("Result") {
            changed |= rewrite_break_fields(&result, chapter, section)?;
        }
        let code = field
            .get_object("Code")
            .map_err(failed("the field code could not be read"))?;
        let text = code
            .get_string("Text")
            .map_err(failed("the field code could not be read"))?;
        // Backwards, so an edit's offsets are not moved by the ones behind it. `Document.Range`
        // is a parameterized property hosts answer to a method dispatch with "unknown name", so
        // each edit stretches the field's own code range over the counter first.
        for edit in mt_numbering::break_field_edits(&text, chapter, section)
            .iter()
            .rev()
        {
            let field =
                word::item(&fields, index).map_err(failed("the fields could not be read"))?;
            let code = field
                .get_object("Code")
                .map_err(failed("the field code could not be read"))?;
            let code_start =
                code.get("Start")
                    .and_then(|value| value.number())
                    .map_err(failed("the field code could not be read"))? as i32;
            let from = code_start + utf16_offset(&text, edit.start);
            let to = code_start + utf16_offset(&text, edit.end);
            code.put("Start", Variant::i32(from))
                .map_err(failed("the field code could not be written"))?;
            code.put("End", Variant::i32(to))
                .map_err(failed("the field code could not be written"))?;
            code.put("Text", Variant::bstr(&edit.text))
                .map_err(failed("the field code could not be written"))?;
            changed = true;
        }
    }
    Ok(changed)
}

/// A byte position in `text`, counted the way a host counts characters: in UTF-16 units.
fn utf16_offset(text: &str, byte: usize) -> i32 {
    text[..byte].encode_utf16().count() as i32
}

/// The value of the nearest break of `kind` at or before the caret.
///
/// One read of the markup before the caret finds it: field instructions are part of the exported
/// markup, so the last reset of this kind in it belongs to the nearest break. The paragraph the
/// caret sits in is read whole, because the part before the caret may cut its codes short.
fn preceding_break_value(
    selection: &Object,
    kind: mt_numbering::BreakKind,
) -> Result<Option<usize>, String> {
    let own = selection
        .get_object("Paragraphs")
        .and_then(|paragraphs| paragraphs.call_object("Item", vec![Variant::i32(1)]))
        .and_then(|paragraph| paragraph.get_object("Range"))
        .and_then(|range| range.get_string("WordOpenXML"))
        .map_err(failed("the break could not be read"))?;
    if let Some((chapter, section)) = mt_numbering::break_values_in_xml(&own) {
        let value = match kind {
            mt_numbering::BreakKind::Chapter => chapter,
            mt_numbering::BreakKind::Section => section,
        };
        if value.is_some() {
            return Ok(value);
        }
    }
    let start = selection
        .get("Start")
        .and_then(|value| value.number())
        .map_err(failed("the selection could not be read"))? as i32;
    let before = selection
        .get_object("Range")
        .map_err(failed("the document could not be read"))?;
    before
        .put("Start", Variant::i32(0))
        .map_err(failed("the document could not be read"))?;
    before
        .put("End", Variant::i32(start))
        .map_err(failed("the document could not be read"))?;
    let xml = before
        .get_string("WordOpenXML")
        .map_err(failed("the break could not be read"))?;
    Ok(mt_numbering::last_break_value_in_xml(&xml, kind))
}

/// The window the dialog is owned by, when Word reports one.
fn parent_window(application: &Object) -> Option<HWND> {
    application
        .get_object("ActiveWindow")
        .and_then(|window| window.get_i32("Hwnd"))
        .ok()
        .map(|hwnd| HWND(hwnd as *mut std::ffi::c_void))
}

/// Inserts a cross-reference to the most recently numbered equation (#11): a REF field on its
/// bookmark, at the selection.
pub fn insert_cross_reference(application: &Object) -> Outcome {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    let xml = document_xml(application)?;
    let numbered = mt_numbering::numbered_in_xml(&xml);
    let Some((number, bookmark)) = numbered.last() else {
        return Err("the document holds no numbered equation to reference".to_string());
    };
    let document =
        word::active_document(application).map_err(failed("the document could not be read"))?;
    insert_field(
        &document,
        &selection,
        &mt_numbering::reference_code(bookmark),
    )?;
    Ok(format!(
        "cross-reference to equation {number} ({bookmark}) inserted"
    ))
}

/// Opens the selected equation object in the editor that owns it (ADR 0007's 编辑公式): the
/// activation a double-click performs, offered as a button for when the double-click does not.
///
/// The object may be ours or MathType's (`Equation.DSMT4`); whichever server is registered for
/// its class is the editor that opens.
pub fn edit_equation(application: &Object) -> Outcome {
    let shape = selected_equation_shape(application)?;
    activate(&shape)?;
    Ok("equation opened in its editor".to_string())
}

/// Puts the selected equation object on the clipboard in every format (ADR 0007's 复制公式):
/// Office Math, MathML, LaTeX and the rendered image.
///
/// The object's own equation stream is copied too when its server exposes one, so a later
/// format run can take this formula's preferences as its baseline. A third-party server that
/// does not answer `GetMtef` still gets the other formats.
pub fn copy_equation(application: &Object) -> Outcome {
    let shape = selected_equation_shape(application)?;
    let latex = object_latex(&shape)?;
    let math = mt_tex::parse(&latex).map_err(|error| format!("not LaTeX: {error}"))?;
    let markup = mt_omml::write(&math);
    let warning = loss_warning(&markup.report);
    let mtef = object_mtef(&shape);
    clipboard::put_equation(&markup.value, &latex, mtef.as_deref())
        .map_err(failed("the clipboard could not be filled"))?;
    Ok(format!("equation copied: {latex}{warning}"))
}

/// The equation stream behind a selected object, when its server exposes one.
fn object_mtef(shape: &Object) -> Option<Vec<u8>> {
    let format = shape.get_object("OLEFormat").ok()?;
    let object = format.get_object("Object").ok()?;
    let text = object.call("GetMtef", Vec::new()).ok()?.string().ok()?;
    crate::hex::decode(&text).ok()
}

/// Numbers every equation of the document (ADR 0007's 公式编号设置) through the command line
/// (`mathtype-rs number`), writing `<名>-numbered.docx` beside the saved document and opening it.
///
/// The style comes from the ribbon menu (`NumberingSettingsPlain` and its siblings): Word's object
/// model has no input box to ask for it with, so the four styles are menu entries. The
/// document-level numbering is the command line's, run on the saved file: the document stays
/// open and untouched, as on the WPS side, where the same request goes to the bridge.
pub fn numbering_settings(application: &Object, style: mt_numbering::NumberStyle) -> Outcome {
    let document =
        word::active_document(application).map_err(failed("the document could not be read"))?;
    let path = document
        .get_string("FullName")
        .map_err(failed("the document could not be read"))?;
    if !path.contains(['/', '\\']) {
        return Err("save the document before numbering it".to_string());
    }
    let input = PathBuf::from(&path);
    let out = input.with_file_name(format!(
        "{}-numbered.docx",
        input
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("document")
    ));
    let editor = editor_executable()?;
    let status = std::process::Command::new(&editor)
        .arg("number")
        .arg(&input)
        .arg("--style")
        .arg(style.as_str())
        .arg("--out")
        .arg(&out)
        .status()
        .map_err(|error| format!("{} could not be run: {error}", editor.display()))?;
    if !status.success() {
        return Err(format!(
            "mathtype-rs number failed with {}: {}",
            status.code().unwrap_or(-1),
            out.display()
        ));
    }
    application
        .get_object("Documents")
        .and_then(|documents| {
            documents.call_object("Open", vec![Variant::bstr(&out.to_string_lossy())])
        })
        .map_err(failed("the numbered copy could not be opened"))?;
    Ok(format!(
        "document numbered as {}: {}",
        style.as_str(),
        out.display()
    ))
}

/// Formats the document's embedded equation objects with a baseline chosen in a dialog (ADR
/// 0007's 格式化公式), writing `<名>-formatted.docx` beside the saved document and opening it.
///
/// The dialog asks for the scope and the baseline. A selection is located by a temporary
/// bookmark, saved into the document, mapped to the ordinals `mt-batch` would use, and removed
/// again before the run; a selection that cannot be located is an error, never a whole-document
/// fallback. The operation itself is the shared `mt-batch` reset, so the Word entry adds only the
/// dialog, the selection mapping and the baseline resolution.
pub fn format_equations(application: &Object) -> Outcome {
    let document = word::active_document(application)
        .map_err(|error| t!(Text::ReadDocumentFailed, error = error))?;
    let path = document
        .get_string("FullName")
        .map_err(|error| t!(Text::ReadPathFailed, error = error))?;
    if !path.contains(['/', '\\']) {
        return Err(t!(Text::SaveBeforeFormat).to_string());
    }
    let Some(choice) = crate::dialog::ask_format_equations(parent_window(application)) else {
        return Ok(t!(Text::FormatCancelled).to_string());
    };
    let input = PathBuf::from(&path);
    let (preferences, preset_name) = format_preferences(&document, &choice)?;
    let stem = input
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("document");
    let out = input.with_file_name(format!("{stem}-formatted.docx"));
    let report_path = input.with_file_name(format!("{stem}-formatted-report.txt"));

    let (bytes, indices) = match choice.scope {
        FormatScope::Document => {
            save_document(&document, false)?;
            let bytes = std::fs::read(&input)
                .map_err(|error| t!(Text::ReadFileFailed, path = path, error = error))?;
            (bytes, None)
        }
        FormatScope::Selection => {
            let selection = format_selection_range(application)?;
            let name = unique_bookmark_name(&document)?;
            let (bytes, indices) = map_selection(&document, &input, &selection, &name)?;
            if indices.is_empty() {
                return Ok(t!(Text::FormatSelectionEmpty).to_string());
            }
            (bytes, Some(indices))
        }
    };
    let scope = match &indices {
        None => mt_batch::FormatScope::All,
        Some(indices) => mt_batch::FormatScope::Indices(indices),
    };
    let outcome = mt_batch::format_equations_with_scope(
        &bytes,
        &preferences,
        &preset_name,
        scope,
        &mut |_| true,
    )
    .map_err(|error| t!(Text::FormatFailed, error = error))?;
    let report = &outcome.report;
    let scope_note = match &indices {
        None => t!(Text::FormatScopeDocument).to_owned(),
        Some(indices) => t!(Text::FormatScopeSelection, count = indices.len()),
    };
    std::fs::write(&report_path, report.to_text()).map_err(|error| {
        t!(
            Text::WriteFailed,
            path = report_path.display(),
            error = error
        )
    })?;
    let Some(docx) = &outcome.docx else {
        if report.total == 0 {
            return Ok(t!(
                Text::FormatNothingToWrite,
                scope_note = scope_note,
                docx = out.display(),
                report = report_path.display()
            ));
        }
        let mut message = t!(
            Text::FormatAllFailed,
            total = report.total,
            report = report_path.display()
        );
        message.push_str(&failure_lines(&report.failures));
        return Ok(message);
    };
    std::fs::write(&out, docx)
        .map_err(|error| t!(Text::WriteFailed, path = out.display(), error = error))?;
    application
        .get_object("Documents")
        .and_then(|documents| {
            documents.call_object("Open", vec![Variant::bstr(&out.to_string_lossy())])
        })
        .map_err(|error| t!(Text::FormatOpenCopyFailed, error = error))?;
    let mut message = t!(
        Text::FormatDone,
        scope_note = scope_note,
        total = report.total,
        succeeded = report.succeeded,
        failed = report.failures.len(),
        docx = out.display(),
        report = report_path.display()
    );
    message.push_str(&failure_lines(&report.failures));
    Ok(message)
}

/// Resolves the baseline the dialog chose, before the document is touched.
fn format_preferences(
    document: &Object,
    choice: &FormatChoice,
) -> Result<(mt_mtef::Preferences, String), String> {
    match choice.source {
        FormatSource::Preset => {
            let spec = builtin_id(choice.preset.as_deref().unwrap_or("default"));
            let spec = preset_spec(document, &spec)?;
            let preset = mt_style_preset::resolve(&spec)
                .map_err(|error| t!(Text::PresetReadFailed, error = error))?;
            Ok((mt_style_preset::to_preferences(&preset), preset.name))
        }
        FormatSource::Clipboard => {
            let preferences = clipboard::preferences()
                .map_err(|error| t!(Text::ClipboardReadFailed, error = error))?;
            Ok((preferences, t!(Text::BaselineClipboard).to_owned()))
        }
        FormatSource::NewEquation => Ok((
            new_equation_preferences()?,
            t!(Text::BaselineNewEquation).to_owned(),
        )),
    }
}

/// The built-in a preset box names by its label, as the id the editor resolves in every
/// language. Anything else is given back as it is: a file path, or a name typed by the user.
fn builtin_id(spec: &str) -> String {
    const BUILTINS: [(&str, Text); 4] = [
        ("default", Text::PresetDefault),
        ("classic", Text::PresetClassic),
        ("compact", Text::PresetCompact),
        ("large-print", Text::PresetLargePrint),
    ];
    BUILTINS
        .iter()
        .find(|(_, label)| t!(*label) == spec)
        .map_or_else(|| spec.to_owned(), |(id, _)| (*id).to_owned())
}

/// A preset spec relative to the document's directory, so a typed file name finds the file the
/// user sees next to the document instead of one relative to Word's working directory.
fn preset_spec(document: &Object, spec: &str) -> Result<String, String> {
    if mt_style_preset::builtin(spec).is_some() {
        return Ok(spec.to_owned());
    }
    let path = Path::new(spec);
    if path.is_absolute() {
        return Ok(spec.to_owned());
    }
    let full = document
        .get_string("FullName")
        .map_err(|error| t!(Text::ReadPathFailed, error = error))?;
    let directory = Path::new(&full)
        .parent()
        .ok_or_else(|| t!(Text::DocumentNoDirectory).to_string())?;
    Ok(directory.join(path).to_string_lossy().into_owned())
}

/// The editor's new-equation preferences, read from the user's data directory.
fn new_equation_preferences() -> Result<mt_mtef::Preferences, String> {
    let path = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| t!(Text::NoAppData).to_string())?
        .join("mathtype-rs")
        .join("new-equation.ini");
    let preset = mt_style_preset::new_equation_preset(&path)
        .map_err(|error| t!(Text::NewEquationUnreadable, error = error))?;
    Ok(mt_style_preset::to_preferences(&preset))
}

/// The range whose objects a selection-scoped run covers.
///
/// Word's Selection exposes no range count. A discontiguous selection reports
/// `wdSelectionNormal` and its Range is the most recently selected subrange, so only that
/// subrange is covered.
fn format_selection_range(application: &Object) -> Result<Object, String> {
    let selection = word::selection(application)
        .map_err(|error| t!(Text::ReadSelectionFailed, error = error))?;
    let story = selection
        .get_i32("StoryType")
        .map_err(|error| t!(Text::ReadRangeFailed, error = error))?;
    let kind = selection
        .get_i32("Type")
        .map_err(|error| t!(Text::ReadSelectionTypeFailed, error = error))?;
    let start = selection
        .get_i32("Start")
        .map_err(|error| t!(Text::ReadRangeFailed, error = error))?;
    let end = selection
        .get_i32("End")
        .map_err(|error| t!(Text::ReadRangeFailed, error = error))?;
    let shapes = if kind == WD_SELECTION_INLINE_SHAPE {
        Some(
            selection
                .get_object("InlineShapes")
                .map_err(|error| t!(Text::ReadSelectedObjectFailed, error = error))?,
        )
    } else {
        None
    };
    let shape_count = match &shapes {
        Some(shapes) => word::count(shapes)
            .map_err(|error| t!(Text::ReadSelectedObjectFailed, error = error))?,
        None => 0,
    };
    match classify_selection(story, kind, start, end, shape_count) {
        SelectionKind::Normal => selection
            .get_object("Range")
            .map_err(|error| t!(Text::ReadRangeFailed, error = error)),
        SelectionKind::InlineShape => {
            let shapes = shapes.expect("counted above");
            let shape = word::item(&shapes, 1)
                .map_err(|error| t!(Text::ReadSelectedObjectFailed, error = error))?;
            shape
                .get_object("Range")
                .map_err(|error| t!(Text::ReadRangeFailed, error = error))
        }
        SelectionKind::Empty => Err(t!(Text::SelectEquationsFirst).to_string()),
        SelectionKind::Unsupported => Err(t!(Text::SelectionUnsupported).to_string()),
    }
}

/// Saves the document; `force` also saves when Word thinks nothing changed.
fn save_document(document: &Object, force: bool) -> Result<(), String> {
    let saved = document
        .get("Saved")
        .and_then(|value| value.number())
        .map(|value| value != 0.0)
        .unwrap_or(false);
    if force || !saved {
        document
            .call("Save", Vec::new())
            .map_err(|error| t!(Text::SaveFailed, error = error))?;
    }
    Ok(())
}

/// Whether a bookmark of this name exists in the document.
fn bookmark_exists(document: &Object, name: &str) -> Result<bool, String> {
    let bookmarks = document
        .get_object("Bookmarks")
        .map_err(|error| t!(Text::ReadBookmarkFailed, error = error))?;
    let value = bookmarks
        .call("Exists", vec![Variant::bstr(name)])
        .map_err(|error| t!(Text::ReadBookmarkFailed, error = error))?;
    Ok(value.number().map(|number| number != 0.0).unwrap_or(false))
}

/// A temporary bookmark name that is not in the document yet.
fn unique_bookmark_name(document: &Object) -> Result<String, String> {
    static FORMAT_BOOKMARK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    for _ in 0..100 {
        let counter = FORMAT_BOOKMARK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!("MTRSFormatScope{:x}{:x}", std::process::id(), counter);
        if !bookmark_exists(document, &name)? {
            return Ok(name);
        }
    }
    Err(t!(Text::NoUniqueBookmarkName).to_string())
}

/// Marks the selection, maps the bookmark to `mt-batch` ordinals, and removes the bookmark
/// again. Every exit removes the bookmark; a failed removal is reported instead of continuing.
fn map_selection(
    document: &Object,
    input: &Path,
    range: &Object,
    name: &str,
) -> Result<(Vec<u8>, Vec<usize>), String> {
    range
        .get_object("Bookmarks")
        .and_then(|bookmarks| bookmarks.call_object("Add", vec![Variant::bstr(name)]))
        .map_err(|error| t!(Text::AddBookmarkFailed, error = error))?;
    let mapped = (|| -> Result<(Vec<u8>, Vec<usize>), String> {
        save_document(document, true)?;
        let bookmarked = std::fs::read(input)
            .map_err(|error| t!(Text::ReadNamedFailed, name = input.display(), error = error))?;
        let document = mt_docx::Document::open(&bookmarked)
            .map_err(|error| t!(Text::ReadDocumentXmlFailed, error = error))?;
        let content = crate::bookmarks::content_range(document.document_xml(), name)?;
        let indices = mt_batch::format_target_indices_in_range(&bookmarked, content)?;
        Ok((bookmarked, indices))
    })();
    let cleaned = (|| -> Result<(), String> {
        document
            .get_object("Bookmarks")
            .and_then(|bookmarks| bookmarks.call_object("Item", vec![Variant::bstr(name)]))
            .and_then(|bookmark| bookmark.call("Delete", Vec::new()))
            .map_err(|error| t!(Text::RemoveBookmarkFailed, error = error))?;
        if bookmark_exists(document, name)? {
            return Err(t!(Text::BookmarkLeftBehind, name = name));
        }
        save_document(document, true)
    })();
    match (mapped, cleaned) {
        (Err(mapping), Err(cleanup)) => Err(t!(
            Text::MappingAndCleanupFailed,
            mapping = mapping,
            cleanup = cleanup
        )),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(error),
        (Ok((bookmarked, indices)), Ok(())) => {
            let clean = std::fs::read(input).map_err(|error| {
                t!(Text::ReadNamedFailed, name = input.display(), error = error)
            })?;
            let before: Vec<Option<String>> = mt_batch::format_targets(&bookmarked)?
                .into_iter()
                .map(|target| target.part)
                .collect();
            let after: Vec<Option<String>> = mt_batch::format_targets(&clean)?
                .into_iter()
                .map(|target| target.part)
                .collect();
            if before != after {
                return Err(t!(Text::OrderChanged).to_string());
            }
            if let Some(part) = shared_part(&after, &indices) {
                return Err(t!(Text::SharedPart, part = part));
            }
            Ok((clean, indices))
        }
    }
}

/// The per-failure lines of a report, one per failure.
fn failure_lines(failures: &[mt_batch::Failure]) -> String {
    let mut lines = String::new();
    for failure in failures {
        lines.push_str(&format!(
            "\n  #{} {}: {}",
            failure.index, failure.location, failure.error
        ));
    }
    lines
}

/// Reports the two services the Word commands rest on (ADR 0007's 检查转换服务): the object
/// server that opens equations on double-click, and the local conversion bridge the other
/// add-ins use.
pub fn check_service(application: &Object) -> Outcome {
    let _ = application;
    let server = if object_server_registered() {
        "registered".to_string()
    } else {
        "not registered (run install.ps1 in apps/ole-server)".to_string()
    };
    let endpoint = bridge_endpoint();
    let address = format!("127.0.0.1:{}", endpoint.port);
    let bridge = if bridge_answering(&endpoint) {
        format!("answering on {address}")
    } else {
        format!("not answering on {address}")
    };
    Ok(format!(
        "object server {server}; conversion service {bridge}"
    ))
}

/// The protocol version this add-in reads from the discovery file.
const BRIDGE_PROTOCOL: u64 = 2;

/// Where the bridge is and which bearer token it expects.
struct BridgeEndpoint {
    port: u16,
    token: Option<String>,
}

/// The discovery file a running bridge writes, if it is there and readable.
struct BridgeDiscovery {
    port: u16,
    token: String,
}

/// The local bridge: the discovery file first, the legacy fixed port otherwise.
fn bridge_endpoint() -> BridgeEndpoint {
    match read_bridge_discovery() {
        Some(discovery) => BridgeEndpoint {
            port: discovery.port,
            token: Some(discovery.token),
        },
        None => BridgeEndpoint {
            port: 8760,
            token: None,
        },
    }
}

/// `%APPDATA%\mathtype-rs\bridge.json`, or `None` without a usable `APPDATA`.
fn bridge_discovery_path() -> Option<PathBuf> {
    bridge_discovery_path_from(std::env::var_os("APPDATA").as_deref())
}

fn bridge_discovery_path_from(appdata: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let appdata = Path::new(appdata?).to_path_buf();
    if !appdata.is_absolute() {
        return None;
    }
    Some(appdata.join("mathtype-rs").join("bridge.json"))
}

fn read_bridge_discovery() -> Option<BridgeDiscovery> {
    let path = bridge_discovery_path()?;
    let text = std::fs::read_to_string(path).ok()?;
    parse_bridge_discovery(&text)
}

/// Read a flat discovery object. A file from a different protocol version is not ours to use.
fn parse_bridge_discovery(text: &str) -> Option<BridgeDiscovery> {
    if json_number(text, "protocol")? != BRIDGE_PROTOCOL {
        return None;
    }
    let port = u16::try_from(json_number(text, "port")?).ok()?;
    if port == 0 {
        return None;
    }
    let token = json_string(text, "token")?;
    if token.is_empty() {
        return None;
    }
    Some(BridgeDiscovery { port, token })
}

/// The value of `"name":"value"` in a flat JSON object.
fn json_string(text: &str, name: &str) -> Option<String> {
    let key = format!("\"{name}\":");
    let start = text.find(&key)? + key.len();
    let rest = text[start..].strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

/// The value of `"name":123` in a flat JSON object.
fn json_number(text: &str, name: &str) -> Option<u64> {
    let key = format!("\"{name}\":");
    let start = text.find(&key)? + key.len();
    let digits: String = text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// Whether the local conversion bridge answers `/health` on its discovered port.
fn bridge_answering(endpoint: &BridgeEndpoint) -> bool {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Duration;

    let Ok(address) = ("127.0.0.1", endpoint.port).to_socket_addrs() else {
        return false;
    };
    let Some(address) = address.into_iter().next() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_secs(2)) else {
        return false;
    };
    let authorization = endpoint
        .token
        .as_deref()
        .map(|token| format!("Authorization: Bearer {token}\r\n"))
        .unwrap_or_default();
    let request = format!(
        "GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\n{authorization}Connection: close\r\n\r\n"
    );
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut response = String::new();
    stream.read_to_string(&mut response).is_ok() && response.starts_with("HTTP/1.1 200")
}

/// The equation object the selection reaches: the first inline shape of the selection, or of the
/// selection's paragraph when the selection holds none (a caret next to the object, as for a
/// click on it). Only an equation class counts, the same set the browse list uses: ours,
/// MathType's, or the Equation Editor's.
fn selected_equation_shape(application: &Object) -> Result<Object, String> {
    let selection =
        word::selection(application).map_err(failed("the selection could not be read"))?;
    let shapes = selection
        .get_object("InlineShapes")
        .map_err(failed("the selection could not be read"))?;
    let candidate = if word::count(&shapes).unwrap_or(0) > 0 {
        word::item(&shapes, 1).map_err(failed("the selection could not be read"))?
    } else {
        let nearby = selection
            .get_object("Paragraphs")
            .and_then(|paragraphs| word::item(&paragraphs, 1))
            .and_then(|paragraph| paragraph.get_object("Range"))
            .and_then(|range| range.get_object("InlineShapes"))
            .map_err(failed("the selection could not be read"))?;
        if word::count(&nearby).unwrap_or(0) == 0 {
            return Err("select an equation object first".to_string());
        }
        word::item(&nearby, 1).map_err(failed("the selection could not be read"))?
    };
    let class = candidate
        .get_object("OLEFormat")
        .and_then(|format| format.get_string("ProgID"))
        .map_err(failed("the object could not be read"))?;
    if is_equation_prog_id(&class) {
        Ok(candidate)
    } else {
        Err(format!("{class} is not an equation object"))
    }
}

/// The LaTeX stored in an equation object, read from its server.
fn object_latex(shape: &Object) -> Result<String, String> {
    shape
        .get_object("OLEFormat")
        .and_then(|format| format.get_object("Object"))
        .map_err(failed("the equation object has no server"))?
        .call("GetLatex", Vec::new())
        .map_err(|error| {
            if absent_member(&error) {
                "the object's server does not offer its LaTeX (not a mathtype-rs object)"
                    .to_string()
            } else {
                failed("the equation could not be read")(error)
            }
        })?
        .string()
        .map_err(|_| "the object's LaTeX could not be read".to_string())
}

/// A command the ribbon can invoke.
///
/// The name is the member Office finds with `GetIDsOfNames`; the id is what the object answers to
/// through `Invoke`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// `InsertInlineEquation`: the selected LaTeX (or nothing) becomes an inline equation object.
    InsertInlineEquation,
    /// `InsertDisplayEquation`: the selected LaTeX (or nothing) becomes an equation object alone in
    /// a centred paragraph.
    InsertDisplayEquation,
    /// `InsertNumberedRightEquation`: the selected LaTeX (or nothing) becomes an equation with a
    /// number on the right.
    InsertNumberedRightEquation,
    /// `InsertNumberedLeftEquation`: the selected LaTeX (or nothing) becomes an equation with a
    /// number on the left.
    InsertNumberedLeftEquation,
    /// `InsertChapterBreak`: the reset fields that start a new numbering chapter.
    InsertChapterBreak,
    /// `InsertSectionBreak`: the reset fields that start a new numbering section.
    InsertSectionBreak,
    /// `ModifyBreak`: rewrite or delete the chapter/section break before the selection.
    ModifyBreak,
    /// `InsertCrossReference`: a REF field on the most recent number.
    InsertCrossReference,
    /// `NumberingSettingsPlain`: the whole document numbered `(n)` through the command line.
    NumberingSettingsPlain,
    /// `NumberingSettingsChapter`: the same, with the number `(c.n)` restarting per chapter.
    NumberingSettingsChapter,
    /// `NumberingSettingsSection`: the same, with the number `(c.s.n)` under chapter and section.
    NumberingSettingsSection,
    /// `NumberingSettingsParagraph`: the same, with the number restarted at every Heading 1.
    NumberingSettingsParagraph,
    /// `EditEquation`: the selected equation object opened in its editor.
    EditEquation,
    /// `CopyEquation`: the selected equation object on the clipboard.
    CopyEquation,
    /// `ConvertSelectionToEquation`: the selected LaTeX becomes a Word equation.
    ToEquation,
    /// `ConvertSelectionToLatex`: the selected equation becomes LaTeX text.
    ToLatex,
    /// `TeXToggle`: whichever of the two fits the selection.
    Toggle,
    /// `ExportSelectionPng`: the selected LaTeX is rendered next to the document.
    ExportPng,
    /// `FormatEquations`: the dialog-driven preference reset for the whole document or a selection.
    FormatEquations,
    /// `BatchConvertDocument`: every formula of the document (or selection) becomes Office Math.
    BatchConvert,
    /// `ExportDocumentHtml`: the document becomes a web page directory next to itself.
    ExportHtml,
    /// `CheckService`: whether the object server and the bridge are there.
    CheckService,
}

impl Command {
    /// Every command, in the ribbon's order, for the name and member id lookups. The four
    /// numbering styles are the children of a menu, so the surface stays the nineteen commands
    /// of ADR 0007.
    const ALL: [Self; 22] = [
        Self::InsertInlineEquation,
        Self::InsertDisplayEquation,
        Self::InsertNumberedRightEquation,
        Self::InsertNumberedLeftEquation,
        Self::InsertChapterBreak,
        Self::InsertSectionBreak,
        Self::ModifyBreak,
        Self::InsertCrossReference,
        Self::NumberingSettingsPlain,
        Self::NumberingSettingsChapter,
        Self::NumberingSettingsSection,
        Self::NumberingSettingsParagraph,
        Self::EditEquation,
        Self::CopyEquation,
        Self::ToEquation,
        Self::ToLatex,
        Self::Toggle,
        Self::ExportPng,
        Self::FormatEquations,
        Self::BatchConvert,
        Self::ExportHtml,
        Self::CheckService,
    ];

    /// The member name Office finds the command under.
    pub const fn name(self) -> &'static str {
        match self {
            Self::InsertInlineEquation => "InsertInlineEquation",
            Self::InsertDisplayEquation => "InsertDisplayEquation",
            Self::InsertNumberedRightEquation => "InsertNumberedRightEquation",
            Self::InsertNumberedLeftEquation => "InsertNumberedLeftEquation",
            Self::InsertChapterBreak => "InsertChapterBreak",
            Self::InsertSectionBreak => "InsertSectionBreak",
            Self::ModifyBreak => "ModifyBreak",
            Self::InsertCrossReference => "InsertCrossReference",
            Self::NumberingSettingsPlain => "NumberingSettingsPlain",
            Self::NumberingSettingsChapter => "NumberingSettingsChapter",
            Self::NumberingSettingsSection => "NumberingSettingsSection",
            Self::NumberingSettingsParagraph => "NumberingSettingsParagraph",
            Self::EditEquation => "EditEquation",
            Self::CopyEquation => "CopyEquation",
            Self::ToEquation => "ConvertSelectionToEquation",
            Self::ToLatex => "ConvertSelectionToLatex",
            Self::Toggle => "TeXToggle",
            Self::ExportPng => "ExportSelectionPng",
            Self::FormatEquations => "FormatEquations",
            Self::ExportHtml => "ExportDocumentHtml",
            Self::BatchConvert => "BatchConvertDocument",
            Self::CheckService => "CheckService",
        }
    }

    /// The member id the command answers to.
    pub const fn dispid(self) -> i32 {
        match self {
            Self::InsertInlineEquation => 100,
            Self::InsertDisplayEquation => 111,
            Self::InsertNumberedRightEquation => 107,
            Self::InsertNumberedLeftEquation => 112,
            Self::InsertChapterBreak => 108,
            Self::InsertSectionBreak => 109,
            Self::ModifyBreak => 125,
            Self::InsertCrossReference => 110,
            Self::NumberingSettingsPlain => 117,
            Self::NumberingSettingsChapter => 118,
            Self::NumberingSettingsSection => 119,
            Self::NumberingSettingsParagraph => 120,
            Self::EditEquation => 114,
            Self::CopyEquation => 115,
            Self::ToEquation => 101,
            Self::ToLatex => 102,
            Self::Toggle => 103,
            Self::ExportPng => 104,
            Self::FormatEquations => 121,
            Self::ExportHtml => 105,
            Self::BatchConvert => 106,
            Self::CheckService => 116,
        }
    }

    /// The command a member name names, if it names one.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|command| command.name().eq_ignore_ascii_case(name))
    }

    /// The command a member id names, if it names one.
    pub fn from_dispid(dispid: i32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|command| command.dispid() == dispid)
    }

    /// Runs the command against the host application.
    pub fn run(self, application: &Object) -> Outcome {
        match self {
            Self::InsertInlineEquation => insert_inline_equation(application),
            Self::InsertDisplayEquation => insert_display_equation(application),
            Self::InsertNumberedRightEquation => insert_numbered_right_equation(application),
            Self::InsertNumberedLeftEquation => insert_numbered_left_equation(application),
            Self::InsertChapterBreak => insert_chapter_break(application),
            Self::InsertSectionBreak => insert_section_break(application),
            Self::ModifyBreak => modify_break(application),
            Self::InsertCrossReference => insert_cross_reference(application),
            Self::NumberingSettingsPlain => {
                numbering_settings(application, mt_numbering::NumberStyle::Plain)
            }
            Self::NumberingSettingsChapter => {
                numbering_settings(application, mt_numbering::NumberStyle::Chapter)
            }
            Self::NumberingSettingsSection => {
                numbering_settings(application, mt_numbering::NumberStyle::Section)
            }
            Self::NumberingSettingsParagraph => {
                numbering_settings(application, mt_numbering::NumberStyle::Paragraph)
            }
            Self::EditEquation => edit_equation(application),
            Self::CopyEquation => copy_equation(application),
            Self::ToEquation => to_equation(application),
            Self::ToLatex => to_latex(application),
            Self::Toggle => toggle(application),
            Self::ExportPng => export_png(application),
            Self::FormatEquations => format_equations(application),
            Self::ExportHtml => export_html(application),
            Self::BatchConvert => batch_convert(application),
            Self::CheckService => check_service(application),
        }
    }
}

/// How many equations an object holds.
fn equations_in(scope: &Object) -> Result<i32, String> {
    let equations = word::equations(scope).map_err(failed("the selection could not be read"))?;
    word::count(&equations).map_err(failed("the selection could not be read"))
}

/// The reason `selected_latex` gives when there is no text to take. The insertion commands open
/// an empty equation on this, and only on this: a selection that could not be read is an error.
const NOTHING_SELECTED: &str = "nothing is selected";

/// The text of the selection, without the paragraph marks `Range.Text` adds at its end.
fn selected_latex(selection: &Object) -> Result<String, String> {
    let text = word::text(selection).map_err(failed("the selection could not be read"))?;
    let latex = text.trim();
    if latex.is_empty() {
        return Err(NOTHING_SELECTED.to_string());
    }
    Ok(latex.to_owned())
}

/// Where a rendered image goes: next to the document, or in the temporary directory when the
/// document has never been saved.
fn image_path(directory: &str, name: &str) -> PathBuf {
    let stem = Path::new(name).file_stem().map_or_else(
        || "document".to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let directory = if directory.is_empty() {
        std::env::temp_dir()
    } else {
        PathBuf::from(directory)
    };
    directory.join(format!("{stem}-equation.png"))
}

#[cfg(test)]
mod tests {
    use super::{
        Command, DEFAULT_SIZE, bridge_discovery_path_from, editor_in, image_path,
        missing_object_server, parse_bridge_discovery, render_size, usable_size,
    };

    #[test]
    fn the_editor_is_looked_for_beside_the_addin() {
        let directory = std::env::temp_dir().join(format!(
            "mathtype-rs-word-addin-editor-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("scratch directory");
        assert!(editor_in(&directory).is_none());

        let editor = directory.join("mathtype-rs.exe");
        std::fs::write(&editor, b"").expect("editor file");
        assert_eq!(editor_in(&directory), Some(editor));
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_missing_object_server_names_the_lite_install_and_the_fix() {
        let message = missing_object_server();
        assert!(message.contains("lite"), "{message}");
        assert!(message.contains("all users"), "{message}");
    }

    #[test]
    fn the_discovery_file_sits_in_the_appdata_directory() {
        let path =
            bridge_discovery_path_from(Some(std::ffi::OsStr::new(r"C:\Users\me\AppData\Roaming")));
        assert_eq!(
            path,
            Some(
                std::path::Path::new(r"C:\Users\me\AppData\Roaming")
                    .join("mathtype-rs")
                    .join("bridge.json")
            )
        );
        assert_eq!(
            bridge_discovery_path_from(Some(std::ffi::OsStr::new("relative"))),
            None
        );
        assert_eq!(bridge_discovery_path_from(None), None);
    }

    #[test]
    fn the_discovery_file_names_the_port_and_token() {
        let discovery = parse_bridge_discovery(
            "{\"protocol\":2,\"port\":43210,\"token\":\"deadbeef\",\"pid\":7,\"version\":\"1.1.0\"}",
        )
        .expect("a protocol 2 file");
        assert_eq!(discovery.port, 43210);
        assert_eq!(discovery.token, "deadbeef");
    }

    #[test]
    fn an_older_or_broken_discovery_file_falls_back_to_the_legacy_port() {
        assert_eq!(
            parse_bridge_discovery(
                "{\"protocol\":1,\"port\":8760,\"token\":\"old\",\"pid\":1,\"version\":\"0.1.0\"}"
            )
            .map(|discovery| discovery.port),
            None
        );
        assert_eq!(parse_bridge_discovery("not json").map(|d| d.port), None);
        assert_eq!(
            parse_bridge_discovery("{\"protocol\":2,\"port\":0,\"token\":\"token\"}")
                .map(|d| d.port),
            None
        );
        assert_eq!(
            parse_bridge_discovery("{\"protocol\":2,\"port\":8760,\"token\":\"\"}").map(|d| d.port),
            None
        );
    }

    #[test]
    fn the_member_ids_are_unique() {
        // A duplicated id would answer two buttons with the same command, silently.
        let mut ids: Vec<i32> = Command::ALL
            .iter()
            .map(|command| command.dispid())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), Command::ALL.len());
    }

    #[test]
    fn names_and_member_ids_agree_in_both_directions() {
        for command in Command::ALL {
            assert_eq!(Command::from_name(command.name()), Some(command));
            assert_eq!(Command::from_dispid(command.dispid()), Some(command));
        }
    }

    #[test]
    fn the_image_sits_next_to_the_document() {
        let path = image_path(r"C:\docs", "paper.docx");
        assert_eq!(
            path,
            std::path::Path::new(r"C:\docs").join("paper-equation.png")
        );
    }

    #[test]
    fn an_unsaved_document_falls_back_to_the_temporary_directory() {
        let path = image_path("", "Document1");
        assert!(path.starts_with(std::env::temp_dir()));
        assert_eq!(path.file_name().unwrap(), "Document1-equation.png");
    }

    #[test]
    fn an_undefined_font_size_falls_back_to_the_default() {
        // `wdUndefined` is what Word reports for `Font.Size` when the selection mixes sizes.
        assert_eq!(render_size(Some(9_999_999.0)), DEFAULT_SIZE);
    }

    #[test]
    fn a_nonsensical_font_size_falls_back_to_the_default() {
        assert_eq!(render_size(Some(f64::NAN)), DEFAULT_SIZE);
        assert_eq!(render_size(Some(f64::INFINITY)), DEFAULT_SIZE);
        assert_eq!(render_size(Some(-1.0)), DEFAULT_SIZE);
        assert_eq!(render_size(Some(0.0)), DEFAULT_SIZE);
        assert_eq!(render_size(None), DEFAULT_SIZE);
    }

    #[test]
    fn a_size_within_the_usable_range_is_kept() {
        assert_eq!(render_size(Some(4.0)), 4.0);
        assert_eq!(render_size(Some(11.0)), 11.0);
        assert_eq!(render_size(Some(200.0)), 200.0);
    }

    #[test]
    fn a_size_outside_the_usable_range_falls_back_to_the_default() {
        assert_eq!(render_size(Some(3.9)), DEFAULT_SIZE);
        assert_eq!(render_size(Some(201.0)), DEFAULT_SIZE);
    }

    #[test]
    fn an_insertion_keeps_only_a_size_the_host_can_mean() {
        assert_eq!(usable_size(Some(12.0)), Some(12.0));
        assert_eq!(usable_size(Some(10.5)), Some(10.5));
        // `wdUndefined` and values no font can have leave the object at its own default.
        assert_eq!(usable_size(Some(9_999_999.0)), None);
        assert_eq!(usable_size(Some(f64::NAN)), None);
        assert_eq!(usable_size(None), None);
    }
}
