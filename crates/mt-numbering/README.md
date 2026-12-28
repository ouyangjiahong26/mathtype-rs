# mt-numbering

[![crates.io](https://img.shields.io/crates/v/mt-numbering.svg)](https://crates.io/crates/mt-numbering)
[![docs.rs](https://docs.rs/mt-numbering/badge.svg)](https://docs.rs/mt-numbering)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-numbering/README_zh.md)

Equation numbering and cross-references built from Word fields. The crate does not compute numbers. It writes SEQ and REF fields, and Word or another host with a field engine computes the text when fields update.

## Installation

```bash
cargo add mt-numbering
```

## Features

The default `editor` feature enables the document-level helpers that take an `mt_docx::Document` or convert equations through `mt-omml`. Disable default features for the fragment builders alone: the crate then depends only on `mt-core` and `quick-xml` and compiles neither `zip` nor `cfb`.

```toml
mt-numbering = { version = "1.7", default-features = false }
```

## Usage

```rust
use mt_numbering::{NumberStyle, Side, bookmark_name, numbered_paragraph};

let xml = numbered_paragraph(
    "<m:oMath/>",
    NumberStyle::Plain,
    Side::Right,
    &bookmark_name(1),
    1,
);
assert!(xml.contains("SEQ MTEqn"));
```

## How it works

- A number is one or more SEQ fields. `plain` spells `(n)`, `chapter` spells `(c.n)`, `section` spells `(c.s.n)`, and `paragraph` spells `(n)` and restarts at every Heading 1.
- A chapter or section break is a hidden paragraph that resets the chapter and equation counters. Numbering starts again after the break.
- A cross-reference is a REF field pointing at the `ZEqnNum` bookmark around the number. Updating fields refreshes the text.
- The style and side are stored in a hidden run inside the `MTNumberSettings` bookmark at the head of the document. They travel with the document and do not depend on a custom part.
- `enumerate` scans `word/document.xml` for numbered formulas, which insertion of references and renumbering build on.

## Scope

The output is OOXML fragments for the caller to insert. The crate does not open or save documents, interpret fields or update them. Correct numbers depend on the host updating fields when the document opens, repaginates or the user presses F9.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-numbering](https://docs.rs/mt-numbering).
