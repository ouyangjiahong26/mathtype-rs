# mt-render

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-render/README.md)

把 `mt-layout` 排好的盒子画成 RGBA 缓冲、PNG、SVG、EPS 或 EMF。字形位置由布局给出，渲染不重新测量字符，调用方提供字体面即可，不需要系统安装字体。

## 安装

```bash
cargo add mt-render
```

## 用法

```rust
use mt_core::{Math, Node};
use mt_layout::{layout, LayoutStyle};
use mt_render::metrics::FaceMetrics;
use mt_render::{RenderOptions, render};

let metrics = FaceMetrics::load();
let math = Math::new(Node::row([Node::variable('x')]));
let style = LayoutStyle::display(10.0);
let tree = layout(&math, &metrics, &style);
let image = render(&tree, &style, metrics.faces(), &RenderOptions::default());
assert!(image.width > 0);
```

## 输出

- `render` 返回 RGBA 缓冲。
- `render_png` 编码 PNG。
- `render_svg` 写带轮廓的 SVG。
- `render_eps` 写 EPS。
- `render_emf` 写 Enhanced Metafile。

带留白的版本在函数名后加 `_with_padding`，可以用 `Padding` 分别指定横纵留白。

## 字体与特性

`FaceMetrics::load` 读取内置的 Latin Modern Math 字体。启用 `euclid-fonts` 特性时，构建会把 `crates/mt-render/assets/fonts/mathtype/` 下的五个 Euclid 字母面编进可执行文件，包括 `eumat1.ttf`、`eumat1b.ttf`、`eumat2.ttf`、`eufrak.ttf` 与 `eufrakb.ttf`。crates.io 的源码包不含这五个文件，发布构建从私有来源放入后再启用该特性。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-render](https://docs.rs/mt-render)。
