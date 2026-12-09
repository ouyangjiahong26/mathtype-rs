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

One editing session has one writer of `word/document.xml`. Which entry point fits depends on who the writer is.

### Batch processing and command-line tools

When nothing else edits the document while this crate holds it, open it, edit it, write it back and pass the result on:

```rust
use mt_docx::Document;

let bytes = std::fs::read("paper.docx")?;
let document = Document::open(&bytes)?;
println!("{} formulas", document.equations().len());
let edited = document.into_bytes()?;
std::fs::write("paper-edited.docx", edited)?;
```

### A host that already has an editor

The host is the writer of the main part, so it does not use the write-back above. The index is a byte range into the copy this crate scanned, and a write-back would overwrite whatever the host saved since. The host locates the object in its own document tree and moves the equation through the converters alone:

```rust
use mt_mtef::{parse, read_from_ole, write, write_into_ole};

// `object` is the bytes of the part the object's `o:OLEObject` relationship names,
// `word/embeddings/oleObject1.bin` for instance.
let stream = read_from_ole(&object)?.expect("an equation");
let fragment = mt_omml::write(&parse(&stream)?).value;
// The host puts the fragment into its own document.xml and edits it there, then:
let math = mt_omml::parse(&fragment)?;
let object = write_into_ole(&object, &write(&math).value)?;
```

`tests/host_roundtrip.rs` of `mt-omml` walks this path end to end: untouched parts keep their bytes, the object keeps its preview relationship, and the test links neither this crate nor `zip`. The rule and the alternatives it rejects are in ADR 0021, `docs/adr/0021-single-writer-of-the-main-part.md` in the repository.

### The read-only index

`editor` is on by default and is the container half: opening a `.docx`, editing it and writing it back, with `zip`, `mt-mtef` and `mt-omml`. A host that wants positions without parsing the markup itself turns the feature off and hands the main part's text to `scan`. Without the feature this crate is the light index alone and never writes a part:

```bash
cargo add mt-docx --no-default-features
```

```rust
use mt_docx::{Block, Item, scan};

let xml = std::fs::read_to_string("word/document.xml")?;
for block in scan(&xml)?.blocks {
    let Block::Paragraph(paragraph) = block else { continue };
    for item in &paragraph.items {
        let Item::Object { range, preview_range, preview_rel_id, extent_twips, .. } = item else {
            continue;
        };
        // `range` and `preview_range` are byte ranges into `xml`, `preview_rel_id` names the
        // preview picture, and `extent_twips` is the object's natural size.
    }
}
```

Without the feature the crate's dependencies are `mt-core` and `quick-xml`: `zip`, `cfb`, `mt-mtef` and `mt-omml` are not compiled.

## Design

- The crate does not build a complete document model. Headings, lists, tables and fields stay in their original byte ranges, and every untouched part of the container is written back byte for byte.
- Office Math markup comes straight from the document and is parsed with `mt-omml`.
- Embedded objects are OLE compound files under `word/embeddings/`. Their equation stream is read and written with `mt-mtef`. Replacing an equation edits only the `Equation Native` stream and keeps the other streams in the compound file.
- `Document::replace` changes one item at a time. `Document::insert_field` and `Document::insert_omath` splice fields and formula markup next to a formula.
- The write-back is for batch processing. A host that already has an editor is the writer of the main part and does not call it.

## Scope

The crate does not interpret fields, rebuild styles or handle page layout. It exists so that edits around formulas leave the rest of the document intact, not to provide a general docx editing API. The public API has been frozen since 1.1.0.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-docx](https://docs.rs/mt-docx).
