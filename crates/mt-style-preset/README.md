# mt-style-preset

[![crates.io](https://img.shields.io/crates/v/mt-style-preset.svg)](https://crates.io/crates/mt-style-preset)
[![docs.rs](https://docs.rs/mt-style-preset/badge.svg)](https://docs.rs/mt-style-preset)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

[简体中文](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-style-preset/README_zh.md)

Equation style presets: a readable text format, built-in presets, and conversion to layout styles and MTEF equation preferences.

## Installation

```bash
cargo add mt-style-preset
```

## Usage

```rust
use mt_style_preset::{builtin, parse};

let preset = builtin("default").expect("built-in preset");
let text = preset.to_text();
assert_eq!(parse(&text).unwrap(), preset);
```

## Format

A preset is INI-style text with `[meta]`, `[sizes]`, `[spaces]`, `[styles]` and `[layout]` sections. Sizes are points and user sizes are percentages of the full size. Most distances in `[spaces]` are percentages of the full typesize, while `operator-spacing`, `non-operator-spacing` and `radical-width` are percentages of their normal value. Every section and key is optional. Omitted values keep the engine defaults, and parse errors name the line they came from.

`StylePreset::layout_style` returns an `mt-layout` `LayoutStyle`. `to_preferences` and `from_preferences` convert between a preset and `mt-mtef::Preferences`, and `merge_preferences` combines recorded preferences with a preset.

## Built-in presets

The built-ins are `default`, `classic`, `compact` and `large-print`. `builtin` looks one up by id or display name. `resolve` tries the built-ins first and then treats its argument as a file path. `new_equation_preset` reads a new-equation preferences file and falls back to the factory table when the file does not exist.

## License

MIT or Apache-2.0, at your option. See [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE).

Source and issue tracker: [ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs). API documentation: [docs.rs/mt-style-preset](https://docs.rs/mt-style-preset).
