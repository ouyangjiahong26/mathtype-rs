# mt-mtef

[![crates.io](https://img.shields.io/crates/v/mt-mtef.svg)](https://crates.io/crates/mt-mtef)
[![docs.rs](https://docs.rs/mt-mtef/badge.svg)](https://docs.rs/mt-mtef)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-mtef/README_zh.md)

Reader and writer for the MTEF equation stream embedded in document objects. The stream is an object header, a version byte and a sequence of records. The `Equation Native` stream in a Word document sits inside an OLE compound file. `parse` and `write` handle the complete stream, while `parse_bare` and `write_bare` handle only the records after the version byte.

## Installation

```bash
cargo add mt-mtef
```

## Usage

```rust
use mt_core::{Math, Node};
use mt_mtef::{parse, write};

let math = Math::new(Node::row([Node::variable('x')]));
let stream = write(&math).value;
let back = parse(&stream).unwrap();
assert_eq!(back.body.slot_count(), 1);
```

## OLE compound files

`read_from_ole` and `write_into_ole` move the stream in and out of a compound file, and `create_ole` builds the smallest compound file around a fresh stream. `Stream::split` separates a stream into its object header and equation data. Joining them again keeps the rest of the header as it was.

## Scope

The reader handles version 5 streams. Unknown records are skipped by their own length and counted in the report as `skipped` and `lost`, without stopping the parse. `read` returns `Parsed`, whose `header` carries the platform, product, font definitions, encodings and equation preferences, and whose `report` carries the record counts.

The crate does not open Word documents and does not decide where an object sits in a document or how large it is.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-mtef](https://docs.rs/mt-mtef).
