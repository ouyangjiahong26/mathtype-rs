# Changelog

本项目的显著变更记录在此文件中。版本号遵循[语义化版本](https://semver.org/lang/zh-CN/)。发布说明取对应版本小节的正文，末尾由发布作业追加两个平台的解压与放入 PATH 的步骤。

## 未发布

### 编辑器与桥

- 编辑器界面按 MathType 6.9 手册的工具栏图重做：工具栏分两行面板按钮（按钮上画符号字形，按下弹出网格）与分类标签条（选中为海军蓝），灰面板、浮雕按钮、白底画布；顶部只留命令，字体在“样式”、字号在“大小”菜单里调；画布下方不再有状态栏与 LaTeX 输入行，失败以消息框报告
- 画布的公式原点固定在左上角，随内容增长向右下延伸，已输入部分不再移动
- “大小”菜单新增“公式放大”滑块（只影响画布显示，不改公式字号与导出结果）与恢复按钮
- 桥支持 `--serve [port] --idle SECONDS`：空闲到期自动退出，活跃连接（长编辑会话）期间不计时。LibreOffice 加载项按需拉起桥，空闲 15 分钟自动下线，不再要求手动常驻
- 桥拉起编辑器时依次尝试自身路径与 PATH 里的 `mathtype-rs`，重新构建或升级删除了旧二进制的桥仍能打开新编辑器
- 画布字形全部经 `mt-render` 光栅化，与导出共用同一套字面与度量：Symbol 面的根号、积分号与定界符拼装部件在画布上呈现与导出相同的形状，根号转角方整
- 编辑器光标按秒周期闪烁，移动光标重新计时，打字期间保持可见
- LibreOffice 加载项的落盘格式改为 MathType 原生对象（`Equation.DSMT4`，OLE 复合文件加 PNG 替换图），不再是 LibreOffice Math 对象。Word 与 MathType 打开同一文档可直接编辑这些公式。双击公式进入 mathtype-rs 编辑器（ADR 0005）
- 桥新增三个端点：`/snippet`（LaTeX 到单段落 docx）、`/object`（LaTeX 到复合文件与替换图）、`/equation-of`（复合文件到 LaTeX）
- LibreOffice 加载项新增「转换本文档公式」命令：把文档里所有 LibreOffice Math 公式就地换成 MathType 对象，转换前确认数量，转换不了的留在原处并汇总原因（#155）
- LibreOffice 加载项支持公式编号与交叉引用：编号公式是行间公式加 Writer 的 `MTEqn` 编号范围字段，放在右制表位上，带与 Word 侧同名的 `ZEqnNum` 书签；编号样式（`plain`、`chapter`、`section`）与起始值由「公式编号设置」存进文档；新增「插入引用」命令，列出带编号的公式并插入引用字段；公式删掉后用「更新」或 F9 重排编号（ADR 0006，#156）

### 加载项

- 命令「显示公式」改名「行间公式」，三个加载项同步。英文 display 与 inline 相对，但中文的「显示」首先是动词，这个命令名会被读成把已有公式展示出来，与「编辑公式」混淆（ADR 0007）
- 三个加载项共用一套 17 条的命令面（ADR 0007）：分组、措辞、顺序一致，入口形态随宿主。新增对照测试读三家的标记逐组比对
- LibreOffice 加载项的扩展包改为把脚本装进包内 `python/` 目录，清单声明目录为 framework-script，菜单、工具条与事件绑定改为经包缓存地址（`user:uno_packages`）寻址脚本。此前的根级脚本条目在 LibreOffice 26.2 上注册失败（报「启用时出错」），绑定指向的用户脚本目录也从未指向包内脚本。修复后扩展管理器与 `unopkg add` 都能直接安装。绑定带包文件名，`.oxt` 不能改名后安装，且只能按用户安装
- WPS 加载项补「转为公式」与「智能切换」，命令面到 17 条。「转为公式」把选区的 LaTeX 经桥的 `/clipboard/write` 交给宿主粘贴成 Office 原生公式，与 Word 侧同一条路
- LibreOffice 加载项新增工具条「MathType-rs」（17 个带图标的按钮，分组之间有分隔线）和同名的工具菜单子菜单。编号改用 Writer 的 `MTEqn` 编号范围字段与 `ZEqnNum` 书签上的引用字段，「公式编号设置」把样式与起始值存进文档的用户定义属性，删改公式后按 F9 重排。「下一章」「下一节」插入空的一级、二级标题。原「插入公式」对话框的编号选项由四条插入命令取代，编号样式与起始值改由「公式编号设置」设置。新增复制公式、转为公式、转为 LaTeX、智能切换、导出 PNG、批量转换、导出网页、检查转换服务。只有本宿主有的「转换本文档公式」与「插入引用」留在菜单末尾
- Word 加载项功能区改为 5 组 17 条：补「行间公式」「左编号公式」「编辑公式」「复制公式」「公式编号设置」「检查转换服务」，「插入公式对象」改名「内联公式」，无选区时插入空对象并打开编辑器。「公式编号设置」在 Word 里是一个菜单，四种编号样式各占一项。图标经 `getImage` 回调从 DLL 旁的 `images\` 读取，`install.ps1` 把共用的 PNG 转成透明色为品红的 BMP

### 升级须知

- mt-edit 的 `Palette` 新增公开字段 `short`（工具条按钮上的短标签）。按字段全写构造 `Palette` 字面量的代码需要补上该字段。

## v0.4.0

工作区 14 个库 crate 与 3 个应用 crate 升到 0.4.0。本轮修三处预览与 MathType 不一致的地方：定界符内侧间距、矩阵行距与 EMF 预览的坐标精度。mt-layout 的 `FontMetrics` 与 `Spacing` 有破坏性变更，见升级须知。

### 排版与预览

- 字符形式的圆括号、方括号与大括号在括号内侧留 MathType 的 0.05 em，新增公开常量 `DELIMITER_SPACE` 与样式预设键 `delimiter-space`（#148、!170）
- 矩阵行距按 MathType 的 150% 行间隔排版，与 aligned、pile 共用同一规则，高行不再与相邻行叠压（#149、!168）
- EMF 预览的设备单位从 1 点改为 1/20 点，保住小字号根号的细笔画，宿主看到的物理尺寸不变（#147、!169）

### 工程

- `ci/README.md` 写明 crates.io 发布与 yank 的步骤（#146、!167）

### 升级须知

- mt-layout 的 `FontMetrics` 删除带默认实现的 `math_leading`。覆盖了这个方法的 trait 实现需要删掉它，调用它的代码需要另取这个量。
- mt-layout 的 `Spacing` 新增公开字段 `delimiter_space`。按字段全写构造 `Spacing` 字面量的代码需要补上该字段，或改用 `Spacing::default()`。
- `Spacing::KEYS` 在 `fence-kern` 之后多出 `delimiter-space`，其后各项依次后移一位，按位置取值的代码需要重新核对。
- 样式预设的 `[spaces]` 一节新增 `delimiter-space` 键，默认 0.05 em，`compact` 预设取 0.04 em。没有这个键的旧预设文件按默认值排。
- 含字符括号的公式变宽，每对括号约 0.1 em。矩阵行距变大，含矩阵的公式高度与定界符尺寸随之变化，文档里已有的嵌入对象预览图需要重新生成。
- EMF 路径坐标的单位变为 1/20 点，宽度或高度超过 1638 点的图片按更低密度写出。按整点解析 EMF 坐标的代码需要按参考设备换算。
- 从 crates.io 安装的 14 个库 crate 升到 0.4.0，依赖声明里的 `mt-*` 版本从 0.3 改为 0.4。

## v0.3.2

修正 0.3.1 的公开接口变化。`mt-render` 的 `RenderOptions` 恢复 `padding_em` 一个字段，0.3.0 的下游代码可以原样编译。行内预览需要的按轴边距改为新增的 `Padding` 入口，渲染结果不变。0.3.1 在 crates.io 上标为 yank，新解析请用 0.3.2。

### 渲染

- `RenderOptions` 恢复 `padding_em`，新增按轴边距的 `Padding` 与 `image_bounds_with_padding`、`image_metrics_with_padding`、`render_with_padding`、`render_png_with_padding`（#145）

### 升级须知

- 0.3.1 删除 `RenderOptions::padding_em` 的变化已撤回。按 0.3.0 写法构造 `RenderOptions` 的代码在 0.3.2 上无需修改。
- 按 0.3.1 的 `vertical_padding_em` 与 `horizontal_padding_em` 写的代码需要改回 `padding_em`，或改用新的 `Padding` 入口。
- 从 crates.io 安装的 14 个库 crate 升到 0.3.2，0.3.1 已 yank。

## v0.3.1

工作区 14 个库 crate 与 3 个应用 crate 升到 0.3.1。本轮集中修 WPS 加载项的编辑会话与命令链路，补齐编号复位命令，并修正预览里的高根号、短长高定界符与行内边距。mt-render 的 `RenderOptions` 与 mt-numbering 的 `BOOKMARK_PREFIX` 有对外可见的变化，见升级须知。

### 加载项与编辑器

- WPS 功能区改为五个分组并补齐按钮图标（#130、!150）
- WPS 恢复功能区六个按钮的回调（#137、!162）
- 编辑公式时标记对象，Ctrl+S 立即写回文档（#134、!157）
- 编辑公式只改临时副本，会话期间不再关闭文档（#126、!154）
- 插入公式前复核文档切换与未保存修改（#139、!160）
- 复制公式请求命中桥的剪贴板路由（#136、!159）
- 手交会话关闭弹确认，取消不再写回并插入对象（#127、!151）
- 输入框保留键入内容，空框交出画布快捷键（#138、!161）
- 加载项版本统一取工作区版本（#133、!156）

### 文档处理

- 预设版式写 MathType 公式节，编号不再跳号（#129、!153）
- 版式阶段写入预设正文的默认字体（#132、!155）
- 编号书签改用 ZEqnNum 并移入 MathType 显示内（#135、!158）
- 补下一章与下一节编号复位命令（#131、!149）

### 排版与预览

- 高根号改用 Symbol 面的 U+F0D6 字形（#128、!152）
- 行内公式预览去掉左右透明边距（#140、!163）
- 短长高的定界符改用纵向拉伸的基础字形（#141、!164）

### 升级须知

- mt-render 删除 `RenderOptions` 的 `padding_em` 字段，拆成 `vertical_padding_em` 与 `horizontal_padding_em`。按字段全写构造或读取该字段的代码需要改。
- mt-numbering 的 `BOOKMARK_PREFIX` 从 `_RefMTEq` 改为 `ZEqnNum`，新写的书签名随之变化。旧文档包在域外的书签仍可识别。
- 从 crates.io 安装的 14 个库 crate 升到 0.3.1。
- 以上 `RenderOptions` 的字段变化已在 v0.3.2 撤回，见 v0.3.2 小节。

## v0.3.0

工作区 14 个库 crate 与 3 个应用 crate 升到 0.3.0。本轮补齐 MathType 字形与模板的细节，docx 公式编号改用原生域，命令行与包名改为 mathtype-rs，并接上双平台 Release 流水线。mt-layout 的公开常量与 LayoutStyle 字段有破坏性变更，见升级须知。

### 字形与面

- ∃ 写进符号面并带位置码（#109、!131）
- `\mid` 写入 Symbol 面 0x7C 位置码（#110、!132）
- 横括模板写 MathType 的横括字形与字号恢复（#111、!133）
- 预览与 MTEF 共用一张字号表，积分上下限按 SUB、字形按 SYM 取字号（#112、!134）
- 双竖线在预览里保留 MathType 的高度下限（#113、!135）
- 横方括号模板写 Fences 面 U+EC0D 与 U+EC0C（#114、!136）

### 文档处理

- docx 公式编号改用 MathType 原生域，更新域即重排，mt-numbering 新增 `numbering_field_runs_at` 并公开 `BOOKMARK_PREFIX`（#117、!143）
- WPS 加载项插入公式前先关闭文档再回写，编辑会话结束后重新打开，避免文件锁冲突（#119、!140、#124、!147）

### 界面与文档

- 输入框提交保留行首反斜杠，`\frac` 不再变成 fracab（#122、!145）
- 编辑器打开公式时输入框不再回显内置样例（#123、!146）
- 精简 README，架构与用法细节移入 `docs/`（#121、!141）
- 新增 LaTeX 到 docx 的网页教程并发布到 Pages（#118、!137）
- 补写 WPS 加载项的安装、验证与卸载说明（#120、!142）

### 命名与工程

- 命令行与包名从 mathtype 改为 mathtype-rs，补 `--version`（#115、!138）
- 标签推送接上 validate-release、build-linux、build-windows、release 四段流水线，附件为 Linux amd64 与 Windows x64 压缩包及 SHA256SUMS（#116、!144）
- 合并方法改为半线性，落后目标分支的 MR 不能合并（!139）

### 升级须知

- 命令行命令从 `mathtype` 改为 `mathtype-rs`，旧脚本里的命令名需要同步修改。
- mt-layout 删除公开常量 `BIG_OP_SCALE_LIMITS`、`BIG_OP_SCALE_INLINE`、`BIG_OP_SCALE_INTEGRAL`。大运算符的比例改由 `LayoutStyle` 的字段与字号表决定。
- `LayoutStyle` 新增必填字段 `symbol_scale`。按字段全写构造的字面量需要补上该字段，或改用 `Default` 与构造函数。
- 从 crates.io 安装的库 crate 升到 0.3.0。公开删除项只涉及 mt-layout，见上。

## v0.2.1

工作区 14 个库 crate 同步升到 0.2.1。本轮恢复三个 crate 的发布路径并新增 mt-docx-layout：mt-render、mt-html、mt-batch 从 0.1.2 补发，mt-docx-layout 首次发布。MathType 的 Euclid 字体改为运行时加载（ADR 0004），发布包只含 Latin Modern Math，从 crates.io 安装的人设置 `MATHTYPE_RS_FONT_DIR` 后可用同一套字母面。

### 格式互通

- 希腊字母写进希腊面并带位置码，ϕ 与 φ 按字体画出的字形取位置码（#80、#86）
- 符号字符写位置码，Symbol 编码缺位的字符进 MT Extra 面（#81、#94、#99）
- 双竖线定界符用 MathType 的模板与私人字形（#82）
- ≔ 展开成冒号与等号，≽ 写进 Euclid Math Two 面（#100）
- 单上划线不再写成双横线模板（#90）
- 显式空格按 MathType 的虚拟空格码位写出（#95）
- 多行公式的对齐标记按 MathType 的约定读写（#97）

### 文档处理

- 新增 mt-docx-layout：按 INI 预设把 pandoc 产物排成学校样张，章节表格、五级标题、正文版式、页面与页码、题注 SEQ 域、公式编号、参考文献位置（#92）
- mathtype-rs docx 一条命令从 LaTeX 生成带 MathType 对象的 docx（#91）
- 矩阵与 pile 的垂直字段取 MathType 的值，一列矩阵按 pile 写出，pile 每行补齐对齐点（#78、#107）
- 行内公式的预览按基线偏移，OLE 替换的对象同样下移（#64、#67）

### 界面与字形

- 预览按 MathType 的字体表分面，纳入 Fences、Euclid 三族与 Tiger 替身（#63、#70、#71）
- 高定界符与根号改用 Fences 部件拼装，定界符按尺寸变体增长（#73、#75、#84）
- 高定界符按内容高度收拢接缝，部件按字面的左边距落位（#87、#103）
- 汉字按宋体面写出，预览加载 CJK 面，中西文之间留 1/4 em（#74、#76）
- 粗斜体保留倾斜，斜体数字跟随 variable 槽位，大写希腊字母按正体解析（#77、#79、#85）
- 行间积分按行间比例放大，上下限模板与大运算符写出脚本字号记录（#62、#96、#102）

### 修正

- 重音按字形墨迹定位，不再抬高上标，帽线画成两笔细线（#68、#89、#106）
- 上标起点加上基座的斜体校正，高基座的上标抬到基座顶部（#88、#83）
- 标点前不再插入 thin space（#105）
- 多行公式的行距随行内墨迹增高（#104）
- 高左定界符按基础字形的左边距落位（#98）
- 横括按 MathType 的模板与横向字形绘制（#101）

### 工程

- 字符分类表收进 mt_core::faces，MTEF 与标记语言两侧共用（#72）
- Euclid 字体改为运行时加载，mt-render、mt-batch、mt-html 恢复发布（#66，ADR 0004）
- CI 检查跑在合并结果上（#69），预装工具链组件并改用共享缓存卷（#65）
