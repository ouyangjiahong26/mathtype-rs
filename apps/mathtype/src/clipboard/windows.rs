//! The Windows clipboard backend: the system owns the data once it is written, so no owner
//! process is needed. Formats are the same four the rest of the editor uses, under the names
//! Windows applications register for them.

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::Globalization::{CP_ACP, WideCharToMultiByte};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::core::{PCSTR, PCWSTR};

use super::{
    Paste, Payload, cf_html, cf_html_fragment, parse_clipboard, parse_plain, utf16_bytes,
    utf16_text,
};
use crate::i18n::{Text, t};

/// `CF_UNICODETEXT` and the legacy ANSI text format.
const CF_UNICODETEXT: u32 = 13;
const CF_TEXT: u32 = 1;

/// The names the editor's own formats take on the Windows clipboard.
const MTEF_FORMAT: &str = mt_mtef::CLIPBOARD_FORMAT;
const HTML_FORMAT: &str = "HTML Format";
const PNG_FORMAT: &str = "PNG";

/// Put every selected format on the clipboard. Windows takes ownership of the memory.
pub fn copy(payload: &Payload) -> Result<(), String> {
    let mut entries: Vec<(u32, Vec<u8>)> = Vec::new();
    if let Some(mtef) = &payload.mtef {
        entries.push((registered(MTEF_FORMAT)?, mtef.clone()));
    }
    if let Some(html) = &payload.html {
        entries.push((registered(HTML_FORMAT)?, cf_html(html).into_bytes()));
    }
    if let Some(latex) = &payload.latex {
        entries.push((CF_UNICODETEXT, utf16_bytes(latex)));
        entries.push((CF_TEXT, ansi_bytes(latex)));
    }
    if let Some(png) = &payload.png {
        entries.push((registered(PNG_FORMAT)?, png.clone()));
    }
    if entries.is_empty() {
        return Err(t!(Text::ClipNoFormat).to_owned());
    }
    unsafe {
        open()?;
        let outcome = fill(&entries);
        let _ = CloseClipboard();
        outcome.map_err(|error| t!(Text::ClipWriteFailed, error = error))
    }
}

/// Read the clipboard, preferring MTEF, then tab-separated text, then HTML, then plain text.
pub fn paste() -> Result<Paste, String> {
    unsafe {
        open()?;
        let outcome = read();
        let _ = CloseClipboard();
        outcome
    }
}

/// The preferences the equation on the clipboard declares.
pub fn preferences() -> Result<mt_mtef::Preferences, String> {
    unsafe {
        open()?;
        let outcome = read_preferences();
        let _ = CloseClipboard();
        outcome
    }
}

/// The body of [`preferences`], with the clipboard already open.
unsafe fn read_preferences() -> Result<mt_mtef::Preferences, String> {
    let format = registered(MTEF_FORMAT)?;
    // SAFETY: the clipboard is open for this thread.
    let Some(data) = (unsafe { read_format(format) }) else {
        return Err(t!(Text::ClipNoMtefWithPreferences).to_owned());
    };
    super::declared_preferences(&data)
}

/// The body of [`paste`], with the clipboard already open.
unsafe fn read() -> Result<Paste, String> {
    let mtef_format = registered(MTEF_FORMAT)?;
    // SAFETY: the clipboard is open for this thread.
    if let Some(data) = unsafe { read_format(mtef_format) } {
        if let Some(paste) = parse_clipboard(MTEF_FORMAT, &data) {
            return Ok(paste);
        }
    }

    // SAFETY: the clipboard is open for this thread.
    let plain = unsafe { read_format(CF_UNICODETEXT) }.map(|bytes| utf16_text(&bytes));
    if let Some(text) = &plain {
        if let Some(paste) = parse_clipboard("text/plain", text.as_bytes()) {
            if matches!(paste, Paste::Table(_)) {
                return Ok(paste);
            }
        }
    }

    let html_format = registered(HTML_FORMAT)?;
    // SAFETY: the clipboard is open for this thread.
    if let Some(data) = unsafe { read_format(html_format) } {
        if let Some(paste) = parse_clipboard("text/html", cf_html_fragment(&data)) {
            return Ok(paste);
        }
    }

    if let Some(text) = plain {
        if let Some(paste) = parse_plain(&text) {
            return Ok(paste);
        }
    }
    Err(t!(Text::ClipNoEquation).to_owned())
}

/// A registered clipboard format, or an error when Windows refuses the name.
fn registered(name: &str) -> Result<u32, String> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the name is NUL terminated.
    let format = unsafe { RegisterClipboardFormatW(PCWSTR(wide.as_ptr())) };
    if format == 0 {
        return Err(t!(Text::ClipRegisterFailed, name = name));
    }
    Ok(format)
}

/// Open the clipboard, retrying briefly while another process holds it.
unsafe fn open() -> Result<(), String> {
    for attempt in 0..10 {
        // SAFETY: the caller runs on one thread; a failed open leaves the clipboard closed.
        if unsafe { OpenClipboard(None) }.is_ok() {
            return Ok(());
        }
        if attempt < 9 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    Err(t!(Text::ClipBusy).to_owned())
}

/// Hand every entry to the clipboard, which takes ownership of the memory.
unsafe fn fill(entries: &[(u32, Vec<u8>)]) -> Result<(), String> {
    // SAFETY: the caller opened the clipboard.
    unsafe { EmptyClipboard() }.map_err(|error| t!(Text::ClipEmptyFailed, error = error))?;
    for (format, bytes) in entries {
        // SAFETY: the clipboard is open, so allocating and handing over memory is valid.
        let handle = unsafe { allocate(bytes)? };
        // SAFETY: the system takes ownership on success, and the block was freshly allocated.
        if unsafe { SetClipboardData(*format, Some(HANDLE(handle.0))) }.is_err() {
            // SAFETY: the system did not take the block, so it is still ours to free.
            unsafe {
                let _ = GlobalFree(Some(handle));
            }
            return Err(t!(Text::ClipWriteFailedPlain).to_owned());
        }
    }
    Ok(())
}

/// A moveable block holding a copy of `bytes`; the caller hands it to the clipboard or frees it.
unsafe fn allocate(bytes: &[u8]) -> Result<HGLOBAL, String> {
    // SAFETY: the allocation is checked before it is locked and written through.
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len())
            .map_err(|error| t!(Text::ClipAllocFailed, error = error))?;
        let target = GlobalLock(handle);
        if target.is_null() {
            let _ = GlobalFree(Some(handle));
            return Err(t!(Text::ClipLockFailed).to_owned());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast::<u8>(), bytes.len());
        let _ = GlobalUnlock(handle);
        Ok(handle)
    }
}

/// Read one format as bytes, or `None` when the clipboard does not offer it.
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

/// The text in the system's own encoding, with its terminating NUL, as `CF_TEXT` expects.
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
