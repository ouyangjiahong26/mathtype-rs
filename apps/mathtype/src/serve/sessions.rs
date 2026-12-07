//! The `/activate` session registry and the editing sessions behind it.
//!
//! A host add-in cannot run the desktop editor itself, so `/activate` starts one and blocks for
//! the whole session. The registry under a caller's token is how a save the editor makes while
//! it is still open reaches that caller: every save is published here, and the add-in polls it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use super::http::Reply;

/// How often a live editing session looks for a save of the equation file.
const SAVE_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Finished sessions kept so a save the add-in had not fetched yet stays readable.
const KEPT_SESSIONS: usize = 4;

/// The live state of one `/activate` session.
///
/// The add-in's request stays blocked for as long as the editor runs, so every save the editor
/// makes while it is open is published here and the add-in polls it. A finished session keeps
/// its last document so a save the add-in had not fetched yet can still be written back.
pub(crate) struct SessionState {
    pub(crate) created: u64,
    pub(crate) revision: u64,
    pub(crate) active: bool,
    pub(crate) cancelled: bool,
    pub(crate) error: Option<String>,
    pub(crate) document: Option<Vec<u8>>,
}

static SESSION_IDS: AtomicU64 = AtomicU64::new(1);
static SESSIONS: LazyLock<Mutex<HashMap<String, Arc<Mutex<SessionState>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Numbers the equation files of editing sessions. A session's file is its own for as long as
/// the bridge runs, so sessions that are open at once never share one: a shared file is removed
/// by whichever session ends first, and the other one then reads a file that is gone.
static SESSION_FILES: AtomicU64 = AtomicU64::new(0);

/// Lock a mutex, taking the data even if another thread panicked while holding it.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Register one `/activate` session under the add-in's token and answer its shared state.
pub(crate) fn register_session(token: &str) -> Arc<Mutex<SessionState>> {
    let mut sessions = lock(&SESSIONS);
    // Finished sessions are the only ones that may be dropped: a running session's
    // token has to keep answering until its request returns.
    while sessions.len() >= KEPT_SESSIONS {
        let oldest = sessions
            .iter()
            .filter(|(_, state)| !lock(state).active)
            .min_by_key(|(_, state)| lock(state).created)
            .map(|(token, _)| token.clone());
        let Some(oldest) = oldest else {
            break;
        };
        sessions.remove(&oldest);
    }
    let state = Arc::new(Mutex::new(SessionState {
        created: SESSION_IDS.fetch_add(1, Ordering::Relaxed),
        revision: 0,
        active: true,
        cancelled: false,
        error: None,
        document: None,
    }));
    sessions.insert(token.to_owned(), Arc::clone(&state));
    state
}

/// Look one session up by the token the add-in passed to `/activate`.
pub(crate) fn find_session(token: &str) -> Option<Arc<Mutex<SessionState>>> {
    let sessions = lock(&SESSIONS);
    sessions.get(token).cloned()
}

/// Publish a save the add-in can fetch while the editor is still open.
pub(crate) fn publish_save(session: &Arc<Mutex<SessionState>>, revision: u64, document: &[u8]) {
    let mut state = lock(session);
    state.revision = revision;
    state.document = Some(document.to_vec());
    // A save that went through makes an earlier failed one no longer the session's
    // current state.
    state.error = None;
}

/// Record why a save could not be applied, without ending the session.
pub(crate) fn publish_failure(session: &Arc<Mutex<SessionState>>, error: &str) {
    lock(session).error = Some(error.to_owned());
}

/// End a session, keeping the last document readable for an add-in that has not fetched it.
pub(crate) fn finish_session(
    session: &Arc<Mutex<SessionState>>,
    cancelled: bool,
    error: Option<String>,
) {
    let mut state = lock(session);
    state.active = false;
    state.cancelled = cancelled;
    if error.is_some() {
        state.error = error;
    }
}

/// Run one editing session on a staged equation file and return what the editor wrote back.
///
/// The file is seeded with `seed`, the editor runs to completion, and its result is read and
/// removed. `Ok(None)` means the session changed nothing or discarded its changes: the caller must
/// answer with a cancellation instead of inserting or rewriting anything. Failures come back as
/// the reply to answer with.
pub(crate) fn edit_equation_session(kind: &str, seed: &str) -> Result<Option<String>, Reply> {
    edit_equation_session_watched(kind, seed, None)
}

/// Receives each save an editing session makes while the editor is still open.
type SaveObserver<'a> = Option<&'a mut dyn FnMut(&str) -> Result<(), String>>;

/// Run one editing session, optionally reporting each save while the editor is still open.
///
/// `on_save` is called for a save once the equation file has stopped changing, so a half-written
/// file is never handed on. A callback failure is logged and the session continues: the file
/// still holds the last save, and a save that could not be applied must not end the user's
/// session.
pub(crate) fn edit_equation_session_watched(
    kind: &str,
    seed: &str,
    on_save: SaveObserver<'_>,
) -> Result<Option<String>, Reply> {
    let equation_file = std::env::temp_dir().join(format!(
        "mathtype-rs-{kind}-{}-{}.tex",
        std::process::id(),
        SESSION_FILES.fetch_add(1, Ordering::Relaxed)
    ));
    if let Err(error) = std::fs::write(&equation_file, seed) {
        return Err(Reply::text(
            500,
            &format!("cannot stage the equation: {error}"),
        ));
    }
    let editor = match std::env::var_os("MATHTYPE_RS_EDITOR") {
        Some(editor) => run_configured_editor(&editor, &equation_file),
        None => run_builtin_editor(&equation_file),
    };
    let mut editor = match editor {
        Ok(editor) => editor,
        Err(error) => {
            let _ = std::fs::remove_file(&equation_file);
            return Err(Reply::text(
                500,
                &format!("the editor could not be started: {error}"),
            ));
        }
    };
    let finished = if let Some(save) = on_save {
        // The editor writes the equation file on a save and stays open. A change is reported
        // only after two reads agree, so a file caught mid-write is not mistaken for a save.
        let mut last_seen = seed.to_owned();
        let mut candidate: Option<String> = None;
        loop {
            match editor.try_wait() {
                Ok(Some(status)) => {
                    // A save written just before the editor closed still reaches the caller,
                    // including a session whose changes were later discarded.
                    if status.success() || status.code() == Some(crate::SESSION_CANCELLED_EXIT_CODE)
                    {
                        if let Ok(current) = std::fs::read_to_string(&equation_file) {
                            if current != last_seen {
                                if let Err(error) = save(&current) {
                                    eprintln!(
                                        "a save during the editing session was not applied: {error}"
                                    );
                                }
                            }
                        }
                    }
                    break status;
                }
                Ok(None) => {}
                Err(error) => {
                    let _ = std::fs::remove_file(&equation_file);
                    return Err(Reply::text(
                        500,
                        &format!("the editor could not be waited on: {error}"),
                    ));
                }
            }
            std::thread::sleep(SAVE_POLL_INTERVAL);
            let Ok(current) = std::fs::read_to_string(&equation_file) else {
                continue;
            };
            if current == last_seen {
                candidate = None;
                continue;
            }
            if candidate.as_deref() != Some(current.as_str()) {
                candidate = Some(current);
                continue;
            }
            if let Err(error) = save(&current) {
                eprintln!("a save during the editing session was not applied: {error}");
            }
            last_seen = current;
            candidate = None;
        }
    } else {
        match editor.wait() {
            Ok(status) => status,
            Err(error) => {
                let _ = std::fs::remove_file(&equation_file);
                return Err(Reply::text(
                    500,
                    &format!("the editor could not be waited on: {error}"),
                ));
            }
        }
    };
    let outcome = session_result(finished, &equation_file, seed);
    let _ = std::fs::remove_file(&equation_file);
    outcome
}

/// What a finished editor session hands back: the text it saved, nothing when it changed nothing,
/// or the failure to answer with.
///
/// A session that exits successfully but leaves the file as it was has nothing to hand back: the
/// seeded equation is what the caller already had. A session whose changes were discarded has its
/// own exit code, because an earlier save may have left something in the file.
///
/// Cancellation and failure are different exit codes, so an editor that broke is still reported:
/// nothing it left behind is trusted, because it may have died half-way through writing.
fn session_result(
    status: std::process::ExitStatus,
    equation_file: &std::path::Path,
    seed: &str,
) -> Result<Option<String>, Reply> {
    if status.code() == Some(crate::SESSION_CANCELLED_EXIT_CODE) {
        return Ok(None);
    }
    if !status.success() {
        return Err(Reply::text(
            500,
            &format!("the editor exited with {status}; nothing was changed"),
        ));
    }
    match std::fs::read_to_string(equation_file) {
        Ok(text) if text == seed => Ok(None),
        Ok(text) => Ok(Some(text)),
        Err(error) => Err(Reply::text(
            500,
            &format!("the edited equation is unreadable: {error}"),
        )),
    }
}

/// Start `$MATHTYPE_RS_EDITOR`, which takes the equation file as its only argument.
fn run_configured_editor(
    editor: &std::ffi::OsStr,
    equation: &std::path::PathBuf,
) -> Result<std::process::Child, String> {
    let mut command = std::process::Command::new(editor);
    command.arg(equation);
    spawn_without_console(&mut command).map_err(|error| error.to_string())
}

/// Start this same binary in editor mode on the equation file.
///
/// The bridge can outlive its own binary: a rebuild or an upgrade deletes the
/// file `/proc/self/exe` points at while the process keeps running. When that
/// path no longer spawns, fall back to the PATH so the user's click still
/// opens the editor with the freshly built binary.
fn run_builtin_editor(equation: &std::path::PathBuf) -> Result<std::process::Child, String> {
    let mut programs: Vec<std::path::PathBuf> = vec![std::path::PathBuf::from("mathtype-rs")];
    if let Ok(exe) = std::env::current_exe() {
        programs.insert(0, exe);
    }
    let mut last = String::new();
    for program in &programs {
        let mut command = std::process::Command::new(program);
        command.arg("--edit").arg(equation);
        match spawn_without_console(&mut command) {
            Ok(editor) => return Ok(editor),
            Err(error) => {
                last = format!("{}: {}", program.display(), error);
            }
        }
    }
    Err(last)
}

/// Start a command with no console window of its own.
///
/// A bridge started by a logon entry has no console, so Windows would give a console-subsystem
/// editor a new window. The bundled editor is a graphical program, and a configured one should
/// behave the same, so neither gets a window.
fn spawn_without_console(
    command: &mut std::process::Command,
) -> std::io::Result<std::process::Child> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
    }
    command.spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exit status a stand-in editor reports, built from its code.
    ///
    /// A Unix raw status is not the exit code itself: the code sits in the second byte, and a bare
    /// 4 would read as signal 4.
    #[cfg(unix)]
    fn exit_status(code: i32) -> std::process::ExitStatus {
        use std::os::unix::process::ExitStatusExt;
        std::process::ExitStatus::from_raw((code & 0xff) << 8)
    }

    #[cfg(windows)]
    fn exit_status(code: i32) -> std::process::ExitStatus {
        use std::os::windows::process::ExitStatusExt;
        std::process::ExitStatus::from_raw(code as u32)
    }

    /// A staged equation file holding `text`, as the editor would leave it. `tag` keeps tests
    /// that run in parallel from sharing one file.
    fn staged_equation(tag: &str, text: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "mathtype-rs-staged-{tag}-{}.tex",
            std::process::id()
        ));
        std::fs::write(&path, text).expect("stage the equation");
        path
    }

    #[test]
    fn a_cancelled_session_hands_nothing_back() {
        // Closing the editor after typing and then discarding leaves the file holding what was
        // typed; a cancelled session must hand back nothing so no object is inserted or
        // rewritten.
        let path = staged_equation("cancel", "s");
        let cancelled = exit_status(crate::SESSION_CANCELLED_EXIT_CODE);
        assert_eq!(
            cancelled.code(),
            Some(crate::SESSION_CANCELLED_EXIT_CODE),
            "the stand-in status must carry the exit code itself, not a signal"
        );
        let outcome = session_result(cancelled, &path, "x=y");
        let _ = std::fs::remove_file(&path);
        assert!(matches!(outcome, Ok(None)), "{outcome:?}");
    }

    #[test]
    fn an_unchanged_session_hands_nothing_back() {
        // Opening the editor and closing it without touching the file changes nothing.
        let path = staged_equation("unchanged", "a+b");
        let outcome = session_result(exit_status(0), &path, "a+b");
        let _ = std::fs::remove_file(&path);
        assert!(matches!(outcome, Ok(None)), "{outcome:?}");
    }

    #[test]
    fn a_saved_session_hands_the_file_back() {
        let path = staged_equation("saved", "a+b");
        let outcome = session_result(exit_status(0), &path, "x=y");
        let _ = std::fs::remove_file(&path);
        assert_eq!(outcome, Ok(Some("a+b".to_owned())));
    }

    #[test]
    fn a_failed_session_is_still_an_error() {
        let path = staged_equation("failed", "a+b");
        let outcome = session_result(exit_status(3), &path, "x=y");
        let _ = std::fs::remove_file(&path);
        let error = outcome.expect_err("a failed session is an error");
        assert_eq!(error.status, 500, "{error:?}");
    }
}
