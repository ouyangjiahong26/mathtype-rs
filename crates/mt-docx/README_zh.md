# mt-docx

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-docx/README.md)

Word 文档的轻索引与片段编辑。它扫描 `word/document.xml` 一次，记录段落、表格、文本 run、Office Math、嵌入对象、图片与其它内容的字节范围。编辑时在范围里拼接 XML 后重新扫描，不重建未识别的结构。

## 安装

```bash
cargo add mt-docx
```

## 用法

```rust
use mt_docx::Document;

let bytes = std::fs::read("paper.docx")?;
let document = Document::open(&bytes)?;
println!("{} 个公式", document.equations().len());
let edited = document.into_bytes()?;
std::fs::write("paper-edited.docx", edited)?;
```

## 特性

`editor` 默认开启，是容器那一半：打开、编辑与写回 `.docx`，连带给 `zip`、`mt-mtef` 与 `mt-omml`。已经有容器读取实现的宿主关掉它，把主部件文本交给 `scan`：

```bash
cargo add mt-docx --no-default-features
```

```rust
use mt_docx::{Block, Item, scan};

let xml = std::fs::read_to_string("word/document.xml")?;
for block in scan(&xml)?.blocks {
    let Block::Paragraph(paragraph) = block else { continue };
    for item in &paragraph.items {
        let Item::Object { range, preview_range, preview_rel_id, extent_twips, .. } = item else {
            continue;
        };
        // range 与 preview_range 是 xml 里的字节区间，preview_rel_id 指向预览图片，
        // extent_twips 是对象的自然尺寸。
    }
}
```

关闭默认特性后，crate 的依赖只剩 `mt-core` 与 `quick-xml`，不编译 `zip`、`cfb`、`mt-mtef` 与 `mt-omml`。

## 设计

- 不建立完整文档模型。标题、列表、表格、字段等结构按原始字节范围保留，编辑不触碰的部分逐字节写回。
- Office Math 公式的标记直接来自文档，交给 `mt-omml` 解析。
- 嵌入对象是 `word/embeddings/` 下的 OLE 复合文件，等式流交给 `mt-mtef` 读写。替换等式时只改 `Equation Native` 流，复合文件里的其它流保留。
- `Document::replace` 一次改一个条目，`Document::insert_field` 与 `Document::insert_omath` 在公式旁拼接域与公式标记。

## 边界

不解释字段，不重建样式，不处理页面版式。目标是让公式相关的编辑不破坏其余内容，不是提供通用的 docx 编辑 API。公开 API 从 1.1.0 起冻结。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-docx](https://docs.rs/mt-docx)。
