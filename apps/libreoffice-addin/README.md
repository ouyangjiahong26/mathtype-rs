# LibreOffice 加载项

LibreOffice Writer 里插入、编辑与转换 mathtype-rs 公式的扩展。加载项只是薄适配层：取文档上下文、提供工具条与菜单入口、把结果写回文档，转换、渲染、编辑全部由核心完成（ADR 0002）。命令面与 Word、WPS 加载项一致（ADR 0007）。公式以 MathType 原生对象落盘（`Equation.DSMT4`，OLE 复合文件加 PNG 替换图），双击由加载项接管并打开 mathtype-rs 编辑器（ADR 0005）。

## 依赖

- LibreOffice 7.0 及以上，含 Math 组件（`libreoffice-math`）
- Python 脚本支持：Debian/Ubuntu 装 `python3-uno` 与 `libreoffice-script-provider-python`
- 安装包装好编辑器后会把绝对路径写进用户数据目录的 `install.json`，扩展按它启动桥。从源码运行时设置 `MATHTYPE_RS_BRIDGE` 指向构建产物。

## 转换桥怎么起来

桥（`mathtype-rs --serve 0`）由扩展按需启动，不需要自启动项：

- 第一次插入或编辑公式时，扩展读用户数据目录的 `bridge.json`（Windows 为 `%APPDATA%\mathtype-rs\bridge.json`，Linux 为 `$XDG_DATA_HOME/mathtype-rs/bridge.json` 或 `~/.local/share/mathtype-rs/bridge.json`），用其中的端口和令牌探活 `/health`。文件不存在时退回 `http://127.0.0.1:8760` 的旧协议。桥不在就拉起一个 `--serve 0` 的进程，系统分配端口后由桥写发现文件，扩展再读它。之后复用，空闲 15 分钟自动退出，不留下常驻进程。
- 所有请求带 `Authorization: Bearer <令牌>`，`/health` 也不例外。桥重启换了令牌时，扩展收到 401 会重读发现文件并重试一次。
- 确认桥在应答：点“服务”组的“检查转换服务”，弹窗显示发现文件里的实际地址。新桥的 `/health` 要求令牌，用浏览器直接打开只会得到 401，这是预期行为。
- 桥没起来时先看用户数据目录的 `install.json` 是否存在、`editor` 是否指向现有文件，也可以用环境变量 `MATHTYPE_RS_BRIDGE` 覆盖。也可以手工运行 `mathtype-rs --serve 0` 排查，手工启动的桥同样写发现文件。
- 与 WPS 加载项共用同一个桥：Linux 上由 systemd 用户单元常驻，Windows 上由登录自启动项拉起，已有桥时扩展按发现文件直接复用。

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

安装注意：

- 选“为当前用户安装”。绑定指向用户扩展缓存，共享安装（为所有用户）解析不到脚本。
- 不要重命名 `.oxt` 文件：绑定地址里带有包文件名 `mathtype-rs-libreoffice-addin.oxt`。

卸载用扩展管理器或 `unopkg remove org.cislunarspace.mathtyper.addin`。

## 使用

加载项在 Writer 里有两个入口，命令相同（ADR 0007 定义的命令面，与 Word、WPS 加载项一致）。工具条“MathType-rs”有 19 个带图标的按钮，分组之间有分隔线。“工具”菜单的“MathType-rs”子菜单同样 19 项，作兜底。

| 分组 | 命令 | 行为 |
| --- | --- | --- |
| 插入公式 | 内联公式 | 打开编辑器，保存后在光标处插入公式对象 |
| | 行间公式 | 公式独占一段、居中，光标后的文字移到下一段 |
| | 右编号公式、左编号公式 | 行间公式加编号，编号在公式右侧或左侧 |
| 编号 | 下一章、下一节 | 在光标处插入一个空的一级、二级标题，标题就是 Writer 的章节列表，按章、按节复位编号靠它 |
| | 修改章节断点… | 对话框改光标前最近一级标题的章号或当前章内最近二级标题的节号，或把最近的标题改成正文文本以删除断点，文字保留。字段按编号样式启用，纯序号样式先选 chapter 或 section |
| | 交叉引用 | 在光标处插入指向文档里最后一个编号公式的引用字段，显示编号，点击可跳转 |
| | 公式编号设置 | 对话框选编号样式（纯序号、章.序号、章.节.序号）与起始值，存进文档的用户定义属性，之后的编号公式按它显示 |
| 编辑与转换 | 编辑公式 | 选中的公式对象交给编辑器，保存后写回，双击效果相同 |
| | 复制公式 | 把选中公式的 MTEF、MathML、OMML、LaTeX、PNG 写进系统剪贴板 |
| | 转为公式 | 选中的 LaTeX 文本替换为公式对象，LaTeX 不合法时提示并保留选区 |
| | 转为 LaTeX | 选中的公式对象替换为其 LaTeX 源码，选中的是 LaTeX 文本时经桥规范化 |
| | 智能切换 | 选区是公式就转为 LaTeX，是 LaTeX 就转为公式 |
| | 导出 PNG | 把选中公式渲染成 PNG，写到文档所在目录 |
| 文档 | 格式化公式… | 对话框选范围（选中的公式或全文档）与基准（样式预设、剪贴板里的公式、编辑器的新公式偏好），文档的 docx 副本交给桥，只改目标对象的字号、样式与间距，结果另存为 `<名>-formatted.docx` 并在新窗口打开，原文档不变，读不出的对象逐项记入提示 |
| | 批量转换… | 文档的 docx 副本交给桥，把每个公式转成 Office 原生公式，结果另存为 `<名>-converted.docx` 并在新窗口打开，原文档不变 |
| | 导出网页 | 文档的 docx 副本交给桥，导出单个 `<名>.html` |
| 服务 | 检查转换服务 | 报告本地转换服务是否已启动 |

“复制公式”固定写四种格式，不受桌面编辑器“剪切与复制”设置影响。

只有本宿主有的两条命令放在菜单末尾、分隔线之后，不在工具条上，也不进 Word 与 WPS 的命令面：

- 转换本文档公式：把文档里所有 LibreOffice Math 公式就地换成 MathType 对象，内容不变。作为字符与定到字符的对象转换后仍在原位置、作为字符锚定；定到段落的对象转换后作为字符锚定在该段开头。执行前弹确认框写明数量；已是 MathType 的对象与图表等其它对象跳过。StarMath 里没有 LaTeX 对应的构造留在原处，结束时汇总转换与跳过的数量及原因，不需要重开文档。
- 插入引用：列出本文档所有带编号的公式（按编号排序，每行是编号与公式的 LaTeX），选中后插入引用字段，正文里显示为编号，点击可跳到公式。文档里没有带编号的公式时给出提示。

编号是 Writer 自己的字段（`MTEqn` 编号范围字段），删掉或插入编号公式后按 F9 更新字段即重排。引用是 `ZEqnNum` 书签上的引用字段，随之更新。章号与节号取自 Writer 的章节编号，`chapter`、`section` 样式会把大纲级别 1、2 的章节编号设成阿拉伯数字。

读取公式对象的命令（编辑、复制、转为 LaTeX、导出 PNG）从已保存的文件读对象，文档有未保存改动时先保存。文档级命令（格式化公式、批量转换、导出网页、导出 PNG）的结果写在文档旁边，文档从未保存时先保存。桥无法启动时命令会给出明确提示（安装配置缺失或指向不存在的文件时，提示重新安装或设置 `MATHTYPE_RS_BRIDGE`）。

## 编号与引用

编号用 Writer 自己的字段，不用 Word 的 `SEQ` 域文本：每个编号是一个“编号范围”字段（范围名 `MTEqn`），引用是指向书签的“引用字段”。公式对象带 `ZEqnNum` 书签（与 Word 侧同名），书签包住编号。删掉公式所在段落后，编号在字段更新时自动重排：用“工具”菜单的“更新”、“更新全部”，或按 F9 刷新。加载项不做额外处理。

“公式编号设置”命令弹对话框选编号样式与起始值，两者存进文档（用户定义属性 `MTNumberingStyle`、`MTNumberingStart`），之后插入的编号公式沿用：

- `plain`：全文连续编号 `(1)`、`(2)`。
- `chapter`：按一级标题（Heading 1）复位，编号形如 `(1.1)`、`(1.2)`、`(2.1)`。
- `section`：按二级标题（Heading 2）复位，编号形如 `(1.1.1)`、`(1.1.2)`、`(1.2.1)`。

`chapter` 与 `section` 依赖 Writer 的章节编号（“工具”菜单的“章节编号”）：加载项把对应级别的编号设为“1, 2, 3…”，更深层标题的编号不动。这是 Writer 复位编号范围字段的既定条件，默认模板的各级标题都是“无编号”，不复位。

与 Word 侧的对应：Word 的 `SEQ MTEqn` 域对应这里的编号范围字段，`REF` 域对应引用字段，`ZEqnNum` 书签同名。

## 测试

```bash
PYTHONPATH=apps/libreoffice-addin/extension/pythonpath \
  python3 -m unittest discover -s apps/libreoffice-addin/tests -p "test_*.py"
```

纯逻辑测试只要 python3，UNO 测试需要 `soffice` 与 `python3-uno`，缺哪个会显式跳过哪一类。详见 `docs/testing.md`。

## 已知限制

- 扩展的界面绑定指向用户扩展缓存（`user:uno_packages`），只能按用户安装，不能为所有用户安装。
- 工具条首次出现时是浮动窗口，拖到工具栏区域即可停靠，位置由 LibreOffice 记住。
