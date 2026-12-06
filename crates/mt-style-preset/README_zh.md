# mt-style-preset

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-style-preset/README.md)

等式样式预设：可读写的文本格式、内置预设，以及到布局样式与 MTEF 公式偏好的转换。

## 安装

```bash
cargo add mt-style-preset
```

## 用法

```rust
use mt_style_preset::{builtin, parse};

let preset = builtin("default").expect("内置预设存在");
let text = preset.to_text();
assert_eq!(parse(&text).unwrap(), preset);
```

## 格式

预设是 INI 风格的文本，分为 `[meta]`、`[sizes]`、`[spaces]`、`[styles]` 与 `[layout]` 几节。字号写点值，用户字号写全字号的百分比。间距表里多数距离是全字号的百分比，`operator-spacing`、`non-operator-spacing` 与 `radical-width` 是正常值的百分比。每节与每个键都可省略，省略的项取引擎默认值，解析错误带行号。

`StylePreset::layout_style` 把预设转成 `mt-layout` 的 `LayoutStyle`。`to_preferences` 与 `from_preferences` 在预设与 `mt-mtef::Preferences` 之间转换，`merge_preferences` 把记录下来的偏好与预设合并。

## 内置预设

`default`、`classic`、`compact` 与 `large-print`，`builtin` 按 id 或显示名取。`resolve` 先按内置找，找不到再把参数当文件路径读。`new_equation_preset` 读新公式偏好文件，文件不存在时返回工厂设置。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-style-preset](https://docs.rs/mt-style-preset)。
