# ADR 0004：MathType 字母面改为运行时加载

日期：2026-11-20 · 状态：已接受，第 1 条与“后果”第三条由 ADR 0013 取代

## 背景

0.2.0 收窄了 crates.io 发布范围。预览的手写体、双线体与哥特体取自 MathType 的 Euclid 字体，这五个字体
用 `include_bytes!` 编进 mt-render，`cargo package -p mt-render --list` 会把它们与同目录的 `NOTICE`
一并带进发布包。`NOTICE` 规定这些字体不得单独发布、再分发，于是 mt-render、mt-batch、mt-html 三个清单
设了 `publish = false`，发布停在 0.1.2。

字体只有想按 MathType 字形出图的人用得上，把它编进每个构建却是发布受限的唯一原因。主字体 Latin Modern Math
不存在这个问题，它采用 GUST Font License 与 LPPL 1.3c，可以随包分发。

## 决策

1. Euclid 字体留在仓库的 `assets/fonts/mathtype/`，不在任何 crate 目录内，因此不在 `cargo package`
   的打包范围内。这是开发用存储，不是分发。
2. mt-render 不再用 `include_bytes!` 编入这五个字体，只保留编入的 Latin Modern Math，它既是主字体，
   也是所有槽位的保底字形。
3. 预览字体按字体槽加载（分面规则见 ADR-0001）：先取 Latin Modern Math，再用 `MATHTYPE_RS_FONT_DIR`
   目录里的文件填它持有的槽位，最后用本机系统字体补剩下的正文、无衬线、等宽、符号、补充记号、
   栅栏、Euclid、Euclid Symbol、Euclid Extra、CJK 槽位。读取结果每个进程缓存一次。
4. 目录里缺少的字体只影响对应字面，不报错，不 panic。手写体、双线体、哥特体没有字体时按数学字母变体码位
   取 Latin Modern 自带的字形，Latin Modern 没有对应码位时不画墨。Fences、Euclid、Euclid Symbol、
   Euclid Extra 没有字体时按字符原有的字面绘制。布局在没有 Symbol 扩展字形时把圆括号、方括号与
   大括号退回纵向拉伸，没有 Symbol 根号字形时把根号退回正文字面 `U+221A` 的尺寸变体或纵向拉伸，
   没有 Fences 部件时把竖线、底括号与上括号退回纵向拉伸，
   角括号不论有没有这些面都画两笔直线。文件名大小写不敏感。
5. mt-render、mt-batch、mt-html 的清单去掉 `publish = false`，恢复发布路径，按依赖顺序补发 0.2.x。
6. 依赖 Euclid 字体的渲染测试从仓库目录读取字体，目录缺失时跳过并打印跳过原因。CI 检出整个仓库，因此
   这些断言照常覆盖。从 crates.io 安装的包内没有该目录，测试自动跳过。依赖 Symbol 扩展字形的渲染测试
   从本机字体读 Symbol 面，机器没有该面时同样跳过并打印原因。

## 后果

- 发布包只含 Latin Modern Math 与代码，`cargo package -p mt-render` 可以独立校验通过。
- 从 crates.io 安装的人默认得到本机字体加 Latin Modern 的变体字形。要与 MathType 完全一致，需要自备
  字体并设置 `MATHTYPE_RS_FONT_DIR`。
- 构建产物不再包含 MathType 字体，仓库之外的二进制分发给谁都不再牵涉这些字体的许可。
- mt-batch 与 mt-html 的 `cargo package` 要等 mt-render 0.2.0 上架后才能验证。
- 字体目录与 crate 目录分开后，新增字体文件要同时确认它不会被卷入发布包。
