//! The macOS clipboard backend: NSPasteboard holds the data once it is written, so no owner
//! process is needed. The MTEF stream keeps its registered format name as a private pasteboard
//! type; HTML, LaTeX text and PNG take the system uniform type identifiers, so browsers and
//! office suites find the flavors they understand.

use objc2_app_kit::NSPasteboard;
use objc2_foundation::{NSData, NSString};

use super::{Paste, Payload, mtef_preferences, negotiate};

/// The names the editor's own formats take on the pasteboard.
const MTEF_TYPE: &str = mt_mtef::CLIPBOARD_FORMAT;
const HTML_TYPE: &str = "public.html";
const TEXT_TYPE: &str = "public.utf8-plain-text";
const PNG_TYPE: &str = "public.png";

/// Put every selected format on the pasteboard. The system owns the memory afterwards.
pub fn copy(payload: &Payload) -> Result<(), String> {
    let selected: [Option<(&str, &[u8])>; 4] = [
        payload.mtef.as_deref().map(|bytes| (MTEF_TYPE, bytes)),
        payload
            .html
            .as_deref()
            .map(|bytes| (HTML_TYPE, bytes.as_bytes())),
        payload
            .latex
            .as_deref()
            .map(|bytes| (TEXT_TYPE, bytes.as_bytes())),
        payload.png.as_deref().map(|bytes| (PNG_TYPE, bytes)),
    ];
    if selected.iter().all(Option::is_none) {
        return Err("没有选中的剪贴板格式".to_owned());
    }
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    let mut written = 0;
    for (name, bytes) in selected.into_iter().flatten() {
        let data = NSData::with_bytes(bytes);
        if board.setData_forType(Some(&data), &NSString::from_str(name)) {
            written += 1;
        }
    }
    if written == 0 {
        return Err("写入剪贴板失败：NSPasteboard 拒收全部格式".to_owned());
    }
    Ok(())
}

/// Read the pasteboard and parse, preferring MTEF, then tab-separated text, then HTML, then
/// plain text.
pub fn paste() -> Result<Paste, String> {
    negotiate(&targets()?, read)
}

/// The preferences the equation on the pasteboard declares.
pub fn preferences() -> Result<mt_mtef::Preferences, String> {
    mtef_preferences(&targets()?, read)
}

/// List the editor's format names the pasteboard currently offers.
pub(super) fn targets() -> Result<Vec<String>, String> {
    let types = NSPasteboard::generalPasteboard()
        .types()
        .ok_or_else(|| "剪贴板不可用".to_owned())?;
    let mut names: Vec<String> = Vec::new();
    for uti in types.to_vec() {
        if let Some(name) = internal_name(&uti.to_string()) {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
        }
    }
    Ok(names)
}

/// Read one format's bytes from the pasteboard.
pub(super) fn read(target: &str) -> Result<Vec<u8>, String> {
    let uti = match target {
        "text/html" => HTML_TYPE,
        "text/plain" => TEXT_TYPE,
        "image/png" => PNG_TYPE,
        // MTEF keeps its registered name as the pasteboard type.
        _ => MTEF_TYPE,
    };
    NSPasteboard::generalPasteboard()
        .dataForType(&NSString::from_str(uti))
        .map(|data| data.to_vec())
        .ok_or_else(|| format!("剪贴板 {target} 没有内容"))
}

/// The editor's format name a pasteboard UTI stands for, `None` for types we do not read.
fn internal_name(uti: &str) -> Option<&'static str> {
    match uti {
        MTEF_TYPE => Some(mt_mtef::CLIPBOARD_FORMAT),
        // Office for Mac still writes the legacy "HTML" type alongside the UTI.
        "public.html" | "HTML" => Some("text/html"),
        "public.utf8-plain-text" | "public.plain-text" => Some("text/plain"),
        // TIFF is what many macOS applications put on the pasteboard next to PNG.
        "public.png" | "public.tiff" => Some("image/png"),
        _ => None,
    }
}
