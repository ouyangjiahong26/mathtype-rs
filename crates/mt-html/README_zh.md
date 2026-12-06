# mt-html

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-html/README.md)

把 Word 文档导出成网页：段落、标题、表格、文本样式与图片转成 HTML，公式转成行内 MathML 或 PNG。

## 安装

```bash
cargo add mt-html
```

## 用法

```rust
use mt_docx::Document;
use mt_html::Options;

let bytes = std::fs::read("paper.docx")?;
let document = Document::open(&bytes)?;
let (page, losses) =
    mt_html::export_files(&document, &Options::default(), std::path::Path::new("out"))?;
println!("{}，{} 处丢失", page.display(), losses.len());
```

## 输出

`export` 返回 `Output`，其中 `html` 是完整页面，`media` 是页面引用的图片文件，`losses` 记录公式写入器未能携带的信息。`export_files` 把 `index.html` 与 `media/` 写到指定目录。

`Options` 控制四件事：`math` 选 MathML 或 PNG，`embed` 把图片内联成 data URI 生成单文件页面，`script` 选择注入的渲染脚本，`title` 覆盖页面标题。

## 范围

只映射文档结构、文本样式、图片与公式，不复制 Word 的页面版式、主题与复杂对象。读不出等式树的公式降级为空，损失记在 `losses` 里。MathML 由浏览器渲染，PNG 供不能渲染 MathML 的宿主使用。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-html](https://docs.rs/mt-html)。
