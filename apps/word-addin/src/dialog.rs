//! The add-in's input dialogs.
//!
//! Word's object model has no input box, and the ribbon menus that stand in for dialogs
//! elsewhere only offer fixed choices. The break dialog asks for free-text chapter and section
//! numbers; the format dialog asks for a scope, a baseline source and a preset. Both are built
//! through the Win32 dialog manager, whose templates are written here by hand.

use crate::format_choice::{FormatChoice, format_choice};
use crate::i18n::{Text, t};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CB_ADDSTRING,
    CB_GETCURSEL, CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWN, CBS_DROPDOWNLIST, DS_MODALFRAME,
    DS_SETFONT, DialogBoxIndirectParamW, ES_AUTOHSCROLL, EndDialog, GWLP_USERDATA, GetDlgItem,
    GetDlgItemTextW, GetWindowLongPtrW, IDCANCEL, IDOK, MB_ICONWARNING, MB_OK, MessageBoxW,
    SendDlgItemMessageW, SetWindowLongPtrW, WM_COMMAND, WM_INITDIALOG, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_GROUP, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::PCWSTR;

/// A new value the user chose for a break.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakChoice {
    /// The chapter value, when the break carries one.
    pub chapter: Option<usize>,
    /// The section value, when the break carries one.
    pub section: Option<usize>,
    /// Delete the break instead of changing it.
    pub delete: bool,
}

const CHAPTER_ID: i32 = 1001;
const SECTION_ID: i32 = 1002;
const DELETE_ID: i32 = 1003;

/// Asks for a break's new chapter and section values, or its deletion.
///
/// `chapter` and `section` open the dialog with the break's current values. A `None` value
/// hides that field, because the break does not carry it. `None` is returned when the dialog
/// is dismissed.
pub fn ask_break_edit(
    parent: Option<HWND>,
    chapter: Option<usize>,
    section: Option<usize>,
) -> Option<BreakChoice> {
    let mut state = State {
        chapter,
        section,
        result: None,
    };
    let template = template(&state);
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.unwrap_or_default();
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)),
            template.as_ptr() as *const _,
            parent,
            Some(dialog_proc),
            LPARAM(&mut state as *mut State as isize),
        );
    }
    state.result
}

struct State {
    chapter: Option<usize>,
    section: Option<usize>,
    result: Option<BreakChoice>,
}

unsafe extern "system" fn dialog_proc(
    dialog: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_INITDIALOG => {
            let state = lparam.0 as *mut State;
            unsafe { SetWindowLongPtrW(dialog, GWLP_USERDATA, state as isize) };
            1
        }
        WM_COMMAND => {
            let state = unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) } as *mut State;
            if state.is_null() {
                return 0;
            }
            let state = unsafe { &mut *state };
            let id = (wparam.0 & 0xFFFF) as i32;
            if id == IDOK.0 {
                let chapter = match state.chapter {
                    Some(_) => match read_value(dialog, CHAPTER_ID) {
                        Some(value) => Some(value),
                        None => {
                            warn(dialog, t!(Text::ChapterNumberInvalid));
                            return 1;
                        }
                    },
                    None => None,
                };
                let section = match state.section {
                    Some(_) => match read_value(dialog, SECTION_ID) {
                        Some(value) => Some(value),
                        None => {
                            warn(dialog, t!(Text::SectionNumberInvalid));
                            return 1;
                        }
                    },
                    None => None,
                };
                state.result = Some(BreakChoice {
                    chapter,
                    section,
                    delete: false,
                });
                unsafe {
                    let _ = EndDialog(dialog, 1);
                };
                return 1;
            }
            if id == DELETE_ID {
                state.result = Some(BreakChoice {
                    chapter: None,
                    section: None,
                    delete: true,
                });
                unsafe {
                    let _ = EndDialog(dialog, 2);
                };
                return 1;
            }
            if id == IDCANCEL.0 {
                unsafe {
                    let _ = EndDialog(dialog, 0);
                };
                return 1;
            }
            0
        }
        _ => 0,
    }
}

/// The text in one edit field, or None when it is empty or not a positive whole number.
fn read_value(dialog: HWND, id: i32) -> Option<usize> {
    let mut buffer = [0u16; 32];
    let length = unsafe { GetDlgItemTextW(dialog, id, &mut buffer) } as usize;
    let text = String::from_utf16_lossy(&buffer[..length.min(buffer.len())]);
    parse_value(&text)
}

/// A field's text as a counter value: a whole number of 1 or more, surrounding spaces ignored.
fn parse_value(text: &str) -> Option<usize> {
    text.trim()
        .parse::<usize>()
        .ok()
        .filter(|value| *value >= 1)
}

fn warn(dialog: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let title: Vec<u16> = t!(Text::DialogModifyBreak)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            Some(dialog),
            PCWSTR(wide.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONWARNING,
        );
    }
}

/// The state of the format dialog while it is open.
struct FormatState {
    result: Option<FormatChoice>,
}

const SCOPE_SELECTION_ID: i32 = 1101;
const SCOPE_DOCUMENT_ID: i32 = 1102;
const SOURCE_ID: i32 = 1103;
const PRESET_ID: i32 = 1104;

/// Asks for the scope, baseline source and preset of a format run.
pub fn ask_format_equations(parent: Option<HWND>) -> Option<FormatChoice> {
    let mut state = FormatState { result: None };
    let template = format_template();
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.unwrap_or_default();
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)),
            template.as_ptr() as *const _,
            parent,
            Some(format_proc),
            LPARAM(&mut state as *mut FormatState as isize),
        );
    }
    state.result
}

unsafe extern "system" fn format_proc(
    dialog: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_INITDIALOG => {
            let state = lparam.0 as *mut FormatState;
            unsafe { SetWindowLongPtrW(dialog, GWLP_USERDATA, state as isize) };
            for text in [
                t!(Text::SourcePreset),
                t!(Text::SourceClipboard),
                t!(Text::SourceNewEquation),
            ] {
                add_combo_string(dialog, SOURCE_ID, text);
            }
            unsafe {
                SendDlgItemMessageW(dialog, SOURCE_ID, CB_SETCURSEL, WPARAM(0), LPARAM(0));
            }
            for text in [
                t!(Text::PresetDefault),
                t!(Text::PresetClassic),
                t!(Text::PresetCompact),
                t!(Text::PresetLargePrint),
            ] {
                add_combo_string(dialog, PRESET_ID, text);
            }
            unsafe {
                SendDlgItemMessageW(dialog, PRESET_ID, CB_SETCURSEL, WPARAM(0), LPARAM(0));
            }
            set_scope_radio(dialog, SCOPE_DOCUMENT_ID);
            set_preset_enabled(dialog, true);
            1
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let notification = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if id == IDOK.0 {
                let state = unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) } as *mut FormatState;
                if state.is_null() {
                    return 0;
                }
                let scope = if radio_checked(dialog, SCOPE_SELECTION_ID) {
                    0
                } else {
                    1
                };
                let source = unsafe {
                    SendDlgItemMessageW(dialog, SOURCE_ID, CB_GETCURSEL, WPARAM(0), LPARAM(0))
                }
                .0 as i32;
                let preset = read_text(dialog, PRESET_ID);
                unsafe {
                    (*state).result = Some(format_choice(scope, source, &preset));
                    let _ = EndDialog(dialog, IDOK.0 as isize);
                }
                return 1;
            }
            if id == IDCANCEL.0 {
                unsafe {
                    let _ = EndDialog(dialog, IDCANCEL.0 as isize);
                };
                return 1;
            }
            if id == SOURCE_ID && notification == CBN_SELCHANGE {
                let source = unsafe {
                    SendDlgItemMessageW(dialog, SOURCE_ID, CB_GETCURSEL, WPARAM(0), LPARAM(0))
                }
                .0 as i32;
                set_preset_enabled(dialog, source == 0);
                return 1;
            }
            0
        }
        _ => 0,
    }
}

fn add_combo_string(dialog: HWND, id: i32, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        SendDlgItemMessageW(
            dialog,
            id,
            CB_ADDSTRING,
            WPARAM(0),
            LPARAM(wide.as_ptr() as isize),
        );
    }
}

fn read_text(dialog: HWND, id: i32) -> String {
    // Paths can be long; the default 32-unit buffer would truncate them.
    let mut buffer = [0u16; 4096];
    let length = unsafe { GetDlgItemTextW(dialog, id, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn radio_checked(dialog: HWND, id: i32) -> bool {
    unsafe { SendDlgItemMessageW(dialog, id, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1 }
}

fn set_scope_radio(dialog: HWND, checked: i32) {
    for id in [SCOPE_SELECTION_ID, SCOPE_DOCUMENT_ID] {
        let state = if id == checked { 1 } else { 0 };
        unsafe {
            SendDlgItemMessageW(dialog, id, BM_SETCHECK, WPARAM(state as usize), LPARAM(0));
        }
    }
}

fn set_preset_enabled(dialog: HWND, enabled: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(dialog), PRESET_ID) } {
        unsafe {
            let _ = EnableWindow(control, enabled);
        };
    }
}

/// The format dialog's template.
fn format_template() -> Vec<u8> {
    let mut out = Vec::with_capacity(1024);
    push_u32(&mut out, dialog_style());
    push_u32(&mut out, 0);
    push_u16(&mut out, 9);
    push_i16(&mut out, 0);
    push_i16(&mut out, 0);
    push_i16(&mut out, 330);
    push_i16(&mut out, 170);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_utf16(&mut out, t!(Text::DialogFormatTitle));
    push_u16(&mut out, 9);
    push_utf16(&mut out, "Microsoft YaHei UI");
    align(&mut out);

    item(
        &mut out,
        static_style(),
        10,
        10,
        60,
        12,
        0,
        Class::Static,
        t!(Text::LabelScope),
    );
    item(
        &mut out,
        radio_style(true),
        20,
        26,
        100,
        14,
        SCOPE_SELECTION_ID as u16,
        Class::Button,
        t!(Text::ScopeSelection),
    );
    item(
        &mut out,
        radio_style(false),
        140,
        26,
        100,
        14,
        SCOPE_DOCUMENT_ID as u16,
        Class::Button,
        t!(Text::ScopeDocument),
    );
    item(
        &mut out,
        static_style(),
        10,
        50,
        60,
        12,
        0,
        Class::Static,
        t!(Text::LabelBaseline),
    );
    item(
        &mut out,
        combo_style(false),
        20,
        64,
        290,
        80,
        SOURCE_ID as u16,
        Class::ComboBox,
        "",
    );
    item(
        &mut out,
        static_style(),
        10,
        96,
        230,
        12,
        0,
        Class::Static,
        t!(Text::PresetHint),
    );
    item(
        &mut out,
        combo_style(true),
        20,
        110,
        290,
        80,
        PRESET_ID as u16,
        Class::ComboBox,
        "",
    );
    item(
        &mut out,
        button_style(true),
        150,
        140,
        55,
        16,
        IDOK.0 as u16,
        Class::Button,
        t!(Text::ButtonOK),
    );
    item(
        &mut out,
        button_style(false),
        215,
        140,
        55,
        16,
        IDCANCEL.0 as u16,
        Class::Button,
        t!(Text::ButtonCancel),
    );
    out
}

/// The dialog template in memory, as the Win32 dialog manager reads it.
fn template(state: &State) -> Vec<u8> {
    let mut out = Vec::with_capacity(1024);
    let item_count = 3
        + if state.chapter.is_some() { 2 } else { 0 }
        + if state.section.is_some() { 2 } else { 0 };
    push_u32(&mut out, dialog_style());
    push_u32(&mut out, 0);
    push_u16(&mut out, item_count);
    push_i16(&mut out, 0);
    push_i16(&mut out, 0);
    push_i16(&mut out, 340);
    push_i16(&mut out, 140);
    // No menu, the default dialog class, the title, then the DS_SETFONT entry.
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_utf16(&mut out, t!(Text::DialogModifyBreak));
    push_u16(&mut out, 9);
    push_utf16(&mut out, "Microsoft YaHei UI");
    align(&mut out);

    if let Some(value) = state.chapter {
        let text = value.to_string();
        item(
            &mut out,
            static_style(),
            10,
            14,
            50,
            12,
            0,
            Class::Static,
            t!(Text::LabelChapter),
        );
        item(
            &mut out,
            edit_style(),
            70,
            10,
            70,
            14,
            CHAPTER_ID as u16,
            Class::Edit,
            &text,
        );
    }
    if let Some(value) = state.section {
        let text = value.to_string();
        item(
            &mut out,
            static_style(),
            10,
            40,
            50,
            12,
            0,
            Class::Static,
            t!(Text::LabelSection),
        );
        item(
            &mut out,
            edit_style(),
            70,
            36,
            70,
            14,
            SECTION_ID as u16,
            Class::Edit,
            &text,
        );
    }
    item(
        &mut out,
        button_style(true),
        110,
        90,
        55,
        16,
        IDOK.0 as u16,
        Class::Button,
        t!(Text::ButtonOK),
    );
    item(
        &mut out,
        button_style(false),
        175,
        90,
        55,
        16,
        DELETE_ID as u16,
        Class::Button,
        t!(Text::ButtonDelete),
    );
    item(
        &mut out,
        button_style(false),
        240,
        90,
        55,
        16,
        IDCANCEL.0 as u16,
        Class::Button,
        t!(Text::ButtonCancel),
    );
    out
}

fn dialog_style() -> u32 {
    (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | DS_MODALFRAME as u32 | DS_SETFONT as u32
}

fn static_style() -> u32 {
    (WS_CHILD | WS_VISIBLE).0
}

fn edit_style() -> u32 {
    (WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP).0 | ES_AUTOHSCROLL as u32
}

fn button_style(default: bool) -> u32 {
    let base = (WS_CHILD | WS_VISIBLE | WS_TABSTOP).0;
    let kind = if default {
        BS_DEFPUSHBUTTON
    } else {
        BS_PUSHBUTTON
    };
    base | kind as u32
}

fn radio_style(first: bool) -> u32 {
    let base = (WS_CHILD | WS_VISIBLE | WS_TABSTOP).0 | BS_AUTORADIOBUTTON as u32;
    if first { base | WS_GROUP.0 } else { base }
}

fn combo_style(editable: bool) -> u32 {
    let base = (WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | WS_GROUP).0;
    let kind = if editable {
        CBS_DROPDOWN
    } else {
        CBS_DROPDOWNLIST
    };
    base | kind as u32
}

enum Class {
    Static,
    Edit,
    Button,
    ComboBox,
}

impl Class {
    fn atom(self) -> u16 {
        match self {
            Self::Static => 0x0082,
            Self::Edit => 0x0081,
            Self::Button => 0x0080,
            Self::ComboBox => 0x0085,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn item(
    out: &mut Vec<u8>,
    style: u32,
    x: i16,
    y: i16,
    cx: i16,
    cy: i16,
    id: u16,
    class: Class,
    title: &str,
) {
    push_u32(out, style);
    push_u32(out, 0);
    push_i16(out, x);
    push_i16(out, y);
    push_i16(out, cx);
    push_i16(out, cy);
    push_u16(out, id);
    // 0xFFFF marks the next word as a predefined class atom.
    push_u16(out, 0xFFFF);
    push_u16(out, class.atom());
    push_utf16(out, title);
    push_u16(out, 0);
    align(out);
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_i16(out: &mut Vec<u8>, value: i16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_utf16(out: &mut Vec<u8>, text: &str) {
    for unit in text.encode_utf16() {
        push_u16(out, unit);
    }
    push_u16(out, 0);
}

fn align(out: &mut Vec<u8>) {
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

#[cfg(test)]
mod tests {
    use super::{State, align, format_template, parse_value, push_utf16, template};

    #[test]
    fn strings_are_utf16_terminated_and_items_are_word_aligned() {
        let mut out = Vec::new();
        push_utf16(&mut out, "章号");
        assert_eq!(out, vec![0xE0, 0x7A, 0xF7, 0x53, 0x00, 0x00]);
        align(&mut out);
        assert_eq!(out.len() % 4, 0);
    }

    #[test]
    fn the_template_opens_with_the_breaks_current_values() {
        fn contains(bytes: &[u8], text: &str) -> bool {
            let pattern: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            bytes.windows(pattern.len()).any(|window| window == pattern)
        }
        let both = template(&State {
            chapter: Some(14),
            section: Some(27),
            result: None,
        });
        assert!(contains(&both, "14"), "chapter value missing: {both:?}");
        assert!(contains(&both, "27"), "section value missing: {both:?}");
        let chapter_only = template(&State {
            chapter: Some(31),
            section: None,
            result: None,
        });
        assert!(contains(&chapter_only, "31"));
    }

    #[test]
    fn the_template_counts_the_fields_the_break_carries() {
        let both = template(&State {
            chapter: Some(1),
            section: Some(2),
            result: None,
        });
        // cdit follows the two style words of the header.
        assert_eq!(u16::from_le_bytes([both[8], both[9]]), 7);
        assert_eq!(both.len() % 4, 0);

        let chapter_only = template(&State {
            chapter: Some(1),
            section: None,
            result: None,
        });
        assert_eq!(u16::from_le_bytes([chapter_only[8], chapter_only[9]]), 5);
        assert_eq!(chapter_only.len() % 4, 0);
    }

    #[test]
    fn the_format_template_carries_two_dropdowns_and_its_buttons() {
        let template = format_template();
        // cdit follows the two style words of the header.
        assert_eq!(u16::from_le_bytes([template[8], template[9]]), 9);
        assert_eq!(template.len() % 4, 0);
        // Two class atoms name the ComboBox class (0x0085).
        let combos = template
            .windows(4)
            .filter(|window| window.starts_with(&[0xFF, 0xFF, 0x85, 0x00]))
            .count();
        assert_eq!(combos, 2);
    }

    #[test]
    fn a_field_value_is_a_positive_whole_number() {
        assert_eq!(parse_value("5"), Some(5));
        assert_eq!(parse_value("  12  "), Some(12));
        assert_eq!(parse_value(""), None);
        assert_eq!(parse_value("  "), None);
        assert_eq!(parse_value("0"), None);
        assert_eq!(parse_value("-1"), None);
        assert_eq!(parse_value("abc"), None);
        assert_eq!(parse_value("5.5"), None);
    }
}
