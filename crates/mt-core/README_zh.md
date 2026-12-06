# mt-core

[English](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/crates/mt-core/README.md)

mathtype-rs 的等式模型。LaTeX、MathML、OMML 与 MTEF 的解析器都读成这棵树，编辑器在树上移动光标与改写节点，布局与渲染再读取它。这个 crate 只定义数据，不做解析、排版或绘制。

## 安装

```bash
cargo add mt-core
```

## 用法

```rust
use mt_core::{Math, Node, Path};

let mut equation = Math::new(Node::row([Node::variable('a')]));
equation.body.insert_at(&Path::root(), Node::variable('b'));
assert_eq!(equation.body.slot_count(), 2);
```

## 结构

- `Math` 保存公式主体、字号样式与是否行内。
- `Node` 与 `Row` 表示行、字符、分式、根式、上下标、矩阵等结构。
- `Path` 指向树中的位置，编辑命令靠它定位。
- `faces` 按格式约定判定字符的原子类与字体面，MTEF、MathML、OMML 与预览从这里取同一套规则。
- `report` 记录转换器无法携带的信息，写出函数返回的 `Written<T>` 带一份报告。

## 边界

这个 crate 不读文件，不调用宿主，也不校验排版约束。公开 API 从 1.1.0 起冻结，新增能力走可加性路径。

## 许可

MIT 或 Apache-2.0 双许可，见 [LICENSE-MIT](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-MIT) 与 [LICENSE-APACHE](https://github.com/ouyangjiahong26/mathtype-rs/blob/main/LICENSE-APACHE)。

源码与问题跟踪：[ouyangjiahong26/mathtype-rs](https://github.com/ouyangjiahong26/mathtype-rs)。API 文档：[docs.rs/mt-core](https://docs.rs/mt-core)。
