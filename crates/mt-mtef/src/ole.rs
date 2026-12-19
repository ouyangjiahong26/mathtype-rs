//! Taking the equation stream in and out of the compound file around it.
//!
//! A document embeds an equation as a compound file — `word/embeddings/oleObject1.bin` in a
//! Word file, for instance — whose equation lives in a stream called `Equation Native`, usually
//! inside the object's own storage. Both functions here work on the bytes of that compound
//! file, so they can be used on a whole embedded object.

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use cfb::CompoundFile;
use uuid::Uuid;

use crate::MtefError;

/// Stream names an equation is stored under, most specific first. The trailing name is what the
/// equation editor's own objects use in place of a full name.
const STREAM_NAMES: [&str; 3] = ["Equation Native", "EquationNative", "Equation"];

/// The stream a host puts around an object when it re-saves it as an OLE package. The stream's
/// contents are another compound file, which holds the equation.
const PACKAGE_STREAM: &str = "package";

/// How many `package` streams the reader and writer follow before they stop. Real objects carry
/// one; the limit keeps a crafted file from nesting them without bound.
const MAX_PACKAGE_DEPTH: usize = 4;

/// The first bytes of a compound file, [MS-CFB] section 2.2.
const COMPOUND_FILE_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// The equation stream of a compound file, or `None` when the bytes are not a compound file at
/// all and the caller may read them as a bare stream.
///
/// A host may wrap the object in a `package` stream that is itself a compound file; the equation
/// is then found inside it. A compound file that holds no equation at any level is an error, not
/// a bare stream.
pub fn read_from_ole(bytes: &[u8]) -> Result<Option<Vec<u8>>, MtefError> {
    if !is_compound_file(bytes) {
        return Ok(None);
    }
    let mut compound = CompoundFile::open(Cursor::new(bytes)).map_err(ole_error)?;
    read_equation(&mut compound, 0).map(Some)
}

/// Replace the equation stream of a compound file, leaving its other streams untouched.
///
/// The stream is replaced in the compound file that actually holds it: for an object a host
/// wrapped in a `package` stream, the package is rewritten around the updated inner file, so the
/// object keeps the shape it was saved in. The equation keeps its place in its file, so the
/// object that refers to it still finds it.
pub fn write_into_ole(ole: &[u8], stream: &[u8]) -> Result<Vec<u8>, MtefError> {
    let mut compound = CompoundFile::open(Cursor::new(ole.to_vec())).map_err(ole_error)?;
    if !write_equation(&mut compound, stream, 0)? {
        return Err(MtefError::NoEquationStream);
    }
    compound.flush().map_err(ole_error)?;
    Ok(compound.into_inner().into_inner())
}

/// Whether a compound file keeps its equation inside a `package` stream rather than at the top
/// level, the shape a host such as WPS gives an embedded object when it saves a document.
///
/// A file that is not a compound file, or that holds a stream [`STREAM_NAMES`] names at the top
/// level, is not wrapped.
pub fn is_package_wrapped(bytes: &[u8]) -> bool {
    if !is_compound_file(bytes) {
        return false;
    }
    let Ok(compound) = CompoundFile::open(Cursor::new(bytes)) else {
        return false;
    };
    equation_stream(&compound).is_none() && !package_streams(&compound).is_empty()
}

/// Build a fresh compound file holding `stream` as its equation, with the bookkeeping MathType
/// writes around it.
///
/// Word decides which server opens an embedded object from the root storage's class identifier
/// and the `CompObj` stream. An object carrying only `Equation Native` looks like an Equation
/// Editor 3.0 object, and Word offers to convert it. MathType 7's own objects carry class
/// `0002CE03-0000-0000-C000-000000000046` and the three streams beside the equation:
/// `\x01Ole` (the object header), `\x01CompObj` (the class and ProgID) and `\x03ObjInfo`.
pub fn create_ole(stream: &[u8]) -> Result<Vec<u8>, MtefError> {
    let mut compound = CompoundFile::create(Cursor::new(Vec::new())).map_err(ole_error)?;
    let comp_obj = comp_obj_stream();
    let streams: [(&str, &[u8]); 4] = [
        (STREAM_OLE, &OLE_STREAM),
        (STREAM_COMPOBJ, &comp_obj),
        (STREAM_OBJINFO, &OBJ_INFO),
        (STREAM_NAMES[0], stream),
    ];
    for (name, contents) in streams {
        let mut target = compound
            .create_stream(std::path::Path::new(name))
            .map_err(ole_error)?;
        target.write_all(contents).map_err(ole_error)?;
        target.flush().map_err(ole_error)?;
    }
    compound
        .set_storage_clsid(std::path::Path::new("/"), MATHTYPE_CLSID)
        .map_err(ole_error)?;
    compound.flush().map_err(ole_error)?;
    Ok(compound.into_inner().into_inner())
}

/// MathType 7's class identifier, the one its own embedded objects declare on the root storage.
const MATHTYPE_CLSID: Uuid = Uuid::from_u128(0x0002_ce03_0000_0000_c000_0000_0000_0046);

/// Names of the streams MathType writes beside the equation.
const STREAM_OLE: &str = "\u{1}Ole";
const STREAM_COMPOBJ: &str = "\u{1}CompObj";
const STREAM_OBJINFO: &str = "\u{3}ObjInfo";

/// The `\x01Ole` stream: the version, flags and reserved words Word reads for an embedded OLE
/// object.
const OLE_STREAM: [u8; 20] = [
    0x01, 0x00, 0x00, 0x02, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00,
];

/// The `\x03ObjInfo` stream: the object's type and the byte order of its data.
const OBJ_INFO: [u8; 6] = [0x00, 0x00, 0x03, 0x00, 0x04, 0x00];

/// The `\x01CompObj` stream as MathType 7 writes it: a class identifier, then the user type, the
/// clipboard format and the ProgID, each with its length.
fn comp_obj_stream() -> Vec<u8> {
    let mut out = Vec::with_capacity(105);
    // The OLE stream header, MathType's class identifier and an empty clipboard format.
    out.extend_from_slice(&[
        0x01, 0x00, 0xfe, 0xff, 0x03, 0x0a, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x03, 0xce, 0x02,
        0x00, 0x00, 0x00, 0x00, 0x00, 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
    ]);
    for text in [
        "MathType 7.0 Equation\0",
        "MathType EF\0",
        "Equation.DSMT4\0",
    ] {
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    }
    // The clipboard format's identifier and reserved padding.
    out.extend_from_slice(&[
        0xf4, 0x39, 0xb2, 0x71, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00,
    ]);
    out
}

/// The path of the equation stream of a compound file.
fn equation_stream<F>(compound: &CompoundFile<F>) -> Option<PathBuf> {
    compound
        .walk()
        .filter(|entry| entry.is_stream())
        .map(|entry| entry.path().to_path_buf())
        .find(|path| {
            STREAM_NAMES
                .iter()
                .any(|candidate| stream_name_is(path, candidate))
        })
}

/// The paths of the `package` streams of a compound file.
fn package_streams<F>(compound: &CompoundFile<F>) -> Vec<PathBuf> {
    compound
        .walk()
        .filter(|entry| entry.is_stream())
        .map(|entry| entry.path().to_path_buf())
        .filter(|path| stream_name_is(path, PACKAGE_STREAM))
        .collect()
}

fn stream_name_is(path: &Path, name: &str) -> bool {
    path.file_name()
        .and_then(|file| file.to_str())
        .is_some_and(|file| file.eq_ignore_ascii_case(name))
}

/// A compound file held in a `package` stream, with the stream it came from.
type PackagedFile = (PathBuf, CompoundFile<Cursor<Vec<u8>>>);

/// The compound files held in the `package` streams of a compound file. Refuses to descend past
/// [`MAX_PACKAGE_DEPTH`].
fn package_compounds<F>(
    compound: &mut CompoundFile<F>,
    depth: usize,
) -> Result<Vec<PackagedFile>, MtefError>
where
    F: Read + std::io::Seek,
{
    let mut inner_files = Vec::new();
    for path in package_streams(compound) {
        let mut wrapped = Vec::new();
        compound
            .open_stream(&path)
            .map_err(ole_error)?
            .read_to_end(&mut wrapped)
            .map_err(ole_error)?;
        if is_compound_file(&wrapped) {
            let inner = CompoundFile::open(Cursor::new(wrapped)).map_err(ole_error)?;
            inner_files.push((path, inner));
        }
    }
    if !inner_files.is_empty() && depth >= MAX_PACKAGE_DEPTH {
        return Err(MtefError::Ole(format!(
            "the package streams nest deeper than {MAX_PACKAGE_DEPTH} levels"
        )));
    }
    Ok(inner_files)
}

/// Read the equation of a compound file, looking inside `package` streams when it holds none.
fn read_equation<F>(compound: &mut CompoundFile<F>, depth: usize) -> Result<Vec<u8>, MtefError>
where
    F: Read + std::io::Seek,
{
    if let Some(path) = equation_stream(compound) {
        let mut contents = Vec::new();
        compound
            .open_stream(&path)
            .map_err(ole_error)?
            .read_to_end(&mut contents)
            .map_err(ole_error)?;
        return Ok(contents);
    }
    for (_, mut inner) in package_compounds(compound, depth)? {
        match read_equation(&mut inner, depth + 1) {
            Ok(equation) => return Ok(equation),
            Err(MtefError::NoEquationStream) => continue,
            Err(error) => return Err(error),
        }
    }
    Err(MtefError::NoEquationStream)
}

/// Replace the equation of a compound file in the file that holds it. `Ok(false)` means the
/// compound file holds no equation at any level.
fn write_equation<F>(
    compound: &mut CompoundFile<F>,
    equation: &[u8],
    depth: usize,
) -> Result<bool, MtefError>
where
    F: Read + Write + std::io::Seek,
{
    if let Some(path) = equation_stream(compound) {
        let mut target = compound.create_stream(&path).map_err(ole_error)?;
        target.write_all(equation).map_err(ole_error)?;
        target.flush().map_err(ole_error)?;
        return Ok(true);
    }
    for (path, mut inner) in package_compounds(compound, depth)? {
        if !write_equation(&mut inner, equation, depth + 1)? {
            continue;
        }
        inner.flush().map_err(ole_error)?;
        let rewritten = inner.into_inner().into_inner();
        let mut target = compound.create_stream(&path).map_err(ole_error)?;
        target.write_all(&rewritten).map_err(ole_error)?;
        target.flush().map_err(ole_error)?;
        return Ok(true);
    }
    Ok(false)
}

fn is_compound_file(bytes: &[u8]) -> bool {
    bytes.starts_with(&COMPOUND_FILE_MAGIC)
}

fn ole_error(error: std::io::Error) -> MtefError {
    MtefError::Ole(error.to_string())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// Names of the streams a compound file holds, in code point order.
    fn stream_names(ole: &[u8]) -> Vec<String> {
        let compound = CompoundFile::open(Cursor::new(ole.to_vec())).expect("a compound file");
        let mut names: Vec<String> = compound
            .walk()
            .filter(|entry| entry.is_stream())
            .map(|entry| entry.name().to_owned())
            .collect();
        names.sort();
        names
    }

    /// A fresh object is what Word and MathType expect of a MathType object: the class on the
    /// root storage, the bookkeeping streams, and the ProgID naming the server.
    #[test]
    fn created_object_carries_mathtype_identity() {
        let ole = create_ole(&[1, 2, 3, 4, 5]).expect("a fresh compound file");
        assert_eq!(
            stream_names(&ole),
            [
                "\u{1}CompObj",
                "\u{1}Ole",
                "\u{3}ObjInfo",
                "Equation Native"
            ]
        );

        let mut compound = CompoundFile::open(Cursor::new(ole.clone())).expect("a compound file");
        assert_eq!(
            *compound.entry("/").expect("a root storage").clsid(),
            uuid::Uuid::parse_str("0002CE03-0000-0000-C000-000000000046").expect("a known CLSID")
        );

        let mut comp_obj = Vec::new();
        compound
            .open_stream(Path::new("\u{1}CompObj"))
            .expect("a CompObj stream")
            .read_to_end(&mut comp_obj)
            .expect("readable");
        assert!(
            comp_obj
                .windows(b"Equation.DSMT4".len())
                .any(|window| window == b"Equation.DSMT4"),
            "the ProgID names the server MathType opens"
        );
        let mut obj_info = Vec::new();
        compound
            .open_stream(Path::new("\u{3}ObjInfo"))
            .expect("an ObjInfo stream")
            .read_to_end(&mut obj_info)
            .expect("readable");
        assert_eq!(obj_info, [0x00, 0x00, 0x03, 0x00, 0x04, 0x00]);
    }

    /// The bookkeeping streams are the bytes MathType 7 writes: a real object in the fixtures
    /// supplies the reference for all three.
    #[test]
    fn bookkeeping_streams_match_a_mathtype_object() {
        let reference =
            std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/ruler-line.ole"))
                .expect("the reference object");
        let fresh = create_ole(&[1, 2, 3]).expect("a fresh compound file");
        let read = |ole: &[u8], name: &str| -> Vec<u8> {
            let mut compound =
                CompoundFile::open(Cursor::new(ole.to_vec())).expect("a compound file");
            let mut contents = Vec::new();
            compound
                .open_stream(Path::new(name))
                .expect("a bookkeeping stream")
                .read_to_end(&mut contents)
                .expect("readable");
            contents
        };
        for name in ["\u{1}Ole", "\u{1}CompObj", "\u{3}ObjInfo"] {
            assert_eq!(
                read(&fresh, name),
                read(&reference, name),
                "{name} is the bytes MathType writes"
            );
        }
    }

    /// Rewriting the equation leaves the object's identity intact, so the host still opens it
    /// with MathType.
    #[test]
    fn rewriting_keeps_the_object_identity() {
        let ole = create_ole(&[1, 2, 3]).expect("a fresh compound file");
        let rewritten = write_into_ole(&ole, &[9, 9, 9]).expect("a rewritten file");
        assert_eq!(stream_names(&rewritten), stream_names(&ole));
        let original = CompoundFile::open(Cursor::new(ole)).expect("a compound file");
        let updated = CompoundFile::open(Cursor::new(rewritten.clone())).expect("a compound file");
        assert_eq!(
            updated.entry("/").expect("a root storage").clsid(),
            original.entry("/").expect("a root storage").clsid()
        );
        assert_eq!(
            read_from_ole(&rewritten).expect("readable"),
            Some(vec![9, 9, 9])
        );
    }

    /// A fresh compound file carries the stream it was built with, and a replacement keeps the
    /// stream readable.
    #[test]
    fn created_and_rewritten_files_round_trip() {
        let stream = vec![1, 2, 3, 4, 5];
        let ole = create_ole(&stream).expect("a fresh compound file");
        assert_eq!(read_from_ole(&ole).expect("readable"), Some(stream.clone()));

        let rewritten = write_into_ole(&ole, &[9, 9, 9]).expect("a rewritten file");
        assert_eq!(
            read_from_ole(&rewritten).expect("readable"),
            Some(vec![9, 9, 9])
        );
    }
}
