# mt-edit

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-edit/README.md)

等式编辑器的状态层：光标在树里的位置、键入与面板命令对树的修改、撤销与重做。模型不依赖界面工具包，只持有 `mt-core::Math` 与光标。

## 安装

```bash
cargo add mt-edit
```

## 用法

```rust
use mt_edit::{Editor, Template};

let mut editor = Editor::new();
editor.insert_char('a');
editor.insert_template(Template::Fraction);
editor.insert_char('1');
assert_eq!(editor.math().body.slot_count(), 2);
```

## 能力

- `Cursor` 记录光标所在的行与行内插入位置，编辑命令按它定位。
- 键入、删除与面板模板都通过 `Editor` 修改等式树。
- `palette` 提供分类面板与模板条目。
- 撤销保留最近的 256 步。

## 边界

不绘制界面，不读文件，不处理键盘映射或平台输入。公开 API 从 1.1.0 起冻结，新增能力走可加性路径。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-edit](https://docs.rs/mt-edit)。
