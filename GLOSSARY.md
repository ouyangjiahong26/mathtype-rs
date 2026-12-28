# GLOSSARY.md

面向公式编辑器的领域词汇与代码位置。提到领域概念时按这里的用词。crate 划分见 `docs/architecture.md`。

## 项目

用 Rust 重建一套完整的公式编辑与互通能力，对标商业公式编辑器 MathType 的功能面与文档互通能力。

- 编辑器：面板驱动的所见即所得编辑，七档字号与逐字符覆盖，样式槽位，公式级间距表，LaTeX 源码可进出。
- 宿主入口：Windows 的 Word 加载项与 WPS 加载项，Linux 的 WPS 加载项，LibreOffice 扩展。公式在宿主文档里是 MathType 原生对象，改完按原生格式写回原位。
- 格式互通：LaTeX、Presentation MathML、OMML、MTEF 四种格式各自与公式树双向转换，另可输出 SVG、PNG、EMF、EPS 图片。转换器互不调用，需要串联时由上层负责。
- 文档处理：整篇 LaTeX 转 docx，含版式预设与参考文献，封面与目录命令在交给 pandoc 前去掉。另有公式编号与交叉引用、章节断点、批量转换、网页导出。
- 通道：命令行覆盖上述全部能力，本地转换服务供三个加载项与 LibreOffice 扩展调用，剪贴板可互通。

## 术语表

| 术语 | 含义 | 代码位置 |
| --- | --- | --- |
| 公式 (equation) | 一篇被排版的数学表达式，含一个根节点与字号预设 | `mt_core::Math` |
| 内联公式 (inline equation) | 与正文同行的公式，随文字基线排布，不独立成段。公式自身的放置标记写进 MTEF 头部 equation options 的 bit 0，MathML 写成 `display="inline"`。加载项命令“内联公式”只决定插入时对象在宿主文档里的位置，与这个标记各自独立 | `mt_core::Math::inline`、`mt_edit::Editor::set_inline`。加载项命令在 `apps/libreoffice-addin`、`apps/word-addin`、`apps/wps-addin`。字段形状见 `docs/adr/0008-format-attributes-in-the-equation-tree.md` |
| 公式树 (equation tree) | 公式的树形表示：行、字符、模板 | `mt_core::Node` |
| 行 (row) | 横向排列的一串项；空行即空槽位 | `mt_core::Node::Row` |
| 槽位 (slot) | 模板按视觉顺序暴露的子位置，统一为整数下标 | `Node::slot` / `slot_count` |
| 模板 (template) | 自带槽位的构造：分式、根式、上下标、定界符、矩阵、重音、大运算符 | `Node::Frac` 等 |
| 路径 (path) | 从根到某节点所经过的槽位下标序列 | `mt_core::Path` |
| 原子类 (atom class) | 决定相邻项间距的类别：Ord/Op/Bin/Rel/Open/Close/Punct/Inner | `mt_core::Class` |
| 定界符内侧间距 (delimiter space) | 以字符形式出现的开括号、闭括号与括号内材料之间留的间距。预览在 Open 之后与 Close 之前留出这段距离，括号外侧仍贴着前一个原子，闭括号之后的标点也不加间距。这一项由间距表的水平括号间隙设置，出厂 10%，样式预设的 `horizontal-fence-gap` 整体调整 | `mt_layout::Spacing::horizontal_fence_gap` |
| 对齐点 (alignment point) | 多行公式行内决定分列位置的标记。MTEF 写成 marker 面的 0xEF00 字符记录，OMML 写成 `<m:aln/>` 空 run，pandoc 把 `<m:eqArr>` 行内的文本 & 也作同一个意思。预览按它把 aligned 与行栈的行切成左右交替对齐的列，行与行之间至少隔行的行距，行内墨迹更高时按上一行深度与下一行高度撑开，保持半个满尺寸的墨迹间隙 | `mt_core::Node::Align` |
| 行距 (line spacing) | 相邻两行基线之间的距离，逐行可设，未设时取行的默认值，默认 150%。MathType 的行距对话框只改光标所在行，Define Spacing 改整条公式的默认值。MTEF 的行记录用绝对长度（1/32 磅）写这一行自己的行距，默认值在样式预设的 `line-spacing` 项，单位是满尺寸的百分比。行内墨迹更高时按上一行深度、下一行高度、半个满尺寸的间隙撑开 | `mt_core::Matrix::line_spacings`、`mt_layout::Spacing::line_spacing` |
| 矩阵行间距 (matrix row spacing) | 矩阵相邻行之间的间隔，与行距是两个独立参数，默认同为 150%。行栈用行距，矩阵与表格用这一项，样式预设的 `matrix-row-spacing` 项按满尺寸的百分比记 | `mt_layout::Spacing::matrix_row_spacing` |
| 数学轴 (math axis) | 基线之上的一条水平线，运算符与分式线以它为垂直中线。距离按字面度量取，以 em 计，取不到时用 0.25 em。括号对齐与行栈对齐里的“数学轴”都指这条线 | `mt_layout::FontMetrics::axis_height`、`mt_render::metrics::FaceMetrics::axis_height` |
| 行栈 (pile) | 若干行竖向堆叠、各行独立的构造，手册称“堆叠”，本仓库一律用“行栈”。公式树里是 `MatrixKind::Pile` 的矩阵，行内可放对齐点。MTEF 是 PILE 记录，LaTeX 读写 `gathered` 环境，MathML 用 `mt-pile` 标记 | `mt_core::MatrixKind::Pile`、`mt_edit::Template::Pile`、`mt-mtef`（PILE 记录）、`mt_tex::parse`（`gathered`）、`mt-mathml`（`mt-pile`） |
| 行栈对齐 (stack alignment) | 行栈或矩阵整体与所在行的垂直关系，五档：顶线基线、中线基线、底线基线、垂直居中、数学轴对齐。界面只暴露前三档，后两档读入时保留、写回原值。MTEF 里是 PILE 记录与 MATRIX 记录的 valign 字节 | `mt_core::VerticalAlign`、`mt_core::Matrix::stack_align` |
| 单元格对齐 (cell alignment) | 矩阵单元格内容在行内的垂直对齐，三档：顶、基线、底。与行栈对齐是两件事。MTEF 里是 MATRIX 记录的 v_just 字节 | `mt_core::Matrix::cell_align`、`mt_layout::layout` |
| 列对齐 (column alignment) | 矩阵元素按列对齐的方式，五档：左、中、右、关系符、小数点，整表一个值。关系符一档实际对齐到行内任一关系符，与对齐点不是同一回事。MathType 当前版本不能逐列设，逐列规则只在 MathML 与 OMML 互通里出现，整表设值即清空 | `mt_core::Side`、`mt_core::Matrix::align` |
| 括号对齐 (fence alignment) | 定界符与所在行的垂直关系，三档：括号居中到数学轴而内容数学轴对齐所在行，括号居中到内容而内容数学轴对齐所在行，括号与内容都居中。MTEF 里是 fence 模板的 template-specific options 字节，取值 0、1、2 | `mt_core::FenceAlign`、`mt_core::Fence::align` |
| 分隔线 (partition line) | 矩阵单元格之间的线，每条边界单独设样式：无、实线、虚线、点线。MTEF 的矩阵记录按行边界与列边界各存一组两位值 | `mt_core::Matrix::row_lines`、`mt_core::Matrix::col_lines`、`mt_core::LineStyle`、`mt_layout::layout`、`mt-mtef`、`mt-mathml` |
| 字体 (font) | 变量体、正体、粗体、粗斜体、无衬线四种、等宽、花体、花体粗体、哥特体、哥特体粗体、双线体等具体字面 | `mt_core::Font` |
| 字号预设 (size preset) | 手册七档加本侧正文档共八项：全尺寸、正文、下标、二级下标、符号、符号下标、User 1、User 2。字符按档位身份记字号，改档位定义带动所有用到该档的字符 | `mt_core::MathStyle` |
| 尺寸覆盖 (size override) | 字符在档位之外的尺寸调整。相对档位的磅值偏移由 Smaller、Larger 产生，复位即清掉。绝对磅值由 Other Size 产生，取代档位 | `mt_core::Styled` |
| 微调 (nudging) | 按方向键移动选中项的显示位置。偏移记在被选项上，单位 1/32 磅，纵向分量向上为正，与公式自身的坐标方向一致。偏移只移动墨迹，不改变项在行内占的空间，再次微调在已有偏移上累加。界面每按一次移动画布上的一个屏幕像素，复位微调清掉所选项的偏移。MTEF 把偏移写在被选项自己的记录上 | `mt_core::Nudge`、`mt_core::Styled::nudge`、`mt_edit::Editor::nudge_selection`、`mt_edit::Editor::reset_nudge`、`mt_layout::layout`、`mt-mtef`、`apps/mathtype/src/main.rs` 的 `nudge_step` |
| 字号表 (typesize table) | 公式的字号来源。MathType 默认全尺寸 12 pt、下标 7 pt、二级下标 5 pt、符号 18 pt、符号下标 12 pt，User 1 与 User 2 为全尺寸的 75% 与 150%。预览的脚本比例与大运算符字形比例取这张表，MTEF 的 `EQN_PREFS` 声明同一张表，两侧不各自维护比例 | `mt_layout::LayoutStyle`、`mt_mtef::Preferences` |
| 工厂设置 (factory settings) | MathType 出厂的公式偏好，是没有偏好文件时新公式的起点，“恢复工厂设置”把当前公式的偏好换回这一张表。字号表与识别的函数名列表各有自己的“恢复工厂”动作，只恢复各自那一项。它与内置的“默认”预设不是同一张表：“默认”是为本编辑器自己的默认调过的，工厂设置取 `StylePreset::default`。MTEF 流没有声明偏好时写出的是 `default_preferences` | `apps/mathtype/src/main.rs` 的 `factory_preset`、`factory_preferences`、`factory_sizes`，`apps/mathtype/src/settings.rs` 的 `factory_functions`，`mt_style_preset::StylePreset::default`、`mt_style_preset::builtins`、`mt_mtef::default_preferences` |
| 光标 (cursor) | 所在行与行内的插入下标。手册称“插入点”（insertion point），本仓库一律用“光标”。布局为每行报告的各个插入位置的横坐标，下标与光标的插入下标一一对应 | `mt_edit::Cursor`、`mt_layout::RowAnchor` |
| 面板 (palette) | 工具栏里成组的符号与模板条目 | `mt_edit::Palette` |
| 符号面板 (symbol palette) | 手册 8.5.7 的十个面板：关系符、间距与省略号、装饰符、运算符、箭头、逻辑符、集合论、杂项、小写希腊、大写希腊。点一下插入一个原子，面板声明自己属于工具条第一行，装饰符这类带模板条目的面板也在符号行 | `mt_edit::PaletteKind` |
| 模板面板 (template palette) | 手册 8.5.8 的面板，点一下插入带空槽的结构，排在工具条第二行 | `mt_edit::PaletteKind` |
| 带标签箭头 (labeled arrow) | 箭头本体是模板画的，文字槽在上、下或两侧，箭头随标签宽度横向伸展。九种形状：右、左、双向、双、大压小、小压大、鱼叉、大压小鱼叉、小压大鱼叉。MTEF 里是箭头模板 selector 14，variation 区分形状与文字槽 | `mt_core::LabeledArrow`、`mt_core::ArrowKind` |
| 前置上下标 (pre-script) | 画在基座左侧的上下标。槽位顺序与右侧上下标相同，`precedes` 决定画在哪一侧。MTEF 用脚本模板 selector 27 至 29 的 variation 0x0001，MathML 用 `mmultiscripts`，OMML 用 `sPre` | `mt_core::Scripts::precedes` |
| 缩小分式 (reduced-size fraction) | 槽位按下一档字号排的分式，MathType 的 piece fraction。MTEF 的分式模板用 variation 0x0001 表示 | `mt_core::Frac::small` |
| 分类面板 (category palette) | 代数、导数、统计、矩阵、集合、三角、几何七个面板，与符号、模板面板同在工具条上各占一个按钮 | `mt_edit::category_palettes` |
| 显式间距 (explicit space) | 作者插入的横向空格。宽度按 em 记，两个例外：零宽空格宽度为零，1 磅空格按全尺寸字号解析成一磅。MTEF 用 spacing 面的私有码位记宽度，U+EF01 为零宽，1 磅空格没有确认过的码位，与负数空格同一处理写出，读回成 thin | `mt_core::Space` |
| 显示全部 (Show All) | 画布上把显式空格与对齐点画成标记的开关，空格用灰色、对齐点用红色，取手册工作区偏好的默认色。标记只在画布上出现，导出、保存与打印都不带 | `apps/mathtype/src/main.rs` 的 `display_marks`、`draw_show_all` |
| 嵌套视图 (Show Nesting) | 画布上给每个槽位行画灰色凹陷背景的开关，用来确认光标落在哪一层嵌套。布局只报告行的几何，槽位里只有一个节点时没有行，不画背景。背景只在画布上出现，导出不带 | `apps/mathtype/src/main.rs` 的 `draw_nesting` |
| 画布滚动 (canvas scroll) | 画布查看高过或宽过画布的公式时移过的距离，以屏幕点计，纵向由滚轮驱动，横向由 Alt+滚轮驱动。偏移每帧夹在内容超出绘图区的范围内，内容放得下的方向上为零，不留越界空白。缩放后按新内容重新夹取，打开文件时归零。绘制、命中测试与光标共用减去偏移后的绘制原点。偏移只在画布上有效，导出、保存与打印都不带 | `apps/mathtype/src/main.rs` 的 `App::canvas_scroll`、`canvas_content`、`clamp_scroll` |
| 标尺 (ruler) | 画布顶部按磅、英寸、厘米、派卡标注刻度，零刻度在公式左缘，刻度随画布倍率缩放，横向滚动时随公式一起平移，内部一律以磅计 | `apps/mathtype/src/main.rs` 的 `RulerUnit`、`ruler_ticks` |
| 单位 (units) | 公式各层记长度用的单位并不统一。公式树的字号与微调用 1/32 磅的整数，布局结果以磅计，间距表以满尺寸的百分比计。MTEF 的尺寸字段带单位半字节（英寸、厘米、磅、派卡、百分比），界面标尺可选磅、英寸、厘米、派卡，样张版式可写厘米、磅、twips。跨层换算在各自的边界上做，不在公式树里混存 | `mt_core::Size`、`mt_core::Nudge`、`mt_layout::Box`、`mt_layout::Spacing`、`mt_mtef::Unit`、`mt_docx_layout::preset::Unit`、`apps/mathtype/src/main.rs` 的 `RulerUnit` |
| 转换器 (translator) | 公式树与某外部格式之间的双向映射 | `mt-tex` / `mt-mathml` / `mt-omml` / `mt-mtef` |
| 嵌入对象 (embedded object) | Word/WPS/LibreOffice 文档中以对象形式存的公式，带可重新编辑的数据流。Linux 宿主上落成 MathType 对象（`Equation.DSMT4`，数据为 OLE 复合文件），双击由加载项接管 | `mt-mtef` |
| 对象框 (object box) | Word 文档里 MathType 嵌入对象的外框：宽、基线以上高度与基线以下深度，单位为 1/32 磅。取公式墨迹外框四周各留 2 磅再向上取整到整磅，新建对象按 MathType 7 的排版规则算出这个框，宽与高换算成 twips 写入对象尺寸，深度换算成半磅并取负写入所在 run 的基线下移，预览画布使用同一宽高，使 Word 里用 MathType 更新保存后公式不跳动 | `mt_layout::ObjectBox`、`mt_layout::object_box` |
| 加载项 (add-in) | 宿主应用里提供公式命令的扩展 | `apps/`（Word、WPS、LibreOffice）|
| 转换桥 (bridge) | 宿主与核心之间的回环 HTTP 接口，供不能启动进程的加载项调用，与命令行共用同一套转换实现 | `apps/mathtype/src/serve/mod.rs` |
| 调用方令牌 (caller token) | 转换桥启动时生成的 32 字节随机数，以十六进制写进发现文件。除 `OPTIONS` 预检外，每个请求都要带 `Authorization: Bearer <令牌>`，缺失或错误时在读请求体之前返回 401 | `apps/mathtype/src/serve/auth.rs` |
| 发现文件 (discovery file) | 用户数据目录下的 `bridge.json`，记录协议版本、系统分配的端口、调用方令牌、进程号与桥版本。Unix 权限 0600，原子替换，桥正常退出时只在文件仍属于自己时删除。加载项先读它，读不到才退回 8760 的旧协议 | `apps/mathtype/src/serve/auth.rs`、`apps/mathtype/src/library.rs` |
| 桥暂存目录 (bridge staging directory) | 用户数据目录下的 `mathtype-rs-bridge`，加载项把要交给桥改写的文档副本放在这里。它与用户主目录、登记文档同为 `path` 与 `out` 的允许根，路径规范化后越界或符号链接逃逸返回 403 | `apps/mathtype/src/serve/paths.rs` |
| 主部件 (main part) | Word 文档里承载正文的那一份部件，即 `word/document.xml`。段落的标记、Office Math 公式与嵌入对象在正文里的位置都在其中，样式、媒体与嵌入对象的数据各自成部件 | `mt-docx`（轻索引以它为坐标） |
| 写者 (writer) | 一次编辑会话里唯一写主部件的组件。批处理与命令行工具是写者，经 `mt-docx` 的写回入口落盘。已有编辑器的宿主自己是写者，公式对象的进出走 `mt-mtef` 与 `mt-omml`，不调用 `mt-docx` 的写回入口 | `docs/adr/0021-single-writer-of-the-main-part.md` |
| 命令面 (command surface) | 加载项暴露给用户的命令全集。三个加载项共用一份，命令数量、标签措辞、分组顺序一致，入口形态随宿主 | `docs/adr/0007-addin-command-surface.md` |
| 样式预设 (style preset) | 字号、间距、样式槽与对齐默认值的一整套样式，文本格式，可导入导出 | `mt-style-preset` |
| 间距表 (spacing table) | 整条公式的间距默认值，共 30 项，与 MTEF 的 EQN_PREFS 间距数组按下标一一对应。引擎以满尺寸的百分比记，第 16、17、22 项相对正常值。流里可写磅、厘米、英寸、派卡，读入时折算为百分比，写回统一用百分比。样式预设的 `[spaces]` 段逐键保存，另含六项 MTEF 不表达的残留参数：汉字与西文间距、基底与脚本的水平间距、高等定界符向内容靠拢的负位移、根指数间隙、重音双线间隙、斜线分数的错位。这六项按材料当前字号的百分比记，保留原有 em 值在嵌套里的缩放 | `mt_layout::Spacing`、`mt_mtef::Preferences::spaces`、`docs/adr/0010-spacing-table-from-mtef.md` |
| 相对正常值 (% of normal) | 间距表里运算符间距、非运算符间距与根号宽度三项不是距离，而是相对某个正常值的百分比，只能按百分比输入。正常值分别是 4/18 em 与 5/18 em（运算符一侧的中间距与宽间距）、3/18 em（非运算符的窄间距）、根号字面的自然宽度。100% 即不调整 | `mt_layout::Spacing::operator_spacing`、`mt_layout::Spacing::non_operator_spacing`、`mt_layout::Spacing::radical_width` |
| 定义间距 (define spacing) | 格式菜单里改整条公式间距表的对话框，与只改光标所在行的行距对话框分开。按行与矩阵、上下标、上下限、分数、括号、间距调整、根号与重音、框线与删除线分组列出间距表的 30 项，距离类可用满尺寸百分比与磅、厘米、英寸、派卡输入，相对正常值的三项只给百分比。“用于新公式”把间距表存为新公式的默认值，“工厂设置”恢复出厂值。30 项都写进 MTEF 流 | `mt_layout::Spacing`、`mt_style_preset::merge_preferences`、`docs/adr/0010-spacing-table-from-mtef.md` |
| 样张版式 (document layout preset) | 文档级预设：页面与页边距、正文与五级标题、章节表格、页码、题注、公式编号、参考文献位置，文本格式，内置 `school-thesis` | `mt-docx-layout` |
| 公式节 (equation section) | MathType 的编号分节标记：隐藏段里的 `MACROBUTTON MTEditEquationSection2` 字段，段内用 `SEQ MTChap \r`、`SEQ MTSec \r`、`SEQ MTEqn \r 0` 复位计数。MathType 7 的右编号按最近的公式节取章节号，样张版式在每章或每节起点写入 | `mt-numbering`、`mt-docx-layout` |
| 样式 (style) | 手册的功能样式：数学、文本、函数、变量、希腊符号、向量矩阵、User 1、User 2。数学样式不固定字体，按字符种类在变量、函数、数字、符号之间自动分派，其余样式各对应一个样式槽 | `mt_layout::StyleFonts` |
| 样式槽 (style slot) | 每个功能样式使用的字体：文本、函数、变量、小写希腊、符号、向量、数字、User 1、User 2。大写希腊字母没有自己的槽位，按 TeX 与 MathType 的惯例用正体，只有树里显式要求粗体或斜体时才跟着走 | `mt_layout::StyleFonts` |
| 样式引用 (style reference) | 字符记下的功能样式身份，只用于 User 1 与 User 2，使这两个样式跟随样式槽的重定义。其余样式由结构性字面表达，Other 用显式字面 | `mt_core` 公式树 |
| 字符样式 (character style) | 一个字符呈现所依据的属性合称。本仓库没有单独的类型，由已有概念分层承担。字符自带字体、原子类与样式引用，功能样式经样式槽解出字体，字号靠字号预设与尺寸覆盖，整棵子树的统一覆盖记在 `Styled` 上。只作用于下一个字符的样式（希腊符号、向量矩阵、User 1、User 2）是一次性样式，不改光标处当前的样式 | `mt_core::Char`、`mt_core::Styled`、`mt_core::StyleRef`、`mt_core::Font`、`mt_edit::OneShot` |
| 数学字母变体 (math variant) | 字母在某种字面下的 Unicode 数学字母数字区码位。花体、双线体、哥特体由 MathType 的 Euclid 字母面按字形名取字形，没有字母面时由主字体按同一码位取字形，其余字面先还原成基础字母，再从正文字体取字形 | `mt_layout::math_variant`、`mt_render::metrics::Faces` |
| 字母面 (letter face) | 数学字母变体对应的 MathType 字体文件。花体指 Script，花体粗体指 BoldScript，两者用 Euclid Math One。哥特体指 Fraktur，哥特体粗体指 BoldFraktur，两者用 Euclid Fraktur。双线体指 DoubleStruck，用 Euclid Math Two。发布构建内嵌五个字母面，源码仓库与 crate 源码包不含字体，源码构建从 `MATHTYPE_RS_FONT_DIR` 读取 | `mt_render::metrics::Faces` |
| 符号面 (symbol face) | MathType 用来画运算符、关系符、大运算符与部分普通符号的 Symbol 字体面。字符按 Adobe Symbol 编码的位置取字形，写 MTEF 时把这个位置写进字符记录。两个 phi 的位置按字体画出的字形取，与 Adobe Glyph List 给这两个位置的名字相反，`ϕ` 在 0x66，`φ` 在 0x6A。U+2223 `∣` 在编码里没有自身位置，取同形的 `bar` 的 0x7C。写 MTEF 与预览共用同一份判定，预览不按公式树里的字体选面 | `mt_core::faces` |
| 希腊面 (Greek face) | MathType 画希腊字母的小写与大写希腊样式，字形与位置码都取 Symbol 字体。写 MTEF 时斜体面里的小写希腊字母用 typeface 4，正体面里的大写希腊字母用 typeface 5，字符记录带该字形在 Symbol 编码里的位置。位置表与预览共用 | `mt_core::faces` |
| 汉字面 (CJK face) | 汉字、假名、全角形式使用的面。写 MTEF 时用 typeface 12，样式槽 12 指向字体定义 5 的宋体。预览对 CJK 字符优先用宋体，取不到时用本机的中文面 | `mt_core::faces`、`mt_render::metrics::Faces` |
| 补充记号面 (extra face) | MathType 用来画其他字面都没有的记号的 MT Extra 字体面。符号面的字符在 Symbol 编码缺位而 MT Extra 编码有位时（`ℓ`、`ℏ`、`∓` 等）以 typeface 11 存进这个面，位置取 MT Extra 编码，两套编码都没有位置的符号仍留在 Symbol 面且不带位置码，在 Euclid Math Two 有位置的关系符与在 Symbol 面取 `bar` 0x7C 的 U+2223 除外。字母面字符在 MT Extra 编码有位时（`ℝ`、`ℤ`、`ℂ`、`ℚ`、`ℕ` 等）同样以 typeface 11 存进这个面，没有位置时退回显式 Euclid 字母面。写侧与预览共用同一份判定 | `mt_core::faces` |
| 欧几里得二号面关系 (Euclid Math Two relation) | MathType 画 Symbol 与 MT Extra 编码都没有位置的关系符时用的 Euclid Math Two 面。`≽` 在该面私有编码位置 `0xB1` 有 `succeedsequal` 字形，`⊊`、`⊋`、`⫋`、`⫌` 分别在 `0xD6`、`0xD7`、`0xDC`、`0xDD` 有 `subsetnotequal`、`supersetnotequal`、`subsetornotdbleql`、`supersetornotdbleql` 字形，写 MTEF 时以显式字体定义加 8 位位置码写出，预览也从该面取字形 | `mt_core::faces`、`mt_mtef::tables`、`mt_render::metrics::Faces` |
| 冒号等号 (colon equals) | `≔` 在 MathType 7 自带的任何字体里都没有字形。写 MTEF 时按 mathtools 的 `\coloneqq` 展开成 `:` 与 `=` 两条字符记录，读回是两个关系字符 | `mt_mtef` |
| 栅栏面 (fences face) | MathType 画模板装饰字符的 Fences 字体面。MTEF 里以 typeface 22 出现，预览为它单独留一个槽位。字体里还有圆括号、方括号与大括号的部件与横括字形族，预览只从这个面取竖线、底括号、上括号与横括的部件 | `mt_render::metrics::Faces` |
| 显式字体定义 (explicit font definition) | 公式流里独立声明名称与样式的字体定义，承载没有标准 typeface 的字面：Euclid 字母面、Euclid、Euclid Symbol、Euclid Extra、Arial、Courier New | `mt_mtef::tables` |
| 替身字面 (substitute face) | 槽位读到的字面身份与 MathType 正版字面不一致者：family、粗斜体、PostScript 名、units per em 任一项不符即算。`--font-report` 逐个标出 | `mt_render::metrics::FaceReport` |
| 预览字体 (preview face) | 预览按样式槽选择的 Times New Roman、Arial、Courier New、Symbol、MT Extra、宋体（CJK 面）、Fences、Euclid 字母面、Euclid、Euclid Symbol、Euclid Extra 字体，取不到时回退 Latin Modern Math | `mt_render::metrics::Faces` |
| 双竖线定界符 (double-bar fence) | 双竖线围成的定界符。MTEF 用定界符模板 selector 5 写它，两条装饰字形是栅栏面（fences face，typeface 22）的私人 MTCode 0xEC09（左）与 0xEC0A（右），因为流里命名的字面没有能画这两个字形的字符。公式树用 `Delim::DoubleBar`，`Delim::Norm` 与两种平行号写法（U+2016、U+2225）都归到它。同一行里配对出现的两个平行号写出时折成这个模板，读回成这个定界符。预览里双竖线的墨迹高度不小于 0.78 em，这是 MathType 扩展字形的下限，内容更高时按内容取高。未配对、以字符形式出现的平行号同样保留下限 | `mt_mtef::tables`、`mt_core::Delim`、`mt_layout` |
| 定界符拼装 (delimiter assembly) | 高定界符按部件竖向接成一体。圆括号、方括号与大括号用 Symbol 字面的扩展字形，各有顶件、延长段与底件，大括号另有中缝。拼装取能容纳内容的最少部件数，再把相邻两件的接口按同一比例收拢，整组墨迹正好覆盖内容，部件互相重叠而不留缝。顶件与底件直接相接、或各自紧挨中缝时，两件的接口最多收拢到自然步长的一半。前一种更紧会让两个钩的竖笔错开、笔画断开，后一种更紧会让中缝的竖笔伸进钩的弧线、把两端填成直角。需要更紧的内容改画纵向拉伸的基础字形。部件按字面声明的左边距横向落位，这样右侧部件才落在钩的竖笔上，与左侧镜像。左定界符的墨迹左缘取基础字形同一字符的左边距。开口定界符与 Open 类开括号前的负空格只吃掉原子间距，不把它们的盒子推回前一原子。盒子的宽度不变。竖线、底括号与上括号用 Fences 字面的部件。笔画宽度取部件本身，取不到对应字面时退回纵向拉伸。根号不拼装：有 Symbol 字面时不论高矮都取 `U+F0D6` 一个整字形，与 MathType 的原生根号同形，被开方高过字形时纵向拉伸，横线从斜笔平顶的左端起画到被开方右缘，平顶左端由字形轮廓顶部一带最左的墨迹点量出，转角方整。取不到 Symbol 字面时退回正文字面 `U+221A` 的尺寸变体或纵向拉伸，横线从字形左缘起画，同样止于被开方右缘。角括号没有部件，不论有没有该字面都按 MathType 的画法画成两笔直线 | `mt_layout::Box::FenceGlyph`、`mt_layout::FontMetrics::fence_piece`、`mt_layout::FontMetrics::ink_left`、`mt_layout::GlyphVariant::top_left` |
| 横括 (horizontal brace) | 画在基座上下的横括与横括号。MTEF 用 selector 24（横括）与 25（横方括号），variation 0 在下、1 在上。主槽位是基座内容，小槽位是标签，标签按脚本字号写，没有标签时小槽位留空行。横括的装饰字形用 Fences 面的 U+FE38（下横括）与 U+FE37（上横括），横方括号的装饰字形用该面的私人 MTCode U+EC0C（下横括号）与 U+EC0D（上横括号），读入侧把这两个 MTCode 认成对应重音。两种模板都在装饰字形之前把字号恢复到模板外层。读入侧把只含横括字符的 limLow 与 limUpp 认成对应重音，带标签的外层仍是 `Limits`。LaTeX 的 `\underbrace` 与 `\overbrace` 后的脚本是标签而不是角标。公式树里同侧的 `Scripts` 写出时同样折成小槽位，读回成 `Limits`。预览按基座宽度取栅栏面里最窄且足够宽的横括字形，取不到栅栏面时用数学字体的横向变体，都不够宽时横向拉伸。横方括号不走栅栏面，按 U+23B4 与 U+23B5 的字形绘制，同样优先取数学字体的横向变体 | `mt_mtef::tables`、`mt_mtef::write`、`mt_omml::parse`、`mt_tex::parse`、`mt_tex::latex`、`mt_layout::layout`、`mt_layout::fences` |
| 横线重音 (rule accent) | 画成水平线的重音。单横线是 `AccentKind::Bar`，MTEF 用上横线模板 variation 0（在上）或下横线模板 variation 0（在下），OMML 的 `m:bar` 与 U+00AF、U+0304、U+0305、U+203E 都归到它。双横线是 `AccentKind::Line`，MTEF 用 variation 1，标记语言里用 U+033F 表示。预览按种类画一条或两条横线 | `mt_core::AccentKind`、`mt_mtef::tables`、`mt_layout::layout` |
| 帽线 (hat accent) | 画成两笔细线的重音。窄帽是 `AccentKind::Hat`，宽帽是 `AccentKind::WideHat`。MTEF 里单字符的帽线写成 embellishment 9，跨多个字符的写成帽线模板 selector 33，写在基座下方用 selector 12。MathType 不取字面的抑扬符，预览画两笔线段组成的尖角：墨迹宽 0.44 em、高 0.18 em、每笔粗细 0.04 em，墨迹与基座隔一个重音间隙。窄帽宽度固定，宽帽只横向拉伸到覆盖基座，笔画粗细与墨迹高度不变 | `mt_core::AccentKind`、`mt_mtef::tables`、`mt_layout::constants`、`mt_layout::layout` |
| 公式库 (formula library) | 用户数据目录下可检索、可插入的命名公式集 | `apps/mathtype/src/library.rs` |
| 剪贴板 (clipboard) | 与系统剪贴板互通公式。编辑器复制与剪切按设置只写一种格式，默认 MTEF 字节，可选含 MathML 与 OMML 的 HTML、LaTeX 纯文本或 PNG 位图。命令行 `clip-copy`、桥端点与加载项的复制命令固定写四种格式，不受该设置影响。粘贴按 MTEF、制表符分隔的纯文本表格、HTML、纯文本的顺序降级取用，表格成矩阵，位图不进公式树。“复制为”只把一种格式的源码作为文本放上剪贴板 | `apps/mathtype/src/clipboard.rs`、`apps/mathtype/src/settings.rs` 的 `ClipboardFormat`、`ClipboardTargets`、`apps/mathtype/src/main.rs` 的 `copy`、`cut`、`paste`、`copy_as` |
| 行间公式 (display equation) | 独占一段、居中排布的公式，与内联公式相对，两者由 `mt_core::Math::inline` 区分。加载项命令“行间公式”插入这种形态，“右编号公式”“左编号公式”是带编号的行间公式。不用“显示公式”作命令名：中文里首先是动词，会被读成把已有公式展示出来，与“编辑公式”混淆 | `apps/libreoffice-addin`、`apps/word-addin`、`apps/wps-addin` |
| 编号 (numbering) | 公式右侧（或左侧）制表位上的序号，更新字段即重排。Word 里是 SEQ 域：域码分两条路径，加载项按 `label_field_codes` 插真实域，公式计数域自行递增；文档级 XML 先写隐藏索引 `SEQ MTEqn \h`，可见域用 `\c` 重复该计数；`mathtype docx` 的版式阶段用后者，按预设的样式与起始值编号，`\tag` 保留为字面编号。Writer 里是 `MTEqn` 编号范围字段（ADR 0006），样式（`plain`、`chapter`、`section`）与起始值存进文档的用户定义属性，按章、按节复位由字段主控的章节级别配合文档的章节编号规则完成 | `mt-numbering`、`mt-docx-layout`、`apps/libreoffice-addin` |
| 章节断点 (break) | 复位计数器的隐藏域段落：段内写 MTChap 或 MTSec 的绝对复位值，并把 MTEqn 清零。插入时取插入点之前最近一个同类断点的值加一。改值或删除只作用于该段，后面的断点保留原值。版式阶段把复位写进 MathType 公式节，加载项写纯复位域段落。LibreOffice 没有这种段落，章节断点落在标题上，章号与节号由标题的编号起始值重设 | `mt-numbering`、`apps/libreoffice-addin` |
| 浏览 (browse) | Word 功能区上的文档导航界面，按公式、公式编号与章节断点三类对象列出正文条目并前后定位。条目按文档位置排序，选择即跳转并选中，断点浏览时打开隐藏文字显示。它是界面而不是命令，不进三个加载项共用的命令面，页眉页脚与文本框不在遍历范围 | `apps/word-addin/src/browse.rs`、`apps/word-addin/src/browse_word.rs`、`mt_numbering::field_kind` |
| 交叉引用 (cross-reference) | 指向编号书签的引用，编号变化后更新字段同步。书签名是 `ZEqnNum` 加六位数字，两个宿主同名。Word 里是 REF 域（`\h` 超链接），书签位于 `MACROBUTTON MTPlaceRef` 域显示内、包住可见编号与圆括号，MathType 更新公式编号时只在这个范围内恢复书签。Writer 里是 `GetReference` 引用字段，书签包住编号范围字段（ADR 0006） | `mt-numbering`、`apps/libreoffice-addin` |
| 语言资源 (language resources) | 用户读到的每一段文字按语言各存一份，中文与英文逐条对应，由测试核对。语言跟随系统显示语言，主语言是中文就用中文，否则用英文，不提供手动切换（ADR 0020）。Rust 侧由 `mathtype-i18n` 选语言、查表与填占位符，编辑器与 Word 加载项各带表。WPS 加载项的功能区在安装时按系统语言选定一份，LibreOffice 扩展用 `Addons.xcu` 的语言标记与 `i18n.py`。文件格式的头与样式预设的名称是数据，不属于语言资源 | `apps/i18n`、`apps/mathtype/src/i18n`、`apps/word-addin/src/i18n`、`apps/wps-addin/main.js`、`apps/libreoffice-addin/extension/pythonpath/mathtyper/i18n.py` |

## 相关文档

- `docs/architecture.md`：架构、crate 地图、格式互通与宿主集成
- `docs/agents/domain.md`：领域文档的读取方式
- `docs/adr/`：已确立的架构决策
