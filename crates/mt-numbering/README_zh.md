# mt-numbering

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-numbering/README.md)

按 Word 域构造公式编号与交叉引用。编号不由这个 crate 计算，而是写成 SEQ 与 REF 域，由 Word 或其他带域引擎的宿主在更新域时算出。

## 安装

```bash
cargo add mt-numbering
```

## 特性

默认开启的 `editor` 特性提供使用 `mt_docx::Document` 与 `mt-omml` 的文档级入口。关闭默认特性后只剩片段 API，依赖只有 `mt-core` 与 `quick-xml`，不编译 `zip` 与 `cfb`。

```toml
mt-numbering = { version = "1.7", default-features = false }
```

## 用法

```rust
use mt_numbering::{NumberStyle, Side, bookmark_name, numbered_paragraph};

let xml = numbered_paragraph(
    "<m:oMath/>",
    NumberStyle::Plain,
    Side::Right,
    &bookmark_name(1),
    1,
);
assert!(xml.contains("SEQ MTEqn"));
```

## 做法

- 编号是一个或多个 SEQ 域。`plain` 用 `(n)`，`chapter` 用 `(c.n)`，`section` 用 `(c.s.n)`，`paragraph` 用 `(n)` 并按 Heading 1 重新开始。
- 章节断点写成隐藏段落，重置章节与公式计数器。公式编号从断点之后重新开始。
- 交叉引用是指向编号书签 `ZEqnNum` 的 REF 域，更新域后文本跟着变。
- 样式与左右侧保存在文档头 `MTNumberSettings` 书签里的隐藏 run 中，随文档保存，不依赖自定义部件。
- `enumerate` 扫描 `word/document.xml`，列出已有的编号公式，供插入引用与重排编号使用。

## 边界

输出是 OOXML 片段，由调用方插入文档。这个 crate 不打开或保存文档，不解释域，也不更新域。编号的正确性依赖宿主在打开、重排或按 F9 时更新域。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-numbering](https://docs.rs/mt-numbering)。
