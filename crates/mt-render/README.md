# mt-render

[![crates.io](https://img.shields.io/crates/v/mt-render.svg)](https://crates.io/crates/mt-render)
[![docs.rs](https://docs.rs/mt-render/badge.svg)](https://docs.rs/mt-render)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-render/README_zh.md)

Image backends for a laid-out equation. They draw the boxes from `mt-layout` into an RGBA buffer, PNG, SVG, EPS or EMF. Glyph positions come from the layout, so rendering never re-measures characters. The caller supplies the faces, and no system font installation is needed.

## Installation

```bash
cargo add mt-render
```

## Usage

```rust
use mt_core::{Math, Node};
use mt_layout::{LayoutStyle, layout};
use mt_render::metrics::FaceMetrics;
use mt_render::{RenderOptions, render};

let metrics = FaceMetrics::load();
let math = Math::new(Node::row([Node::variable('x')]));
let style = LayoutStyle::display(10.0);
let tree = layout(&math, &metrics, &style);
let image = render(&tree, &style, metrics.faces(), &RenderOptions::default());
assert!(image.width > 0);
```

## Outputs

- `render` returns an RGBA buffer.
- `render_png` encodes PNG.
- `render_svg` writes SVG with glyph outlines.
- `render_eps` writes EPS.
- `render_emf` writes an Enhanced Metafile.

The `_with_padding` variants take a `Padding` value that sets horizontal and vertical padding separately.

## Fonts and features

`FaceMetrics::load` reads the bundled Latin Modern Math font. With the `euclid-fonts` feature enabled, the build compiles the five Euclid faces under `crates/mt-render/assets/fonts/mathtype/` into the executable: `eumat1.ttf`, `eumat1b.ttf`, `eumat2.ttf`, `eufrak.ttf` and `eufrakb.ttf`. The crates.io source package does not contain those five files. Release builds place them from a private source before enabling the feature.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-render](https://docs.rs/mt-render).
