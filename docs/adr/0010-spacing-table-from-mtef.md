# ADR 0010：间距表按 MTEF 的 30 项重建，对话框与流一一对应

日期：2026-12-02 · 状态：已接受

## 背景

issue 205。!227 按手册 8.4.5 加了定义间距对话框（父任务 #202），评审确认了两处范围裁剪：30 项 MTEF 间距表只桥接行距与矩阵行间距，对话框没有 % of normal 档。裁剪的原因是两张表对不上。引擎的 27 项按 TeX 的原子类与固定间隙标定，单位 em。MTEF 的 30 项是 MathType 自己的模型，单位多为满尺寸的百分比，其中三项是相对正常值的百分比。

分诊时核实了两件事。其一，引擎只桥接第 0、1 项，其余 28 项由 `merge_preferences` 原样保留，所以对话框里改了分数线粗细，保存重开即回退。其二，MathType 7 的预设文件（`Preferences/*.eqp`）以明文列出全部 30 项的项名、顺序与出厂值，顺序与 MTEF 的下标完全一致，MathType 7 录制的流则把 30 项都写成百分比。

## 决策

1. 引擎的间距表按 MTEF 的 30 项重建，字段与流里的下标一一对应，对话框逐项对应，读写逐项桥接。行距与矩阵行间距不再特殊。字段与出厂值见下表。

2. 位置类字段定位墨迹边缘，不定位基线。上标高度与撇号高度是墨迹底部相对基线的抬升，下标深度是墨迹底部相对基线的下降。上限高度是墨迹底部相对基底顶边的抬升，下限深度是墨迹底部相对基底基线的下降。分子高度与分母深度是墨迹底部相对分数线上沿与下沿的距离。碰撞用间隙兜底：下标在基底较深时取基底深度与下标深度的较大值，上标遇到长成模板的基底时上移让开墨迹，积分号的上下限仍按基底边沿定位。下限或上限是多行时，行距取第 8 项。

3. 第 16、17、22 项是相对正常值的百分比。运算符间距的正常值是 4/18 em（中间距）与 5/18 em（宽间距），非运算符间距的正常值是 3/18 em（窄间距），根号宽度的正常值是字面的自然宽度。三个因子乘在正常值上，100% 等于重建前的原子间距。

4. 默认值取 MathType 的出厂值，单位统一用满尺寸的百分比，第 16、17、22 项相对正常值。引擎原先在流里以磅写第 11、12、13、15、23 项，这套值不再使用。采用出厂值意味着画布一次性变化，MathML 与 OMML 导入的公式也按新默认排版。

5. 残留参数只进样式预设，不进对话框，也不写入 MTEF：汉字与西文间距、基底与脚本的水平间距、高等定界符向内容靠拢的负位移、根指数间隙、重音双线间隙、斜线分数的错位。它们没有 MTEF 承载，数值按材料当前字号的百分比记，保留原有 em 值在嵌套里的缩放。

6. 预设键按 MathType 的项名改成 kebab-case。旧键不再识别，导入旧预设时按未知键报错，不做别名映射，因为语义变了的键（如 `script-offset` 变成上标绝对高度）静默换算会把画布改坏而看不出来。

7. 内置预设按新字段重写。默认与经典 MathType 用出厂表，紧凑与大字号按原比例换算：原子间距用两个因子表达，矩阵列间距与位置类量按比例缩放。

8. 产品验证补一条 `mathtype-rs spacing-sheet` 命令与 `visual:spacing` 作业，固定公式按四个预设出图，作业页的提交 SHA 与 MR 的 head 对齐。

## 间距表

| 下标 | MathType 项名 | 预设键 | 出厂值 | 引擎含义 |
| --- | --- | --- | --- | --- |
| 0 | LineSpacing | `line-spacing` | 150% | 行栈相邻两行基线之间的最小距离 |
| 1 | MatrixRowSpacing | `matrix-row-spacing` | 150% | 矩阵与表格相邻两行基线之间的最小距离 |
| 2 | MatrixColSpacing | `matrix-col-spacing` | 100% | 矩阵相邻两列之间的最小间隔 |
| 3 | SuperscriptHeight | `superscript-height` | 45% | 上标墨迹底部相对基线的抬升 |
| 4 | SubscriptDepth | `subscript-depth` | 25% | 下标墨迹底部相对基线的下降 |
| 5 | SubSupGap | `subsup-gap` | 8% | 上标与下标之间的最小间隙 |
| 6 | LimHeight | `limit-height` | 25% | 上限墨迹底部相对基底顶边的抬升 |
| 7 | LimDepth | `limit-depth` | 100% | 下限墨迹底部相对基底基线的下降 |
| 8 | LimLineSpacing | `limit-line-spacing` | 100% | 上限或下限多行时的行距 |
| 9 | NumerHeight | `numerator-height` | 35% | 分子墨迹底部相对分数线上沿的高度 |
| 10 | DenomDepth | `denominator-depth` | 100% | 分母墨迹底部相对分数线下沿的深度 |
| 11 | FractBarOver | `fraction-bar-overhang` | 8% | 分数线超出分子、分母的横向长度 |
| 12 | FractBarThick | `fraction-bar-thickness` | 5% | 分数线粗细 |
| 13 | SubFractBarThick | `sub-fraction-bar-thickness` | 2.5% | 脚本档分数的分数线粗细 |
| 14 | FractGap | `fraction-gap` | 8% | 斜线分数与无线分数的间隙 |
| 15 | FenceOver | `fence-overhang` | 8% | 定界符上下超出内容的长度 |
| 16 | OperSpacing | `operator-spacing` | 100% | 运算符一侧原子间距的缩放，正常值 4/18 em 与 5/18 em |
| 17 | NonOperSpacing | `non-operator-spacing` | 100% | 非运算符原子间距的缩放，正常值 3/18 em |
| 18 | CharWidth | `character-width` | 0% | 每个字符额外增加的宽度 |
| 19 | MinGap | `minimum-gap` | 8% | 相邻墨迹之间的最小间隙 |
| 20 | VertRadGap | `radical-gap-vertical` | 17% | 被开方式顶部与根号横线之间的间隙 |
| 21 | HorizRadGap | `radical-gap-horizontal` | 8% | 根号与被开方式之间的横向间隙 |
| 22 | RadWidth | `radical-width` | 100% | 根号字形宽度的缩放，正常值为字面宽度 |
| 23 | EmbellGap | `embellishment-gap` | 12.5% | 重音与基底之间的间隙 |
| 24 | PrimeHeight | `prime-height` | 45% | 撇号墨迹底部相对基线的抬升 |
| 25 | BoxStrokeThick | `box-stroke-thickness` | 5% | 框线粗细，树中没有框节点时不绘制 |
| 26 | StikeThruThick | `strike-through-thickness` | 5% | 删除线粗细 |
| 27 | MatrixLineThick | `matrix-line-thickness` | 5% | 矩阵行列分隔线的粗细 |
| 28 | RadStrokeThick | `radical-stroke-thickness` | 5% | 根号横线与斜线的粗细 |
| 29 | HorizFenceGap | `horizontal-fence-gap` | 10% | 括号与括号内材料之间的横向间隙 |

删除的引擎参数与去向：`thin-space`、`medium-space`、`thick-space` 并入第 16、17 项与三个正常值，`frac-gap` 由第 9、10 项的落位决定，`frac-nobar-gap` 与 `frac-slash-kern` 并入第 14 项，`frac-rule-thickness`、`radical-rule-thickness`、`matrix-rule-thickness`、`accent-rule-thickness`、`accent-gap`、`radical-gap`、`radical-kern`、`script-offset`、`subscript-offset`、`script-min-gap`、`limit-gap`、`delimiter-space` 分别改名为第 12、28、27、26、23、20、21、3、4、19、8、29 项的键。

## 考虑过的选项

只扩桥接，保留引擎现有字段。改动最小，但半数 MTEF 项仍没有承载，对话框里改了存不进流，issue 的诉求只解决一半。

保留引擎模型，按语义交集映射两张表。引擎的 27 项里约 22 项能找到同名量，但上标高度、分子分母这类量在两张表里含义不同，字段名与流里的项名长期对不上。

直接改 ADR 0008 的对应表。0008 的颜色、对齐、括号对齐等结论仍然成立，把间距一行扩成 30 行会让这份 ADR 的主线被一张表淹没。

默认值沿用现有标定，只把字段换名。规则改成绝对位置后，旧值换算到新量只能近似（上标 37.5% 对 45%），守住旧画布的同时失去与 MathType 对齐的基准。

## 后果

- 画布一次性变化。新建公式取 MathType 的出厂值，MathML 与 OMML 导入的公式同样按新默认排版。已保存的 MTEF 流按流里的值排版，不再被引擎默认值覆盖。
- 样式预设不再兼容。旧键导入时报未知键，内置预设与测试数据要按新键重写，`docs/cli.md` 与其他引用间距键的文档同步更新。
- 布局规则要改：上下标改为墨迹边缘的绝对位置，分子分母改为相对分数线落位，根号宽度与字符宽度可缩放，删除线、矩阵分隔线、根号横线改读流里的值。框线粗细没有可绘制的框构造，只存储与桥接。
- 定义间距对话框的条目、分组与单位档位全部重写。距离类给满尺寸百分比与磅、厘米、英寸、派卡，第 16、17、22 项只给百分比。
- `mt-style-preset` 的桥接从 2 项扩到 30 项，`mt-mtef` 的出厂间距表改成 MathType 7 的百分比值。
- 新增 `spacing-sheet` 命令与 `visual:spacing` 作业，`docs/agents/issue-tracker.md` 的产品验证一节补这一类证据。
- ADR 0008 里“默认行距、矩阵行间距”那一行改指向本 ADR。
- 第 3、4、6、7、9、10 项按 MathType 对话框说明的墨迹边缘定位，实现时已按该说明核对，余下以 `spacing-sheet` 样张校准。第 25 项在树中没有可绘制的框构造，只存储与桥接。
