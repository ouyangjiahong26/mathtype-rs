//! The macOS clipboard backend: NSPasteboard holds the data once it is written, so no owner
//! process is needed. The MTEF stream keeps its registered format name as a private pasteboard
//! type; HTML, LaTeX text and PNG take the system uniform type identifiers, so browsers and
//! office suites find the flavors they understand.

use crate::i18n::{Text, t};
use objc2_app_kit::NSPasteboard;
use objc2_foundation::{NSData, NSString};

use super::{Paste, Payload, mtef_preferences, negotiate};

/// The pasteboard types each editor format name covers, best first. Pasteboard types match by
/// exact name only, with no equivalence between the modern UTIs and the legacy names: `targets`
/// reports a format when the pasteboard offers any type on its list, and `read` tries them in
/// order. Office for Mac still writes the legacy `HTML` type, older writers plain text as
/// `public.plain-text`, and many macOS applications put TIFF next to PNG.
const FORMAT_TYPES: &[(&str, &[&str])] = &[
    ("text/html", &[HTML_TYPE, LEGACY_HTML_TYPE]),
    ("text/plain", &[TEXT_TYPE, LEGACY_TEXT_TYPE]),
    ("image/png", &[PNG_TYPE, TIFF_TYPE]),
    (mt_mtef::CLIPBOARD_FORMAT, &[MTEF_TYPE]),
];

/// The names the editor's own formats take on the pasteboard.
const MTEF_TYPE: &str = mt_mtef::CLIPBOARD_FORMAT;
const HTML_TYPE: &str = "public.html";
const TEXT_TYPE: &str = "public.utf8-plain-text";
const PNG_TYPE: &str = "public.png";
const LEGACY_HTML_TYPE: &str = "HTML";
const LEGACY_TEXT_TYPE: &str = "public.plain-text";
const TIFF_TYPE: &str = "public.tiff";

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
        return Err(t!(Text::ClipNoFormat).to_owned());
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
        return Err(t!(Text::ClipPasteboardWriteRefused).to_owned());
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
        .ok_or_else(|| t!(Text::ClipPasteboardUnavailable).to_owned())?;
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

/// Read one format's bytes from the pasteboard, trying each type its format covers.
pub(super) fn read(target: &str) -> Result<Vec<u8>, String> {
    let board = NSPasteboard::generalPasteboard();
    let Some((_, candidates)) = FORMAT_TYPES.iter().find(|(name, _)| *name == target) else {
        // Negotiate and the preferences reader only ask for names the table covers.
        return Err(t!(Text::ClipTargetEmpty, target = target));
    };
    for uti in candidates.iter() {
        if let Some(data) = board.dataForType(&NSString::from_str(uti)) {
            return Ok(data.to_vec());
        }
    }
    Err(t!(Text::ClipTargetEmpty, target = target))
}

/// The editor's format name a pasteboard UTI stands for, `None` for types we do not read.
fn internal_name(uti: &str) -> Option<&'static str> {
    FORMAT_TYPES
        .iter()
        .find(|(_name, types)| types.contains(&uti))
        .map(|(name, _types)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_type_table_covers_every_format_without_overlap() {
        // Every format names at least one pasteboard type and no type maps to two formats, so
        // `targets` cannot claim a format `read` would refuse to fetch.
        let mut seen: Vec<&str> = Vec::new();
        for (name, types) in FORMAT_TYPES {
            assert!(!types.is_empty(), "{name} covers no pasteboard types");
            for uti in types.iter() {
                assert!(!seen.contains(uti), "{uti} is claimed by two formats");
                seen.push(uti);
            }
        }
    }

    #[test]
    fn the_mtef_entry_stays_tied_to_the_registered_name() {
        let types: Vec<&str> = FORMAT_TYPES
            .iter()
            .find(|(name, _)| *name == mt_mtef::CLIPBOARD_FORMAT)
            .map(|(_, types)| types.to_vec())
            .expect("the MTEF format is in the table");
        assert_eq!(types, [MTEF_TYPE]);
    }

    #[test]
    fn legacy_names_report_their_format_and_read_their_list() {
        assert_eq!(internal_name(LEGACY_HTML_TYPE), Some("text/html"));
        assert_eq!(internal_name(LEGACY_TEXT_TYPE), Some("text/plain"));
        let candidates = FORMAT_TYPES
            .iter()
            .find(|(name, _)| *name == "text/html")
            .map(|(_, types)| *types)
            .expect("text/html is in the table");
        assert!(candidates.contains(&HTML_TYPE));
        assert!(candidates.contains(&LEGACY_HTML_TYPE));
    }
}
