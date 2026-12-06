# mt-docx

[![crates.io](https://img.shields.io/crates/v/mt-docx.svg)](https://crates.io/crates/mt-docx)
[![docs.rs](https://docs.rs/mt-docx/badge.svg)](https://docs.rs/mt-docx)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-docx/README_zh.md)

Reader, light index and fragment editor for the parts of a Word document that the equation tools touch. It scans `word/document.xml` once and records paragraphs, tables, text runs, Office Math, embedded objects, pictures and other content as byte ranges. An edit splices XML into those ranges and rescans. Unrecognised structure is never rebuilt.

## Installation

```bash
cargo add mt-docx
```

## Usage

```rust
use mt_docx::Document;

let bytes = std::fs::read("paper.docx")?;
let document = Document::open(&bytes)?;
println!("{} formulas", document.equations().len());
let edited = document.into_bytes()?;
std::fs::write("paper-edited.docx", edited)?;
```

## Design

- The crate does not build a complete document model. Headings, lists, tables and fields stay in their original byte ranges, and every untouched part of the container is written back byte for byte.
- Office Math markup comes straight from the document and is parsed with `mt-omml`.
- Embedded objects are OLE compound files under `word/embeddings/`. Their equation stream is read and written with `mt-mtef`. Replacing an equation edits only the `Equation Native` stream and keeps the other streams in the compound file.
- `Document::replace` changes one item at a time. `Document::insert_field` and `Document::insert_omath` splice fields and formula markup next to a formula.

## Scope

The crate does not interpret fields, rebuild styles or handle page layout. It exists so that edits around formulas leave the rest of the document intact, not to provide a general docx editing API. The public API has been frozen since 1.1.0.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-docx](https://docs.rs/mt-docx).
