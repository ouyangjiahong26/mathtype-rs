# 命令行

`mathtype-rs` 不给参数时启动图形编辑器，给参数时执行一次命令。安装见 [README](../README.md)，架构见 [architecture.md](architecture.md)。

Windows 构建是图形子系统程序，直接启动不会新建控制台窗口。cmd 批处理会等待进程结束并给出退出码。PowerShell 只在图形子系统程序后面还有管道阶段时等待并设置 `$LASTEXITCODE`，直接运行或只做重定向都不等待。捕获输出时把命令放进管道，需要一并取标准错误时写 `2>&1`，例如 `mathtype-rs --to latex '\frac{a}{b}' 2>&1 | Out-String`。只需要退出码时读取 `(Start-Process -Wait -PassThru -FilePath mathtype-rs -ArgumentList '--to','latex','\frac{a}{b}').ExitCode`。交互式命令提示符里直接运行同样不等待。

帮助与报错跟随系统显示语言，主语言是中文就用中文，否则用英文。语言取自环境变量 `LC_ALL`、`LC_MESSAGES`、`LANG` 中第一个设了非空值的，Windows 上三者都没设时取用户的界面语言。本文的输出示例取自中文系统。

## 单次转换

给公式文本就做一次转换：

```bash
mathtype-rs '\frac{a}{b}' --to omml
```

```xml
<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:f><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f></m:oMath>
```

```bash
mathtype-rs '\sqrt{x^2+1}' --to mathml
```

```xml
<m:math xmlns:m="http://www.w3.org/1998/Math/MathML" display="block"><m:mrow><m:msqrt><m:mrow><m:msup><m:mi>x</m:mi><m:mn>2</m:mn></m:msup><m:mo>+</m:mo><m:mn>1</m:mn></m:mrow></m:msqrt></m:mrow></m:math>
```

`--to` 接受 `latex`、`mathml`、`omml`、`mtef`、`svg`、`png`、`emf`、`eps`，省略时默认 `svg`。`--from` 省略时按输入推断，`--in` 与 `--out` 从文件读写。`--size` 设全尺寸点数（默认 18），`--scale` 设 PNG 的每点设备像素（默认 3）：

```bash
mathtype-rs '\frac{-b\pm\sqrt{b^2-4ac}}{2a}' --to png --out eq.png
```

18 磅、每点 3 设备像素时，PNG 的像素尺寸随本机可用的预览字体变化。`--help` 打印完整用法。`svg` 与 `png`、`emf`、`eps` 一样以字形轮廓输出，不含 `<text>` 文本节点，依赖文本节点的下游脚本需要调整。

各输出格式的用途：

| 格式 | 用途 |
| --- | --- |
| `latex` | 公式源码，便于再编辑与比对 |
| `mathml` | 网页与标记语言流程 |
| `omml` | Word 原生公式，嵌进 OOXML |
| `mtef` | MathType 公式流，供 MathType 再编辑 |
| `svg` | 矢量图，网页与打印 |
| `png` | 位图，按 `--scale` 取设备像素 |
| `emf` | Windows 矢量图元文件，宿主按对象尺寸缩放 |
| `eps` | 印刷与 LaTeX 流程 |

`emf` 输出 Enhanced Metafile，Word 与 LibreOffice 都把它当矢量图片缩放。MathType 6.9 手册的图片格式另有 WMF、GIF、TIFF，本侧有意不实现。WMF 由 EMF 覆盖，EMF 是它的后继，宿主同时接受两者时导出 EMF。GIF、TIFF 由 PNG 覆盖。两者都是位图，常规用途用 PNG 即可，其中 TIFF 在手册里只作为 EPS 的预览图选项，MathType 本身也不能直接保存。手册 7.2.7 的公式图片文件读取也不实现，7.2.8 用图片的替代文本还原公式，这条路在 Rust 桌面程序里价值有限，交换公式请用 `mtef` 或 `omml`。图片格式只用于输出，`--from` 不接受 `svg`、`png`、`emf`、`eps`。

## 字体与字形来源

预览的变量、正文用本机的 Times New Roman，无衬线、等宽、符号、补充记号分别用 Arial、Courier New、Symbol、MT Extra，汉字用宋体（或本机的 Noto CJK 等中文面），Fences 留作 MTEF 里以 typeface 22 记录的字符所用，花体、双线体、哥特体用 MathType 的 Euclid 字母面，公式流里以显式字体定义命名的 Euclid、Euclid Symbol、Euclid Extra 各用同名字面。发布构建内嵌五个 Euclid 字母面，`--font-report` 把它们标为 `source: embedded in the executable`。源码仓库的 `assets/fonts/mathtype/` 只有 `NOTICE`，不含字体文件，其余字面从 `MATHTYPE_RS_FONT_DIR` 目录或本机字体目录读取，取不到时回退 Latin Modern Math 及其自带的数学字母变体字形。
设置 `MATHTYPE_RS_FONT_DIR` 指向存放字体的目录可覆盖对应字面。
字母面为 `eumat1.ttf`、`eumat1b.ttf`、`eumat2.ttf`、`eufrak.ttf`、`eufrakb.ttf`，正文为 `times.ttf`、`timesi.ttf`、`timesbd.ttf`、`timesbi.ttf`，无衬线为 `arial.ttf`、`ariali.ttf`、`arialbd.ttf`、`arialbi.ttf`，汉字为 `simsun.ttc` 或 `simsun.ttf`，另有 `cour.ttf`、`symbol.ttf`、`mtextra.ttf`、`fences.ttf`，Euclid 为 `euclid.ttf`、`euclidi.ttf`、`euclidb.ttf`、`euclidbi.ttf`，Euclid Symbol 为 `eucsym.ttf`、`eucsymi.ttf`、`eucsymb.ttf`、`eucsymbi.ttf`，Euclid Extra 为 `euextra.ttf`、`euextrab.ttf`。目录里没有汉字面时，按字体族查本机的宋体、Noto CJK、Source Han Serif、PingFang、Songti，字体集合按序号取简体中文面。
目录里同时有 ViewPlus 的 `Tiger.ttf`、`Symbol Tiger.ttf`、`Mt Extra Tiger.ttf` 时，它们分别取代 Fences、Symbol、MT Extra 三个槽位的字面。这三款只在目录里选择，本机安装的同名字体不会被自动取用，`--font-report` 把它们标为替身。
文件名大小写不敏感，缺少的文件只影响对应字面。PNG、SVG、EMF 与宿主预览共用一套字形，编辑器画布不受这些设置影响，仍用 Latin Modern 绘制。
运算符、关系符与大运算符按 MathType 的规则从符号编码对应的面绘制，与嵌入对象用同一套判定，不受公式树里字体的影响。大运算符按符号字号放大，带上下限模板的把上下限放在运算符上下居中。积分号的上下限放在积分号右侧，上限顶端与积分号顶端齐平，下限底端与积分号底端齐平，与 MathType 的积分模板一致。Symbol 编码有位置的字符从 Symbol 面取字形。Symbol 编码缺位而 MT Extra 编码有位置的符号（`ℓ`、`ℏ`、`∓`）从 MT Extra 面取字形。两套编码都没有位置的符号按 Symbol 面处理，取不到字形时回退正文字面与 Latin Modern Math。MathType 存进 MT Extra 的字母面字符（`ℝ`、`ℤ`、`ℂ`、`ℚ`、`ℕ`）也从该面取，该面没有的字形仍从 Euclid 字母面取，最后回退 Latin Modern Math。
超过字形高度的圆括号、方括号与大括号用 Symbol 字面的扩展字形（从 `U+F0E6` 起）拼装。内容只比基础字形高一点时，相邻两件的接口要收拢到自然步长的一半以下。顶钩与底钩的竖笔会错开、笔画断开，大括号的中缝竖笔会伸进顶钩与底钩的弧线、把两端填成直角。这类定界符改画纵向拉伸的基础字形。竖线、底括号与上括号用 `fences.ttf` 的部件。根号不论高矮都取 Symbol 字面的 `U+F0D6` 一个整字形，与 MathType 的原生根号同形：被开方高过字形时纵向拉伸，横线从斜笔平顶的左端起画到被开方右缘，转角方整。取不到 Symbol 字面时退回正文字面 `U+221A` 的尺寸变体或纵向拉伸，横线从字形左缘起画，同样止于被开方右缘。角括号没有部件，不论有没有这些字面都按 MathType 的画法画成两笔直线。

要与 MathType 出图字形一致，正文需要正版 Times New Roman 四种样式，无衬线需要正版 Arial 四种样式，另有正版 Courier New、Symbol、MT Extra、宋体、Fences、五个 Euclid 字母面，公式流里出现 Euclid、Euclid Symbol、Euclid Extra 的字体定义时还需要这三个家族。改名为 Times New Roman 的度量兼容替身能通过家族名检查，字形与 MathType 不同，例如 TeX Gyre Termes 斜体被当作 Times New Roman 斜体时，`φ`、`δ` 的轮廓会变。
`mathtype-rs --font-report` 逐槽位列出实际使用的文件、来源、family、subfamily、版本、PostScript 名与 units per em，并标出缺失的槽位与替身字体：

```bash
mathtype-rs --font-report
```

字体运行时加载的设计取舍见 [ADR 0004](adr/0004-euclid-fonts-at-runtime.md)。

## 面板字形对照

```bash
mathtype-rs palette-sheet target/visual
```

为希腊网格与统计面板的每个希腊字母写一张 PNG，文件名是码点（如 `U+03B1.png`）。一张图一行，依次是面板条目插入的字符、一个 quad 空格、手动键入的同一字符。两条路径应当画出同一字形。同目录另写 `README.txt` 与 `font-report.txt`，后者说明这份图用了哪些字面。输出目录里本命令写过的同名文件（`U+*.png`、`README.txt`、`font-report.txt`）会先被清掉，面板里删掉的字不留下旧图，其他文件不动。字体槽缺失或被替身填充时，图中的字形已回退 Latin Modern Math，只能作形状参考。

MR 管线的 `visual:palette` 作业跑这条命令，把 PNG 与字体报告存进作业 artifacts。本仓库的产品验证方式见 [agents/issue-tracker.md](agents/issue-tracker.md) 的产品验证一节。

## 间距样张

```bash
mathtype-rs spacing-sheet target/visual-spacing
```

把同一固定公式按四个内置预设（默认、经典 MathType、紧凑、大字号）各画一张 PNG，文件名是 `spacing-<预设 id>.png`。公式覆盖上下标、分数、根号、定界符、上下限、矩阵、重音与撇号，用来比较预设的字号与间距表。同目录另写 `spacing-sheet.txt`，列出每张图使用的 30 项间距表与 6 项只在预设里生效的参数。另有 `README.txt` 与 `font-report.txt`。输出目录里本命令写过的同名文件（`spacing-*.png`、`spacing-sheet.txt`、`README.txt`、`font-report.txt`）会先被清掉，其他文件不动。

间距表的键与含义见 [ADR 0010](adr/0010-spacing-table-from-mtef.md)。MR 管线的 `visual:spacing` 作业跑这条命令，把 PNG 与间距表存进作业 artifacts。

## 文档级批处理

```bash
mathtype-rs batch-convert doc.docx --to latex --mode export --out out/
mathtype-rs batch-convert doc.docx --to omath --mode replace --json
mathtype-rs batch-convert doc.docx --to ole --mode replace
```

`--mode` 取 `report`（默认，只出清单与统计，不改文档）、`export`（逐项产出文件，不改文档）、`replace`（文档内替换，默认写 `<名>-converted.docx`）。`--to` 取 `latex`、`mathml`、`omath`、`png`、`ole`。`ole` 把公式写成 MathType 嵌入对象，只适用于 `report` 与 `replace`。新建对象使用 `Equation.DSMT4`，宽、高与基线按 MathType 7 自己排版同一公式时给出的对象框写入：框取墨迹四周各留 2 磅，再向上取整到整磅，字形度量与模板规则取自仓库内置的静态表，不依赖本机的 MathType 与字体。默认字号下，文档在 Word 里用 MathType 原样更新保存后，对象的宽、高、垂直位置与所在行行距保持不变；`--size` 改变排版磅值时各尺寸按比例换算，取整可能与 MathType 相差 1 磅。PNG 预览画在同样尺寸的画布上，公式落在 MathType 排它的位置。对象所在的 run 按框的基线下移，行间公式也一样，这是 MathType 更新对象后的写法，下移不改变行高。原位置已是嵌入对象时保留原预览、尺寸与垂直位置。`--dpi`（默认 300）与 `--size`（默认 12 磅）设预览图的分辨率与排版磅值。`--out` 在 `replace` 下是输出 docx 路径，在 `report` 与 `export` 下是输出目录（默认 `<名>-batch`）。`--dry-run` 只打印预览统计，`--json` 额外写出机器可读的 `report.json`。单条公式失败只逐项记录并回调，不中断整篇。

## 重设公式首选项

```bash
mathtype-rs format-equations doc.docx --preset compact
mathtype-rs format-equations doc.docx --preset 紧凑 --out out.docx --json
mathtype-rs format-equations doc.docx --from clipboard --only 2,4 --out out.docx
mathtype-rs format-equations doc.docx --from new-equation
```

`--preset` 取四个内置预设的 id（`default`、`classic`、`compact`、`large-print`）或名称（默认、经典 MathType、紧凑、大字号），也可给预设文件路径。`--from` 取 `clipboard`（剪贴板里公式流声明的字号、样式、间距）或 `new-equation`（编辑器的新公式偏好，文件是用户数据目录里的 `new-equation.ini`，缺失时按工厂设置）。`--preset` 与 `--from` 只能给一个。`--only` 取 1 起的序号，逗号分隔，只处理这些对象。序号按文档顺序里可格式化的嵌入对象计数。命令读入文档，把每个嵌入式公式对象的 `Equation Native` 流按公式树与基准的首选项重写，再放回原复合文件。对象的其他流、预览、尺寸、ProgID、文档 XML、其他包部件都不变。公式树不保存颜色与标尺记录，这类记录重写时不会写回，逐项结果给出跳过条数。Office Math 公式与不含公式流的嵌入对象不动。默认写 `<名>-formatted.docx`，`--out` 改路径。`report.txt` 与 `--json` 时的 `report.json` 记逐项结果，失败项只记录不中断整次运行，有失败时退出码为 1。文档里没有公式对象时不写出文档，退出码为 0。转换桥的 `/format-equations` 承担同一操作，但只接受四个内置预设，另接受 `from=clipboard|new-equation`、`only`、`count`、`progid`、`parts`。`count` 只用于选区数量校验，省略即放弃该校验。`parts` 直接按 DOCX 包内对象部件名选择目标，与 `only` 互斥。

## LaTeX 到 docx

完整教程见 [tutorial/latex-to-docx.html](tutorial/latex-to-docx.html)，部署在 <https://ouyangjiahong26.github.io/mathtype-rs/tutorial/latex-to-docx/>。教程讲四个阶段的分工、产物结构、字体来源与当前边界，参数与预设键仍以本节为准。

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl /path/to/gb-t-7714-2015-numeric.csl
```

`\input` 按主文件所在目录递归展开，封面环境、目录、分页与参考文献命令在交给 pandoc 前去掉，`\diffmark` 改写成 `\hl`。pandoc 默认用 `--from=latex --to=docx --citeproc`，二进制用 `--pandoc` 指定，找不到或执行失败时命令以非零退出并给出原因。

带 `--preset` 时先按预设重排 pandoc 产物，再把 Office 公式换成 `Equation.DSMT4` 嵌入对象。版式阶段完成章节表格、标题与正文字体字号、页面与页码、行间公式编号、题注 `SEQ` 域、参考文献位置。行间公式的编号是 MathType 原生域：`MACROBUTTON MTPlaceRef` 包住隐藏的 `SEQ MTEqn \h` 计数域，可见编号用 `SEQ MTEqn \c` 重复该计数，所以域更新后逐条连续。按章或按节编号时，每章或每节的第一个公式前有 MathType 的公式节 `MACROBUTTON MTEditEquationSection2`，段内写 `SEQ MTChap \r`、`SEQ MTSec \r`、`SEQ MTEqn \r 0`，运行使用隐藏的 `MTEquationSection` 字符样式，缺少该样式时补上。MathType 7 的右编号读的正是这些公式节与计数域，插入的新公式与本机编号连续。编号带 `ZEqnNum` 编号书签，可供 `mathtype-rs crossref` 引用。正文第一个段落之前另有隐藏的 `MTNumberSettings` 书签记录编号样式与侧别。`\tag{n}` 写成字面编号，`\eqref` 与 `\ref` 指向公式时写成 `REF` 域。只有 `equation`、`align` 这类带编号环境会加编号，`equation*`、`\[...\]`、`$$...$$` 不加编号，保持居中。编号样式与起始值取预设的 `[equation]` 节，可用 `--equation-numbering` 与 `--equation-start` 覆盖。公式阶段完成对象的 OLE 簿记流与预览图，预览按 600 dpi 渲染、公式 12 磅。文档没有公式时照常写出并说明跳过公式阶段。

`--preset` 取内置名 `school-thesis` 或一个 INI 文件。文件只写要覆盖的字段，其余沿用内置值。长度带单位 `cm`、`pt` 或 `twips`，缩进按字符计，行距按倍数计。未知段或未知键报错并指出行号。

| 节 | 键 | 含义 |
| --- | --- | --- |
| `[meta]` | `name` | 预设名 |
| `[page]` | `width`、`height`、`top`、`bottom`、`left`、`right` | 页面尺寸与页边距 |
| `[page]` | `footer` | `page` 放居中 `PAGE` 域，`none` 不放 |
| `[text]` | `west`、`east` | 正文西文与中文字体 |
| `[text]` | `size`、`line-spacing`、`first-line` | 正文字号、行距、首行缩进字符数 |
| `[heading-1]` 至 `[heading-5]` | `west`、`east`、`size`、`bold`、`italic` | 各级标题字体与字形 |
| `[heading-1]` 至 `[heading-5]` | `align`、`line-spacing`、`first-line` | 对齐、行距、首行缩进字符数 |
| `[heading-1]` 至 `[heading-5]` | `space-before-lines`、`space-after-lines` | 段前段后行数 |
| `[heading-1]` 至 `[heading-5]` | `numbering` | `chinese`、`chinese-paren`、`arabic-dot`、`arabic-paren`、`arabic-paren-close`、`none` |
| `[chapter]` | `start` | 第一章序号，样张从 3 起 |
| `[chapter]` | `border`、`separator`、`content-border` | 外框、标题分隔线、内容表格框线宽度 |
| `[chapter]` | `content-size` | 内容表格字号 |
| `[chapter]` | `min-body-row`、`title-row`、`page-break-allowance` | 内容行最小高度、标题行占用、分页余量 |
| `[equation]` | `numbering` | 行间公式编号样式：`plain`、`chapter`、`section` |
| `[equation]` | `start` | 每段编号序列的起始值，默认 1 |
| `[caption]` | `figure`、`table` | 图题与表题的标签 |
| `[bibliography]` | `chapter`、`heading`、`hanging` | 参考文献所属章、标题文字、悬挂缩进字符数 |
| `[macros]` | 任意宏名 | 值为替换文本，提交 pandoc 前把 `\宏名` 换掉 |
| `[strip]` | `environments`、`commands` | 提交 pandoc 前删掉的环境与命令，逗号分隔 |
| `[pandoc]` | `binary`、`args` | pandoc 可执行文件与额外参数，额外参数接在默认 `--from=latex --to=docx --citeproc` 之后，参数可用双引号包含空格 |
| `[compat]` | `mode` | 兼容模式，样张为 15，对应 Word 2013 |

## 公式编号与交叉引用

```bash
mathtype-rs number doc.docx --style chapter --side right
mathtype-rs crossref doc.docx --to 2
mathtype-rs modify-break doc.docx --at 2 --chapter 5
mathtype-rs modify-break doc.docx --at 2 --section 3
mathtype-rs modify-break doc.docx --at 2 --delete
```

编号写进右侧（或左侧）制表位上的域，`--at N` 只编第 N 条。`--style` 取 `plain`、`chapter`、`section`、`paragraph`，`--side` 取 `right` 或 `left`。引用写成指向编号书签的 REF 域，编号变化后更新域即同步，`--to latest` 指向最近一个编号。两条命令都用 `--out` 指定输出路径。

`modify-break` 改已有章节断点的章号或节号，或删除断点。`--at N` 按文档顺序数断点，从 1 起，章断点与节断点合计，一个 MathType 公式节算一个。`--chapter M` 与 `--section K` 给新值，可只给一个，也可两个都给。断点里的复位值是绝对值，改或删只影响目标段落，后面的断点保留原值。目标段不带所请求的计数时报错，例如对纯节断点传 `--chapter`。`--delete` 不能与改值同用。默认写 `<名>-breaks.docx`，`--out` 改路径，输入不原地改写。更新域后编号重排。

`mathtype-rs docx --preset` 生成的文档已经带同一套编号域与 `ZEqnNum` 编号书签，可以直接用 `crossref` 引用，不必再运行 `number`。

## 网页导出

```bash
mathtype-rs export-html doc.docx web/ --script=katex --math=mathml
```

`--script` 取 `none`、`mathjax`、`katex`，`--math` 取 `mathml` 或 `image`。

## 剪贴板互通

```bash
mathtype-rs clip-copy '\int_0^1 x^2 dx'
mathtype-rs clip-paste
```

`clip-copy` 把公式以 MTEF、HTML、LaTeX、PNG 四种形式写进剪贴板，宿主按自己的能力挑一种粘贴，不受编辑器“剪切与复制”设置影响。`clip-paste` 读回剪贴板里的公式并输出 LaTeX。剪贴板纯文本是制表符分隔的表格时，输出矩阵的 LaTeX。

## 转换桥

```bash
mathtype-rs --serve              # 临时端口，默认形式
mathtype-rs --serve 0            # 同上，显式写 0
mathtype-rs --serve 8760         # 固定端口，兼容旧加载项
mathtype-rs --serve --allow-origin http://127.0.0.1:4000
# POST /convert?from=latex&to=omml
# POST /document/register?path=<当前文档>
# GET  /health
# POST /document-health
```

只绑定回环地址，随进程退出而结束，供不能启动进程的宿主加载项调用，与命令行共用同一套转换实现。宿主侧怎么接见 [architecture.md](architecture.md) 的宿主集成一节。

不带端口或写 0 时，由系统分配临时端口。桥启动后生成 32 字节随机令牌，把协议版本、实际端口、令牌、进程号与版本写进用户数据目录的发现文件：

- Windows：`%APPDATA%\mathtype-rs\bridge.json`
- Linux：`$XDG_DATA_HOME/mathtype-rs/bridge.json`，未设置时为 `~/.local/share/mathtype-rs/bridge.json`

发现文件在 Unix 上权限为 0600。桥正常退出时只在文件仍属于自己时删除它。加载项先读发现文件，用其中的端口和令牌连接。读不到文件时退回 `http://127.0.0.1:8760` 的旧协议。

除 `OPTIONS` 预检外，所有请求都要带 `Authorization: Bearer <令牌>`，`GET /health` 也不例外。令牌缺失或错误时，桥在读请求体之前返回 401。`Host` 只接受 `127.0.0.1` 或 `localhost`。CORS 不再回 `*`，而是按来源回显白名单并写 `Vary: Origin`，默认白名单为 `null`、`file://`、`http://127.0.0.1:3890`、`http://localhost:3890`，`--allow-origin` 可重复追加。WPS 在 Windows 上的 CEF 以 `file://` 报告本地页面来源。

接收 `path` 与 `out` 的端点只允许用户主目录、桥暂存目录（用户数据目录下的 `mathtype-rs-bridge`）和通过 `POST /document/register?path=` 登记的 docx。路径先规范化，越界或符号链接逃逸返回 403。WPS 加载项在每个文件级命令前登记当前文档。`/format-equations` 的 `preset` 只接受内置预设。请求体上限为 64 MiB。

插入端点 `POST /object`、`POST /snippet`、`POST /objectize` 把公式写成 MathType 嵌入对象，默认按 12 磅（小四）排版：对象流声明的字号表 full 为 12，预览图按同一张表渲染，插入小四正文的文档时公式与正文同级。剪贴板的位图回退也取这个字号，与同一份负载里的 MTEF 一致。

`POST /document-health` 接受 `.docx` 容器字节，返回公式对象数量与缺少嵌入数据、被 WPS 包装、含字面 `^` 或 `_` 的对象序号列表，判定规则见 [wps-addin-linux-install.md](wps-addin-linux-install.md) 的“保存文档的数据风险”一节。
