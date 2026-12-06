# mt-mtef

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-mtef/README.md)

读写文档对象里的 MTEF 等式流。流由对象头、版本字节与记录组成，Word 文档里的 `Equation Native` 流就放在 OLE 复合文件中。`parse` 与 `write` 处理完整流，`parse_bare` 与 `write_bare` 只处理版本字节之后的记录。

## 安装

```bash
cargo add mt-mtef
```

## 用法

```rust
use mt_core::{Math, Node};
use mt_mtef::{parse, write};

let math = Math::new(Node::row([Node::variable('x')]));
let stream = write(&math).value;
let back = parse(&stream).unwrap();
assert_eq!(back.body.slot_count(), 1);
```

## OLE 复合文件

`read_from_ole` 与 `write_into_ole` 在复合文件与流之间搬运，`create_ole` 用一条新流建立最小的复合文件。`Stream::split` 把流拆成对象头与等式数据，改完再合回去，对象头的其余字段保持原样。

## 范围

读取版本 5 的流。不认识的记录按自身长度跳过，记入报告的 `skipped` 与 `lost`，不会中断解析。`read` 返回 `Parsed`，其中 `header` 带平台、产品、字体定义、编码与公式偏好，`report` 带已读与丢失的记录计数。

这个 crate 不打开 Word 文档，也不决定对象在文档里的位置与尺寸。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-mtef](https://docs.rs/mt-mtef)。
