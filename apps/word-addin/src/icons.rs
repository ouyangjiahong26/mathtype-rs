//! The ribbon button icons, answered by the one `GetImage` callback.
//!
//! The artwork is the set every add-in shares (`apps/wps-addin/images`: 32 px PNG with
//! transparency). Office's `getImage` wants an `IPictureDisp`, and the loader behind
//! `OleLoadPictureFile` reads BMP, GIF and JPEG but not PNG, and knows no alpha channel, so the
//! install script converts each PNG into a 24-bit BMP with the transparent pixels painted the
//! magenta Office treats as the transparent colour key (`install.ps1`). The files sit next to the
//! registered DLL, under `images\`.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Com::IDispatch;
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
use windows::Win32::System::Ole::OleLoadPictureFile;
use windows::core::{PCWSTR, Result};

use crate::com::Variant;

/// The icon of each ribbon button id: the PNG file name in the shared set, and so the BMP file
/// name the install script writes (`insert_inline.png` becomes `insert_inline.bmp`).
pub const ICONS: &[(&str, &str)] = &[
    ("btnInsertInline", "insert_inline.png"),
    ("btnInsertDisplay", "insert_display.png"),
    ("btnInsertNumberedRight", "insert_numbered_right.png"),
    ("btnInsertNumberedLeft", "insert_numbered_left.png"),
    ("btnInsertChapterBreak", "chapter_break.png"),
    ("btnInsertSectionBreak", "section_break.png"),
    ("btnModifyBreak", "modify_break.png"),
    ("btnCrossReference", "cross_reference.png"),
    ("btnNumberEquations", "numbering_settings.png"),
    ("btnEditEquation", "edit_equation.png"),
    ("btnCopyEquation", "copy_equation.png"),
    ("btnLatexToEquation", "to_equation.png"),
    ("btnEquationToLatex", "to_latex.png"),
    ("btnToggleTex", "toggle.png"),
    ("btnExportPng", "export_png.png"),
    ("btnFormatEquations", "format_equations.png"),
    ("btnBatchConvert", "batch_convert.png"),
    ("btnExportHtml", "export_html.png"),
    ("btnCheckBridge", "check_bridge.png"),
];

/// The BMP file name of button `id`'s icon, or None for an id without one.
pub fn bitmap_name(id: &str) -> Option<String> {
    ICONS.iter().find(|(name, _)| *name == id).map(|(_, png)| {
        Path::new(png)
            .with_extension("bmp")
            .to_string_lossy()
            .into_owned()
    })
}

/// The `IPictureDisp` Office draws for button `id`.
///
/// A button without an icon, or whose file is missing, is reported as an error: Office then
/// draws the button without a picture, and the message names what is missing.
pub fn picture(id: &str) -> Result<IDispatch> {
    let name = bitmap_name(id).ok_or_else(|| {
        windows::core::Error::new(
            windows::Win32::Foundation::E_INVALIDARG,
            format!("no icon for {id}"),
        )
    })?;
    let path = library_directory()?.join("images").join(&name);
    if !path.is_file() {
        return Err(windows::core::Error::new(
            windows::Win32::Foundation::E_FAIL,
            format!(
                "{} is missing; run install.ps1 in apps/word-addin",
                path.display()
            ),
        ));
    }
    let file = Variant::bstr(&path.to_string_lossy());
    // SAFETY: the variant holds a BSTR for the whole call and the file name is read from it.
    unsafe { OleLoadPictureFile(file.raw()) }
}

/// The directory this DLL was loaded from.
///
/// An in-process server is not told its own path, so the loader is asked instead: the module
/// containing a function of this DLL is this DLL.
pub fn library_directory() -> Result<PathBuf> {
    // SAFETY: `library_directory` is code in this DLL, which is what the flag asks for, and
    // `module` is a valid slot for the answer. The DLL stays loaded while the add-in is
    // connected, so its reference count is left alone.
    let module = unsafe {
        let mut module = HMODULE::default();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR::from_raw((library_directory as *const ()).cast::<u16>()),
            &mut module,
        )?;
        module
    };
    let mut buffer = vec![0u16; 1024];
    // SAFETY: the buffer is valid for writes for its whole length.
    let length = unsafe { GetModuleFileNameW(Some(module), &mut buffer) } as usize;
    if length == 0 || length >= buffer.len() {
        return Err(windows::core::Error::from_thread());
    }
    buffer.truncate(length);
    let path = PathBuf::from(String::from_utf16(&buffer)?);
    Ok(path.parent().unwrap_or(&path).to_path_buf())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{ICONS, bitmap_name};

    #[test]
    fn every_icon_names_a_png_of_the_shared_set() {
        let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wps-addin/images");
        assert_eq!(ICONS.len(), 19);
        for (id, png) in ICONS {
            assert!(
                images.join(png).is_file(),
                "{id} points at a missing icon: {png}"
            );
            assert_eq!(
                bitmap_name(id).as_deref(),
                Some(png.replace(".png", ".bmp").as_str())
            );
        }
        assert_eq!(bitmap_name("btnUnknown"), None);
    }
}
