"""User-facing text: every string the user reads comes from `MESSAGES`.

The add-in speaks the system's display language: `zh-CN` when that language's
primary part is Chinese, `en-US` otherwise. The locale variables name it
(`LC_ALL`, then `LC_MESSAGES`, then `LANG`, first set wins), the same rule the
editor and the Word add-in follow; when none of them is set, Windows answers
through `GetUserDefaultUILanguage` and the other systems default to English.
The decision runs once and is cached; `select` pins a language, which is how the
tests get the same answer on a Chinese and an English machine. Texts carry
`{name}` placeholders and `text` fills them, so each language orders its own
sentence.
"""

import os

ZH_CN = "zh-CN"
EN_US = "en-US"

# Every user-facing text, keyed by dotted lowercase id. Both languages carry
# the same key set and the same `{name}` placeholders per key; the tests pin
# that (test_i18n.py).
MESSAGES = {
    ZH_CN: {
        # Commands, groups, numbering styles, style presets: the labels the
        # toolbar, the menu, the Addons.xcu titles and the dialogs show.
        "cmd.insert_inline": "内联公式",
        "cmd.insert_display": "行间公式",
        "cmd.insert_numbered_right": "右编号公式",
        "cmd.insert_numbered_left": "左编号公式",
        "cmd.insert_chapter_break": "下一章",
        "cmd.insert_section_break": "下一节",
        "cmd.modify_break": "修改章节断点…",
        "cmd.insert_cross_reference": "交叉引用",
        "cmd.numbering_settings": "公式编号设置",
        "cmd.edit_equation": "编辑公式",
        "cmd.copy_equation": "复制公式",
        "cmd.latex_to_equation": "转为公式",
        "cmd.equation_to_latex": "转为 LaTeX",
        "cmd.toggle_tex": "智能切换",
        "cmd.export_png": "导出 PNG",
        "cmd.format_equations": "格式化公式…",
        "cmd.batch_convert": "批量转换…",
        "cmd.export_html": "导出网页",
        "cmd.check_service": "检查转换服务",
        "cmd.convert_document": "转换本文档公式",
        "cmd.insert_reference": "插入引用",
        "group.insert": "插入公式",
        "group.numbering": "编号",
        "group.edit_convert": "编辑与转换",
        "group.document": "文档",
        "group.service": "服务",
        "style.plain": "纯序号",
        "style.chapter": "章.序号",
        "style.section": "章.节.序号",
        "preset.default": "默认",
        "preset.classic": "经典 MathType",
        "preset.compact": "紧凑",
        "preset.large_print": "大字号",
        # Command messages and errors.
        "msg.save_before_edit": "公式对象要从未保存的文档中读取，请先保存文档再编辑公式。",
        "msg.save_before_command": "公式对象要从未保存的文档中读取，请先保存文档再执行“{command}”。",
        "msg.save_before_document_command": "请先保存文档，再执行“{command}”。",
        "msg.document_closed": "文档在编辑器关闭前已经关闭，编辑结果没有写入文档。",
        "msg.edit_object_removed": "正在编辑的公式已从文档中删除，编辑结果没有写回。",
        "error.not_equation_command": "选中的对象不是 mathtype 公式对象，无法执行“{command}”。",
        "error.not_equation_edit": "选中的对象不是 mathtype 公式对象，无法用 mathtype-rs 编辑。",
        "error.select_equation_command": "请先在文档中选中一个公式对象，再执行“{command}”。",
        "error.select_equation_or_latex": "请先选中一个公式对象或 LaTeX 文本，再执行“{command}”。",
        "error.no_numbered_equation_command": "文档里还没有带编号的公式，先插入一个右编号或左编号公式，再执行“{command}”。",
        "error.no_numbered_equation": "文档里没有带编号的公式，请先插入带编号的公式。",
        "error.plain_style_has_no_breaks": "本文档的公式编号是纯序号，没有章、节断点可改。先用“{settings}”选 chapter 或 section 样式。",
        "error.no_chapter_section_heading": "插入点之前还没有章节标题，先插入“{chapter}”或“{section}”。",
        "error.no_chapter_heading": "插入点之前还没有章标题，先插入“{chapter}”。",
        "error.no_section_heading": "当前章还没有节标题，先插入“{section}”。",
        "error.selection_is_equation": "选区已经是公式，不需要转换。",
        "error.invalid_latex": "选中的文本不是合法的 LaTeX，无法转为公式：{detail}",
        "error.service_down": "本地转换服务没有应答（{url}）。",
        "msg.no_math_to_convert": "文档里没有需要转换的 Math 公式。",
        "msg.convert_confirm": "文档里有 {count} 个 Math 公式，转换后可在 MathType 与 Word 里编辑，是否继续？",
        "msg.convert_reason": "公式 {index}：{detail}",
        "msg.converted_count": "已转换 {count} 个公式。",
        "msg.skipped_count": "跳过 {count} 个：",
        "msg.no_converted_document": "转换服务没有返回转换后的文档。",
        "msg.batch_result": "已转换 {succeeded} 个公式，跳过 {skipped} 个，结果：{path}",
        "msg.png_exported": "已导出 PNG：{path}",
        "msg.html_exported": "已导出网页：{path}",
        "msg.service_up": "本地转换服务已启动（{url}）。",
        "msg.format_selection_empty": "选区里没有公式对象，未写出文档。请先选中公式，或改用全文档。",
        "msg.format_skipped_note": "，跳过 {count} 个没有公式流的对象",
        "msg.format_result": "已格式化 {succeeded} 个公式对象{note}，失败 {failed} 个，结果：{path}",
        "msg.no_equation_objects": "文档里没有公式对象，未写出文档。",
        "msg.format_all_failed": "没有可写出的公式对象，全部 {count} 个失败。",
        "msg.failure_line": "  #{index} {location}：{detail}",
        # Bridge start failures.
        "error.bridge_unreachable": (
            "本地转换服务（{url}）未能启动。\n{hint}\n"
            "也可以设置环境变量 MATHTYPE_RS_BRIDGE 指向可执行文件，或手动运行 "
            "mathtype-rs --serve 0。\n\n详细信息：{detail}"
        ),
        "error.bridge_install_path": "请确认 mathtype-rs 已安装，安装包会把可执行文件路径写进 {path}。",
        "error.bridge_install_plain": "请确认 mathtype-rs 已安装。",
        "error.bridge_no_install_config": "没有找到安装路径配置",
        "error.bridge_missing_executable": "配置的可执行文件不存在：{command}",
        "error.bridge_cannot_run": "无法运行 {command}：{detail}",
        "error.bridge_no_health": "启动后 {seconds} 秒内没有等到健康应答",
        # Document-side errors and dialogs.
        "error.object_unreadable": "选区里的对象 {name} 读不到，未写出文档。",
        "error.object_not_unique": "公式对象 {name} 在导出的 DOCX 里没有唯一对应部件。",
        "error.insert_no_object": "导入没有产生公式对象，插入失败",
        "dialog.reference.unsaved_preview": "（保存文档后显示预览）",
        "dialog.numbering.style": "编号样式",
        "dialog.numbering.start": "起始值",
        "dialog.format.scope": "范围",
        "dialog.format.selection": "选中的公式",
        "dialog.format.document": "全文档",
        "dialog.format.baseline": "基准",
        "dialog.format.preset": "样式预设",
        "dialog.format.clipboard": "剪贴板里的公式",
        "dialog.format.new_equation": "新公式偏好",
        "dialog.break.title": "修改章节断点",
        "dialog.break.chapter": "章号",
        "dialog.break.section": "节号",
        "dialog.ok": "确定",
        "dialog.cancel": "取消",
        "dialog.delete": "删除",
        "dialog.insert": "插入",
    },
    EN_US: {
        "cmd.insert_inline": "Inline Equation",
        "cmd.insert_display": "Display Equation",
        "cmd.insert_numbered_right": "Right-numbered Equation",
        "cmd.insert_numbered_left": "Left-numbered Equation",
        "cmd.insert_chapter_break": "Next Chapter",
        "cmd.insert_section_break": "Next Section",
        "cmd.modify_break": "Modify Chapter/Section Break…",
        "cmd.insert_cross_reference": "Cross-reference",
        "cmd.numbering_settings": "Equation Numbering Settings",
        "cmd.edit_equation": "Edit Equation",
        "cmd.copy_equation": "Copy Equation",
        "cmd.latex_to_equation": "Convert to Equation",
        "cmd.equation_to_latex": "Convert to LaTeX",
        "cmd.toggle_tex": "Toggle TeX",
        "cmd.export_png": "Export PNG",
        "cmd.format_equations": "Format Equations…",
        "cmd.batch_convert": "Batch Convert…",
        "cmd.export_html": "Export Web Page",
        "cmd.check_service": "Check Conversion Service",
        "cmd.convert_document": "Convert This Document's Equations",
        "cmd.insert_reference": "Insert Reference",
        "group.insert": "Insert Equation",
        "group.numbering": "Numbering",
        "group.edit_convert": "Edit and Convert",
        "group.document": "Document",
        "group.service": "Service",
        "style.plain": "plain number",
        "style.chapter": "Chapter.Number",
        "style.section": "Chapter.Section.Number",
        "preset.default": "default",
        "preset.classic": "classic",
        "preset.compact": "compact",
        "preset.large_print": "large-print",
        "msg.save_before_edit": "The equation object is read from the saved document; save the document before editing the equation.",
        "msg.save_before_command": "The equation object is read from the saved document; save the document before running {command}.",
        "msg.save_before_document_command": "Save the document before running {command}.",
        "msg.document_closed": "The document was closed before the editor, so the edited equation was not written into it.",
        "msg.edit_object_removed": "The equation being edited was removed from the document, so the edited equation was not written back.",
        "error.not_equation_command": "The selected object is not a mathtype equation object, so {command} cannot act on it.",
        "error.not_equation_edit": "The selected object is not a mathtype equation object, so mathtype-rs cannot edit it.",
        "error.select_equation_command": "Select an equation object in the document first, then run {command}.",
        "error.select_equation_or_latex": "Select an equation object or LaTeX text first, then run {command}.",
        "error.no_numbered_equation_command": "The document has no numbered equations yet; insert a right-numbered or left-numbered equation first, then run {command}.",
        "error.no_numbered_equation": "The document has no numbered equations; insert a numbered equation first.",
        "error.plain_style_has_no_breaks": "This document numbers its equations with plain numbers, so there is no chapter/section break to modify. Choose the chapter or section style with {settings} first.",
        "error.no_chapter_section_heading": "There is no chapter heading before the caret; insert {chapter} or {section} first.",
        "error.no_chapter_heading": "There is no chapter heading before the caret; insert {chapter} first.",
        "error.no_section_heading": "The current chapter has no section heading; insert {section} first.",
        "error.selection_is_equation": "The selection is already an equation; there is nothing to convert.",
        "error.invalid_latex": "The selected text is not valid LaTeX, so it cannot become an equation: {detail}",
        "error.service_down": "The local conversion service does not answer ({url}).",
        "msg.no_math_to_convert": "The document has no Math equations to convert.",
        "msg.convert_confirm": "The document holds {count} Math equations; converted, they stay editable in MathType and Word. Continue?",
        "msg.convert_reason": "Equation {index}: {detail}",
        "msg.converted_count": "Converted {count} equations.",
        "msg.skipped_count": "Skipped {count}:",
        "msg.no_converted_document": "The conversion service returned no converted document.",
        "msg.batch_result": "Converted {succeeded} equations, skipped {skipped}; result: {path}",
        "msg.png_exported": "PNG exported: {path}",
        "msg.html_exported": "Web page exported: {path}",
        "msg.service_up": "The local conversion service is up ({url}).",
        "msg.format_selection_empty": "The selection holds no equation objects, so nothing was written. Select equations first, or switch to the whole document.",
        "msg.format_skipped_note": ", skipped {count} objects with no equation stream",
        "msg.format_result": "Formatted {succeeded} equation objects{note}, {failed} failed; result: {path}",
        "msg.no_equation_objects": "The document holds no equation objects, so nothing was written.",
        "msg.format_all_failed": "No equation object could be written; all {count} failed.",
        "msg.failure_line": "  #{index} {location}: {detail}",
        "error.bridge_unreachable": (
            "The local conversion service ({url}) did not start.\n{hint}\n"
            "You can also point the MATHTYPE_RS_BRIDGE environment variable at the "
            "executable, or run mathtype-rs --serve 0 yourself.\n\nDetails: {detail}"
        ),
        "error.bridge_install_path": "Make sure mathtype-rs is installed; the installer records the executable path in {path}.",
        "error.bridge_install_plain": "Make sure mathtype-rs is installed.",
        "error.bridge_no_install_config": "no install-path configuration found",
        "error.bridge_missing_executable": "the configured executable does not exist: {command}",
        "error.bridge_cannot_run": "cannot run {command}: {detail}",
        "error.bridge_no_health": "no health answer {seconds} seconds after the launch",
        "error.object_unreadable": "The object {name} in the selection cannot be read, so the document was not written.",
        "error.object_not_unique": "Equation object {name} has no unique part in the exported DOCX.",
        "error.insert_no_object": "The import produced no equation object; the insert failed",
        "dialog.reference.unsaved_preview": "(the preview appears once the document is saved)",
        "dialog.numbering.style": "Numbering style",
        "dialog.numbering.start": "Start value",
        "dialog.format.scope": "Scope",
        "dialog.format.selection": "Selected equations",
        "dialog.format.document": "Whole document",
        "dialog.format.baseline": "Baseline",
        "dialog.format.preset": "Style preset",
        "dialog.format.clipboard": "Equation on the clipboard",
        "dialog.format.new_equation": "New-equation preferences",
        "dialog.break.title": "Modify Chapter/Section Break",
        "dialog.break.chapter": "Chapter number",
        "dialog.break.section": "Section number",
        "dialog.ok": "OK",
        "dialog.cancel": "Cancel",
        "dialog.delete": "Delete",
        "dialog.insert": "Insert",
    },
}

# The pinned language, decided on first use (`language`) or forced (`select`).
_primary = None


def primary_tag(value):
    """The language part of a locale value, without encoding or modifier
    (`zh_CN.UTF-8` gives `zh_CN`)."""
    return value.split(".", 1)[0].split("@", 1)[0]


def posix_language(environ):
    """The locale tag the Unix environment names: the first of `LC_ALL`,
    `LC_MESSAGES` and `LANG` that is set and non-empty, or None with none set."""
    for name in ("LC_ALL", "LC_MESSAGES", "LANG"):
        value = environ.get(name, "")
        if value:
            return primary_tag(value)
    return None


def windows_ui_language():
    """The Windows user interface language id, or None off Windows (or when
    the answer cannot be read)."""
    if os.name != "nt":
        return None
    try:
        import ctypes

        return int(ctypes.windll.kernel32.GetUserDefaultUILanguage())
    except Exception:  # noqa: BLE001 (no ctypes, or kernel32 refuses)
        return None


def system_language(environ=None, ui_language=windows_ui_language):
    """The system's display language: `zh-CN` when its primary language is
    Chinese (a `zh` locale tag, or primary language id 0x04 on Windows),
    `en-US` otherwise.

    The locale variables come first, as they do for the editor and the Word
    add-in: they are what a shell or a test hands to the process. Windows
    answers through its interface language only when none of them says
    anything.

    `environ` names where the locale variables are read from and `ui_language`
    where the Windows language id comes from, so the decision is testable
    without touching the process environment.
    """
    environ = os.environ if environ is None else environ
    tag = posix_language(environ)
    if tag is not None:
        return ZH_CN if tag.lower().startswith("zh") else EN_US
    langid = ui_language()
    if langid is not None:
        return ZH_CN if (langid & 0x3FF) == 0x04 else EN_US
    return EN_US


def language():
    """The language the texts are drawn from, decided on first use."""
    global _primary
    if _primary is None:
        _primary = system_language()
    return _primary


def select(lang):
    """Pin the language (`zh-CN` or `en-US`); how the tests fix the language so
    results do not depend on the machine's locale."""
    global _primary
    if lang not in MESSAGES:
        raise ValueError("unknown language: " + str(lang))
    _primary = lang


def text(key, **params):
    """The current language's text for `key`, with its `{name}` placeholders
    filled from `params`."""
    return MESSAGES[language()][key].format(**params)
