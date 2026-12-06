# mt-mathml

[![crates.io](https://img.shields.io/crates/v/mt-mathml.svg)](https://crates.io/crates/mt-mathml)
[![docs.rs](https://docs.rs/mt-mathml/badge.svg)](https://docs.rs/mt-mathml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-mathml/README_zh.md)

Presentation MathML 3 reader and writer for `mt-core`. `parse` reads a MathML document into the equation tree, and `write` writes the tree back to MathML.

## Installation

```bash
cargo add mt-mathml
```

## Usage

```rust
use mt_mathml::{parse, write};

let math = parse("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>").unwrap();
let out = write(&math);
assert!(out.value.contains("<m:mi>x</m:mi>"));
```

## Scope

The crate handles Presentation MathML, not Content MathML. `parse` accepts documents with or without the `m:` prefix. The output of `write` reads back through `parse`, with the canonical forms listed in the crate documentation covering what the tree cannot express. For example, both double-bar delimiters read back as `Norm`, and an unmatched pair reads back as two custom characters.

The crate does not render formulas and does not handle document packages, style sheets or scripts.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-mathml](https://docs.rs/mt-mathml).
