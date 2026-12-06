# mt-core

[![crates.io](https://img.shields.io/crates/v/mt-core.svg)](https://crates.io/crates/mt-core)
[![docs.rs](https://docs.rs/mt-core/badge.svg)](https://docs.rs/mt-core)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-core/README_zh.md)

The equation model behind mathtype-rs. Parsers for LaTeX, MathML, OMML and MTEF build this tree, the editor moves a cursor through it and rewrites nodes, and layout and rendering read it. The crate defines data only. It does not parse, lay out or draw.

## Installation

```bash
cargo add mt-core
```

## Usage

```rust
use mt_core::{Math, Node, Path};

let mut equation = Math::new(Node::row([Node::variable('a')]));
equation.body.insert_at(&Path::root(), Node::variable('b'));
assert_eq!(equation.body.slot_count(), 2);
```

## Structure

- `Math` holds the equation body, its size style and whether it is inline.
- `Node` and `Row` describe rows, characters, fractions, radicals, scripts and matrices.
- `Path` names a position in the tree, which editing commands use to locate their target.
- `faces` classifies characters into atom classes and font faces under each format convention. MTEF, MathML, OMML and the preview read the same rules here.
- `report` records what a converter could not carry. Writing functions return `Written<T>` with a report attached.

## Scope

The crate reads no files, calls no host and enforces no typographic constraints. The public API has been frozen since 1.1.0. New capabilities follow additive paths.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-core](https://docs.rs/mt-core).
