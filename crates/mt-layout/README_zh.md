# mt-layout

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-layout/README.md)

把 `mt-core` 的等式树排成带坐标的盒子，并生成 SVG 预览。坐标单位是点，`x` 从左边缘向右增长，`y` 从基线向下增长。盒子记录基线上方的高度与下方的深度，字形与线自带绘制位置。

## 安装

```bash
cargo add mt-layout
```

## 用法

```rust
use mt_core::{Class, Math, Node};
use mt_layout::{layout, to_svg, ApproxMetrics, LayoutStyle};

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

## 对象框

`object_box(&math, points)` 返回 MathType 7 在 `points` 全尺寸下排版公式得到的对象框：宽度、基线以上高度与基线以下深度。三个值以 1/32 磅计，都是 32 的倍数。宿主新建 MathType 对象时把宽与高换算成 twips 写入 `w:dxaOrig` 与 `w:dyaOrig`，把深度换算成半磅并取负写入所在 run 的 `w:position`，预览画布使用同一宽高。它只依赖 `mt-core`，不读字体文件。

```rust
use mt_core::{Math, Node};
use mt_layout::{ObjectBox, object_box};

let math = Math::new(Node::row([Node::variable('x')]));
let frame: ObjectBox = object_box(&math, 12.0);
assert_eq!(frame.width % 32, 0);
```

## 范围

布局不读字体文件，字体的度量由调用方提供的 `FaceMetrics` 给出。`to_svg` 输出文本形式的 SVG，显示时依赖系统里安装的数学字体。需要带字形轮廓的图片时用 `mt-render`。

间距、缩放与模板规则在 `constants` 与各布局模块里。公开 API 从 1.1.0 起冻结，新增能力走可加性路径。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-layout](https://docs.rs/mt-layout)。
