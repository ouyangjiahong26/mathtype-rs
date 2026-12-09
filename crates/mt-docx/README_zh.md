# mt-docx

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-docx/README.md)

Word 文档的轻索引与片段编辑。它扫描 `word/document.xml` 一次，记录段落、表格、文本 run、Office Math、嵌入对象、图片与其它内容的字节范围。编辑时在范围里拼接 XML 后重新扫描，不重建未识别的结构。

## 安装

```bash
cargo add mt-docx
```

## 用法

一次编辑会话里 `word/document.xml` 只有一个写者，用哪个入口取决于写者是谁。

### 批处理与命令行工具

这个 crate 持有文档期间没有别的组件改它，就打开、编辑、写回，再把结果交给下一步：

```rust
use mt_docx::Document;

let bytes = std::fs::read("paper.docx")?;
let document = Document::open(&bytes)?;
println!("{} 个公式", document.equations().len());
let edited = document.into_bytes()?;
std::fs::write("paper-edited.docx", edited)?;
```

### 已经有编辑器的宿主

宿主是主部件的写者，不用上面的写回。索引是本 crate 扫描的那份拷贝上的字节区间，写回会盖掉宿主此后保存的内容。宿主在自己的文档树里定位对象，只靠转换器进出公式：

```rust
use mt_mtef::{parse, read_from_ole, write, write_into_ole};

// `object` 是对象的 `o:OLEObject` 关系所指部件的字节，
// 例如 `word/embeddings/oleObject1.bin`。
let stream = read_from_ole(&object)?.expect("an equation");
let fragment = mt_omml::write(&parse(&stream)?).value;
// 宿主把片段放进自己的 document.xml 并在那里编辑，之后：
let math = mt_omml::parse(&fragment)?;
let object = write_into_ole(&object, &write(&math).value)?;
```

`mt-omml` 的 `tests/host_roundtrip.rs` 把这条路径从头走到尾：未触及的部件逐字节不变，对象保留预览关系，测试既不链接本 crate，也不链接 `zip`。规则与被否的做法见仓库里的 ADR 0021（`docs/adr/0021-single-writer-of-the-main-part.md`）。

### 只读索引

`editor` 默认开启，是容器那一半：打开、编辑与写回 `.docx`，连带给 `zip`、`mt-mtef` 与 `mt-omml`。宿主想读位置又不想自己解析标记时，关掉它，把主部件文本交给 `scan`。关闭这个特性后本 crate 只剩轻索引，不写任何部件：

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
- 写回入口给批处理用。已经有编辑器的宿主是主部件的写者，不调用它。

## 边界

不解释字段，不重建样式，不处理页面版式。目标是让公式相关的编辑不破坏其余内容，不是提供通用的 docx 编辑 API。公开 API 从 1.1.0 起冻结。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-docx](https://docs.rs/mt-docx)。
