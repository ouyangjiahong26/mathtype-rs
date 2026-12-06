# mt-edit

[![crates.io](https://img.shields.io/crates/v/mt-edit.svg)](https://crates.io/crates/mt-edit)
[![docs.rs](https://docs.rs/mt-edit/badge.svg)](https://docs.rs/mt-edit)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-edit/README_zh.md)

The editing model for equations. It tracks where the cursor sits in the tree, applies typing and palette commands, and undoes or redoes them. The model does not depend on a UI toolkit. It owns an `mt-core::Math` and a cursor.

## Installation

```bash
cargo add mt-edit
```

## Usage

```rust
use mt_edit::{Editor, Template};

let mut editor = Editor::new();
editor.insert_char('a');
editor.insert_template(Template::Fraction);
editor.insert_char('1');
assert_eq!(editor.math().body.slot_count(), 2);
```

## Capabilities

- `Cursor` records the row the caret sits in and the insertion index inside that row. Editing commands use it to locate their target.
- Typing, deletion and palette templates change the equation tree through `Editor`.
- `palette` provides category palettes and template entries.
- Undo keeps the last 256 steps.

## Scope

The crate does not draw a UI, read files or handle key bindings and platform input. The public API has been frozen since 1.1.0, and new capabilities follow additive paths.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-edit](https://docs.rs/mt-edit).
