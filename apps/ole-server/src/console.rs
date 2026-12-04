//! Standard streams for a program built for the Windows GUI subsystem.
//!
//! A graphical executable has no console of its own, so a console host such as cmd.exe or
//! PowerShell that starts it would see nothing on its standard streams. This module gives those
//! streams back when there is a console to give them back to, and leaves redirection alone.

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{FILE_TYPE_DISK, FILE_TYPE_PIPE, GetFileType};
use windows::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
    SetStdHandle,
};

/// Attach to the console that started this process and point the standard streams at it.
///
/// A stream already redirected to a pipe or a file is usable as it is and is left untouched.
/// When there is no parent console, as for Explorer, Word, WPS or a logon entry, there is
/// nothing to attach to and nothing happens.
pub fn attach_parent_console() {
    use std::os::windows::io::IntoRawHandle;

    unsafe {
        let redirected = |stream| {
            let file_type = GetStdHandle(stream)
                .map(|handle| GetFileType(handle))
                .unwrap_or_default();
            file_type == FILE_TYPE_PIPE || file_type == FILE_TYPE_DISK
        };
        let stdout_redirected = redirected(STD_OUTPUT_HANDLE);
        let stderr_redirected = redirected(STD_ERROR_HANDLE);
        if stdout_redirected && stderr_redirected {
            return;
        }
        if AttachConsole(ATTACH_PARENT_PROCESS).is_err() {
            // No console to attach to. Point the un-redirected streams at NUL so a later
            // println! or eprintln! reports success instead of panicking on an invalid handle.
            for (stream, redirected) in [
                (STD_OUTPUT_HANDLE, stdout_redirected),
                (STD_ERROR_HANDLE, stderr_redirected),
            ] {
                if redirected {
                    continue;
                }
                if let Ok(null) = std::fs::OpenOptions::new().write(true).open("NUL") {
                    let _ = SetStdHandle(stream, HANDLE(null.into_raw_handle()));
                }
            }
            return;
        }
        // Both streams share the console but keep separate handles, as they had before.
        for (stream, redirected) in [
            (STD_OUTPUT_HANDLE, stdout_redirected),
            (STD_ERROR_HANDLE, stderr_redirected),
        ] {
            if redirected {
                continue;
            }
            if let Ok(console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
                let _ = SetStdHandle(stream, HANDLE(console.into_raw_handle()));
            }
        }
    }
}
