# mt-docx-layout

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-docx-layout/README.md)

学位论文版式预设，应用到 `mt-docx` 打开的文档。预设描述页面、正文、五级标题、章节表、题注、参考文献与行间公式编号，`apply` 按它改写文档。

## 安装

```bash
cargo add mt-docx-layout
```

## 用法

```rust
use mt_docx::Document;
use mt_docx_layout::preset::builtin;

let bytes = std::fs::read("draft.docx")?;
let mut document = Document::open(&bytes)?;
let preset = builtin("school-thesis").expect("内置预设存在");
mt_docx_layout::apply(&mut document, preset)?;
std::fs::write("thesis.docx", document.into_bytes()?)?;
```

## 预设

目前内置 `school-thesis`。预设是 INI 风格的文本，`DocumentPreset::parse` 从文本读，省略的键取内置默认值，`to_text` 写回同一种格式。`apply_with_equations` 按文档顺序接收公式标签，用于显式编号。

## 边界

只改写文档的版式与编号，不解析 LaTeX，不调用 pandoc。输入是已经打开的 `mt-docx` 文档。公式编号用 `mt-numbering` 的域，最终文本由宿主更新域时算出。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-docx-layout](https://docs.rs/mt-docx-layout)。
