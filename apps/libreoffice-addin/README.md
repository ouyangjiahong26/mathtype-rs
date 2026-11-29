# LibreOffice 加载项

LibreOffice Writer 里插入与编辑 mathtype-rs 公式的扩展。加载项只是薄适配层：取文档上下文、提供菜单入口、把结果写回文档；转换、渲染、编辑全部由核心完成（ADR 0002）。公式以 LibreOffice Math 原生嵌入对象落盘，内容经 Presentation MathML 进出：插入方向 MathML 经 LibreOffice 自己的导入过滤器进入 Math 对象，编辑方向对象经导出过滤器交回桥（ADR 0003 确定 Linux 上不做进程内对象激活）。

## 依赖

- LibreOffice 7.0 及以上，含 Math 组件（`libreoffice-math`）
- Python 脚本支持：Debian/Ubuntu 装 `python3-uno` 与 `libreoffice-script-provider-python`
- `mathtype-rs` 可执行文件在 PATH 中（应用自带命令行与回环 HTTP，见 `apps/mathtype`）。构建产物可以链进 `~/.local/bin`：`ln -s <仓库>/target/debug/mathtype-rs ~/.local/bin/`

## 桥的生命周期

桥（`mathtype-rs --serve 8760`）由扩展按需启动：第一次插入或编辑公式时自动拉起，之后复用；空闲 15 分钟自动退出。无需手动常驻一个后台进程。找不到可执行文件时，命令会给出安装提示；也可以用环境变量 `MATHTYPE_RS_BRIDGE` 指向可执行文件。

## 安装

1. 构建扩展包：

   ```bash
   python3 build_oxt.py
   ```

2. 在 LibreOffice 的工具、扩展管理器里安装 `dist/mathtype-rs-libreoffice-addin.oxt`，或用命令行：

   ```bash
   unopkg add dist/mathtype-rs-libreoffice-addin.oxt
   ```

3. 桥无需手动启动：第一次插入或编辑公式时，扩展会自动拉起它。

卸载用扩展管理器或 `unopkg remove org.cislunarspace.mathtyper.addin`。

## 使用

Writer 的「工具」菜单里有 mathtype-rs 子菜单：

- 插入公式：先弹对话框。不勾「编号」时打开 mathtype-rs 编辑器，保存后在光标处插入行内公式对象；勾选「编号」时插入显示公式，公式在段落居中，编号在右侧（见下一节）。取消则不插入。
- 编辑公式：选中一个公式对象（或把光标停在其旁边）后执行，编辑器带回原公式，保存后对象更新；取消则对象不变。
- 转换本文档公式：把文档里所有 LibreOffice Math 公式就地换成 MathType 对象，内容不变。作为字符与定到字符的对象转换后仍在原位置、作为字符锚定；定到段落的对象转换后作为字符锚定在该段开头。执行前弹确认框写明数量；已是 MathType 的对象与图表等其它对象跳过。StarMath 里没有 LaTeX 对应的构造留在原处，结束时汇总转换与跳过的数量及原因，不需要重开文档。
- 插入引用：列出本文档所有带编号的公式（按编号排序，每行是编号与公式的 LaTeX），选中后插入引用字段，正文里显示为编号，点击可跳到公式。文档里没有带编号的公式时给出提示。

桥无法启动时命令会给出明确提示（检查 PATH 或设置 `MATHTYPE_RS_BRIDGE`）。

## 编号与引用

编号用 Writer 自己的字段，不用 Word 的 `SEQ` 域文本：每个编号是一个「编号范围」字段（范围名 `MTEqn`），引用是指向书签的「引用字段」。公式对象带 `ZEqnNum` 书签（与 Word 侧同名），书签包住编号。删掉公式所在段落后，编号在字段更新时自动重排：用「工具」菜单的「更新」、「更新全部」，或按 F9 刷新。加载项不做额外处理。

「插入公式」对话框勾选「编号」后可以选编号样式与起始值，两者存进文档（用户定义属性 `MTNumberingStyle`、`MTNumberingStart`），之后插入的编号公式沿用：

- `plain`：全文连续编号 `(1)`、`(2)`。
- `chapter`：按一级标题（Heading 1）复位，编号形如 `(1.1)`、`(1.2)`、`(2.1)`。
- `section`：按二级标题（Heading 2）复位，编号形如 `(1.1.1)`、`(1.1.2)`、`(1.2.1)`。

`chapter` 与 `section` 依赖 Writer 的章节编号（「工具」菜单的「章节编号」）：加载项把对应级别的编号设为「1, 2, 3…」，更深层标题的编号不动。这是 Writer 复位编号范围字段的既定条件，默认模板的各级标题都是「无编号」，不复位。

与 Word 侧的对应：Word 的 `SEQ MTEqn` 域对应这里的编号范围字段，`REF` 域对应引用字段，`ZEqnNum` 书签同名。

## 测试

```bash
python3 -m unittest discover -s apps/libreoffice-addin/tests -p "test_*.py"
```

纯逻辑测试只要 python3；UNO 测试需要 `soffice` 与 `python3-uno`，缺哪个会显式跳过哪一类。运行时把扩展的 `pythonpath` 加进 `PYTHONPATH`：

```bash
PYTHONPATH=apps/libreoffice-addin/extension/pythonpath python3 -m unittest discover -s apps/libreoffice-addin/tests -p "test_*.py"
```

详见 `docs/testing.md`。

## 已知限制

- `unopkg add` 在部分环境注册 Python 脚本包会失败（报「启用时出错」）。扩展管理器的图形界面安装不受影响；命令行安装失败时改用图形界面。
- 只面向 Writer 的插入、编辑、编号、引用与 Math 对象到 MathType 的转换。
- 编号样式为 `chapter` 时，Heading 2 及更深的标题若没有章节编号，Writer 会在这些标题之后丢掉章号（只显示序号）。给这些标题编号，或改用 `plain`。
- 「插入引用」列表里的 LaTeX 预览从已保存的文件读取，保存前插入的公式显示占位文字。
- 对话框的点击路径只能在图形界面里验证，自动化测试覆盖到控件的构建与结果解析。
