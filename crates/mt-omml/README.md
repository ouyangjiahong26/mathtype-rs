# mt-omml

[![crates.io](https://img.shields.io/crates/v/mt-omml.svg)](https://crates.io/crates/mt-omml)
[![docs.rs](https://docs.rs/mt-omml/badge.svg)](https://docs.rs/mt-omml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-omml/README_zh.md)

Office Math reader and writer for `mt-core`, the equation language Word and PowerPoint use. `parse` reads an `<m:oMath>` or `<m:oMathPara>` fragment. `write` returns an `<m:oMath>` fragment, and `write_paragraph` wraps it in `<m:oMathPara>` with a justification.

## Installation

```bash
cargo add mt-omml
```

## Usage

```rust
use mt_omml::{parse, write};

let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>"#;
let math = parse(xml).unwrap();
let out = write(&math);
assert!(out.value.contains("<m:oMath"));
```

## Scope

OMML is built from runs, so it cannot express everything the equation tree can. The output of `write` reads back through `parse`, with the differences listed as canonical forms in the crate documentation. For example, OMML has no row element, so a row with exactly one item reads back as that item. A font face with no `m:scr` value reads back upright.

The crate does not handle fields, paragraph styles or document packages. Written fragments declare the `m:` namespace and can be pasted into a Word document.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-omml](https://docs.rs/mt-omml).
