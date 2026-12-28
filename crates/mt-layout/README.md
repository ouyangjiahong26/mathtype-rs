# mt-layout

[![crates.io](https://img.shields.io/crates/v/mt-layout.svg)](https://crates.io/crates/mt-layout)
[![docs.rs](https://docs.rs/mt-layout/badge.svg)](https://docs.rs/mt-layout)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-layout/README_zh.md)

Layout engine for `mt-core`. It turns the equation tree into positioned boxes and an SVG preview. Coordinates are in points. `x` grows to the right from the left edge, and `y` grows downwards from the baseline. A box records its height above the baseline and its depth below it. Glyphs and rules carry the position they must be drawn at.

## Installation

```bash
cargo add mt-layout
```

## Usage

```rust
use mt_core::{Class, Math, Node};
use mt_layout::{ApproxMetrics, LayoutStyle, layout, to_svg};

let equation = Math::new(Node::row([
    Node::variable('x'),
    Node::symbol('+', Class::Bin),
    Node::variable('y'),
]));
let boxes = layout(&equation, &ApproxMetrics, &LayoutStyle::display(10.0));
let svg = to_svg(&boxes, &LayoutStyle::display(10.0));
assert!(svg.contains("<text"));
assert!(boxes.width() > 0.0);
```

## Object box

`object_box(&math, points)` returns the frame MathType 7 gives the equation when it typesets at a full size of `points`: width, height above the baseline and depth below it. The three values are in 1/32 pt and are multiples of 32. A host creating a new MathType object converts width and height to twips for `w:dxaOrig` and `w:dyaOrig`, and depth to negative half-points for the run's `w:position`. The preview canvas uses the same width and height. It depends only on `mt-core` and reads no font files.

```rust
use mt_core::{Math, Node};
use mt_layout::{ObjectBox, object_box};

let math = Math::new(Node::row([Node::variable('x')]));
let frame: ObjectBox = object_box(&math, 12.0);
assert_eq!(frame.width % 32, 0);
```

## Scope

The layout engine reads no font files. Callers supply the font metrics through `FaceMetrics`. `to_svg` writes text-based SVG and needs an installed math font to display it. Use `mt-render` when the output must carry glyph outlines.

Spacing, scaling and template rules live in `constants` and the individual layout modules. The public API has been frozen since 1.1.0, and new capabilities follow additive paths.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-layout](https://docs.rs/mt-layout).
