# mt-tex

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-tex/README.md)

把 LaTeX 数学源码读成 `mt-core` 的等式树，也把树写回 LaTeX。

## 安装

```bash
cargo add mt-tex
```

## 用法

```rust
use mt_core::Node;
use mt_tex::{parse, to_latex};

let math = parse("\\frac{a}{b}").unwrap();
assert!(matches!(math.body.slot(0), Some(Node::Frac(_))));
assert_eq!(to_latex(&math).value, "\\frac{a}{b}");
```

`to_latex` 返回 `Written<String>`。`value` 是 LaTeX 文本，`report` 列出没有写出的信息，例如记录的字号或子树上的位置偏移。

## 范围

只接受数学模式的内容，不解析完整的 `.tex` 文档、宏包或环境。`parse` 遇到不认识的命令时返回带位置信息的错误。`named_operators` 给出写入器识别的函数名，编辑器的新公式函数列表与它同源。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-tex](https://docs.rs/mt-tex)。
