//! Loopback HTTP front end for the conversion bridge.
//!
//! Host add-ins run inside a browser-like context (WPS loads its add-ins as web pages) and cannot
//! launch processes, so the editor exposes the same conversions the command line does over HTTP:
//!
//! ```text
//! GET  /health                            -> "ok"
//! POST /convert?from=latex&to=omml   body -> converted text, or a message with status 400
//! POST /svg?latex=...&size=18             -> svg document
//! POST /snippet?latex=...[&form=inline|display] -> one-paragraph .docx with the equation as a
//!     MathType object; `X-MathType-Baseline-EMU` carries the preview's baseline for the add-in
//! POST /export-html?script=mathjax body=.docx -> one self-contained HTML page
//! POST /batch?to=&mode=&dpi= body=.docx -> JSON report (+ base64 docx in replace mode)
//! POST /format-equations?preset= body=.docx -> JSON report (+ base64 docx when rewritten)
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
//! POST /modify-break?para=N[&chapter=M][&section=K][&delete=1][path=|body] -> rewrite or
//!     delete the nearest chapter/section break before the caret's paragraph; JSON
//!     {"ok":true,"at":n,"chapter":m,...} or {"docx":...}
//! ```
//!
//! `--print-routes` prints this route table as JSON, so tests and add-ins read the contract
//! from the running bridge instead of parsing this file.
//!
//! Only the loopback interface is bound, and the server stops when its process does.

mod handlers;
mod http;
mod sessions;

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use http::{Json, Reply, Request, read_line_limited, write_reply};

/// How long a single connection may stall on a read or a write before it is dropped.
const IO_TIMEOUT: Duration = Duration::from_secs(10);
/// How often the accept loop wakes to check the idle deadline.
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(250);

/// Largest request body accepted, in bytes.
const MAX_BODY: usize = 4 * 1024 * 1024;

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

/// Serve one connection: put the timeouts on the socket, then hand its two sides to the
/// generic connection handler.
fn handle(stream: TcpStream) -> Result<(), String> {
    stream
        .set_read_timeout(Some(IO_TIMEOUT))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|error| error.to_string())?;
    let mut reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
    let mut writer = stream;
    handle_connection(&mut reader, &mut writer).map_err(|error| error.to_string())
}

/// Read one HTTP request from `reader`, route it, and write the answer to `out`.
///
/// Handlers never see the connection: they get a parsed request and answer a reply, and only
/// this function and the writer touch the socket. A failed write returns `Err` — the connection
/// is broken, so nothing is sent back and the caller only logs.
fn handle_connection(reader: &mut impl BufRead, out: &mut impl Write) -> std::io::Result<()> {
    let mut request_line = String::new();
    if read_line_limited(reader, &mut request_line, MAX_LINE).is_err() {
        return write_reply(
            out,
            &Reply::text(400, "malformed or oversized request line"),
        );
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();

    let mut content_length = 0usize;
    let mut headers = 0usize;
    loop {
        let mut header = String::new();
        if read_line_limited(reader, &mut header, MAX_LINE).is_err() {
            return write_reply(out, &Reply::text(400, "malformed or oversized header"));
        }
        let trimmed = header.trim_end();
        if trimmed.is_empty() {
            break;
        }
        headers += 1;
        if headers > MAX_HEADERS {
            return write_reply(out, &Reply::text(400, "too many headers"));
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    if content_length > MAX_BODY {
        return write_reply(out, &Reply::text(413, "request body too large"));
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body)?;
    }

    if method == "OPTIONS" {
        write_reply(out, &Reply::bytes(204, "text/plain", Vec::new()))?;
        println!("OPTIONS {target} -> 204");
        return Ok(());
    }

    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path.to_owned(), query.to_owned()),
        None => (target.clone(), String::new()),
    };
    let request = Request::parse(&query, body);
    let reply = route(&method, &path, request);
    write_reply(out, &reply)?;
    // Host add-ins are verified by watching this log while the host application loads them.
    println!("{method} {target} -> {}", reply.status);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Run one request through the connection handler: bytes in, bytes out.
    fn exchange(raw: &[u8]) -> Vec<u8> {
        let mut reader = Cursor::new(raw.to_vec());
        let mut out = Vec::new();
        handle_connection(&mut reader, &mut out).expect("the write succeeds");
        out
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
        raw.extend_from_slice(b" HTTP/1.1\r\nHost: test\r\n\r\n");
        let response = exchange(&raw);
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 400 Bad Request"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn too_many_headers_are_answered_400() {
        let mut raw = b"GET /health HTTP/1.1\r\n".to_vec();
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
        let response = exchange(
            b"POST /convert?to=latex HTTP/1.1\r\nHost: test\r\nContent-Length: 9999999999\r\n\r\n",
        );
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 413 Payload Too Large"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn unknown_path_is_rejected() {
        let response = exchange(b"POST /nope HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 404 Not Found"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn the_old_clipboard_path_is_not_routed() {
        let response =
            exchange(b"POST /clipboard HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 404 Not Found"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn an_unrouted_method_is_answered_405() {
        let response = exchange(b"PUT /health HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        assert!(
            String::from_utf8_lossy(&response).starts_with("HTTP/1.1 405 Method Not Allowed"),
            "{}",
            String::from_utf8_lossy(&response)
        );
    }

    #[test]
    fn an_options_preflight_is_answered_204_with_no_body() {
        let response =
            exchange(b"OPTIONS /convert HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n");
        let text = String::from_utf8_lossy(&response);
        assert!(text.starts_with("HTTP/1.1 204 No Content"), "{text}");
        assert!(text.contains("Content-Length: 0"), "{text}");
        assert!(
            text.ends_with("\r\n\r\n"),
            "the 204 carries no body: {text:?}"
        );
    }

    #[test]
    fn a_health_answer_is_byte_for_byte_the_documented_shape() {
        let response = exchange(b"GET /health HTTP/1.1\r\nHost: test\r\n\r\n");
        assert_eq!(
            String::from_utf8_lossy(&response),
            "HTTP/1.1 200 OK\r\n\
             Content-Type: text/plain\r\n\
             Content-Length: 2\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Access-Control-Allow-Headers: content-type\r\n\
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
        let response = exchange(
            b"POST /snippet?latex=x&form=inline HTTP/1.1\r\nHost: test\r\nContent-Length: 0\r\n\r\n",
        );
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
        let mut out = FailingWriter { attempts: 0 };
        let mut reader = Cursor::new(b"GET /health HTTP/1.1\r\nHost: test\r\n\r\n".to_vec());
        let outcome = handle_connection(&mut reader, &mut out);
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

        let mut out = FailAfter {
            allowed: 1,
            attempts: 0,
        };
        let mut reader = Cursor::new(b"GET /health HTTP/1.1\r\nHost: test\r\n\r\n".to_vec());
        let outcome = handle_connection(&mut reader, &mut out);
        assert!(outcome.is_err(), "the failing body write comes back as Err");
        assert_eq!(
            out.attempts, 2,
            "head and body were attempted once each, with no retry"
        );
    }

    #[test]
    fn the_route_table_lists_every_endpoint_and_print_routes_reads_it() {
        assert_eq!(ROUTES.len(), 20);
        assert_eq!(
            routes_json(),
            "[{\"method\":\"GET\",\"path\":\"/health\"},\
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
             {\"method\":\"POST\",\"path\":\"/break\"},\
             {\"method\":\"POST\",\"path\":\"/modify-break\"},\
             {\"method\":\"POST\",\"path\":\"/clipboard/write\"}]"
        );
    }
}
