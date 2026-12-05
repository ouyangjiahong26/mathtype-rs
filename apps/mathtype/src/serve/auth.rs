//! Caller authentication for the conversion bridge.
//!
//! The bridge listens on the loopback interface, but any page or process on the machine can
//! reach a loopback port. Every request therefore carries a bearer token generated when the
//! bridge starts. The same token, together with the port the operating system assigned, is
//! published in a per-user discovery file so the add-ins can find and authenticate the bridge
//! without ever sharing a fixed, guessable address.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::http::Json;

/// Version of the discovery file and request protocol this bridge speaks.
pub(crate) const PROTOCOL: u64 = 2;

/// Name of the discovery file inside the user data directory.
pub(crate) const DISCOVERY_FILE: &str = "bridge.json";

/// Length of the bearer token before hex encoding.
const TOKEN_BYTES: usize = 32;

/// The origins the add-ins are served from. `null` is what Chrome reports for a page loaded
/// from a local file, while some CEF builds, WPS on Windows among them, report the literal
/// `file://` instead. The two loopback origins are the WPS Linux add-in server.
const DEFAULT_ORIGINS: [&str; 4] = [
    "null",
    "file://",
    "http://127.0.0.1:3890",
    "http://localhost:3890",
];

/// The bearer token and CORS origin whitelist for one bridge process.
pub(crate) struct Auth {
    token: String,
    origins: Vec<String>,
}

impl Auth {
    /// Generate a fresh token and take the default origins plus any `--allow-origin` values.
    pub(crate) fn new(extra_origins: Vec<String>) -> Result<Auth, String> {
        let mut origins: Vec<String> = DEFAULT_ORIGINS
            .iter()
            .map(|origin| (*origin).to_owned())
            .collect();
        for origin in extra_origins {
            if !origins.iter().any(|allowed| allowed == &origin) {
                origins.push(origin);
            }
        }
        Ok(Auth {
            token: random_token()?,
            origins,
        })
    }

    /// An auth value with a known token, for tests and for code that already has one.
    #[cfg(test)]
    pub(crate) fn with_token(token: &str, extra_origins: Vec<String>) -> Auth {
        let mut origins: Vec<String> = DEFAULT_ORIGINS
            .iter()
            .map(|origin| (*origin).to_owned())
            .collect();
        origins.extend(extra_origins);
        Auth {
            token: token.to_owned(),
            origins,
        }
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    /// Whether `origin` may receive CORS permission. The header is only echoed for a listed
    /// origin; an absent Origin header is a non-browser caller and carries no CORS answer.
    pub(crate) fn allows_origin(&self, origin: &str) -> bool {
        self.origins.iter().any(|allowed| allowed == origin)
    }

    /// Whether an `Authorization` header carries this bridge's token.
    pub(crate) fn allows(&self, authorization: &str) -> bool {
        let Some((scheme, value)) = authorization.split_once(' ') else {
            return false;
        };
        scheme.eq_ignore_ascii_case("bearer")
            && constant_time_eq(value.trim().as_bytes(), self.token.as_bytes())
    }
}

/// Generate a 32-byte token and encode it as lowercase hexadecimal.
fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes)
        .map_err(|error| format!("cannot generate a bridge token: {error}"))?;
    let mut token = String::with_capacity(TOKEN_BYTES * 2);
    for byte in bytes {
        token.push_str(&format!("{byte:02x}"));
    }
    Ok(token)
}

/// Compare two byte strings without an early exit on the first differing byte.
fn constant_time_eq(one: &[u8], other: &[u8]) -> bool {
    if one.len() != other.len() {
        return false;
    }
    let mut difference = 0u8;
    for (left, right) in one.iter().zip(other) {
        difference |= left ^ right;
    }
    difference == 0
}

/// The contents of `bridge.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Discovery {
    pub(crate) protocol: u64,
    pub(crate) port: u16,
    pub(crate) token: String,
    pub(crate) pid: u32,
    pub(crate) version: String,
    /// Absolute staging directory the add-ins write document copies into.
    pub(crate) staging: String,
}

impl Discovery {
    pub(crate) fn new(port: u16, token: &str, staging: &Path) -> Discovery {
        Discovery {
            protocol: PROTOCOL,
            port,
            token: token.to_owned(),
            pid: std::process::id(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            staging: staging.to_string_lossy().into_owned(),
        }
    }

    fn json(&self) -> String {
        Json::object()
            .number("protocol", self.protocol)
            .number("port", self.port)
            .string("token", &self.token)
            .number("pid", self.pid)
            .string("version", &self.version)
            .string("staging", &self.staging)
            .finish()
    }

    /// Read a discovery file, answering `None` when it is absent or not the shape this
    /// version writes.
    pub(crate) fn read(path: &Path) -> Option<Discovery> {
        let text = std::fs::read_to_string(path).ok()?;
        let protocol = json_number(&text, "protocol")?;
        if protocol != PROTOCOL {
            return None;
        }
        let port = u16::try_from(json_number(&text, "port")?).ok()?;
        let pid = u32::try_from(json_number(&text, "pid")?).ok()?;
        Some(Discovery {
            protocol,
            port,
            token: json_string(&text, "token")?,
            pid,
            version: json_string(&text, "version")?,
            staging: json_string(&text, "staging")?,
        })
    }
}

/// The discovery file this process published. It removes the file on a normal exit, but only
/// when the file still names this process and this token: a newer bridge that replaced the
/// file must keep it.
pub(crate) struct DiscoveryFile {
    path: PathBuf,
    token: String,
    pid: u32,
}

impl DiscoveryFile {
    /// Write the discovery file for `port` into the user data directory, replacing any older
    /// one atomically.
    pub(crate) fn publish(port: u16, token: &str, staging: &Path) -> Result<DiscoveryFile, String> {
        let directory = crate::library::data_dir().unwrap_or_else(|| PathBuf::from("."));
        Self::publish_in(&directory, port, token, staging)
    }

    /// Write the discovery file into `directory`. Split out so tests can use a private
    /// directory instead of the user's data directory.
    pub(crate) fn publish_in(
        directory: &Path,
        port: u16,
        token: &str,
        staging: &Path,
    ) -> Result<DiscoveryFile, String> {
        std::fs::create_dir_all(directory)
            .map_err(|error| format!("cannot create {}: {error}", directory.display()))?;
        let path = directory.join(DISCOVERY_FILE);
        let temporary = directory.join(format!(".{DISCOVERY_FILE}.{}.tmp", std::process::id()));
        let discovery = Discovery::new(port, token, staging);
        write_private_file(&temporary, discovery.json().as_bytes())
            .map_err(|error| format!("cannot write {}: {error}", temporary.display()))?;
        if let Err(error) = replace_file(&temporary, &path) {
            let _ = std::fs::remove_file(&temporary);
            return Err(format!("cannot replace {}: {error}", path.display()));
        }
        Ok(DiscoveryFile {
            path,
            token: token.to_owned(),
            pid: std::process::id(),
        })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Whether the file still belongs to this process and token.
    fn is_ours(&self) -> bool {
        match Discovery::read(&self.path) {
            Some(discovery) => discovery.pid == self.pid && discovery.token == self.token,
            None => false,
        }
    }
}

impl Drop for DiscoveryFile {
    fn drop(&mut self) {
        if self.is_ours() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Write `bytes` into a new file only the current user can read.
fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.flush()
}

/// Replace `destination` with `source`, atomically where the platform offers it.
#[cfg(unix)]
fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::rename(source, destination)
}

/// Replace `destination` with `source` through `MoveFileExW`, which keeps the replacement
/// atomic on Windows.
#[cfg(windows)]
fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    use windows::core::PCWSTR;

    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        MoveFileExW(
            PCWSTR(source.as_ptr()),
            PCWSTR(destination.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|error| std::io::Error::from_raw_os_error(error.code().0))
    }
}

/// The value of `"name":"value"` in a flat JSON object.
fn json_string(text: &str, name: &str) -> Option<String> {
    let key = format!("\"{name}\":");
    let start = text.find(&key)? + key.len();
    let rest = text[start..].strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

/// The value of `"name":123` in a flat JSON object.
fn json_number(text: &str, name: &str) -> Option<u64> {
    let key = format!("\"{name}\":");
    let start = text.find(&key)? + key.len();
    let digits: String = text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_directory(tag: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("mathtype-rs-auth-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("the test directory");
        directory
    }

    #[test]
    fn a_token_is_thirty_two_random_bytes_as_hex() {
        let auth = Auth::new(Vec::new()).expect("a token");
        assert_eq!(auth.token().len(), TOKEN_BYTES * 2);
        assert!(
            auth.token()
                .chars()
                .all(|character| character.is_ascii_hexdigit())
        );
        let other = Auth::new(Vec::new()).expect("another token");
        assert_ne!(auth.token(), other.token());
    }

    #[test]
    fn authorization_requires_the_exact_bearer_token() {
        let auth = Auth::with_token("abc123", Vec::new());
        assert!(auth.allows("Bearer abc123"));
        assert!(auth.allows("bearer abc123"));
        assert!(auth.allows("Bearer  abc123 "));
        assert!(!auth.allows("Bearer abc124"));
        assert!(!auth.allows("Bearer abc"));
        assert!(!auth.allows("abc123"));
        assert!(!auth.allows("Basic abc123"));
    }

    #[test]
    fn the_default_and_added_origins_are_allowed() {
        let auth = Auth::with_token("token", vec!["http://127.0.0.1:1234".to_owned()]);
        assert!(auth.allows_origin("null"));
        assert!(auth.allows_origin("file://"));
        assert!(auth.allows_origin("http://127.0.0.1:3890"));
        assert!(auth.allows_origin("http://localhost:3890"));
        assert!(auth.allows_origin("http://127.0.0.1:1234"));
        assert!(!auth.allows_origin("http://127.0.0.1:9999"));
        assert!(!auth.allows_origin("*"));
    }

    #[test]
    fn publishing_writes_every_field_and_reads_back() {
        let directory = temporary_directory("fields");
        let file =
            DiscoveryFile::publish_in(&directory, 43210, "deadbeef", &directory.join("staging"))
                .expect("publish");
        let discovery = Discovery::read(file.path()).expect("the file reads");
        assert_eq!(
            discovery,
            Discovery::new(43210, "deadbeef", &directory.join("staging"))
        );
        assert_eq!(discovery.protocol, PROTOCOL);
        assert_eq!(discovery.version, env!("CARGO_PKG_VERSION"));
        drop(file);
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[cfg(unix)]
    #[test]
    fn the_discovery_file_is_readable_only_by_its_owner() {
        use std::os::unix::fs::PermissionsExt;

        let directory = temporary_directory("mode");
        let file = DiscoveryFile::publish_in(&directory, 1234, "token", &directory.join("staging"))
            .expect("publish");
        let mode = std::fs::metadata(file.path())
            .expect("the file")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        drop(file);
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn publishing_replaces_an_older_file_atomically() {
        let directory = temporary_directory("replace");
        let old = DiscoveryFile::publish_in(&directory, 1111, "old", &directory.join("staging"))
            .expect("the first file");
        let new = DiscoveryFile::publish_in(&directory, 2222, "new", &directory.join("staging"))
            .expect("the second file");
        assert_eq!(new.path(), old.path());
        let discovery = Discovery::read(new.path()).expect("the new file reads");
        assert_eq!(discovery.port, 2222);
        assert_eq!(discovery.token, "new");
        // No temporary file is left behind by the replacement.
        let leftovers: Vec<_> = std::fs::read_dir(&directory)
            .expect("the directory")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        drop(new);
        drop(old);
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_superseded_process_does_not_remove_the_new_file() {
        let directory = temporary_directory("superseded");
        let old = DiscoveryFile::publish_in(&directory, 1111, "old", &directory.join("staging"))
            .expect("the first file");
        let new = DiscoveryFile::publish_in(&directory, 2222, "new", &directory.join("staging"))
            .expect("the second file");
        drop(old);
        let path = new.path().to_path_buf();
        let discovery = Discovery::read(&path).expect("the newer file survives");
        assert_eq!(discovery.token, "new");
        assert_eq!(discovery.port, 2222);
        drop(new);
        assert!(!path.exists());
        assert!(!directory.join(DISCOVERY_FILE).exists());
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn two_data_directories_keep_independent_files() {
        let first = temporary_directory("one");
        let second = temporary_directory("two");
        let one = DiscoveryFile::publish_in(&first, 1111, "one", &first.join("staging"))
            .expect("the first data dir");
        let two = DiscoveryFile::publish_in(&second, 2222, "two", &second.join("staging"))
            .expect("the second data dir");
        assert_eq!(Discovery::read(one.path()).expect("first").token, "one");
        assert_eq!(Discovery::read(two.path()).expect("second").token, "two");
        drop(one);
        drop(two);
        let _ = std::fs::remove_dir_all(&first);
        let _ = std::fs::remove_dir_all(&second);
    }

    #[test]
    fn an_unknown_protocol_is_not_read_as_a_discovery_file() {
        let directory = temporary_directory("protocol");
        let path = directory.join(DISCOVERY_FILE);
        std::fs::write(
            &path,
            "{\"protocol\":1,\"port\":8760,\"token\":\"old\",\"pid\":1,\"version\":\"0.1.0\"}",
        )
        .expect("write a legacy file");
        assert_eq!(Discovery::read(&path), None);
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_missing_file_reads_as_none() {
        let directory = temporary_directory("missing");
        assert_eq!(Discovery::read(&directory.join(DISCOVERY_FILE)), None);
        let _ = std::fs::remove_dir_all(&directory);
    }
}
