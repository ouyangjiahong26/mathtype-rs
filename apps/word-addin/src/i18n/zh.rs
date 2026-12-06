//! The Chinese texts. One row per text, in the order of `Text::ALL`.

use super::Text;

/// `(text, wording)` for every text.
pub(super) const TEXT: &[(Text, &str)] = &[
    // The bookmarks that locate a selection
    (
        Text::BookmarkNoId,
        "书签“{name}”没有 w:id，无法配对结束标记。",
    ),
    (
        Text::BookmarkColumnSelection,
        "表格列选区暂不支持格式化公式，请改选矩形单元格区域或全文档。",
    ),
    (
        Text::BookmarkMissing,
        "文档里找不到书签“{name}”，选区定位失败。",
    ),
    (Text::BookmarkNoEnd, "书签“{name}”没有配对的结束标记。"),
    (Text::BookmarkEndNotUnique, "书签“{name}”的结束标记不唯一。"),
    (Text::BookmarkNotUnique, "文档里有多处书签“{name}”。"),
    // The Browse menus
    (Text::BrowsePreviousEquation, "上一个公式"),
    (Text::BrowsePreviousNumber, "上一个编号"),
    (Text::BrowsePreviousBreak, "上一个断点"),
    (Text::BrowseNextEquation, "下一个公式"),
    (Text::BrowseNextNumber, "下一个编号"),
    (Text::BrowseNextBreak, "下一个断点"),
    (Text::BrowseNoEquations, "（文档里没有公式）"),
    (Text::BrowseNoNumbers, "（文档里没有编号）"),
    (Text::BrowseNoBreaks, "（文档里没有断点）"),
    (Text::BrowseUnavailable, "（无法读取文档）"),
    (Text::BrowseEquation, "公式 {number}"),
    (Text::BrowseNumber, "编号 {number}"),
    (Text::BrowseNumberText, "编号 {display}"),
    (
        Text::BrowseChapterSectionBreak,
        "章断点 {chapter}（第 {section} 节）",
    ),
    (Text::BrowseChapterBreak, "章断点 {chapter}"),
    (Text::BrowseSectionBreak, "节断点 {section}"),
    (Text::BrowseBreak, "章节断点 {number}"),
    // Running the Browse entries in Word
    (Text::StatusReason, "公式: {reason}"),
    (Text::BrowseMovedTo, "已定位到{label}"),
    // The equation on the clipboard
    (
        Text::ClipNoPreferences,
        "剪贴板里没有带公式偏好的 MTEF 公式。",
    ),
    (Text::ClipReadFailed, "剪贴板公式读取失败：{error}"),
    (
        Text::ClipNoDeclaration,
        "剪贴板公式没有声明字号、样式、间距。",
    ),
    // Batch conversion
    (Text::BatchFailed, "批量转换失败: {error}"),
    (Text::BatchScopeSelection, "（仅选区内的公式）"),
    (Text::BatchScopeDocument, "（整篇文档）"),
    (
        Text::BatchSummary,
        "批量转换{scope}：共 {total} 个，成功 {succeeded}，失败 {failed}；另存为 {docx}，报告 {report}",
    ),
    // Modifying a chapter/section break
    (
        Text::BreakNoneToModify,
        "没有可修改的章节断点：请先把光标放在断点之后。",
    ),
    (Text::BreakUnchanged, "章节断点未改动"),
    (Text::BreakDeleted, "章节断点已删除，更新域后编号重排"),
    (Text::BreakNoResetField, "章节断点里没有可改写的复位域"),
    (
        Text::BreakFieldNotSet,
        "章节断点的域没有改成新值，请更新域后重试",
    ),
    (Text::BreakModified, "章节断点已修改，更新域后编号重排"),
    // Formatting equations
    (Text::ReadDocumentFailed, "读取当前文档失败：{error}"),
    (Text::ReadPathFailed, "读取文档路径失败：{error}"),
    (Text::SaveBeforeFormat, "请先保存文档，再执行“格式化公式”。"),
    (Text::FormatCancelled, "已取消格式化公式。"),
    (Text::ReadFileFailed, "读取 {path} 失败：{error}"),
    (
        Text::FormatSelectionEmpty,
        "选中的内容里没有公式对象，未写出文件。",
    ),
    (Text::FormatFailed, "格式化公式失败：{error}"),
    (Text::FormatScopeDocument, "整篇文档"),
    (Text::FormatScopeSelection, "选中的 {count} 个公式"),
    (Text::WriteFailed, "写不出 {path}：{error}"),
    (
        Text::FormatNothingToWrite,
        "{scope_note}里没有公式对象，未写出 {docx}，报告 {report}",
    ),
    (
        Text::FormatAllFailed,
        "没有可写出的公式对象，全部 {total} 个失败，报告 {report}",
    ),
    (Text::FormatOpenCopyFailed, "打开重设后的副本失败：{error}"),
    (
        Text::FormatDone,
        "格式化公式完成（{scope_note}）：共 {total} 个，成功 {succeeded}，失败 {failed}，另存为 {docx}，报告 {report}",
    ),
    // Where the baseline of a format run comes from
    (Text::PresetReadFailed, "读取样式预设失败：{error}"),
    (Text::ClipboardReadFailed, "读取剪贴板公式失败：{error}"),
    (Text::BaselineClipboard, "剪贴板公式"),
    (Text::BaselineNewEquation, "新公式偏好"),
    (Text::DocumentNoDirectory, "文档没有所在目录。"),
    (Text::NoAppData, "找不到 APPDATA，无法读取新公式偏好。"),
    (Text::NewEquationUnreadable, "新公式偏好无法读取：{error}"),
    // Locating the selection with a temporary bookmark
    (Text::ReadSelectionFailed, "读取选区失败：{error}"),
    (Text::ReadRangeFailed, "读取选区范围失败：{error}"),
    (Text::ReadSelectionTypeFailed, "读取选区类型失败：{error}"),
    (Text::ReadSelectedObjectFailed, "读取选区对象失败：{error}"),
    (Text::SelectEquationsFirst, "请先选中公式，或改选全文档。"),
    (
        Text::SelectionUnsupported,
        "只支持正文中的单选区。页眉、页脚、脚注、文本框、表格列与多区域选区暂不支持。",
    ),
    (Text::SaveFailed, "保存文档失败：{error}"),
    (Text::ReadBookmarkFailed, "读取书签失败：{error}"),
    (Text::NoUniqueBookmarkName, "无法生成唯一的临时书签名。"),
    (Text::AddBookmarkFailed, "添加临时书签失败：{error}"),
    (Text::ReadNamedFailed, "读取 {name} 失败：{error}"),
    (Text::ReadDocumentXmlFailed, "读取文档 XML 失败：{error}"),
    (Text::RemoveBookmarkFailed, "删除临时书签失败：{error}"),
    (
        Text::BookmarkLeftBehind,
        "临时书签“{name}”没有删除，请手动删除后再试。",
    ),
    (
        Text::MappingAndCleanupFailed,
        "{mapping}。删除临时书签也失败：{cleanup}",
    ),
    (
        Text::OrderChanged,
        "删除临时书签后文档的公式对象顺序发生了变化，已停止格式化。",
    ),
    (
        Text::SharedPart,
        "选中的公式与未选中的公式共用嵌入部件 {part}，无法只改其中一个。请改选全文档。",
    ),
    // The two dialogs
    (Text::DialogModifyBreak, "修改章节断点"),
    (Text::ChapterNumberInvalid, "章号必须是 1 起的整数。"),
    (Text::SectionNumberInvalid, "节号必须是 1 起的整数。"),
    (Text::DialogFormatTitle, "格式化公式"),
    (Text::SourcePreset, "样式预设"),
    (Text::SourceClipboard, "剪贴板里的公式"),
    (Text::SourceNewEquation, "新公式偏好"),
    (Text::PresetDefault, "默认"),
    (Text::PresetClassic, "经典 MathType"),
    (Text::PresetCompact, "紧凑"),
    (Text::PresetLargePrint, "大字号"),
    (Text::LabelScope, "范围"),
    (Text::ScopeSelection, "选中的公式"),
    (Text::ScopeDocument, "全文档"),
    (Text::LabelBaseline, "基准"),
    (Text::PresetHint, "预设（内置名称或文件路径）"),
    (Text::ButtonOK, "确定"),
    (Text::ButtonCancel, "取消"),
    (Text::LabelChapter, "章号"),
    (Text::LabelSection, "节号"),
    (Text::ButtonDelete, "删除"),
    // The status bar
    (
        Text::NotConnected,
        "公式: the add-in is not connected to Word",
    ),
    // The hexadecimal tag a Browse entry carries
    (Text::HexOddLength, "公式流长度不是偶数。"),
    (Text::HexNotDigit, "不是十六进制字符：{character}"),
];
