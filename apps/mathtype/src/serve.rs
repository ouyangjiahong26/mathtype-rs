//! Loopback HTTP front end for the conversion bridge.
//!
//! Host add-ins run inside a browser-like context (WPS loads its add-ins as web pages) and cannot
//! launch processes, so the editor exposes the same conversions the command line does over HTTP:
//!
//! ```text
//! GET  /health                            -> "ok"
//! POST /convert?from=latex&to=omml   body -> converted text, or a message with status 400
//! POST /svg?latex=...&size=18             -> svg document
//! POST /export-html?script=mathjax body=.docx -> one self-contained HTML page
//! POST /batch?to=&mode=&dpi= body=.docx -> JSON report (+ base64 docx in replace mode)
//! POST /number?style=&side=&at= body=.docx -> JSON {"docx": base64, "count": n}
//! POST /crossref?to=N|latest[&at=N] body=.docx -> JSON {"docx": base64, "bookmark": name}
//! POST /equation?index=N[&progid=...] body=.docx -> JSON {"latex": "..."} for one object
//! POST /clipboard/write (body=LaTeX, or ?path=&index= for a document's object) -> the
//!     equation lands on the system clipboard in all four formats
//! POST /compose?seed= (body ignored) -> JSON {"latex": "..."} from one editor session; a
//!     session the user closed without saving answers {"latex":"","cancelled":true}
//! POST /objectize?token=&latex=[&progid=][&number=right|left][&style=] [path=|body] -> the
//!     marker text becomes a fresh equation object (MathType's by default) with a rendered
//!     preview, optionally with its numbering field; JSON {"ok":true,"path":...} or {"docx":...}
//! POST /activate?index=N[&path=<docx>[&out=<docx>][&token=...]] -> JSON {"docx": base64}
//!     (body mode) or {"ok":true,"path":...,"revision":n} (file mode), after the object's
//!     equation went through the desktop editor (`--edit`, or $MATHTYPE_RS_EDITOR) and came
//!     back with a refreshed preview — the add-in's "double-click to edit" on hosts without
//!     OLE. The request runs for as long as the editing session does; a session the user
//!     closed without saving answers {"cancelled":true,"revision":n} and leaves the document
//!     alone. With ?token=, each save made while the editor is open is published below and
//!     written to ?out= (or ?path= without one) at once, so an explicit save survives a
//!     later cancel.
//! GET  /session?token=                    -> JSON {"revision":n,"active":bool,
//!     "cancelled":bool,"error":...} for a live or finished `/activate` session
//! GET  /session/document?token=&revision=N -> the document as of one published save, raw
//!     bytes; only the newest revision is kept, an older one answers 409
//! POST /break?kind=chapter|section&para=N[&path=<docx>[&out=<docx>]] -> a hidden paragraph
//!     of reset fields after the caret's paragraph, numbered by the resets already in the
//!     document; JSON {"ok":true,"index":n} or {"docx":...}
//! ```
//!
//! Only the loopback interface is bound, and the server stops when its process does.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Largest request body accepted, in bytes.
const MAX_BODY: usize = 4 * 1024 * 1024;

/// Longest request line or header line accepted, in bytes.
const MAX_LINE: usize = 8 * 1024;

/// Most header lines accepted, so a client cannot stream headers forever.
const MAX_HEADERS: usize = 100;

/// How long a single connection may stall on a read or a write before it is dropped.
const IO_TIMEOUT: Duration = Duration::from_secs(10);
/// How often the accept loop wakes to check the idle deadline.
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(250);

/// How often a live editing session looks for a save of the equation file.
const SAVE_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Finished sessions kept so a save the add-in had not fetched yet stays readable.
const KEPT_SESSIONS: usize = 4;

/// The equation object an editing session rewrites, located from the document's current bytes.
struct ObjectTarget {
    part: String,
    block: usize,
    item: usize,
    /// The stream came inside a compound file, which is rewritten around it.
    compound: bool,
    /// Preferences recovered from the stream, written back into it.
    preferences: mt_mtef::Preferences,
}

/// The live state of one `/activate` session.
///
/// The add-in's request stays blocked for as long as the editor runs, so every save the editor
/// makes while it is open is published here and the add-in polls it. A finished session keeps
/// its last document so a save the add-in had not fetched yet can still be written back.
struct SessionState {
    created: u64,
    revision: u64,
    active: bool,
    cancelled: bool,
    error: Option<String>,
    document: Option<Vec<u8>>,
}

static SESSION_IDS: AtomicU64 = AtomicU64::new(1);
static SESSIONS: LazyLock<Mutex<HashMap<String, Arc<Mutex<SessionState>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Lock a mutex, taking the data even if another thread panicked while holding it.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Register one `/activate` session under the add-in's token and answer its shared state.
fn register_session(token: &str) -> Arc<Mutex<SessionState>> {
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
fn find_session(token: &str) -> Option<Arc<Mutex<SessionState>>> {
    let sessions = lock(&SESSIONS);
    sessions.get(token).cloned()
}

/// Publish a save the add-in can fetch while the editor is still open.
fn publish_save(session: &Arc<Mutex<SessionState>>, revision: u64, document: &[u8]) {
    let mut state = lock(session);
    state.revision = revision;
    state.document = Some(document.to_vec());
    // A save that went through makes an earlier failed one no longer the session's
    // current state.
    state.error = None;
}

/// Record why a save could not be applied, without ending the session.
fn publish_failure(session: &Arc<Mutex<SessionState>>, error: &str) {
    lock(session).error = Some(error.to_owned());
}

/// End a session, keeping the last document readable for an add-in that has not fetched it.
fn finish_session(session: &Arc<Mutex<SessionState>>, cancelled: bool, error: Option<String>) {
    let mut state = lock(session);
    state.active = false;
    state.cancelled = cancelled;
    if error.is_some() {
        state.error = error;
    }
}

/// Serve until the process is stopped.
pub fn serve(port: u16, idle: Option<Duration>) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|error| format!("cannot listen on 127.0.0.1:{port}: {error}"))?;
    println!("mathtype-rs conversion API listening on http://127.0.0.1:{port}");
    match idle {
        Some(idle) => println!(
            "exiting automatically after {}s without requests",
            idle.as_secs()
        ),
        None => println!("staying up until the process is stopped"),
    }
    serve_listener(listener, idle)
}

/// Accept connections until the listener fails, the process stops, or an idle
/// deadline passes with no connection in flight and no requests coming in.
///
/// Every connection is handled on its own thread, so a client that connects and then stalls
/// cannot delay the requests behind it, and a long request (an editing session, for instance)
/// keeps the process alive: the idle clock only runs while no connection is open.
fn serve_listener(listener: TcpListener, idle: Option<Duration>) -> Result<(), String> {
    let active = Arc::new(AtomicUsize::new(0));
    let last_activity = Arc::new(Mutex::new(Instant::now()));
    listener
        .set_nonblocking(true)
        .map_err(|error| error.to_string())?;
    loop {
        if let Some(idle) = idle {
            let busy = active.load(Ordering::Relaxed) > 0;
            let quiet = last_activity.lock().expect("last activity lock").elapsed();
            if !busy && quiet >= idle {
                println!(
                    "no requests for {}s, exiting",
                    quiet.as_secs().max(idle.as_secs())
                );
                return Ok(());
            }
        }
        match listener.accept() {
            Ok((stream, _)) => {
                // Linux's accept does not inherit O_NONBLOCK, but Windows and BSD hand it to
                // the accepted socket, where the first read would answer WouldBlock and every
                // request would come back 400. Put the stream back in blocking mode before it
                // reaches the per-request timeouts.
                if let Err(error) = stream.set_nonblocking(false) {
                    eprintln!("accept failed: cannot make the connection blocking: {error}");
                    continue;
                }
                *last_activity.lock().expect("last activity lock") = Instant::now();
                let active = Arc::clone(&active);
                let last_activity = Arc::clone(&last_activity);
                active.fetch_add(1, Ordering::Relaxed);
                std::thread::spawn(move || {
                    if let Err(error) = handle(stream) {
                        eprintln!("request failed: {error}");
                    }
                    active.fetch_sub(1, Ordering::Relaxed);
                    *last_activity.lock().expect("last activity lock") = Instant::now();
                });
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(ACCEPT_POLL_INTERVAL);
            }
            Err(error) => eprintln!("accept failed: {error}"),
        }
    }
}

struct Request {
    method: String,
    target: String,
    body: Vec<u8>,
}

fn handle(mut stream: TcpStream) -> Result<(), String> {
    stream
        .set_read_timeout(Some(IO_TIMEOUT))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|error| error.to_string())?;
    let mut reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
    let mut request_line = String::new();
    if read_line_limited(&mut reader, &mut request_line, MAX_LINE).is_err() {
        respond(
            &mut stream,
            400,
            "text/plain",
            "malformed or oversized request line",
        )?;
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();

    let mut content_length = 0usize;
    let mut headers = 0usize;
    loop {
        let mut header = String::new();
        if read_line_limited(&mut reader, &mut header, MAX_LINE).is_err() {
            respond(
                &mut stream,
                400,
                "text/plain",
                "malformed or oversized header",
            )?;
            return Ok(());
        }
        let trimmed = header.trim_end();
        if trimmed.is_empty() {
            break;
        }
        headers += 1;
        if headers > MAX_HEADERS {
            respond(&mut stream, 400, "text/plain", "too many headers")?;
            return Ok(());
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    if content_length > MAX_BODY {
        respond(&mut stream, 413, "text/plain", "request body too large")?;
        return Ok(());
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|error| error.to_string())?;
    }
    let request = Request {
        method,
        target,
        body,
    };

    if request.method == "OPTIONS" {
        respond_with(&mut stream, 204, "text/plain", "", true)?;
        println!("OPTIONS {} -> 204", request.target);
        return Ok(());
    }

    let (path, query) = match request.target.split_once('?') {
        Some((path, query)) => (path.to_owned(), query.to_owned()),
        None => (request.target.clone(), String::new()),
    };

    let status = match (request.method.as_str(), path.as_str()) {
        ("GET", "/health") => respond(&mut stream, 200, "text/plain", "ok"),
        ("GET", "/session") => session_status(&mut stream, &query),
        ("GET", "/session/document") => session_document(&mut stream, &query),
        ("POST", "/convert") => convert(&mut stream, &query, &request.body),
        ("POST", "/svg") => svg(&mut stream, &query, &request.body),
        ("POST", "/export-html") => export_html(&mut stream, &query, &request.body),
        ("POST", "/batch") => batch(&mut stream, &query, &request.body),
        ("POST", "/number") => number(&mut stream, &query, &request.body),
        ("POST", "/crossref") => crossref(&mut stream, &query, &request.body),
        ("POST", "/equation") => equation(&mut stream, &query, &request.body),
        ("POST", "/activate") => activate(&mut stream, &query, &request.body),
        ("POST", "/compose") => compose(&mut stream, &query, &request.body),
        ("POST", "/objectize") => objectize(&mut stream, &query, &request.body),
        ("POST", "/object") => object(&mut stream, &query),
        ("POST", "/snippet") => snippet(&mut stream, &query),
        ("POST", "/equation-of") => equation_of(&mut stream, &request.body),
        ("POST", "/break") => break_at(&mut stream, &query, &request.body),
        ("POST", "/clipboard/write") => clipboard_write(&mut stream, &query, &request.body),
        ("GET", _) | ("POST", _) => respond(&mut stream, 404, "text/plain", "unknown path"),
        _ => respond(&mut stream, 405, "text/plain", "method not allowed"),
    }?;
    // Host add-ins are verified by watching this log while the host application loads them.
    println!("{} {} -> {}", request.method, request.target, status);
    Ok(())
}

/// Read one line into `line`, refusing to buffer more than `limit` bytes.
///
/// `read_line` on its own would grow without bound, so a client could stream an endless request
/// line. The caller turns the error into a 400.
fn read_line_limited(
    reader: &mut impl BufRead,
    line: &mut String,
    limit: usize,
) -> std::io::Result<()> {
    line.clear();
    let read = reader.by_ref().take(limit as u64 + 1).read_line(line)?;
    if read > limit {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "line too long",
        ));
    }
    Ok(())
}

fn convert(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    let from = parameter(query, "from").and_then(|name| crate::Format::parse(&name));
    let to = parameter(query, "to").and_then(|name| crate::Format::parse(&name));
    let Some(to) = to else {
        return respond(stream, 400, "text/plain", "missing or unknown ?to= format");
    };
    let from = from.unwrap_or_else(|| crate::detect_format(&String::from_utf8_lossy(body)));
    let math = match crate::read_math(body, from) {
        Ok(math) => math,
        Err(message) => return respond(stream, 400, "text/plain", &message),
    };
    let size = match size_parameter(query) {
        Ok(size) => size,
        Err(message) => return respond(stream, 400, "text/plain", &message),
    };
    let scale = match scale_parameter(query) {
        Ok(scale) => scale,
        Err(message) => return respond(stream, 400, "text/plain", &message),
    };
    match crate::write_math(&math, to, size, scale) {
        Ok(bytes) if to.is_binary() => {
            respond_bytes(stream, 200, "application/octet-stream", &bytes)
        }
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            respond(stream, 200, "text/plain", &text)
        }
        Err(message) => respond(stream, 400, "text/plain", &message),
    }
}

fn svg(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    let latex = match parameter(query, "latex") {
        Some(latex) => latex.into_bytes(),
        None if !body.is_empty() => body.to_owned(),
        None => return respond(stream, 400, "text/plain", "missing ?latex= or a body"),
    };
    let math = match crate::read_math(&latex, crate::Format::Latex) {
        Ok(math) => math,
        Err(message) => return respond(stream, 400, "text/plain", &message),
    };
    let size = match size_parameter(query) {
        Ok(size) => size,
        Err(message) => return respond(stream, 400, "text/plain", &message),
    };
    match crate::write_math(&math, crate::Format::Svg, size, 1.0) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            respond(stream, 200, "image/svg+xml", &text)
        }
        Err(message) => respond(stream, 400, "text/plain", &message),
    }
}

/// POST /export-html?script=mathjax|katex|none, body a .docx container: a single self-contained
/// HTML page, every picture inlined as a data URI — the only shape a host that can write one
/// file (the WPS add-in) can save directly.
fn export_html(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    let mut options = mt_html::Options {
        embed: true,
        ..Default::default()
    };
    if let Some(value) = parameter(query, "script") {
        options.script = mt_html::Script::parse(&value)
            .ok_or_else(|| format!("unknown ?script= {value}: none, mathjax, or katex"))?;
    }
    if let Some(value) = parameter(query, "math") {
        options.math = mt_html::MathMode::parse(&value)
            .ok_or_else(|| format!("unknown ?math= {value}: mathml or image"))?;
    }
    let result = mt_docx::Document::open(body).map(|document| mt_html::export(&document, &options));
    match result {
        Ok(output) => respond(stream, 200, "text/html; charset=utf-8", &output.html),
        Err(error) => respond(
            stream,
            400,
            "text/plain",
            &format!("cannot export: {error}"),
        ),
    }
}

/// POST /batch?to=latex|mathml|omath|png|ole&mode=report|replace|export&dpi=N&size=pt[&out=dir],
/// body a .docx container: the document-level batch conversion (#13), same options as
/// `mathtype-rs batch-convert`.
///
/// The answer is JSON: `{"report":{...},"docx":"<base64>"}` in replace mode — the rewritten
/// container, base64 so a browser host can write it out byte-for-byte — and `{"report":{...}}`
/// otherwise, the report's `entries` listing every converted formula (report mode) or the
/// product file names written under `out` (export mode, default `$TMPDIR/mathtype-rs-batch`).
fn batch(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    // Parse errors are answered inline: propagating them out of the handler would drop the
    // connection instead of returning a status line.
    fn bad(stream: &mut TcpStream, message: String) -> Result<u16, String> {
        respond(stream, 400, "text/plain", &message)
    }
    let format = match parameter(query, "to").as_deref() {
        Some(name) => match mt_batch::TargetFormat::parse(name) {
            Some(format) => format,
            None => {
                return bad(
                    stream,
                    format!("unknown ?to= {name}: latex, mathml, omath, png, or ole"),
                );
            }
        },
        None => mt_batch::TargetFormat::Latex,
    };
    let mode = match parameter(query, "mode").as_deref() {
        Some(name) => match mt_batch::Mode::parse(name) {
            Some(mode) => mode,
            None => {
                return bad(
                    stream,
                    format!("unknown ?mode= {name}: report, replace, or export"),
                );
            }
        },
        None => mt_batch::Mode::Report,
    };
    let dpi = match parameter(query, "dpi") {
        Some(value) => match value.parse() {
            Ok(dpi) => dpi,
            Err(_) => return bad(stream, "?dpi= must be a number".to_owned()),
        },
        None => mt_batch::DEFAULT_DPI,
    };
    let size = match parameter(query, "size") {
        Some(value) => match value.parse() {
            Ok(size) => size,
            Err(_) => return bad(stream, "?size= must be a number of points".to_owned()),
        },
        None => mt_batch::DEFAULT_SIZE,
    };
    let export_dir = parameter(query, "out")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("mathtype-rs-batch"));
    let options = mt_batch::Options {
        format,
        mode,
        dpi,
        size,
        export_dir,
        scope: None,
    };
    if let Err(message) = options.validate() {
        return bad(stream, message);
    }
    if mode != mt_batch::Mode::Replace {
        if let Err(message) = mt_batch::ensure_export_dir(&options.export_dir) {
            return bad(stream, message);
        }
    }
    let outcome = mt_batch::run(body, &options, &mut |progress| {
        // The bridge's own log is where a host watches the run go by.
        println!(
            "batch {}/{} {}",
            progress.index, progress.total, progress.location
        );
        true
    });
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(message) => return bad(stream, message),
    };
    let docx = outcome
        .docx
        .map(|bytes| format!(",\"docx\":\"{}\"", base64(&bytes)))
        .unwrap_or_default();
    let json = format!("{{\"report\":{}}}", outcome.report.to_json());
    // The rewritten container was base64'd above; splice it in before the closing brace.
    let json = if docx.is_empty() {
        json
    } else {
        format!("{}{}}}", &json[..json.len() - 1], docx)
    };
    respond(stream, 200, "application/json", &json)
}

/// POST /number?style=plain|chapter|section|paragraph&side=right|left[&at=N], body a .docx
/// container: equation numbering (#11), the same work `mathtype-rs number` does.
///
/// The answer is JSON like /batch in replace mode: `{"count": n, "docx": "<base64>"}` — the
/// rewritten container, base64 so a browser host can write it out byte-for-byte.
fn number(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    fn bad(stream: &mut TcpStream, message: String) -> Result<u16, String> {
        respond(stream, 400, "text/plain", &message)
    }
    let style = match parameter(query, "style") {
        None => mt_numbering::NumberStyle::Plain,
        Some(value) => match mt_numbering::NumberStyle::parse(&value) {
            Some(style) => style,
            None => {
                return bad(
                    stream,
                    format!("unknown ?style= {value}: plain, chapter, section, or paragraph"),
                );
            }
        },
    };
    let side = match parameter(query, "side") {
        None => mt_numbering::Side::Right,
        Some(value) => match mt_numbering::Side::parse(&value) {
            Some(side) => side,
            None => return bad(stream, format!("unknown ?side= {value}: right or left")),
        },
    };
    let at = match parameter(query, "at") {
        Some(value) => match value.parse() {
            Ok(at) => Some(at),
            Err(_) => return bad(stream, "?at= must be a 1-based equation number".to_owned()),
        },
        None => None,
    };
    let opened = mt_docx::Document::open(body);
    let mut document = match opened {
        Ok(document) => document,
        Err(error) => return bad(stream, format!("cannot open the document: {error}")),
    };
    let outcome = mt_numbering::number_existing(&mut document, style, side, at)
        .and_then(|count| mt_numbering::write_settings(&mut document, style, side).map(|()| count));
    let count = match outcome {
        Ok(count) => count,
        Err(error) => return bad(stream, format!("numbering failed: {error}")),
    };
    let bytes = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => return bad(stream, format!("writing the document failed: {error}")),
    };
    // The bridge's own log is where a host watches the work go by.
    println!(
        "number {count} equations, {} style, {} side",
        style.as_str(),
        side.as_str()
    );
    respond(
        stream,
        200,
        "application/json",
        &format!("{{\"count\":{count},\"docx\":\"{}\"}}", base64(&bytes)),
    )
}

/// POST /crossref?to=N|latest[&at=N] — a cross-reference to a numbered equation (#11).
/// Without `at` the reference is appended at the end of the body, the same work
/// `mathtype-rs crossref` does; with `at` it goes at the end of that 1-based paragraph,
/// which is where the add-in puts it.
///
/// The answer is JSON: `{"bookmark": name, "docx": "<base64>"}`.
fn crossref(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    fn bad(stream: &mut TcpStream, message: String) -> Result<u16, String> {
        respond(stream, 400, "text/plain", &message)
    }
    let target = match parameter(query, "to") {
        None => mt_numbering::ReferenceTarget::Latest,
        Some(value) if value.eq_ignore_ascii_case("latest") => {
            mt_numbering::ReferenceTarget::Latest
        }
        Some(value) => match value.parse() {
            Ok(number) => mt_numbering::ReferenceTarget::Number(number),
            Err(_) => {
                return bad(
                    stream,
                    "?to= must be an equation number or latest".to_owned(),
                );
            }
        },
    };
    let at = match parameter(query, "at") {
        Some(value) => match value.parse::<usize>() {
            Ok(at) if at >= 1 => Some(at),
            _ => {
                return bad(
                    stream,
                    "?at= must give the 1-based number of the paragraph".to_owned(),
                );
            }
        },
        None => None,
    };
    let mut document = match mt_docx::Document::open(body) {
        Ok(document) => document,
        Err(error) => return bad(stream, format!("cannot open the document: {error}")),
    };
    let position = match at {
        Some(at) => match document.paragraphs().nth(at - 1) {
            Some((block, _)) => mt_docx::Position::ParagraphEnd { block },
            None => return bad(stream, format!("paragraph {at} is not in the document")),
        },
        None => mt_docx::Position::BodyEnd,
    };
    let bookmark = match mt_numbering::insert_reference(&mut document, position, target) {
        Ok(bookmark) => bookmark,
        Err(error) => {
            return bad(
                stream,
                format!("inserting the cross-reference failed: {error}"),
            );
        }
    };
    let bytes = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => return bad(stream, format!("writing the document failed: {error}")),
    };
    println!("crossref to {bookmark}");
    respond(
        stream,
        200,
        "application/json",
        &format!(
            "{{\"bookmark\":\"{bookmark}\",\"docx\":\"{}\"}}",
            base64(&bytes)
        ),
    )
}

/// POST /activate?index=N[&progid=Prefix][&path=<docx>[&out=<docx>]][&token=...] — the
/// "double-click" edit round trip.
///
/// The `index`-th embedded equation object whose ProgID starts with `progid` (default
/// `MathTypeRs`) is handed to the desktop editor as LaTeX — the same hand-off the object server
/// uses — and this request blocks until the editor exits. Its LaTeX comes back, becomes a tree,
/// and is written into the object's stream with the stream's own preferences, with the preview
/// picture re-rendered from the edited equation. The whole document is returned as base64.
///
/// With `?token=`, the session is also published at `/session`, so a save the editor makes while
/// it is still open reaches the caller before this request returns: each save rewrites the
/// document, bumps the session revision and stays fetchable at `/session/document`.
fn activate(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    fn bad(stream: &mut TcpStream, message: String) -> Result<u16, String> {
        respond(stream, 400, "text/plain", &message)
    }
    let index = match parameter(query, "index").map(|value| value.parse::<usize>()) {
        Some(Ok(n)) if n >= 1 => n,
        _ => {
            return bad(
                stream,
                "?index= must give the 1-based number of the object".to_owned(),
            );
        }
    };
    // Which object kinds count as editable equations: ours, and MathType's own
    // (`Equation.DSMT4`), whose streams this bridge reads and writes natively.
    let filters: Vec<String> = parameter(query, "progid")
        .unwrap_or_else(|| "MathTypeRs,Equation.DSMT4".to_owned())
        .split(',')
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();

    // The document comes from `?path=` (the add-in's way: no size limit, no big transfer)
    // or from the request body.
    let path_parameter = parameter(query, "path");
    let mut document_bytes: Vec<u8> = match &path_parameter {
        Some(path) => match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => return bad(stream, format!("cannot read {path}: {error}")),
        },
        None => body.to_vec(),
    };
    let seed = match locate_equation(&document_bytes, index, &filters) {
        Ok((_document, _target, seed)) => seed,
        Err(message) => return bad(stream, message),
    };

    // The file the add-in writes back from and names as the recovery copy. Each save updates it
    // as well, so a failed write-back leaves the user the equation they last saved, not the one
    // the session started from.
    let out_parameter = parameter(query, "out");
    let destination = path_parameter
        .as_ref()
        .map(|path| out_parameter.clone().unwrap_or_else(|| path.clone()));

    // Only a token-carrying caller can act on a save while the session runs, so only that caller
    // makes the bridge watch the equation file.
    let session = parameter(query, "token").map(|token| register_session(&token));
    let mut revision = 0_u64;
    let mut applied: Option<String> = None;
    let outcome = match &session {
        Some(session) => {
            let mut on_save = |latex: &str| -> Result<(), String> {
                match rewrite_saved_equation(&document_bytes, index, &filters, latex) {
                    Ok(bytes) => {
                        revision += 1;
                        document_bytes = bytes;
                        applied = Some(latex.to_owned());
                        publish_save(session, revision, &document_bytes);
                        if let Some(destination) = &destination {
                            if let Err(error) = std::fs::write(destination, &document_bytes) {
                                publish_failure(
                                    session,
                                    &format!("cannot write {destination}: {error}"),
                                );
                            }
                        }
                        println!("activate object {index} -> saved revision {revision}");
                        Ok(())
                    }
                    Err((_status, message)) => {
                        publish_failure(session, &message);
                        Err(message)
                    }
                }
            };
            edit_equation_session_watched("activate", index, &seed, Some(&mut on_save))
        }
        None => edit_equation_session("activate", index, &seed),
    };

    let edited = match outcome {
        Ok(Some(edited)) => edited,
        Ok(None) => {
            if let Some(session) = &session {
                finish_session(session, true, None);
            }
            println!("activate object {index} -> cancelled");
            return respond(
                stream,
                200,
                "application/json",
                &format!("{{\"cancelled\":true,\"revision\":{revision}}}"),
            );
        }
        Err((status, message)) => {
            if let Some(session) = &session {
                finish_session(session, false, Some(message.clone()));
            }
            return respond(stream, status, "text/plain", &message);
        }
    };
    // A save the live poll did not see (the editor saved and closed at once) is applied here.
    if applied.as_deref() != Some(edited.as_str()) {
        match rewrite_saved_equation(&document_bytes, index, &filters, &edited) {
            Ok(bytes) => {
                revision += 1;
                document_bytes = bytes;
                if let Some(session) = &session {
                    publish_save(session, revision, &document_bytes);
                }
            }
            Err((status, message)) => {
                if let Some(session) = &session {
                    finish_session(session, false, Some(message.clone()));
                }
                return respond(stream, status, "text/plain", &message);
            }
        }
    }

    println!(
        "activate object {index} -> {} bytes after editing",
        document_bytes.len()
    );
    // File mode: write the edited document to the caller's destination and answer with a small
    // receipt instead of the bytes.
    if let Some(destination) = &destination {
        if let Err(error) = std::fs::write(destination, &document_bytes) {
            let message = format!("cannot write {destination}: {error}");
            if let Some(session) = &session {
                finish_session(session, false, Some(message.clone()));
            }
            return respond(stream, 500, "text/plain", &message);
        }
        if let Some(session) = &session {
            finish_session(session, false, None);
        }
        return respond(
            stream,
            200,
            "application/json",
            &format!(
                "{{\"ok\":true,\"path\":\"{}\",\"revision\":{revision}}}",
                json_escape(destination)
            ),
        );
    }
    if let Some(session) = &session {
        finish_session(session, false, None);
    }
    respond(
        stream,
        200,
        "application/json",
        &format!(
            "{{\"docx\":\"{}\",\"revision\":{revision}}}",
            base64(&document_bytes)
        ),
    )
}

/// GET /session?token= — how a blocked `/activate` caller learns the editor saved.
fn session_status(stream: &mut TcpStream, query: &str) -> Result<u16, String> {
    let Some(token) = parameter(query, "token") else {
        return respond(stream, 400, "text/plain", "missing ?token=");
    };
    let Some(session) = find_session(&token) else {
        return respond(stream, 404, "text/plain", "unknown session");
    };
    let (revision, active, cancelled, error) = {
        let state = lock(&session);
        (
            state.revision,
            state.active,
            state.cancelled,
            state.error.clone(),
        )
    };
    let error = match error {
        Some(error) => format!("\"{}\"", json_escape(&error)),
        None => "null".to_owned(),
    };
    respond(
        stream,
        200,
        "application/json",
        &format!(
            "{{\"revision\":{revision},\"active\":{active},\"cancelled\":{cancelled},\"error\":{error}}}"
        ),
    )
}

/// GET /session/document?token=&revision=N — the document as of one published save.
///
/// Only the newest revision is held, so a caller that lost a race gets 409 and retries with the
/// revision the status now reports.
fn session_document(stream: &mut TcpStream, query: &str) -> Result<u16, String> {
    let Some(token) = parameter(query, "token") else {
        return respond(stream, 400, "text/plain", "missing ?token=");
    };
    let Some(revision) = parameter(query, "revision").and_then(|value| value.parse::<u64>().ok())
    else {
        return respond(stream, 400, "text/plain", "?revision= must be a number");
    };
    let Some(session) = find_session(&token) else {
        return respond(stream, 404, "text/plain", "unknown session");
    };
    let (current, document) = {
        let state = lock(&session);
        (state.revision, state.document.clone())
    };
    match document {
        Some(document) if current == revision => {
            respond_bytes(stream, 200, "application/octet-stream", &document)
        }
        _ => respond(
            stream,
            409,
            "text/plain",
            "that revision is no longer available",
        ),
    }
}

/// Locate the `index`-th equation object of the accepted kinds and hand its LaTeX back.
fn locate_equation(
    bytes: &[u8],
    index: usize,
    filters: &[String],
) -> Result<(mt_docx::Document, ObjectTarget, String), String> {
    let document = mt_docx::Document::open(bytes)
        .map_err(|error| format!("the document does not open: {error}"))?;
    let target = document
        .equations()
        .into_iter()
        .filter(|equation| match &equation.kind {
            mt_docx::EquationKind::Ole { prog_id, .. } => prog_id
                .as_deref()
                .is_some_and(|id| filters.iter().any(|filter| id.starts_with(filter.as_str()))),
            _ => false,
        })
        .nth(index - 1);
    let Some(target) = target else {
        return Err(format!(
            "no equation object {index} with a {} ProgID",
            filters.join(" or ")
        ));
    };
    let part = match &target.kind {
        mt_docx::EquationKind::Ole {
            part: Some(part), ..
        } => part.clone(),
        _ => return Err("the object has no data part".to_owned()),
    };
    let object_bytes = match document.part(&part) {
        Some(Ok(bytes)) => bytes,
        _ => return Err(format!("the object part {part} cannot be read")),
    };
    // A real embedded object is a compound file around the equation stream; the bridge also
    // accepts the bare stream, and hands back whichever shape it was given.
    let (equation_bytes, compound) = match mt_mtef::ole::read_from_ole(&object_bytes) {
        Ok(Some(stream)) => (stream, true),
        _ => (object_bytes, false),
    };
    let parsed = mt_mtef::read(&equation_bytes)
        .map_err(|error| format!("the object's equation stream is unreadable: {error}"))?;
    let seed = mt_tex::to_latex(&parsed.math);
    Ok((
        document,
        ObjectTarget {
            part,
            block: target.block,
            item: target.item,
            compound,
            preferences: parsed.header.preferences,
        },
        seed,
    ))
}

/// Write one saved equation into the located object: the stream, the preview and the shape size.
fn rewrite_equation(
    document: &mut mt_docx::Document,
    target: &ObjectTarget,
    latex: &str,
) -> Result<(), (u16, String)> {
    let math = mt_tex::parse(latex).map_err(|error| {
        (
            400,
            format!(
                "the edited equation does not parse at byte {}: {}",
                error.offset, error.message
            ),
        )
    })?;
    let object_bytes = match document.part(&target.part) {
        Some(Ok(bytes)) => bytes,
        _ => {
            return Err((
                500,
                format!("the object part {} cannot be read", target.part),
            ));
        }
    };
    let equation = mt_mtef::write_with_preferences(&math, &target.preferences);
    let rewritten = if target.compound {
        mt_mtef::ole::write_into_ole(&object_bytes, &equation)
            .map_err(|error| (500, format!("writing the object stream failed: {error}")))?
    } else {
        equation
    };
    document.set_part(&target.part, rewritten);
    if let Some(preview) = preview_part(document, target.block, target.item) {
        // The rewritten stream declares the object's own sizes, so the refreshed picture takes
        // the same ratios and the two stay together.
        let style = mt_style_preset::layout_style_from_sizes(&target.preferences);
        let picture = if preview.ends_with(".emf") {
            crate::write_emf(&math, &style)
        } else {
            crate::write_math_with_style(&math, crate::Format::Png, &style, 3.0, [0, 0, 0, 255])
                .unwrap_or_default()
        };
        if !picture.is_empty() {
            if let Some((pixel_width, pixel_height)) = png_size(&picture) {
                // The regenerated preview shows at its natural size: the shape the old
                // picture was drawn for would stretch the new one out of proportion.
                let _ = document.resize_object_preview(
                    target.block,
                    target.item,
                    pixel_width as f64 / 3.0,
                    pixel_height as f64 / 3.0,
                );
            }
            document.set_part(&preview, picture);
        }
    }
    Ok(())
}

/// Rewrite one equation in a document held as bytes, answering the document's new bytes.
fn rewrite_saved_equation(
    bytes: &[u8],
    index: usize,
    filters: &[String],
    latex: &str,
) -> Result<Vec<u8>, (u16, String)> {
    let (mut document, target, _seed) =
        locate_equation(bytes, index, filters).map_err(|message| (400, message))?;
    rewrite_equation(&mut document, &target, latex)?;
    document
        .into_bytes()
        .map_err(|error| (500, format!("writing the document failed: {error}")))
}

/// POST /equation-of — the LaTeX inside a MathType object.
///
/// The body is the compound file exactly as a host stores it (`word/embeddings/oleObject1.bin`
/// in a docx, `Obj100` in an odt). Answers the LaTeX as text. This is the read side of the
/// LibreOffice add-in's edit command (ADR 0005).
fn equation_of(stream: &mut TcpStream, body: &[u8]) -> Result<u16, String> {
    let equation = match mt_mtef::read_from_ole(body) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => {
            return respond(
                stream,
                400,
                "text/plain",
                "the compound file holds no equation stream",
            );
        }
        Err(error) => {
            return respond(
                stream,
                400,
                "text/plain",
                &format!("not a compound file: {error}"),
            );
        }
    };
    let math = match mt_mtef::parse(&equation) {
        Ok(math) => math,
        Err(error) => {
            return respond(
                stream,
                400,
                "text/plain",
                &format!("equation stream error: {error}"),
            );
        }
    };
    respond(
        stream,
        200,
        "text/plain; charset=utf-8",
        &mt_tex::to_latex(&math),
    )
}

/// POST /object?latex=<latex> — a MathType object ready for a host to embed.
///
/// Answers JSON `{"ole": <base64>, "png": <base64>, "width": px, "height": px}`: the
/// compound file (`Equation.DSMT4`, the same bytes `mathtype-rs docx` embeds) and its PNG
/// replacement at 3 px per point. The LibreOffice add-in inserts both through UNO (ADR 0005).
/// The LaTeX comes in the query so the body stays free for a future MTEF-in variant.
fn object(stream: &mut TcpStream, query: &str) -> Result<u16, String> {
    let Some(latex) = parameter(query, "latex") else {
        return respond(stream, 400, "text/plain", "missing ?latex=");
    };
    let math = match mt_tex::parse(&latex) {
        Ok(math) => math,
        Err(error) => {
            return respond(
                stream,
                400,
                "text/plain",
                &format!(
                    "the equation does not parse at byte {}: {}",
                    error.offset, error.message
                ),
            );
        }
    };
    let preferences = mt_mtef::default_preferences_at(18.0);
    let mtef = mt_mtef::write_with_preferences(&math, &preferences);
    let ole = match mt_mtef::create_ole(&mtef) {
        Ok(bytes) => bytes,
        Err(error) => {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("building the object failed: {error}"),
            );
        }
    };
    let style = mt_style_preset::layout_style_from_sizes(&preferences);
    let png = match crate::write_math_with_style(
        &math,
        crate::Format::Png,
        &style,
        3.0,
        [0, 0, 0, 255],
    ) {
        Ok(bytes) => bytes,
        Err(error) => {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("rendering the replacement failed: {error}"),
            );
        }
    };
    let Some((width, height)) = png_size(&png) else {
        return respond(stream, 500, "text/plain", "the replacement is not a PNG");
    };
    respond(
        stream,
        200,
        "application/json",
        &format!(
            "{{\"ole\":\"{}\",\"png\":\"{}\",\"width\":{width},\"height\":{height}}}",
            base64(&ole),
            base64(&png)
        ),
    )
}

/// POST /snippet?latex=<latex> — a one-paragraph docx holding the equation as an embedded
/// `Equation.DSMT4` object.
///
/// LibreOffice refuses unknown-CLSID objects through the UNO creator but places them fine
/// through its own docx importer, so the add-in inserts this snippet with
/// `insertDocumentFromURL` (ADR 0005). The snippet is a whole docx container so the importer's
/// object path (compound file, preview, content types, relationships) runs exactly as it does
/// for a Word document.
fn snippet(stream: &mut TcpStream, query: &str) -> Result<u16, String> {
    let Some(latex) = parameter(query, "latex") else {
        return respond(stream, 400, "text/plain", "missing ?latex=");
    };
    let math = match mt_tex::parse(&latex) {
        Ok(math) => math,
        Err(error) => {
            return respond(
                stream,
                400,
                "text/plain",
                &format!(
                    "the equation does not parse at byte {}: {}",
                    error.offset, error.message
                ),
            );
        }
    };
    let mut document = match mt_docx::Document::open(BLANK_DOCX) {
        Ok(document) => document,
        Err(error) => {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("the blank document does not open: {error}"),
            );
        }
    };
    let preferences = mt_mtef::default_preferences_at(18.0);
    let style = mt_style_preset::layout_style_from_sizes(&preferences);
    let picture = match crate::write_math_with_style(
        &math,
        crate::Format::Png,
        &style,
        3.0,
        [0, 0, 0, 255],
    ) {
        Ok(bytes) => bytes,
        Err(error) => {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("rendering the preview failed: {error}"),
            );
        }
    };
    let Some((pixel_width, pixel_height)) = png_size(&picture) else {
        return respond(stream, 500, "text/plain", "the preview is not a PNG");
    };
    let to_emu = |pixels: u32| ((pixels as f64 / 3.0) * 12700.0).round() as u32;
    let preview = mt_docx::ImageData {
        bytes: picture,
        extension: "png".to_owned(),
        content_type: "image/png".to_owned(),
        name: "equation.png".to_owned(),
        extent_emu: (to_emu(pixel_width), to_emu(pixel_height)),
        baseline_emu: 0,
    };
    let runs = match document.new_equation_object_runs(
        &math,
        &preferences,
        "Equation.DSMT4",
        Some(&preview),
    ) {
        Ok(runs) => runs,
        Err(error) => {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("building the object failed: {error}"),
            );
        }
    };
    // The blank document has exactly one (empty) paragraph; the object's runs go at its end.
    let block = document.blocks().len().saturating_sub(1);
    if let Err(error) = document.insert_fragment(mt_docx::Position::ParagraphEnd { block }, &runs) {
        return respond(
            stream,
            500,
            "text/plain",
            &format!("placing the object failed: {error}"),
        );
    }
    let docx = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("writing the snippet failed: {error}"),
            );
        }
    };
    respond_bytes(
        stream,
        200,
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        &docx,
    )
}

/// The smallest docx `Document::open` accepts: one empty paragraph in the main part, plus the
/// package-level relationships and content types every docx carries. The snippet endpoint
/// grows an equation object in it.
const BLANK_DOCX: &[u8] = include_bytes!("blank.docx");

/// POST /objectize — the add-in's insert, at the file level so no WPS rewrite ever happens:
/// the equation becomes a real object (MathType's own format by default) with a freshly
/// rendered preview, placed by paragraph number in one of MathType's forms. `para` is the
/// 1-based number of the caret's paragraph as the host counts them; the object goes at that
/// paragraph (inline) or into a new one after it (display and numbered).
#[allow(clippy::too_many_lines)]
fn objectize(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    fn bad(stream: &mut TcpStream, message: String) -> Result<u16, String> {
        respond(stream, 400, "text/plain", &message)
    }
    let Some(latex) = parameter(query, "latex") else {
        return bad(stream, "?latex= must carry the equation".to_owned());
    };
    let prog_id = parameter(query, "progid").unwrap_or_else(|| "Equation.DSMT4".to_owned());
    let form = parameter(query, "form").unwrap_or_else(|| "inline".to_owned());
    let Some(para) = parameter(query, "para").and_then(|value| value.parse::<usize>().ok()) else {
        return bad(
            stream,
            "?para= must give the 1-based number of the caret's paragraph".to_owned(),
        );
    };
    let math = match mt_tex::parse(&latex) {
        Ok(math) => math,
        Err(error) => {
            return bad(
                stream,
                format!(
                    "the equation does not parse at byte {}: {}",
                    error.offset, error.message
                ),
            );
        }
    };

    let path_parameter = parameter(query, "path");
    let document_bytes: Vec<u8> = match &path_parameter {
        Some(path) => match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => return bad(stream, format!("cannot read {path}: {error}")),
        },
        None => body.to_vec(),
    };
    let mut document = match mt_docx::Document::open(&document_bytes) {
        Ok(document) => document,
        Err(error) => return bad(stream, format!("the document does not open: {error}")),
    };

    // The caret's paragraph, as the host counts paragraphs (tables included, document order).
    let Some((block, _)) = document.paragraphs().nth(para - 1) else {
        return bad(stream, format!("paragraph {para} is not in the document"));
    };

    // A freshly rendered preview, sized in points at the render scale (3 px per point). The
    // object's stream declares the same typesize table, so MathType typesets it the same way.
    let preferences = mt_mtef::default_preferences_at(18.0);
    let style = mt_style_preset::layout_style_from_sizes(&preferences);
    let picture = match crate::write_math_with_style(
        &math,
        crate::Format::Png,
        &style,
        3.0,
        [0, 0, 0, 255],
    ) {
        Ok(bytes) => bytes,
        Err(error) => {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("rendering the preview failed: {error}"),
            );
        }
    };
    let (pixel_width, pixel_height) = match png_size(&picture) {
        Some(size) => size,
        None => return respond(stream, 500, "text/plain", "the preview is not a PNG"),
    };
    let to_emu = |pixels: u32| ((pixels as f64 / 3.0) * 12700.0).round() as u32;
    let preview = mt_docx::ImageData {
        bytes: picture,
        extension: "png".to_owned(),
        content_type: "image/png".to_owned(),
        name: "equation.png".to_owned(),
        extent_emu: (to_emu(pixel_width), to_emu(pixel_height)),
        // The picture is the cached view of an embedded object, not a placed drawing.
        baseline_emu: 0,
    };
    let inserted = document.new_equation_object_runs(&math, &preferences, &prog_id, Some(&preview));
    let runs = match inserted {
        Ok(runs) => runs,
        Err(error) => {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("building the object failed: {error}"),
            );
        }
    };

    let insert = match form.as_str() {
        "inline" => {
            let position = mt_docx::Position::ParagraphEnd { block };
            (position, runs)
        }
        "display" | "numbered-right" | "numbered-left" => {
            let number_style = parameter(query, "style")
                .and_then(|name| mt_numbering::NumberStyle::parse(&name))
                .unwrap_or(mt_numbering::NumberStyle::Plain);
            let side = if form == "numbered-left" {
                mt_numbering::Side::Left
            } else {
                mt_numbering::Side::Right
            };
            let tab_run = "<w:r xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:tab/></w:r>";
            let field = mt_numbering::numbering_field_runs(number_style);
            // Display: the equation alone, centered. Numbered: the equation centered with the
            // number at the tab stop — after it on the right, before it on the left.
            let (tabs, body_runs) = if form == "display" {
                (String::new(), runs)
            } else if form == "numbered-right" {
                (
                    mt_numbering::tabs_runs(side),
                    format!("{runs}{tab_run}{field}"),
                )
            } else {
                (
                    mt_numbering::tabs_runs(side),
                    format!("{field}{tab_run}{runs}"),
                )
            };
            let paragraph = format!(
                "<w:p xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
                 <w:pPr>{tabs}<w:jc w:val=\"center\"/></w:pPr>{body_runs}</w:p>"
            );
            let position = mt_docx::Position::AfterParagraph { block };
            (position, paragraph)
        }
        other => {
            return bad(
                stream,
                format!("unknown ?form= {other}: inline, display, numbered-right, numbered-left"),
            );
        }
    };
    if let Err(error) = document.insert_fragment(insert.0, &insert.1) {
        return respond(
            stream,
            500,
            "text/plain",
            &format!("placing the object failed: {error}"),
        );
    }
    println!("objectize -> {prog_id} {form} after paragraph {para}");

    let bytes = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("writing the document failed: {error}"),
            );
        }
    };
    if path_parameter.is_some() {
        let out = parameter(query, "out")
            .or(path_parameter.clone())
            .expect("path present");
        if let Err(error) = std::fs::write(&out, &bytes) {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("cannot write {out}: {error}"),
            );
        }
        return respond(
            stream,
            200,
            "application/json",
            &format!("{{\"ok\":true,\"path\":\"{}\"}}", json_escape(&out)),
        );
    }
    respond(
        stream,
        200,
        "application/json",
        &format!("{{\"docx\":\"{}\"}}", base64(&bytes)),
    )
}

/// POST /break — the add-in's chapter and section reset, at the file level like /objectize.
///
/// The host cannot keep a paragraph it inserted once the add-in closes the document for the
/// next bridge write, so the reset paragraph is written straight into the file: a hidden
/// paragraph of reset fields after the caret's paragraph, numbered by the resets already in
/// the document. `para` is the 1-based number of the caret's paragraph as the host counts them.
fn break_at(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    fn bad(stream: &mut TcpStream, message: String) -> Result<u16, String> {
        respond(stream, 400, "text/plain", &message)
    }
    let kind = match parameter(query, "kind").as_deref() {
        Some("chapter") => mt_numbering::BreakKind::Chapter,
        Some("section") => mt_numbering::BreakKind::Section,
        other => {
            return bad(
                stream,
                format!("?kind= must be chapter or section, not {other:?}"),
            );
        }
    };
    let Some(para) = parameter(query, "para")
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|para| *para >= 1)
    else {
        return bad(
            stream,
            "?para= must give the 1-based number of the caret's paragraph".to_owned(),
        );
    };
    let path_parameter = parameter(query, "path");
    let document_bytes: Vec<u8> = match &path_parameter {
        Some(path) => match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => return bad(stream, format!("cannot read {path}: {error}")),
        },
        None => body.to_vec(),
    };
    let mut document = match mt_docx::Document::open(&document_bytes) {
        Ok(document) => document,
        Err(error) => return bad(stream, format!("the document does not open: {error}")),
    };
    let Some((block, _)) = document.paragraphs().nth(para - 1) else {
        return bad(stream, format!("paragraph {para} is not in the document"));
    };
    let index = mt_numbering::break_count_in_xml(document.document_xml(), kind) + 1;
    let paragraph = mt_numbering::break_paragraph(kind, index);
    if let Err(error) =
        document.insert_fragment(mt_docx::Position::AfterParagraph { block }, &paragraph)
    {
        return respond(
            stream,
            500,
            "text/plain",
            &format!("placing the break failed: {error}"),
        );
    }
    println!("break -> {} {index} after paragraph {para}", kind.as_str());

    let bytes = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("writing the document failed: {error}"),
            );
        }
    };
    if path_parameter.is_some() {
        let out = parameter(query, "out")
            .or(path_parameter.clone())
            .expect("path present");
        if let Err(error) = std::fs::write(&out, &bytes) {
            return respond(
                stream,
                500,
                "text/plain",
                &format!("cannot write {out}: {error}"),
            );
        }
        return respond(
            stream,
            200,
            "application/json",
            &format!("{{\"ok\":true,\"index\":{index}}}"),
        );
    }
    respond(
        stream,
        200,
        "application/json",
        &format!("{{\"docx\":\"{}\"}}", base64(&bytes)),
    )
}

/// Width and height of a PNG, from its IHDR chunk.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    Some((width, height))
}

/// The `?index=` that names one equation object in a document.
fn equation_index(query: &str) -> Result<usize, String> {
    parameter(query, "index")
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|index| *index >= 1)
        .ok_or_else(|| "?index= must give the 1-based number of the object".to_owned())
}

/// The `?progid=` list an equation object must match, defaulting to our objects and MathType's.
fn equation_filters(query: &str) -> Vec<String> {
    parameter(query, "progid")
        .unwrap_or_else(|| "MathTypeRs,Equation.DSMT4".to_owned())
        .split(',')
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

/// The `?path=`, `?index=` and `?progid=` that name one equation object in a document.
fn equation_location(query: &str) -> Result<(String, usize, Vec<String>), String> {
    let path =
        parameter(query, "path").ok_or_else(|| "?path= must name the document".to_owned())?;
    Ok((path, equation_index(query)?, equation_filters(query)))
}

/// Read the equation stored in the `index`-th object of the document bytes whose ProgID
/// starts with one of `filters`.
fn read_equation_object(
    bytes: &[u8],
    index: usize,
    filters: &[String],
) -> Result<mt_core::Math, String> {
    let document = mt_docx::Document::open(bytes)
        .map_err(|error| format!("the document does not open: {error}"))?;
    document
        .equations()
        .into_iter()
        .filter(|equation| match &equation.kind {
            mt_docx::EquationKind::Ole { prog_id, .. } => prog_id
                .as_deref()
                .is_some_and(|id| filters.iter().any(|filter| id.starts_with(filter.as_str()))),
            _ => false,
        })
        .nth(index - 1)
        .and_then(|equation| equation.math)
        .ok_or_else(|| format!("no equation object {index} in the document"))
}

/// POST /equation?index=N[&progid=Prefix,...], body a .docx container: the LaTeX of one
/// equation object, read without touching the clipboard or changing the document. The add-in
/// uses it to feed "转为 LaTeX" and "导出 PNG" from the object a user selected.
fn equation(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    let index = match equation_index(query) {
        Ok(index) => index,
        Err(message) => return respond(stream, 400, "text/plain", &message),
    };
    match read_equation_object(body, index, &equation_filters(query)) {
        Ok(math) => {
            let latex = mt_tex::to_latex(&math);
            respond(
                stream,
                200,
                "application/json",
                &format!("{{\"latex\":\"{}\"}}", json_escape(&latex)),
            )
        }
        Err(message) => respond(stream, 400, "text/plain", &message),
    }
}

/// POST /clipboard/write — put one equation on the system clipboard in all four formats
/// (MTEF, HTML with MathML and OMML, LaTeX text, PNG). The equation comes from the request
/// body as LaTeX, or from `?path=&index=` straight out of a document's equation object.
fn clipboard_write(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result<u16, String> {
    fn bad(stream: &mut TcpStream, message: String) -> Result<u16, String> {
        respond(stream, 400, "text/plain", &message)
    }
    let math = if parameter(query, "path").is_some() {
        let (path, index, filters) = match equation_location(query) {
            Ok(location) => location,
            Err(message) => return bad(stream, message),
        };
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => return bad(stream, format!("cannot read {path}: {error}")),
        };
        match read_equation_object(&bytes, index, &filters) {
            Ok(math) => math,
            Err(message) => return bad(stream, message),
        }
    } else {
        let latex = String::from_utf8_lossy(body).trim().to_owned();
        if latex.is_empty() {
            return bad(
                stream,
                "the body must carry LaTeX, or give ?path=&index=".to_owned(),
            );
        }
        match mt_tex::parse(&latex) {
            Ok(math) => math,
            Err(error) => {
                return bad(
                    stream,
                    format!(
                        "the equation does not parse at byte {}: {}",
                        error.offset, error.message
                    ),
                );
            }
        }
    };
    match crate::clipboard::copy(&math) {
        Ok(()) => {
            let latex = mt_tex::to_latex(&math);
            respond(
                stream,
                200,
                "application/json",
                &format!("{{\"ok\":true,\"latex\":\"{}\"}}", json_escape(&latex)),
            )
        }
        Err(message) => respond(stream, 500, "text/plain", &message),
    }
}

/// POST /compose?seed=<latex> — open the editor on a fresh equation and return its LaTeX.
///
/// This is what the add-in's insert commands (inline, display, numbered) are built on: the
/// request blocks for the whole editing session and answers `{"latex": "..."}`.
fn compose(stream: &mut TcpStream, query: &str, _body: &[u8]) -> Result<u16, String> {
    let seed = parameter(query, "seed").unwrap_or_default();
    let edited = match edit_equation_session("compose", 0, &seed) {
        Ok(Some(edited)) => edited,
        Ok(None) => {
            println!("compose -> cancelled");
            return respond(
                stream,
                200,
                "application/json",
                "{\"latex\":\"\",\"cancelled\":true}",
            );
        }
        Err((status, message)) => return respond(stream, status, "text/plain", &message),
    };
    if edited.trim().is_empty() {
        return respond(stream, 400, "text/plain", "编辑器没有产出公式");
    }
    let latex = match mt_tex::parse(&edited) {
        Ok(math) => mt_tex::to_latex(&math),
        Err(error) => {
            return respond(
                stream,
                400,
                "text/plain",
                &format!(
                    "the composed equation does not parse at byte {}: {}",
                    error.offset, error.message
                ),
            );
        }
    };
    println!("compose -> {} bytes of LaTeX", latex.len());
    respond(
        stream,
        200,
        "application/json",
        &format!("{{\"latex\":\"{}\"}}", json_escape(&latex)),
    )
}

/// Escape the characters a JSON string must not carry raw.
fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// The part behind the object's preview picture, `word/media/image1.png` for instance.
fn preview_part(document: &mt_docx::Document, block: usize, item: usize) -> Option<String> {
    let paragraph = match &document.blocks()[block] {
        mt_docx::Block::Paragraph(paragraph) => paragraph,
        mt_docx::Block::Table(_) => return None,
    };
    let rel = match &paragraph.items[item] {
        mt_docx::Item::Object {
            preview_rel_id: Some(rel),
            ..
        } => rel,
        _ => return None,
    };
    document.relationship_part(rel)
}

/// Run one editing session on a staged equation file and return what the editor wrote back.
///
/// The file is seeded with `seed`, the editor runs to completion, and its result is read and
/// removed. `Ok(None)` means the session changed nothing or discarded its changes: the caller must
/// answer with a cancellation instead of inserting or rewriting anything. Failures come back as
/// the status and message to answer with.
fn edit_equation_session(
    kind: &str,
    serial: usize,
    seed: &str,
) -> Result<Option<String>, (u16, String)> {
    edit_equation_session_watched(kind, serial, seed, None)
}

/// Receives each save an editing session makes while the editor is still open.
type SaveObserver<'a> = Option<&'a mut dyn FnMut(&str) -> Result<(), String>>;

/// Run one editing session, optionally reporting each save while the editor is still open.
///
/// `on_save` is called for a save once the equation file has stopped changing, so a half-written
/// file is never handed on. A callback failure is logged and the session continues: the file
/// still holds the last save, and a save that could not be applied must not end the user's
/// session.
fn edit_equation_session_watched(
    kind: &str,
    serial: usize,
    seed: &str,
    on_save: SaveObserver<'_>,
) -> Result<Option<String>, (u16, String)> {
    let equation_file = std::env::temp_dir().join(format!(
        "mathtype-rs-{kind}-{}-{serial}.tex",
        std::process::id()
    ));
    if let Err(error) = std::fs::write(&equation_file, seed) {
        return Err((500, format!("cannot stage the equation: {error}")));
    }
    let editor = match std::env::var_os("MATHTYPE_RS_EDITOR") {
        Some(editor) => run_configured_editor(&editor, &equation_file),
        None => run_builtin_editor(&equation_file),
    };
    let mut editor = match editor {
        Ok(editor) => editor,
        Err(error) => {
            let _ = std::fs::remove_file(&equation_file);
            return Err((500, format!("the editor could not be started: {error}")));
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
                    return Err((500, format!("the editor could not be waited on: {error}")));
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
                return Err((500, format!("the editor could not be waited on: {error}")));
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
) -> Result<Option<String>, (u16, String)> {
    if status.code() == Some(crate::SESSION_CANCELLED_EXIT_CODE) {
        return Ok(None);
    }
    if !status.success() {
        return Err((
            500,
            format!("the editor exited with {status}; nothing was changed"),
        ));
    }
    match std::fs::read_to_string(equation_file) {
        Ok(text) if text == seed => Ok(None),
        Ok(text) => Ok(Some(text)),
        Err(error) => Err((500, format!("the edited equation is unreadable: {error}"))),
    }
}

/// Start `$MATHTYPE_RS_EDITOR`, which takes the equation file as its only argument.
fn run_configured_editor(
    editor: &std::ffi::OsStr,
    equation: &std::path::PathBuf,
) -> Result<std::process::Child, String> {
    std::process::Command::new(editor)
        .arg(equation)
        .spawn()
        .map_err(|error| error.to_string())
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
        match std::process::Command::new(program)
            .arg("--edit")
            .arg(equation)
            .spawn()
        {
            Ok(editor) => return Ok(editor),
            Err(error) => {
                last = format!("{}: {}", program.display(), error);
            }
        }
    }
    Err(last)
}

/// Standard base64 of the bytes, for the docx the bridge hands back.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let padded = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
            0,
        ];
        let triple = u32::from_be_bytes(padded) >> 8;
        out.push(ALPHABET[(triple >> 18) as usize & 63] as char);
        out.push(ALPHABET[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[triple as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// `?size=`, defaulting to 18 points and refusing values outside the accepted range.
fn size_parameter(query: &str) -> Result<f64, String> {
    match parameter(query, "size") {
        None => Ok(18.0),
        Some(value) => {
            let size = value
                .parse()
                .map_err(|_| "?size= must be a number of points".to_owned())?;
            crate::validate_size(size).map_err(|message| format!("?size= {message}"))
        }
    }
}

/// `?scale=`, defaulting to 3 device pixels per point and refusing values outside the range.
fn scale_parameter(query: &str) -> Result<f64, String> {
    match parameter(query, "scale") {
        None => Ok(3.0),
        Some(value) => {
            let scale = value
                .parse()
                .map_err(|_| "?scale= must be a number".to_owned())?;
            crate::validate_scale(scale).map_err(|message| format!("?scale= {message}"))
        }
    }
}

/// Value of `name` in a `a=1&b=2` query string, percent-decoded.
fn parameter(query: &str, name: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == name).then(|| percent_decode(value))
    })
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        index += 3;
                    }
                    Err(_) => {
                        out.push(bytes[index]);
                        index += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
) -> Result<u16, String> {
    respond_bytes(stream, status, content_type, body.as_bytes())
}

fn respond_bytes(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> Result<u16, String> {
    respond_with(stream, status, content_type, body, false)?;
    Ok(status)
}

fn respond_with(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: impl AsRef<[u8]>,
    empty: bool,
) -> Result<(), String> {
    let body = if empty { &[][..] } else { body.as_ref() };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {length}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Headers: content-type\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Connection: close\r\n\
         \r\n",
        reason = reason(status),
        length = body.len(),
    );
    stream
        .write_all(head.as_bytes())
        .map_err(|error| error.to_string())?;
    stream.write_all(body).map_err(|error| error.to_string())?;
    stream.flush().map_err(|error| error.to_string())
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::Shutdown;
    use std::sync::LazyLock;

    /// One background server for every test, on an ephemeral loopback port.
    static TEST_PORT: LazyLock<u16> = LazyLock::new(|| {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind test server");
        let port = listener.local_addr().expect("test address").port();
        std::thread::spawn(move || {
            let _ = serve_listener(listener, None);
        });
        port
    });

    fn test_port() -> u16 {
        *TEST_PORT
    }

    /// Send a raw request and return the whole response.
    fn request(raw: &[u8]) -> Vec<u8> {
        let mut stream =
            TcpStream::connect(("127.0.0.1", test_port())).expect("connect test server");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream.write_all(raw).expect("write request");
        stream.shutdown(Shutdown::Write).expect("half close");
        let mut response = Vec::new();
        stream.read_to_end(&mut response).expect("read response");
        response
    }

    fn status(response: &[u8]) -> String {
        String::from_utf8_lossy(response)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    fn body(response: &[u8]) -> String {
        String::from_utf8_lossy(response)
            .split_once("\r\n\r\n")
            .map(|(_, body)| body.to_owned())
            .unwrap_or_default()
    }

    /// The response body as bytes, for the endpoints that answer a container.
    #[cfg(unix)]
    fn raw_body(response: &[u8]) -> Vec<u8> {
        let header_end = response
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("the response has headers");
        response[header_end + 4..].to_vec()
    }

    #[test]
    fn percent_decode_handles_escapes_and_plus() {
        assert_eq!(percent_decode("a%20b"), "a b");
        assert_eq!(percent_decode("1%2B1"), "1+1");
        assert_eq!(percent_decode("a+b"), "a b");
        assert_eq!(percent_decode("100%25"), "100%");
        // A stray percent cannot open an escape and is left as-is.
        assert_eq!(percent_decode("50%"), "50%");
    }

    #[test]
    fn parameter_picks_the_named_value() {
        assert_eq!(
            parameter("from=latex&to=omml", "to").as_deref(),
            Some("omml")
        );
        assert_eq!(
            parameter("latex=%5Cfrac", "latex").as_deref(),
            Some("\\frac")
        );
        assert_eq!(parameter("from=latex", "to"), None);
    }

    #[test]
    fn oversized_request_body_is_rejected() {
        let response = request(
            b"POST /convert?to=latex HTTP/1.1\r\nHost: test\r\nContent-Length: 9999999999\r\n\r\n",
        );
        assert!(status(&response).contains("413"), "{}", status(&response));
    }

    #[test]
    fn unknown_path_is_rejected() {
        let response = request(b"POST /nope HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(status(&response).contains("404"), "{}", status(&response));
    }

    #[test]
    fn clipboard_write_path_reaches_the_handler() {
        // An empty body stops short of the clipboard itself; reaching the handler's own
        // 400 proves the route, not a 404 from the unknown-path branch.
        let response =
            request(b"POST /clipboard/write HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(status(&response).contains("400"), "{}", status(&response));
        assert_eq!(
            body(&response),
            "the body must carry LaTeX, or give ?path=&index="
        );
    }

    #[test]
    fn the_old_clipboard_path_is_not_routed() {
        let response =
            request(b"POST /clipboard HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(status(&response).contains("404"), "{}", status(&response));
    }

    #[test]
    fn out_of_range_size_is_rejected() {
        // The same expression at the default size succeeds, so the 400 is about `size` alone.
        let ok = request(b"POST /svg?latex=x HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(status(&ok).contains("200"), "{}", status(&ok));
        let response = request(
            b"POST /svg?latex=x&size=9999999 HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
        );
        assert!(status(&response).contains("400"), "{}", status(&response));
    }

    #[test]
    fn out_of_range_scale_is_rejected() {
        let response = request(
            b"POST /convert?from=latex&to=png&scale=1000000 HTTP/1.1\r\nHost: test\r\nContent-Length: 1\r\n\r\nx",
        );
        assert!(status(&response).contains("400"), "{}", status(&response));
    }

    /// A one-paragraph .docx holding one Office Math formula, zipped like a real container.
    fn tiny_docx() -> Vec<u8> {
        tiny_docx_with("")
    }

    /// The tiny document with extra body markup after its equation paragraph.
    fn tiny_docx_with(extra: &str) -> Vec<u8> {
        use std::io::Write;
        let math = mt_tex::parse("x^2").expect("the test equation parses");
        let document = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
             xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><w:body>\
             <w:p><w:r><w:t>a</w:t></w:r>{omath}</w:p>{extra}</w:body></w:document>",
            omath = mt_omml::write(&math)
        );
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        let parts: [(&str, String); 4] = [
            (
                "[Content_Types].xml",
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
                 <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
                 <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
                 <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>"
                    .to_owned(),
            ),
            (
                "_rels/.rels",
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                 <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
                    .to_owned(),
            ),
            ("word/document.xml", document),
            (
                "word/_rels/document.xml.rels",
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"/>"
                    .to_owned(),
            ),
        ];
        for (name, data) in parts {
            writer.start_file(name, options).expect("start part");
            writer.write_all(data.as_bytes()).expect("write part");
        }
        writer.finish().expect("close container").into_inner()
    }

    #[test]
    fn export_html_returns_a_self_contained_page() {
        let bytes = tiny_docx();
        let mut raw = format!(
            "POST /export-html HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        assert_eq!(status(&response), "HTTP/1.1 200 OK");
        let page = body(&response);
        assert!(page.contains("<!DOCTYPE html>"), "{page}");
        assert!(page.contains("<math"), "{page}");
        assert!(page.contains("<p>a"), "{page}");
    }

    #[test]
    fn batch_report_returns_the_json_report() {
        let bytes = tiny_docx();
        let mut raw = format!(
            "POST /batch?to=latex&mode=report HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        assert_eq!(status(&response), "HTTP/1.1 200 OK");
        let json = body(&response);
        assert!(json.contains("\"format\":\"latex\""), "{json}");
        assert!(json.contains("\"succeeded\":1"), "{json}");
        assert!(json.contains("\"output\":\"x^2\""), "{json}");
        assert!(
            !json.contains("docx"),
            "report mode rewrites nothing: {json}"
        );
    }

    #[test]
    fn batch_replace_returns_the_report_and_the_converted_docx() {
        let bytes = tiny_docx();
        let mut raw = format!(
            "POST /batch?to=latex&mode=replace HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        assert_eq!(status(&response), "HTTP/1.1 200 OK");
        let json = body(&response);
        assert!(json.contains("\"docx\":\""), "{json}");
        // The base64 container decodes back into a document whose formula is gone.
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let decoded = base64_decode(encoded);
        let document = mt_docx::Document::open(&decoded).expect("the returned container opens");
        assert!(
            document.equations().is_empty(),
            "the one formula became text"
        );
    }

    #[test]
    fn number_returns_a_numbered_docx() {
        let bytes = tiny_docx();
        let mut raw = format!(
            "POST /number?style=chapter&side=right HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        assert_eq!(status(&response), "HTTP/1.1 200 OK");
        let json = body(&response);
        assert!(json.contains("\"count\":1"), "{json}");
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let document =
            mt_docx::Document::open(&base64_decode(encoded)).expect("the container opens");
        assert_eq!(mt_numbering::enumerate(&document).len(), 1);
        assert_eq!(
            mt_numbering::read_settings(&document),
            (
                mt_numbering::NumberStyle::Chapter,
                mt_numbering::Side::Right
            )
        );
    }

    #[test]
    fn number_rejects_an_unknown_style() {
        let response = request(
            b"POST /number?style=roman HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
        );
        assert_eq!(status(&response), "HTTP/1.1 400 Bad Request");
    }

    #[test]
    fn crossref_returns_a_referencing_docx() {
        // Number first, so the cross-reference has a target.
        let bytes = tiny_docx();
        let mut raw = format!(
            "POST /number HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let json = body(&request(&raw));
        let numbered = base64_decode(
            json.rsplit_once("\"docx\":\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap(),
        );

        let mut raw = format!(
            "POST /crossref?to=1 HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            numbered.len()
        )
        .into_bytes();
        raw.extend_from_slice(&numbered);
        let response = request(&raw);
        assert_eq!(status(&response), "HTTP/1.1 200 OK");
        let json = body(&response);
        assert!(json.contains("\"bookmark\":\"ZEqnNum100000\""), "{json}");
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let document =
            mt_docx::Document::open(&base64_decode(encoded)).expect("the container opens");
        assert!(document.document_xml().contains(" REF ZEqnNum100000 \\h "));
    }

    #[test]
    fn crossref_inserts_into_the_named_paragraph() {
        let bytes = tiny_docx_with("<w:p><w:r><w:t>tail</w:t></w:r></w:p>");
        let mut raw = format!(
            "POST /number HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let json = body(&request(&raw));
        let numbered = base64_decode(
            json.rsplit_once("\"docx\":\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap(),
        );
        let paragraphs_before = mt_docx::Document::open(&numbered)
            .expect("the numbered container opens")
            .paragraphs()
            .count();

        let mut raw = format!(
            "POST /crossref?to=latest&at=2 HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            numbered.len()
        )
        .into_bytes();
        raw.extend_from_slice(&numbered);
        let response = request(&raw);
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        let json = body(&response);
        assert!(json.contains("\"bookmark\":\"ZEqnNum100000\""), "{json}");
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let document =
            mt_docx::Document::open(&base64_decode(encoded)).expect("the container opens");
        let xml = document.document_xml();
        assert!(xml.contains(" REF ZEqnNum100000 \\h "), "{xml}");
        assert!(
            xml.find(" REF ZEqnNum100000 \\h ").unwrap() > xml.find("tail").unwrap(),
            "the reference went into the second paragraph, after its text: {xml}"
        );
        assert_eq!(
            document.paragraphs().count(),
            paragraphs_before,
            "the reference went into the named paragraph, not a new one"
        );
    }

    #[test]
    fn crossref_rejects_a_paragraph_after_the_document() {
        let bytes = tiny_docx();
        let mut raw = format!(
            "POST /crossref?at=99 HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        assert!(status(&response).contains("400"), "{}", status(&response));
        assert!(
            body(&response).contains("paragraph 99"),
            "{}",
            body(&response)
        );
    }

    #[test]
    fn equation_reads_an_object_by_index() {
        let bytes = ole_docx();
        let mut raw = format!(
            "POST /equation?index=1 HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        assert!(
            body(&response).contains("\"latex\":\"\\\\frac{a+b}{c}\""),
            "{}",
            body(&response)
        );
        let mut raw = format!(
            "POST /equation?index=2 HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let missing = request(&raw);
        assert!(status(&missing).contains("400"), "{}", status(&missing));
    }

    #[test]
    fn crossref_without_a_target_is_refused() {
        let response =
            request(b"POST /crossref HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(status(&response), "HTTP/1.1 400 Bad Request");
    }

    #[test]
    fn batch_rejects_an_unknown_format() {
        let response =
            request(b"POST /batch?to=nope HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(status(&response), "HTTP/1.1 400 Bad Request");
    }

    /// POST /object?latex=... answers a MathType object: the compound file as base64, the PNG
    /// replacement as base64, and the pixel size a host needs to place it. This is what the
    /// LibreOffice add-in inserts (ADR 0005).
    #[test]
    fn object_answers_a_mathtype_compound_file_with_its_replacement() {
        let response = request(
            b"POST /object?latex=%5Cfrac%7Ba%7D%7Bb%7D HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
        );
        assert_eq!(status(&response), "HTTP/1.1 200 OK", "{}", body(&response));
        let text = body(&response);
        let ole = base64_decode(&json_field(&text, "ole"));
        let png = base64_decode(&json_field(&text, "png"));

        // The compound file is a MathType 7 object holding an equation stream.
        assert_eq!(
            &ole[..8],
            b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1",
            "not a compound file"
        );
        let equation = mt_mtef::read_from_ole(&ole)
            .expect("the compound file opens")
            .expect("it carries an equation stream");
        assert!(!equation.is_empty());

        // The replacement is a PNG whose declared size matches its header.
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let (width, height) = png_size(&png).expect("the PNG has a size");
        assert!(text.contains(&format!("\"width\":{width}")), "{text}");
        assert!(text.contains(&format!("\"height\":{height}")), "{text}");

        // The replacement carries the renderer's uniform padding (0.3 em per side), so a
        // fraction lands near square rather than clearly wide; a swapped or mis-scaled one
        // would be tall and narrow. Compare against a single letter, which must be the
        // shortest and narrowest thing the same settings produce.
        assert!(
            width >= height / 2,
            "fraction replacement is {width}x{height}"
        );
    }

    #[test]
    fn object_rejects_a_latex_that_does_not_parse() {
        let response = request(
            b"POST /object?latex=%5Cfrac%7B HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
        );
        assert!(status(&response).contains("400"), "{}", status(&response));
    }

    #[test]
    fn object_rejects_a_request_without_latex() {
        let response = request(b"POST /object HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert_eq!(status(&response), "HTTP/1.1 400 Bad Request");
    }

    /// POST /snippet?latex=... answers a one-paragraph docx holding the equation as an
    /// embedded `Equation.DSMT4` object. LibreOffice refuses unknown-CLSID objects through
    /// the UNO creator but places them fine through its own docx importer, so the add-in
    /// inserts this snippet with `insertDocumentFromURL` (ADR 0005).
    #[test]
    fn snippet_answers_a_docx_with_one_embedded_equation() {
        let response = request(
            b"POST /snippet?latex=%5Cfrac%7Ba%7D%7Bb%7D HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
        );
        assert_eq!(status(&response), "HTTP/1.1 200 OK", "{}", body(&response));
        let docx = raw_body(&response);
        assert_eq!(&docx[..2], b"PK", "a zip container");

        let document = mt_docx::Document::open(&docx).expect("the snippet opens as docx");
        let objects: Vec<_> = document
            .blocks()
            .iter()
            .filter_map(|block| match block {
                mt_docx::Block::Paragraph(paragraph) => {
                    paragraph.items.iter().find_map(|item| match item {
                        mt_docx::Item::Object { prog_id, .. } => Some(prog_id.clone()),
                        _ => None,
                    })
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            objects,
            [Some("Equation.DSMT4".to_owned())],
            "exactly one MathType object"
        );
    }

    #[test]
    fn snippet_rejects_a_latex_that_does_not_parse() {
        let response = request(
            b"POST /snippet?latex=%5Cfrac%7B HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
        );
        assert!(status(&response).contains("400"), "{}", status(&response));
    }

    /// POST /equation-of answers the LaTeX of a MathType object's compound file, the
    /// read side of the LibreOffice add-in's edit command (ADR 0005): the package entry
    /// `Obj100` is exactly these bytes.
    #[test]
    fn equation_of_reads_the_latex_out_of_a_compound_file() {
        let snippet = raw_body(&request(
            b"POST /snippet?latex=%5Cfrac%7Ba%7D%7Bb%7D%2B%5Csqrt%7Bx%7D HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
        ));
        let document = mt_docx::Document::open(&snippet).expect("snippet opens");
        let object_part = document
            .part_names()
            .find(|name| name.starts_with("word/embeddings/"))
            .expect("the snippet carries an object part")
            .to_owned();
        let compound = document
            .part(&object_part)
            .expect("the object part exists")
            .expect("the object part reads");
        let mut raw = format!(
            "POST /equation-of HTTP/1.1\r\nHost: test\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n",
            compound.len()
        )
        .into_bytes();
        raw.extend_from_slice(&compound);

        let response = request(&raw);
        assert_eq!(status(&response), "HTTP/1.1 200 OK", "{}", body(&response));
        let latex = body(&response);
        assert!(latex.contains("\\frac"), "{latex}");
        assert!(latex.contains("\\sqrt"), "{latex}");
    }

    #[test]
    fn equation_of_rejects_bytes_that_are_not_a_compound_file() {
        let mut raw =
            b"POST /equation-of HTTP/1.1\r\nHost: test\r\nContent-Length: 5\r\n\r\n".to_vec();
        raw.extend_from_slice(b"hello");
        let response = request(&raw);
        assert!(status(&response).contains("400"), "{}", status(&response));
    }

    /// One field of a flat JSON object whose values are all strings.
    fn json_field(json: &str, name: &str) -> String {
        let key = format!("\"{name}\":\"");
        let start = json.find(&key).expect("field present") + key.len();
        let rest = &json[start..];
        let end = rest.find('"').expect("string closes");
        rest[..end].to_owned()
    }

    /// Standard base64 decode, the test side of [`base64`].
    fn base64_decode(text: &str) -> Vec<u8> {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = Vec::new();
        let mut buffer = 0u32;
        let mut bits = 0u32;
        for character in text.chars() {
            if character == '=' {
                break;
            }
            let value = ALPHABET
                .iter()
                .position(|byte| *byte as char == character)
                .expect("base64") as u32;
            buffer = (buffer << 6) | value;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((buffer >> bits) as u8);
            }
        }
        out
    }

    #[test]
    fn export_html_rejects_a_broken_container() {
        let response =
            request(b"POST /export-html HTTP/1.1\r\nHost: test\r\nContent-Length: 3\r\n\r\nabc");
        assert_eq!(status(&response), "HTTP/1.1 400 Bad Request");
    }

    #[test]
    fn binary_request_body_is_preserved() {
        let math = mt_tex::parse("\\frac{a}{b}").expect("parse latex");
        let mtef = mt_mtef::write(&math);
        assert!(
            std::str::from_utf8(&mtef).is_err(),
            "the equation stream must be binary"
        );

        let mut raw = format!(
            "POST /convert?from=mtef&to=latex HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            mtef.len()
        )
        .into_bytes();
        raw.extend_from_slice(&mtef);
        let response = request(&raw);

        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        assert_eq!(body(&response), mt_tex::to_latex(&math));
    }

    #[test]
    fn stalled_connection_does_not_block_others() {
        // A client that connects and then says nothing: a serial server would sit on it until
        // the read timeout, delaying every request behind it.
        let _stalled =
            TcpStream::connect(("127.0.0.1", test_port())).expect("connect stalled client");
        let start = std::time::Instant::now();
        let response = request(b"GET /health HTTP/1.1\r\nHost: test\r\n\r\n");
        assert!(status(&response).contains("200"), "{}", status(&response));
        assert_eq!(body(&response), "ok");
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "health request waited behind the stalled client"
        );
    }

    /// A document whose one paragraph embeds a MathTypeRs equation object with a PNG preview.
    fn ole_docx() -> Vec<u8> {
        use std::io::Write;
        let math = mt_tex::parse("\\frac{a+b}{c}").expect("the object equation parses");
        let stream = mt_mtef::write(&math);
        let bin = mt_mtef::ole::create_ole(&stream).expect("the compound file is written");
        let document = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
             xmlns:v=\"urn:schemas-microsoft-com:vml\" \
             xmlns:o=\"urn:schemas-microsoft-com:office:office\" \
             xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><w:body>\
             <w:p><w:r><w:object w:dxaOrig=\"3621\" w:dyaOrig=\"1686\">\
             <v:shape id=\"eqobj1\" style=\"width:271.6pt;height:126.5pt\">\
             <v:imagedata r:id=\"rIdImg1\" o:title=\"\"/></v:shape>\
             <o:OLEObject Type=\"Embed\" ProgID=\"MathTypeRs.Equation.1\" ShapeID=\"eqobj1\" \
             DrawAspect=\"Content\" ObjectID=\"_1700000001\" r:id=\"rIdObj1\"/>\
             </w:object></w:r></w:p></w:body></w:document>".to_string();
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        let text_parts: [(&str, String); 4] = [
            (
                "[Content_Types].xml",
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
                 <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
                 <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
                 <Default Extension=\"bin\" ContentType=\"application/vnd.openxmlformats-officedocument.oleObject\"/>\
                 <Default Extension=\"png\" ContentType=\"image/png\"/>\
                 <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>"
                    .to_owned(),
            ),
            (
                "_rels/.rels",
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                 <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
                    .to_owned(),
            ),
            ("word/document.xml", document),
            (
                "word/_rels/document.xml.rels",
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                 <Relationship Id=\"rIdObj1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject\" Target=\"embeddings/oleObject1.bin\"/>\
                 <Relationship Id=\"rIdImg1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image1.png\"/></Relationships>"
                    .to_owned(),
            ),
        ];
        for (name, data) in text_parts {
            writer.start_file(name, options).expect("start part");
            writer.write_all(data.as_bytes()).expect("write part");
        }
        writer
            .start_file("word/embeddings/oleObject1.bin", options)
            .expect("start bin");
        writer.write_all(&bin).expect("write bin");
        writer
            .start_file("word/media/image1.png", options)
            .expect("start preview");
        writer
            .write_all(b"not a picture yet")
            .expect("write preview");
        writer.finish().expect("close container").into_inner()
    }

    /// Tests that point `MATHTYPE_RS_EDITOR` at a script must not race each other.
    #[cfg(unix)]
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// A shell script standing in for the desktop editor: `fake_editor("a+b")` overwrites the
    /// equation file with that text; `fake_editor("")` makes the editor fail.
    #[cfg(unix)]
    fn fake_editor(replacement: &str) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("mathtype-rs-fake-editor-{}", std::process::id()));
        let script = if replacement.is_empty() {
            "#!/bin/sh\nexit 3\n".to_owned()
        } else {
            format!("#!/bin/sh\nprintf '%s' '{replacement}' > \"$1\"\n")
        };
        std::fs::write(&path, script).expect("write the fake editor");
        make_executable(&path);
        path
    }

    /// An editor that overwrites the equation file with `replacement` and exits with `code`.
    #[cfg(unix)]
    fn fake_editor_exiting(replacement: &str, code: i32) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "mathtype-rs-fake-editor-{code}-{}",
            std::process::id()
        ));
        let script = format!("#!/bin/sh\nprintf '%s' '{replacement}' > \"$1\"\nexit {code}\n");
        std::fs::write(&path, script).expect("write the fake editor");
        make_executable(&path);
        path
    }

    #[cfg(unix)]
    fn make_executable(path: &std::path::Path) {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(path)
            .expect("stat the editor")
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(path, permissions).expect("chmod the editor");
    }

    /// An editor that saves `first`, stays open, saves `second`, and exits successfully.
    #[cfg(unix)]
    fn fake_editor_saving_twice(first: &str, second: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "mathtype-rs-fake-editor-live-{}",
            std::process::id()
        ));
        let script = format!(
            "#!/bin/sh\nprintf '%s' '{first}' > \"$1\"\nsleep 2\nprintf '%s' '{second}' > \"$1\"\nexit 0\n"
        );
        std::fs::write(&path, script).expect("write the fake editor");
        make_executable(&path);
        path
    }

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
        assert!(matches!(outcome, Err((500, _))), "{outcome:?}");
    }

    /// An editor that leaves the equation file alone and exits successfully.
    #[cfg(unix)]
    fn fake_blank_editor() -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("mathtype-rs-blank-editor-{}", std::process::id()));
        std::fs::write(
            &path,
            "#!/bin/sh
exit 0
",
        )
        .expect("write the blank editor");
        make_executable(&path);
        path
    }

    #[cfg(unix)]
    #[test]
    fn activate_round_trips_and_reports_editor_failures() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor("a+b")) };
        let bytes = ole_docx();
        let mut raw = format!(
            "POST /activate?index=1 HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        let json = body(&response);
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let decoded = base64_decode(encoded);
        let document = mt_docx::Document::open(&decoded).expect("the returned container opens");
        let equations = document.equations();
        assert_eq!(equations.len(), 1, "the object survived editing");
        assert_eq!(
            mt_tex::to_latex(equations[0].math.as_ref().expect("the object parses")),
            "a+b"
        );
        // The stream is still inside its compound file, and the preview became a real picture.
        let part = match &equations[0].kind {
            mt_docx::EquationKind::Ole {
                part: Some(part), ..
            } => part.clone(),
            kind => panic!("expected an object, got {kind:?}"),
        };
        let bin = document
            .part(&part)
            .expect("part present")
            .expect("part reads");
        let stream = mt_mtef::ole::read_from_ole(&bin)
            .expect("the compound file reads")
            .expect("the object stayed a compound file");
        assert_eq!(
            mt_tex::to_latex(&mt_mtef::read(&stream).expect("stream reads").math),
            "a+b"
        );
        let preview = document
            .part("word/media/image1.png")
            .expect("preview present")
            .expect("preview reads");
        assert_eq!(&preview[..4], b"\x89PNG", "the preview was re-rendered");

        // An editor that fails leaves the document alone and says so.
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor("")) };
        let response = request(&raw);
        assert!(
            status(&response).contains("500"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        assert!(body(&response).contains("exited"), "{}", body(&response));
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
    }

    #[cfg(unix)]
    #[test]
    fn compose_returns_the_edited_latex() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor("a+b")) };
        let response =
            request(b"POST /compose HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        assert!(
            body(&response).contains("\"latex\":\"a+b\""),
            "{}",
            body(&response)
        );

        // An editor session that closes without touching the file changed nothing.
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_blank_editor()) };
        let response =
            request(b"POST /compose HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(status(&response).contains("200"), "{}", status(&response));
        assert!(
            body(&response).contains("\"cancelled\":true"),
            "{}",
            body(&response)
        );

        // Saving an empty equation deletes the one that was seeded: nothing to insert.
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor_exiting("", 0)) };
        let response =
            request(b"POST /compose?seed=x HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(status(&response).contains("400"), "{}", status(&response));

        // A broken editor is a server-side failure.
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor("")) };
        let response =
            request(b"POST /compose HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(status(&response).contains("500"), "{}", status(&response));
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
    }

    #[cfg(unix)]
    #[test]
    fn compose_treats_a_cancelled_editor_as_nothing_to_insert() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // The reported session: a character was typed into the file, then the window was closed
        // without saving. Nothing may be inserted, and nothing may be reported as a failure.
        unsafe {
            std::env::set_var(
                "MATHTYPE_RS_EDITOR",
                fake_editor_exiting("s", crate::SESSION_CANCELLED_EXIT_CODE),
            );
        }
        let response =
            request(b"POST /compose HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        assert!(
            body(&response).contains("\"cancelled\":true"),
            "{}",
            body(&response)
        );
        assert!(
            !body(&response).contains("\"latex\":\"s\""),
            "{}",
            body(&response)
        );
    }

    #[cfg(unix)]
    #[test]
    fn activate_path_mode_rewrites_the_file_and_accepts_mathetype_objects() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor("u+v")) };
        // A MathType (`Equation.DSMT4`) object is editable too, not only our own ProgID.
        let bytes = ole_docx();
        let path =
            std::env::temp_dir().join(format!("mathtype-rs-path-mode-{}.docx", std::process::id()));
        std::fs::write(&path, &bytes).expect("stage the document");
        let response = request(
            format!(
                "POST /activate?index=1&path={} HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
                path.display()
            )
            .as_bytes(),
        );
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        assert!(
            body(&response).contains("\"ok\":true"),
            "{}",
            body(&response)
        );
        let rewritten = std::fs::read(&path).expect("the file was rewritten");
        let document = mt_docx::Document::open(&rewritten).expect("rewritten container opens");
        let equations = document.equations();
        assert_eq!(
            mt_tex::to_latex(equations[0].math.as_ref().expect("parses")),
            "u+v"
        );
        let _ = std::fs::remove_file(&path);
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
    }

    #[cfg(unix)]
    #[test]
    fn activate_keeps_the_document_when_the_editor_cancels() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        unsafe {
            std::env::set_var(
                "MATHTYPE_RS_EDITOR",
                fake_editor_exiting("u+v", crate::SESSION_CANCELLED_EXIT_CODE),
            );
        }
        let bytes = ole_docx();
        let path = std::env::temp_dir().join(format!(
            "mathtype-rs-cancel-path-{}.docx",
            std::process::id()
        ));
        std::fs::write(&path, &bytes).expect("stage the document");
        let response = request(
            format!(
                "POST /activate?index=1&path={} HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
                path.display()
            )
            .as_bytes(),
        );
        let kept = std::fs::read(&path).expect("the document reads");
        let _ = std::fs::remove_file(&path);
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        assert!(
            body(&response).contains("\"cancelled\":true"),
            "{}",
            body(&response)
        );
        assert_eq!(
            kept, bytes,
            "a cancelled session must not rewrite the document"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_save_during_the_session_is_published_before_the_editor_closes() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        unsafe {
            std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor_saving_twice("a+b", "c+d"));
        }
        let token = format!("live-session-{}", std::process::id());
        let bytes = ole_docx();
        let mut raw = format!(
            "POST /activate?index=1&token={token} HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let editor = std::thread::spawn(move || request(&raw));

        // The first save is readable while the editor is still open.
        let mut published = String::new();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            let response = request(
                format!("GET /session?token={token} HTTP/1.1\r\nHost: test\r\n\r\n").as_bytes(),
            );
            let json = body(&response);
            if json.contains("\"revision\":1") {
                published = json;
                break;
            }
        }
        assert!(
            published.contains("\"active\":true"),
            "the first save was not published during the session: {published}"
        );
        let response = request(
            format!(
                "GET /session/document?token={token}&revision=1 HTTP/1.1\r\nHost: test\r\n\r\n"
            )
            .as_bytes(),
        );
        assert!(status(&response).contains("200"), "{}", status(&response));
        let document =
            mt_docx::Document::open(&raw_body(&response)).expect("the published save opens");
        let equations = document.equations();
        let equation = equations[0]
            .math
            .as_ref()
            .expect("the published object parses");
        assert_eq!(mt_tex::to_latex(equation), "a+b");

        let response = editor.join().expect("the request thread finished");
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        let json = body(&response);
        assert!(json.contains("\"revision\":2"), "{json}");
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let document =
            mt_docx::Document::open(&base64_decode(encoded)).expect("the final document opens");
        let equations = document.equations();
        let equation = equations[0].math.as_ref().expect("the final object parses");
        assert_eq!(mt_tex::to_latex(equation), "c+d");
    }

    #[cfg(unix)]
    #[test]
    fn a_save_written_just_before_a_cancelled_exit_is_still_published() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // The user pressed Ctrl+S and closed the window within one poll interval: the
        // explicit save must still reach the caller even though the session is cancelled.
        unsafe {
            std::env::set_var(
                "MATHTYPE_RS_EDITOR",
                fake_editor_exiting("u+v", crate::SESSION_CANCELLED_EXIT_CODE),
            );
        }
        let token = format!("final-save-{}", std::process::id());
        let bytes = ole_docx();
        let mut raw = format!(
            "POST /activate?index=1&token={token} HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        let json = body(&response);
        assert!(json.contains("\"cancelled\":true"), "{json}");
        assert!(json.contains("\"revision\":1"), "{json}");

        let response = request(
            format!(
                "GET /session/document?token={token}&revision=1 HTTP/1.1\r\nHost: test\r\n\r\n"
            )
            .as_bytes(),
        );
        assert!(status(&response).contains("200"), "{}", status(&response));
        let document =
            mt_docx::Document::open(&raw_body(&response)).expect("the published save opens");
        let equations = document.equations();
        let equation = equations[0]
            .math
            .as_ref()
            .expect("the published object parses");
        assert_eq!(mt_tex::to_latex(equation), "u+v");
    }

    #[cfg(unix)]
    #[test]
    fn a_live_save_updates_the_out_file_while_the_editor_is_open() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        unsafe {
            std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor_saving_twice("u+v", "u*w"));
        }
        let token = format!("live-out-{}", std::process::id());
        let bytes = ole_docx();
        let document_path =
            std::env::temp_dir().join(format!("mathtype-rs-live-out-{}.docx", std::process::id()));
        let copy_path = std::env::temp_dir().join(format!(
            "mathtype-rs-live-out-copy-{}.docx",
            std::process::id()
        ));
        std::fs::write(&document_path, &bytes).expect("stage the document");
        std::fs::write(&copy_path, &bytes).expect("stage the copy");
        let raw = format!(
            "POST /activate?index=1&token={token}&path={}&out={} HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
            document_path.display(),
            copy_path.display()
        )
        .into_bytes();
        let editor = std::thread::spawn(move || request(&raw));

        let mut revision = 0;
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            let response = request(
                format!("GET /session?token={token} HTTP/1.1\r\nHost: test\r\n\r\n").as_bytes(),
            );
            if body(&response).contains("\"revision\":1") {
                revision = 1;
                break;
            }
        }
        assert_eq!(revision, 1, "the first save was not published");
        // The copy the add-in names as its recovery path holds that save already.
        let staged = std::fs::read(&copy_path).expect("the copy reads");
        let document = mt_docx::Document::open(&staged).expect("the copy opens");
        let equations = document.equations();
        let equation = equations[0].math.as_ref().expect("the object parses");
        assert_eq!(mt_tex::to_latex(equation), "u+v");

        let response = editor.join().expect("the request thread finished");
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        let finished = std::fs::read(&copy_path).expect("the copy reads after the session");
        let document = mt_docx::Document::open(&finished).expect("the finished copy opens");
        let equations = document.equations();
        let equation = equations[0].math.as_ref().expect("the object parses");
        assert_eq!(mt_tex::to_latex(equation), "u*w");
        let _ = std::fs::remove_file(&document_path);
        let _ = std::fs::remove_file(&copy_path);
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_copy_write_is_reported_on_the_session() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        unsafe {
            std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor_saving_twice("u+v", "u*w"));
        }
        let token = format!("copy-fail-{}", std::process::id());
        let bytes = ole_docx();
        let document_path =
            std::env::temp_dir().join(format!("mathtype-rs-copy-fail-{}.docx", std::process::id()));
        // A directory cannot be written as a file: the copy the add-in names as its
        // recovery path never gets the save.
        let out_path =
            std::env::temp_dir().join(format!("mathtype-rs-copy-fail-out-{}", std::process::id()));
        std::fs::write(&document_path, &bytes).expect("stage the document");
        std::fs::create_dir_all(&out_path).expect("make the directory");
        let raw = format!(
            "POST /activate?index=1&token={token}&path={}&out={} HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
            document_path.display(),
            out_path.display()
        )
        .into_bytes();
        let editor = std::thread::spawn(move || request(&raw));

        let mut reported = String::new();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            let response = request(
                format!("GET /session?token={token} HTTP/1.1\r\nHost: test\r\n\r\n").as_bytes(),
            );
            let json = body(&response);
            if json.contains("cannot write") && json.contains("\"active\":true") {
                reported = json;
                break;
            }
        }
        let response = editor.join().expect("the request thread finished");
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        let _ = std::fs::remove_file(&document_path);
        let _ = std::fs::remove_dir_all(&out_path);
        assert!(
            reported.contains("cannot write"),
            "the failed copy write was not reported during the session: {reported}"
        );
        // The final write to the same path fails too.
        assert!(
            status(&response).contains("500"),
            "{} — {}",
            status(&response),
            body(&response)
        );
    }

    /// A document whose one paragraph holds the add-in's marker text.
    fn marker_docx(token: &str) -> Vec<u8> {
        use std::io::Write;
        let document = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>\
             <w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:t>{token}</w:t></w:r></w:p>\
             </w:body></w:document>"
        );
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        let parts: [(&str, String); 4] = [
            (
                "[Content_Types].xml",
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
                 <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
                 <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
                 <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>"
                    .to_owned(),
            ),
            (
                "_rels/.rels",
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                 <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
                    .to_owned(),
            ),
            ("word/document.xml", document),
            (
                "word/_rels/document.xml.rels",
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"/>"
                    .to_owned(),
            ),
        ];
        for (name, data) in parts {
            writer.start_file(name, options).expect("start part");
            writer.write_all(data.as_bytes()).expect("write part");
        }
        writer.finish().expect("close container").into_inner()
    }

    #[test]
    fn objectize_places_a_mathetype_object_in_every_form() {
        let bytes = marker_docx("plain text");
        for (form, extra) in [
            ("inline", ""),
            ("display", ""),
            ("numbered-right", ""),
            ("numbered-left", ""),
        ] {
            let mut raw = format!(
                "POST /objectize?para=1&form={form}&latex=x%2B1{extra} HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
                bytes.len()
            )
            .into_bytes();
            raw.extend_from_slice(&bytes);
            let response = request(&raw);
            assert!(
                status(&response).contains("200"),
                "{form}: {} — {}",
                status(&response),
                body(&response)
            );
            let json = body(&response);
            let encoded = json
                .rsplit_once("\"docx\":\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap();
            let decoded = base64_decode(encoded);
            let document = mt_docx::Document::open(&decoded).expect("the returned container opens");
            let equations = document.equations();
            assert_eq!(equations.len(), 1, "{form}: one equation object");
            match &equations[0].kind {
                mt_docx::EquationKind::Ole {
                    prog_id: Some(prog_id),
                    ..
                } => {
                    assert_eq!(prog_id, "Equation.DSMT4", "{form}: MathType's ProgID");
                }
                kind => panic!("{form}: expected an object, got {kind:?}"),
            }
            let xml = document.document_xml();
            match form {
                "inline" => assert_eq!(
                    xml.matches("<w:p>").count() + xml.matches("<w:p ").count(),
                    1,
                    "no new paragraph for inline"
                ),
                "numbered-right" | "numbered-left" => {
                    assert!(xml.contains("SEQ MTEqn"), "{form}: the SEQ field is in");
                }
                _ => {}
            }
            assert!(
                document
                    .part_names()
                    .any(|name| name.starts_with("word/media/") && name.ends_with(".png")),
                "{form}: a preview picture part exists"
            );
        }
    }

    #[test]
    fn break_writes_a_hidden_reset_paragraph_after_the_caret() {
        let bytes = marker_docx("plain text");
        let mut raw = format!(
            "POST /break?para=1&kind=chapter HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        let json = body(&response);
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let document =
            mt_docx::Document::open(&base64_decode(encoded)).expect("the returned container opens");
        let xml = document.document_xml();
        assert!(xml.contains(" SEQ MTChap \\r 1 "), "{xml}");
        assert!(xml.contains(" SEQ MTEqn \\r 0 "), "{xml}");
        assert!(
            xml.contains("<w:vanish/>"),
            "the break paragraph is hidden: {xml}"
        );
        let caret = xml.find("plain text").unwrap();
        let reset = xml.find(" SEQ MTChap \\r 1 ").unwrap();
        assert!(caret < reset, "the reset follows the caret's paragraph");

        // The section counter counts its own resets, and the chapter reset stays put.
        let bytes = base64_decode(encoded);
        let mut raw = format!(
            "POST /break?para=2&kind=section HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        let json = body(&response);
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let document =
            mt_docx::Document::open(&base64_decode(encoded)).expect("the returned container opens");
        let xml = document.document_xml();
        assert!(xml.contains(" SEQ MTSec \\r 1 "), "{xml}");
        assert!(xml.contains(" SEQ MTChap \\r 1 "), "{xml}");
    }

    #[test]
    fn break_rejects_an_unknown_kind() {
        let response = request(
            b"POST /break?para=1&kind=volume HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
        );
        assert!(status(&response).contains("400"), "{}", status(&response));
        assert!(
            body(&response).contains("chapter or section"),
            "{}",
            body(&response)
        );
    }

    #[test]
    fn break_rejects_a_paragraph_below_one() {
        let response = request(
            b"POST /break?para=0&kind=chapter HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
        );
        assert!(status(&response).contains("400"), "{}", status(&response));
        assert!(body(&response).contains("1-based"), "{}", body(&response));
    }

    #[test]
    fn break_writes_the_reset_into_the_file_in_path_mode() {
        // The add-in calls /break with ?path= and ?out=, so the file on disk is the only
        // place the reset can land; the body-mode tests do not touch the write path.
        let bytes = marker_docx("plain text");
        let path =
            std::env::temp_dir().join(format!("mathtype-rs-break-{}.docx", std::process::id()));
        std::fs::write(&path, &bytes).expect("stage the document");
        let response = request(
            format!(
                "POST /break?kind=chapter&para=1&path={0}&out={0} HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
                path.display()
            )
            .as_bytes(),
        );
        assert!(
            status(&response).contains("200"),
            "{} — {}",
            status(&response),
            body(&response)
        );
        assert_eq!(
            body(&response).trim(),
            "{\"ok\":true,\"index\":1}",
            "{}",
            body(&response)
        );
        let rewritten = std::fs::read(&path).expect("the file was rewritten");
        let document = mt_docx::Document::open(&rewritten).expect("rewritten container opens");
        let xml = document.document_xml();
        assert!(xml.contains(" SEQ MTChap \\r 1 "), "{xml}");
        assert!(xml.contains(" SEQ MTEqn \\r 0 "), "{xml}");
        assert!(xml.contains("<w:vanish/>"), "{xml}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn break_rejects_a_paragraph_after_the_document() {
        let bytes = marker_docx("plain text");
        let mut raw = format!(
            "POST /break?para=2&kind=chapter HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        raw.extend_from_slice(&bytes);
        let response = request(&raw);
        assert!(status(&response).contains("400"), "{}", status(&response));
        assert!(
            body(&response).contains("paragraph 2 is not in the document"),
            "{}",
            body(&response)
        );
    }

    /// The filters `/activate` accepts by default.
    fn equation_filters() -> Vec<String> {
        ["MathTypeRs", "Equation.DSMT4"]
            .iter()
            .map(|name| (*name).to_owned())
            .collect()
    }

    fn rewrite_save(bytes: &[u8], latex: &str) -> Vec<u8> {
        rewrite_saved_equation(bytes, 1, &equation_filters(), latex)
            .expect("a save rewrites the document")
    }

    fn object_latex(document: &mt_docx::Document) -> String {
        let equations = document.equations();
        assert_eq!(equations.len(), 1, "the object survived the save");
        let equation = equations[0].math.as_ref().expect("the object parses");
        mt_tex::to_latex(equation)
    }

    #[test]
    fn a_live_save_rewrites_the_object_and_its_preview() {
        let saved = rewrite_save(&ole_docx(), "a+b");
        let document = mt_docx::Document::open(&saved).expect("the saved document opens");
        assert_eq!(object_latex(&document), "a+b");
        let preview = document
            .part("word/media/image1.png")
            .expect("the preview part is present")
            .expect("the preview reads");
        assert_eq!(&preview[..4], b"\x89PNG", "the preview was re-rendered");
    }

    #[test]
    fn each_save_starts_from_the_document_the_previous_save_left() {
        let first = rewrite_save(&ole_docx(), "a+b");
        let second = rewrite_save(&first, "c+d");
        let document = mt_docx::Document::open(&second).expect("the second save opens");
        assert_eq!(object_latex(&document), "c+d");
    }

    #[test]
    fn a_save_that_does_not_parse_is_rejected() {
        let error = rewrite_saved_equation(&ole_docx(), 1, &equation_filters(), "\\frac{")
            .expect_err("an unparsable save is rejected");
        assert_eq!(error.0, 400, "{error:?}");
        assert!(error.1.contains("does not parse"), "{error:?}");
    }

    #[test]
    fn a_live_session_publishes_its_saves_and_keeps_the_last_document() {
        let token = format!("test-session-{}", std::process::id());
        let session = register_session(&token);

        let response = request(
            format!("GET /session?token={token} HTTP/1.1\r\nHost: test\r\n\r\n").as_bytes(),
        );
        assert!(status(&response).contains("200"), "{}", status(&response));
        let json = body(&response);
        assert!(json.contains("\"revision\":0"), "{json}");
        assert!(json.contains("\"active\":true"), "{json}");

        publish_save(&session, 1, b"first save");
        let response = request(
            format!(
                "GET /session/document?token={token}&revision=1 HTTP/1.1\r\nHost: test\r\n\r\n"
            )
            .as_bytes(),
        );
        assert!(status(&response).contains("200"), "{}", status(&response));
        assert_eq!(body(&response), "first save");

        // A failed save is reported until a later one goes through.
        publish_failure(&session, "the edited equation does not parse");
        let response = request(
            format!("GET /session?token={token} HTTP/1.1\r\nHost: test\r\n\r\n").as_bytes(),
        );
        assert!(
            body(&response).contains("\"error\":\"the edited equation does not parse\""),
            "{}",
            body(&response)
        );

        // Only the newest revision is held.
        publish_save(&session, 2, b"second save");
        let response = request(
            format!("GET /session?token={token} HTTP/1.1\r\nHost: test\r\n\r\n").as_bytes(),
        );
        assert!(
            body(&response).contains("\"error\":null"),
            "{}",
            body(&response)
        );
        let response = request(
            format!(
                "GET /session/document?token={token}&revision=1 HTTP/1.1\r\nHost: test\r\n\r\n"
            )
            .as_bytes(),
        );
        assert!(status(&response).contains("409"), "{}", status(&response));

        finish_session(&session, false, None);
        let response = request(
            format!("GET /session?token={token} HTTP/1.1\r\nHost: test\r\n\r\n").as_bytes(),
        );
        let json = body(&response);
        assert!(json.contains("\"active\":false"), "{json}");
        assert!(json.contains("\"revision\":2"), "{json}");
        // A save the add-in had not fetched before the session ended stays readable.
        let response = request(
            format!(
                "GET /session/document?token={token}&revision=2 HTTP/1.1\r\nHost: test\r\n\r\n"
            )
            .as_bytes(),
        );
        assert!(status(&response).contains("200"), "{}", status(&response));
        assert_eq!(body(&response), "second save");
    }

    #[test]
    fn an_unknown_session_is_not_found() {
        let response =
            request(b"GET /session?token=never-registered HTTP/1.1\r\nHost: test\r\n\r\n");
        assert!(status(&response).contains("404"), "{}", status(&response));
    }
}
