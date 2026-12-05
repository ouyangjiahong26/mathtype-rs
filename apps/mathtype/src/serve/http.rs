//! Request and reply values, the response writer, and query-string decoding.
//!
//! The bridge's handlers never touch a socket: they receive a parsed [`Request`] and answer a
//! [`Reply`]. [`write_reply`] is the only place HTTP response bytes are assembled, and [`Json`]
//! is the only place JSON text is produced, so a handler can be driven on its own and the wire
//! format has a single definition.

use std::io::{BufRead, Read, Write};
use std::sync::Arc;

use super::paths::PathPolicy;

/// One parsed bridge request: the query parameters, already percent-decoded, the body bytes,
/// and the filesystem policy the handlers enforce.
/// The method and path are not part of the value: the route table dispatches on them before a
/// handler runs.
pub(crate) struct Request {
    params: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
    paths: Arc<PathPolicy>,
}

impl Request {
    /// Split `a=1&b=2` into decoded key-value pairs, keeping the first occurrence of a name.
    pub(crate) fn parse(query: &str, body: Vec<u8>, paths: Arc<PathPolicy>) -> Request {
        let params = query
            .split('&')
            .filter_map(|pair| {
                let (name, value) = pair.split_once('=')?;
                Some((name.to_owned(), percent_decode(value)))
            })
            .collect();
        Request {
            params,
            body,
            paths,
        }
    }

    /// The filesystem limits every `path` and `out` in this request must satisfy.
    pub(crate) fn paths(&self) -> &PathPolicy {
        &self.paths
    }

    /// Value of `name`, percent-decoded.
    pub(crate) fn param(&self, name: &str) -> Option<String> {
        self.params
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }

    /// `?size=`, defaulting to 18 points and refusing values outside the accepted range.
    pub(crate) fn size(&self) -> Result<f64, String> {
        match self.param("size") {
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
    pub(crate) fn scale(&self) -> Result<f64, String> {
        match self.param("scale") {
            None => Ok(3.0),
            Some(value) => {
                let scale = value
                    .parse()
                    .map_err(|_| "?scale= must be a number".to_owned())?;
                crate::validate_scale(scale).map_err(|message| format!("?scale= {message}"))
            }
        }
    }

    /// The `?index=` that names one equation object in a document.
    pub(crate) fn equation_index(&self) -> Result<usize, String> {
        self.param("index")
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|index| *index >= 1)
            .ok_or_else(|| "?index= must give the 1-based number of the object".to_owned())
    }

    /// The `?only=` list of 1-based object ordinals, or `None` when the request covers every
    /// object.
    pub(crate) fn object_indices(&self) -> Result<Option<Vec<usize>>, String> {
        let Some(value) = self.param("only") else {
            return Ok(None);
        };
        crate::format_equations::parse_indices(&value, "?only=").map(Some)
    }

    /// The `?parts=` object part names, comma-separated after percent-decoding.
    pub(crate) fn object_parts(&self) -> Result<Option<Vec<String>>, String> {
        let Some(value) = self.param("parts") else {
            return Ok(None);
        };
        let parts: Vec<String> = value
            .split(',')
            .map(|part| part.trim().to_owned())
            .filter(|part| !part.is_empty())
            .collect();
        if parts.is_empty() {
            return Err("?parts= must name at least one object part".to_owned());
        }
        Ok(Some(parts))
    }

    /// The `?count=` of matching equation objects the host saw, when it can count them.
    pub(crate) fn object_count(&self) -> Result<Option<usize>, String> {
        match self.param("count") {
            None => Ok(None),
            Some(value) => value
                .parse::<usize>()
                .map(Some)
                .map_err(|_| "?count= must be a non-negative number".to_owned()),
        }
    }

    /// The `?progid=` list an equation object must match, defaulting to our objects and
    /// MathType's.
    pub(crate) fn equation_filters(&self) -> Vec<String> {
        self.param("progid")
            .unwrap_or_else(|| "MathTypeRs,Equation.DSMT4".to_owned())
            .split(',')
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect()
    }

    /// The `?path=`, `?index=` and `?progid=` that name one equation object in a document.
    pub(crate) fn equation_location(&self) -> Result<(String, usize, Vec<String>), String> {
        let path = self
            .param("path")
            .ok_or_else(|| "?path= must name the document".to_owned())?;
        Ok((path, self.equation_index()?, self.equation_filters()))
    }
}

/// One bridge answer: the status code, the content type, and the body bytes. Errors are replies
/// too, so a handler has a single return shape.
#[derive(Debug, PartialEq)]
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) content_type: &'static str,
    pub(crate) body: Vec<u8>,
    /// Extra response headers as `(name, value)` pairs, written after the fixed ones.
    pub(crate) headers: Vec<(&'static str, String)>,
}

impl Reply {
    /// A plain-text answer, the shape every error message takes.
    pub(crate) fn text(status: u16, body: &str) -> Reply {
        Reply::bytes(status, "text/plain", body.as_bytes().to_vec())
    }

    pub(crate) fn bytes(status: u16, content_type: &'static str, body: Vec<u8>) -> Reply {
        Reply {
            status,
            content_type,
            body,
            headers: Vec::new(),
        }
    }

    /// Attach one response header.
    pub(crate) fn header(mut self, name: &'static str, value: impl std::fmt::Display) -> Reply {
        self.headers.push((name, value.to_string()));
        self
    }

    /// The value of response header `name`, for the tests that read one.
    #[cfg(test)]
    pub(crate) fn find_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| *header == name)
            .map(|(_, value)| value.as_str())
    }

    /// A JSON answer assembled by the one JSON writer.
    pub(crate) fn json(status: u16, json: Json) -> Reply {
        Reply::bytes(status, "application/json", json.finish().into_bytes())
    }
}

/// Builds one flat JSON object, `{"name":value,...}`. The bridge's only JSON writer: string
/// values go through [`json_escape`] here, and no handler assembles JSON text itself.
pub(crate) struct Json {
    out: String,
    first: bool,
}

impl Json {
    pub(crate) fn object() -> Json {
        Json {
            out: "{".to_owned(),
            first: true,
        }
    }

    fn start(&mut self, name: &str) {
        if !self.first {
            self.out.push(',');
        }
        self.first = false;
        self.out.push('"');
        self.out.push_str(&json_escape(name));
        self.out.push_str("\":");
    }

    pub(crate) fn string(mut self, name: &str, value: &str) -> Json {
        self.start(name);
        self.out.push('"');
        self.out.push_str(&json_escape(value));
        self.out.push('"');
        self
    }

    /// A string value that may be absent: `null` instead of quotes.
    pub(crate) fn optional_string(mut self, name: &str, value: Option<&str>) -> Json {
        match value {
            Some(value) => self.string(name, value),
            None => {
                self.start(name);
                self.out.push_str("null");
                self
            }
        }
    }

    pub(crate) fn number(mut self, name: &str, value: impl std::fmt::Display) -> Json {
        self.start(name);
        self.out.push_str(&value.to_string());
        self
    }

    pub(crate) fn boolean(mut self, name: &str, value: bool) -> Json {
        self.start(name);
        self.out.push_str(if value { "true" } else { "false" });
        self
    }

    /// A value that is already JSON, the batch report's own encoding.
    pub(crate) fn raw(mut self, name: &str, value: &str) -> Json {
        self.start(name);
        self.out.push_str(value);
        self
    }

    pub(crate) fn finish(mut self) -> String {
        self.out.push('}');
        self.out
    }
}

/// Write one reply as HTTP. `origin` is the request's allowed `Origin`, echoed back in the
/// CORS header; a request without one gets no `Access-Control-Allow-Origin`.
/// The writer's failures come back as `io::Result`: the connection is broken, so nothing is
/// sent and the caller only logs.
pub(crate) fn write_reply(
    out: &mut impl Write,
    reply: &Reply,
    origin: Option<&str>,
) -> std::io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {length}\r\n\
         Vary: Origin\r\n\
         Access-Control-Allow-Headers: authorization, content-type\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Connection: close\r\n",
        status = reply.status,
        reason = reason(reply.status),
        content_type = reply.content_type,
        length = reply.body.len(),
    );
    if let Some(origin) = origin {
        head.push_str(&format!("Access-Control-Allow-Origin: {origin}\r\n"));
    }
    if reply.status == 401 {
        head.push_str("WWW-Authenticate: Bearer\r\n");
    }
    out.write_all(head.as_bytes())?;
    for (name, value) in &reply.headers {
        out.write_all(format!("{name}: {value}\r\n").as_bytes())?;
    }
    out.write_all(b"\r\n")?;
    out.write_all(&reply.body)?;
    out.flush()
}

/// The reason phrase of the statuses the bridge answers.
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "Error",
    }
}

/// Read one line into `line`, refusing to buffer more than `limit` bytes.
///
/// `read_line` on its own would grow without bound, so a client could stream an endless request
/// line. The caller turns the error into a 400.
pub(crate) fn read_line_limited(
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

/// Decode a percent-encoded query value: `+` means space, `%XX` is one byte, a stray percent
/// stays as it is, and bytes that are not UTF-8 become replacement characters.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_paths() -> Arc<PathPolicy> {
        Arc::new(PathPolicy::new(
            None,
            std::env::temp_dir().join("mathtype-rs-http-tests"),
        ))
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
        let request = Request::parse("from=latex&to=omml", Vec::new(), test_paths());
        assert_eq!(request.param("to").as_deref(), Some("omml"));
        let request = Request::parse("latex=%5Cfrac", Vec::new(), test_paths());
        assert_eq!(request.param("latex").as_deref(), Some("\\frac"));
        let request = Request::parse("from=latex", Vec::new(), test_paths());
        assert_eq!(request.param("to"), None);
    }

    #[test]
    fn the_json_writer_builds_flat_objects_and_escapes_strings() {
        let json = Json::object()
            .string("latex", "a\"b\\c")
            .number("count", 2)
            .boolean("ok", true)
            .raw("report", "{\"entries\":[]}")
            .optional_string("error", Some("went wrong"))
            .optional_string("absent", None);
        assert_eq!(
            json.finish(),
            "{\"latex\":\"a\\\"b\\\\c\",\"count\":2,\"ok\":true,\
             \"report\":{\"entries\":[]},\"error\":\"went wrong\",\"absent\":null}"
        );
    }

    #[test]
    fn a_reply_without_an_origin_carries_no_allow_origin_header() {
        let mut out = Vec::new();
        write_reply(&mut out, &Reply::text(404, "unknown path"), None).expect("the write succeeds");
        assert_eq!(
            String::from_utf8_lossy(&out),
            "HTTP/1.1 404 Not Found\r\n\
             Content-Type: text/plain\r\n\
             Content-Length: 12\r\n\
             Vary: Origin\r\n\
             Access-Control-Allow-Headers: authorization, content-type\r\n\
             Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
             Connection: close\r\n\
             \r\n\
             unknown path"
        );
    }

    #[test]
    fn an_allowed_origin_is_echoed_instead_of_a_wildcard() {
        let mut out = Vec::new();
        write_reply(
            &mut out,
            &Reply::text(200, "ok"),
            Some("http://127.0.0.1:3890"),
        )
        .expect("the write succeeds");
        let text = String::from_utf8_lossy(&out);
        assert!(
            text.contains("Access-Control-Allow-Origin: http://127.0.0.1:3890\r\n"),
            "{text}"
        );
        assert!(!text.contains("Access-Control-Allow-Origin: *"), "{text}");
    }

    #[test]
    fn a_401_announces_the_bearer_scheme() {
        let mut out = Vec::new();
        write_reply(&mut out, &Reply::text(401, "no token"), None).expect("the write succeeds");
        assert!(
            String::from_utf8_lossy(&out).contains("WWW-Authenticate: Bearer\r\n"),
            "{}",
            String::from_utf8_lossy(&out)
        );
    }
}
