//! The X11 clipboard backend: a pasteboard owner process serves the formats until another
//! application takes the clipboard, so copying stages `clipboard_owner.py` and starts it with
//! the payloads it should offer.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::{Paste, Payload, mtef_preferences};
use crate::i18n::{Text, t};

/// Stage the clipboard owner script (deployed with the binary) into the temporary directory.
fn stage_owner_script() -> Result<PathBuf, String> {
    let path = std::env::temp_dir().join(format!(
        "mathtype-clipboard-owner-{}.py",
        std::process::id()
    ));
    std::fs::write(&path, include_str!("../clipboard_owner.py"))
        .map_err(|error| t!(Text::ClipOwnerScriptWriteFailed, error = error))?;
    Ok(path)
}

/// Hand the selected formats to the owner process, which takes over the clipboard.
pub fn copy(payload: &Payload) -> Result<(), String> {
    let script = stage_owner_script()?;
    let mut files = Vec::new();
    for (name, bytes) in [
        (mt_mtef::CLIPBOARD_FORMAT, payload.mtef.as_deref()),
        ("text/html", payload.html.as_deref().map(str::as_bytes)),
        ("text/plain", payload.latex.as_deref().map(str::as_bytes)),
        ("image/png", payload.png.as_deref()),
    ] {
        let Some(bytes) = bytes else {
            continue;
        };
        let safe_name = name.replace('/', "_");
        let path = std::env::temp_dir().join(format!(
            "mathtype-clip-{safe_name}-{}.bin",
            std::process::id()
        ));
        std::fs::write(&path, bytes)
            .map_err(|error| t!(Text::ClipPayloadWriteFailed, error = error))?;
        files.push((name.to_owned(), path));
    }
    if files.is_empty() {
        return Err(t!(Text::ClipNoFormat).to_owned());
    }
    let mut arguments = vec![script.into_os_string()];
    for (name, path) in &files {
        arguments.push("--target".into());
        arguments.push(name.into());
        arguments.push("--file".into());
        arguments.push(path.into());
    }
    // The watch is short because copying happens on the interface thread.
    run_owner("python3", &arguments, std::time::Duration::from_millis(100))
}

/// Start the clipboard owner and report a run that exits within `watch` of starting.
///
/// The owner has to stay alive serving the formats until another program takes the clipboard, so
/// a process that has already exited never put the payload anywhere. Saying the copy succeeded
/// would leave the caller pasting an empty clipboard, and a cut would delete the selection with
/// nothing to put back.
fn run_owner(
    program: &str,
    arguments: &[std::ffi::OsString],
    watch: std::time::Duration,
) -> Result<(), String> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Some(display) = std::env::var_os("DISPLAY") {
        command.env("DISPLAY", display);
    }
    let mut child = command
        .spawn()
        .map_err(|error| t!(Text::ClipOwnerStartFailed, error = error))?;
    let deadline = std::time::Instant::now() + watch;
    loop {
        match child.try_wait() {
            Ok(None) if std::time::Instant::now() >= deadline => return Ok(()),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(5)),
            Ok(Some(status)) => {
                let mut detail = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = std::io::Read::read_to_string(&mut stderr, &mut detail);
                }
                let detail = detail.trim();
                let mut message = if detail.is_empty() {
                    t!(Text::ClipOwnerExited, status = status)
                } else {
                    t!(Text::ClipOwnerExitedWith, status = status, detail = detail)
                };
                if detail.contains("No module named") {
                    message.push_str(t!(Text::ClipOwnerNeedsXlib));
                }
                return Err(message);
            }
            Err(error) => return Err(t!(Text::ClipOwnerStatusFailed, error = error)),
        }
    }
}

/// Read the clipboard and parse, preferring MTEF, then tab-separated text, then HTML, then plain text.
pub fn paste() -> Result<Paste, String> {
    super::negotiate(&targets()?, read)
}

/// The preferences from the MTEF target on the clipboard.
pub fn preferences() -> Result<mt_mtef::Preferences, String> {
    mtef_preferences(&targets()?, read)
}

/// List the targets the clipboard currently offers.
pub(super) fn targets() -> Result<Vec<String>, String> {
    let output = Command::new("xclip")
        .args(["-selection", "clipboard", "-t", "TARGETS", "-o"])
        .output()
        .map_err(|error| t!(Text::ClipTargetsFailed, error = error))?;
    if !output.status.success() {
        return Err(t!(Text::ClipUnavailable).to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && *line != "TARGETS")
        .map(str::to_owned)
        .collect())
}

/// Read one target's bytes from the clipboard.
pub(super) fn read(target: &str) -> Result<Vec<u8>, String> {
    let output = Command::new("xclip")
        .args(["-selection", "clipboard", "-t", target, "-o"])
        .output()
        .map_err(|error| t!(Text::ClipTargetReadFailed, target = target, error = error))?;
    if !output.status.success() || output.stdout.is_empty() {
        return Err(t!(Text::ClipTargetEmpty, target = target));
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_owner_that_exits_reports_the_copy_as_failed() {
        // `false` starts and exits at once, the way the owner does when the interpreter is
        // missing a module. It still needs a turn on the processor, and a loaded machine can
        // withhold that turn for longer than the production watch. The watch here is long enough
        // to see the exit whenever it comes.
        let error = run_owner("false", &[], std::time::Duration::from_secs(60))
            .expect_err("`false` was still running when its watch ended");
        assert!(error.contains("启动后退出"), "{error}");
        assert!(
            error.contains("退出码") || error.contains("exit status"),
            "{error}"
        );
    }
}
