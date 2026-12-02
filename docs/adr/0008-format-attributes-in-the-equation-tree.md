# ADR 0008：格式属性进公式树，默认值进偏好

日期：2026-11-30 · 状态：已接受

## 背景

issue 178 要做 MathType 的格式菜单：对齐、矩阵、行距、括号对齐、行内公式。逐条核对后，这些属性在公式树里都没有承载字段，而 MTEF 5 的记录里大多有。

已经存在的只有水平对齐的三档：`mt_core::Side` 的 Center、Left、Right，与 `Matrix::align`。其余要么写了不读，要么读不出字段：

- PILE 与 MATRIX 记录的 valign 字节写出时写死 1，读入时丢弃。
- MATRIX 记录的 v_just 字节同样写死 1，读入时丢弃。
- MATRIX 记录的行分隔线与列分隔线是逐边界的两位样式，树里只有整表的 `rules: bool`。
- LINE 记录的行距（1/32 磅）读出后丢弃，布局按常量排。
- 括号对齐在 fence 模板的 template-specific options 字节里，写出时固定 0，读入时丢弃。
- 行内标记在流首 equation options 的 bit 0，写出时固定 1，读入后只存在 `Header::options`，不进公式树。
- 水平对齐值 4（关系符）与 5（小数点）在读入时归成居中，写回时只写 1 至 3。

两种属性混在同一个流里：逐对象的（每个 pile、矩阵、行、模板自己的值）与整条公式的默认值（间距表的 30 项）。手册的对话框也这样分：行距对话框只改选中行并不影响默认值，Define Spacing 改默认值，括号对齐可设单个模板也可设新模板默认。

## 决策

1. 逐对象属性进 `mt-core` 的树，整条公式的默认值进 `mt-style-preset` 与 `mt_mtef::Preferences`。理由是同一个公式里两个 pile 可以有不同行距，逐对象属性不挂在节点上就既表达不了也写不回去。默认值没有逐对象语义，放进树的每一项都要背一份冗余。

2. 各项属性的树字段与 MTEF 承载：

   | 属性 | 树字段 | MTEF 承载 |
   | --- | --- | --- |
   | 列对齐 | `Matrix::align: Side`，五档 | PILE halign、MATRIX h_just，值 1 至 5 |
   | 行栈对齐 | `Matrix::stack_align: VerticalAlign`，五档 | PILE valign、MATRIX valign，值 0 至 4 |
   | 单元格对齐 | `Matrix::cell_align: VerticalAlign` | MATRIX v_just，值 0 至 2 |
   | 分隔线 | `Matrix::row_lines`、`Matrix::col_lines: Vec<LineStyle>`，取 None、Solid、Dashed、Dotted | MATRIX row_parts、col_parts，每条边界两位 |
   | 逐行行距 | `Matrix::line_spacings: Vec<Option<f64>>`，与 `rows` 同长，单位磅 | LINE 记录的 LSPACE，换算成 1/32 磅 |
   | 默认行距、矩阵行间距及间距表的其余项 | `Spacing` 的 30 项，单位满尺寸百分比，第 16、17、22 项相对正常值 | EQN_PREFS 间距表按同一下标一一对应，流里可写磅等单位，读入折算为百分比，见 [ADR 0010](0010-spacing-table-from-mtef.md) |
   | 括号对齐 | `Fence::align: FenceAlign`，三档 | TMPL 的 template-specific options 字节 |
   | 行内公式 | `Math::inline: bool` | 头部 equation options 的 bit 0 |

3. `VerticalAlign` 取五值：顶线基线、中线基线、底线基线、垂直居中、数学轴对齐。界面只暴露前三档，后两档读入时保留、写回原值。行栈对齐与单元格对齐共用这个枚举，是两个字段，因为它们是 MTEF 的两个字节，语义与值域都不同。

4. `Side` 扩到五档，增加关系符与小数点两档。排版时关系符一档按行内第一个关系符切列，小数点一档按数字串后的小数点切列，与原对齐点的列切分共用同一套测量与放置。

5. 整表设列对齐时清空 `Matrix::columns`。逐列规则只服务 MathML 的 `columnalign` 与 OMML 的逐列 `m:mcJc`，MathType 当前版本不能逐列设，MTEF 也只有一个整表值。两条规则并存会让“点了居中，某几列仍是左对齐”无法解释。

6. 不做等宽列与等高行，MTEF 没有承载位，做出来传不进 MathType 流。不做括号对齐的新模板默认值，那是应用级偏好，归样式预设，与 #181 的定义对话框一起做。

7. 逐行行距挂在 `Matrix` 上作为并行数组，不把 `Row` 从 `Vec<Node>` 换成带属性的结构。后者是跨 crate 的基础形状，改动波及解析、写出、布局、编辑与全部测试，与收益不成比例。

## 考虑过的选项

全部进偏好。做法是把 30 项间距表接进布局与样式预设，树不动。否决原因：间距表是整条公式语义，表达不了同一个公式里两个 pile 用不同行距，而 MTEF 的 LINE 记录逐行带值，选它等于把这个信息永久丢在读写之间。

把 `Row` 换成带行距属性的结构。否决原因见决策第 7 条。

## 后果

- `mt-layout` 要接七处新行为：关系符与小数点切列、行栈垂直落位、单元格对齐、逐边界分隔线、逐行行距、矩阵行间距、括号三档。`LINE_STACK_SPACING` 常量拆成行距与矩阵行间距两项，默认值仍取 150%。
- `mt-mathml` 的 `display` 不再由 `MathStyle::Full` 推出。这个推导把正文尺寸的行间公式错标成 inline，改读 `Math::inline` 后修正。
- 带 valign、halign 4 与 5、LSPACE、fence options 的 MathType 流可以字节一致往返，此前这些值被丢弃或写死。
- `mt-mtef` 的写入不再把 equation options 固定为 1，行内与否跟随 `Math::inline`。
