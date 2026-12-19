//! The bridge's endpoint handlers and the document rewrite logic behind them.
//!
//! Every handler takes a parsed [`Request`] and answers a [`Reply`]; none of them touches a
//! socket. JSON answers are built by [`Json`], the one JSON writer, and error messages are
//! plain-text replies, so a handler is a pure function from request to response.

use std::path::PathBuf;

use super::http::{Json, Reply, Request};
use super::paths::PathError;
use super::sessions;
use crate::i18n::{Text, t};

/// The first bytes of an OLE2 compound document, [MS-CFB] section 2.2. Word 97-2003 `.doc`
/// and WPS's binary `.wps` start with it, and so does an encrypted OOXML package. None is the
/// OOXML package this bridge rewrites.
const OLE2_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// Open a document an add-in handed over. A legacy binary container is reported as the
/// save-as step the user needs, not as the zip error its bytes produce.
fn open_document(bytes: &[u8]) -> Result<mt_docx::Document, String> {
    mt_docx::Document::open(bytes).map_err(|error| {
        if bytes.starts_with(&OLE2_MAGIC) {
            t!(Text::BridgeBinaryDocument).to_owned()
        } else {
            format!("the document does not open: {error}")
        }
    })
}

/// GET /health — the add-ins' readiness probe.
pub(crate) fn health(_request: Request) -> Reply {
    Reply::text(200, "ok")
}

/// POST /document/register?path= — name the document the following file-level commands work on.
///
/// The path is resolved once and kept for the rest of the bridge's life, so a document outside
/// the home directory (a network share, say) is reachable without widening the allowed roots.
pub(crate) fn register_document(request: Request) -> Reply {
    let Some(path) = request.param("path") else {
        return Reply::text(400, "?path= must name the current document");
    };
    match request.paths().register(&path) {
        Ok(path) => Reply::json(
            200,
            Json::object()
                .boolean("ok", true)
                .string("path", &path.display().to_string()),
        ),
        Err(error) => path_error_reply(error),
    }
}

/// Answer a refused `path` or `out`: an escape is forbidden, a malformed path is a bad request.
fn path_error_reply(error: PathError) -> Reply {
    match error {
        PathError::Forbidden => Reply::text(403, "path is outside the allowed directories"),
        PathError::Invalid(message) => Reply::text(400, &message),
    }
}

/// Resolve a `path` the caller wants to read, enforcing the bridge's allowed roots.
fn read_allowed(request: &Request, path: &str) -> Result<PathBuf, Reply> {
    request.paths().read(path).map_err(path_error_reply)
}

/// Resolve an `out` the caller wants to write, enforcing the bridge's allowed roots.
fn write_allowed(request: &Request, path: &str) -> Result<PathBuf, Reply> {
    request.paths().write(path).map_err(path_error_reply)
}

pub(crate) fn convert(request: Request) -> Reply {
    let from = request
        .param("from")
        .and_then(|name| crate::Format::parse(&name));
    let Some(to) = request
        .param("to")
        .and_then(|name| crate::Format::parse(&name))
    else {
        return Reply::text(400, "missing or unknown ?to= format");
    };
    let from =
        from.unwrap_or_else(|| crate::detect_format(&String::from_utf8_lossy(&request.body)));
    let math = match crate::read_math(&request.body, from) {
        Ok(math) => math,
        Err(message) => return Reply::text(400, &message),
    };
    let size = match request.size() {
        Ok(size) => size,
        Err(message) => return Reply::text(400, &message),
    };
    let scale = match request.scale() {
        Ok(scale) => scale,
        Err(message) => return Reply::text(400, &message),
    };
    match crate::write_math(&math, to, size, scale) {
        Ok(bytes) if to.is_binary() => Reply::bytes(200, "application/octet-stream", bytes),
        Ok(bytes) => Reply::text(200, &String::from_utf8_lossy(&bytes)),
        Err(message) => Reply::text(400, &message),
    }
}

pub(crate) fn svg(request: Request) -> Reply {
    let latex = match request.param("latex") {
        Some(latex) => latex.into_bytes(),
        None if !request.body.is_empty() => request.body.clone(),
        None => return Reply::text(400, "missing ?latex= or a body"),
    };
    let math = match crate::read_math(&latex, crate::Format::Latex) {
        Ok(math) => math,
        Err(message) => return Reply::text(400, &message),
    };
    let size = match request.size() {
        Ok(size) => size,
        Err(message) => return Reply::text(400, &message),
    };
    match crate::write_math(&math, crate::Format::Svg, size, 1.0) {
        Ok(bytes) => Reply::bytes(200, "image/svg+xml", bytes),
        Err(message) => Reply::text(400, &message),
    }
}

/// POST /export-html?script=mathjax|katex|none, body a .docx container: a single self-contained
/// HTML page, every picture inlined as a data URI — the only shape a host that can write one
/// file (the WPS add-in) can save directly.
pub(crate) fn export_html(request: Request) -> Reply {
    let mut options = mt_html::Options {
        embed: true,
        ..Default::default()
    };
    if let Some(value) = request.param("script") {
        options.script = match mt_html::Script::parse(&value) {
            Some(script) => script,
            None => {
                return Reply::text(
                    400,
                    &format!("unknown ?script= {value}: none, mathjax, or katex"),
                );
            }
        };
    }
    if let Some(value) = request.param("math") {
        options.math = match mt_html::MathMode::parse(&value) {
            Some(math) => math,
            None => return Reply::text(400, &format!("unknown ?math= {value}: mathml or image")),
        };
    }
    let result =
        mt_docx::Document::open(&request.body).map(|document| mt_html::export(&document, &options));
    match result {
        Ok(output) => Reply::text(200, &output.html),
        Err(error) => Reply::text(400, &format!("cannot export: {error}")),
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
pub(crate) fn batch(request: Request) -> Reply {
    fn bad(message: String) -> Reply {
        Reply::text(400, &message)
    }
    let format = match request.param("to").as_deref() {
        Some(name) => match mt_batch::TargetFormat::parse(name) {
            Some(format) => format,
            None => {
                return bad(format!(
                    "unknown ?to= {name}: latex, mathml, omath, png, or ole"
                ));
            }
        },
        None => mt_batch::TargetFormat::Latex,
    };
    let mode = match request.param("mode").as_deref() {
        Some(name) => match mt_batch::Mode::parse(name) {
            Some(mode) => mode,
            None => {
                return bad(format!("unknown ?mode= {name}: report, replace, or export"));
            }
        },
        None => mt_batch::Mode::Report,
    };
    let dpi = match request.param("dpi") {
        Some(value) => match value.parse() {
            Ok(dpi) => dpi,
            Err(_) => return bad("?dpi= must be a number".to_owned()),
        },
        None => mt_batch::DEFAULT_DPI,
    };
    let size = match request.param("size") {
        Some(value) => match value.parse() {
            Ok(size) => size,
            Err(_) => return bad("?size= must be a number of points".to_owned()),
        },
        None => mt_batch::DEFAULT_SIZE,
    };
    let export_dir = match request.param("out") {
        Some(out) => match write_allowed(&request, &out) {
            Ok(path) => path,
            Err(reply) => return reply,
        },
        None => std::env::temp_dir().join("mathtype-rs-batch"),
    };
    let options = mt_batch::Options {
        format,
        mode,
        dpi,
        size,
        export_dir,
        scope: None,
    };
    if let Err(message) = options.validate() {
        return bad(message);
    }
    if mode != mt_batch::Mode::Replace {
        if let Err(message) = mt_batch::ensure_export_dir(&options.export_dir) {
            return bad(message);
        }
    }
    let outcome = mt_batch::run(&request.body, &options, &mut |progress| {
        // The bridge's own log is where a host watches the run go by.
        println!(
            "batch {}/{} {}",
            progress.index, progress.total, progress.location
        );
        true
    });
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(message) => return bad(message),
    };
    let json = match outcome.docx {
        // The rewritten container is base64'd so a browser host can write it out byte-for-byte.
        Some(bytes) => Json::object()
            .raw("report", &outcome.report.to_json())
            .string("docx", &base64(&bytes)),
        None => Json::object().raw("report", &outcome.report.to_json()),
    };
    Reply::json(200, json)
}

/// POST /format-equations, body a .docx container: embedded equation objects' preferences set
/// to one baseline, the same work `mathtype-rs format-equations` does.
///
/// Exactly one baseline is named: `?preset=` with one of the four built-in presets, or
/// `?from=clipboard` for the formula on the system clipboard, or `?from=new-equation` for the
/// editor's `new-equation.ini`. A caller-named preset file is not accepted: the bridge does not
/// read paths chosen by another machine. `?only=1,3` covers just those objects, numbered among
/// the OLE equation objects whose ProgID matches `?progid=Prefix,...` (our objects and
/// MathType's by default); the parts are resolved here so the core rewrites the named objects
/// and no others. `?count=N` is the number of matching objects the host saw: a mismatch refuses
/// the request instead of risking a wrong ordinal. A host that can name the selected objects
/// directly sends `?parts=word/embeddings/oleObject1.bin,...` instead of `?only=`; parts are
/// resolved against the document's format targets without a ProgID or count filter.
///
/// The answer is JSON like /batch in replace mode: `{"report":{...},"docx":"<base64>"}` when at
/// least one object was rewritten, `{"report":{...}}` otherwise. `skipped` counts the selected
/// objects that hold no equation stream and were not rewritten.
pub(crate) fn format_equations(request: Request) -> Reply {
    let has_preset = request.param("preset").is_some();
    let has_from = request.param("from").is_some();
    if has_preset == has_from {
        return Reply::text(400, "give exactly one of ?preset= or ?from=");
    }
    let (preferences, preset_name) = if let Some(value) = request.param("preset") {
        match crate::format_equations::builtin_preset(&value) {
            Some(preset) => (mt_style_preset::to_preferences(&preset), preset.name),
            None => {
                return Reply::text(
                    400,
                    &format!("unknown ?preset= {value}: default, classic, compact, or large-print"),
                );
            }
        }
    } else {
        let value = request.param("from").expect("from is present");
        match crate::format_equations::load_source(&value) {
            Ok(source) => source,
            Err(message) => return Reply::text(400, &message),
        }
    };
    let only = match request.object_indices() {
        Ok(only) => only,
        Err(message) => return Reply::text(400, &message),
    };
    let parts = match request.object_parts() {
        Ok(parts) => parts,
        Err(message) => return Reply::text(400, &message),
    };
    if only.is_some() && parts.is_some() {
        return Reply::text(400, "give only ?only= or ?parts=, not both");
    }
    if parts.is_some() && request.param("count").is_some() {
        return Reply::text(400, "?count= only applies to ?only=");
    }
    let expected = match request.object_count() {
        Ok(count) => count,
        Err(message) => return Reply::text(400, &message),
    };
    let (selected_parts, skipped) = match (&only, &parts) {
        (None, None) => (None, 0),
        (Some(indices), None) => {
            match selected_equation_parts(
                &request.body,
                indices,
                &request.equation_filters(),
                expected,
            ) {
                Ok((parts, skipped)) => (Some(parts), skipped),
                Err(message) => return Reply::text(400, &message),
            }
        }
        (None, Some(parts)) => (Some(parts.clone()), 0),
        (Some(_), Some(_)) => unreachable!("the both-given case returned above"),
    };
    let scope = match &selected_parts {
        None => mt_batch::FormatScope::All,
        Some(parts) => mt_batch::FormatScope::Parts(parts),
    };
    let outcome = mt_batch::format_equations_with_scope(
        &request.body,
        &preferences,
        &preset_name,
        scope,
        &mut |progress| {
            // The bridge's own log is where a host watches the run go by.
            println!(
                "format-equations {}/{} {}",
                progress.index, progress.total, progress.location
            );
            true
        },
    );
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(message) => return Reply::text(400, &message),
    };
    let json = match outcome.docx {
        Some(bytes) => Json::object()
            .raw("report", &outcome.report.to_json())
            .string("docx", &base64(&bytes))
            .number("skipped", skipped),
        None => Json::object()
            .raw("report", &outcome.report.to_json())
            .number("skipped", skipped),
    };
    Reply::json(200, json)
}

/// POST /number?style=plain|chapter|section|paragraph&side=right|left[&at=N], body a .docx
/// container: equation numbering (#11), the same work `mathtype-rs number` does.
///
/// The answer is JSON like /batch in replace mode: `{"count": n, "docx": "<base64>"}` — the
/// rewritten container, base64 so a browser host can write it out byte-for-byte.
pub(crate) fn number(request: Request) -> Reply {
    fn bad(message: String) -> Reply {
        Reply::text(400, &message)
    }
    let style = match request.param("style") {
        None => mt_numbering::NumberStyle::Plain,
        Some(value) => match mt_numbering::NumberStyle::parse(&value) {
            Some(style) => style,
            None => {
                return bad(format!(
                    "unknown ?style= {value}: plain, chapter, section, or paragraph"
                ));
            }
        },
    };
    let side = match request.param("side") {
        None => mt_numbering::Side::Right,
        Some(value) => match mt_numbering::Side::parse(&value) {
            Some(side) => side,
            None => return bad(format!("unknown ?side= {value}: right or left")),
        },
    };
    let at = match request.param("at") {
        Some(value) => match value.parse() {
            Ok(at) => Some(at),
            Err(_) => return bad("?at= must be a 1-based equation number".to_owned()),
        },
        None => None,
    };
    let mut document = match open_document(&request.body) {
        Ok(document) => document,
        Err(message) => return bad(message),
    };
    let outcome = mt_numbering::number_existing(&mut document, style, side, at)
        .and_then(|count| mt_numbering::write_settings(&mut document, style, side).map(|()| count));
    let count = match outcome {
        Ok(count) => count,
        Err(error) => return bad(format!("numbering failed: {error}")),
    };
    let bytes = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => return bad(format!("writing the document failed: {error}")),
    };
    // The bridge's own log is where a host watches the work go by.
    println!(
        "number {count} equations, {} style, {} side",
        style.as_str(),
        side.as_str()
    );
    Reply::json(
        200,
        Json::object()
            .number("count", count)
            .string("docx", &base64(&bytes)),
    )
}

/// POST /crossref?to=N|latest[&at=N] — a cross-reference to a numbered equation (#11).
/// Without `at` the reference is appended at the end of the body, the same work
/// `mathtype-rs crossref` does; with `at` it goes at the end of that 1-based paragraph,
/// which is where the add-in puts it.
///
/// The answer is JSON: `{"bookmark": name, "docx": "<base64>"}`.
pub(crate) fn crossref(request: Request) -> Reply {
    fn bad(message: String) -> Reply {
        Reply::text(400, &message)
    }
    let target = match request.param("to") {
        None => mt_numbering::ReferenceTarget::Latest,
        Some(ref value) if value.eq_ignore_ascii_case("latest") => {
            mt_numbering::ReferenceTarget::Latest
        }
        Some(value) => match value.parse() {
            Ok(number) => mt_numbering::ReferenceTarget::Number(number),
            Err(_) => {
                return bad("?to= must be an equation number or latest".to_owned());
            }
        },
    };
    let at = match request.param("at") {
        Some(value) => match value.parse::<usize>() {
            Ok(at) if at >= 1 => Some(at),
            _ => {
                return bad("?at= must give the 1-based number of the paragraph".to_owned());
            }
        },
        None => None,
    };
    let mut document = match open_document(&request.body) {
        Ok(document) => document,
        Err(message) => return bad(message),
    };
    let position = match at {
        Some(at) => match document.paragraphs().nth(at - 1) {
            Some((block, _)) => mt_docx::Position::ParagraphEnd { block },
            None => return bad(format!("paragraph {at} is not in the document")),
        },
        None => mt_docx::Position::BodyEnd,
    };
    let bookmark = match mt_numbering::insert_reference(&mut document, position, target) {
        Ok(bookmark) => bookmark,
        Err(error) => {
            return bad(format!("inserting the cross-reference failed: {error}"));
        }
    };
    let bytes = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => return bad(format!("writing the document failed: {error}")),
    };
    println!("crossref to {bookmark}");
    Reply::json(
        200,
        Json::object()
            .string("bookmark", &bookmark)
            .string("docx", &base64(&bytes)),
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
pub(crate) fn activate(request: Request) -> Reply {
    fn bad(message: String) -> Reply {
        Reply::text(400, &message)
    }
    let index = match request.param("index").map(|value| value.parse::<usize>()) {
        Some(Ok(n)) if n >= 1 => n,
        _ => {
            return bad("?index= must give the 1-based number of the object".to_owned());
        }
    };
    // Which object kinds count as editable equations: ours, and MathType's own
    // (`Equation.DSMT4`), whose streams this bridge reads and writes natively.
    let filters = request.equation_filters();

    // The document comes from `?path=` (the add-in's way: no size limit, no big transfer)
    // or from the request body.
    let document_path = match request.param("path") {
        Some(path) => match read_allowed(&request, &path) {
            Ok(path) => Some(path),
            Err(reply) => return reply,
        },
        None => None,
    };
    let mut document_bytes: Vec<u8> = match &document_path {
        Some(path) => match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => return bad(format!("cannot read {}: {error}", path.display())),
        },
        None => request.body.clone(),
    };
    let seed = match locate_equation(&document_bytes, index, &filters) {
        Ok((_document, _target, seed)) => seed,
        Err(message) => return bad(message),
    };

    // The file the add-in writes back from and names as the recovery copy. Each save updates it
    // as well, so a failed write-back leaves the user the equation they last saved, not the one
    // the session started from.
    let destination = match (&document_path, request.param("out")) {
        (Some(_), Some(out)) => match write_allowed(&request, &out) {
            Ok(path) => Some(path),
            Err(reply) => return reply,
        },
        (Some(path), None) => Some(path.clone()),
        (None, _) => None,
    };
    let destination = destination.map(|path| path.display().to_string());

    // Only a token-carrying caller can act on a save while the session runs, so only that caller
    // makes the bridge watch the equation file.
    let session = request
        .param("token")
        .map(|token| sessions::register_session(&token));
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
                        sessions::publish_save(session, revision, &document_bytes);
                        if let Some(destination) = &destination {
                            if let Err(error) = std::fs::write(destination, &document_bytes) {
                                sessions::publish_failure(
                                    session,
                                    &format!("cannot write {destination}: {error}"),
                                );
                            }
                        }
                        println!("activate object {index} -> saved revision {revision}");
                        Ok(())
                    }
                    Err(reply) => {
                        let message = String::from_utf8_lossy(&reply.body).into_owned();
                        sessions::publish_failure(session, &message);
                        Err(message)
                    }
                }
            };
            sessions::edit_equation_session_watched("activate", &seed, Some(&mut on_save))
        }
        None => sessions::edit_equation_session("activate", &seed),
    };

    let edited = match outcome {
        Ok(Some(edited)) => edited,
        Ok(None) => {
            if let Some(session) = &session {
                sessions::finish_session(session, true, None);
            }
            println!("activate object {index} -> cancelled");
            return Reply::json(
                200,
                Json::object()
                    .boolean("cancelled", true)
                    .number("revision", revision),
            );
        }
        Err(reply) => {
            if let Some(session) = &session {
                let message = String::from_utf8_lossy(&reply.body).into_owned();
                sessions::finish_session(session, false, Some(message));
            }
            return reply;
        }
    };
    // A save the live poll did not see (the editor saved and closed at once) is applied here.
    if applied.as_deref() != Some(edited.as_str()) {
        match rewrite_saved_equation(&document_bytes, index, &filters, &edited) {
            Ok(bytes) => {
                revision += 1;
                document_bytes = bytes;
                if let Some(session) = &session {
                    sessions::publish_save(session, revision, &document_bytes);
                }
            }
            Err(reply) => {
                if let Some(session) = &session {
                    let message = String::from_utf8_lossy(&reply.body).into_owned();
                    sessions::finish_session(session, false, Some(message));
                }
                return reply;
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
                sessions::finish_session(session, false, Some(message.clone()));
            }
            return Reply::text(500, &message);
        }
        if let Some(session) = &session {
            sessions::finish_session(session, false, None);
        }
        return Reply::json(
            200,
            Json::object()
                .boolean("ok", true)
                .string("path", destination)
                .number("revision", revision),
        );
    }
    if let Some(session) = &session {
        sessions::finish_session(session, false, None);
    }
    Reply::json(
        200,
        Json::object()
            .string("docx", &base64(&document_bytes))
            .number("revision", revision),
    )
}

/// GET /session?token= — how a blocked `/activate` caller learns the editor saved.
pub(crate) fn session_status(request: Request) -> Reply {
    let Some(token) = request.param("token") else {
        return Reply::text(400, "missing ?token=");
    };
    let Some(session) = sessions::find_session(&token) else {
        return Reply::text(404, "unknown session");
    };
    let (revision, active, cancelled, error) = {
        let state = sessions::lock(&session);
        (
            state.revision,
            state.active,
            state.cancelled,
            state.error.clone(),
        )
    };
    Reply::json(
        200,
        Json::object()
            .number("revision", revision)
            .boolean("active", active)
            .boolean("cancelled", cancelled)
            .optional_string("error", error.as_deref()),
    )
}

/// GET /session/document?token=&revision=N — the document as of one published save.
///
/// Only the newest revision is held, so a caller that lost a race gets 409 and retries with the
/// revision the status now reports.
pub(crate) fn session_document(request: Request) -> Reply {
    let Some(token) = request.param("token") else {
        return Reply::text(400, "missing ?token=");
    };
    let Some(revision) = request
        .param("revision")
        .and_then(|value| value.parse::<u64>().ok())
    else {
        return Reply::text(400, "?revision= must be a number");
    };
    let Some(session) = sessions::find_session(&token) else {
        return Reply::text(404, "unknown session");
    };
    let (current, document) = {
        let state = sessions::lock(&session);
        (state.revision, state.document.clone())
    };
    match document {
        Some(document) if current == revision => {
            Reply::bytes(200, "application/octet-stream", document)
        }
        _ => Reply::text(409, "that revision is no longer available"),
    }
}

/// Locate the `index`-th equation object of the accepted kinds and hand its LaTeX back.
fn locate_equation(
    bytes: &[u8],
    index: usize,
    filters: &[String],
) -> Result<(mt_docx::Document, ObjectTarget, String), String> {
    let document = open_document(bytes)?;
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
    // accepts the bare stream, and hands back whichever shape it was given. Bytes that are not a
    // compound file are a bare stream; a compound file without an equation is an error.
    let (equation_bytes, compound) = match mt_mtef::ole::read_from_ole(&object_bytes) {
        Ok(Some(stream)) => (stream, true),
        Ok(None) => (object_bytes, false),
        Err(error @ mt_mtef::MtefError::NoEquationStream) => return Err(error.to_string()),
        Err(error) => {
            return Err(format!(
                "the object's compound file cannot be read: {error}"
            ));
        }
    };
    let parsed = mt_mtef::read(&equation_bytes)
        .map_err(|error| format!("the object's equation stream is unreadable: {error}"))?;
    let seed = mt_tex::to_latex(&parsed.math).value;
    Ok((
        document,
        ObjectTarget {
            part,
            block: target.block,
            item: target.item,
            compound,
            preferences: parsed.header.preferences,
            inline: parsed.math.inline,
        },
        seed,
    ))
}

/// The equation object an editing session rewrites, located from the document's current bytes.
struct ObjectTarget {
    part: String,
    block: usize,
    item: usize,
    /// The stream came inside a compound file, which is rewritten around it.
    compound: bool,
    /// Preferences recovered from the stream, written back into it.
    preferences: mt_mtef::Preferences,
    /// Whether the object was inline, written back into the rebuilt stream.
    inline: bool,
}

/// Write one saved equation into the located object: the stream, the preview and the shape size.
fn rewrite_equation(
    document: &mut mt_docx::Document,
    target: &ObjectTarget,
    latex: &str,
) -> Result<(), Reply> {
    let mut math = match mt_tex::parse(latex) {
        Ok(math) => math,
        Err(error) => {
            return Err(Reply::text(
                400,
                &format!(
                    "the edited equation does not parse at byte {}: {}",
                    error.offset, error.message
                ),
            ));
        }
    };
    // The session hands back LaTeX, which carries no placement: keep the object's own.
    math.inline = target.inline;
    let object_bytes = match document.part(&target.part) {
        Some(Ok(bytes)) => bytes,
        _ => {
            return Err(Reply::text(
                500,
                &format!("the object part {} cannot be read", target.part),
            ));
        }
    };
    let equation = mt_mtef::write_with_preferences(&math, &target.preferences);
    let rewritten = match target.compound {
        true => match mt_mtef::ole::write_into_ole(&object_bytes, &equation.value) {
            Ok(rewritten) => rewritten,
            Err(error) => {
                return Err(Reply::text(
                    500,
                    &format!("writing the object stream failed: {error}"),
                ));
            }
        },
        false => equation.value,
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
) -> Result<Vec<u8>, Reply> {
    let (mut document, target, _seed) =
        locate_equation(bytes, index, filters).map_err(|message| Reply::text(400, &message))?;
    rewrite_equation(&mut document, &target, latex)?;
    document
        .into_bytes()
        .map_err(|error| Reply::text(500, &format!("writing the document failed: {error}")))
}

/// POST /equation-of — the LaTeX inside a MathType object.
///
/// The body is the compound file exactly as a host stores it (`word/embeddings/oleObject1.bin`
/// in a docx, `Obj100` in an odt). Answers the LaTeX as text. This is the read side of the
/// LibreOffice add-in's edit command (ADR 0005).
pub(crate) fn equation_of(request: Request) -> Reply {
    let equation = match mt_mtef::read_from_ole(&request.body) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => {
            return Reply::text(400, "the body is not a compound file");
        }
        Err(error) => {
            return Reply::text(400, &format!("the compound file cannot be read: {error}"));
        }
    };
    let math = match mt_mtef::parse(&equation) {
        Ok(math) => math,
        Err(error) => {
            return Reply::text(400, &format!("equation stream error: {error}"));
        }
    };
    Reply::bytes(
        200,
        "text/plain; charset=utf-8",
        mt_tex::to_latex(&math).value.into_bytes(),
    )
}

/// POST /document-health — a health report for the formula objects in a document.
///
/// The WPS add-in calls this after its service health probe. It reports objects whose
/// embedded data part or relationship is gone (a WPS re-save dropped them), objects a host
/// wrapped in a `package` stream (WPS rewrites objects this way when it saves the document),
/// and objects whose MTEF tree carries a literal `^` or `_` character in an upright face on
/// a line that also holds math-face material (WPS can flatten a script template into those
/// characters). Object indices count from one in the same order as `/equation`.
pub(crate) fn document_health(request: Request) -> Reply {
    let document = match open_document(&request.body) {
        Ok(document) => document,
        Err(message) => return Reply::text(400, &message),
    };
    let filters = request.equation_filters();
    let equations = matching_equations(&document, &filters);
    let mut missing = Vec::new();
    let mut wrapped = Vec::new();
    let mut literal = Vec::new();
    for (position, equation) in equations.iter().enumerate() {
        let index = position + 1;
        let mt_docx::EquationKind::Ole { part, .. } = &equation.kind else {
            continue;
        };
        let Some(part) = part else {
            missing.push(index);
            continue;
        };
        let Some(Ok(contents)) = document.part(part) else {
            missing.push(index);
            continue;
        };
        if mt_mtef::is_package_wrapped(&contents) {
            wrapped.push(index);
        }
        if equation
            .math
            .as_ref()
            .is_some_and(|math| node_has_literal_script(&math.body))
        {
            literal.push(index);
        }
    }
    let ok = missing.is_empty() && wrapped.is_empty() && literal.is_empty();
    Reply::json(
        200,
        Json::object()
            .number("equations", equations.len())
            .raw("missing_embeddings", &json_indices(&missing))
            .raw("wps_wrapped", &json_indices(&wrapped))
            .raw("literal_scripts", &json_indices(&literal))
            .boolean("ok", ok),
    )
}

/// Whether the tree has a literal `^` or `_` character node in an upright face on a line
/// that also carries non-upright material, the shape a WPS rewrite can leave where a script
/// template used to be.
///
/// MTEF has no record that separates a literal text run from characters written one by one,
/// so an upright caret alone cannot tell a flattened script from `\text{2^10}`. A flattened
/// script keeps its caret upright on a line with math-face characters, while an all-upright
/// line such as `\text{a_b}` or a formatted text macro such as `\textbf{a_b}` keeps the
/// text face on the marker itself and is left alone.
fn node_has_literal_script(node: &mt_core::Node) -> bool {
    match node {
        mt_core::Node::Row(row) => {
            let math_line = row.iter().any(|child| {
                matches!(child, mt_core::Node::Char(character)
                    if character.font != mt_core::Font::Upright)
            });
            row.iter().any(|child| match child {
                mt_core::Node::Char(character) if matches!(character.ch, '^' | '_') => {
                    math_line && character.font == mt_core::Font::Upright
                }
                other => node_has_literal_script(other),
            })
        }
        mt_core::Node::Char(character) => {
            matches!(character.ch, '^' | '_') && character.font == mt_core::Font::Upright
        }
        other => (0..other.slot_count())
            .any(|index| other.slot(index).is_some_and(node_has_literal_script)),
    }
}

/// A JSON array of one-based object indices, for [`document_health`].
fn json_indices(indices: &[usize]) -> String {
    let mut out = String::from("[");
    for (position, index) in indices.iter().enumerate() {
        if position > 0 {
            out.push(',');
        }
        out.push_str(&index.to_string());
    }
    out.push(']');
    out
}

/// POST /object?latex=<latex> — a MathType object ready for a host to embed.
///
/// Answers JSON `{"ole": <base64>, "png": <base64>, "width": px, "height": px}`: the
/// compound file (`Equation.DSMT4`, the same bytes `mathtype-rs docx` embeds) and its PNG
/// replacement at 3 px per point. The LibreOffice add-in inserts both through UNO (ADR 0005).
/// The LaTeX comes in the query so the body stays free for a future MTEF-in variant.
pub(crate) fn object(request: Request) -> Reply {
    let Some(latex) = request.param("latex") else {
        return Reply::text(400, "missing ?latex=");
    };
    let math = match mt_tex::parse(&latex) {
        Ok(math) => math,
        Err(error) => {
            return Reply::text(
                400,
                &format!(
                    "the equation does not parse at byte {}: {}",
                    error.offset, error.message
                ),
            );
        }
    };
    let preferences = crate::insert_preferences();
    let mtef = mt_mtef::write_with_preferences(&math, &preferences);
    let ole = match mt_mtef::create_ole(&mtef.value) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Reply::text(500, &format!("building the object failed: {error}"));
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
            return Reply::text(500, &format!("rendering the replacement failed: {error}"));
        }
    };
    let Some((width, height)) = png_size(&png) else {
        return Reply::text(500, "the replacement is not a PNG");
    };
    Reply::json(
        200,
        Json::object()
            .string("ole", &base64(&ole))
            .string("png", &base64(&png))
            .number("width", width)
            .number("height", height),
    )
}

/// POST /snippet?latex=<latex>[&form=inline|display|numbered-left|numbered-right][&native=1]
///
/// A one-paragraph docx holding the equation as an embedded `Equation.DSMT4` object, used by a
/// host that can import a whole document at the caret. LibreOffice's importer refuses
/// unknown-CLSID objects through the UNO creator but places them fine through its docx importer
/// (ADR 0005), and WPS's `Selection.InsertFile` does the same. With `native=1` the paragraph
/// holds Office Math inline instead, for hosts that convert selected LaTeX text to a native
/// equation without a clipboard write.
///
/// `form=display` centres the paragraph. The numbered forms carry the center and side tab stops,
/// a leading tab, the object and a field with `bookmark`, so the host can number the equation
/// and cross-reference it without a file-level rewrite. The response header
/// `X-MathType-Baseline-EMU` carries the distance from the preview's bottom edge up to the
/// equation's baseline for hosts that drop `w:position` on an imported object run. WPS honours
/// `w:position`, so the object run also carries the lowering.
pub(crate) fn snippet(request: Request) -> Reply {
    let Some(latex) = request.param("latex") else {
        return Reply::text(400, "missing ?latex=");
    };
    let form = request.param("form").unwrap_or_else(|| "inline".to_owned());
    let numbered = form == "numbered-left" || form == "numbered-right";
    if form != "inline" && form != "display" && !numbered {
        return Reply::text(
            400,
            "?form= must be inline, display, numbered-left or numbered-right",
        );
    }
    let native = request
        .param("native")
        .is_some_and(|value| value == "1" || value.eq_ignore_ascii_case("true"));
    if native && form != "inline" {
        return Reply::text(400, "?native=1 supports form=inline only");
    }
    let bookmark = request
        .param("bookmark")
        .unwrap_or_else(|| "ZEqnNum100000".to_owned());
    let id = request
        .param("id")
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(1000);
    let number = request
        .param("number")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(1);
    let mut number_style = request
        .param("style")
        .and_then(|name| mt_numbering::NumberStyle::parse(&name))
        .unwrap_or(mt_numbering::NumberStyle::Plain);
    let mut chapter = 1;
    let mut section = 1;
    let mut equation = number;
    if numbered {
        if let (Some(path), Some(para)) = (
            request.param("path"),
            request
                .param("para")
                .and_then(|value| value.parse::<usize>().ok()),
        ) {
            if let Ok(allowed) = read_allowed(&request, &path) {
                if let Ok(bytes) = std::fs::read(&allowed) {
                    if let Ok(document) = mt_docx::Document::open(&bytes) {
                        let document_style =
                            mt_numbering::parse_settings(document.document_xml()).0;
                        number_style = request
                            .param("style")
                            .and_then(|name| mt_numbering::NumberStyle::parse(&name))
                            .unwrap_or(document_style);
                        if let Some(index) = para.checked_sub(1) {
                            if let Some((block, _)) = document.paragraphs().nth(index) {
                                let (c, s, e) =
                                    mt_numbering::next_numbers(&document, block, number_style);
                                chapter = c;
                                section = s;
                                equation = e;
                            }
                        }
                    }
                }
            }
        }
    }
    let math = match mt_tex::parse(&latex) {
        Ok(math) => math,
        Err(error) => {
            return Reply::text(
                400,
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
            return Reply::text(500, &format!("the blank document does not open: {error}"));
        }
    };
    if native {
        let block = document.blocks().len().saturating_sub(1);
        if let Err(error) =
            document.insert_omath(mt_docx::Position::ParagraphEnd { block }, &math, false)
        {
            return Reply::text(500, &format!("placing the equation failed: {error}"));
        }
        let docx = match document.into_bytes() {
            Ok(bytes) => bytes,
            Err(error) => {
                return Reply::text(500, &format!("writing the snippet failed: {error}"));
            }
        };
        return Reply::bytes(
            200,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            docx,
        )
        .header("X-MathType-Baseline-EMU", 0);
    }
    let preferences = crate::insert_preferences();
    let style = mt_style_preset::layout_style_from_sizes(&preferences);
    let (picture, baseline_pt) =
        match crate::write_png_with_baseline(&math, &style, 3.0, [0, 0, 0, 255]) {
            Ok(rendered) => rendered,
            Err(error) => {
                return Reply::text(500, &format!("rendering the preview failed: {error}"));
            }
        };
    let Some((pixel_width, pixel_height)) = png_size(&picture) else {
        return Reply::text(500, "the preview is not a PNG");
    };
    let to_emu = |pixels: u32| ((pixels as f64 / 3.0) * 12700.0).round() as u32;
    let baseline_emu = if form == "display" {
        0
    } else {
        (baseline_pt * 12700.0).round() as u32
    };
    let preview = mt_docx::ImageData {
        bytes: picture,
        extension: "png".to_owned(),
        content_type: "image/png".to_owned(),
        name: "equation.png".to_owned(),
        extent_emu: (to_emu(pixel_width), to_emu(pixel_height)),
        // WPS honours this; Writer drops it and reads the header instead.
        baseline_emu,
    };
    let runs = match document.new_equation_object_runs(
        &math,
        &preferences,
        "Equation.DSMT4",
        Some(&preview),
    ) {
        Ok(runs) => runs,
        Err(error) => {
            return Reply::text(500, &format!("building the object failed: {error}"));
        }
    };
    let tab_run = "<w:r xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:tab/></w:r>";
    let (properties, body) = if form == "display" {
        ("<w:jc w:val=\"center\"/>".to_owned(), runs)
    } else if numbered {
        let side = if form == "numbered-left" {
            mt_numbering::Side::Left
        } else {
            mt_numbering::Side::Right
        };
        let field = mt_numbering::bookmarked_numbering_field_runs_at(
            number_style,
            chapter,
            section,
            equation,
            &bookmark,
            id,
        );
        if form == "numbered-right" {
            (
                mt_numbering::tabs_runs(side),
                format!("{tab_run}{runs}{tab_run}{field}"),
            )
        } else {
            (
                mt_numbering::tabs_runs(side),
                format!("{field}{tab_run}{runs}"),
            )
        }
    } else {
        (String::new(), runs)
    };
    // The blank document has exactly one (empty) paragraph.
    let block = document.blocks().len().saturating_sub(1);
    if !properties.is_empty() {
        let paragraph_properties = format!("<w:pPr>{properties}</w:pPr>");
        if let Err(error) = document.insert_fragment(
            mt_docx::Position::ParagraphPropertiesStart { block },
            &paragraph_properties,
        ) {
            return Reply::text(
                500,
                &format!("placing the paragraph format failed: {error}"),
            );
        }
    }
    if let Err(error) = document.insert_fragment(mt_docx::Position::ParagraphEnd { block }, &body) {
        return Reply::text(500, &format!("placing the object failed: {error}"));
    }
    let docx = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => {
            return Reply::text(500, &format!("writing the snippet failed: {error}"));
        }
    };
    Reply::bytes(
        200,
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        docx,
    )
    .header("X-MathType-Baseline-EMU", baseline_emu)
}

/// The smallest docx `Document::open` accepts: one empty paragraph in the main part, plus the
/// package-level relationships and content types every docx carries. The snippet endpoint
/// grows an equation object in it.
const BLANK_DOCX: &[u8] = include_bytes!("../blank.docx");

/// POST /objectize — the add-in's insert, at the file level so no WPS rewrite ever happens:
/// the equation becomes a real object (MathType's own format by default) with a freshly
/// rendered preview, placed by paragraph number in one of MathType's forms. `para` is the
/// 1-based number of the caret's paragraph as the host counts them; the object goes at that
/// paragraph (inline) or into a new one after it (display and numbered).
#[allow(clippy::too_many_lines)]
pub(crate) fn objectize(request: Request) -> Reply {
    fn bad(message: String) -> Reply {
        Reply::text(400, &message)
    }
    let Some(latex) = request.param("latex") else {
        return bad("?latex= must carry the equation".to_owned());
    };
    let prog_id = request
        .param("progid")
        .unwrap_or_else(|| "Equation.DSMT4".to_owned());
    let form = request.param("form").unwrap_or_else(|| "inline".to_owned());
    let Some(para) = request
        .param("para")
        .and_then(|value| value.parse::<usize>().ok())
    else {
        return bad("?para= must give the 1-based number of the caret's paragraph".to_owned());
    };
    let math = match mt_tex::parse(&latex) {
        Ok(math) => math,
        Err(error) => {
            return bad(format!(
                "the equation does not parse at byte {}: {}",
                error.offset, error.message
            ));
        }
    };

    let document_path = match request.param("path") {
        Some(path) => match read_allowed(&request, &path) {
            Ok(path) => Some(path),
            Err(reply) => return reply,
        },
        None => None,
    };
    let document_bytes: Vec<u8> = match &document_path {
        Some(path) => match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => return bad(format!("cannot read {}: {error}", path.display())),
        },
        None => request.body.clone(),
    };
    let mut document = match open_document(&document_bytes) {
        Ok(document) => document,
        Err(message) => return bad(message),
    };

    // The caret's paragraph, as the host counts paragraphs (tables included, document order).
    let Some((block, _)) = document.paragraphs().nth(para - 1) else {
        return bad(format!("paragraph {para} is not in the document"));
    };

    // A freshly rendered preview, sized in points at the render scale (3 px per point). The
    // object's stream declares the same typesize table, so MathType typesets it the same way.
    let preferences = crate::insert_preferences();
    let style = mt_style_preset::layout_style_from_sizes(&preferences);
    let (picture, baseline_pt) =
        match crate::write_png_with_baseline(&math, &style, 3.0, [0, 0, 0, 255]) {
            Ok(rendered) => rendered,
            Err(error) => {
                return Reply::text(500, &format!("rendering the preview failed: {error}"));
            }
        };
    let (pixel_width, pixel_height) = match png_size(&picture) {
        Some(size) => size,
        None => return Reply::text(500, "the preview is not a PNG"),
    };
    let to_emu = |pixels: u32| ((pixels as f64 / 3.0) * 12700.0).round() as u32;
    // A display equation is centred by its own line, so only an inline or numbered object
    // needs the lowering that puts the formula's baseline on the text baseline.
    let baseline_emu = if form == "display" {
        0
    } else {
        (baseline_pt * 12700.0).round() as u32
    };
    let preview = mt_docx::ImageData {
        bytes: picture,
        extension: "png".to_owned(),
        content_type: "image/png".to_owned(),
        name: "equation.png".to_owned(),
        extent_emu: (to_emu(pixel_width), to_emu(pixel_height)),
        baseline_emu,
    };
    let inserted = document.new_equation_object_runs(&math, &preferences, &prog_id, Some(&preview));
    let runs = match inserted {
        Ok(runs) => runs,
        Err(error) => {
            return Reply::text(500, &format!("building the object failed: {error}"));
        }
    };

    let insert = match form.as_str() {
        "inline" => {
            let position = mt_docx::Position::ParagraphEnd { block };
            (position, runs)
        }
        "display" | "numbered-right" | "numbered-left" => {
            let document_style = mt_numbering::parse_settings(document.document_xml()).0;
            let number_style = request
                .param("style")
                .and_then(|name| mt_numbering::NumberStyle::parse(&name))
                .unwrap_or(document_style);
            let side = if form == "numbered-left" {
                mt_numbering::Side::Left
            } else {
                mt_numbering::Side::Right
            };
            let tab_run = "<w:r xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:tab/></w:r>";
            let (chapter, section, equation) =
                mt_numbering::next_numbers(&document, block, number_style);
            let (bookmark, id) = mt_numbering::unique_bookmark(&document);
            let field = mt_numbering::bookmarked_numbering_field_runs_at(
                number_style,
                chapter,
                section,
                equation,
                &bookmark,
                id,
            );
            // Display: the equation alone, centered. Numbered: tabs carry the equation to the
            // middle of the text area and the number to its side, so the paragraph stays left
            // aligned; the tab before the equation is what WPS honours, `w:jc` is not.
            let (properties, body_runs) = if form == "display" {
                ("<w:jc w:val=\"center\"/>".to_owned(), runs)
            } else if form == "numbered-right" {
                (
                    mt_numbering::tabs_runs(side),
                    format!("{tab_run}{runs}{tab_run}{field}"),
                )
            } else {
                (
                    mt_numbering::tabs_runs(side),
                    format!("{field}{tab_run}{runs}"),
                )
            };
            let paragraph = format!(
                "<w:p xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
                 <w:pPr>{properties}</w:pPr>{body_runs}</w:p>"
            );
            let position = mt_docx::Position::AfterParagraph { block };
            (position, paragraph)
        }
        other => {
            return bad(format!(
                "unknown ?form= {other}: inline, display, numbered-right, numbered-left"
            ));
        }
    };
    if let Err(error) = document.insert_fragment(insert.0, &insert.1) {
        return Reply::text(500, &format!("placing the object failed: {error}"));
    }
    println!("objectize -> {prog_id} {form} after paragraph {para}");

    let bytes = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => {
            return Reply::text(500, &format!("writing the document failed: {error}"));
        }
    };
    if let Some(document_path) = &document_path {
        let out = match request.param("out") {
            Some(out) => match write_allowed(&request, &out) {
                Ok(path) => path,
                Err(reply) => return reply,
            },
            None => document_path.clone(),
        };
        if let Err(error) = std::fs::write(&out, &bytes) {
            return Reply::text(500, &format!("cannot write {}: {error}", out.display()));
        }
        return Reply::json(
            200,
            Json::object()
                .boolean("ok", true)
                .string("path", &out.display().to_string()),
        );
    }
    Reply::json(200, Json::object().string("docx", &base64(&bytes)))
}

/// POST /modify-break — rewrite or delete the chapter/section break governing the caret.
///
/// `para` is the 1-based number of the caret's paragraph as the host counts them; the target
/// is the nearest break at or before it. `chapter` and `section` give the new values and
/// `delete=1` removes the break, so its portion merges into the previous one. Like `/break`,
/// this is a file-level write: `?path=` names the file to read and `?out=` where to write it.
pub(crate) fn modify_break_at(request: Request) -> Reply {
    fn bad(message: String) -> Reply {
        Reply::text(400, &message)
    }
    let Some(para) = request
        .param("para")
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|para| *para >= 1)
    else {
        return bad("?para= must give the 1-based number of the caret's paragraph".to_owned());
    };
    let value = |name: &str| -> Result<Option<usize>, Reply> {
        match request.param(name) {
            None => Ok(None),
            Some(text) => text
                .parse::<usize>()
                .ok()
                .filter(|value| *value >= 1)
                .map(Some)
                .ok_or_else(|| bad(format!("?{name}= must be a whole number of 1 or more"))),
        }
    };
    let chapter = match value("chapter") {
        Ok(value) => value,
        Err(reply) => return reply,
    };
    let section = match value("section") {
        Ok(value) => value,
        Err(reply) => return reply,
    };
    let delete = request
        .param("delete")
        .is_some_and(|value| value == "1" || value.eq_ignore_ascii_case("true"));
    if delete && (chapter.is_some() || section.is_some()) {
        return bad("?delete= cannot be combined with ?chapter= or ?section=".to_owned());
    }
    if !delete && chapter.is_none() && section.is_none() {
        return bad("give ?chapter=, ?section=, or ?delete=1".to_owned());
    }
    let document_path = match request.param("path") {
        Some(path) => match read_allowed(&request, &path) {
            Ok(path) => Some(path),
            Err(reply) => return reply,
        },
        None => None,
    };
    let document_bytes: Vec<u8> = match &document_path {
        Some(path) => match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => return bad(format!("cannot read {}: {error}", path.display())),
        },
        None => request.body.clone(),
    };
    let mut document = match open_document(&document_bytes) {
        Ok(document) => document,
        Err(message) => return bad(message),
    };
    let Some((block, _)) = document.paragraphs().nth(para - 1) else {
        return bad(format!("paragraph {para} is not in the document"));
    };
    let Some(target) = mt_numbering::nearest_break(&document, block) else {
        return bad(format!(
            "no chapter or section break precedes paragraph {para}"
        ));
    };
    let result = if delete {
        mt_numbering::delete_break(&mut document, target.number)
    } else {
        mt_numbering::modify_break(&mut document, target.number, chapter, section)
    };
    let changed = match result {
        Ok(changed) => changed,
        Err(error) => return bad(format!("changing the break failed: {error}")),
    };
    println!(
        "modify-break -> delete={delete} break {} after paragraph {para}",
        changed.number
    );
    let bytes = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => {
            return Reply::text(500, &format!("writing the document failed: {error}"));
        }
    };
    if let Some(document_path) = &document_path {
        let out = match request.param("out") {
            Some(out) => match write_allowed(&request, &out) {
                Ok(path) => path,
                Err(reply) => return reply,
            },
            None => document_path.clone(),
        };
        if let Err(error) = std::fs::write(&out, &bytes) {
            return Reply::text(500, &format!("cannot write {}: {error}", out.display()));
        }
        let mut json = Json::object()
            .boolean("ok", true)
            .number("at", changed.number);
        if !delete {
            if let Some(chapter) = changed.chapter {
                json = json.number("chapter", chapter);
            }
            if let Some(section) = changed.section {
                json = json.number("section", section);
            }
        }
        return Reply::json(200, json);
    }
    Reply::json(200, Json::object().string("docx", &base64(&bytes)))
}

/// POST /break — the add-in's chapter and section reset, at the file level like /objectize.
///
/// The host cannot keep a paragraph it inserted once the add-in closes the document for the
/// next bridge write, so the reset paragraph is written straight into the file: a hidden
/// paragraph of reset fields after the caret's paragraph, numbered by the resets already in
/// the document. `para` is the 1-based number of the caret's paragraph as the host counts them.
pub(crate) fn break_at(request: Request) -> Reply {
    fn bad(message: String) -> Reply {
        Reply::text(400, &message)
    }
    let kind = match request.param("kind").as_deref() {
        Some("chapter") => mt_numbering::BreakKind::Chapter,
        Some("section") => mt_numbering::BreakKind::Section,
        other => {
            return bad(format!("?kind= must be chapter or section, not {other:?}"));
        }
    };
    let Some(para) = request
        .param("para")
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|para| *para >= 1)
    else {
        return bad("?para= must give the 1-based number of the caret's paragraph".to_owned());
    };
    let document_path = match request.param("path") {
        Some(path) => match read_allowed(&request, &path) {
            Ok(path) => Some(path),
            Err(reply) => return reply,
        },
        None => None,
    };
    let document_bytes: Vec<u8> = match &document_path {
        Some(path) => match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => return bad(format!("cannot read {}: {error}", path.display())),
        },
        None => request.body.clone(),
    };
    let mut document = match open_document(&document_bytes) {
        Ok(document) => document,
        Err(message) => return bad(message),
    };
    let Some((block, _)) = document.paragraphs().nth(para - 1) else {
        return bad(format!("paragraph {para} is not in the document"));
    };
    let index = match mt_numbering::insert_break_after(&mut document, kind, block) {
        Ok(index) => index,
        Err(error) => return Reply::text(500, &format!("placing the break failed: {error}")),
    };
    println!("break -> {} {index} after paragraph {para}", kind.as_str());

    let bytes = match document.into_bytes() {
        Ok(bytes) => bytes,
        Err(error) => {
            return Reply::text(500, &format!("writing the document failed: {error}"));
        }
    };
    if let Some(document_path) = &document_path {
        let out = match request.param("out") {
            Some(out) => match write_allowed(&request, &out) {
                Ok(path) => path,
                Err(reply) => return reply,
            },
            None => document_path.clone(),
        };
        if let Err(error) = std::fs::write(&out, &bytes) {
            return Reply::text(500, &format!("cannot write {}: {error}", out.display()));
        }
        return Reply::json(
            200,
            Json::object().boolean("ok", true).number("index", index),
        );
    }
    Reply::json(200, Json::object().string("docx", &base64(&bytes)))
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

/// The OLE equation objects whose ProgID starts with one of `filters`, in document order.
fn matching_equations(document: &mt_docx::Document, filters: &[String]) -> Vec<mt_docx::Equation> {
    document
        .equations()
        .into_iter()
        .filter(|equation| match &equation.kind {
            mt_docx::EquationKind::Ole { prog_id, .. } => prog_id
                .as_deref()
                .is_some_and(|id| filters.iter().any(|filter| id.starts_with(filter.as_str()))),
            _ => false,
        })
        .collect()
}

/// Whether an object part holds an equation stream. A part that is a compound file without the
/// stream is not a formula object; an unreadable or corrupt part is kept so the core reports it.
fn part_holds_an_equation(document: &mt_docx::Document, part: &str) -> bool {
    match document.part(part) {
        Some(Ok(contents)) => match mt_mtef::read_from_ole(&contents) {
            Ok(Some(_)) => true,
            Ok(None) | Err(mt_mtef::MtefError::NoEquationStream) => false,
            Err(_) => true,
        },
        _ => true,
    }
}

/// The `index`-th OLE equation object whose ProgID starts with one of `filters`.
fn equation_object(
    document: &mt_docx::Document,
    index: usize,
    filters: &[String],
) -> Result<mt_docx::Equation, String> {
    matching_equations(document, filters)
        .into_iter()
        .nth(index.saturating_sub(1))
        .ok_or_else(|| format!("no equation object {index} in the document"))
}

/// The data parts of the `indices`-th OLE equation objects whose ProgID starts with one of
/// `filters`, in the order the indices list them.
///
/// The ordinal space is the one `/equation` uses, so a host that counted the objects it has
/// selected from its own object model names the same objects here. A selected object without a
/// data part cannot be rewritten and is an error rather than a silent skip.
fn selected_equation_parts(
    bytes: &[u8],
    indices: &[usize],
    filters: &[String],
    expected: Option<usize>,
) -> Result<(Vec<String>, usize), String> {
    let document = open_document(bytes)?;
    let equations = matching_equations(&document, filters);
    if let Some(expected) = expected {
        if equations.len() != expected {
            return Err(t!(
                Text::BridgeCountMismatch,
                expected = expected,
                found = equations.len()
            ));
        }
    }
    let mut parts = Vec::new();
    let mut skipped = 0;
    for &index in indices {
        let equation = index
            .checked_sub(1)
            .and_then(|position| equations.get(position))
            .ok_or_else(|| format!("no equation object {index} in the document"))?;
        let mt_docx::EquationKind::Ole { part, .. } = &equation.kind else {
            unreachable!("the filter keeps OLE objects only")
        };
        let part = part
            .clone()
            .ok_or_else(|| format!("formula object {index} has no data part"))?;
        if part_holds_an_equation(&document, &part) {
            parts.push(part);
        } else {
            skipped += 1;
        }
    }
    Ok((parts, skipped))
}

/// Read the equation stored in the `index`-th object of the document bytes whose ProgID
/// starts with one of `filters`.
fn read_equation_object(
    bytes: &[u8],
    index: usize,
    filters: &[String],
) -> Result<mt_core::Math, String> {
    let document = open_document(bytes)?;
    equation_object(&document, index, filters)?
        .math
        .ok_or_else(|| format!("equation object {index} has no readable tree"))
}

/// Read the equation stored in the `index`-th object and the preferences its stream declares.
///
/// The tree alone is not enough for a clipboard copy that is later used as a formatting
/// baseline: the recipient needs the source object's typesizes, spacing and styles as well.
/// A stream that cannot be read or declares no preferences gives `None`, and the caller falls
/// back to the factory table.
fn read_equation_object_with_preferences(
    bytes: &[u8],
    index: usize,
    filters: &[String],
) -> Result<(mt_core::Math, Option<mt_mtef::Preferences>), String> {
    let document = open_document(bytes)?;
    let equation = equation_object(&document, index, filters)?;
    let preferences = match &equation.kind {
        mt_docx::EquationKind::Ole {
            part: Some(part), ..
        } => document
            .part(part)
            .and_then(Result::ok)
            .and_then(|contents| mt_mtef::read_from_ole(&contents).ok().flatten())
            .and_then(|stream| mt_mtef::read(&stream).ok())
            .and_then(crate::declared_preferences),
        _ => None,
    };
    let math = equation
        .math
        .ok_or_else(|| format!("equation object {index} has no readable tree"))?;
    Ok((math, preferences))
}

/// POST /equation?index=N[&progid=Prefix,...], body a .docx container: the LaTeX of one
/// equation object, read without touching the clipboard or changing the document. The add-in
/// uses it to feed "转为 LaTeX" and "导出 PNG" from the object a user selected.
pub(crate) fn equation(request: Request) -> Reply {
    let index = match request.equation_index() {
        Ok(index) => index,
        Err(message) => return Reply::text(400, &message),
    };
    match read_equation_object(&request.body, index, &request.equation_filters()) {
        Ok(math) => Reply::json(
            200,
            Json::object().string("latex", &mt_tex::to_latex(&math).value),
        ),
        Err(message) => Reply::text(400, &message),
    }
}

/// POST /clipboard/write — put one equation on the system clipboard in all four formats
/// (MTEF, HTML with MathML and OMML, LaTeX text, PNG). The equation comes from the request
/// body as LaTeX, or from `?path=&index=` straight out of a document's equation object.
pub(crate) fn clipboard_write(request: Request) -> Reply {
    fn bad(message: String) -> Reply {
        Reply::text(400, &message)
    }
    let (math, preferences) = if request.param("path").is_some() {
        let (path, index, filters) = match request.equation_location() {
            Ok(location) => location,
            Err(message) => return bad(message),
        };
        let path = match read_allowed(&request, &path) {
            Ok(path) => path,
            Err(reply) => return reply,
        };
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => return bad(format!("cannot read {}: {error}", path.display())),
        };
        match read_equation_object_with_preferences(&bytes, index, &filters) {
            Ok(equation) => equation,
            Err(message) => return bad(message),
        }
    } else {
        let latex = String::from_utf8_lossy(&request.body).trim().to_owned();
        if latex.is_empty() {
            return bad("the body must carry LaTeX, or give ?path=&index=".to_owned());
        }
        match mt_tex::parse(&latex) {
            Ok(math) => (math, None),
            Err(error) => {
                return bad(format!(
                    "the equation does not parse at byte {}: {}",
                    error.offset, error.message
                ));
            }
        }
    };
    let preferences = preferences.unwrap_or_else(mt_mtef::default_preferences);
    match crate::clipboard::copy(
        &math,
        &preferences,
        crate::settings::ClipboardTargets::all(),
    ) {
        Ok(()) => {
            let latex = mt_tex::to_latex(&math).value;
            Reply::json(
                200,
                Json::object().boolean("ok", true).string("latex", &latex),
            )
        }
        Err(message) => Reply::text(500, &message),
    }
}

/// POST /compose?seed=<latex> — open the editor on a fresh equation and return its LaTeX.
///
/// This is what the add-in's insert commands (inline, display, numbered) are built on: the
/// request blocks for the whole editing session and answers `{"latex": "..."}`.
pub(crate) fn compose(request: Request) -> Reply {
    let seed = request.param("seed").unwrap_or_default();
    let session = request
        .param("token")
        .map(|token| sessions::register_session(&token));
    let mut revision = 0_u64;
    let mut applied: Option<String> = None;
    let outcome = match &session {
        Some(session) => {
            let mut on_save = |latex: &str| -> Result<(), String> {
                revision += 1;
                applied = Some(latex.to_owned());
                sessions::publish_save(session, revision, latex.as_bytes());
                println!("compose -> saved revision {revision}");
                Ok(())
            };
            sessions::edit_equation_session_watched("compose", &seed, Some(&mut on_save))
        }
        None => sessions::edit_equation_session("compose", &seed),
    };
    let edited = match outcome {
        Ok(Some(edited)) => edited,
        Ok(None) => {
            if let Some(session) = &session {
                sessions::finish_session(session, true, None);
            }
            println!("compose -> cancelled");
            return Reply::json(
                200,
                Json::object()
                    .string("latex", "")
                    .boolean("cancelled", true)
                    .number("revision", revision),
            );
        }
        Err(reply) => {
            if let Some(session) = &session {
                let message = String::from_utf8_lossy(&reply.body).into_owned();
                sessions::finish_session(session, false, Some(message));
            }
            return reply;
        }
    };
    if edited.trim().is_empty() {
        if let Some(session) = &session {
            sessions::finish_session(session, false, Some(t!(Text::BridgeNoEquation).to_owned()));
        }
        return Reply::text(400, t!(Text::BridgeNoEquation));
    }
    let latex = match mt_tex::parse(&edited) {
        Ok(math) => mt_tex::to_latex(&math).value,
        Err(error) => {
            let message = format!(
                "the composed equation does not parse at byte {}: {}",
                error.offset, error.message
            );
            if let Some(session) = &session {
                sessions::finish_session(session, false, Some(message.clone()));
            }
            return Reply::text(400, &message);
        }
    };
    // A save the live poll did not see (the editor saved and closed at once) is published
    // here so a poller can still fetch it.
    if applied.as_deref() != Some(edited.as_str()) {
        revision += 1;
        if let Some(session) = &session {
            sessions::publish_save(session, revision, edited.as_bytes());
        }
    }
    if let Some(session) = &session {
        sessions::finish_session(session, false, None);
    }
    println!("compose -> {} bytes of LaTeX", latex.len());
    Reply::json(
        200,
        Json::object()
            .string("latex", &latex)
            .number("revision", revision),
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::paths::PathPolicy;
    use crate::serve::route;
    use std::sync::{Arc, LazyLock};
    #[cfg(unix)]
    use std::time::Duration;

    /// The policy the handler tests run under: the real home directory and the real bridge
    /// staging directory, the same roots a served bridge uses.
    fn test_policy() -> Arc<PathPolicy> {
        static POLICY: LazyLock<Arc<PathPolicy>> = LazyLock::new(|| {
            let staging = std::env::temp_dir().join(crate::serve::paths::STAGING_DIRECTORY);
            std::fs::create_dir_all(&staging).expect("the test staging directory");
            Arc::new(PathPolicy::new(None, staging))
        });
        Arc::clone(&POLICY)
    }

    /// A file inside the bridge staging directory, the only temporary root handlers accept.
    fn staging_file(tag: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(crate::serve::paths::STAGING_DIRECTORY);
        std::fs::create_dir_all(&directory).expect("the staging directory");
        directory.join(format!("mathtype-rs-{tag}-{}.docx", std::process::id()))
    }

    /// Route one request the way the connection handler would: method, path, handler.
    fn call(method: &str, target: &str, body: &[u8]) -> Reply {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        route(
            method,
            path,
            Request::parse(query, body.to_vec(), test_policy()),
        )
    }

    /// The reply body as text, for the endpoints that answer a message or JSON.
    fn text(reply: &Reply) -> String {
        String::from_utf8_lossy(&reply.body).into_owned()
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
    fn clipboard_write_path_reaches_the_handler() {
        // An empty body stops short of the clipboard itself; reaching the handler's own
        // 400 proves the route, not a 404 from the unknown-path branch.
        let reply = call("POST", "/clipboard/write", b"");
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert_eq!(
            text(&reply),
            "the body must carry LaTeX, or give ?path=&index="
        );
    }

    #[test]
    fn registering_a_docx_makes_it_an_allowed_path() {
        let path = staging_file("register");
        std::fs::write(&path, marker_docx("plain text")).expect("stage the document");
        let reply = call(
            "POST",
            &format!("/document/register?path={}", path.display()),
            b"",
        );
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert!(text(&reply).contains("\"ok\":true"), "{}", text(&reply));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn registering_a_non_docx_or_missing_file_is_rejected() {
        let path = staging_file("register-text").with_extension("txt");
        std::fs::write(&path, b"text").expect("stage the text file");
        let reply = call(
            "POST",
            &format!("/document/register?path={}", path.display()),
            b"",
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("docx"), "{}", text(&reply));
        let missing = staging_file("register-missing");
        let reply = call(
            "POST",
            &format!("/document/register?path={}", missing.display()),
            b"",
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_path_outside_the_allowed_roots_is_forbidden() {
        let directory = std::env::temp_dir().join(format!(
            "mathtype-rs-handlers-outside-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("the outside directory");
        let path = directory.join("document.docx");
        std::fs::write(&path, marker_docx("plain text")).expect("stage the document");
        let reply = call(
            "POST",
            &format!("/break?kind=chapter&para=1&path={}", path.display()),
            b"",
        );
        assert_eq!(reply.status, 403, "{}", text(&reply));
        assert!(
            text(&reply).contains("outside the allowed directories"),
            "{}",
            text(&reply)
        );
        let reply = call(
            "POST",
            &format!("/objectize?para=1&latex=x&path={}", path.display()),
            b"",
        );
        assert_eq!(reply.status, 403, "{}", text(&reply));
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn format_equations_accepts_only_builtin_presets() {
        let path = staging_file("preset-file").with_extension("ini");
        std::fs::write(&path, "[meta]\nname = 测试\n[sizes]\nfull = 10\n")
            .expect("stage the preset");
        let reply = call(
            "POST",
            &format!("/format-equations?preset={}", path.display()),
            &ole_docx(),
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(
            text(&reply).contains("unknown ?preset="),
            "{}",
            text(&reply)
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn out_of_range_size_is_rejected() {
        // The same expression at the default size succeeds, so the 400 is about `size` alone.
        let ok = call("POST", "/svg?latex=x", b"");
        assert_eq!(ok.status, 200, "{}", text(&ok));
        let reply = call("POST", "/svg?latex=x&size=9999999", b"");
        assert_eq!(reply.status, 400, "{}", text(&reply));
    }

    #[test]
    fn out_of_range_scale_is_rejected() {
        let reply = call("POST", "/convert?from=latex&to=png&scale=1000000", b"x");
        assert_eq!(reply.status, 400, "{}", text(&reply));
    }

    #[test]
    fn convert_answers_emf_as_a_binary_metafile() {
        let reply = call("POST", "/convert?from=latex&to=emf", b"x^2");
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert_eq!(reply.content_type, "application/octet-stream");
        assert_eq!(
            &reply.body[..4],
            &1u32.to_le_bytes(),
            "the file opens with an EMR_HEADER record"
        );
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
            omath = mt_omml::write(&math).value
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
        let reply = call("POST", "/export-html", &tiny_docx());
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let page = text(&reply);
        assert!(page.contains("<!DOCTYPE html>"), "{page}");
        assert!(page.contains("<math"), "{page}");
        assert!(page.contains("<p>a"), "{page}");
    }

    #[test]
    fn batch_report_returns_the_json_report() {
        let reply = call("POST", "/batch?to=latex&mode=report", &tiny_docx());
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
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
        let reply = call("POST", "/batch?to=latex&mode=replace", &tiny_docx());
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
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
    fn format_equations_rewrites_the_objects_and_returns_the_container() {
        let reply = call("POST", "/format-equations?preset=compact", &ole_docx());
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
        assert!(json.contains("\"total\":1"), "{json}");
        assert!(json.contains("\"succeeded\":1"), "{json}");
        let document = mt_docx::Document::open(&base64_decode(&json_field(&json, "docx")))
            .expect("the returned container opens");
        let part = document
            .part("word/embeddings/oleObject1.bin")
            .expect("the object part")
            .expect("readable");
        let stream = mt_mtef::read_from_ole(&part)
            .expect("readable")
            .expect("a compound file");
        let parsed = mt_mtef::read(&stream).expect("a parseable stream");
        let preset = crate::format_equations::load_preset("compact").expect("the compact preset");
        assert_eq!(
            parsed.header.preferences,
            mt_style_preset::to_preferences(&preset)
        );
        // The preview picture is not part of the reset.
        assert_eq!(
            document
                .part("word/media/image1.png")
                .expect("the preview part")
                .expect("readable"),
            b"not a picture yet"
        );
    }

    #[test]
    fn format_equations_rejects_an_unknown_preset() {
        let reply = call(
            "POST",
            "/format-equations?preset=no-such-preset",
            &ole_docx(),
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("no-such-preset"), "{}", text(&reply));
    }

    #[test]
    fn format_equations_without_objects_reports_zero_and_no_docx() {
        let reply = call("POST", "/format-equations?preset=compact", &tiny_docx());
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
        assert!(json.contains("\"total\":0"), "{json}");
        assert!(!json.contains("\"docx\""), "{json}");
    }

    #[test]
    fn format_equations_selection_uses_the_equation_ordinal_space() {
        let reply = call(
            "POST",
            "/format-equations?preset=compact&only=1&count=1&progid=MathTypeRs",
            &ole_docx(),
        );
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
        assert!(json.contains("\"total\":1"), "{json}");
        assert!(json.contains("\"succeeded\":1"), "{json}");

        let reply = call(
            "POST",
            "/format-equations?preset=compact&only=2&progid=MathTypeRs",
            &ole_docx(),
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("object 2"), "{}", text(&reply));
    }

    #[test]
    fn format_equations_selection_count_must_match_the_document() {
        let reply = call(
            "POST",
            "/format-equations?preset=compact&only=1&count=2&progid=MathTypeRs",
            &ole_docx(),
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("不一致"), "{}", text(&reply));

        let reply = call(
            "POST",
            "/format-equations?preset=compact&only=1&count=1&progid=MathTypeRs",
            &ole_docx(),
        );
        assert_eq!(reply.status, 200, "{}", text(&reply));
    }

    #[test]
    fn format_equations_selection_skips_objects_without_an_equation_stream() {
        let bytes = ole_docx_with(&compound_without_equation());
        let reply = call(
            "POST",
            "/format-equations?preset=compact&only=1&count=1&progid=MathTypeRs",
            &bytes,
        );
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
        assert!(json.contains("\"total\":0"), "{json}");
        assert!(json.contains("\"skipped\":1"), "{json}");
        assert!(!json.contains("\"docx\""), "{json}");
    }

    #[test]
    fn format_equations_parts_selects_the_named_object() {
        let reply = call(
            "POST",
            "/format-equations?preset=compact&parts=word%2Fembeddings%2FoleObject1.bin",
            &ole_docx(),
        );
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
        assert!(json.contains("\"total\":1"), "{json}");
        assert!(json.contains("\"succeeded\":1"), "{json}");
        assert!(json.contains("\"docx\""), "{json}");

        let reply = call(
            "POST",
            "/format-equations?preset=compact&parts=word%2Fembeddings%2FoleObject9.bin",
            &ole_docx(),
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(
            text(&reply).contains("not a format target"),
            "{}",
            text(&reply)
        );
    }

    #[test]
    fn format_equations_parts_cannot_be_combined_with_only_or_count() {
        let reply = call(
            "POST",
            "/format-equations?preset=compact&parts=word%2Fembeddings%2FoleObject1.bin&only=1",
            &ole_docx(),
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("?parts="), "{}", text(&reply));

        let reply = call(
            "POST",
            "/format-equations?preset=compact&parts=word%2Fembeddings%2FoleObject1.bin&count=1",
            &ole_docx(),
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("?count="), "{}", text(&reply));
    }

    #[test]
    fn format_equations_requires_exactly_one_baseline() {
        let reply = call("POST", "/format-equations", &ole_docx());
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("?preset="), "{}", text(&reply));

        let reply = call(
            "POST",
            "/format-equations?preset=compact&from=clipboard",
            &ole_docx(),
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));

        let reply = call("POST", "/format-equations?from=no-such-source", &ole_docx());
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("no-such-source"), "{}", text(&reply));
    }

    #[test]
    fn format_equations_rejects_a_malformed_selection() {
        let reply = call(
            "POST",
            "/format-equations?preset=compact&only=0",
            &ole_docx(),
        );
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("?only="), "{}", text(&reply));
    }

    #[test]
    fn a_document_object_copy_keeps_the_preferences_its_stream_declares() {
        let preset = crate::format_equations::load_preset("compact").expect("the compact preset");
        let preferences = mt_style_preset::to_preferences(&preset);
        let math = mt_tex::parse("x^2").expect("the test equation parses");
        let stream = mt_mtef::write_with_preferences(&math, &preferences).value;
        let bin = mt_mtef::ole::create_ole(&stream).expect("the compound file is written");
        let bytes = ole_docx_with(&bin);
        let filters = vec!["MathTypeRs".to_owned()];
        let (_, declared) =
            read_equation_object_with_preferences(&bytes, 1, &filters).expect("the object reads");
        assert_eq!(declared, Some(preferences));
    }

    #[test]
    fn number_returns_a_numbered_docx() {
        let reply = call("POST", "/number?style=chapter&side=right", &tiny_docx());
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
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
        let reply = call("POST", "/number?style=roman", b"");
        assert_eq!(reply.status, 400);
    }

    #[test]
    fn crossref_returns_a_referencing_docx() {
        // Number first, so the cross-reference has a target.
        let numbered_reply = call("POST", "/number", &tiny_docx());
        let json = text(&numbered_reply);
        let numbered = base64_decode(
            json.rsplit_once("\"docx\":\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap(),
        );

        let reply = call("POST", "/crossref?to=1", &numbered);
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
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
        let numbered_reply = call(
            "POST",
            "/number",
            &tiny_docx_with("<w:p><w:r><w:t>tail</w:t></w:r></w:p>"),
        );
        let json = text(&numbered_reply);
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

        let reply = call("POST", "/crossref?to=latest&at=2", &numbered);
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        let json = text(&reply);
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
        let reply = call("POST", "/crossref?at=99", &tiny_docx());
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("paragraph 99"), "{}", text(&reply));
    }

    #[test]
    fn equation_reads_an_object_by_index() {
        let bytes = ole_docx();
        let reply = call("POST", "/equation?index=1", &bytes);
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        assert!(
            text(&reply).contains("\"latex\":\"\\\\frac{a+b}{c}\""),
            "{}",
            text(&reply)
        );
        let missing = call("POST", "/equation?index=2", &bytes);
        assert_eq!(missing.status, 400, "{}", text(&missing));
    }

    #[test]
    fn crossref_without_a_target_is_refused() {
        let reply = call("POST", "/crossref", b"");
        assert_eq!(reply.status, 400);
    }

    #[test]
    fn batch_rejects_an_unknown_format() {
        let reply = call("POST", "/batch?to=nope", b"");
        assert_eq!(reply.status, 400);
    }

    /// POST /object?latex=... answers a MathType object: the compound file as base64, the PNG
    /// replacement as base64, and the pixel size a host needs to place it. This is what the
    /// LibreOffice add-in inserts (ADR 0005).
    #[test]
    fn object_answers_a_mathtype_compound_file_with_its_replacement() {
        let reply = call("POST", "/object?latex=%5Cfrac%7Ba%7D%7Bb%7D", b"");
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
        let ole = base64_decode(&json_field(&json, "ole"));
        let png = base64_decode(&json_field(&json, "png"));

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
        assert!(json.contains(&format!("\"width\":{width}")), "{json}");
        assert!(json.contains(&format!("\"height\":{height}")), "{json}");

        // The replacement carries the renderer's uniform padding (0.3 em per side), so a
        // fraction lands near square rather than clearly wide; a swapped or mis-scaled one
        // would be tall and narrow. Compare against a single letter, which must be the
        // shortest and narrowest thing the same settings produce.
        assert!(
            width >= height / 2,
            "fraction replacement is {width}x{height}"
        );
    }

    /// The preview a host inserts is the equation typeset at the body size, 12 points: a
    /// fraction comes out at the pixel size a 12 point layout gives, not the 18 point one.
    #[test]
    fn object_preview_is_typeset_at_twelve_points() {
        let twelve = mt_style_preset::layout_style_from_sizes(&mt_mtef::default_preferences());
        let math = mt_tex::parse("\\frac{a}{b}").expect("parses");
        let expected =
            crate::write_math_with_style(&math, crate::Format::Png, &twelve, 3.0, [0, 0, 0, 255])
                .expect("renders");
        let expected_size = png_size(&expected).expect("a PNG size");

        let reply = call("POST", "/object?latex=%5Cfrac%7Ba%7D%7Bb%7D", b"");
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
        let ole = base64_decode(&json_field(&json, "ole"));
        let stream = mt_mtef::read_from_ole(&ole)
            .expect("the compound file opens")
            .expect("the compound file carries a stream");
        let parsed = mt_mtef::read(&stream).expect("the stream reads");
        assert_eq!(
            parsed.header.preferences.sizes[0].value, "12",
            "the object's stream declares the size the preview is drawn at"
        );
        let png = base64_decode(&json_field(&json, "png"));
        assert_eq!(
            png_size(&png),
            Some(expected_size),
            "the preview is laid out at 12 points, not 18"
        );
    }

    /// Every object the bridge embeds declares the 12 point typesize table in its stream, so
    /// MathType reopening it typesets the equation at the size the preview shows.
    #[test]
    fn embedded_objects_declare_twelve_point_streams() {
        fn full_size(document: &mt_docx::Document) -> String {
            let equations = document.equations();
            let [equation, ..] = equations.as_slice() else {
                panic!("the document holds one equation")
            };
            let mt_docx::EquationKind::Ole {
                part: Some(part), ..
            } = &equation.kind
            else {
                panic!("the equation is an object")
            };
            let compound = document
                .part(part)
                .expect("the data part is in the package")
                .expect("the data part reads");
            let stream = mt_mtef::read_from_ole(&compound)
                .expect("the compound file opens")
                .expect("the compound file carries a stream");
            let parsed = mt_mtef::read(&stream).expect("the stream reads");
            parsed
                .header
                .preferences
                .sizes
                .first()
                .expect("the stream declares a full size")
                .value
                .clone()
        }

        let snippet = call("POST", "/snippet?latex=%5Cfrac%7Ba%7D%7Bb%7D", b"");
        assert_eq!(snippet.status, 200, "{}", text(&snippet));
        let document = mt_docx::Document::open(&snippet.body).expect("the snippet opens");
        assert_eq!(full_size(&document), "12", "the snippet's object");

        let reply = call(
            "POST",
            "/objectize?para=1&form=inline&latex=x%2B1",
            &marker_docx("plain text"),
        );
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let json = text(&reply);
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .expect("a docx field")
            .1
            .split('"')
            .next()
            .expect("the value ends");
        let document =
            mt_docx::Document::open(&base64_decode(encoded)).expect("the document opens");
        assert_eq!(full_size(&document), "12", "the objectize object");
    }

    #[test]
    fn object_rejects_a_latex_that_does_not_parse() {
        let reply = call("POST", "/object?latex=%5Cfrac%7B", b"");
        assert_eq!(reply.status, 400, "{}", text(&reply));
    }

    #[test]
    fn object_rejects_a_request_without_latex() {
        let reply = call("POST", "/object", b"");
        assert_eq!(reply.status, 400);
    }

    /// POST /snippet?latex=... answers a one-paragraph docx holding the equation as an
    /// embedded `Equation.DSMT4` object. LibreOffice refuses unknown-CLSID objects through
    /// the UNO creator but places them fine through its own docx importer, so the add-in
    /// inserts this snippet with `insertDocumentFromURL` (ADR 0005).
    #[test]
    fn snippet_answers_a_docx_with_one_embedded_equation() {
        let reply = call("POST", "/snippet?latex=%5Cfrac%7Ba%7D%7Bb%7D", b"");
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let docx = &reply.body;
        assert_eq!(&docx[..2], b"PK", "a zip container");

        let document = mt_docx::Document::open(docx).expect("the snippet opens as docx");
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
    fn snippet_native_answers_a_docx_with_inline_omml() {
        let reply = call("POST", "/snippet?latex=%5Cfrac%7Ba%7D%7Bb%7D&native=1", b"");
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let document = mt_docx::Document::open(&reply.body).expect("the snippet opens as docx");
        let xml = document.document_xml();
        assert!(xml.contains("<m:oMath "), "{xml}");
        assert!(!xml.contains("<m:oMathPara"), "{xml}");
        assert!(!xml.contains("<w:object"), "{xml}");
        assert!(!xml.contains("Equation.DSMT4"), "{xml}");
        assert!(xml.contains("<m:f>"), "the fraction is written: {xml}");
        assert_eq!(reply.find_header("X-MathType-Baseline-EMU"), Some("0"));
    }

    #[test]
    fn snippet_native_rejects_a_non_inline_form() {
        let reply = call("POST", "/snippet?latex=x&form=display&native=1", b"");
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("form=inline"), "{}", text(&reply));
    }

    #[test]
    fn snippet_numbered_right_carries_a_bookmark_a_field_and_tab_stops() {
        let reply = call(
            "POST",
            "/snippet?latex=x&form=numbered-right&bookmark=ZEqnNum123456&id=123456",
            b"",
        );
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let document = mt_docx::Document::open(&reply.body).expect("the snippet opens");
        let xml = document.document_xml();
        assert!(xml.contains("ZEqnNum123456"), "{xml}");
        assert!(xml.contains("SEQ MTEqn"), "{xml}");
        assert!(
            xml.contains("<w:tab w:val=\"center\" w:pos=\"4148\"/>"),
            "{xml}"
        );
        assert!(
            xml.contains("<w:tab w:val=\"right\" w:pos=\"8296\"/>"),
            "{xml}"
        );
        assert!(
            xml.matches("<w:tab/>").count() >= 2,
            "the equation and the number each follow a tab: {xml}"
        );
    }

    #[test]
    fn snippet_numbered_reads_the_document_style_and_next_number() {
        // A document numbered by chapter carries its numbering settings. The snippet for
        // an insertion at its first paragraph must use those settings and continue the
        // sequence instead of falling back to a plain number.
        let numbered = call("POST", "/number?style=chapter&side=right", &tiny_docx());
        assert_eq!(numbered.status, 200, "{}", text(&numbered));
        let json = text(&numbered);
        let document_bytes = base64_decode(
            json.rsplit_once("\"docx\":\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap(),
        );
        let path = staging_file("snippet-numbered");
        std::fs::write(&path, &document_bytes).expect("stage the numbered document");
        let reply = call(
            "POST",
            &format!(
                "/snippet?latex=x&form=numbered-right&bookmark=ZEqnNum123456&id=123456&path={}&para=1",
                path.display()
            ),
            b"",
        );
        let _ = std::fs::remove_file(&path);
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let document = mt_docx::Document::open(&reply.body).expect("the snippet opens");
        let xml = document.document_xml();
        assert!(
            xml.contains("SEQ MTChap"),
            "the chapter style is read: {xml}"
        );
        assert!(xml.contains("SEQ MTEqn"), "{xml}");
    }

    #[test]
    fn snippet_rejects_a_latex_that_does_not_parse() {
        let reply = call("POST", "/snippet?latex=%5Cfrac%7B", b"");
        assert_eq!(reply.status, 400, "{}", text(&reply));
    }

    /// The header that tells the add-in how far the picture's bottom edge sits below the
    /// equation's baseline, in EMU: the lowering an inline object needs in Writer, where the
    /// importer ignores `w:position` on an object run and the add-in places the object itself.
    fn baseline_emu(reply: &Reply) -> u32 {
        reply
            .find_header("X-MathType-Baseline-EMU")
            .expect("the reply carries the baseline header")
            .parse()
            .expect("the baseline is a number")
    }

    /// An inline snippet carries the baseline of its own preview: a fraction reaches further
    /// below the baseline than a plain `x`, so the two answers differ and neither is zero.
    #[test]
    fn snippet_reports_the_preview_baseline_for_an_inline_insert() {
        let plain = call("POST", "/snippet?latex=x", b"");
        let fraction = call("POST", "/snippet?latex=%5Cfrac%7Ba%7D%7Bb%7D", b"");
        let plain_baseline = baseline_emu(&plain);
        let fraction_baseline = baseline_emu(&fraction);
        assert!(
            plain_baseline > 0,
            "the preview has padding below the baseline"
        );
        assert!(
            fraction_baseline > plain_baseline * 2,
            "a fraction's denominator reaches further down: {fraction_baseline} vs {plain_baseline}"
        );
    }

    /// A display snippet is centred by its box, so it carries no lowering: the header is 0.
    #[test]
    fn snippet_reports_zero_baseline_for_a_display_insert() {
        let reply = call(
            "POST",
            "/snippet?latex=%5Cfrac%7Ba%7D%7Bb%7D&form=display",
            b"",
        );
        assert_eq!(baseline_emu(&reply), 0, "{}", text(&reply));
    }

    /// The baseline is the picture's distance in points times 12700, rounded: the preview is
    /// laid out at 12 pt, so a formula whose depth is a known fraction of that size reports a
    /// predictable header. `x` at 12 pt with 0.3 em padding: the padding alone is 3.6 pt.
    #[test]
    fn snippet_baseline_is_the_preview_baseline_in_emu() {
        let reply = call("POST", "/snippet?latex=x", b"");
        let baseline_emu = baseline_emu(&reply);
        // 12 pt full size, padding 0.3 em = 3.6 pt below the ink; x's depth is near zero, so
        // the header sits just above 3.6 pt (45720 EMU) and well below 6 pt.
        assert!(
            baseline_emu > 45_720 && baseline_emu < 76_200,
            "x's baseline should be padding-dominated: {baseline_emu}"
        );
    }

    /// POST /equation-of answers the LaTeX of a MathType object's compound file, the
    /// read side of the LibreOffice add-in's edit command (ADR 0005): the package entry
    /// `Obj100` is exactly these bytes.
    #[test]
    fn equation_of_reads_the_latex_out_of_a_compound_file() {
        let snippet_reply = call(
            "POST",
            "/snippet?latex=%5Cfrac%7Ba%7D%7Bb%7D%2B%5Csqrt%7Bx%7D",
            b"",
        );
        let document = mt_docx::Document::open(&snippet_reply.body).expect("snippet opens");
        let object_part = document
            .part_names()
            .find(|name| name.starts_with("word/embeddings/"))
            .expect("the snippet carries an object part")
            .to_owned();
        let compound = document
            .part(&object_part)
            .expect("the object part exists")
            .expect("the object part reads");

        let reply = call("POST", "/equation-of", &compound);
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let latex = text(&reply);
        assert!(latex.contains("\\frac"), "{latex}");
        assert!(latex.contains("\\sqrt"), "{latex}");
    }

    #[test]
    fn equation_of_rejects_bytes_that_are_not_a_compound_file() {
        let reply = call("POST", "/equation-of", b"hello");
        assert_eq!(reply.status, 400, "{}", text(&reply));
    }

    /// The object a host wrapped in a `package` stream reads like an unwrapped one.
    #[test]
    fn equation_of_reads_through_a_package_wrapper() {
        let document = mt_docx::Document::open(&ole_docx()).expect("the document opens");
        let equations = document.equations();
        let mt_docx::EquationKind::Ole {
            part: Some(part), ..
        } = &equations[0].kind
        else {
            panic!("expected an object");
        };
        let object = document
            .part(part)
            .expect("the object part exists")
            .expect("the object part reads");

        let reply = call("POST", "/equation-of", &wrap_in_package(&object));
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert!(text(&reply).contains("\\frac"), "{}", text(&reply));
    }

    /// POST /document-health reports a clean document as healthy, counting its equation
    /// objects and leaving all three problem lists empty.
    #[test]
    fn document_health_answers_a_clean_document() {
        let reply = call("POST", "/document-health", &ole_docx());
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert_eq!(
            text(&reply),
            "{\"equations\":1,\"missing_embeddings\":[],\"wps_wrapped\":[],\"literal_scripts\":[],\"ok\":true}"
        );
    }

    /// A document whose embedding part is gone, the state a second WPS save leaves, is
    /// reported with the object's one-based index.
    #[test]
    fn document_health_lists_an_object_without_its_embedding() {
        let reply = call(
            "POST",
            "/document-health",
            &without_embedding_part(&ole_docx()),
        );
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert_eq!(
            text(&reply),
            "{\"equations\":1,\"missing_embeddings\":[1],\"wps_wrapped\":[],\"literal_scripts\":[],\"ok\":false}"
        );
    }

    /// An object whose OLEObject element lost its `r:id` leaves no data part to read, the
    /// other shape a second WPS save leaves, and is reported as missing too.
    #[test]
    fn document_health_lists_an_object_without_its_data_relationship() {
        let reply = call(
            "POST",
            "/document-health",
            &without_ole_relationship_id(&ole_docx()),
        );
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert_eq!(
            text(&reply),
            "{\"equations\":1,\"missing_embeddings\":[1],\"wps_wrapped\":[],\"literal_scripts\":[],\"ok\":false}"
        );
    }

    /// An object wrapped in a package stream by a host save is flagged without being called
    /// missing; its equation stream is still readable through the wrapper.
    #[test]
    fn document_health_lists_a_package_wrapped_object() {
        let math = mt_tex::parse("2^3").expect("the equation parses");
        let stream = mt_mtef::write(&math).value;
        let bin = mt_mtef::ole::create_ole(&stream).expect("the compound file is written");
        let reply = call(
            "POST",
            "/document-health",
            &ole_docx_with(&wrap_in_package(&bin)),
        );
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert_eq!(
            text(&reply),
            "{\"equations\":1,\"missing_embeddings\":[],\"wps_wrapped\":[1],\"literal_scripts\":[],\"ok\":false}"
        );
    }

    /// A literal caret or underscore in a math line is flagged, while a normal script
    /// template and all-upright text such as `\text{a_b}` are not.
    #[test]
    fn document_health_lists_literal_script_characters_only() {
        let literal = mt_tex::parse("E=mc\\^2").expect("the literal caret parses");
        let stream = mt_mtef::write(&literal).value;
        let bin = mt_mtef::ole::create_ole(&stream).expect("the compound file is written");
        let reply = call("POST", "/document-health", &ole_docx_with(&bin));
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert_eq!(
            text(&reply),
            "{\"equations\":1,\"missing_embeddings\":[],\"wps_wrapped\":[],\"literal_scripts\":[1],\"ok\":false}"
        );

        let flattened = mt_tex::parse("x\\_1\\^2+y").expect("the flattened script parses");
        let stream = mt_mtef::write(&flattened).value;
        let bin = mt_mtef::ole::create_ole(&stream).expect("the compound file is written");
        let reply = call("POST", "/document-health", &ole_docx_with(&bin));
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert_eq!(
            text(&reply),
            "{\"equations\":1,\"missing_embeddings\":[],\"wps_wrapped\":[],\"literal_scripts\":[1],\"ok\":false}"
        );

        for tex in [
            "E=mc^2",
            "\\text{a_b}",
            "\\text{2^10}",
            "\\textbf{a_b}",
            "\\textit{a_b}",
            "\\texttt{a_b}",
            "\\textsf{a_b}",
        ] {
            let math = mt_tex::parse(tex).expect("the equation parses");
            let stream = mt_mtef::write(&math).value;
            let bin = mt_mtef::ole::create_ole(&stream).expect("the compound file is written");
            let reply = call("POST", "/document-health", &ole_docx_with(&bin));
            assert_eq!(reply.status, 200, "{}", text(&reply));
            assert_eq!(
                text(&reply),
                "{\"equations\":1,\"missing_embeddings\":[],\"wps_wrapped\":[],\"literal_scripts\":[],\"ok\":true}",
                "{tex}"
            );
        }
    }

    #[test]
    fn document_health_rejects_a_body_that_is_not_a_docx() {
        let reply = call("POST", "/document-health", b"hello");
        assert_eq!(reply.status, 400, "{}", text(&reply));
    }

    /// A copy of the document package without any of its embedding parts.
    fn without_embedding_part(bytes: &[u8]) -> Vec<u8> {
        use std::io::{Read, Write};
        let mut source =
            zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).expect("a zip archive");
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for index in 0..source.len() {
            let mut entry = source.by_index(index).expect("an archive entry");
            let name = entry.name().expect("the entry has a name").into_owned();
            if name.starts_with("word/embeddings/") {
                continue;
            }
            let mut data = Vec::new();
            entry.read_to_end(&mut data).expect("the part reads");
            writer.start_file(name, options).expect("start the part");
            writer.write_all(&data).expect("write the part");
        }
        writer.finish().expect("close the package").into_inner()
    }

    /// A copy of the document package whose OLEObject element has no `r:id` attribute.
    fn without_ole_relationship_id(bytes: &[u8]) -> Vec<u8> {
        use std::io::{Read, Write};
        let mut source =
            zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).expect("a zip archive");
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for index in 0..source.len() {
            let mut entry = source.by_index(index).expect("an archive entry");
            let name = entry.name().expect("the entry has a name").into_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).expect("the part reads");
            if name == "word/document.xml" {
                let xml = String::from_utf8(data).expect("document.xml is UTF-8");
                data = xml.replace(" r:id=\"rIdObj1\"", "").into_bytes();
            }
            writer.start_file(name, options).expect("start the part");
            writer.write_all(&data).expect("write the part");
        }
        writer.finish().expect("close the package").into_inner()
    }

    #[test]
    fn export_html_rejects_a_broken_container() {
        let reply = call("POST", "/export-html", b"abc");
        assert_eq!(reply.status, 400);
    }

    #[test]
    fn binary_request_body_is_preserved() {
        let math = mt_tex::parse("\\frac{a}{b}").expect("parse latex");
        let mtef = mt_mtef::write(&math).value;
        assert!(
            std::str::from_utf8(&mtef).is_err(),
            "the equation stream must be binary"
        );

        let reply = call("POST", "/convert?from=mtef&to=latex", &mtef);
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        assert_eq!(text(&reply), mt_tex::to_latex(&math).value);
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

    /// An editor for sessions that are open at once: records the file it was handed,
    /// waits until two sessions have started, then writes that file's name into it and
    /// exits. Ten seconds without a second session end in exit code 1, so a session
    /// that never gets its twin fails its request instead of hanging the test.
    #[cfg(unix)]
    fn fake_editor_twin_sessions(log: &std::path::Path) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("mathtype-rs-twin-editor-{}", std::process::id()));
        let script = format!(
            "#!/bin/sh\necho \"$1\" >> '{log}'\nn=0\nwhile [ $(wc -l < '{log}') -lt 2 ] && [ $n -lt 200 ]; do sleep 0.05; n=$((n+1)); done\n[ $(wc -l < '{log}') -ge 2 ] || exit 1\nbasename \"$1\" > \"$1\"\nexit 0\n",
            log = log.display()
        );
        std::fs::write(&path, script).expect("write the fake editor");
        make_executable(&path);
        path
    }

    /// The session status JSON for one token, through the endpoint itself.
    #[cfg(unix)]
    fn poll_session(token: &str) -> String {
        let reply = session_status(Request::parse(
            &format!("token={token}"),
            Vec::new(),
            test_policy(),
        ));
        assert_eq!(reply.status, 200, "{}", text(&reply));
        text(&reply)
    }

    #[cfg(unix)]
    #[test]
    fn activate_round_trips_and_reports_editor_failures() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor("a+b")) };
        let bytes = ole_docx();
        let reply = call("POST", "/activate?index=1", &bytes);
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        let json = text(&reply);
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
            mt_tex::to_latex(equations[0].math.as_ref().expect("the object parses")).value,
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
            mt_tex::to_latex(&mt_mtef::read(&stream).expect("stream reads").math).value,
            "a+b"
        );
        let preview = document
            .part("word/media/image1.png")
            .expect("preview present")
            .expect("preview reads");
        assert_eq!(&preview[..4], b"\x89PNG", "the preview was re-rendered");

        // An editor that fails leaves the document alone and says so.
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor("")) };
        let reply = call("POST", "/activate?index=1", &bytes);
        assert_eq!(reply.status, 500, "{} — {}", reply.status, text(&reply));
        assert!(text(&reply).contains("exited"), "{}", text(&reply));
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
    }

    /// An object a host wrapped in a `package` stream stays wrapped after an edit: editing in a
    /// host that re-saves objects does not silently change the shape the host expects.
    #[cfg(unix)]
    #[test]
    fn activate_edits_a_package_wrapped_object_in_place() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut document = mt_docx::Document::open(&ole_docx()).expect("the document opens");
        let equations = document.equations();
        let mt_docx::EquationKind::Ole {
            part: Some(part), ..
        } = &equations[0].kind
        else {
            panic!("expected an object");
        };
        let part = part.clone();
        let object = document
            .part(&part)
            .expect("the object part exists")
            .expect("the object part reads");
        document.set_part(&part, wrap_in_package(&object));
        let bytes = document.into_bytes().expect("the document writes");

        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor("a+b")) };
        let reply = call("POST", "/activate?index=1", &bytes);
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };

        let json = text(&reply);
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .expect("a docx field")
            .1
            .split('"')
            .next()
            .expect("the value ends");
        let decoded = base64_decode(encoded);
        let document = mt_docx::Document::open(&decoded).expect("the returned document opens");
        let bin = document
            .part(&part)
            .expect("the object part exists")
            .expect("the object part reads");

        let outer =
            cfb::CompoundFile::open(std::io::Cursor::new(bin.clone())).expect("a compound file");
        let mut names: Vec<String> = outer
            .walk()
            .filter(|entry| entry.is_stream())
            .map(|entry| entry.name().to_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["\u{3}ObjInfo", "package"],
            "the object keeps the wrapper the host saved"
        );

        let stream = mt_mtef::ole::read_from_ole(&bin)
            .expect("the wrapper reads")
            .expect("it holds an equation");
        assert_eq!(
            mt_tex::to_latex(&mt_mtef::read(&stream).expect("stream reads").math).value,
            "a+b"
        );
    }

    #[cfg(unix)]
    #[test]
    fn compose_returns_the_edited_latex() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor("a+b")) };
        let reply = call("POST", "/compose", b"");
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        assert!(
            text(&reply).contains("\"latex\":\"a+b\""),
            "{}",
            text(&reply)
        );

        // An editor session that closes without touching the file changed nothing.
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_blank_editor()) };
        let reply = call("POST", "/compose", b"");
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert!(
            text(&reply).contains("\"cancelled\":true"),
            "{}",
            text(&reply)
        );

        // Saving an empty equation deletes the one that was seeded: nothing to insert.
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor_exiting("", 0)) };
        let reply = call("POST", "/compose?seed=x", b"");
        assert_eq!(reply.status, 400, "{}", text(&reply));

        // A broken editor is a server-side failure.
        unsafe { std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor("")) };
        let reply = call("POST", "/compose", b"");
        assert_eq!(reply.status, 500, "{}", text(&reply));
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
    }

    #[cfg(unix)]
    #[test]
    fn a_compose_save_is_published_before_the_editor_closes() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        unsafe {
            std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor_saving_twice("a+b", "c+d"));
        }
        let token = format!("live-compose-{}", std::process::id());
        let target = format!("/compose?token={token}");
        let editor = std::thread::spawn(move || call("POST", &target, b""));

        let mut published = String::new();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            let json = poll_session(&token);
            if json.contains("\"revision\":1") {
                published = json;
                break;
            }
        }
        assert!(
            published.contains("\"active\":true"),
            "the first save was not published during the session: {published}"
        );
        let reply = session_document(Request::parse(
            &format!("token={token}&revision=1"),
            Vec::new(),
            test_policy(),
        ));
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert_eq!(String::from_utf8_lossy(&reply.body), "a+b");

        let reply = editor.join().expect("the request thread finished");
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        assert!(text(&reply).contains("\"revision\":2"), "{}", text(&reply));
        assert!(
            text(&reply).contains("\"latex\":\"c+d\""),
            "{}",
            text(&reply)
        );
    }

    #[cfg(unix)]
    #[test]
    fn two_sessions_open_at_once_get_their_own_equation_files() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let directory =
            std::env::temp_dir().join(format!("mathtype-rs-twin-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("create the log directory");
        let log = directory.join("handed.log");
        unsafe {
            std::env::set_var("MATHTYPE_RS_EDITOR", fake_editor_twin_sessions(&log));
        }
        let first = std::thread::spawn(|| call("POST", "/compose", b""));
        let second = std::thread::spawn(|| call("POST", "/compose", b""));
        let replies = [
            first.join().expect("the first request finished"),
            second.join().expect("the second request finished"),
        ];
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        let handed: Vec<String> = std::fs::read_to_string(&log)
            .expect("read the log")
            .lines()
            .map(str::to_owned)
            .collect();
        let _ = std::fs::remove_dir_all(&directory);

        for reply in &replies {
            assert_eq!(reply.status, 200, "{} — {}", reply.status, text(reply));
        }
        assert_eq!(handed.len(), 2, "both sessions started: {handed:?}");
        assert_ne!(
            handed[0], handed[1],
            "two sessions shared one equation file"
        );
        for file in &handed {
            let name = std::path::Path::new(file)
                .file_name()
                .and_then(|name| name.to_str())
                .expect("a file name");
            let answering = replies
                .iter()
                .filter(|reply| text(reply).contains(&format!("\"latex\":\"{name}\"")))
                .count();
            assert_eq!(answering, 1, "exactly one session answers the file {file}");
        }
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
        let reply = call("POST", "/compose", b"");
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        assert!(
            text(&reply).contains("\"cancelled\":true"),
            "{}",
            text(&reply)
        );
        assert!(
            !text(&reply).contains("\"latex\":\"s\""),
            "{}",
            text(&reply)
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
        let path = staging_file("path-mode");
        std::fs::write(&path, &bytes).expect("stage the document");
        let reply = call(
            "POST",
            &format!("/activate?index=1&path={}", path.display()),
            b"",
        );
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        assert!(text(&reply).contains("\"ok\":true"), "{}", text(&reply));
        let rewritten = std::fs::read(&path).expect("the file was rewritten");
        let document = mt_docx::Document::open(&rewritten).expect("rewritten container opens");
        let equations = document.equations();
        assert_eq!(
            mt_tex::to_latex(equations[0].math.as_ref().expect("parses")).value,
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
        let path = staging_file("cancel-path");
        std::fs::write(&path, &bytes).expect("stage the document");
        let reply = call(
            "POST",
            &format!("/activate?index=1&path={}", path.display()),
            b"",
        );
        let kept = std::fs::read(&path).expect("the document reads");
        let _ = std::fs::remove_file(&path);
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        assert!(
            text(&reply).contains("\"cancelled\":true"),
            "{}",
            text(&reply)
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
        let target = format!("/activate?index=1&token={token}");
        let editor = std::thread::spawn(move || call("POST", &target, &bytes));

        // The first save is readable while the editor is still open.
        let mut published = String::new();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            let json = poll_session(&token);
            if json.contains("\"revision\":1") {
                published = json;
                break;
            }
        }
        assert!(
            published.contains("\"active\":true"),
            "the first save was not published during the session: {published}"
        );
        let reply = session_document(Request::parse(
            &format!("token={token}&revision=1"),
            Vec::new(),
            test_policy(),
        ));
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let document = mt_docx::Document::open(&reply.body).expect("the published save opens");
        let equations = document.equations();
        let equation = equations[0]
            .math
            .as_ref()
            .expect("the published object parses");
        assert_eq!(mt_tex::to_latex(equation).value, "a+b");

        let reply = editor.join().expect("the request thread finished");
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        let json = text(&reply);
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
        assert_eq!(mt_tex::to_latex(equation).value, "c+d");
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
        let reply = call("POST", &format!("/activate?index=1&token={token}"), &bytes);
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        let json = text(&reply);
        assert!(json.contains("\"cancelled\":true"), "{json}");
        assert!(json.contains("\"revision\":1"), "{json}");

        let reply = session_document(Request::parse(
            &format!("token={token}&revision=1"),
            Vec::new(),
            test_policy(),
        ));
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let document = mt_docx::Document::open(&reply.body).expect("the published save opens");
        let equations = document.equations();
        let equation = equations[0]
            .math
            .as_ref()
            .expect("the published object parses");
        assert_eq!(mt_tex::to_latex(equation).value, "u+v");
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
        let document_path = staging_file("live-out");
        let copy_path = staging_file("live-out-copy");
        std::fs::write(&document_path, &bytes).expect("stage the document");
        std::fs::write(&copy_path, &bytes).expect("stage the copy");
        let target = format!(
            "/activate?index=1&token={token}&path={}&out={}",
            document_path.display(),
            copy_path.display()
        );
        let editor = std::thread::spawn(move || call("POST", &target, b""));

        let mut revision = 0;
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            if poll_session(&token).contains("\"revision\":1") {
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
        assert_eq!(mt_tex::to_latex(equation).value, "u+v");

        let reply = editor.join().expect("the request thread finished");
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        let finished = std::fs::read(&copy_path).expect("the copy reads after the session");
        let document = mt_docx::Document::open(&finished).expect("the finished copy opens");
        let equations = document.equations();
        let equation = equations[0].math.as_ref().expect("the object parses");
        assert_eq!(mt_tex::to_latex(equation).value, "u*w");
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
        let document_path = staging_file("copy-fail");
        // A directory cannot be written as a file: the copy the add-in names as its
        // recovery path never gets the save.
        let out_path = staging_file("copy-fail-out");
        std::fs::write(&document_path, &bytes).expect("stage the document");
        std::fs::create_dir_all(&out_path).expect("make the directory");
        let target = format!(
            "/activate?index=1&token={token}&path={}&out={}",
            document_path.display(),
            out_path.display()
        );
        let editor = std::thread::spawn(move || call("POST", &target, b""));

        let mut reported = String::new();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(100));
            let json = poll_session(&token);
            if json.contains("cannot write") && json.contains("\"active\":true") {
                reported = json;
                break;
            }
        }
        let reply = editor.join().expect("the request thread finished");
        unsafe { std::env::remove_var("MATHTYPE_RS_EDITOR") };
        let _ = std::fs::remove_file(&document_path);
        let _ = std::fs::remove_dir_all(&out_path);
        assert!(
            reported.contains("cannot write"),
            "the failed copy write was not reported during the session: {reported}"
        );
        // The final write to the same path fails too.
        assert_eq!(reply.status, 500, "{} — {}", reply.status, text(&reply));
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
    fn a_legacy_binary_document_is_reported_as_a_save_as_step() {
        let legacy = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1a compound document";
        let reply = call("POST", "/objectize?para=1&form=inline&latex=x", legacy);
        assert_eq!(reply.status, 400);
        let message = text(&reply);
        assert!(message.contains(".wps"), "names the WPS format: {message}");
        assert!(
            message.contains(".docx"),
            "names the target format: {message}"
        );
        assert!(
            !message.contains("zip"),
            "no raw container error: {message}"
        );
    }

    #[test]
    fn another_unreadable_document_keeps_the_open_error() {
        let reply = call(
            "POST",
            "/objectize?para=1&form=inline&latex=x",
            b"neither a package nor a compound document",
        );
        assert_eq!(reply.status, 400);
        assert!(
            text(&reply).contains("the document does not open"),
            "{}",
            text(&reply)
        );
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
            let reply = call(
                "POST",
                &format!("/objectize?para=1&form={form}&latex=x%2B1{extra}"),
                &bytes,
            );
            assert_eq!(
                reply.status,
                200,
                "{form}: {} — {}",
                reply.status,
                text(&reply)
            );
            let json = text(&reply);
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
            let object_at = xml.find("<w:object").expect("the object is in");
            let paragraph_start = xml[..object_at]
                .rfind("<w:p>")
                .max(xml[..object_at].rfind("<w:p "))
                .expect("the object's paragraph");
            let paragraph_end = object_at
                + xml[object_at..]
                    .find("</w:p>")
                    .expect("the paragraph closes");
            let paragraph = &xml[paragraph_start..paragraph_end];
            match form {
                "inline" => {
                    assert_eq!(
                        xml.matches("<w:p>").count() + xml.matches("<w:p ").count(),
                        1,
                        "no new paragraph for inline"
                    );
                    assert!(
                        paragraph.contains("<w:position w:val=\"-"),
                        "{form}: the preview is lowered to the equation's baseline"
                    );
                }
                "display" => assert!(
                    paragraph.contains("<w:jc w:val=\"center\"/>"),
                    "{form}: the paragraph centers the equation"
                ),
                "numbered-right" => {
                    assert!(
                        paragraph.contains("<w:tab w:val=\"center\" w:pos=\"4148\"/>"),
                        "{form}: a center stop holds the equation"
                    );
                    assert!(
                        paragraph.contains("<w:tab w:val=\"right\" w:pos=\"8296\"/>"),
                        "{form}: the number sits at the right edge"
                    );
                    assert!(
                        !paragraph.contains("<w:jc w:val=\"center\"/>"),
                        "{form}: tabs, not justification, place the equation"
                    );
                    assert_eq!(
                        paragraph.matches("<w:tab/>").count(),
                        2,
                        "{form}: one tab leads the equation, one leads the number"
                    );
                    assert!(
                        paragraph.contains("SEQ MTEqn"),
                        "{form}: the SEQ field is in"
                    );
                }
                "numbered-left" => {
                    assert!(
                        paragraph.contains("<w:tab w:val=\"center\" w:pos=\"4148\"/>"),
                        "{form}: a center stop holds the equation"
                    );
                    assert!(
                        !paragraph.contains("w:val=\"right\""),
                        "{form}: no right stop"
                    );
                    assert_eq!(
                        paragraph.matches("<w:tab/>").count(),
                        1,
                        "{form}: the number precedes the one tab"
                    );
                    assert!(
                        paragraph.contains("<w:position w:val=\"-"),
                        "{form}: the object is lowered to the baseline"
                    );
                    assert!(
                        paragraph.contains("SEQ MTEqn"),
                        "{form}: the SEQ field is in"
                    );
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
    fn objectize_numbers_each_new_equation_in_sequence() {
        let bytes = marker_docx("plain text");
        let first = call(
            "POST",
            "/objectize?para=1&form=numbered-right&latex=x",
            &bytes,
        );
        assert_eq!(first.status, 200, "{}", text(&first));
        let first_doc = base64_decode(&json_field(&text(&first), "docx"));
        let second = call(
            "POST",
            "/objectize?para=2&form=numbered-right&latex=y",
            &first_doc,
        );
        assert_eq!(second.status, 200, "{}", text(&second));
        let document = mt_docx::Document::open(&base64_decode(&json_field(&text(&second), "docx")))
            .expect("the returned container opens");
        let visible: String = document
            .paragraphs()
            .map(|(_, paragraph)| paragraph.text())
            .collect();
        assert!(
            visible.contains("(1)"),
            "the first number caches 1: {visible}"
        );
        assert!(
            visible.contains("(2)"),
            "the second number caches 2: {visible}"
        );
        assert_eq!(
            mt_numbering::enumerate(&document).len(),
            2,
            "both numbers carry bookmarks"
        );
    }

    #[test]
    fn break_writes_a_hidden_reset_paragraph_after_the_caret() {
        let bytes = marker_docx("plain text");
        let reply = call("POST", "/break?para=1&kind=chapter", &bytes);
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        let json = text(&reply);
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
        let reply = call(
            "POST",
            "/break?para=2&kind=section",
            &base64_decode(encoded),
        );
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        let json = text(&reply);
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
        let reply = call("POST", "/break?para=1&kind=volume", b"");
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(
            text(&reply).contains("chapter or section"),
            "{}",
            text(&reply)
        );
    }

    #[test]
    fn break_rejects_a_paragraph_below_one() {
        let reply = call("POST", "/break?para=0&kind=chapter", b"");
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("1-based"), "{}", text(&reply));
    }

    #[test]
    fn break_writes_the_reset_into_the_file_in_path_mode() {
        // The add-in calls /break with ?path= and ?out=, so the file on disk is the only
        // place the reset can land; the body-mode tests do not touch the write path.
        let bytes = marker_docx("plain text");
        let path = staging_file("break");
        std::fs::write(&path, &bytes).expect("stage the document");
        let reply = call(
            "POST",
            &format!(
                "/break?kind=chapter&para=1&path={0}&out={0}",
                path.display()
            ),
            b"",
        );
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        assert_eq!(
            text(&reply).trim(),
            "{\"ok\":true,\"index\":1}",
            "{}",
            text(&reply)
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
        let reply = call("POST", "/break?para=2&kind=chapter", &bytes);
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(
            text(&reply).contains("paragraph 2 is not in the document"),
            "{}",
            text(&reply)
        );
    }

    /// The document a body-mode reply carries.
    fn docx_of(reply: &Reply) -> Vec<u8> {
        let json = text(reply);
        let encoded = json
            .rsplit_once("\"docx\":\"")
            .expect("the reply carries a document")
            .1
            .split('"')
            .next()
            .unwrap();
        base64_decode(encoded)
    }

    /// A document with a chapter break after its first paragraph.
    fn document_with_a_break() -> Vec<u8> {
        let bytes = marker_docx("plain text");
        let reply = call("POST", "/break?para=1&kind=chapter", &bytes);
        assert_eq!(reply.status, 200, "{}", text(&reply));
        docx_of(&reply)
    }

    #[test]
    fn modify_break_rewrites_the_break_before_the_caret() {
        let bytes = document_with_a_break();
        // Paragraph 2 is the hidden break; the caret after it finds it.
        let reply = call("POST", "/modify-break?para=2&chapter=5", &bytes);
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let document = mt_docx::Document::open(&docx_of(&reply)).expect("the container opens");
        let xml = document.document_xml();
        assert!(xml.contains(" SEQ MTChap \\r 5 "), "{xml}");
        assert!(!xml.contains(" SEQ MTChap \\r 1 "), "{xml}");
        assert!(xml.contains("plain text"), "the text stays: {xml}");
    }

    #[test]
    fn modify_break_deletes_the_break_before_the_caret() {
        let bytes = document_with_a_break();
        let reply = call("POST", "/modify-break?para=2&delete=1", &bytes);
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let document = mt_docx::Document::open(&docx_of(&reply)).expect("the container opens");
        let xml = document.document_xml();
        assert!(!xml.contains("SEQ MTChap"), "the break is gone: {xml}");
        assert!(xml.contains("plain text"), "the text stays: {xml}");
        assert!(mt_numbering::breaks(&document).is_empty());
    }

    #[test]
    fn modify_break_rejects_a_value_the_break_does_not_carry() {
        let bytes = document_with_a_break();
        let reply = call("POST", "/modify-break?para=2&section=3", &bytes);
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(text(&reply).contains("section"), "{}", text(&reply));
    }

    #[test]
    fn modify_break_rejects_a_caret_without_a_preceding_break() {
        let bytes = marker_docx("plain text");
        let reply = call("POST", "/modify-break?para=1&chapter=5", &bytes);
        assert_eq!(reply.status, 400, "{}", text(&reply));
        assert!(
            text(&reply).contains("no chapter or section break"),
            "{}",
            text(&reply)
        );
    }

    #[test]
    fn modify_break_rejects_bad_parameters() {
        let bytes = document_with_a_break();
        for (query, expected) in [
            ("para=0&chapter=5", "1-based"),
            ("para=2&chapter=5&delete=1", "cannot be combined"),
            ("para=2", "chapter"),
        ] {
            let reply = call("POST", &format!("/modify-break?{query}"), &bytes);
            assert_eq!(reply.status, 400, "{query}: {}", text(&reply));
            assert!(text(&reply).contains(expected), "{query}: {}", text(&reply));
        }
    }

    #[test]
    fn break_numbers_from_the_preceding_break_not_the_count() {
        let bytes = document_with_a_break();
        let reply = call("POST", "/modify-break?para=2&chapter=5", &bytes);
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let bytes = docx_of(&reply);
        let reply = call("POST", "/break?para=2&kind=chapter", &bytes);
        assert_eq!(reply.status, 200, "{}", text(&reply));
        let document = mt_docx::Document::open(&docx_of(&reply)).expect("the container opens");
        let found = mt_numbering::breaks(&document);
        assert_eq!(
            found.iter().map(|found| found.chapter).collect::<Vec<_>>(),
            [Some(5), Some(6)],
            "{found:?}"
        );
    }

    #[test]
    fn modify_break_writes_the_file_in_path_mode() {
        let bytes = document_with_a_break();
        let path = staging_file("modify-break");
        std::fs::write(&path, &bytes).expect("stage the document");
        let reply = call(
            "POST",
            &format!(
                "/modify-break?para=2&chapter=7&path={0}&out={0}",
                path.display()
            ),
            b"",
        );
        assert_eq!(reply.status, 200, "{} — {}", reply.status, text(&reply));
        assert_eq!(
            text(&reply).trim(),
            "{\"ok\":true,\"at\":1,\"chapter\":7}",
            "{}",
            text(&reply)
        );
        let rewritten = std::fs::read(&path).expect("the file was rewritten");
        let document = mt_docx::Document::open(&rewritten).expect("rewritten container opens");
        assert!(
            document.document_xml().contains(" SEQ MTChap \\r 7 "),
            "{}",
            document.document_xml()
        );
        let _ = std::fs::remove_file(&path);
    }

    /// The filters `/activate` accepts by default.
    fn rewrite_filters() -> Vec<String> {
        ["MathTypeRs", "Equation.DSMT4"]
            .iter()
            .map(|name| (*name).to_owned())
            .collect()
    }

    fn rewrite_save(bytes: &[u8], latex: &str) -> Vec<u8> {
        rewrite_saved_equation(bytes, 1, &rewrite_filters(), latex)
            .expect("a save rewrites the document")
    }

    fn object_latex(document: &mt_docx::Document) -> String {
        let equations = document.equations();
        assert_eq!(equations.len(), 1, "the object survived the save");
        let equation = equations[0].math.as_ref().expect("the object parses");
        mt_tex::to_latex(equation).value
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
    fn a_live_save_keeps_the_object_inline() {
        let saved = rewrite_save(&inline_ole_docx(), "a+b");
        let document = mt_docx::Document::open(&saved).expect("the saved document opens");
        let equations = document.equations();
        let equation = equations.first().expect("the object survived the save");
        let math = equation.math.as_ref().expect("the object parses");
        assert!(math.inline, "the save keeps the object's placement");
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
        let error = rewrite_saved_equation(&ole_docx(), 1, &rewrite_filters(), "\\frac{")
            .expect_err("an unparsable save is rejected");
        assert_eq!(error.status, 400, "{error:?}");
        assert!(text(&error).contains("does not parse"), "{error:?}");
    }

    /// An object wrapped the way WPS saves one: `\x03ObjInfo` and a `package` stream at the top
    /// level, the package itself a compound file holding the original object.
    fn wrap_in_package(object: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut file =
            cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).expect("a compound file");
        let streams: [(&str, &[u8]); 2] = [
            ("\u{3}ObjInfo", &[0x00, 0x00, 0x03, 0x00, 0x04, 0x00]),
            ("package", object),
        ];
        for (name, data) in streams {
            let mut stream = file
                .create_stream(std::path::Path::new(name))
                .expect("a stream");
            stream.write_all(data).expect("the stream is written");
        }
        file.flush().expect("the compound file is flushed");
        file.into_inner().into_inner()
    }

    /// A document whose one paragraph embeds a MathTypeRs equation object with a PNG preview.
    /// The same document with the embedded equation marked inline.
    fn inline_ole_docx() -> Vec<u8> {
        let mut document = mt_docx::Document::open(&ole_docx()).expect("the document opens");
        let equations = document.equations();
        let equation = equations.first().expect("the document holds one equation");
        let mt_docx::EquationKind::Ole {
            part: Some(part), ..
        } = &equation.kind
        else {
            panic!("the equation is an object")
        };
        let compound = document
            .part(part)
            .expect("the data part is in the package")
            .expect("the data part reads");
        let stream = mt_mtef::read_from_ole(&compound)
            .expect("the compound file opens")
            .expect("the compound file carries a stream");
        let mut math = mt_mtef::parse(&stream).expect("the stream reads");
        math.inline = true;
        let rewritten = mt_mtef::ole::write_into_ole(&compound, &mt_mtef::write(&math).value)
            .expect("the compound file is rewritten");
        document.set_part(part, rewritten);
        document.into_bytes().expect("the document is written")
    }

    fn compound_without_equation() -> Vec<u8> {
        use std::io::Write;
        let mut file =
            cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).expect("a compound file");
        {
            let mut stream = file.create_stream("Data").expect("a stream");
            stream.write_all(b"not an equation").expect("writable");
        }
        file.flush().expect("flushed");
        file.into_inner().into_inner()
    }

    fn ole_docx() -> Vec<u8> {
        let math = mt_tex::parse("\\frac{a+b}{c}").expect("the object equation parses");
        let stream = mt_mtef::write(&math).value;
        let bin = mt_mtef::ole::create_ole(&stream).expect("the compound file is written");
        ole_docx_with(&bin)
    }

    /// The same document with `bin` as the embedded equation object.
    fn ole_docx_with(bin: &[u8]) -> Vec<u8> {
        use std::io::Write;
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
        writer.write_all(bin).expect("write bin");
        writer
            .start_file("word/media/image1.png", options)
            .expect("start preview");
        writer
            .write_all(b"not a picture yet")
            .expect("write preview");
        writer.finish().expect("close container").into_inner()
    }

    #[test]
    fn a_live_session_publishes_its_saves_and_keeps_the_last_document() {
        let token = format!("test-session-{}", std::process::id());
        let session = sessions::register_session(&token);

        let json = poll_session_no_lock(&token);
        assert!(json.contains("\"revision\":0"), "{json}");
        assert!(json.contains("\"active\":true"), "{json}");

        sessions::publish_save(&session, 1, b"first save");
        let reply = session_document(Request::parse(
            &format!("token={token}&revision=1"),
            Vec::new(),
            test_policy(),
        ));
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert_eq!(text(&reply), "first save");

        // A failed save is reported until a later one goes through.
        sessions::publish_failure(&session, "the edited equation does not parse");
        let json = poll_session_no_lock(&token);
        assert!(
            json.contains("\"error\":\"the edited equation does not parse\""),
            "{}",
            json
        );

        // Only the newest revision is held.
        sessions::publish_save(&session, 2, b"second save");
        let json = poll_session_no_lock(&token);
        assert!(json.contains("\"error\":null"), "{}", json);
        let reply = session_document(Request::parse(
            &format!("token={token}&revision=1"),
            Vec::new(),
            test_policy(),
        ));
        assert_eq!(reply.status, 409, "{}", text(&reply));

        sessions::finish_session(&session, false, None);
        let json = poll_session_no_lock(&token);
        assert!(json.contains("\"active\":false"), "{json}");
        assert!(json.contains("\"revision\":2"), "{json}");
        // A save the add-in had not fetched before the session ended stays readable.
        let reply = session_document(Request::parse(
            &format!("token={token}&revision=2"),
            Vec::new(),
            test_policy(),
        ));
        assert_eq!(reply.status, 200, "{}", text(&reply));
        assert_eq!(text(&reply), "second save");
    }

    /// `poll_session` is `#[cfg(unix)]` only because its callers are; this test runs anywhere.
    fn poll_session_no_lock(token: &str) -> String {
        let reply = session_status(Request::parse(
            &format!("token={token}"),
            Vec::new(),
            test_policy(),
        ));
        assert_eq!(reply.status, 200, "{}", text(&reply));
        text(&reply)
    }

    #[test]
    fn an_unknown_session_is_not_found() {
        let reply = session_status(Request::parse(
            "token=never-registered",
            Vec::new(),
            test_policy(),
        ));
        assert_eq!(reply.status, 404, "{}", text(&reply));
    }
}
