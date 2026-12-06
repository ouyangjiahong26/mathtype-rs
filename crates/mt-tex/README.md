# mt-tex

[![crates.io](https://img.shields.io/crates/v/mt-tex.svg)](https://crates.io/crates/mt-tex)
[![docs.rs](https://docs.rs/mt-tex/badge.svg)](https://docs.rs/mt-tex)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-tex/README_zh.md)

The LaTeX math reader and writer for `mt-core`. It parses LaTeX math source into the equation tree and writes the tree back to LaTeX.

## Installation

```bash
cargo add mt-tex
```

## Usage

```rust
use mt_core::Node;
use mt_tex::{parse, to_latex};

let math = parse("\\frac{a}{b}").unwrap();
assert!(matches!(math.body.slot(0), Some(Node::Frac(_))));
assert_eq!(to_latex(&math).value, "\\frac{a}{b}");
```

`to_latex` returns `Written<String>`. `value` is the LaTeX text and `report` lists what the output does not carry, such as a recorded size or a positional offset on a subtree.

## Scope

The parser accepts math-mode input. It does not parse a complete `.tex` document, packages or environments. `parse` returns an error with a source position when it meets an unknown command. `named_operators` lists the function names the writer recognises, and the editor draws its new-equation function list from the same table.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-tex](https://docs.rs/mt-tex).
