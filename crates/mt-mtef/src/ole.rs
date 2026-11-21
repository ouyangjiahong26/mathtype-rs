//! Taking the equation stream in and out of the compound file around it.
//!
//! A document embeds an equation as a compound file — `word/embeddings/oleObject1.bin` in a
//! Word file, for instance — whose equation lives in a stream called `Equation Native`, usually
//! inside the object's own storage. Both functions here work on the bytes of that compound
//! file, so they can be used on a whole embedded object.

use std::io::{Cursor, Read, Write};
use std::path::PathBuf;

use cfb::CompoundFile;
use uuid::Uuid;

use crate::MtefError;

/// Stream names an equation is stored under, most specific first. The trailing name is what the
/// equation editor's own objects use in place of a full name.
const STREAM_NAMES: [&str; 3] = ["Equation Native", "EquationNative", "Equation"];

/// The equation stream of a compound file, or `None` when it holds none.
pub fn read_from_ole(bytes: &[u8]) -> Result<Option<Vec<u8>>, MtefError> {
    let mut compound = CompoundFile::open(Cursor::new(bytes)).map_err(ole_error)?;
    let Some(path) = equation_stream(&compound) else {
        return Ok(None);
    };
    let mut stream = compound.open_stream(&path).map_err(ole_error)?;
    let mut contents = Vec::new();
    stream.read_to_end(&mut contents).map_err(ole_error)?;
    Ok(Some(contents))
}

/// Replace the equation stream of a compound file, leaving its other streams untouched.
///
/// The stream keeps its place in the file, so the object that refers to it still finds it.
pub fn write_into_ole(ole: &[u8], stream: &[u8]) -> Result<Vec<u8>, MtefError> {
    let mut compound = CompoundFile::open(Cursor::new(ole.to_vec())).map_err(ole_error)?;
    let path = equation_stream(&compound)
        .ok_or_else(|| MtefError::Ole("the compound file holds no equation stream".to_owned()))?;
    {
        let mut target = compound.create_stream(&path).map_err(ole_error)?;
        target.write_all(stream).map_err(ole_error)?;
        target.flush().map_err(ole_error)?;
    }
    compound.flush().map_err(ole_error)?;
    Ok(compound.into_inner().into_inner())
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
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    STREAM_NAMES
                        .iter()
                        .any(|candidate| name.eq_ignore_ascii_case(candidate))
                })
        })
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
