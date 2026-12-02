# ADR 0006：LibreOffice 宿主的公式编号：Writer 编号范围字段加书签引用

日期：2026-11-29 · 状态：已接受

## 背景

Word 侧的编号与交叉引用是完整的（ADR 0001、`mt-numbering`）：可见编号是 `SEQ MTEqn \c` 域，隐藏索引用
`SEQ MTEqn \h`，按章、按节复位靠 `MACROBUTTON MTEditEquationSection2` 公式节，引用是指向 `ZEqnNum`
书签的 `REF` 域。#151、#152 交付的 LibreOffice 加载项没有编号，也没有插入引用的命令。

把 Word 的 `SEQ` 域文本搬进 Writer 不成立：Writer 导入 docx 时把 `SEQ` 域当文本域，公式增删后不会重排。
Writer 自己有等价机制：编号范围字段（`TextField.SetExpression`，`SubType` 为 `SEQUENCE`）随文档更新
重排，引用字段（`TextField.GetReference`）指向书签并随其内容更新。对 LibreOffice 26.2 做了探针验证，
事实如下：

1. 编号范围字段必须挂到字段主控上。主控由 `createInstance("com.sun.star.text.FieldMaster.SetExpression")`
   创建、设 `Name` 与 `SubType`，字段用 `attachTextFieldMaster` 挂接后再插入。直接给字段设 `Content`
   为名字再插入会抛 `RuntimeException`。
2. 字段的 `Content` 是表达式：`MTEqn+1` 计数，`MTEqn = n` 复位到 n。起始值不必另放隐藏复位字段，第一个
   编号公式的字段直接写赋值表达式即可。
3. 按章、按节复位由主控的 `ChapterNumberingLevel` 控制（1 起算，1 对应 Heading 1，-1 不复位）。Writer 只在
   文档的章节编号规则给该大纲级别编号时才复位，默认模板的各级别都是 `CHAR_SPECIAL`（无编号），此时
   `ChapterNumberingLevel` 不起作用。编号形如「章号-序号」，章号取到该级别为止各级已编号的编号，分隔符
   由主控的 `NumberingSeparator` 定。
4. 章节编号规则经 `ChapterNumberingRules.replaceByIndex` 修改，序列参数要用 `uno.Any` 包类型后经
   `uno.invoke` 传入。
5. 引用字段用 `ReferenceFieldSource = BOOKMARK`、`ReferenceFieldPart = CATEGORY_AND_NUMBER`，`SourceName`
   是书签名，显示书签内编号字段的当前编号，点击可跳转。枚举名是 `ReferenceFieldPart`，issue 里写的
   `ReferenceFieldType` 不存在。
6. 编号样式与起始值存进 `DocumentProperties.UserDefinedProperties`，随 ODT 存盘重开读回；整数属性写入要用
   `uno.Any("long", …)`，ODF 重载后读回浮点。
7. 行间公式各占一段：对象在居中制表位，编号在右制表位。`insert_native_equation` 的段落整理会把对象段
   接回前一段，行间公式插入前先在光标处开一个空段，使这次接回成为空操作。对象锚点零宽、位置比较不可靠，
   且从锚点出发的枚举跳过它所在的 portion，段前与段后的插入位置要从文本的段落枚举里按段落起点找到该段、
   再取 Frame portion 的首尾。

## 决策

LibreOffice 加载项的编号用 Writer 自己的字段机制，不模拟 Word 的 `SEQ` 域。

1. 编号：每个编号是一个 `MTEqn` 编号范围字段，夹在圆括号里。公式对象与编号同段，段落设居中制表位（文本区
   中点）与右制表位（文本区右缘），左对齐。段首一个制表符把公式送到居中制表位，公式后的制表符把编号送到
   右制表位。
2. 书签：`ZEqnNum` 加六位数字，包住编号字段（与 Word 侧同名同形，便于 docx 导出后 MathType 认出）。
   序号取文档里第一个未用的。
3. 引用：`GetReference` 字段指向书签，显示类别与编号，即编号本身。「插入引用」命令列出本文档所有
   `ZEqnNum` 书签，按编号排序，右侧给出该公式的 LaTeX（经桥从已保存的复合文件读出，未保存的公式显示
   占位文字），选中后插入引用字段。
4. 样式与起始值：`MTNumberingStyle`（`plain`、`chapter`、`section`）与 `MTNumberingStart` 存进文档的
   用户定义属性。「插入公式」对话框勾选「编号」时可选样式与起始值，存进文档后续公式沿用。
5. 按章、按节复位：`chapter` 对应 `ChapterNumberingLevel` 1，`section` 对应 2。加载项在应用这两种样式时
   把章节编号规则的对应级别改为阿拉伯数字、后缀改为空格，其余属性与更深层级别不动。分隔符用 `.`，
   `chapter` 得 `(c.n)`、`section` 得 `(c.s.n)`，与 Word 侧同形。
6. 起始值：文档的第一个编号公式直接写 `MTEqn = start`，不留隐藏复位字段。对话框收集的样式与起始值在编辑器
   返回结果之后、插入之前写进文档，取消编辑不改动文档。
7. 重排：公式删掉后编号由编号范围字段在更新时重排，加载项不做额外处理。README 写明用「工具」菜单的
   「更新」或 F9 刷新。
8. 章节断点的修改与删除落在标题上。一级标题承载章号，二级标题承载节号，改值时给该标题所在的段落设
   `ParaIsNumberingRestart` 与 `NumberingStartValue`，后面的标题按新值续编。删除把标题的段落样式改成
   正文文本，保留文字，当前章或节并入上一部分。探针在 26.2 上确认：一级标题起始值设 5 后显示 5，
   后面的标题接着 6。二级标题设 3 后节号从 3 起。改成正文文本后该标题退出章节列表，后面的标题
   重新编号。字段按文档的编号样式启用，纯序号样式没有章节编号可改。

## 后果

- Writer 里的编号是 Writer 的字段，MathType 打开导出的 docx 时能否认出 `ZEqnNum` 书签由 Writer 的
  docx 导出过滤器决定，本决策不处理（#156 排除项）。
- `chapter` 与 `section` 样式依赖章节编号规则。文档里 Heading 2 及更深层标题在 `chapter` 样式下若未编号，
  Writer 会在这些标题之后丢掉章号（只显示序号）；这是 Writer 的行为，README 写明。
- 公式段落的 LaTeX 预览只能从已保存的文件读出。文档有未保存改动时，新插入的公式在引用列表里没有预览，
  与 ADR 0005 的读取限制同源。
- 对话框是 UNO 窗口，headless 环境不能驱动模态执行，自动化测试只覆盖控件构建与结果解析，点击路径是
  手动验证步骤。
- 「修改章节断点」在 Writer 里改的是标题的编号起始值或标题的大纲级别，与 Word 改隐藏复位段不同，
  对话框与提示要说明删除断点会把标题保留为正文。
