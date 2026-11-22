# mathtype-rs

![mathtype-rs](assets/banner.svg)

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#许可)

用 Rust 重建的公式编辑与互通能力，对标商业公式编辑器 MathType 的功能面与文档互通能力。

## 简介

一篇实际在用的 Word 或 WPS 文档里，公式往往有两种来源：宿主自己的原生公式，以及以嵌入对象形式存的 MathType 公式。用户的两者都要能打开、能编辑、能转换，而 MathType 是闭源商业软件，不提供 Linux 版本，也没有可脚本化的接口，于是把一篇文档里几百条公式转成别的格式只能靠手工。

mathtype-rs 把这条链路整体重做一遍，用好几个可以独立测试的 Rust crate 覆盖它：

- 公式的编辑内核，包含公式树、槽位模型、二维光标导航与撤销栈。
- LaTeX、Presentation MathML、Office 原生公式（OMML）、MTEF 四种格式与公式树的双向转换。
- 排版与绘制分离：排版产出带位置的盒子树，绘制再把它变成屏幕像素、PNG、SVG、EPS 与宿主预览用的 EMF。
- 面向 .docx 的读写、批量转换、公式编号与交叉引用、网页导出。
- 桌面编辑器与 Word、WPS 两个加载项共用同一份核心。导出与宿主预览共用同一套字形，编辑器画布仍用 Latin Modern 绘制，手写体、双线体与哥特体的屏幕字形与导出可能不同。

## 当前能力（0.2.1）

| 能力 | 现状 |
| --- | --- |
| 公式模型与编辑内核（`mt-core`、`mt-edit`） | 可用。公式树、按视觉顺序暴露的槽位模型、路径导航、模板插入、二维光标、撤销历史。`mt-core` 不依赖任何第三方 crate，是全部其它 crate 的共同契约。 |
| 格式互通（`mt-tex`、`mt-mathml`、`mt-omml`、`mt-mtef`） | 可用。四种格式都与公式树双向转换。转换器互不调用，需要串联时由上层负责，避免出现隐式转换链。 |
| 排版与绘制（`mt-layout`、`mt-render`） | 可用。盒子树与终端输出格式解耦，同一棵树导出 SVG 与 PNG 的结果由同一套盒子决定。PNG、SVG、EMF 共用一套字形，设置 `MATHTYPE_RS_FONT_DIR` 后手写体、双线体与哥特体使用 MathType 的 Euclid 字母面，没有这些字体时用 Latin Modern 自带的数学字母变体字形。 |
| 文档读写（`mt-docx`） | 可用。轻索引定位段落、公式、嵌入对象与图片，只改需要改的部件，其余部件原样写回。 |
| 样张版式（`mt-docx-layout`） | 可用。按 INI 预设把 pandoc 产物排成学校样张：章节表格、五级标题、正文版式、页面与页码、行间公式编号、题注 `SEQ` 域、参考文献位置。内置 `school-thesis`。 |
| 批量转换（`mt-batch`） | 可用。清单、导出、替换三种模式，目标可为 LaTeX、MathML、Office Math、PNG 或 MathType 嵌入对象，失败逐项记录并回调，不因单条公式失败中断整篇。 |
| 公式编号与交叉引用（`mt-numbering`） | 可用。编号由 Word 域（MACROBUTTON 加 SEQ）生成，引用是指向编号书签的 REF 域，更新域即重排，支持按章与按节复位计数器。 |
| 网页导出（`mt-html`） | 可用。文档结构映射为 HTML，公式为行内 MathML 或 PNG，可选 MathJax 与 KaTeX 脚本，图片写进 `media/` 目录或内嵌为 data URI。 |
| 桌面编辑器（`apps/mathtype`） | 可用。11 个常显面板与 7 个分类面板插入模板与符号，画布直接编辑并带标尺，底栏管样式、缩放与颜色，附公式库。同一份二进制还提供命令行与回环 HTTP 转换接口。 |
| 转换桥（`mathtype-rs --serve`） | 可用，只绑定回环地址，随进程退出而结束。给无法启动进程的网页型加载项（WPS）调用同一套转换实现。 |
| 嵌入对象服务器（`apps/ole-server`） | Windows 宿主走 COM 激活路径：双击文档里的公式对象拉起编辑器，保存后写回对象存储。Windows 侧插入、激活、回写与保存重开全链路通过（`apps/ole-server/verify.ps1` 9 步）。WPS 侧激活仍需用户手动双击验证。 |
| Word 加载项（`apps/word-addin`） | 原生 COM Ribbon 加载项，只编译于 Windows。提供插入与转换公式的命令。 |
| WPS 加载项（`apps/wps-addin`） | 命令面为 Word 的子集：插入、编辑、转 LaTeX、导出 PNG、批量转换、导出网页、编号与交叉引用。Linux 侧实测宿主不激活第三方 OLE 服务器，因此改走转换桥加文件级编辑（ADR 0003）。加载项完整加载需要用户在 WPS 界面里做一次性授权。 |

跨平台状态：Linux 上桌面编辑器、命令行、转换桥与文档处理全部可用，宿主的进程内对象激活不可用（宿主不支持，见 ADR 0003）。Windows 上另有 COM 加载项与嵌入对象服务器，Word 侧插入、激活与回写已通过全链路验证。

## 架构

设计的第一条约束是把“公式树”做成唯一共享契约：`mt-core` 定义 `Math`、`Node`、`Path` 与全部模板，不依赖任何其它 crate。每个模板按视觉顺序暴露固定长度的槽位序列，编辑、排版、序列化都只走这一个接口，不各自去匹配节点类型。

第二条约束是按数据流向切 crate：格式各自成 crate，排版与绘制分离，编辑模型不依赖图形库，界面与加载项放在 `apps/`。

```mermaid
flowchart TB
    subgraph contract["契约"]
        core["mt-core<br/>公式树、槽位模型、路径"]
    end
    subgraph convert["转换与编辑"]
        tex["mt-tex"]
        mathml["mt-mathml"]
        omml["mt-omml"]
        mtef["mt-mtef"]
        edit["mt-edit"]
    end
    subgraph draw["排版与绘制"]
        layout["mt-layout<br/>公式树排成盒子树"]
        render["mt-render<br/>盒子树画成位图与矢量"]
    end
    subgraph doc["文档处理"]
        docx["mt-docx"]
        docx_layout["mt-docx-layout"]
        html["mt-html"]
        preset["mt-style-preset"]
        batch["mt-batch"]
        numbering["mt-numbering"]
    end
    docx_layout --> docx
    subgraph apps["应用"]
        editor["mathtype-rs<br/>编辑器、命令行、转换桥"]
        ole["ole-server"]
        word["word-addin"]
        wps["wps-addin"]
    end
    convert --> contract
    draw --> contract
    doc --> convert
    doc --> draw
    apps --> doc
    apps --> draw
    wps -.->|转换桥| editor
    ole -.->|编辑交接| editor
```

### 格式互通

四种外部格式各自与公式树双向转换。公式树的节点带原子类与字体信息，因此相邻项的间距、数学字母变体的码位、字号预设都从树上直接读出，不需要转换器各自做排版决定。

```mermaid
flowchart LR
    latex["LaTeX"]
    mathml["Presentation MathML"]
    omml["Office 原生公式 OMML"]
    mtef["MTEF 嵌入对象数据流"]
    tree["公式树<br/>mt-core::Math"]
    layout["盒子树<br/>mt-layout"]
    out["屏幕、PNG、SVG、EPS、EMF"]
    latex <--> tree
    mathml <--> tree
    omml <--> tree
    mtef <--> tree
    tree --> layout
    layout --> out
```

### 宿主集成

文档里承载公式分两层。轻量一层是剪贴板与纯文本：写 Office 原生公式与 MathML、LaTeX 文本，不依赖我们的组件也能被宿主识别。完整一层是自己的嵌入对象数据流，保存公式树与样式，重新打开后可以继续编辑。

两个宿主的机制不同，因此主机制选在双方都能走的嵌入对象服务器上，Word 与 WPS 各写一层薄适配。Word 一侧另有原生 COM 加载项：

```mermaid
sequenceDiagram
    participant H as 宿主 Word
    participant S as ole-server
    participant E as mathtype-rs 编辑器
    H->>S: 双击文档里的公式对象，激活
    S->>E: 以 --edit 交接公式文件
    E->>E: 编辑并保存
    E->>S: 写回 MTEF 数据流
    S->>H: 通知宿主落盘
```

Linux 上宿主没有 COM 与类注册机制，双击第三方对象时不激活也不报错，进程内这条路走不通。替代方案是把编辑降级到文件级：加载项把文档路径与对象序号交给转换桥，桥直接读写 docx 部件，全程不调用宿主的保存，因此宿主不会重写整篇文档：

```mermaid
sequenceDiagram
    participant W as WPS 加载项
    participant B as 转换桥 mathtype-rs --serve
    participant D as docx 部件
    W->>B: 提交选中的 LaTeX 或对象序号
    B->>D: 读改对象流、预览图、形状尺寸
    Note over W,D: 不调用宿主保存，关闭重开生效
```

### 对象里存了什么

公式对象是一个 OLE 复合文件，作为部件挂在文档里。同一份公式在里面存两遍，一遍给别的公式工具读，一遍给编辑器读：

```mermaid
flowchart TB
    docx["document.docx"]
    docx --> shape["word/document.xml<br/>w:object 的形状、尺寸与预览图"]
    docx --> emb["word/embeddings/oleObject1.bin"]
    emb --> cfb["OLE 复合文件"]
    cfb --> native["Equation Native 流<br/>EQNOLEFILEHDR 加 MTEF"]
    cfb --> latex["MathTypeRs Equation 流<br/>UTF-8 LaTeX，编辑器重开时先信它"]
```

对象的归属由 ProgID 决定。新建对象默认写 `Equation.3`，传 `Equation.DSMT4` 就写成 MathType 自己的对象，MathType 用户可以照常双击编辑。两个流写的是同一棵公式树，所以与 MathType 用户协作不需要转换。

## crate 地图

| crate | 职责 |
| --- | --- |
| `mt-core` | 公式树、槽位访问、路径导航。所有其它 crate 的共同契约 |
| `mt-tex` | LaTeX 源码与公式树的双向转换 |
| `mt-mathml` | Presentation MathML 与公式树的双向转换 |
| `mt-omml` | Office 原生公式与公式树的双向转换 |
| `mt-mtef` | 嵌入对象数据流与偏好预设的读写 |
| `mt-docx` | .docx 容器读写与轻索引：定位段落、公式、嵌入对象、图片，替换与插入，未触碰部件原样写回 |
| `mt-docx-layout` | 样张版式的 INI 预设与文档级重排：章节表格、标题与正文版式、页面与页码、公式编号、题注、参考文献 |
| `mt-html` | .docx 导出为网页：结构映射为 HTML，公式为行内 MathML 或 PNG，图片入 `media/` 目录或 data URI 内嵌 |
| `mt-style-preset` | 样式预设的文本格式、内置预设，与 `LayoutStyle`、MTEF 偏好的互转 |
| `mt-batch` | 文档级批量转换：枚举全篇公式、预览统计、逐项转换（清单、导出、替换三种模式）、失败逐项记录、中止回调 |
| `mt-numbering` | 公式编号与交叉引用：SEQ、MACROBUTTON、REF 域生成，编号段落组装，章与节复位域，编号设置持久化 |
| `mt-layout` | 公式树排成带位置的盒子树。字形度量抽象，间距表与字体槽可由预设注入 |
| `mt-render` | 盒子树输出到屏幕、PNG、SVG、EPS、EMF |
| `mt-edit` | 编辑模型：光标导航、模板插入、撤销、面板内容 |
| `apps/mathtype` | 桌面编辑器，同一份二进制还提供转换命令行与回环 HTTP 转换接口 |
| `apps/ole-server` | 嵌入对象服务器：宿主双击激活与保存写回 |
| `apps/word-addin` | Word 加载项：在文档里插入与转换公式 |
| `apps/wps-addin` | WPS 加载项：命令面为 Word 的子集，纯 JS 资源树，不是 Rust 包 |

## 安装

```bash
# 安装命令行，命令名为 mathtype-rs
cargo install --git https://jihulab.com/cislunarspace/mathtype-rs mathtype-rs

# 或者在克隆里自行构建
git clone https://jihulab.com/cislunarspace/mathtype-rs
cd mathtype-rs
cargo build --release
# 二进制：target/release/mathtype-rs
```

- Rust 1.85 及以上，edition 2024。
- 数学字体 Latin Modern Math 随 `mt-render` 一同分发，作为排版与渲染的保底。MathType 的 Euclid 字母面不随包分发，留在仓库的 `assets/fonts/mathtype/` 供开发使用，运行时由 `MATHTYPE_RS_FONT_DIR` 指向该目录，来源与使用范围见同目录 `NOTICE`。正文、无衬线、等宽、Symbol、MT Extra、Fences、Euclid、Euclid Symbol、Euclid Extra、汉字字体运行时从本机读取，汉字优先用宋体，取不到时回退到仍可用的面，最后是 Latin Modern Math。手写体、双线体、哥特体没有对应字体时回退 Latin Modern 自带的数学字母变体字形，Fences、Euclid、Euclid Symbol、Euclid Extra 没有对应字体时按字符原有的字面绘制。
- 图形编辑器需要桌面环境与 OpenGL，Linux 上走 Wayland 或 X11。
- `apps/word-addin` 与 `apps/ole-server` 只在 Windows 编译，Linux 工作区构建时它们是空 crate。
- 跑完整测试需要 `soffice`（LibreOffice）：`mt-docx` 与 `mt-html` 的交叉验证、`mt-render` 的 EMF 测试都用它做参考实现。Debian 与 Ubuntu 上装 `libreoffice-writer`、`libreoffice-draw`、`libreoffice-math`。

## 用法

### 单次转换

不给参数启动图形编辑器，给公式文本就做一次转换：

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

`--to` 接受 `latex`、`mathml`、`omml`、`mtef`、`svg`、`png`、`eps`，省略时默认 `svg`。`--from` 省略时按输入推断，`--in` 与 `--out` 从文件读写。`--size` 设全尺寸点数（默认 18），`--scale` 设 PNG 的每点设备像素（默认 3）：

```bash
mathtype-rs '\frac{-b\pm\sqrt{b^2-4ac}}{2a}' --to png --out eq.png
```

18 磅、每点 3 设备像素时，PNG 的像素尺寸随本机可用的预览字体变化。`--help` 打印完整用法。`svg` 与 `png`、`emf`、`eps` 一样以字形轮廓输出，不含 `<text>` 文本节点，依赖文本节点的下游脚本需要调整。
预览的变量、正文用本机的 Times New Roman，无衬线、等宽、符号、补充记号分别用 Arial、Courier New、Symbol、MT Extra，汉字用宋体（或本机的 Noto CJK 等中文面），Fences 留作 MTEF 里以 typeface 22 记录的字符所用，手写体、双线体、哥特体用 MathType 的 Euclid 字母面，公式流里以显式字体定义命名的 Euclid、Euclid Symbol、Euclid Extra 各用同名字面。`assets/fonts/mathtype/` 里是仓库自带的五个 Euclid 字母面，其余字面从 `MATHTYPE_RS_FONT_DIR` 目录或本机字体目录读取，取不到时回退 Latin Modern Math 及其自带的数学字母变体字形。
设置 `MATHTYPE_RS_FONT_DIR` 指向存放字体的目录可覆盖对应字面。
字母面为 `eumat1.ttf`、`eumat1b.ttf`、`eumat2.ttf`、`eufrak.ttf`、`eufrakb.ttf`，正文为 `times.ttf`、`timesi.ttf`、`timesbd.ttf`、`timesbi.ttf`，无衬线为 `arial.ttf`、`ariali.ttf`、`arialbd.ttf`、`arialbi.ttf`，汉字为 `simsun.ttc` 或 `simsun.ttf`，另有 `cour.ttf`、`symbol.ttf`、`mtextra.ttf`、`fences.ttf`，Euclid 为 `euclid.ttf`、`euclidi.ttf`、`euclidb.ttf`、`euclidbi.ttf`，Euclid Symbol 为 `eucsym.ttf`、`eucsymi.ttf`、`eucsymb.ttf`、`eucsymbi.ttf`，Euclid Extra 为 `euextra.ttf`、`euextrab.ttf`。目录里没有汉字面时，按字体族查本机的宋体、Noto CJK、Source Han Serif、PingFang、Songti，字体集合按序号取简体中文面。
目录里同时有 ViewPlus 的 `Tiger.ttf`、`Symbol Tiger.ttf`、`Mt Extra Tiger.ttf` 时，它们分别取代 Fences、Symbol、MT Extra 三个槽位的字面。这三款只在目录里选择，本机安装的同名字体不会被自动取用，`--font-report` 把它们标为替身。
文件名大小写不敏感，缺少的文件只影响对应字面。编辑器画布不受这些设置影响，仍用 Latin Modern 绘制。
运算符、关系符与大运算符按 MathType 的规则从符号编码对应的面绘制，与嵌入对象用同一套判定，不受公式树里字体的影响。Symbol 编码有位置的字符从 Symbol 面取字形。Symbol 编码缺位而 MT Extra 编码有位置的符号（`ℓ`、`ℏ`、`∓`）从 MT Extra 面取字形。两套编码都没有位置的符号按 Symbol 面处理，取不到字形时回退正文字面与 Latin Modern Math。MathType 存进 MT Extra 的字母面字符（`ℝ`、`ℤ`、`ℂ`、`ℚ`、`ℕ`）也从该面取，该面没有的字形仍从 Euclid 字母面取，最后回退 Latin Modern Math。
超过字形高度的圆括号、方括号与大括号用 Symbol 字面的扩展字形（从 `U+F0E6` 起）拼装，竖线、底括号、上括号与根号用 `fences.ttf` 的部件。取不到对应字面时退回纵向拉伸。角括号没有部件，不论有没有这些字面都按 MathType 的画法画成两笔直线。

要与 MathType 出图字形一致，正文需要正版 Times New Roman 四种样式，无衬线需要正版 Arial 四种样式，另有正版 Courier New、Symbol、MT Extra、宋体、Fences、五个 Euclid 字母面，公式流里出现 Euclid、Euclid Symbol、Euclid Extra 的字体定义时还需要这三个家族。改名为 Times New Roman 的度量兼容替身能通过家族名检查，字形与 MathType 不同，例如 TeX Gyre Termes 斜体被当作 Times New Roman 斜体时，`φ`、`δ` 的轮廓会变。
`mathtype-rs --font-report` 逐槽位列出实际使用的文件、来源、family、subfamily、版本、PostScript 名与 units per em，并标出缺失的槽位与替身字体：

```bash
mathtype-rs --font-report
```

### 文档级批处理

```bash
mathtype-rs batch-convert doc.docx --to latex --mode export --out out/
mathtype-rs batch-convert doc.docx --to omath --mode replace --json
mathtype-rs batch-convert doc.docx --to ole --mode replace
```

`--mode` 取 `report`（默认，只出清单与统计，不改文档）、`export`（逐项产出文件，不改文档）、`replace`（文档内替换，默认写 `<名>-converted.docx`）。`--to` 取 `latex`、`mathml`、`omath`、`png`、`ole`。`ole` 把公式写成 MathType 嵌入对象，只适用于 `report` 与 `replace`。新建对象使用 `Equation.DSMT4`，按当前样式与 DPI 渲染 PNG 预览，并写入形状尺寸。行内对象所在的 run 按公式基线偏移下移，与行内图片一致。原位置已是嵌入对象时保留原预览、尺寸与垂直位置。`--dry-run` 只打印预览统计，`--json` 额外写出机器可读的 `report.json`。

### LaTeX 到 docx

完整教程见 <https://mathtype-rs-ffc9f2.pages.jihulab.net>，源文件是 `docs/tutorial/latex-to-docx.html`。站点访问级别为 private，打开需要登录有仓库权限的极狐账号。教程讲四个阶段的分工、产物结构、字体来源与当前边界，参数与预设键仍以本节为准。

```bash
mathtype-rs docx main.tex -o out.docx --preset school-thesis \
  --bibliography refs.bib --csl templates/gb-t-7714-2015-numeric.csl
```

`\input` 按主文件所在目录递归展开，封面环境、目录、分页与参考文献命令在交给 pandoc 前去掉，`\diffmark` 改写成 `\hl`。pandoc 默认用 `--from=latex --to=docx --citeproc`，二进制用 `--pandoc` 指定，找不到或执行失败时命令以非零退出并给出原因。

带 `--preset` 时先按预设重排 pandoc 产物，再把 Office 公式换成 `Equation.DSMT4` 嵌入对象。版式阶段完成章节表格、标题与正文字体字号、页面与页码、行间公式编号、题注 `SEQ` 域、参考文献位置。公式阶段完成对象的 OLE 簿记流与预览图，预览按 600 dpi 渲染、公式 12 磅。文档没有公式时照常写出并说明跳过公式阶段。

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
| `[caption]` | `figure`、`table` | 图题与表题的标签 |
| `[bibliography]` | `chapter`、`heading`、`hanging` | 参考文献所属章、标题文字、悬挂缩进字符数 |
| `[macros]` | 任意宏名 | 值为替换文本，提交 pandoc 前把 `\宏名` 换掉 |
| `[strip]` | `environments`、`commands` | 提交 pandoc 前删掉的环境与命令，逗号分隔 |
| `[pandoc]` | `binary`、`args` | pandoc 可执行文件与额外参数，额外参数接在默认 `--from=latex --to=docx --citeproc` 之后，参数可用双引号包含空格 |
| `[compat]` | `mode` | 兼容模式，样张为 15，对应 Word 2013 |

### 公式编号与交叉引用

```bash
mathtype-rs number doc.docx --style chapter --side right
mathtype-rs crossref doc.docx --to 2
```

编号写进右侧（或左侧）制表位上的域，`--at N` 只编第 N 条。引用写成指向编号书签的 REF 域，编号变化后更新域即同步，`--to latest` 指向最近一个编号。

### 网页导出

```bash
mathtype-rs export-html doc.docx web/ --script=katex --math=mathml
```

`--script` 取 `none`、`mathjax`、`katex`，`--math` 取 `mathml` 或 `image`。

### 剪贴板互通

```bash
mathtype-rs clip-copy '\int_0^1 x^2 dx'
mathtype-rs clip-paste
```

`clip-copy` 把公式以 MTEF、HTML、LaTeX、PNG 四种形式写进剪贴板，宿主按自己的能力挑一种粘贴。`clip-paste` 读回剪贴板里的公式并输出 LaTeX。

### 转换桥

```bash
mathtype-rs --serve 8760
# POST /convert?from=latex&to=omml
# GET  /health
```

只绑定回环地址，供不能启动进程的宿主加载项调用，与命令行共用同一套转换实现。

## 验证

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

测试包含与 LibreOffice 的交叉验证：`mt-docx`、`mt-html` 把生成的文档交给 `soffice` 打开并回读，`mt-render` 的 EMF 输出同样用它校验。CI 在 Ubuntu 与 Windows 两个运行器上跑同一套命令，警告即失败。

## 文档

- [GLOSSARY.md](GLOSSARY.md)：领域词汇与代码地图，提到领域概念时以它为准
- [docs/adr](docs/adr)：架构决策记录，公式模型与 crate 划分、宿主集成、Linux 宿主集成、字体运行时加载
- [docs/wps-activation-report.md](docs/wps-activation-report.md)：WPS 对象激活能力的实测报告
- [AGENTS.md](AGENTS.md)：协作与写作约定

## 致谢

- [Latin Modern Math](https://www.gust.org.pl/projects/e-foundry/lm-math)：随 `mt-render` 分发的数学字体，采用 GUST Font License 与 LPPL 1.3c 双重许可，许可证原文见 `crates/mt-render/assets/fonts/LM-MATH-LICENSE.txt`。
- MathType 的 Euclid Math One、Euclid Math Two、Euclid Fraktur、粗体变体：留在仓库 `assets/fonts/mathtype/` 的开发用字母面，不随发布包分发，仅限本私有仓库内部使用，来源与范围见同目录 `NOTICE`。
- [Noto Serif CJK SC](https://github.com/notofonts/noto-cjk)：`mt-render` 测试用的汉字子集 `crates/mt-render/tests/data/cjk-subset.otf`，采用 SIL Open Font License 1.1，来源与许可证原文见同目录 `NOTICE`。
- [quick-xml](https://github.com/tafia/quick-xml)：`mt-mathml` 与 `mt-omml` 用它解析不可信 XML，读取器直接在借用切片上工作。
- [cfb](https://github.com/mdsteele/rust-cfb)：`mt-mtef` 用它读写 OLE 复合文件容器。
- [ttf-parser](https://github.com/RazrFalcon/ttf-parser)：从字体文件读字形轮廓与度量，排版与光栅化只取解析层，不引入整形栈。
- [png](https://github.com/image-rs/image-png)：`mt-render` 只借它做 PNG 编码，光栅化本身是自写的。
- [eframe 与 egui](https://github.com/emilk/egui)：桌面编辑器的窗口与即时模式界面。
- [windows-rs](https://github.com/microsoft/windows-rs)：`ole-server` 与 `word-addin` 的 COM 与 OLE 互操作。

## 许可

MIT OR Apache-2.0，见 `LICENSE-MIT` 与 `LICENSE-APACHE`。随包分发的 Latin Modern Math 字体按 GUST Font License 与 LPPL 1.3c 授权，与上述代码许可无关。MathType 字体按 MathType EULA 使用，只存放在本私有仓库供开发使用，不进发布包，不得对外再分发。
