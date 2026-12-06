# mt-omml

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-omml/README.md)

Office Math 的读写，Word 与 PowerPoint 使用的公式语言。`parse` 读 `<m:oMath>` 或 `<m:oMathPara>` 片段，`write` 写回 `<m:oMath>`，`write_paragraph` 再包一层 `<m:oMathPara>` 并指定对齐。

## 安装

```bash
cargo add mt-omml
```

## 用法

```rust
use mt_omml::{parse, write};

let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>"#;
let math = parse(xml).unwrap();
let out = write(&math);
assert!(out.value.contains("<m:oMath"));
```

## 范围

OMML 以 run 为单位，表达能力与等式树不完全重合。`write` 的输出可以被 `parse` 读回，差异按 crate 文档列出的规范形式处理。例如 OMML 没有 row 元素，只有一个子项的行读回成该子项，字体面没有对应 `m:scr` 值时读回正体。

这个 crate 不处理字段、段落样式与文档包。写入的片段带有 `m:` 命名空间声明，可以直接放进 Word 文档。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-omml](https://docs.rs/mt-omml)。
