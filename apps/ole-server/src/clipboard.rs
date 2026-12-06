//! The LaTeX source a new object starts from.
//!
//! The host creates an object and activates it before the add-in can hand anything over through
//! the object's own members, so the add-in leaves the source on the clipboard just before it
//! asks the host to create the object. `InitNew` takes it here. Only the format this project
//! writes is read, and it is removed once taken, so an object the user inserts from the host's
//! own menu never inherits an earlier insertion's source.
//!
//! The format name is shared with `apps/word-addin/src/clipboard.rs`. The two applications are
//! separate binaries and do not depend on each other, so the string is written in both places.

use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::core::PCWSTR;

/// The format the add-in writes the LaTeX source under: [`SOURCE_MAGIC`], the full size in points
/// as a little-endian `f64` (zero when it has none), then the LaTeX as UTF-8 with a terminating
/// NUL. Keep in step with `apps/word-addin/src/clipboard.rs`.
const SOURCE_FORMAT: &str = "MathTypeRs LaTeX";

/// Marks a payload that carries the size header. A payload without it is the bare LaTeX an older
/// add-in wrote.
const SOURCE_MAGIC: &[u8; 4] = b"MTL1";

/// The smallest and largest full size an insertion may name, the range the add-in believes.
const MIN_POINTS: f64 = 4.0;
const MAX_POINTS: f64 = 200.0;

/// The source left for the object being created.
pub struct Source {
    /// The full size the add-in asked for, when the payload names one.
    pub size: Option<f64>,
    /// The LaTeX the editor should open on.
    pub latex: String,
}

/// The source left for the object being created, or `None` when the clipboard does not hold one.
pub fn take_source() -> Option<Source> {
    // The host may still be releasing the clipboard right after writing it, so a few short tries.
    let mut opened = false;
    for _ in 0..10 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            opened = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    if !opened {
        return None;
    }
    let source = unsafe { read_and_clear() };
    // SAFETY: the clipboard was opened above and is closed exactly once here.
    let _ = unsafe { CloseClipboard() };
    source
}

/// Reads the source format and removes it, leaving every other format on the clipboard alone.
///
/// # Safety
///
/// The clipboard must be open.
unsafe fn read_and_clear() -> Option<Source> {
    let name: Vec<u16> = SOURCE_FORMAT
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let format = unsafe { RegisterClipboardFormatW(PCWSTR(name.as_ptr())) };
    let handle = unsafe { GetClipboardData(format) }.ok()?;
    let global = HGLOBAL(handle.0);
    // SAFETY: the handle came from the clipboard and is locked for the copy.
    let locked = unsafe { GlobalLock(global) };
    if locked.is_null() {
        return None;
    }
    // SAFETY: the block is at least `size` bytes and locked for the duration of the copy.
    let size = unsafe { GlobalSize(global) };
    let bytes = unsafe { std::slice::from_raw_parts(locked.cast::<u8>(), size) }.to_vec();
    // SAFETY: the block was locked above and is unlocked after the copy.
    let _ = unsafe { GlobalUnlock(global) };
    // SAFETY: the clipboard is open, and a null handle removes only this format.
    let _ = unsafe { SetClipboardData(format, None) };
    Some(parse_source(&bytes))
}

/// The source a payload holds, with or without the size header.
fn parse_source(bytes: &[u8]) -> Source {
    let Some(rest) = bytes.strip_prefix(SOURCE_MAGIC) else {
        // An older add-in wrote the LaTeX without the size header.
        let latex = String::from_utf8_lossy(bytes);
        return Source {
            size: None,
            latex: latex.trim_end_matches('\0').to_owned(),
        };
    };
    let head = rest.get(..std::mem::size_of::<f64>());
    let Some(head) = head else {
        return Source {
            size: None,
            latex: String::new(),
        };
    };
    let candidate = f64::from_le_bytes(head.try_into().expect("the slice is one f64 long"));
    let size = (candidate.is_finite() && (MIN_POINTS..=MAX_POINTS).contains(&candidate))
        .then_some(candidate);
    let latex = String::from_utf8_lossy(&rest[std::mem::size_of::<f64>()..]);
    Source {
        size,
        latex: latex.trim_end_matches('\0').to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{SOURCE_MAGIC, parse_source};

    /// A payload in the format the add-in writes.
    fn payload(size: Option<f64>, latex: &str) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(SOURCE_MAGIC);
        bytes.extend_from_slice(&size.unwrap_or(0.0).to_le_bytes());
        bytes.extend_from_slice(latex.as_bytes());
        bytes.push(0);
        bytes
    }

    #[test]
    fn a_payload_names_its_size_and_text() {
        let source = parse_source(&payload(Some(11.0), "y=x^2"));
        assert_eq!(source.size, Some(11.0));
        assert_eq!(source.latex, "y=x^2");
    }

    #[test]
    fn a_payload_without_a_size_still_reads() {
        let source = parse_source(&payload(None, r"\frac{a}{b}"));
        assert_eq!(source.size, None);
        assert_eq!(source.latex, r"\frac{a}{b}");
    }

    #[test]
    fn the_bare_latex_an_older_addin_wrote_still_reads() {
        let mut bytes = b"x^2".to_vec();
        bytes.push(0);
        let source = parse_source(&bytes);
        assert_eq!(source.size, None);
        assert_eq!(source.latex, "x^2");
    }

    #[test]
    fn a_size_outside_the_believable_range_is_ignored() {
        let source = parse_source(&payload(Some(0.5), "x"));
        assert_eq!(source.size, None);
        assert_eq!(source.latex, "x");
    }

    #[test]
    fn a_truncated_payload_has_no_text() {
        let mut bytes = SOURCE_MAGIC.to_vec();
        bytes.extend_from_slice(&[0u8; 3]);
        let source = parse_source(&bytes);
        assert_eq!(source.size, None);
        assert_eq!(source.latex, "");
    }
}
