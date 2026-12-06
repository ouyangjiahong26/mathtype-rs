//! The clipboard payload that lets Word build a native equation from our Office Math markup.
//!
//! Word's HTML importer picks the equation branch of an `msEquation` conditional comment and
//! builds an equation from the markup inside it. It reads the equation structure from that
//! markup but takes each run's face from the HTML around the run: `m:sty` is ignored, and a run
//! copied in bare comes back upright, so the runs `mt_omml` leaves italic are wrapped in `<i>`
//! before the payload goes out.

use windows::Win32::Foundation::{E_FAIL, GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::Globalization::{CP_ACP, WideCharToMultiByte};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::core::{Error, PCSTR, PCWSTR, Result, w};

use crate::i18n::{Text, t};

/// The Office Math namespace Office's HTML importer recognises.
pub const HTML_MATH_NAMESPACE: &str = "http://schemas.microsoft.com/office/2004/12/omml";

/// The WordprocessingML namespace Word pairs it with, declared for completeness.
const HTML_WORD_NAMESPACE: &str = "urn:schemas-microsoft-com:office:word";

/// `CF_UNICODETEXT`.
const CF_UNICODETEXT: u32 = 13;

/// `CF_TEXT`, the legacy text format, which spells the text in the system's own encoding.
const CF_TEXT: u32 = 1;

/// The format the equation object server reads its new object's source from. The payload is
/// [`SOURCE_MAGIC`], the full size in points as a little-endian `f64` (zero when the add-in has
/// none), then the LaTeX as UTF-8 with a terminating NUL. Keep in step with
/// `apps/ole-server/src/clipboard.rs`: the two applications are separate binaries, so the name
/// and the layout are written in both places.
const SOURCE_FORMAT: &str = "MathTypeRs LaTeX";

/// Marks a payload that carries the size header. Without it a read falls back to the bare LaTeX
/// an older add-in wrote, so the two layouts cannot be confused by their first bytes.
const SOURCE_MAGIC: &[u8; 4] = b"MTL1";

/// Start of the fragment inside the generated HTML.
const FRAGMENT_START: &str = "<!--StartFragment-->";

/// End of the fragment inside the generated HTML.
const FRAGMENT_END: &str = "<!--EndFragment-->";

/// Opens the branch of the document that holds the equation markup.
const EQUATION_OPEN: &str = "<!--[if gte msEquation 12]>";

/// Closes the equation branch; everything inside is skipped by consumers that are not Word.
const EQUATION_CLOSE: &str = "<![endif]-->";

/// Opens the branch that consumers without equation support see.
const FALLBACK_OPEN: &str = "<![if !msEquation]>";

/// Closes the fallback branch.
const FALLBACK_CLOSE: &str = "<![endif]>";

/// Puts an equation on the clipboard, ready to be pasted into the selection.
///
/// `omml` is an `<m:oMath>` fragment and `latex` the plain text fallback. The clipboard also gets
/// `CF_UNICODETEXT`, so applications that cannot take the markup see the LaTeX source. When the
/// caller has the equation stream, it is written under the editor's custom format so a format
/// run can take the source formula's preferences as its baseline.
pub fn put_equation(omml: &str, latex: &str, mtef: Option<&[u8]>) -> Result<()> {
    let markup = mark_italic_runs(omml).replace(mt_omml::NAMESPACE, HTML_MATH_NAMESPACE);
    let fragment = format!(
        "{EQUATION_OPEN}{markup}{EQUATION_CLOSE}{FALLBACK_OPEN}<span>{}</span>{FALLBACK_CLOSE}",
        escape(latex)
    );
    let html = cf_html(&fragment);
    let text: Vec<u8> = latex
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    let mtef_name: Vec<u16> = mt_mtef::CLIPBOARD_FORMAT
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: the clipboard is opened, filled with moveable memory that the system takes over,
    // and closed again before returning.
    unsafe {
        OpenClipboard(None)?;
        let mut entries: Vec<(u32, &[u8])> = Vec::new();
        if let Some(mtef) = mtef {
            entries.push((RegisterClipboardFormatW(PCWSTR(mtef_name.as_ptr())), mtef));
        }
        entries.push((RegisterClipboardFormatW(w!("HTML Format")), html.as_bytes()));
        entries.push((CF_UNICODETEXT, &text));
        let outcome = fill(&entries);
        let _ = CloseClipboard();
        outcome
    }
}

/// The preferences the equation on the clipboard declares.
///
/// Only the equation stream carries a preference table; HTML, LaTeX and pictures have no sizes
/// or styles to take, and a stream that declares no preferences is refused rather than guessed.
pub fn preferences() -> Result<mt_mtef::Preferences> {
    unsafe {
        OpenClipboard(None)?;
        let outcome = read_preferences();
        let _ = CloseClipboard();
        outcome
    }
}

unsafe fn read_preferences() -> Result<mt_mtef::Preferences> {
    let name: Vec<u16> = mt_mtef::CLIPBOARD_FORMAT
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let format = unsafe { RegisterClipboardFormatW(PCWSTR(name.as_ptr())) };
    let Some(bytes) = (unsafe { read_format(format) }) else {
        return Err(Error::new(E_FAIL, t!(Text::ClipNoPreferences)));
    };
    let parsed = mt_mtef::read(&bytes)
        .map_err(|error| Error::new(E_FAIL, t!(Text::ClipReadFailed, error = error)))?;
    parsed
        .declared_preferences()
        .ok_or_else(|| Error::new(E_FAIL, t!(Text::ClipNoDeclaration)))
}

/// One registered format's bytes, or `None` when the clipboard does not offer it.
///
/// # Safety
///
/// The clipboard must be open.
unsafe fn read_format(format: u32) -> Option<Vec<u8>> {
    // SAFETY: the caller opened the clipboard.
    let handle = unsafe { GetClipboardData(format) }.ok()?;
    let global = HGLOBAL(handle.0);
    // SAFETY: the handle came from the clipboard and is locked for the copy.
    let target = unsafe { GlobalLock(global) };
    if target.is_null() {
        return None;
    }
    // SAFETY: the block is at least `size` bytes and locked for the duration of the copy.
    let size = unsafe { GlobalSize(global) };
    let bytes = unsafe { std::slice::from_raw_parts(target.cast::<u8>(), size) }.to_vec();
    // SAFETY: the block was locked above and is unlocked after the copy.
    unsafe {
        let _ = GlobalUnlock(global);
    }
    Some(bytes)
}

/// Puts the LaTeX source and its full size on the clipboard for the object server to take as it
/// creates the object.
///
/// Creating an equation object gives its server no chance to take the source through a member:
/// the host creates and activates the object before the add-in can hand anything over. The source
/// is therefore left under `SOURCE_FORMAT`, which only this project reads, and the server takes it
/// in `InitNew`. The size travels with it because the host caches the object's first picture: a
/// size set only after creation leaves the cached picture at the wrong size, and the host crops it
/// to the shape. The text formats stay on the clipboard for the paste fallback and for putting the
/// source back when an insertion fails.
pub fn put_latex(latex: &str, size_points: Option<f64>) -> Result<()> {
    let unicode: Vec<u8> = latex
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    let ansi = ansi_bytes(latex);
    let mut source: Vec<u8> =
        Vec::with_capacity(SOURCE_MAGIC.len() + std::mem::size_of::<f64>() + latex.len() + 1);
    source.extend_from_slice(SOURCE_MAGIC);
    source.extend_from_slice(&size_points.unwrap_or(0.0).to_le_bytes());
    source.extend_from_slice(latex.as_bytes());
    source.push(0);
    let source_name: Vec<u16> = SOURCE_FORMAT
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: the clipboard is opened, filled with moveable memory that the system takes over, and
    // closed again before returning.
    unsafe {
        OpenClipboard(None)?;
        let outcome = fill(&[
            (
                RegisterClipboardFormatW(PCWSTR(source_name.as_ptr())),
                &source,
            ),
            (CF_UNICODETEXT, &unicode),
            (CF_TEXT, &ansi),
        ]);
        let _ = CloseClipboard();
        outcome
    }
}

/// Wraps every run Office Math leaves italic in `<i>`, which is where Word's importer reads a
/// run's face from.
///
/// `mt_omml::write` writes run properties for every other face and for normal text, so a run
/// without `<m:rPr>` is the italic one. The wrap goes around the run element, not its text, so
/// the rest of the markup reaches the importer as written.
fn mark_italic_runs(omml: &str) -> String {
    const RUN_OPEN: &str = "<m:r>";
    const RUN_CLOSE: &str = "</m:r>";
    let mut marked = String::with_capacity(omml.len());
    let mut rest = omml;
    while let Some(open) = rest.find(RUN_OPEN) {
        let body_start = open + RUN_OPEN.len();
        let Some(body_length) = rest[body_start..].find(RUN_CLOSE) else {
            break;
        };
        let run_end = body_start + body_length + RUN_CLOSE.len();
        marked.push_str(&rest[..open]);
        if rest[body_start..].starts_with("<m:rPr") {
            marked.push_str(&rest[open..run_end]);
        } else {
            marked.push_str("<i>");
            marked.push_str(&rest[open..run_end]);
            marked.push_str("</i>");
        }
        rest = &rest[run_end..];
    }
    marked.push_str(rest);
    marked
}

/// The text in the system's own encoding, with its terminating NUL.
fn ansi_bytes(text: &str) -> Vec<u8> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the first call only measures, and the second writes into a buffer of that size.
    unsafe {
        let length = WideCharToMultiByte(CP_ACP, 0, &wide, None, PCSTR::null(), None);
        if length <= 0 {
            return Vec::new();
        }
        let mut bytes = vec![0u8; length as usize];
        let written = WideCharToMultiByte(CP_ACP, 0, &wide, Some(&mut bytes), PCSTR::null(), None);
        bytes.truncate(written.max(0) as usize);
        bytes
    }
}

/// Builds the `HTML Format` payload: a byte-offset header followed by the markup.
fn cf_html(fragment: &str) -> String {
    // The offsets are byte counts from the start of the payload, and the header has a fixed width,
    // so the fragment position can be computed before the header itself is written.
    let html = format!(
        "<html xmlns:m=\"{HTML_MATH_NAMESPACE}\" xmlns:w=\"{HTML_WORD_NAMESPACE}\">\
         <head><meta http-equiv=Content-Type content=\"text/html; charset=utf-8\"></head><body>\
         {FRAGMENT_START}{fragment}{FRAGMENT_END}</body></html>"
    );
    let blank = header(0, 0, 0, 0);
    let start_html = blank.len();
    let start_fragment = start_html
        + html.find(FRAGMENT_START).expect("marker is written above")
        + FRAGMENT_START.len();
    let header = header(
        start_html,
        start_html + html.len(),
        start_fragment,
        start_fragment + fragment.len(),
    );
    format!("{header}{html}")
}

/// The `HTML Format` header, with the offsets written as ten decimal digits.
fn header(
    start_html: usize,
    end_html: usize,
    start_fragment: usize,
    end_fragment: usize,
) -> String {
    format!(
        "Version:1.0\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\n\
         StartFragment:{start_fragment:010}\r\nEndFragment:{end_fragment:010}\r\n"
    )
}

/// Replaces the characters that may not appear literally in HTML text.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// Hands every entry to the clipboard, which takes ownership of the memory.
///
/// # Safety
///
/// The clipboard must be open.
unsafe fn fill(entries: &[(u32, &[u8])]) -> Result<()> {
    // SAFETY: the caller opened the clipboard for this thread.
    unsafe { EmptyClipboard()? };
    for (format, bytes) in entries {
        // SAFETY: the clipboard is open, so allocating and handing over memory is valid.
        let handle = unsafe { allocate(bytes)? };
        // SAFETY: `handle` is a freshly allocated moveable block the system takes over on success.
        if unsafe { SetClipboardData(*format, Some(HANDLE(handle.0))) }.is_err() {
            // SAFETY: the system did not take the block, so it is still ours to free.
            unsafe {
                let _ = GlobalFree(Some(handle));
            }
            return Err(Error::from(E_FAIL));
        }
    }
    Ok(())
}

/// A moveable block holding a copy of `bytes`.
///
/// # Safety
///
/// The caller owns the returned handle and must either free it or hand it to the clipboard.
unsafe fn allocate(bytes: &[u8]) -> Result<HGLOBAL> {
    // SAFETY: the allocation is checked before it is locked and written through.
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let target = GlobalLock(handle);
        if target.is_null() {
            let _ = GlobalFree(Some(handle));
            return Err(Error::from(E_FAIL));
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast::<u8>(), bytes.len());
        let _ = GlobalUnlock(handle);
        Ok(handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_offsets_point_at_the_fragment() {
        let html = cf_html("<m:oMath>x</m:oMath>");
        let field = |name: &str| -> usize {
            html.lines()
                .find_map(|line| line.strip_prefix(name))
                .unwrap_or_else(|| panic!("{name} header line is present"))
                .parse()
                .expect("the offset is a number")
        };
        let start = field("StartFragment:");
        let end = field("EndFragment:");
        assert_eq!(&html[start..end], "<m:oMath>x</m:oMath>");
        assert_eq!(
            field("StartHTML:"),
            html.find("<html")
                .expect("the html element follows the header")
        );
        assert_eq!(field("EndHTML:"), html.len());
    }

    #[test]
    fn html_offsets_are_bytes_not_characters() {
        // The equation markup holds characters outside ASCII, and the offsets must still address
        // the fragment: Word reads the payload as UTF-8 bytes.
        let html = cf_html("<m:r><m:t>α</m:t></m:r>");
        let start: usize = html
            .lines()
            .find_map(|line| line.strip_prefix("StartFragment:"))
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(
            &html[start..start + "<m:r><m:t>α</m:t></m:r>".len()],
            "<m:r><m:t>α</m:t></m:r>"
        );
    }

    #[test]
    fn equation_payload_keeps_the_markup_and_the_namespace_word_wants() {
        let html = cf_html("fragment");
        assert!(html.contains(HTML_MATH_NAMESPACE));
        assert!(html.contains(FRAGMENT_START));
    }

    #[test]
    fn escaping_removes_markup_characters() {
        assert_eq!(escape(r"a<&b>"), "a&lt;&amp;b&gt;");
    }

    #[test]
    fn an_italic_run_reaches_word_marked() {
        assert_eq!(
            mark_italic_runs("<m:oMath><m:r><m:t>a</m:t></m:r></m:oMath>"),
            "<m:oMath><i><m:r><m:t>a</m:t></m:r></i></m:oMath>"
        );
    }

    #[test]
    fn an_upright_run_keeps_its_properties() {
        let omml = "<m:oMath><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>2</m:t></m:r></m:oMath>";
        assert_eq!(mark_italic_runs(omml), omml);
    }

    #[test]
    fn a_normal_text_run_stays_unmarked() {
        let omml =
            "<m:oMath><m:r><m:rPr><m:nor m:val=\"1\"/></m:rPr><m:t>sin</m:t></m:r></m:oMath>";
        assert_eq!(mark_italic_runs(omml), omml);
    }

    #[test]
    fn only_the_italic_runs_of_a_mixed_equation_are_marked() {
        let omml = "<m:f><m:num><m:r><m:t>a</m:t></m:r></m:num>\
                    <m:den><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>2</m:t></m:r></m:den></m:f>";
        assert_eq!(
            mark_italic_runs(omml),
            "<m:f><m:num><i><m:r><m:t>a</m:t></m:r></i></m:num>\
             <m:den><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>2</m:t></m:r></m:den></m:f>"
        );
    }
}
