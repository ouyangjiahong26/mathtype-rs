//! The Chinese texts. One row per text, in the order of `Text::ALL`.

use super::Text;

/// `(text, wording)` for every text.
pub(super) const TEXT: &[(Text, &str)] = &[
    // Shortcut keys
    (
        Text::ShortcutUnknownModifier,
        "不认识的修饰键“{token}”（Ctrl、Shift、Alt）",
    ),
    (Text::ShortcutModifierTwice, "修饰键“{token}”写了两次"),
    (Text::ShortcutUnknownKey, "不认识的键“{key_name}”"),
    (Text::ShortcutKeyUnusable, "{key}不能用作快捷键"),
    (
        Text::ShortcutKeyConfirms,
        "{key}用于确认和取消，需要配合修饰键",
    ),
    (
        Text::ShortcutKeyTypes,
        "{key}会键入字符，需要配合 Ctrl 或 Alt",
    ),
    (Text::CategorySelection, "选区"),
    (Text::CategoryCursor, "光标移动"),
    (Text::CategoryFormat, "格式与对齐"),
    (Text::CategoryNudge, "微调"),
    (Text::CategoryOneShot, "一次性样式"),
    (Text::CategoryToolbar, "工具栏导航"),
    (Text::LabelTemplate, "模板"),
    // Commands of the shortcut table
    (Text::CmdNew, "新建"),
    (
        Text::CmdNewTip,
        "打开一个新的公式窗口，当前公式留在原窗口。",
    ),
    (Text::CmdOpen, "打开"),
    (Text::CmdOpenTip, "打开已有的公式文件。"),
    (Text::CmdSave, "保存"),
    (Text::CmdSaveTip, "写入公式文件。文本框占着键盘时也生效。"),
    (Text::CmdSaveAs, "另存为"),
    (
        Text::CmdSaveAsTip,
        "换个路径或格式写一份，之后保存写回新文件。",
    ),
    (Text::CmdPrint, "打印"),
    (Text::CmdPrintTip, "排成 PostScript 交给系统打印命令。"),
    (Text::CmdUndo, "撤销"),
    (Text::CmdUndoTip, "撤销上一步。"),
    (Text::CmdRedo, "重做"),
    (Text::CmdRedoTip, "重做被撤销的一步。"),
    (Text::CmdRedoAlt, "重做（备用）"),
    (
        Text::CmdRedoAltTip,
        "重做被撤销的一步，与“重做”是同一个操作的第二个键位。",
    ),
    (Text::CmdCut, "剪切"),
    (
        Text::CmdCutTip,
        "选中的内容进剪贴板并从公式删除。键位由平台固定。",
    ),
    (Text::CmdCopy, "复制"),
    (
        Text::CmdCopyTip,
        "选中的内容，没有选区时是整个公式，放进剪贴板。键位由平台固定。",
    ),
    (Text::CmdPaste, "粘贴"),
    (
        Text::CmdPasteTip,
        "从剪贴板在光标处插入公式。键位由平台固定。",
    ),
    (Text::CmdClear, "清空"),
    (Text::CmdClearTip, "删除选中的内容，不进剪贴板。"),
    (Text::CmdBackspace, "退格"),
    (
        Text::CmdBackspaceTip,
        "删除选区，没有选区时删除光标前的一个字符或进入前一个构件。",
    ),
    (Text::CmdDelete, "删除"),
    (
        Text::CmdDeleteTip,
        "删除选区，没有选区时删除光标后的一个字符或构件。",
    ),
    (Text::CmdInsertSymbols, "插入符号对话框"),
    (Text::CmdInsertSymbolsTip, "按字面浏览并插入字符。"),
    (Text::CmdSelectAll, "全选"),
    (Text::CmdSelectAllTip, "选中整个公式。"),
    (Text::CmdSelectSlot, "选中槽位"),
    (Text::CmdSelectSlotTip, "选中光标所在槽位的全部内容。"),
    (Text::CmdExtendLeft, "向左扩选"),
    (Text::CmdExtendLeftTip, "把选区向左扩一个字符或构件。"),
    (Text::CmdExtendRight, "向右扩选"),
    (Text::CmdExtendRightTip, "把选区向右扩一个字符或构件。"),
    (Text::CmdExtendWordLeft, "按词向左扩选"),
    (Text::CmdExtendWordLeftTip, "把选区向左扩一个词。"),
    (Text::CmdExtendWordRight, "按词向右扩选"),
    (Text::CmdExtendWordRightTip, "把选区向右扩一个词。"),
    (Text::CmdExtendUp, "向上扩选"),
    (
        Text::CmdExtendUpTip,
        "把选区向上扩到相邻的槽位，跨过模板时整块选中。",
    ),
    (Text::CmdExtendDown, "向下扩选"),
    (
        Text::CmdExtendDownTip,
        "把选区向下扩到相邻的槽位，跨过模板时整块选中。",
    ),
    (Text::CmdMoveLeft, "光标左移"),
    (Text::CmdMoveLeftTip, "光标向左一步，到头后进入前一个槽位。"),
    (Text::CmdMoveRight, "光标右移"),
    (
        Text::CmdMoveRightTip,
        "光标向右一步，到头后进入后一个槽位。",
    ),
    (Text::CmdMoveUp, "光标上移"),
    (Text::CmdMoveUpTip, "光标移到上方的槽位或上一行。"),
    (Text::CmdMoveDown, "光标下移"),
    (Text::CmdMoveDownTip, "光标移到下方的槽位或下一行。"),
    (Text::CmdNextSlot, "下一个槽位"),
    (Text::CmdNextSlotTip, "光标跳到下一个槽位。"),
    (Text::CmdPrevSlot, "上一个槽位"),
    (Text::CmdPrevSlotTip, "光标跳到上一个槽位。"),
    (Text::CmdLineStart, "行首"),
    (Text::CmdLineStartTip, "光标移到所在行的开头。"),
    (Text::CmdLineEnd, "行尾"),
    (Text::CmdLineEndTip, "光标移到所在行的末尾。"),
    (Text::CmdShowAll, "显示全部"),
    (
        Text::CmdShowAllTip,
        "把显式空格画成灰标记，对齐点画成红标记。",
    ),
    (Text::CmdShowNesting, "嵌套视图"),
    (
        Text::CmdShowNestingTip,
        "给每个槽位画灰色凹陷背景，便于看清光标所在位置。",
    ),
    (Text::CmdRuler, "标尺"),
    (Text::CmdRulerTip, "显示或隐藏画布顶部的标尺。"),
    (Text::CmdZoom100, "缩放 100%"),
    (Text::CmdZoom100Tip, "画布倍率设为 100%，只影响显示。"),
    (Text::CmdZoom200, "缩放 200%"),
    (Text::CmdZoom200Tip, "画布倍率设为 200%，只影响显示。"),
    (Text::CmdZoom400, "缩放 400%"),
    (Text::CmdZoom400Tip, "画布倍率设为 400%，只影响显示。"),
    (Text::CmdZoom800, "缩放 800%"),
    (Text::CmdZoom800Tip, "画布倍率设为 800%，只影响显示。"),
    (Text::CmdAlignLeftTip, "行栈或矩阵整体左对齐。"),
    (Text::CmdAlignCenterTip, "行栈或矩阵整体居中。"),
    (Text::CmdAlignRightTip, "行栈或矩阵整体右对齐。"),
    (
        Text::CmdAlignAtRelationTip,
        "按行内第一个关系符分列，左段右对齐、右段左对齐。",
    ),
    (Text::CmdAlignAtDecimalTip, "按行内第一个小数点分列。"),
    (Text::CmdRotateFence, "旋转括号对齐"),
    (Text::CmdRotateFenceTip, "在括号对齐的几种方式之间轮换。"),
    (Text::CmdNudgeLeft, "向左微调"),
    (Text::CmdNudgeLeftTip, "选中项向左偏移一个屏幕像素。"),
    (Text::CmdNudgeRight, "向右微调"),
    (Text::CmdNudgeRightTip, "选中项向右偏移一个屏幕像素。"),
    (Text::CmdNudgeUp, "向上微调"),
    (Text::CmdNudgeUpTip, "选中项向上偏移一个屏幕像素。"),
    (Text::CmdNudgeDown, "向下微调"),
    (Text::CmdNudgeDownTip, "选中项向下偏移一个屏幕像素。"),
    (Text::CmdResetNudge, "清除微调"),
    (Text::CmdResetNudgeTip, "清除选中项的位置偏移。"),
    (Text::CmdOneShotGreek, "下一个字符用希腊符号样式"),
    (Text::CmdOneShotTip, "只对紧接着键入的一个字符生效。"),
    (Text::CmdOneShotVector, "下一个字符用向量矩阵样式"),
    (Text::CmdOneShotUser1, "下一个字符用 User 1 样式"),
    (Text::CmdOneShotUser2, "下一个字符用 User 2 样式"),
    (Text::CmdFocusSymbols, "转到符号面板按钮"),
    (
        Text::CmdFocusSymbolsTip,
        "键盘焦点移到符号面板按钮，用方向键选择，回车展开。",
    ),
    (Text::CmdFocusSymbolsAlt, "转到符号面板按钮（备用）"),
    (
        Text::CmdFocusSymbolsAltTip,
        "与“转到符号面板按钮”是同一个操作的第二个键位。",
    ),
    (Text::CmdFocusTemplates, "转到模板面板按钮"),
    (Text::CmdFocusTemplatesTip, "键盘焦点移到模板面板按钮。"),
    (Text::CmdFocusSmallBar, "转到小工具条"),
    (Text::CmdFocusSmallBarTip, "键盘焦点移到小工具条。"),
    (Text::CmdFocusCategoryBar, "转到分类条"),
    (
        Text::CmdFocusCategoryBarTip,
        "键盘焦点移到当前分类的条目条。",
    ),
    (Text::CmdFocusCategoryTabs, "转到分类标签"),
    (
        Text::CmdFocusCategoryTabsTip,
        "按下后再按数字 1 到 7，焦点移到对应的分类标签。数字不能改。",
    ),
    // The shortcut settings page
    (Text::ShortcutNoted, "{text}（{chord}）"),
    (Text::ShortcutUnknownId, "未知的条目 ID“{id}”"),
    (
        Text::ShortcutDuplicateId,
        "条目“{id}”在第 {first} 行已经写过",
    ),
    (Text::ShortcutIdMessage, "“{id}”：{message}"),
    (Text::ShortcutFixedId, "“{id}”的键位由平台固定，不能改"),
    (
        Text::ShortcutDoubleAssign,
        "键位 {chord} 同时分配给“{first}”和“{second}”",
    ),
    (
        Text::ShortcutReassigned,
        "已把 {chord} 从“{from}”改给“{to}”",
    ),
    (Text::ShortcutNoKey, "“{name}”本来就没有键位"),
    (Text::ShortcutAlreadyFactory, "“{name}”已经是工厂键位"),
    (Text::ShortcutAllFactoryAlready, "当前已经是全部工厂键位"),
    (Text::ShortcutAllRestored, "已恢复全部工厂键位"),
    (Text::ShortcutAssigned, "已把 {chord} 分配给“{name}”"),
    (Text::ShortcutRemoved, "已移除“{name}”的键位"),
    (Text::ShortcutFixedOwn, "“{name}”的键位由平台固定，不能改动"),
    (
        Text::ShortcutHeldByFixed,
        "{chord}由“{owner}”固定占用，不能分配",
    ),
    (Text::ShortcutThisKey, "该键位"),
    (
        Text::ShortcutIntro,
        "为命令、符号、模板分配键盘快捷键。点一行选中，再点“录入键位”按下新的组合。",
    ),
    (Text::ShortcutAllCategories, "全部分类"),
    (Text::LabelSearch, "搜索"),
    (Text::ShortcutSearchHint, "名称、说明或键位"),
    (Text::ShortcutUnassigned, "未分配"),
    (Text::ShortcutModified, "{chord}（已修改）"),
    (Text::ShortcutNoMatches, "没有符合条件的条目"),
    (
        Text::ShortcutSelectRow,
        "选中一行后，在这里分配、替换或移除它的键位。",
    ),
    (Text::ShortcutRestoreAll, "恢复全部工厂键位"),
    (
        Text::ShortcutRestoreAllTip,
        "全部条目回到出厂时的键位，自己加的键位都会清掉",
    ),
    (
        Text::ShortcutCurrentAndFactory,
        "当前键位：{current}，工厂键位：{factory}",
    ),
    (Text::ShortcutTakenBy, "{chord} 已被“{owner}”占用"),
    (Text::ButtonOverwrite, "覆盖"),
    (Text::ShortcutPressKey, "请按下新的键位，Esc 取消"),
    (Text::ShortcutReplaceKey, "替换键位"),
    (Text::ShortcutRecordKey, "录入键位"),
    (Text::ButtonRemove, "移除"),
    (Text::ShortcutRestoreSelected, "恢复当前项"),
    (Text::ShortcutRestoreSelectedTip, "回到这一项的工厂键位"),
    // Palette names
    (Text::PaletteRelations, "关系符"),
    (Text::PaletteSpaces, "间距与省略号"),
    (Text::PaletteSpacesShort, "间距"),
    (Text::PaletteEmbellishments, "装饰符"),
    (Text::PaletteOperators, "运算符"),
    (Text::PaletteArrows, "箭头"),
    (Text::PaletteLogic, "逻辑符"),
    (Text::PaletteLogicShort, "逻辑"),
    (Text::PaletteSetTheory, "集合论"),
    (Text::PaletteMiscellaneous, "杂项"),
    (Text::PaletteMiscellaneousShort, "杂项"),
    (Text::PaletteGreekLowercase, "小写希腊"),
    (Text::PaletteGreekUppercase, "大写希腊"),
    (Text::PaletteFences, "括号"),
    (Text::PaletteFractions, "分式与根式"),
    (Text::PaletteFractionsShort, "分式"),
    (Text::PaletteScripts, "上下标"),
    (Text::PaletteScriptsShort, "上下标"),
    (Text::PaletteSummation, "求和"),
    (Text::PaletteIntegrals, "积分"),
    (Text::PaletteBars, "上下划线"),
    (Text::PaletteLabeledArrows, "带标签箭头"),
    (Text::PaletteLabeledArrowsShort, "标签箭头"),
    (Text::PaletteProducts, "乘积与集合论"),
    (Text::PaletteProductsShort, "乘积集合"),
    (Text::PaletteMatrixTemplates, "矩阵模板"),
    (Text::CategoryAlgebra, "代数"),
    (Text::CategoryDerivatives, "导数"),
    (Text::CategoryStatistics, "统计"),
    (Text::CategoryMatrices, "矩阵"),
    (Text::CategorySets, "集合"),
    (Text::CategoryTrigonometry, "三角"),
    (Text::CategoryGeometry, "几何"),
    // Palette entries
    (
        Text::ItemTemplateDescription,
        "插入面板“{palette}”里的模板。",
    ),
    (
        Text::ItemSymbolDescription,
        "插入面板“{palette}”里的符号，字符 U+{code}。",
    ),
    (Text::ItemEntryDescription, "插入面板“{palette}”里的条目。"),
    (Text::ItemSymbolName, "符号 U+{code}"),
    (Text::ItemSymbolNameWithFace, "符号 U+{code}（{face}）"),
    (Text::ItemAlignName, "对齐点"),
    (Text::SpaceZeroWidth, "零宽空格"),
    (Text::SpaceOnePointName, "空格 1 pt"),
    (Text::SpaceEmName, "空格 {eighteenths}/18 em"),
    (Text::DelimNone, "无"),
    // Names of the constructs an entry shows
    (Text::LabelMatrix, "矩阵"),
    (Text::KindCases, "分段"),
    (Text::KindAligned, "对齐行"),
    (Text::KindArray, "数组"),
    (Text::KindPile, "行栈"),
    (Text::KindLongDivision, "长除"),
    (Text::KindUnknown, "未知表格"),
    (Text::AccentHat, "帽"),
    (Text::AccentWideHat, "宽帽"),
    (Text::AccentTilde, "波浪"),
    (Text::AccentWideTilde, "宽波浪"),
    (Text::AccentBar, "横线"),
    (Text::AccentVector, "向量箭头"),
    (Text::AccentDot, "一点"),
    (Text::AccentDoubleDot, "两点"),
    (Text::AccentTripleDot, "三点"),
    (Text::AccentQuadDot, "四点"),
    (Text::AccentBreve, "短音符"),
    (Text::AccentCheck, "反帽"),
    (Text::AccentAcute, "锐音符"),
    (Text::AccentGrave, "钝音符"),
    (Text::AccentCircle, "圆圈"),
    (Text::AccentOverBrace, "上花括号"),
    (Text::AccentUnderBrace, "下花括号"),
    (Text::AccentOverBracket, "上方括号"),
    (Text::AccentUnderBracket, "下方括号"),
    (Text::AccentOverParen, "上圆括号"),
    (Text::AccentUnderParen, "下圆括号"),
    (Text::AccentArrowRight, "右箭头"),
    (Text::AccentArrowLeft, "左箭头"),
    (Text::AccentHarpoonRight, "右鱼叉"),
    (Text::AccentHarpoonLeft, "左鱼叉"),
    (Text::AccentDoubleArrow, "双向箭头"),
    (Text::AccentLine, "线"),
    (Text::AccentStrike, "删除线"),
    (Text::AccentStrikeUp, "上斜删除线"),
    (Text::AccentStrikeDown, "下斜删除线"),
    (Text::AccentCrossStrike, "交叉删除线"),
    (Text::AccentArc, "弧"),
    (Text::AccentJointStatus, "联合状态"),
    (Text::AccentUnknown, "未知重音"),
    (Text::ArrowRight, "右箭头"),
    (Text::ArrowLeft, "左箭头"),
    (Text::ArrowDoubleHeaded, "双头箭头"),
    (Text::ArrowDouble, "对向双箭头"),
    (Text::ArrowLargeOverSmall, "上大下小双箭头"),
    (Text::ArrowSmallOverLarge, "上小下大双箭头"),
    (Text::ArrowHarpoons, "双鱼叉"),
    (Text::ArrowLargeOverSmallHarpoons, "上大下小双鱼叉"),
    (Text::ArrowSmallOverLargeHarpoons, "上小下大双鱼叉"),
    (Text::ArrowUnknown, "未知箭头"),
    (Text::OpSum, "求和"),
    (Text::OpProduct, "求积"),
    (Text::OpCoproduct, "余积"),
    (Text::OpIntersection, "大交集"),
    (Text::OpUnion, "大并集"),
    (Text::OpIntegral, "积分"),
    (Text::OpDoubleIntegral, "二重积分"),
    (Text::OpTripleIntegral, "三重积分"),
    (Text::OpContourIntegral, "围道积分"),
    (Text::OpAreaIntegral, "面积分"),
    (Text::OpVolumeIntegral, "体积分"),
    (Text::OpCounterClockwiseLoop, "逆时针环路积分"),
    (Text::OpClockwiseLoop, "顺时针环路积分"),
    (Text::LabelLimitsBoth, "上下限"),
    (Text::LabelLimitBelow, "下限"),
    (Text::LabelLimitAbove, "上限"),
    (Text::LimitsScriptsBoth, "上下标"),
    (Text::LabelSubscript, "下标"),
    (Text::LabelSuperscript, "上标"),
    (Text::LimitsNone, "无限位"),
    (Text::LabelsBoth, "上下标注"),
    (Text::LabelAbove, "上标注"),
    (Text::LabelBelow, "下标注"),
    (Text::LabelsNone, "无标注"),
    (Text::TplFraction, "分式"),
    (Text::TplSmallFraction, "小分式"),
    (Text::TplDiagonalFraction, "斜分式"),
    (Text::TplSmallDiagonalFraction, "小斜分式"),
    (Text::TplSlashFraction, "斜线分式"),
    (Text::TplBinomial, "二项式"),
    (Text::TplSquareRoot, "平方根"),
    (Text::TplNthRoot, "n 次根"),
    (Text::TplLongDivisionWithQuotient, "带商的长除"),
    (Text::TplLeftScripts, "左{scripts}"),
    (Text::TplBigOperator, "{operator}（{limits}）"),
    (Text::TplLargeOperator, "大运算符（{limits}）"),
    (Text::TplOverBar, "上划线"),
    (Text::TplUnderBar, "下划线"),
    (Text::TplOverArrow, "上箭头"),
    (Text::TplUnderArrow, "下箭头"),
    (Text::TplLabeledAccent, "带标注的{accent}"),
    (Text::TplFence, "定界符 {pair}"),
    (Text::TplBraKet, "狄拉克括号"),
    (Text::TplMatrixShape, "{rows} 行 {cols} 列{kind}"),
    (Text::TplAccent, "重音（{accent}）"),
    (Text::TplUnderAccent, "下重音（{accent}）"),
    (Text::TplLabeledArrow, "带标注的{arrow}（{labels}）"),
    (Text::TplFunction, "函数 {name}"),
    (Text::TplUnknown, "未知模板"),
    // The Define Spacing dialog
    (Text::SpacingUnitPercent, "百分比 (%)"),
    (Text::SpacingUnitPoint, "磅 (pt)"),
    (Text::SpacingUnitCentimetre, "厘米 (cm)"),
    (Text::SpacingUnitInch, "英寸 (in)"),
    (Text::SpacingUnitPica, "派卡 (pi)"),
    (Text::SpacingGroupRows, "行与矩阵"),
    (Text::SpacingLineSpacing, "行距"),
    (
        Text::SpacingLineSpacingHint,
        "行栈相邻两行基线之间的最小距离，逐行另设的行距优先",
    ),
    (Text::SpacingMatrixRows, "矩阵行间距"),
    (
        Text::SpacingMatrixRowsHint,
        "矩阵与表格相邻两行基线之间的最小距离",
    ),
    (Text::SpacingMatrixColumns, "矩阵列距"),
    (Text::SpacingMatrixColumnsHint, "矩阵相邻两列之间的最小间隔"),
    (Text::SpacingSuperscriptHeight, "上标高度"),
    (
        Text::SpacingSuperscriptHeightHint,
        "上标墨迹底部相对基线的抬升",
    ),
    (Text::SpacingSubscriptDepth, "下标深度"),
    (
        Text::SpacingSubscriptDepthHint,
        "下标墨迹底部相对基线的下降",
    ),
    (Text::SpacingScriptGap, "上下标间距"),
    (Text::SpacingScriptGapHint, "上标与下标之间的最小间隙"),
    (Text::SpacingGroupLimits, "上下限"),
    (Text::SpacingLimitHeight, "上限高度"),
    (
        Text::SpacingLimitHeightHint,
        "上限墨迹底部相对基底顶边的抬升",
    ),
    (Text::SpacingLimitDepth, "下限深度"),
    (
        Text::SpacingLimitDepthHint,
        "下限墨迹底部相对基底基线的下降",
    ),
    (Text::SpacingLimitLineSpacing, "上下限行距"),
    (
        Text::SpacingLimitLineSpacingHint,
        "上限或下限有多行时的行距",
    ),
    (Text::SpacingGroupFractions, "分数"),
    (Text::SpacingNumeratorHeight, "分子高度"),
    (
        Text::SpacingNumeratorHeightHint,
        "分子墨迹底部相对分数线上沿的高度",
    ),
    (Text::SpacingDenominatorDepth, "分母深度"),
    (
        Text::SpacingDenominatorDepthHint,
        "分母墨迹底部相对分数线下沿的深度",
    ),
    (Text::SpacingBarOverhang, "分数线超出"),
    (
        Text::SpacingBarOverhangHint,
        "分数线超出分子、分母的横向长度",
    ),
    (Text::SpacingBarThickness, "分数线粗细"),
    (Text::SpacingBarThicknessHint, "分数线的线宽"),
    (Text::SpacingScriptBarThickness, "脚本分数线粗细"),
    (
        Text::SpacingScriptBarThicknessHint,
        "脚本档分数的分数线线宽",
    ),
    (Text::SpacingFractionGap, "斜线与无线分数间隙"),
    (
        Text::SpacingFractionGapHint,
        "斜线分数与无线分数里各项之间的间隙",
    ),
    (Text::SpacingFenceOverhang, "定界符超出"),
    (Text::SpacingFenceOverhangHint, "定界符上下超出内容的长度"),
    (Text::SpacingDelimiterSpace, "括号内侧间距"),
    (
        Text::SpacingDelimiterSpaceHint,
        "以字符形式输入的括号与括号内材料之间的间距",
    ),
    (Text::SpacingGroupAdjustments, "间距调整"),
    (Text::SpacingOperator, "运算符间距"),
    (
        Text::SpacingOperatorHint,
        "运算符两侧原子间距的缩放，正常值为 4/18 em 与 5/18 em",
    ),
    (Text::SpacingNonOperator, "非运算符间距"),
    (
        Text::SpacingNonOperatorHint,
        "非运算符原子间距的缩放，正常值为 3/18 em",
    ),
    (Text::SpacingCharacterWidth, "字符宽度调整"),
    (Text::SpacingCharacterWidthHint, "每个字符额外增加的宽度"),
    (Text::SpacingMinimumGap, "最小间隙"),
    (Text::SpacingMinimumGapHint, "相邻墨迹之间的最小间隙"),
    (Text::SpacingGroupRadicals, "根号与重音"),
    (Text::SpacingRadicalGapVertical, "根号纵向间隙"),
    (
        Text::SpacingRadicalGapVerticalHint,
        "被开方式顶部与根号横线之间的间隙",
    ),
    (Text::SpacingRadicalGapHorizontal, "根号横向间隙"),
    (
        Text::SpacingRadicalGapHorizontalHint,
        "根号与被开方式之间的横向间隙",
    ),
    (Text::SpacingRadicalWidth, "根号宽度"),
    (
        Text::SpacingRadicalWidthHint,
        "根号字形宽度的缩放，正常值为字面宽度",
    ),
    (Text::SpacingAccentGap, "重音间隙"),
    (
        Text::SpacingAccentGapHint,
        "重音符号与它所标注的基底之间的间隙",
    ),
    (Text::SpacingPrimeHeight, "撇号高度"),
    (Text::SpacingPrimeHeightHint, "撇号墨迹底部相对基线的抬升"),
    (Text::SpacingGroupBoxes, "框线与删除线"),
    (Text::SpacingBoxThickness, "框线粗细"),
    (Text::SpacingBoxThicknessHint, "框线的线宽"),
    (Text::SpacingStrikeThickness, "删除线粗细"),
    (
        Text::SpacingStrikeThicknessHint,
        "删除线与用线画出的重音的线宽",
    ),
    (Text::SpacingMatrixLineThickness, "矩阵分隔线粗细"),
    (Text::SpacingMatrixLineThicknessHint, "矩阵行列分隔线的线宽"),
    (Text::SpacingRadicalStrokeThickness, "根号线粗细"),
    (Text::SpacingRadicalStrokeThicknessHint, "根号横线的线宽"),
    (Text::DefineSpacingTitle, "定义间距"),
    (
        Text::DefineSpacingIntro,
        "整条公式的间距定义，画布与导出都按这张表排版，30 项都写入 MTEF 流。第 16、17、22 项只按相对正常值的百分比显示。",
    ),
    (Text::LabelUnit, "单位"),
    (
        Text::DefineSpacingForNewHint,
        "把这张间距表存为新公式的默认间距，下次新建公式时生效",
    ),
    (
        Text::DefineSpacingFactoryHint,
        "把整张间距表恢复到 MathType 的默认值",
    ),
    (Text::SpacingRelativeHint, "{hint}，相对正常值的百分比"),
    // The command line and the editor window
    (Text::CliParseFailed, "公式解析失败：{error}"),
    (Text::CliCopied, "已复制到剪贴板（MTEF、HTML、LaTeX、PNG）"),
    (Text::EditorTitle, "公式编辑器 — {name}"),
    (
        Text::CliUsage,
        "mathtype-rs [options] [<text>]\n\
        \n\
        Formats: latex, mathml, omml, mtef, svg, png, emf, eps\n\
        \n\
        --version        print the version and exit\n\
        --from <format>  input format; inferred from the text when omitted\n\
        --to <format>    output format (default: svg)\n\
        --in <file>      read the input from a file instead of the argument\n\
        --out <file>     write the result to a file instead of standard output\n\
        --size <points>  full size used when laying the equation out (default: 18)\n\
        --scale <factor> device pixels per point for png (default: 3)\n\
        --font-report    list the file, family, version and PostScript name of every preview face\n\
        \n\
        MATHTYPE_RS_FONT_DIR  directory holding the preview fonts. A face it lacks falls back\n\
        to the machine for the text, sans, mono, symbol, extra, fence, CJK\n\
        and Euclid faces, and to Latin Modern Math for the letter faces.\n\
        The directory may hold the Euclid letter faces eumat1.ttf,\n\
        eumat1b.ttf, eumat2.ttf, eufrak.ttf, eufrakb.ttf, the Euclid\n\
        definitions euclid.ttf, euclidi.ttf, euclidb.ttf, euclidbi.ttf,\n\
        eucsym.ttf, eucsymi.ttf, eucsymb.ttf, eucsymbi.ttf, euextra.ttf,\n\
        euextrab.ttf, and times.ttf, timesi.ttf, timesbd.ttf, timesbi.ttf,\n\
        arial.ttf, ariali.ttf, arialbd.ttf, arialbi.ttf, cour.ttf,\n\
        symbol.ttf, mtextra.ttf, fences.ttf, simsun.ttc, simsun.ttf (CJK;\n\
        otherwise the system's SimSun, Noto CJK, Source Han Serif,\n\
        PingFang or Songti is used). Tiger.ttf, Symbol Tiger.ttf and\n\
        Mt Extra Tiger.ttf replace the fences, symbol and extra faces.\n\
        \n\
        Examples:\n\
        mathtype-rs '\\frac{a}{b}' --to omml\n\
        mathtype-rs --from omml --to latex --in equation.xml\n\
        mathtype-rs batch-convert doc.docx --to omath --mode replace --json   # 文档级批量转换\n\
        mathtype-rs format-equations doc.docx --preset compact   # 重设已有公式对象的首选项\n\
        mathtype-rs docx main.tex -o out.docx --preset school-thesis --bibliography refs.bib   # LaTeX 到 docx（样张版式，公式为嵌入对象）\n\
        mathtype-rs export-html doc.docx web/  # --script=mathjax|katex|none, --math=mathml|image\n\
        mathtype-rs palette-sheet target/visual   # 面板希腊字母与键入结果的字形对照图\n\
        mathtype-rs spacing-sheet target/visual-spacing   # 四个预设的间距样张与间距表\n\
        mathtype-rs number doc.docx --style chapter --side right   # 公式编号（--at 只编第 N 个）\n\
        mathtype-rs crossref doc.docx --to 2   # 交叉引用（--to latest 为最近一个）\n\
        mathtype-rs modify-break doc.docx --at 2 --chapter 5   # 改已有断点（--delete 删除）\n\
        mathtype-rs --serve --idle 900        # loopback HTTP on a temporary port; exits\n\
                                                       # by itself after 900s without requests\n\
                 mathtype-rs --serve 8760              # the explicit fixed port (old clients)\n\
                 mathtype-rs --serve --allow-origin http://127.0.0.1:4000",
    ),
    (Text::PrintExitCode, "{program} 退出码 {status}"),
    (Text::PrintCannotRun, "无法运行 {program}：{error}"),
    (Text::PrefsNewUnreadable, "新公式偏好无法读取：{error}"),
    // Labels of the editor's values
    (Text::DisplaySmall, "小"),
    (Text::DisplayMedium, "中"),
    (Text::DisplayLarge, "大"),
    (Text::SaveFormatObject, "MathType 对象 (.bin)"),
    (Text::SaveFormatStream, "MTEF 流 (.mtef)"),
    (Text::FaceItalic, "变量体"),
    (Text::FaceUpright, "正体"),
    (Text::FaceBold, "粗体"),
    (Text::FaceBoldItalic, "粗斜体"),
    (Text::FaceSansSerif, "无衬线"),
    (Text::FaceSansSerifBold, "无衬线粗体"),
    (Text::FaceSansSerifItalic, "无衬线斜体"),
    (Text::FaceSansSerifBoldItalic, "无衬线粗斜体"),
    (Text::FaceMonospace, "等宽"),
    (Text::FaceSymbol, "符号面"),
    (Text::FaceExtra, "补充记号面"),
    (Text::FaceFences, "栅栏面"),
    (Text::FaceScript, "花体"),
    (Text::FaceBoldScript, "花体粗体"),
    (Text::FaceFraktur, "哥特体"),
    (Text::FaceBoldFraktur, "哥特体粗体"),
    (Text::FaceDoubleStruck, "双线体"),
    (Text::FaceEuclid, "Euclid"),
    (Text::FaceEuclidItalic, "Euclid 斜体"),
    (Text::FaceEuclidBold, "Euclid 粗体"),
    (Text::FaceEuclidBoldItalic, "Euclid 粗斜体"),
    (Text::FaceEuclidSymbol, "Euclid Symbol"),
    (Text::FaceEuclidSymbolItalic, "Euclid Symbol 斜体"),
    (Text::FaceEuclidSymbolBold, "Euclid Symbol 粗体"),
    (Text::FaceEuclidSymbolBoldItalic, "Euclid Symbol 粗斜体"),
    (Text::FaceEuclidExtra, "Euclid Extra"),
    (Text::FaceEuclidExtraBold, "Euclid Extra 粗体"),
    (Text::FaceDefault, "字面"),
    (Text::AlignLeft, "左对齐"),
    (Text::AlignLeftHint, "行栈或矩阵整体左对齐"),
    (Text::AlignCenter, "居中"),
    (Text::AlignCenterHint, "行栈或矩阵整体居中"),
    (Text::AlignRight, "右对齐"),
    (Text::AlignRightHint, "行栈或矩阵整体右对齐"),
    (Text::AlignAtRelation, "在等号处对齐"),
    (
        Text::AlignAtRelationHint,
        "按行内第一个关系符分列，左段右对齐、右段左对齐",
    ),
    (Text::AlignAtDecimal, "在小数点处对齐"),
    (Text::AlignAtDecimalHint, "按行内第一个小数点分列"),
    (Text::LineNone, "无"),
    (Text::LineSolid, "实线"),
    (Text::LineDashed, "虚线"),
    (Text::LineDotted, "点线"),
    (Text::LineUnknown, "未知线型"),
    (Text::BoundaryTop, "上边"),
    (Text::BoundaryBottom, "下边"),
    (Text::RowBoundary, "行间 {boundary}"),
    (Text::BoundaryStyle, "{name}：{style}"),
    (Text::BoundaryLeft, "左边"),
    (Text::BoundaryRight, "右边"),
    (Text::ColumnBoundary, "列间 {boundary}"),
    (Text::SizeFull, "标准"),
    (Text::SizeScriptScript, "二级下标"),
    (Text::LabelSymbol, "符号"),
    (Text::SizeSubSymbol, "符号下标"),
    (Text::LabelUser1, "User 1"),
    (Text::LabelUser2, "User 2"),
    (Text::StyleMath, "数学"),
    (Text::StyleTextMode, "文本"),
    (Text::StyleFunction, "函数"),
    (Text::StyleVariable, "变量"),
    (Text::StyleGreekSymbol, "希腊符号"),
    (Text::StyleVectorMatrix, "向量矩阵"),
    (Text::SizeBody, "正文"),
    (Text::SizeUser1, "User 1（占标准的百分比）"),
    (Text::SizeUser2, "User 2（占标准的百分比）"),
    (Text::SizeStep, "更小更大步长"),
    (Text::SlotLowercaseGreek, "小写希腊"),
    (Text::SlotVector, "向量"),
    (Text::SlotNumber, "数字"),
    (Text::UnitPoint, "磅"),
    (Text::UnitInch, "英寸"),
    (Text::UnitCentimetre, "厘米"),
    (Text::UnitPica, "派卡"),
    (Text::AlignUnknown, "未知对齐"),
    (
        Text::PresetStatus,
        "全号 {full}pt · 脚本 {script}pt / {scriptscript}pt · 符号 {symbol}pt · User {user1}% / {user2}% · 变量 {variable} · {alignment}",
    ),
    // Start-up and opening
    (Text::StartupMigrated, "已迁移旧的用户数据：{files}"),
    (Text::SepList, "、"),
    (
        Text::StartupMigrationFailed,
        "旧的用户数据迁移失败：{error}",
    ),
    (Text::StartupSettingsUnreadable, "设置无法读取：{error}"),
    (Text::StartupLibraryUnreadable, "公式库无法读取：{error}"),
    (
        Text::LoadKeptRecords,
        "公式含 {count} 条读取时未能保留的记录，涉及字段 {fields}；未编辑保存会原样写回，编辑后请另存为副本。",
    ),
    (Text::LoadCannotRead, "无法读取 {path}：{error}"),
    (Text::LoadCannotParse, "{path} 无法解析：{message}"),
    (
        Text::OpenedWithLoss,
        "已打开 {path}。公式含 {count} 条读取时未能保留的记录，涉及字段 {fields}；未编辑保存会原样写回，编辑后请另存为副本。",
    ),
    (Text::StatusOpened, "已打开 {path}"),
    (Text::StatusNewWindow, "已打开新的公式窗口"),
    (Text::StatusNewWindowFailed, "新建窗口失败：{error}"),
    // Status messages of the file commands
    (
        Text::SaveOverwriteLoss,
        "公式含 {count} 条读取时未能保留的记录，涉及字段 {fields}；覆盖保存会丢失这些记录。请用“另存为”保存副本。",
    ),
    (Text::StatusSavedTo, "已保存到 {path}"),
    (
        Text::StatusSavedWithLoss,
        "已保存到 {path}；目标格式未携带 {count} 条信息，涉及字段 {fields}",
    ),
    (Text::StatusSaveFailed, "保存失败：{error}"),
    (Text::StatusSaveAsFailed, "另存失败：{message}"),
    (
        Text::StatusSaveAsWriteFailed,
        "另存失败：无法写出 {path}：{error}",
    ),
    (Text::StatusSavedAs, "已另存到 {path}"),
    (
        Text::StatusSavedAsWithLoss,
        "已另存到 {path}；目标格式未携带 {count} 条信息，涉及字段 {fields}",
    ),
    (Text::StatusPrintFailed, "打印失败：{message}"),
    (
        Text::StatusPrintWriteFailed,
        "打印失败：无法写出 {path}：{error}",
    ),
    (Text::StatusHandedToPrinter, "已把公式交给 {PRINT_COMMAND}"),
    // Status messages of the preferences, presets and library
    (Text::StatusFactoryRestored, "公式偏好已恢复为工厂设置"),
    (Text::StatusLoadedNewPrefs, "已从新公式偏好加载“{name}”"),
    (Text::StatusSavedNewPrefs, "已把“{name}”保存为新公式偏好"),
    (
        Text::StatusNewPrefsSaveFailed,
        "新公式偏好保存失败：{message}",
    ),
    (Text::StatusLoadedPrefs, "已从 {path} 加载公式偏好“{name}”"),
    (Text::StatusLoadPrefsFailed, "加载公式偏好失败：{message}"),
    (Text::StatusWrotePrefs, "已把公式偏好“{name}”写到 {path}"),
    (Text::StatusSavePrefsFailed, "保存公式偏好失败：{error}"),
    (Text::StatusImportedPreset, "已导入预置“{name}”"),
    (Text::StatusImportPresetFailed, "导入预设失败：{message}"),
    (Text::StatusExportedPreset, "已把预置“{name}”写到 {path}"),
    (Text::StatusExportPresetFailed, "导出预设失败：{error}"),
    (Text::StatusStoredInLibrary, "已把公式“{name}”存进公式库"),
    (Text::StatusLibrarySaveFailed, "公式库保存失败：{message}"),
    (Text::StatusImportedLibrary, "已导入公式库，共 {count} 条"),
    (Text::StatusImportLibraryFailed, "导入公式库失败：{error}"),
    (Text::StatusWroteLibrary, "已把公式库写到 {path}"),
    (Text::StatusSaveLibraryFailed, "公式库另存失败：{message}"),
    (Text::StatusInserted, "已插入“{name}”"),
    (Text::StatusInsertFailed, "插入“{name}”失败：{message}"),
    // The side panel
    (Text::PanelStylePresets, "样式预设"),
    (Text::PanelPresetFile, "预设文件"),
    (Text::PanelImportPreset, "导入预设"),
    (Text::PanelExportPreset, "导出预设"),
    (Text::PanelFormulaLibrary, "公式库"),
    (Text::LabelName, "名称"),
    (Text::PanelSaveEquation, "保存当前公式"),
    (Text::PanelSearchLibrary, "检索"),
    (Text::PanelSearchHint, "名称或内容"),
    (Text::ButtonDelete, "删"),
    (Text::PanelLibraryFile, "库文件"),
    (Text::PanelImportLibrary, "导入库"),
    (Text::PanelSaveLibrary, "另存库"),
    // Status messages of the clipboard commands and exports
    (Text::StatusCopiedAll, "已复制整个公式到剪贴板"),
    (Text::StatusCopiedSelection, "已复制选中的内容到剪贴板"),
    (Text::StatusCopyFailed, "复制失败：{message}"),
    (Text::StatusCutSelection, "已剪切选中的内容到剪贴板"),
    (Text::StatusCutFailed, "剪切失败：{message}"),
    (Text::StatusPasted, "已从剪贴板粘贴公式"),
    (Text::StatusPastedMatrix, "已把表格文本粘贴成矩阵"),
    (Text::StatusPasteFailed, "粘贴失败：{message}"),
    (Text::StatusDeletedSelection, "已删除选中的内容"),
    (Text::StatusCopiedSource, "已复制 {format} 源码到剪贴板"),
    (Text::StatusExported, "已导出 {format} 到 {path}"),
    (Text::StatusExportWriteFailed, "写出 {path} 失败：{error}"),
    (Text::StatusExportFailed, "导出失败：{message}"),
    // The Format menu
    (
        Text::ZoomClamped,
        "倍率超出 {ZOOM_MIN} 到 {ZOOM_MAX}，取 {clamped}",
    ),
    (Text::StatusNotInTable, "光标不在行栈或矩阵里"),
    (Text::StackAlignTop, "顶部对齐"),
    (Text::StackAlignTopHint, "顶线落在所在行的基线上"),
    (Text::StackAlignMiddle, "中部对齐"),
    (Text::StackAlignMiddleHint, "中线落在所在行的基线上"),
    (Text::StackAlignBottom, "底部对齐"),
    (Text::StackAlignBottomHint, "底线落在所在行的基线上"),
    (Text::MatrixInsertRowAbove, "在上方插入行"),
    (
        Text::MatrixInsertRowAboveHint,
        "在光标所在行的上方插入一行，光标进入新行",
    ),
    (Text::MatrixInsertRowBelow, "在下方插入行"),
    (
        Text::MatrixInsertRowBelowHint,
        "在光标所在行的下方插入一行，光标进入新行",
    ),
    (Text::MatrixInsertColumnLeft, "在左侧插入列"),
    (
        Text::MatrixInsertColumnLeftHint,
        "在光标所在列的左侧插入一列，光标进入新列",
    ),
    (Text::MatrixInsertColumnRight, "在右侧插入列"),
    (
        Text::MatrixInsertColumnRightHint,
        "在光标所在列的右侧插入一列，光标进入新列",
    ),
    (Text::MatrixDeleteRow, "删除行"),
    (
        Text::MatrixDeleteRowHint,
        "删除光标所在的行，矩阵至少留一行",
    ),
    (Text::MatrixDeleteColumn, "删除列"),
    (
        Text::MatrixDeleteColumnHint,
        "删除光标所在的列，矩阵至少留一列",
    ),
    (Text::MatrixModify, "修改矩阵…"),
    (Text::MatrixModifyHint, "列对齐、行列数与分隔线"),
    (Text::MenuLineSpacing, "行距..."),
    (
        Text::MenuLineSpacingHint,
        "改光标所在行的行距，不影响整条公式的默认值",
    ),
    (Text::MenuDefineSpacing, "定义间距..."),
    (
        Text::MenuDefineSpacingHint,
        "改整条公式的间距定义：行距、分数、根号、上下标、括号的间距",
    ),
    (Text::MenuFenceAlignment, "括号对齐..."),
    (
        Text::MenuFenceAlignmentHint,
        "改光标所在的或选中的定界符与所在行的垂直关系",
    ),
    (Text::FormatInline, "行内公式"),
    (
        Text::FormatInlineHint,
        "勾选表示公式嵌在正文里，取消表示独立成行",
    ),
    (Text::MenuResetNudge, "重置微调"),
    (
        Text::MenuResetNudgeHint,
        "清除选中项的位置微调，不影响其他项",
    ),
    (Text::StatusNotInMatrix, "光标不在矩阵里"),
    (Text::StatusMatrixOneRow, "矩阵至少要留一行"),
    (Text::StatusMatrixOneColumn, "矩阵至少要留一列"),
    (Text::StatusMatrixOneEach, "矩阵至少要留一行一列"),
    // The Style and Size menus
    (Text::StyleMathHint, "按字符自动分派变量、函数、数字与符号"),
    (Text::StyleTextHint, "把选区或下一次键入排成正文"),
    (Text::StyleFunctionHint, "函数名：正体，按函数的间距排"),
    (Text::StyleVariableHint, "变量：斜体字母"),
    (Text::StyleGreekSymbolHint, "希腊符号：斜体希腊字母"),
    (Text::StyleVectorMatrixHint, "向量与矩阵：粗体"),
    (
        Text::StyleUser1Hint,
        "User 1 样式，字体取预置里的 User 1 槽",
    ),
    (
        Text::StyleUser2Hint,
        "User 2 样式，字体取预置里的 User 2 槽",
    ),
    (Text::StyleOther, "其他…"),
    (Text::StyleOtherHint, "给选区或下一次键入换任意字面"),
    (Text::StyleDefine, "定义…"),
    (Text::StyleDefineHint, "改每个样式使用哪个字体"),
    (Text::MenuColor, "颜色…"),
    (Text::StatusColorChanged, "公式颜色改为 #{r}{g}{b}"),
    (
        Text::MenuColorHint,
        "公式的颜色，画布与 SVG、PNG、EMF、EPS 导出跟着变",
    ),
    (Text::SizeMenuHint, "给选区或下一次键入指定字号档"),
    (Text::SizeOtherHint, "给选区或下一次键入一个具体磅值"),
    (Text::SizeSmaller, "更小"),
    (Text::SizeSmallerHint, "把选中字符缩小 {step} 磅"),
    (Text::SizeLarger, "更大"),
    (Text::SizeLargerHint, "把选中字符放大 {step} 磅"),
    (Text::SizeRestore, "恢复原大小"),
    (Text::SizeRestoreHint, "把选中字符恢复到所属的字号档"),
    (
        Text::SizeDefineHint,
        "改七档字号、User 两档的百分比与更小更大步长",
    ),
    (Text::SizeEquation, "公式字号"),
    (
        Text::SizeEquationHint,
        "公式按多少磅排版，导出时也是这个字号",
    ),
    // The Small Bar
    (Text::StatusAddedToSmallBar, "已把选区加入小条"),
    (Text::StatusSmallBarSaveFailed, "小条保存失败：{message}"),
    (Text::StatusInsertedSmallBar, "已插入小条条目"),
    (Text::SmallBarDropHint, "把选区拖到这里添加条目"),
    // The Define window
    (Text::DefineTitle, "定义"),
    (Text::DefineSizes, "字号"),
    (Text::MenuStyle, "样式"),
    (Text::DefineOtherSize, "其他字号"),
    (Text::DefineOtherStyle, "其他样式"),
    (
        Text::DefineSizesIntro,
        "改七档字号与更小更大的步长，整套公式与导出都用这张表。",
    ),
    (Text::ButtonFactory, "工厂设置"),
    (
        Text::DefineFactoryHint,
        "把七档字号与步长恢复到 MathType 的默认值",
    ),
    (
        Text::DefineStylesIntro,
        "每个样式使用哪个字体，改完整篇公式跟着变。",
    ),
    (
        Text::DefineOtherSizeIntro,
        "给选区或下一次键入一个具体磅值，不走字号档。",
    ),
    (Text::ButtonApply, "应用"),
    (Text::DefineRestoreSizeHint, "清掉磅值，回到所属的字号档"),
    (
        Text::DefineOtherStyleIntro,
        "给选区或下一次键入换字体，不经过样式槽。",
    ),
    // The Settings window
    (Text::SettingsTitle, "设置"),
    (Text::SettingsFunctions, "函数识别"),
    (Text::SettingsWorkspace, "工作区外观"),
    (Text::SettingsClipboard, "剪切与复制"),
    (Text::SettingsShortcuts, "自定义快捷键"),
    (
        Text::SettingsFunctionsIntro,
        "数学样式下键入的字母串命中列表时，命中部分按函数样式排版，其余仍是变量。",
    ),
    (Text::SettingsNewFunction, "新函数名"),
    (Text::SettingsFunctionHint, "如 sin"),
    (Text::ButtonAdd, "添加"),
    (Text::SettingsFunctionPresent, "列表里已有“{name}”"),
    (Text::SettingsRestoreFunctions, "恢复工厂列表"),
    (
        Text::SettingsRestoreFunctionsHint,
        "恢复 MathType 默认识别的函数名",
    ),
    (Text::SettingsFunctionCount, "共 {count} 个函数名"),
    (
        Text::SettingsWorkspaceIntro,
        "画布的四种颜色与空槽轮廓。颜色只影响画布，导出的图片与打印不变。",
    ),
    (Text::WorkspaceBackground, "背景"),
    (Text::WorkspaceSpaces, "显式空格"),
    (Text::WorkspaceAlignment, "对齐标记"),
    (Text::WorkspaceEmptySlot, "空槽"),
    (Text::WorkspaceEmptySlotWidth, "空槽线宽"),
    (Text::WorkspaceEmptySlotWidthHint, "空参数槽虚线轮廓的线宽"),
    (Text::SettingsClipboardIntro, "复制与剪切写进剪贴板的格式。"),
    (Text::ClipboardMtef, "MathType 数据（MTEF）"),
    (Text::ClipboardHtml, "HTML（MathML 与 OMML）"),
    (Text::ClipboardLatex, "LaTeX 纯文本"),
    (Text::ClipboardPng, "PNG 位图"),
    (Text::StatusSettingsSaveFailed, "设置保存失败：{message}"),
    // The preference file dialogs
    (Text::PrefsLoadTitle, "从文件加载公式偏好"),
    (Text::LabelFile, "文件"),
    (Text::PrefsUseForNew, "用于新公式"),
    (Text::ButtonLoad, "加载"),
    (Text::ButtonCancel, "取消"),
    (Text::PrefsSaveTitle, "保存公式偏好到文件"),
    (Text::ButtonSave, "保存"),
    // The line spacing and fence alignment dialogs
    (Text::LineSpacingTitle, "行距"),
    (
        Text::LineSpacingIntro,
        "从本行基线到下一行基线的距离，只改光标所在行，不改整条公式的默认值。",
    ),
    (Text::LineSpacingHint, "本行基线到下一行基线的距离"),
    (
        Text::LineSpacingFactoryHint,
        "清掉本行的值，沿用样式预设的默认行距",
    ),
    (Text::LineSpacingCurrent, "本行当前 {points} pt"),
    (Text::LineSpacingDefault, "本行沿用默认值"),
    (Text::StatusNotInFence, "光标不在定界符里，也没有选中定界符"),
    (Text::FenceAlignTitle, "括号对齐"),
    (
        Text::FenceAlignIntro,
        "定界符与所在行的垂直关系，改光标所在的或选中的定界符。",
    ),
    (
        Text::FenceAlignAxisHint,
        "括号居中到数学轴，内容数学轴对齐所在行",
    ),
    (
        Text::FenceAlignAxisTip,
        "括号在数学轴上居中，并对称撑大以覆盖内容",
    ),
    (
        Text::FenceAlignContentHint,
        "括号居中到内容，内容数学轴对齐所在行",
    ),
    (Text::FenceAlignContentTip, "括号紧贴内容居中"),
    (Text::FenceAlignBothHint, "括号与内容都居中"),
    (Text::FenceAlignBothTip, "内容居中到数学轴，括号跟着内容"),
    // The export, unsaved-changes, symbol, matrix, save and open dialogs
    (Text::ExportWebTitle, "导出网页"),
    (
        Text::ExportWebIntro,
        "把整个 Word 文档导出为网页：公式转为 MathML，图片写入 media/ 目录。",
    ),
    (Text::LabelDocument, "文档"),
    (Text::ExportWebOutDir, "输出目录"),
    (Text::ButtonExport, "导出"),
    (Text::ExportWebNeedDocument, "请先填写文档路径"),
    (Text::ExportWebCannotRead, "无法读取 {path}: {error}"),
    (Text::ExportWebCannotOpen, "无法打开 {path}: {error}"),
    (Text::StatusExportedWeb, "已导出网页到 {path}"),
    (
        Text::StatusExportedWebLoss,
        "已导出网页到 {path}；页面未携带 {count} 条信息，涉及字段 {fields}",
    ),
    (Text::StatusExportWebFailed, "导出网页失败：{message}"),
    (Text::UnsavedTitle, "未保存的修改"),
    (
        Text::UnsavedExitPrompt,
        "公式有未保存的修改，直接退出将丢失这些修改。",
    ),
    (Text::UnsavedSaveAndExit, "保存并退出"),
    (Text::UnsavedQuitWithoutSaving, "不保存并退出"),
    (Text::UnsavedDiscard, "放弃修改并退出"),
    (Text::UnsavedKeepEditing, "继续编辑"),
    (Text::StatusInsertedSymbol, "已插入 U+{code}"),
    (Text::SymbolTitle, "插入符号"),
    (Text::SymbolFace, "字体"),
    (Text::SymbolNoGlyph, "这个字面在本机没有可取的字形。"),
    (Text::ButtonPreviousPage, "上一页"),
    (Text::ButtonNextPage, "下一页"),
    (
        Text::SymbolPage,
        "第 {page} / {pages} 页，共 {total} 个字符",
    ),
    (Text::SymbolSelected, "所选字符：U+{code}，字面：{face}"),
    (Text::SymbolHint, "点一个字符就插入到光标处。"),
    (Text::ButtonClose, "关闭"),
    (Text::MatrixTitle, "修改矩阵"),
    (Text::MatrixNoCursor, "光标不在矩阵里。"),
    (Text::MatrixColumnAlignment, "列对齐"),
    (Text::MatrixCellAlignment, "单元格对齐"),
    (Text::CellTop, "顶"),
    (Text::CellBaseline, "基线"),
    (Text::CellBottom, "底"),
    (
        Text::MatrixCellAlignmentNotForPiles,
        "行栈每行只有一个单元格，单元格对齐不适用",
    ),
    (Text::MatrixRows, "行数"),
    (Text::MatrixColumns, "列数"),
    (Text::MatrixRowLines, "行分隔线"),
    (Text::MatrixColumnLines, "列分隔线"),
    (
        Text::MatrixLinesHint,
        "点分隔线按钮在无、实线、虚线、点线之间切换。",
    ),
    (Text::SaveAsTitle, "另存为"),
    (
        Text::SaveAsIntro,
        "把当前公式写到新文件。另存之后，保存写回这个文件与格式。",
    ),
    (Text::SaveAsPathHint, "文件路径，如 /tmp/equation.bin"),
    (Text::LabelFormat, "格式"),
    (Text::SaveAsNeedPath, "请填写保存路径。"),
    (
        Text::OpenIntro,
        "打开一个公式文件：.bin、.mtef、.tex、.mml、.omml。",
    ),
    (Text::OpenPathHint, "文件路径，如 /tmp/equation.tex"),
    (Text::OpenNeedPath, "请填写要打开的路径。"),
    (
        Text::UnsavedContinuePrompt,
        "当前公式有未保存的修改，继续将丢失这些修改。",
    ),
    (Text::UnsavedDontSave, "不保存"),
    // The menu bar
    (Text::MenuFile, "文件"),
    (
        Text::MenuNewHint,
        "打开一个新的公式窗口，当前公式留在原窗口",
    ),
    (Text::MenuOpen, "打开…"),
    (Text::MenuOpenHint, "打开已有的公式文件"),
    (Text::MenuSaveNoted, "写入公式文件"),
    (Text::MenuSaveAs, "另存为…"),
    (
        Text::MenuSaveAsHint,
        "换个路径或格式写一份，之后保存写回新文件",
    ),
    (Text::MenuPrintHint, "排成 PostScript 交给系统打印命令 lp"),
    (Text::MenuExport, "导出 {format}"),
    (Text::MenuExportHint, "按当前样式预设渲染成图片文件"),
    (Text::MenuExportWeb, "导出网页…"),
    (Text::MenuExportWebHint, "把公式排成网页（MathML 或图片）"),
    (
        Text::RecentRemoveHint,
        "{path}\n\
        按住 Alt 点击从列表移除",
    ),
    (Text::MenuEdit, "编辑"),
    (Text::MenuCutHint, "选中的内容进剪贴板并从公式删除"),
    (
        Text::MenuCopyHint,
        "选中的内容，没有选区时是整个公式。按“剪切与复制”设置写一种格式",
    ),
    (
        Text::MenuPasteHint,
        "从剪贴板按 MTEF / MathML / 文本顺序识别并在光标处插入，表格文本插入成矩阵",
    ),
    (Text::MenuClearHint, "删除选中的内容，不进剪贴板"),
    (Text::MenuInsertSymbols, "插入符号…"),
    (Text::MenuInsertSymbolsHint, "按字面浏览并插入字符"),
    (Text::MenuSelectAllHint, "选中整个公式"),
    (Text::MenuCopyAs, "复制为 {format}"),
    (Text::MenuCopyAsHint, "只把这一种源码格式放进剪贴板"),
    (Text::MenuView, "视图"),
    (Text::MenuZoom, "缩放"),
    (Text::MenuZoomHint, "只放大画布显示，导出仍按公式字号"),
    (Text::ZoomCustom, "自定倍率"),
    (Text::ZoomRange, "{ZOOM_MIN} 到 {ZOOM_MAX}，只影响画布"),
    (
        Text::MenuShowAllHint,
        "把显式空格画成灰标记，对齐点画成红标记",
    ),
    (
        Text::MenuShowNestingHint,
        "给每个槽位画灰色凹陷背景，便于看清光标所在位置",
    ),
    (Text::MenuRulerHint, "画布顶部的标尺"),
    (Text::MenuRulerUnit, "标尺单位"),
    (Text::MenuStylePanel, "样式与库"),
    (Text::MenuStylePanelHint, "右侧的样式预设与公式库面板"),
    (Text::ViewSymbolRow, "符号面板行"),
    (Text::ViewSymbolRowHint, "工具栏第一行：符号面板按钮"),
    (Text::ViewTemplateRow, "模板面板行"),
    (Text::ViewTemplateRowHint, "工具栏第二行：模板面板按钮"),
    (Text::ViewCategoryTabs, "分类标签"),
    (Text::ViewCategoryTabsHint, "代数、导数等七个分类的标签条"),
    (Text::ViewCategoryBar, "分类条"),
    (Text::ViewCategoryBarHint, "当前分类的条目条"),
    (Text::MenuDisplaySize, "显示尺寸"),
    (Text::MenuDisplaySizeHint, "工具栏面板格子与面板按钮的大小"),
    (Text::MenuSize, "大小"),
    (Text::ZoomEquation, "公式放大"),
    (Text::ZoomCanvasFactor, "画布倍率"),
    (
        Text::ZoomCanvasFactorHint,
        "只放大画布上的显示，不改公式字号与导出结果；1.00 为原大",
    ),
    (Text::ZoomRestore, "恢复 1.00"),
    (Text::ZoomRestoreHint, "画布倍率回到原大"),
    (Text::MenuSettings, "设置"),
    (Text::MenuPreferences, "公式偏好"),
    (
        Text::MenuPreferencesHint,
        "整套排版参数：字号、间距、字体槽与对齐",
    ),
    (Text::MenuRestoreFactory, "恢复工厂设置"),
    (
        Text::MenuRestoreFactoryHint,
        "当前公式恢复 MathType 的工厂值，新公式偏好不变",
    ),
    (Text::MenuLoadNewPrefs, "从新公式偏好加载"),
    (Text::MenuLoadNewPrefsHint, "把保存的新公式偏好用于当前公式"),
    (Text::MenuLoadFromFile, "从文件加载…"),
    (
        Text::MenuLoadFromFileHint,
        "读取样式预设文件，可同时用于新公式",
    ),
    (Text::MenuSaveAsNewPrefs, "保存为新公式偏好"),
    (
        Text::MenuSaveAsNewPrefsHint,
        "把当前公式的偏好存成新公式的默认值",
    ),
    (Text::MenuSaveToFile, "保存到文件…"),
    (Text::MenuSaveToFileHint, "把当前公式的偏好写成样式预设文件"),
    (Text::MenuFunctions, "函数识别…"),
    (Text::MenuFunctionsHint, "维护键入时自动识别为函数名的列表"),
    (Text::MenuWorkspace, "工作区外观…"),
    (
        Text::MenuWorkspaceHint,
        "空格、对齐标记、空槽与背景的颜色，以及空槽线宽",
    ),
    (Text::MenuClipboard, "剪切与复制…"),
    (Text::MenuClipboardHint, "复制与剪切写进剪贴板的格式"),
    (Text::MenuShortcuts, "自定义快捷键…"),
    (Text::MenuShortcutsHint, "给命令、符号和模板分配键盘快捷键"),
    (Text::MenuHelp, "帮助"),
    (Text::HelpHowToType, "怎么输入"),
    (
        Text::HelpHowToTypeHint,
        "直接敲字符即入公式。符号与模板从面板或快捷键插入",
    ),
    (
        Text::HelpTyping,
        "在画布上直接敲字符即入公式。符号与模板从工具栏面板或快捷键插入，LaTeX 源码从文件或剪贴板导入。",
    ),
    (Text::HelpArrowKeys, "方向键怎么走"),
    (
        Text::HelpArrowKeysHint,
        "在槽位（分母、指数、括号内…）之间移动",
    ),
    (
        Text::HelpArrowKeysBody,
        "左右键在项间移动并进出槽位，上下键在同一构造的上下槽之间移动，Tab 跳到下一个槽位。",
    ),
    (Text::HelpPalettes, "面板怎么用"),
    (Text::HelpPalettesHint, "点面板按钮展开同类条目"),
    (
        Text::HelpPalettesBody,
        "工具栏每个按钮是一个面板，点开就是该类的全部符号与模板，点条目即插到光标处。",
    ),
    (Text::MenuHelpPage, "帮助与更新…"),
    (
        Text::MenuHelpPageHint,
        "查看版本、检查更新、使用帮助与文档反馈通道",
    ),
    (Text::HelpTitle, "帮助与更新"),
    (Text::HelpVersion, "当前版本 {version}"),
    (Text::HelpCheckUpdate, "检查更新"),
    (Text::HelpChecking, "正在检查更新…"),
    (Text::HelpUpToDate, "当前已是最新版本（{version}）。"),
    (
        Text::HelpUpdateAvailable,
        "发现新版本 {version}，当前版本 {current}。",
    ),
    (Text::HelpOpenRelease, "打开发布页面下载"),
    (
        Text::HelpUpdateFailed,
        "检查更新失败，请检查网络连接后重试。",
    ),
    (Text::HelpUsageSection, "使用帮助"),
    (Text::HelpChannelsSection, "文档与反馈"),
    (Text::HelpDocsHome, "项目主页与安装说明"),
    (Text::HelpDocsTutorial, "从 LaTeX 到 docx 教程"),
    (Text::HelpFeedback, "问题反馈与功能建议"),
    (Text::HelpReleases, "版本发布记录"),
    (Text::MenuUndoNoted, "撤销上一步"),
    (Text::MenuRedoNoted, "重做被撤销的一步"),
    // The clipboard
    (
        Text::ClipOwnerScriptWriteFailed,
        "写入剪贴板属主脚本失败：{error}",
    ),
    (Text::ClipPayloadWriteFailed, "写入负载失败：{error}"),
    (Text::ClipNoFormat, "没有选中的剪贴板格式"),
    (Text::ClipOwnerStartFailed, "启动剪贴板属主失败：{error}"),
    (Text::ClipOwnerExited, "剪贴板属主启动后退出（{status}）"),
    (
        Text::ClipOwnerExitedWith,
        "剪贴板属主启动后退出（{status}）：{detail}",
    ),
    (
        Text::ClipOwnerNeedsXlib,
        "\n\
        复制与粘贴要用到 python3 的 xlib 模块与 xclip 命令",
    ),
    (
        Text::ClipOwnerStatusFailed,
        "读取剪贴板属主状态失败：{error}",
    ),
    (Text::ClipIsImage, "剪贴板里是图片，无法还原成可编辑公式"),
    (Text::ClipNoEquation, "剪贴板里没有可识别的公式格式"),
    (Text::ClipReadFailed, "剪贴板公式读取失败：{error}"),
    (
        Text::ClipNoPreferences,
        "剪贴板公式没有声明字号、样式、间距",
    ),
    (
        Text::ClipNoMtefWithPreferences,
        "剪贴板里没有带公式偏好的 MTEF 公式",
    ),
    (Text::ClipTargetsFailed, "读取剪贴板清单失败：{error}"),
    (Text::ClipUnavailable, "剪贴板不可用（xclip 读取失败）"),
    (
        Text::ClipTargetReadFailed,
        "读取剪贴板 {target} 失败：{error}",
    ),
    (Text::ClipTargetEmpty, "剪贴板 {target} 没有内容"),
    // The clipboard on macOS
    (
        Text::ClipPasteboardWriteRefused,
        "写入剪贴板失败：NSPasteboard 拒收全部格式",
    ),
    (Text::ClipPasteboardUnavailable, "剪贴板不可用"),
    // The clipboard on Windows
    (Text::ClipWriteFailed, "写入剪贴板失败：{error}"),
    (Text::ClipRegisterFailed, "无法注册剪贴板格式 {name}"),
    (Text::ClipBusy, "剪贴板暂时不可用，请稍后重试"),
    (Text::ClipEmptyFailed, "清空剪贴板失败：{error}"),
    (Text::ClipWriteFailedPlain, "写入剪贴板失败"),
    (Text::ClipAllocFailed, "分配剪贴板内存失败：{error}"),
    (Text::ClipLockFailed, "锁定剪贴板内存失败"),
    // The docx subcommand
    (
        Text::DocxUsage,
        "mathtype-rs docx <主 tex> -o <输出 docx> [--preset NAME|FILE] [--bibliography refs.bib] [--csl style.csl] [--pandoc PATH]\n\
        \n\
        --preset       样张版式，内置 school-thesis，也可给 INI 文件\n\
        --equation-numbering  公式编号样式 plain、chapter、section，覆盖预设\n\
        --equation-start      每段编号序列的起始值，覆盖预设\n\
        --bibliography 交给 pandoc 的参考文献库（--citeproc）\n\
        --csl          交给 pandoc 的引用样式\n\
        --pandoc       pandoc 可执行文件（覆盖预设里的 binary）",
    ),
    (
        Text::DocxMissingValue,
        "{name} 缺少值\n\
        {USAGE}",
    ),
    (
        Text::DocxBadNumbering,
        "--equation-numbering 取 plain、chapter 或 section，不是 {name}",
    ),
    (
        Text::DocxBadStart,
        "--equation-start 需要正整数，不是 {text}",
    ),
    (Text::DocxZeroStart, "--equation-start 需要正整数，不能是 0"),
    (
        Text::DocxUnknownOption,
        "未知选项 {other}\n\
        {USAGE}",
    ),
    (
        Text::DocxTooManyInputs,
        "只能给一个主 tex 文件，多出了 {name}\n\
        {USAGE}",
    ),
    (
        Text::DocxNoInput,
        "缺少主 tex 文件\n\
        {USAGE}",
    ),
    (
        Text::DocxNoOutput,
        "缺少输出文件（-o）\n\
        {USAGE}",
    ),
    (
        Text::DocxNumberingNeedsPreset,
        "公式编号属于版式阶段，--equation-numbering 与 --equation-start 需要 --preset",
    ),
    (Text::DocxCannotRead, "读不到 {path}：{error}"),
    (Text::DocxNotADocx, "pandoc 产物不是可读的 docx：{error}"),
    (Text::DocxLayoutFailed, "应用样张版式失败：{error}"),
    (Text::DocxNumberingWriteFailed, "写入编号设置失败：{error}"),
    (Text::DocxWriteFailed, "写出应用版式后的 docx 失败：{error}"),
    (Text::DocxFailureLine, "#{index} {location}：{error}"),
    (
        Text::DocxNotAllConverted,
        "公式转换未全部成功：共 {total} 条，成功 {succeeded} 条\n\
        {failures}",
    ),
    (Text::DocxCannotWrite, "写不出 {path}：{error}"),
    (Text::DocxAppliedLayout, "已应用样张版式“{name}”"),
    (Text::DocxNoEquations, "文档里没有公式，跳过公式阶段"),
    (
        Text::DocxConverted,
        "{count} 条公式已转换为 MathType 嵌入对象",
    ),
    (Text::DocxWrote, "写出 {path}"),
    (Text::DocxPresetUnreadable, "读不到预设 {value}：{error}"),
    (Text::DocxPresetError, "{value}：{error}"),
    (
        Text::DocxInputCycle,
        "\\input 展开超过 {MAX_INPUT_DEPTH} 层，检查是否循环引用",
    ),
    (
        Text::DocxInputUnreadable,
        "读不到 \\input{{{name}}} 的 {path}：{error}",
    ),
    (
        Text::DocxPandocMissing,
        "找不到 pandoc（{pandoc}）。安装 pandoc 后用 --pandoc 指定路径。",
    ),
    (
        Text::DocxPandocCannotRun,
        "无法运行 pandoc（{pandoc}）：{error}",
    ),
    (Text::DocxPandocWaitFailed, "等待 pandoc 失败：{error}"),
    (Text::DocxPandocFailed, "pandoc 执行失败"),
    (
        Text::DocxHandoffFailed,
        "把 LaTeX 交给 pandoc 失败：{error}",
    ),
    (
        Text::DocxPandocStderr,
        "{prefix}：\n\
        {stderr}",
    ),
    (Text::DocxPandocNoOutput, "pandoc 没有输出 docx"),
    // The batch-convert and format-equations subcommands
    (
        Text::BatchUsage,
        "mathtype-rs batch-convert <in.docx> [--to latex|mathml|omath|png|ole] [--mode report|replace|export] [--dpi N] [--size pt] [--out <path>] [--json] [--dry-run]\n\
        \n\
        --to      目标格式（默认 latex）\n\
        --mode    report=清单不修改文档；export=逐个产物文件不修改文档；replace=文档内替换（默认 report）\n\
        --dpi     图片分辨率（默认 300）\n\
        --size    图片排版磅值（默认 12）\n\
        --out     replace: 输出 docx 路径（默认 <名>-converted.docx）；report/export: 输出目录（默认 <名>-batch）\n\
        --json    同时写出机器可读的 report.json\n\
        --dry-run 只打印预览统计，不执行",
    ),
    (Text::BatchUnreadable, "[无法解析]"),
    (
        Text::BatchInterrupted,
        "已中断：这一项不再处理，之前各项的结果保留",
    ),
    (
        Text::BatchSummary,
        "批量转换{outcome}：共 {total} 个，成功 {succeeded}，失败 {failed}{failures}",
    ),
    (Text::BatchAborted, "已中止"),
    (Text::BatchDone, "完成"),
    (Text::BatchFailuresHead, "；失败项:"),
    //
    (
        Text::FormatUsage,
        "mathtype-rs format-equations <in.docx> (--preset <id|name|file> | --from <clipboard|new-equation>) [--only <1,3>] [--out <path>] [--json]\n\
        \n\
        --preset  内置预设的 id 或名称（default、classic、compact、large-print，或默认、经典 MathType、紧凑、大字号），也可给预设文件\n\
        --from    取剪贴板里公式的偏好（clipboard），或编辑器的新公式偏好（new-equation）\n\
        --only    只处理给定序号的对象，1 起，逗号分隔；序号按文档顺序里可格式化的嵌入对象计数\n\
        --out     输出 docx 路径（默认 <名>-formatted.docx）\n\
        --json    同时写出机器可读的 report.json\n\
        \n\
        --preset 与 --from 只能给一个。重设每个嵌入公式对象的字号、样式与间距，不改变承载形式与其他部件。公式树不保存颜色与标尺记录，这类记录重写时不会写回，逐项结果给出跳过条数。",
    ),
    (
        Text::FormatInterrupted,
        "已中断，当前项未处理，已完成项保留",
    ),
    (Text::FormatNoObjects, "文档里没有公式对象，未写出文档"),
    (
        Text::FormatSummary,
        "格式化公式{outcome}：共 {total} 个，成功 {succeeded}，失败 {failed}{failures}",
    ),
    (Text::FormatFailuresHead, "，失败项:"),
    // The formula library, the recent files and the Small Bar
    (Text::LibraryUntitled, "未命名公式"),
    //
    (Text::SmallBarUnreadable, "小条无法读取：{error}"),
    (
        Text::SmallBarSkipped,
        "小条有 {count} 条无法还原，已跳过（第 {lines} 行）",
    ),
    (Text::RecentWriteFailed, "最近文件列表无法写入：{error}"),
    // The settings
    (Text::SettingsNameEmpty, "函数名不能为空"),
    (
        Text::SettingsNameTooLong,
        "函数名最多 {MAX_FUNCTION_LEN} 个字符，当前 {length} 个",
    ),
    (Text::SettingsNameLettersOnly, "函数名只能由字母组成"),
    // The palette and spacing sheets
    (
        Text::PaletteSheetColumns,
        "面板\t条目\t模板\n\
        ",
    ),
    (
        Text::PaletteSheetReadme,
        "面板希腊字母字形表\n\
        \n\
        每个希腊字母一张图，文件名是字符的码点，例如 U+03B1.png。\n\
        \n\
        图中一行三段：面板条目插入的字符，一个 quad 空格，手动键入的同一字符。两条\n\
        路径应当画出同一字形。字形不同时，两段会明显不同。\n\
        \n\
        模板条目另有一张图，文件名是 T-<面板序号>-<条目序号>.png，templates.txt 列出每个\n\
        文件对应的面板与模板名。图里每个空槽位都填了一个样例字母 a，用来看构造的形状。\n\
        \n\
        目录里本命令写过的同名文件（U+*.png、T-*.png、README.txt、templates.txt、\n\
        font-report.txt）会先被清掉，面板里删掉的条目不留下旧图，其他文件不动。\n\
        \n\
        字体来源见同目录 font-report.txt。标为替代或缺失的字体槽会让字形回退到\n\
        Latin Modern Math，此时图中无法体现字面差异，这份表只能作形状参考。\n\
        ",
    ),
    //
    (
        Text::SpacingSheetTitle,
        "# 间距样张\n\
        \n\
        ",
    ),
    (
        Text::SpacingSheetFormula,
        "公式：{FORMULA}\n\
        \n\
        ",
    ),
    (
        Text::SpacingSheetTableIntro,
        "每个预设一行。数值是间距表的项，单位为满尺寸百分比。第 16、17、22 项相对正常值。\n\
        后六项只进样式预设，不进对话框，也不写入 MTEF。\n\
        \n\
        预设\t",
    ),
    (
        Text::SpacingSheetReadme,
        "间距样张\n\
        \n\
        每个内置预设一张图，文件名是 spacing-<预设 id>.png。四个预设依次是默认、经典 MathType、\n\
        紧凑、大字号。同一公式在四张图里的差别，来自预设的字号与间距表。\n\
        \n\
        spacing-sheet.txt 列出每张图所用的间距表。数值单位为满尺寸百分比，第 16、17、22 项\n\
        （运算符间距、非运算符间距、根号宽度）相对正常值。表末六项只进样式预设，不进对话框，\n\
        也不写入 MTEF。\n\
        \n\
        目录里本命令写过的同名文件（spacing-*.png、spacing-sheet.txt、README.txt、\n\
        font-report.txt）会先被清掉，其他文件不动。\n\
        \n\
        字体来源见同目录 font-report.txt。标为替代或缺失的字体槽会让字形回退到 Latin Modern\n\
        Math，此时图中无法体现字面差异，这份表只能作形状参考。\n\
        ",
    ),
    // Messages the conversion bridge hands to the add-ins
    (
        Text::BridgeBinaryDocument,
        "文档是 Word 97-2003 或 WPS 的二进制格式（.doc、.wps），也可能是加密的 .docx。转换服务只能改写未加密的 .docx，请另存为 Word 文档（.docx）后再试。",
    ),
    (
        Text::BridgeCountMismatch,
        "选区与转换桥看到的公式对象数不一致（请求方 {expected} 个，文档 {found} 个），请改用全文档格式化",
    ),
    (Text::BridgeNoEquation, "编辑器没有产出公式"),
];
