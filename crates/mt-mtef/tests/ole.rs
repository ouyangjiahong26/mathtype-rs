//! Taking an equation in and out of the compound file around it.

use std::io::{Cursor, Read, Write};

use cfb::CompoundFile;
use mt_core::{Math, Node};
use mt_mtef::{create_ole, is_package_wrapped, parse, read_from_ole, write_into_ole};

// The writer carries a loss report; these fixtures assert the bytes alone.
fn write(math: &Math) -> Vec<u8> {
    mt_mtef::write(math).into_value()
}

/// The equation stream a document embeds.
const EQUATION_STREAM: &str = "ObjectPool/1/Equation Native";
/// Another stream the object holds, which must survive an equation being replaced.
const OTHER_STREAM: &str = "ObjectPool/1/Data";
/// What that other stream holds.
const OTHER_CONTENTS: &[u8] = b"a stream that is not an equation";

fn equation(text: char) -> Math {
    Math::new(Node::row([Node::variable(text), Node::variable('x')]))
}

/// Build a compound file holding an equation, the way a document embeds one.
fn document(math: &Math) -> Vec<u8> {
    let mut file =
        CompoundFile::create(Cursor::new(Vec::new())).expect("a compound file is created");
    file.create_storage("ObjectPool")
        .expect("the object storage is created");
    file.create_storage("ObjectPool/1")
        .expect("the object's own storage is created");
    {
        let mut stream = file
            .create_stream(EQUATION_STREAM)
            .expect("the equation stream is created");
        stream
            .write_all(&write(math))
            .expect("the equation is written");
    }
    {
        let mut stream = file
            .create_stream(OTHER_STREAM)
            .expect("the other stream is created");
        stream
            .write_all(OTHER_CONTENTS)
            .expect("the other stream is written");
    }
    file.flush().expect("the compound file is flushed");
    file.into_inner().into_inner()
}

/// Names of the streams a compound file holds, in code point order.
fn stream_names(ole: &[u8]) -> Vec<String> {
    let file = CompoundFile::open(Cursor::new(ole.to_vec())).expect("the compound file opens");
    let mut names: Vec<String> = file
        .walk()
        .filter(|entry| entry.is_stream())
        .map(|entry| entry.name().to_owned())
        .collect();
    names.sort();
    names
}

fn contents(ole: &[u8], path: &str) -> Vec<u8> {
    let mut file = CompoundFile::open(Cursor::new(ole.to_vec())).expect("the compound file opens");
    let mut stream = file.open_stream(path).expect("the stream opens");
    let mut contents = Vec::new();
    stream.read_to_end(&mut contents).expect("the stream reads");
    contents
}

#[test]
fn reads_the_equation_of_a_compound_file() {
    let math = equation('a');
    let ole = document(&math);

    let stream = read_from_ole(&ole)
        .expect("the compound file reads")
        .expect("it holds an equation");
    let body = mt_mtef::Stream::split(&stream)
        .expect("the stream splits")
        .body;
    assert_eq!(parse(&stream).expect("the equation reads"), math);
    assert_eq!(
        body.first(),
        Some(&5),
        "the equation stream starts at the version byte"
    );
}

#[test]
fn replaces_the_equation_of_a_compound_file() {
    let ole = document(&equation('a'));
    let replacement = equation('b');

    let updated = write_into_ole(&ole, &write(&replacement)).expect("the equation is replaced");

    let stream = read_from_ole(&updated)
        .expect("the updated file reads")
        .expect("it holds an equation");
    assert_eq!(parse(&stream).expect("the new equation reads"), replacement);
    assert_eq!(
        contents(&updated, OTHER_STREAM),
        OTHER_CONTENTS,
        "the other stream is untouched"
    );
    assert_eq!(
        contents(&updated, "ObjectPool/1/Equation Native"),
        write(&replacement),
        "the equation stream holds the new equation",
    );

    // Replacing an equation in a file that holds none is an error.
    let mut empty =
        CompoundFile::create(Cursor::new(Vec::new())).expect("a compound file is created");
    empty
        .create_storage("ObjectPool")
        .expect("the storage is created");
    {
        let mut stream = empty
            .create_stream("ObjectPool/Data")
            .expect("a stream is created");
        stream
            .write_all(b"not an equation")
            .expect("the stream is written");
    }
    empty.flush().expect("the compound file is flushed");
    let plain = empty.into_inner().into_inner();

    assert!(read_from_ole(&plain).is_err());
    assert!(write_into_ole(&plain, &write(&equation('c'))).is_err());
}

/// The object WPS writes when it saves a document: `\x03ObjInfo` and a `package` stream at the
/// top level, the package itself a compound file holding the equation.
fn package_wrapped() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/package-wrapped.ole"),
    )
    .expect("the wrapped object")
}

/// A compound file holding `inner` as its `package` stream, the way a host wraps an object.
fn wrap_in_package(inner: &[u8]) -> Vec<u8> {
    let mut file = CompoundFile::create(Cursor::new(Vec::new())).expect("a compound file");
    let streams: [(&str, &[u8]); 2] = [
        ("\u{3}ObjInfo", &[0x00, 0x00, 0x03, 0x00, 0x04, 0x00]),
        ("package", inner),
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

/// The fixture's equation is readable through the wrapper around it.
#[test]
fn reads_the_equation_inside_a_package_wrapper() {
    let stream = read_from_ole(&package_wrapped())
        .expect("the wrapper reads")
        .expect("it holds an equation");
    let math = parse(&stream).expect("the equation reads");
    assert_eq!(
        mt_tex::to_latex(&math).value,
        "1\\times 10^{\\mathbin {−}9}"
    );
}

/// A host-wrapped object reports the wrapper, while a fresh object, a direct equation stream
/// and bytes that are not a compound file do not.
#[test]
fn reports_whether_an_object_is_package_wrapped() {
    let fresh = create_ole(&write(&equation('a'))).expect("a fresh compound file");
    assert!(!is_package_wrapped(&fresh), "a fresh object is not wrapped");
    assert!(
        is_package_wrapped(&package_wrapped()),
        "a package stream over the equation is wrapped"
    );
    assert!(
        is_package_wrapped(&wrap_in_package(&fresh)),
        "a package stream written over a fresh object is wrapped"
    );
    assert!(
        !is_package_wrapped(b"not a compound file"),
        "plain bytes are not a wrapped object"
    );
}

/// Bytes that are not a compound file are left to the caller as a bare stream.
#[test]
fn bytes_that_are_not_a_compound_file_are_not_an_object() {
    assert_eq!(
        read_from_ole(b"not a compound file").expect("not a compound file reads"),
        None
    );
}

/// A compound file with no equation at either level says so, naming where it looked, rather
/// than being reported as a broken stream header.
#[test]
fn a_compound_file_without_an_equation_says_where_it_looked() {
    let error = read_from_ole(&wrap_in_package(b"not an equation"))
        .expect_err("a file without an equation is not an object");
    let message = error.to_string();
    assert!(message.contains("no equation stream"), "{message}");
    assert!(message.contains("top level"), "{message}");
    assert!(message.contains("package"), "{message}");

    let mut plain = CompoundFile::create(Cursor::new(Vec::new())).expect("a compound file");
    {
        let mut stream = plain.create_stream("Data").expect("a stream");
        stream.write_all(b"not an equation").expect("written");
    }
    plain.flush().expect("flushed");
    let plain = plain.into_inner().into_inner();
    let error = read_from_ole(&plain).expect_err("a file without an equation is not an object");
    assert!(error.to_string().contains("no equation stream"));
}

/// Replacing the equation of a wrapped object rewrites the stream inside the package and keeps
/// everything else, so the host still finds the object the shape it saved.
#[test]
fn rewriting_keeps_the_package_wrapper() {
    let wrapped = package_wrapped();
    let replacement = write(&equation('b'));

    let updated = write_into_ole(&wrapped, &replacement).expect("the equation is replaced");

    assert_eq!(
        stream_names(&updated),
        ["\u{3}ObjInfo", "package"],
        "the top level keeps the wrapper"
    );
    assert_eq!(
        contents(&updated, "\u{3}ObjInfo"),
        contents(&wrapped, "\u{3}ObjInfo"),
        "the object info beside the package is untouched"
    );
    assert_eq!(
        root_clsid(&updated),
        root_clsid(&wrapped),
        "the root storage keeps its class"
    );
    let inner_ole = contents(&updated, "package");
    assert_eq!(
        &inner_ole[..8],
        b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1",
        "the package is still a compound file"
    );
    assert_eq!(
        stream_names(&inner_ole),
        [
            "\u{1}CompObj",
            "\u{1}Ole",
            "\u{3}ObjInfo",
            "Equation Native"
        ],
        "the inner streams keep their names"
    );
    assert_eq!(
        contents(&inner_ole, "Equation Native"),
        replacement,
        "the inner equation is the new one"
    );
    for name in ["\u{1}CompObj", "\u{1}Ole", "\u{3}ObjInfo"] {
        assert_eq!(
            contents(&inner_ole, name),
            contents(&package_inner(&wrapped), name),
            "{name} is untouched"
        );
    }

    assert_eq!(
        read_from_ole(&updated).expect("the updated wrapper reads"),
        Some(replacement),
        "the wrapper reads back the new equation"
    );
}

/// The class identifier of a compound file's root storage.
fn root_clsid(ole: &[u8]) -> [u8; 16] {
    let file = CompoundFile::open(Cursor::new(ole.to_vec())).expect("the compound file opens");
    file.entry("/")
        .expect("a root storage")
        .clsid()
        .as_bytes()
        .to_owned()
}

/// A compound file holding one `package` stream per named storage, so a test can carry several.
fn packages_in_storages(packages: &[(&str, &[u8])]) -> Vec<u8> {
    let mut file = CompoundFile::create(Cursor::new(Vec::new())).expect("a compound file");
    for (storage, contents) in packages {
        file.create_storage(storage).expect("a storage");
        let mut stream = file
            .create_stream(format!("{storage}/package"))
            .expect("a package stream");
        stream.write_all(contents).expect("the package is written");
    }
    file.flush().expect("the compound file is flushed");
    file.into_inner().into_inner()
}

/// A package stream that is not a compound file, or holds no equation, is passed over for the
/// next one, when reading and when rewriting.
#[test]
fn reads_past_packages_that_hold_no_equation() {
    let stream = write(&equation('q'));
    let wrapped = create_ole(&stream).expect("a compound file");
    let raw = b"not a compound file".to_vec();
    let empty = wrap_in_package(b"not an equation");
    let ole = packages_in_storages(&[("raw", &raw), ("empty", &empty), ("wrapped", &wrapped)]);

    assert_eq!(
        read_from_ole(&ole).expect("the packages read"),
        Some(stream),
        "the equation is found past the packages without one"
    );

    let replacement = write(&equation('r'));
    let updated = write_into_ole(&ole, &replacement).expect("the equation is replaced");
    assert_eq!(
        read_from_ole(&updated).expect("the updated packages read"),
        Some(replacement),
        "the replacement lands in the package that holds the equation"
    );
    assert_eq!(
        contents(&updated, "raw/package"),
        raw,
        "the package that is not a compound file is untouched"
    );
    assert_eq!(
        contents(&updated, "empty/package"),
        empty,
        "the package without an equation is untouched"
    );
}

/// Rewriting reaches an equation wrapped in two packages and keeps both wrappers.
#[test]
fn rewriting_keeps_two_package_wrappers() {
    let stream = write(&equation('a'));
    let inner = create_ole(&stream).expect("a compound file");
    let object = wrap_in_package(&wrap_in_package(&inner));

    let replacement = write(&equation('z'));
    let updated = write_into_ole(&object, &replacement).expect("the equation is replaced");

    assert_eq!(
        read_from_ole(&updated).expect("the updated object reads"),
        Some(replacement),
        "the equation two packages down is replaced"
    );
    assert_eq!(
        stream_names(&updated),
        ["\u{3}ObjInfo", "package"],
        "the outer wrapper stays"
    );
    assert_eq!(
        stream_names(&contents(&updated, "package")),
        ["\u{3}ObjInfo", "package"],
        "the inner wrapper stays"
    );
}

/// The inner compound file of a wrapped object.
fn package_inner(wrapped: &[u8]) -> Vec<u8> {
    contents(wrapped, "package")
}

/// A package nested past the reader's limit is refused instead of recursed into forever.
#[test]
fn packages_nested_past_the_limit_are_refused() {
    let mut object = create_ole(&write(&equation('a'))).expect("a compound file");
    for _ in 0..8 {
        object = wrap_in_package(&object);
    }
    let error = read_from_ole(&object).expect_err("too deep");
    assert!(
        error.to_string().contains("nest"),
        "the error names the nesting: {error}"
    );
    let error = write_into_ole(&object, &write(&equation('b'))).expect_err("too deep");
    assert!(
        error.to_string().contains("nest"),
        "writing names the nesting too: {error}"
    );
}
