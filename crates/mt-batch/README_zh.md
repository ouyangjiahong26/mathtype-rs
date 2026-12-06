# mt-batch

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-batch/README.md)

整篇 Word 文档的公式批量转换。先规划要处理的公式，再逐项执行，最后给出一份按条目记录的报告。转换目标可以是 LaTeX、MathML、Office Math、PNG 图片或 MathType 嵌入对象。

## 安装

```bash
cargo add mt-batch
```

## 用法

```rust
use mt_batch::{Mode, Options, TargetFormat, run};

let bytes = std::fs::read("paper.docx")?;
let options = Options {
    format: TargetFormat::Latex,
    mode: Mode::Report,
    dpi: mt_batch::DEFAULT_DPI,
    size: mt_batch::DEFAULT_SIZE,
    export_dir: "out".into(),
    scope: None,
};
let outcome = run(&bytes, &options, &mut |_| true)?;
print!("{}", outcome.report.to_text());
```

回调在每项处理前调用，返回 `false` 时停止，已完成的项保留。

## 模式

- `Mode::Report` 不改文档，列出每个公式与转换后的文本。
- `Mode::Export` 不改文档，每个公式写一个产物文件到 `export_dir`。
- `Mode::Replace` 改写文档，每个公式换成目标形式。执行顺序与文档顺序相反，避免前面的改动挪动后面待处理项的位置。

## 目标格式

`TargetFormat` 接受 `latex`、`mathml`、`omath`、`png` 与 `ole`。`ole` 是文档对象，不能作为导出文件，只能用于报告或替换模式。

## 边界

`Options::validate` 检查 DPI 与字号是否在允许范围内。单项失败写入报告后继续，不中断整批。`scope` 可以把处理范围限制在 `word/document.xml` 的一段字节内，供加载项按选区调用。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-batch](https://docs.rs/mt-batch)。
