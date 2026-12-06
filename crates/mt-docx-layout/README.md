# mt-docx-layout

[![crates.io](https://img.shields.io/crates/v/mt-docx-layout.svg)](https://crates.io/crates/mt-docx-layout)
[![docs.rs](https://docs.rs/mt-docx-layout/badge.svg)](https://docs.rs/mt-docx-layout)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-docx-layout/README_zh.md)

Thesis layout presets applied to a document opened with `mt-docx`. A preset describes the page, body text, five heading levels, the chapter table, captions, bibliography and display-equation numbering. `apply` rewrites the document to match.

## Installation

```bash
cargo add mt-docx-layout
```

## Usage

```rust
use mt_docx::Document;
use mt_docx_layout::preset::builtin;

let bytes = std::fs::read("draft.docx")?;
let mut document = Document::open(&bytes)?;
let preset = builtin("school-thesis").expect("built-in preset");
mt_docx_layout::apply(&mut document, preset)?;
std::fs::write("thesis.docx", document.into_bytes()?)?;
```

## Presets

The built-in preset is `school-thesis`. A preset is INI-style text. `DocumentPreset::parse` reads it, omitted keys keep the built-in defaults, and `to_text` writes the same format back. `apply_with_equations` takes explicit tags for display equations in document order.

## Scope

The crate rewrites layout and numbering only. It does not parse LaTeX and does not call pandoc. Its input is an already opened `mt-docx` document. Equation numbers are `mt-numbering` fields, so the host computes the final text when it updates fields.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-docx-layout](https://docs.rs/mt-docx-layout).
