//! Filesystem limits for the endpoints that take a document path from the caller.
//!
//! A bearer token proves the caller is one of our add-ins, but a replaced add-in or a leaked
//! token must still not be able to read or write arbitrary files. Every `path` and `out` is
//! normalised first: symlinks are resolved, an escape through `..` or a symbolic link is
//! refused, and the result must lie under the user's home directory, the bridge's staging
//! directory, or a document registered for the current session.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Name of the directory the bridge and its clients stage documents in.
pub(crate) const STAGING_DIRECTORY: &str = "mathtype-rs-bridge";

/// How many registered documents one bridge keeps. The add-ins register the document they are
/// about to touch, so a handful of open documents covers ordinary use.
const REGISTERED_LIMIT: usize = 16;

/// Why a caller-named path was refused.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PathError {
    /// The path resolves outside every allowed root.
    Forbidden,
    /// The path is missing, malformed, or cannot be normalised.
    Invalid(String),
}

/// Create the bridge staging directory with owner-only access on Unix. The directory lives in
/// the system temporary directory, so another user could otherwise pre-create it or read the
/// documents staged there.
fn create_staging_directory(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path)
        .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?;
    if !metadata.is_dir() {
        return Err(format!("{} is not a directory", path.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
                .map_err(|error| format!("cannot restrict {}: {error}", path.display()))?;
        }
    }
    Ok(())
}

/// The directories and files a bridge session may touch.
pub(crate) struct PathPolicy {
    roots: Vec<PathBuf>,
    /// The staging directory as published in the discovery file. It stays uncanonicalised so a
    /// caller can save into it with the ordinary path syntax: on Windows, canonicalising adds
    /// the `\\?\` extended-length prefix, which some document hosts refuse in SaveAs.
    staging_public: PathBuf,
    registered: Mutex<Vec<PathBuf>>,
}

impl PathPolicy {
    /// Build the policy for this process: the user's home directory, the staging directory,
    /// and no registered documents yet.
    pub(crate) fn resolve() -> Result<PathPolicy, String> {
        let data = crate::library::data_dir().ok_or_else(|| {
            "cannot resolve the user data directory for the bridge staging".to_owned()
        })?;
        let staging = data.join(STAGING_DIRECTORY);
        create_staging_directory(&staging)?;
        Ok(PathPolicy::new(home_directory(), staging))
    }

    /// The staging directory this policy allows, for the discovery file.
    pub(crate) fn staging(&self) -> &Path {
        &self.staging_public
    }

    /// A policy with explicit roots. The home directory and the staging directory are
    /// canonicalised when they exist; the staging path kept for the discovery file is the one
    /// the caller passed in.
    pub(crate) fn new(home: Option<PathBuf>, staging: PathBuf) -> PathPolicy {
        let mut roots = Vec::new();
        if let Some(home) = home
            .as_deref()
            .and_then(|home| std::fs::canonicalize(home).ok())
        {
            roots.push(home);
        }
        let staging_public = staging.clone();
        let staging = std::fs::canonicalize(&staging).unwrap_or(staging);
        roots.push(staging);
        PathPolicy {
            roots,
            staging_public,
            registered: Mutex::new(Vec::new()),
        }
    }

    /// Register one existing docx as an allowed file for this session.
    pub(crate) fn register(&self, requested: &str) -> Result<PathBuf, PathError> {
        let path = std::fs::canonicalize(requested)
            .map_err(|error| PathError::Invalid(format!("cannot register {requested}: {error}")))?;
        let is_docx = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("docx"));
        if !is_docx {
            return Err(PathError::Invalid(
                "only a .docx document can be registered".to_owned(),
            ));
        }
        if !path.is_file() {
            return Err(PathError::Invalid(format!("{requested} is not a file")));
        }
        let mut registered = lock(&self.registered);
        registered.retain(|known| known != &path);
        registered.push(path.clone());
        if registered.len() > REGISTERED_LIMIT {
            registered.remove(0);
        }
        Ok(path)
    }

    /// Normalise a path the caller wants to read. The file itself must be readable, so
    /// canonicalisation resolves every symbolic link on the way.
    pub(crate) fn read(&self, requested: &str) -> Result<PathBuf, PathError> {
        let path = std::fs::canonicalize(requested)
            .map_err(|error| PathError::Invalid(format!("cannot read {requested}: {error}")))?;
        if self.allows(&path) {
            Ok(path)
        } else {
            Err(PathError::Forbidden)
        }
    }

    /// Normalise a path the caller wants to write. The parent directory is canonicalised and
    /// the final component is appended; a final component that is itself a symbolic link is
    /// refused, as is anything outside the allowed roots.
    pub(crate) fn write(&self, requested: &str) -> Result<PathBuf, PathError> {
        let requested_path = Path::new(requested);
        let Some(name) = requested_path.file_name() else {
            return Err(PathError::Invalid(format!(
                "cannot write {requested}: it names no file"
            )));
        };
        if name == "." || name == ".." {
            return Err(PathError::Invalid(format!(
                "cannot write {requested}: it names no file"
            )));
        }
        let parent = requested_path.parent().unwrap_or_else(|| Path::new("."));
        let parent = std::fs::canonicalize(parent)
            .map_err(|error| PathError::Invalid(format!("cannot write {requested}: {error}")))?;
        let path = parent.join(name);
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => return Err(PathError::Forbidden),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(PathError::Invalid(format!(
                    "cannot write {requested}: {error}"
                )));
            }
        }
        if self.allows(&path) {
            Ok(path)
        } else {
            Err(PathError::Forbidden)
        }
    }

    /// Whether `path` is under one of the roots or is one of the registered documents.
    fn allows(&self, path: &Path) -> bool {
        if self.roots.iter().any(|root| path.starts_with(root)) {
            return true;
        }
        lock(&self.registered).iter().any(|known| known == path)
    }
}

/// Lock the registry, taking the data even if a previous holder panicked.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The user's home directory, the way the platforms name it.
fn home_directory() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .or_else(
                || match (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH")) {
                    (Some(drive), Some(path)) => {
                        Some(PathBuf::from(drive).join(PathBuf::from(path)))
                    }
                    _ => None,
                },
            )
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A private directory outside the staging directory and outside the test home.
    fn private_directory(tag: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("mathtype-rs-policy-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("the test directory");
        std::fs::canonicalize(directory).expect("a canonical directory")
    }

    fn policy(staging: &Path) -> PathPolicy {
        PathPolicy::new(None, staging.to_path_buf())
    }

    #[test]
    fn the_discovery_staging_path_stays_as_the_caller_gave_it() {
        let directory =
            std::env::temp_dir().join(format!("mathtype-rs-policy-public-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("the staging directory");
        let policy = PathPolicy::new(None, directory.clone());
        assert_eq!(policy.staging(), directory.as_path());
        #[cfg(windows)]
        assert!(
            !policy.staging().to_string_lossy().starts_with(r"\\?\"),
            "{}",
            policy.staging().display()
        );
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_document_in_the_staging_directory_is_allowed() {
        let staging = private_directory("staging-ok");
        let path = staging.join("document.docx");
        std::fs::write(&path, b"docx").expect("stage the document");
        let policy = policy(&staging);
        assert_eq!(
            policy.read(path.to_str().expect("UTF-8")).expect("allowed"),
            path
        );
        assert_eq!(
            policy
                .write(path.to_str().expect("UTF-8"))
                .expect("allowed"),
            path
        );
        let _ = std::fs::remove_dir_all(&staging);
    }

    #[test]
    fn a_document_outside_every_root_is_forbidden() {
        let staging = private_directory("staging-denied");
        let outside = private_directory("outside-denied");
        let path = outside.join("document.docx");
        std::fs::write(&path, b"docx").expect("stage the document");
        let policy = policy(&staging);
        assert_eq!(
            policy.read(path.to_str().expect("UTF-8")),
            Err(PathError::Forbidden)
        );
        assert_eq!(
            policy.write(path.to_str().expect("UTF-8")),
            Err(PathError::Forbidden)
        );
        let _ = std::fs::remove_dir_all(&staging);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_out_of_the_staging_directory_is_forbidden() {
        let staging = private_directory("symlink-staging");
        let outside = private_directory("symlink-outside");
        let target = outside.join("document.docx");
        std::fs::write(&target, b"docx").expect("stage the document");
        let link = staging.join("link.docx");
        std::os::unix::fs::symlink(&target, &link).expect("make the link");
        let policy = policy(&staging);
        // Reading follows the link to the outside file and refuses it.
        assert_eq!(
            policy.read(link.to_str().expect("UTF-8")),
            Err(PathError::Forbidden)
        );
        let _ = std::fs::remove_dir_all(&staging);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_as_the_write_target_is_forbidden() {
        let staging = private_directory("write-link");
        let target = staging.join("target.docx");
        std::fs::write(&target, b"docx").expect("stage the document");
        let link = staging.join("link.docx");
        std::os::unix::fs::symlink(&target, &link).expect("make the link");
        let policy = policy(&staging);
        assert_eq!(
            policy.write(link.to_str().expect("UTF-8")),
            Err(PathError::Forbidden)
        );
        let _ = std::fs::remove_dir_all(&staging);
    }

    #[test]
    fn a_registered_document_outside_the_roots_is_allowed() {
        let staging = private_directory("register-staging");
        let outside = private_directory("register-outside");
        let path = outside.join("document.docx");
        std::fs::write(&path, b"docx").expect("stage the document");
        let policy = policy(&staging);
        assert_eq!(
            policy.read(path.to_str().expect("UTF-8")),
            Err(PathError::Forbidden)
        );
        assert_eq!(
            policy
                .register(path.to_str().expect("UTF-8"))
                .expect("registered"),
            path
        );
        assert_eq!(
            policy.read(path.to_str().expect("UTF-8")).expect("allowed"),
            path
        );
        assert_eq!(
            policy
                .write(path.to_str().expect("UTF-8"))
                .expect("allowed"),
            path
        );
        let _ = std::fs::remove_dir_all(&staging);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn only_existing_docx_files_can_be_registered() {
        let staging = private_directory("register-shape");
        let policy = policy(&staging);
        let text = staging.join("notes.txt");
        std::fs::write(&text, b"text").expect("stage the file");
        assert!(matches!(
            policy.register(text.to_str().expect("UTF-8")),
            Err(PathError::Invalid(_))
        ));
        let missing = staging.join("missing.docx");
        assert!(matches!(
            policy.register(missing.to_str().expect("UTF-8")),
            Err(PathError::Invalid(_))
        ));
        let _ = std::fs::remove_dir_all(&staging);
    }

    #[test]
    fn the_oldest_registration_is_dropped_when_the_limit_is_reached() {
        let staging = private_directory("register-limit");
        let outside = private_directory("register-limit-docs");
        let policy = policy(&staging);
        let mut first = None;
        for index in 0..=REGISTERED_LIMIT {
            let path = outside.join(format!("document-{index}.docx"));
            std::fs::write(&path, b"docx").expect("stage the document");
            policy
                .register(path.to_str().expect("UTF-8"))
                .expect("registered");
            first.get_or_insert(path);
        }
        let first = first.expect("the first path");
        assert_eq!(
            policy.read(first.to_str().expect("UTF-8")),
            Err(PathError::Forbidden)
        );
        let last = outside.join(format!("document-{REGISTERED_LIMIT}.docx"));
        assert!(policy.read(last.to_str().expect("UTF-8")).is_ok());
        let _ = std::fs::remove_dir_all(&staging);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[cfg(unix)]
    #[test]
    fn the_staging_directory_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let staging = private_directory("staging-private");
        create_staging_directory(&staging).expect("the staging directory");
        let mode = std::fs::metadata(&staging)
            .expect("the directory metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(
            mode, 0o700,
            "the staging directory must not be readable by others"
        );
        let _ = std::fs::remove_dir_all(&staging);
    }

    #[test]
    fn a_write_into_a_missing_parent_is_invalid() {
        let staging = private_directory("missing-parent");
        let policy = policy(&staging);
        let path = staging.join("missing").join("document.docx");
        assert!(matches!(
            policy.write(path.to_str().expect("UTF-8")),
            Err(PathError::Invalid(_))
        ));
        let _ = std::fs::remove_dir_all(&staging);
    }
}
