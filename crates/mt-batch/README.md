# mt-batch

[![crates.io](https://img.shields.io/crates/v/mt-batch.svg)](https://crates.io/crates/mt-batch)
[![docs.rs](https://docs.rs/mt-batch/badge.svg)](https://docs.rs/mt-batch)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-batch/README_zh.md)

Document-level batch conversion for formulas in Word documents. It plans the formulas to process, runs them one at a time and returns a report per item. Targets are LaTeX, MathML, Office Math, PNG pictures or MathType embedded objects.

## Installation

```bash
cargo add mt-batch
```

## Usage

```rust
use mt_batch::{Mode, Options, TargetFormat, run};

let bytes = std::fs::read("paper.docx")?;
let options = Options {
    format: TargetFormat::Latex,
    mode: Mode::Report,
    dpi: mt_batch::DEFAULT_DPI,
    size: mt_batch::DEFAULT_SIZE,
    export_dir: "out".into(),
    scope: None,
};
let outcome = run(&bytes, &options, &mut |_| true)?;
print!("{}", outcome.report.to_text());
```

The callback runs before each item. Returning `false` stops the run and keeps the items already completed.

## Modes

- `Mode::Report` leaves the document unchanged and lists every formula with its converted text.
- `Mode::Export` leaves the document unchanged and writes one product file per formula into `export_dir`.
- `Mode::Replace` rewrites the document, replacing each formula with the target form. Items are processed in reverse document order so an earlier edit never shifts the position of an item still pending.

## Target formats

`TargetFormat` accepts `latex`, `mathml`, `omath`, `png` and `ole`. An `ole` target is a document object, not a product file, so it can only be used in report or replace mode.

## Scope

`Options::validate` checks the DPI and font size against their allowed ranges. A failed item is recorded in the report and the run continues. `scope` restricts processing to a byte range of `word/document.xml`, which lets an add-in convert a selection.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-batch](https://docs.rs/mt-batch).
