# 文档模板：代码注释

代码与测试里的注释用英文，文档用中文，两边分开。crate 发到 crates.io 后 rustdoc 是英文读者的入口，注释又与标识符、日志、断言信息同处一行。

## 模块级文档注释

每个 crate 的 `lib.rs` 顶部写模块级文档注释，三段顺序固定。

第一段一句话说清这一层把什么变成什么，不写“本 crate 提供若干工具函数”这类没有信息的话。第二段写从签名上看不出来的约束，例如不变量、顺序要求、性能边界、明确不做的事。第三段给一个能跑的示例，`cargo test --doc` 会执行它。

```rust
//! LaTeX math input and output for the `mt-core` equation model.
//!
//! The parser accepts the subset the editor can round-trip, so unknown commands
//! fail instead of being dropped.
//!
//! ```
//! use mt_tex::parse;
//!
//! let math = parse("\\frac{a}{b}").unwrap();
//! assert_eq!(math.body.slot_count(), 1);
//! ```
```

可省条件：用法无法用三五行表达时省掉示例，改为指向 `tests/` 里的用例。

## 行内注释

行内注释解释为什么这样写，不解释代码在做什么。代码本身已经说明做了什么。

只在三种情况下写。其一，写法与直觉相反，例如为了对齐字节或绕开某个库的行为。其二，数字或阈值的来源不在代码里，例如实测值、手册条款、字体度量。其三，先后顺序有依赖，换个顺序就出错。

可省条件：没有。写不出理由的那一行不该有注释。

## 正例

```rust
// A negative space eats the spacing ahead of a fence, not the left bearing the
// opening delimiter keeps on the base glyph it replaces.
```

```rust
// The row's left edge is the only insertion point: reporting a second one would
// name caret index 1, outside the 0..=len the caret accepts.
```

## 反例

```rust
// Increment i.
i += 1;
```

第一条把代码翻译了一遍，删掉它不影响任何人写对这段代码。第二类是把变更过程留在注释里：

```rust
// 原来是 32，改成 64 是为了修 #205 的对齐问题。
```

读者要知道的是为什么现在取 64，这属于取值来源，该写清来源而不是写清改动。改动过程由提交信息与 ADR 承载。

## 与提交信息的分工

这一行为什么改、之前踩过什么坑，写在提交信息与 ADR 里。注释只写当前代码成立的前提。判据是：删掉这条注释，后来的人会不会写坏这段代码。会，就留下。
