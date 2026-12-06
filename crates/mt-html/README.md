# mt-html

[![crates.io](https://img.shields.io/crates/v/mt-html.svg)](https://crates.io/crates/mt-html)
[![docs.rs](https://docs.rs/mt-html/badge.svg)](https://docs.rs/mt-html)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-html/README_zh.md)

Export a Word document to a web page. Paragraphs, headings, tables, text styles and pictures become HTML. Formulas become inline MathML or PNG.

## Installation

```bash
cargo add mt-html
```

## Usage

```rust
use mt_docx::Document;
use mt_html::Options;

let bytes = std::fs::read("paper.docx")?;
let document = Document::open(&bytes)?;
let (page, losses) =
    mt_html::export_files(&document, &Options::default(), std::path::Path::new("out"))?;
println!("{} with {} losses", page.display(), losses.len());
```

## Outputs

`export` returns `Output`. `html` is the complete page, `media` holds the picture files the page refers to, and `losses` records what the formula writers could not carry. `export_files` writes `index.html` and a `media/` directory into the given directory.

`Options` controls four things. `math` chooses MathML or PNG, `embed` inlines pictures as data URIs for a single-file page, `script` selects the rendering script to inject, and `title` overrides the page title.

## Scope

The crate maps document structure, text styles, pictures and formulas. It does not reproduce Word page layout, themes or complex objects. A formula whose equation tree cannot be read degrades to nothing and is recorded in `losses`. Browsers render the MathML. PNG output serves hosts whose web view cannot.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-html](https://docs.rs/mt-html).
