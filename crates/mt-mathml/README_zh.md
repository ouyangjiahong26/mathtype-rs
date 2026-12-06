# mt-mathml

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-mathml/README.md)

Presentation MathML 3 的读写。`parse` 把 MathML 文档读成 `mt-core` 的等式树，`write` 把树写回 MathML。

## 安装

```bash
cargo add mt-mathml
```

## 用法

```rust
use mt_mathml::{parse, write};

let math = parse("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>").unwrap();
let out = write(&math);
assert!(out.value.contains("<m:mi>x</m:mi>"));
```

## 范围

只处理 Presentation MathML，不处理 Content MathML。`parse` 接受带或不带 `m:` 前缀的文档。`write` 的输出可以被 `parse` 读回，少数无法在树里表达的属性按 crate 文档列出的规范形式处理。例如两种双竖线定界符都读成 `Norm`，不配对的定界符读成两个自定义字符。

这个 crate 不渲染公式，也不处理文档包、样式表或脚本。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-mathml](https://docs.rs/mt-mathml)。
