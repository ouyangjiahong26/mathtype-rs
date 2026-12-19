//! Loopback HTTP front end for the conversion bridge.
//!
//! Host add-ins run inside a browser-like context (WPS loads its add-ins as web pages) and cannot
//! launch processes, so the editor exposes the same conversions the command line does over HTTP:
//!
//! ```text
//! POST /document/register?path=           -> JSON {"ok":true,"path":...}; the docx is now an
//!     allowed read and write target for the rest of this bridge's life
//! GET  /health                            -> "ok"
//! POST /convert?from=latex&to=omml   body -> converted text, or a message with status 400
//! POST /svg?latex=...&size=18             -> svg document
//! POST /snippet?latex=...[&form=inline|display] -> one-paragraph .docx with the equation as a
//!     MathType object; `X-MathType-Baseline-EMU` carries the preview's baseline for the add-in
//! POST /export-html?script=mathjax body=.docx -> one self-contained HTML page
//! POST /batch?to=&mode=&dpi= body=.docx -> JSON report (+ base64 docx in replace mode)
//! POST /format-equations?preset=<id|name>[&only=1,3&count=N&progid=...] body=.docx
//! POST /format-equations?from=clipboard|new-equation[&only=1,3&count=N&progid=...] body=.docx
//! POST /format-equations?preset=<id|name>[&parts=word/embeddings/oleObject1.bin,...] body=.docx
//!     -> JSON report (+ base64 docx when rewritten)
//! POST /number?style=&side=&at= body=.docx -> JSON {"docx": base64, "count": n}
//! POST /crossref?to=N|latest[&at=N] body=.docx -> JSON {"docx": base64, "bookmark": name}
//! POST /equation?index=N[&progid=...] body=.docx -> JSON {"latex": "..."} for one object
//! POST /document-health body=.docx -> JSON listing formula objects whose embedded data is
//!     missing, whose compound file a host wrapped in a package stream, or whose MTEF tree
//!     carries literal script marker characters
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
//! POST /modify-break?para=N[&chapter=M][&section=K][&delete=1][path=|body] -> rewrite or
//!     delete the nearest chapter/section break before the caret's paragraph; JSON
//!     {"ok":true,"at":n,"chapter":m,...} or {"docx":...}
//! ```
//!
//! `--print-routes` prints this route table as JSON, so tests and add-ins read the contract
//! from the running bridge instead of parsing this file.
//!
//! Only the loopback interface is bound, and the server stops when its process does. Every
//! request except an `OPTIONS` preflight carries `Authorization: Bearer <token>`, where the
//! token and the port the system assigned are published in `<user data>/mathtype-rs/bridge.json`
//! (see [`auth`]). `Host` is checked against the loopback names, and CORS answers only the
//! origins the add-ins are served from.

mod auth;
mod handlers;
mod http;
mod paths;
mod sessions;

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use http::{Json, Reply, Request, read_line_limited, write_reply};
use paths::PathPolicy;

/// How long a single connection may stall on a read or a write before it is dropped.
const IO_TIMEOUT: Duration = Duration::from_secs(10);
/// How often the accept loop wakes to check the idle deadline.
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(250);

/// Largest request body accepted, in bytes. A large thesis with hundreds of equations must fit
/// in one batch request.
const MAX_BODY: usize = 64 * 1024 * 1024;

/// Longest request line or header line accepted, in bytes.
const MAX_LINE: usize = 8 * 1024;

/// Most header lines accepted, so a client cannot stream headers forever.
const MAX_HEADERS: usize = 100;

/// One bridge endpoint: the method, the path, and the handler that answers it.
type Handler = fn(Request) -> Reply;

/// Every route the bridge answers, as data. Adding an endpoint is one row here plus one
/// handler; `--print-routes` reads this table, and nothing else dispatches on paths.
const ROUTES: &[(&str, &str, Handler)] = &[
    ("GET", "/health", handlers::health),
    ("POST", "/document/register", handlers::register_document),
    ("GET", "/session", handlers::session_status),
    ("GET", "/session/document", handlers::session_document),
    ("POST", "/convert", handlers::convert),
    ("POST", "/svg", handlers::svg),
    ("POST", "/export-html", handlers::export_html),
    ("POST", "/batch", handlers::batch),
    ("POST", "/format-equations", handlers::format_equations),
    ("POST", "/number", handlers::number),
    ("POST", "/crossref", handlers::crossref),
    ("POST", "/equation", handlers::equation),
    ("POST", "/activate", handlers::activate),
    ("POST", "/compose", handlers::compose),
    ("POST", "/objectize", handlers::objectize),
    ("POST", "/object", handlers::object),
    ("POST", "/snippet", handlers::snippet),
    ("POST", "/equation-of", handlers::equation_of),
    ("POST", "/document-health", handlers::document_health),
    ("POST", "/break", handlers::break_at),
    ("POST", "/modify-break", handlers::modify_break_at),
    ("POST", "/clipboard/write", handlers::clipboard_write),
];

/// Look `(method, path)` up in the route table and run its handler.
fn route(method: &str, path: &str, request: Request) -> Reply {
    match ROUTES
        .iter()
        .find(|(route_method, route_path, _)| *route_method == method && *route_path == path)
    {
        Some((_, _, handler)) => handler(request),
        None if method == "GET" || method == "POST" => Reply::text(404, "unknown path"),
        None => Reply::text(405, "method not allowed"),
    }
}

/// The route table as JSON: `[{"method":"GET","path":"/health"},...]`, in table order.
pub(crate) fn routes_json() -> String {
    let mut json = "[".to_owned();
    for (index, (method, path, _)) in ROUTES.iter().enumerate() {
        if index > 0 {
            json.push(',');
        }
        json.push_str(
            &Json::object()
                .string("method", method)
                .string("path", path)
                .finish(),
        );
    }
    json.push(']');
    json
}

/// The state one bridge process shares between connections.
struct BridgeContext {
    auth: auth::Auth,
    paths: Arc<PathPolicy>,
}

impl BridgeContext {
    #[cfg(test)]
    fn for_tests(token: &str) -> Arc<BridgeContext> {
        // Tests stage their documents directly in the temporary directory, so the test
        // policy admits that whole tree. Production uses the per-user data directory.
        let staging = std::env::temp_dir();
        Arc::new(BridgeContext {
            auth: auth::Auth::with_token(token, Vec::new()),
            paths: Arc::new(PathPolicy::new(None, staging)),
        })
    }
}

/// Serve until the process is stopped.
///
/// A `port` of 0 asks the operating system for a temporary port; the port actually bound and
/// the new token are written to the discovery file before the first request is accepted.
pub fn serve(port: u16, idle: Option<Duration>, allow_origins: Vec<String>) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|error| format!("cannot listen on 127.0.0.1:{port}: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| format!("cannot read the listening address: {error}"))?
        .port();
    let auth = auth::Auth::new(allow_origins)?;
    let paths = Arc::new(PathPolicy::resolve()?);
    let discovery = auth::DiscoveryFile::publish(port, auth.token(), paths.staging())?;
    println!("mathtype-rs conversion API listening on http://127.0.0.1:{port}");
    println!("discovery file: {}", discovery.path().display());
    match idle {
        Some(idle) => println!(
            "exiting automatically after {}s without requests",
            idle.as_secs()
        ),
        None => println!("staying up until the process is stopped"),
    }
    let context = Arc::new(BridgeContext { auth, paths });
    let outcome = serve_listener(listener, idle, context);
    // The guard removes the discovery file only while it still names this process and token.
    drop(discovery);
    outcome
}

/// Accept connections until the listener fails, the process stops, or an idle
/// deadline passes with no connection in flight and no requests coming in.
///
/// Every connection is handled on its own thread, so a client that connects and then stalls
/// cannot delay the requests behind it, and a long request (an editing session, for instance)
/// keeps the process alive: the idle clock only runs while no connection is open.
fn serve_listener(
    listener: TcpListener,
    idle: Option<Duration>,
    context: Arc<BridgeContext>,
) -> Result<(), String> {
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
                let context = Arc::clone(&context);
                active.fetch_add(1, Ordering::Relaxed);
                std::thread::spawn(move || {
                    if let Err(error) = handle(stream, &context) {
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

/// Serve one connection: put the timeouts on the socket, then hand its two sides to the
/// generic connection handler.
fn handle(stream: TcpStream, context: &BridgeContext) -> Result<(), String> {
    stream
        .set_read_timeout(Some(IO_TIMEOUT))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|error| error.to_string())?;
    let mut reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
    let mut writer = stream;
    handle_connection(&mut reader, &mut writer, context).map_err(|error| error.to_string())
}

/// The request headers the bridge's access checks read.
#[derive(Default)]
struct RequestHead {
    content_length: Option<usize>,
    transfer_encoding: bool,
    host: Option<String>,
    origin: Option<String>,
    authorization: Option<String>,
}

/// One parsed request line and header block.
struct ParsedHead {
    method: String,
    target: String,
    path: String,
    query: String,
    head: RequestHead,
}

/// Read one HTTP request from `reader`, apply the access checks, route it, and write the answer
/// to `out`.
///
/// Handlers never see the connection: they get a parsed request and answer a reply, and only
/// this function and the writer touch the socket. A failed write returns `Err` — the connection
/// is broken, so nothing is sent back and the caller only logs.
///
/// The checks run in a fixed order: malformed head, `Transfer-Encoding`, `Host`, `Origin`,
/// `Authorization`, body size, and only then the body is read. A request without a token is
/// answered 401 before a large body is allocated.
fn handle_connection(
    reader: &mut impl BufRead,
    out: &mut impl Write,
    context: &BridgeContext,
) -> std::io::Result<()> {
    let parsed = match read_head(reader) {
        Ok(parsed) => parsed,
        Err(reply) => return write_reply(out, &reply, None),
    };
    let method = &parsed.method;
    let target = &parsed.target;

    // A chunked body would bypass the size check, and this bridge reads a body only when it
    // knows its length up front.
    if parsed.head.transfer_encoding {
        return write_reply(
            out,
            &Reply::text(400, "transfer-encoding is not supported"),
            None,
        );
    }
    let Some(host) = parsed.head.host.as_deref() else {
        return write_reply(out, &Reply::text(403, "missing or disallowed Host"), None);
    };
    if !host_allowed(host) {
        return write_reply(
            out,
            &Reply::text(403, "Host must be 127.0.0.1 or localhost"),
            None,
        );
    }
    let cors_origin = match parsed.head.origin.as_deref() {
        Some(origin) if context.auth.allows_origin(origin) => Some(origin),
        Some(_) => {
            return write_reply(out, &Reply::text(403, "origin is not allowed"), None);
        }
        None => None,
    };

    // An OPTIONS preflight carries no credentials by design; it only tells the browser which
    // origin, headers and methods are allowed.
    if method == "OPTIONS" {
        write_reply(
            out,
            &Reply::bytes(204, "text/plain", Vec::new()),
            cors_origin,
        )?;
        println!("OPTIONS {target} -> 204");
        return Ok(());
    }

    let allowed = parsed
        .head
        .authorization
        .as_deref()
        .is_some_and(|authorization| context.auth.allows(authorization));
    if !allowed {
        return write_reply(
            out,
            &Reply::text(401, "missing or invalid bearer token"),
            cors_origin,
        );
    }

    let content_length = parsed.head.content_length.unwrap_or(0);
    if content_length > MAX_BODY {
        return write_reply(
            out,
            &Reply::text(413, "request body too large"),
            cors_origin,
        );
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body)?;
    }

    let request = Request::parse(&parsed.query, body, Arc::clone(&context.paths));
    let reply = route(method, &parsed.path, request);
    write_reply(out, &reply, cors_origin)?;
    // Host add-ins are verified by watching this log while the host application loads them.
    println!("{method} {target} -> {}", reply.status);
    Ok(())
}

/// Read the request line and header block, stopping at the first malformed or oversized item.
fn read_head(reader: &mut impl BufRead) -> Result<ParsedHead, Reply> {
    let mut request_line = String::new();
    if read_line_limited(reader, &mut request_line, MAX_LINE).is_err() {
        return Err(Reply::text(400, "malformed or oversized request line"));
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path.to_owned(), query.to_owned()),
        None => (target.clone(), String::new()),
    };

    let mut head = RequestHead::default();
    let mut headers = 0usize;
    loop {
        let mut header = String::new();
        if read_line_limited(reader, &mut header, MAX_LINE).is_err() {
            return Err(Reply::text(400, "malformed or oversized header"));
        }
        let trimmed = header.trim_end();
        if trimmed.is_empty() {
            break;
        }
        headers += 1;
        if headers > MAX_HEADERS {
            return Err(Reply::text(400, "too many headers"));
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            let parsed = value
                .parse::<usize>()
                .map_err(|_| Reply::text(400, "invalid Content-Length"))?;
            if head.content_length.is_some_and(|known| known != parsed) {
                return Err(Reply::text(400, "conflicting Content-Length headers"));
            }
            head.content_length = Some(parsed);
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            head.transfer_encoding = true;
        } else if name.eq_ignore_ascii_case("host") {
            head.host = Some(value.to_owned());
        } else if name.eq_ignore_ascii_case("origin") {
            head.origin = Some(value.to_owned());
        } else if name.eq_ignore_ascii_case("authorization") {
            head.authorization = Some(value.to_owned());
        }
    }
    Ok(ParsedHead {
        method,
        target,
        path,
        query,
        head,
    })
}

/// Whether the `Host` header names the loopback interface. Only the two names the bridge is
/// reachable under are accepted, so a DNS-rebinding page cannot point its own name here.
fn host_allowed(host: &str) -> bool {
    let host = host.trim();
    let name = match host.rsplit_once(':') {
        Some((name, _port)) => name,
        None => host,
    };
    name.eq_ignore_ascii_case("127.0.0.1") || name.eq_ignore_ascii_case("localhost")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// The token the test context publishes.
    const TOKEN: &str = "test-token";
    /// The header line every authenticated test request carries.
    const AUTH: &str = "Authorization: Bearer test-token\r\n";

    /// Run one request through the connection handler: bytes in, bytes out.
    fn exchange_with(raw: &[u8], token: &str) -> Vec<u8> {
        let context = BridgeContext::for_tests(token);
        let mut reader = Cursor::new(raw.to_vec());
        let mut out = Vec::new();
        handle_connection(&mut reader, &mut out, &context).expect("the write succeeds");
        out
    }

    /// Run one authenticated request through the connection handler.
    fn exchange(raw: &[u8]) -> Vec<u8> {
        exchange_with(raw, TOKEN)
    }

    /// A request with the loopback Host and, when `auth` is true, the bearer token.
    fn raw_request(method: &str, target: &str, auth: bool, body: &[u8]) -> Vec<u8> {
        let mut raw = format!("{method} {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n").into_bytes();
        if auth {
            raw.extend_from_slice(AUTH.as_bytes());
        }
        raw.extend_from_slice(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes());
        raw.extend_from_slice(body);
        raw
    }

    /// A writer that counts the write attempts it saw and fails every one of them.
    struct FailingWriter {
        attempts: usize,
    }

    impl Write for FailingWriter {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            self.attempts += 1;
            Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "gone"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_malformed_request_line_is_answered_400() {
        // One line, eight kilobytes over the limit: the reader refuses it and the answer is 400.
        let long_line = vec![b'a'; MAX_LINE + 1];
        let mut raw = b"GET /".to_vec();
        raw.extend_from_slice(&long_line);
        raw.extend_from_slice(b" HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
        let response = exchange(&raw);
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 400 Bad Request"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn too_many_headers_are_answered_400() {
        let mut raw = b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\n".to_vec();
        raw.extend_from_slice(AUTH.as_bytes());
        for _ in 0..=MAX_HEADERS {
            raw.extend_from_slice(b"X-Fill: value\r\n");
        }
        raw.extend_from_slice(b"\r\n");
        let response = exchange(&raw);
        let text = String::from_utf8_lossy(&response);
        assert!(text.starts_with("HTTP/1.1 400 Bad Request"), "{text}");
        assert!(text.ends_with("too many headers"), "{text}");
    }

    #[test]
    fn oversized_request_body_is_rejected() {
        let raw = format!(
            "POST /convert?to=latex HTTP/1.1\r\nHost: 127.0.0.1\r\n{AUTH}Content-Length: {}\r\n\r\n",
            MAX_BODY + 1
        );
        let response = exchange(raw.as_bytes());
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 413 Payload Too Large"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn a_body_that_no_longer_fits_four_mib_is_accepted() {
        // 5 MiB is over the old limit and under the new one; /health ignores the body.
        let body = vec![b'x'; 5 * 1024 * 1024];
        let response = exchange(&raw_request("GET", "/health", true, &body));
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 200 OK"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn unknown_path_is_rejected() {
        let response = exchange(&raw_request("POST", "/nope", true, b""));
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 404 Not Found"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn the_old_clipboard_path_is_not_routed() {
        let response = exchange(&raw_request("POST", "/clipboard", true, b""));
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 404 Not Found"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn the_document_register_path_is_routed() {
        let response = exchange(&raw_request("POST", "/document/register", true, b""));
        // Missing ?path= is the handler's own 400, not a 404 from the route table.
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 400 Bad Request"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn an_unrouted_method_is_answered_405() {
        let response = exchange(&raw_request("PUT", "/health", true, b""));
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 405 Method Not Allowed"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn a_request_without_a_token_is_answered_401_before_the_body_is_read() {
        // The head announces a body that is not there. Reading it would fail with
        // UnexpectedEof and turn the exchange into an error; a 401 proves the body was
        // never touched.
        let raw =
            b"POST /convert?to=latex HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 100\r\n\r\n";
        let response = exchange_with(raw, TOKEN);
        let text = String::from_utf8_lossy(&response);
        assert!(text.starts_with("HTTP/1.1 401 Unauthorized"), "{text}");
        assert!(text.contains("WWW-Authenticate: Bearer"), "{text}");
        assert!(text.ends_with("missing or invalid bearer token"), "{text}");
    }

    #[test]
    fn a_wrong_token_is_answered_401() {
        let response = exchange_with(&raw_request("GET", "/health", true, b""), "another-token");
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 401 Unauthorized"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn a_host_other_than_loopback_is_forbidden() {
        let raw = b"GET /health HTTP/1.1\r\nHost: evil.example\r\nAuthorization: Bearer test-token\r\n\r\n";
        let response = exchange(raw);
        let text = String::from_utf8_lossy(&response);
        assert!(text.starts_with("HTTP/1.1 403 Forbidden"), "{text}");
        assert!(text.contains("Host must be"), "{text}");
    }

    #[test]
    fn localhost_with_a_port_is_accepted_as_a_host() {
        let raw = b"GET /health HTTP/1.1\r\nHost: localhost:43210\r\nAuthorization: Bearer test-token\r\n\r\n";
        assert!(
            String::from_utf8_lossy(&exchange(raw)).starts_with("HTTP/1.1 200 OK"),
            "{}",
            String::from_utf8_lossy(&exchange(raw))
        );
    }

    #[test]
    fn a_missing_host_is_forbidden() {
        let raw = b"GET /health HTTP/1.1\r\nAuthorization: Bearer test-token\r\n\r\n";
        assert!(
            String::from_utf8_lossy(&exchange(raw)).starts_with("HTTP/1.1 403 Forbidden"),
            "{}",
            String::from_utf8_lossy(&exchange(raw))
        );
    }

    #[test]
    fn an_origin_outside_the_whitelist_is_forbidden() {
        let raw = b"POST /convert?from=latex&to=latex HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://evil.example\r\nAuthorization: Bearer test-token\r\nContent-Length: 1\r\n\r\nx";
        let response = exchange(raw);
        let text = String::from_utf8_lossy(&response);
        assert!(text.starts_with("HTTP/1.1 403 Forbidden"), "{text}");
        assert!(text.contains("origin is not allowed"), "{text}");
    }

    #[test]
    fn an_allowed_origin_is_echoed_on_an_authenticated_answer() {
        let raw = b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://127.0.0.1:3890\r\nAuthorization: Bearer test-token\r\n\r\n";
        let text = String::from_utf8_lossy(&exchange(raw)).into_owned();
        assert!(
            text.contains("Access-Control-Allow-Origin: http://127.0.0.1:3890\r\n"),
            "{text}"
        );
        assert!(text.contains("Vary: Origin\r\n"), "{text}");
        assert!(!text.contains("Access-Control-Allow-Origin: *"), "{text}");
    }

    #[test]
    fn a_null_origin_from_a_local_page_is_allowed() {
        let raw = b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: null\r\nAuthorization: Bearer test-token\r\n\r\n";
        let text = String::from_utf8_lossy(&exchange(raw)).into_owned();
        assert!(
            text.contains("Access-Control-Allow-Origin: null\r\n"),
            "{text}"
        );
    }

    #[test]
    fn a_file_origin_from_a_local_page_is_allowed() {
        let raw = b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: file://\r\nAuthorization: Bearer test-token\r\n\r\n";
        let text = String::from_utf8_lossy(&exchange(raw)).into_owned();
        assert!(
            text.contains("Access-Control-Allow-Origin: file://\r\n"),
            "{text}"
        );
    }

    #[test]
    fn a_file_origin_preflight_is_answered_without_a_token() {
        let raw = b"OPTIONS /document/register?path=x HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: file://\r\nAccess-Control-Request-Method: POST\r\nAccess-Control-Request-Headers: authorization\r\nContent-Length: 0\r\n\r\n";
        let text = String::from_utf8_lossy(&exchange(raw)).into_owned();
        assert!(text.starts_with("HTTP/1.1 204 No Content"), "{text}");
        assert!(
            text.contains("Access-Control-Allow-Origin: file://\r\n"),
            "{text}"
        );
    }

    #[test]
    fn an_options_preflight_is_answered_204_with_no_body_and_no_token() {
        let raw = b"OPTIONS /convert HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://127.0.0.1:3890\r\nAccess-Control-Request-Headers: authorization,content-type\r\nContent-Length: 0\r\n\r\n";
        let text = String::from_utf8_lossy(&exchange(raw)).into_owned();
        assert!(text.starts_with("HTTP/1.1 204 No Content"), "{text}");
        assert!(text.contains("Content-Length: 0"), "{text}");
        assert!(
            text.contains("Access-Control-Allow-Origin: http://127.0.0.1:3890\r\n"),
            "{text}"
        );
        assert!(
            text.contains("Access-Control-Allow-Headers: authorization, content-type\r\n"),
            "{text}"
        );
        assert!(
            text.ends_with("\r\n\r\n"),
            "the 204 carries no body: {text:?}"
        );
    }

    #[test]
    fn an_options_preflight_from_an_unlisted_origin_is_forbidden() {
        let raw =
            b"OPTIONS /convert HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://evil.example\r\n\r\n";
        assert!(
            String::from_utf8_lossy(&exchange(raw)).starts_with("HTTP/1.1 403 Forbidden"),
            "{}",
            String::from_utf8_lossy(&exchange(raw))
        );
    }

    #[test]
    fn a_chunked_request_is_rejected_before_its_body() {
        let raw = b"POST /convert?to=latex HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer test-token\r\nTransfer-Encoding: chunked\r\n\r\n";
        let response = exchange(raw);
        let text = String::from_utf8_lossy(&response);
        assert!(text.starts_with("HTTP/1.1 400 Bad Request"), "{text}");
        assert!(text.contains("transfer-encoding"), "{text}");
    }

    #[test]
    fn an_invalid_content_length_is_rejected() {
        let raw = b"POST /convert HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer test-token\r\nContent-Length: many\r\n\r\n";
        assert!(
            String::from_utf8_lossy(&exchange(raw)).starts_with("HTTP/1.1 400 Bad Request"),
            "{}",
            String::from_utf8_lossy(&exchange(raw))
        );
    }

    #[test]
    fn conflicting_content_lengths_are_rejected() {
        let raw = b"POST /convert HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer test-token\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nx";
        assert!(
            String::from_utf8_lossy(&exchange(raw)).starts_with("HTTP/1.1 400 Bad Request"),
            "{}",
            String::from_utf8_lossy(&exchange(raw))
        );
    }

    #[test]
    fn a_health_answer_is_byte_for_byte_the_documented_shape() {
        let response = exchange(&raw_request("GET", "/health", true, b""));
        assert_eq!(
            String::from_utf8_lossy(&response),
            "HTTP/1.1 200 OK\r\n\
             Content-Type: text/plain\r\n\
             Content-Length: 2\r\n\
             Vary: Origin\r\n\
             Access-Control-Allow-Headers: authorization, content-type\r\n\
             Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
             Connection: close\r\n\
             \r\n\
             ok"
        );
    }

    /// A handler's own headers reach the connection between the fixed ones and the blank line
    /// that ends the head, so a client reads them as ordinary response headers.
    #[test]
    fn a_handler_header_reaches_the_wire_before_the_blank_line() {
        let response = exchange(&raw_request(
            "POST",
            "/snippet?latex=x&form=inline",
            true,
            b"",
        ));
        let text = String::from_utf8_lossy(&response);
        let head_end = text.find("\r\n\r\n").expect("the head ends");
        let (head, body) = text.split_at(head_end);
        assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
        assert!(
            head.contains("\r\nX-MathType-Baseline-EMU: "),
            "the handler's header is in the head: {head}"
        );
        assert!(
            !body.trim_start_matches("\r\n").is_empty(),
            "the docx body follows the blank line"
        );
    }

    #[test]
    fn a_failed_write_is_an_error_and_nothing_more_is_sent() {
        let context = BridgeContext::for_tests(TOKEN);
        let mut out = FailingWriter { attempts: 0 };
        let mut reader = Cursor::new(raw_request("GET", "/health", true, b""));
        let outcome = handle_connection(&mut reader, &mut out, &context);
        assert!(outcome.is_err(), "the write failure comes back as Err");
        assert_eq!(
            out.attempts, 1,
            "after the failure no error response is attempted"
        );
    }

    #[test]
    fn a_write_failing_midway_is_still_an_error_without_a_retry() {
        /// Succeeds for the first `allowed` write calls, then fails, the head passing
        /// before the body runs into a broken connection.
        struct FailAfter {
            allowed: usize,
            attempts: usize,
        }

        impl Write for FailAfter {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.attempts += 1;
                if self.attempts > self.allowed {
                    return Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "gone"));
                }
                Ok(buf.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let context = BridgeContext::for_tests(TOKEN);
        let mut out = FailAfter {
            allowed: 1,
            attempts: 0,
        };
        let mut reader = Cursor::new(raw_request("GET", "/health", true, b""));
        let outcome = handle_connection(&mut reader, &mut out, &context);
        assert!(outcome.is_err(), "the failing body write comes back as Err");
        assert_eq!(
            out.attempts, 2,
            "head and body were attempted once each, with no retry"
        );
    }

    /// The route table as the add-ins read it. `--print-routes` uses the same table.
    #[test]
    fn the_route_table_lists_every_endpoint_and_print_routes_reads_it() {
        assert_eq!(ROUTES.len(), 22);
        assert_eq!(
            routes_json(),
            "[{\"method\":\"GET\",\"path\":\"/health\"},\
             {\"method\":\"POST\",\"path\":\"/document/register\"},\
             {\"method\":\"GET\",\"path\":\"/session\"},\
             {\"method\":\"GET\",\"path\":\"/session/document\"},\
             {\"method\":\"POST\",\"path\":\"/convert\"},\
             {\"method\":\"POST\",\"path\":\"/svg\"},\
             {\"method\":\"POST\",\"path\":\"/export-html\"},\
             {\"method\":\"POST\",\"path\":\"/batch\"},\
             {\"method\":\"POST\",\"path\":\"/format-equations\"},\
             {\"method\":\"POST\",\"path\":\"/number\"},\
             {\"method\":\"POST\",\"path\":\"/crossref\"},\
             {\"method\":\"POST\",\"path\":\"/equation\"},\
             {\"method\":\"POST\",\"path\":\"/activate\"},\
             {\"method\":\"POST\",\"path\":\"/compose\"},\
             {\"method\":\"POST\",\"path\":\"/objectize\"},\
             {\"method\":\"POST\",\"path\":\"/object\"},\
             {\"method\":\"POST\",\"path\":\"/snippet\"},\
             {\"method\":\"POST\",\"path\":\"/equation-of\"},\
             {\"method\":\"POST\",\"path\":\"/document-health\"},\
             {\"method\":\"POST\",\"path\":\"/break\"},\
             {\"method\":\"POST\",\"path\":\"/modify-break\"},\
             {\"method\":\"POST\",\"path\":\"/clipboard/write\"}]"
        );
    }

    #[test]
    fn a_bridge_on_a_temporary_port_publishes_the_actual_port_and_removes_it_on_exit() {
        let directory = std::env::temp_dir().join(format!(
            "mathtype-rs-serve-discovery-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("the data directory");
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a temporary port");
        let port = listener.local_addr().expect("the address").port();
        let auth = auth::Auth::new(Vec::new()).expect("a token");
        let discovery = auth::DiscoveryFile::publish_in(
            &directory,
            port,
            auth.token(),
            &directory.join("staging"),
        )
        .expect("publish");
        let paths = Arc::new(PathPolicy::new(
            None,
            std::env::temp_dir().join("mathtype-rs-serve-tests"),
        ));
        let context = Arc::new(BridgeContext { auth, paths });
        let thread = std::thread::spawn(move || {
            serve_listener(listener, Some(Duration::from_millis(300)), context)
        });
        // The published port is the one the kernel assigned, not 0.
        let file = discovery.path().to_path_buf();
        let published = auth::Discovery::read(&file).expect("the discovery file");
        assert_eq!(published.port, port);
        assert_ne!(published.port, 0);
        thread
            .join()
            .expect("the listener stops")
            .expect("no accept error");
        drop(discovery);
        assert!(!file.exists(), "a normal exit removes the discovery file");
        let _ = std::fs::remove_dir_all(&directory);
    }
}
