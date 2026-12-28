# 架构

这一篇讲 crate 怎么切、公式在各层之间怎么流动、宿主怎么接进来、文档里的对象存了什么。入口与安装见 [README](../README.md)，命令行见 [cli.md](cli.md)。

## 两条设计约束

设计的第一条约束是把“公式树”做成唯一共享契约：`mt-core` 定义 `Math`、`Node`、`Path` 与全部模板，不依赖任何其它 crate。每个模板按视觉顺序暴露固定长度的槽位序列，编辑、排版、序列化都只走这一个接口，不各自去匹配节点类型。

第二条约束是按数据流向切 crate：格式各自成 crate，排版与绘制分离，编辑模型不依赖图形库，界面与加载项放在 `apps/`。排版与绘制以盒子树为界，盒子树与输出格式解耦，同一棵树导出 SVG 与 PNG 的结果由同一套盒子决定。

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

## 格式互通

四种外部格式各自与公式树双向转换，转换器互不调用，需要串联时由上层负责，避免出现隐式转换链。公式树的节点带原子类与字体信息，因此相邻项的间距、数学字母变体的码位、字号预设都从树上直接读出，不需要转换器各自做排版决定。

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

## 宿主集成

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
    Note over E,S: 关闭窗口时选不保存即取消，对象保留原公式
```

Linux 版 WPS 没有 COM 与类注册机制，双击第三方对象时打不开编辑器，进程内这条路走不通。替代方案是把编辑降级到文件级：WPS 加载项把文档复制成临时副本，再把副本路径与对象序号交给转换桥，桥直接读写副本的 docx 部件，全程不调用宿主的保存，因此宿主不会重写整篇文档。原文档在编辑会话期间保持打开，每次保存写回时短暂关闭重开，关闭编辑器本身不关闭文档。会话开始时目标公式在文档里被选中，写回重开后重新选中：

```mermaid
sequenceDiagram
    participant W as WPS 加载项
    participant B as 转换桥 mathtype-rs --serve
    participant C as 临时副本
    W->>C: 复制原文档，选中目标对象
    W->>B: 提交副本路径、对象序号与会话令牌
    B->>C: 读改对象流、预览图、形状尺寸
    W->>B: 轮询会话状态
    B->>W: 编辑器 Ctrl+S 后的保存修订
    W->>C: 关闭原文档，该修订写回原路径，重新打开并重新选中
    Note over W,C: 编辑器保持打开，每次保存立即写回。关闭编辑器只结束会话
```

两条路径的取舍见 [ADR 0002](adr/0002-host-integration.md) 与 [ADR 0003](adr/0003-linux-host-integration.md)。Windows 侧插入、激活、回写与保存重开全链路通过（`apps/ole-server/verify.ps1` 9 步），WPS 侧激活仍需用户手动双击验证，实测结果见 [wps-activation-report.md](wps-activation-report.md)。

### 主部件的写者

主部件指 `word/document.xml`。一次编辑会话里只有一个组件写它，这个组件是它的写者。上面两条路径各只有一个写者。Word 一侧由宿主自己写，加载项与对象服务器经宿主的接口交接。Linux 一侧是转换桥，它改写的是加载项交来的临时副本，宿主在会话期间不写这份副本。

`mt-docx` 的写回入口给批处理与命令行工具用，即 `Document::replace`、`insert_omath`、`insert_field`、`insert_fragment`、`splice_range`、`resize_object_preview`、`new_equation_object_runs`、`set_part`、`add_part` 与 `into_bytes`。命令行的 `mathtype docx`、批量转换、格式化与编号都属于这一类：读入一份文件，写出另一份文件，工具在打开与写回之间是唯一的写者。

已经有自己编辑器的宿主是文档的写者，不调用这些入口。`mt-docx` 的索引是它打开时那份主部件拷贝上的字节区间，宿主保存之后区间不再指向原来的内容，写回时还会用自己的整份拷贝盖掉宿主的改动。这类宿主按下面的顺序走：

1. 在自己的文档树里定位公式对象，经 `o:OLEObject` 的关系找到对象部件。
2. `mt_mtef::read_from_ole` 与 `parse` 把对象部件里的公式取成公式树，`mt_omml::write` 把公式树写成片段，放进宿主的文档树。
3. 编辑之后 `mt_omml::parse` 把片段读回公式树，`mt_mtef::write` 与 `write_into_ole` 把它落回对象部件。
4. 主部件由宿主自己改，预览图片的关系与对象的形状、尺寸沿用原来的。

新建 MathType 公式对象时，宿主先用 `mt_layout::object_box` 按 MathType 7 的排版规则取得对象框，框的宽、基线以上高度与基线以下深度以 1/32 磅计，宽与高换算成 twips 写入 `w:dxaOrig` 与 `w:dyaOrig`，深度换算成半磅并取负写入所在 run 的 `w:position`，预览画布使用同一宽高，再用 `mt_mtef::write` 与 `mt_mtef::create_ole` 生成对象部件。`mt-layout` 只依赖 `mt-core`，这条路径不引入 `mt-render`、`mt-docx`、`zip` 或 `cfb`。

`mt-docx` 关闭 `editor` 后只剩只读索引，宿主可以拿它读位置，它不写任何部件。规则、被否的做法与代价见 [ADR 0021](adr/0021-single-writer-of-the-main-part.md)，`mt-omml` 的 `tests/host_roundtrip.rs` 是这条路径的可运行参照。

## 应用

桌面编辑器的工具条是 18 个面板按钮（11 个符号与模板面板、7 个分类面板），每个按钮按下弹出该面板的网格。画布直接编辑并带标尺，画布下方有 LaTeX 输入行与状态栏，另附公式库。桌面编辑器、Word 加载项与 WPS 加载项共用同一份核心。

Word 一侧是原生 COM Ribbon 加载项，只编译于 Windows。三个加载项共用一套 19 条的命令面（分组、措辞与顺序见 [ADR 0007](adr/0007-addin-command-surface.md)），入口形态随宿主：Word 与 WPS 是功能区标签页，LibreOffice 是工具条加菜单。公式界面只有 `apps/mathtype` 一份实现，加载项经桥拉起同一个可执行文件，不自己造界面。Word 的功能区另有“浏览”组，按公式、公式编号与章节断点列出正文条目并跳转，它是文档导航界面，不在共享命令面里，也只有 Word 提供。

界面文字按语言资源提供，中文与英文各一套，逐条对应。编辑器与 Word 加载项各带一张中文表和一张英文表，选语言、查表与填占位符由 `apps/i18n` 负责。WPS 加载项的文案在 `main.js`，功能区在安装时按系统语言从两份文件里选一份。LibreOffice 扩展的文案在 `i18n.py`，功能区标题在 `Addons.xcu`。语言跟随系统显示语言，主语言是中文就用中文，否则用英文，不提供手动切换，见 [ADR 0020](adr/0020-ui-text-follows-the-system-language.md)。

## 对象里存了什么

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

WPS 打开并保存文档后会把对象再包一层：外层复合文件只剩 `\x03ObjInfo` 与 `package` 两个流，`package` 本身是复合文件，公式流在内层。读写路径会下钻到公式流所在的那一层，回写时只替换那一层并保留包装形态，下钻层数有上限。

## crate 地图

| crate | 职责 |
| --- | --- |
| `mt-core` | 公式树、槽位访问、路径导航。所有其它 crate 的共同契约 |
| `mt-tex` | LaTeX 源码与公式树的双向转换 |
| `mt-mathml` | Presentation MathML 与公式树的双向转换 |
| `mt-omml` | Office 原生公式与公式树的双向转换 |
| `mt-mtef` | 嵌入对象数据流与偏好预设的读写 |
| `mt-docx` | .docx 容器读写与轻索引：定位段落、公式、嵌入对象、图片，替换与插入，未触碰部件原样写回。关闭默认特性时只剩轻索引，不编译 `zip` 与 `cfb` |
| `mt-docx-layout` | 样张版式的 INI 预设与文档级重排：章节表格、标题与正文版式、页面与页码、公式编号、题注、参考文献 |
| `mt-html` | .docx 导出为网页：结构映射为 HTML，公式为行内 MathML 或 PNG，图片入 `media/` 目录或 data URI 内嵌 |
| `mt-style-preset` | 样式预设的文本格式、内置预设，与 `LayoutStyle`、MTEF 偏好的互转 |
| `mt-batch` | 文档级批量转换：枚举全篇公式、预览统计、逐项转换（清单、导出、替换三种模式）、失败逐项记录、中止回调 |
| `mt-numbering` | 公式编号与交叉引用：SEQ、MACROBUTTON、REF 域生成，编号段落组装，章与节复位域，编号设置持久化。关闭默认特性时只剩片段 API，不编译 `mt-docx` 与 `zip` |
| `mt-layout` | 公式树排成带位置的盒子树。字形度量抽象，间距表与字体槽可由预设注入。另按 MathType 7 规则计算新建嵌入对象的对象框 |
| `mt-render` | 盒子树输出到屏幕、PNG、SVG、EPS、EMF |
| `mt-edit` | 编辑模型：光标导航、模板插入、撤销、面板内容 |
| `apps/mathtype` | 桌面编辑器，同一份二进制还提供转换命令行与回环 HTTP 转换接口 |
| `apps/ole-server` | 嵌入对象服务器：宿主双击激活与保存写回 |
| `apps/word-addin` | Word 加载项：在文档里插入与转换公式 |
| `apps/wps-addin` | WPS 加载项：纯 JS 资源树，不是 Rust 包 |
| `apps/i18n` | 界面文字的语言选择、查表与填占位符，编辑器与 Word 加载项共用，不对外发布 |

`apps/word-addin` 与 `apps/ole-server` 只在 Windows 编译，Linux 工作区构建时它们是空 crate。`apps/i18n` 在两个平台都编译。
