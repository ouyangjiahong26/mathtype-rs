"""Command flows, one per command of the add-in's command surface (ADR 0007).

Commands orchestrate the bridge and the UNO document port. Both are injected,
so this module stays importable without LibreOffice and the unit tests can
drive it with fakes.

Equations are MathType native objects (ADR 0005): inserting places a fresh
object the bridge builds, editing reads the object's compound file back
through the bridge, opens the editor on its LaTeX, and replaces the object
with the edited one. The compound file is read from the saved document, so an
edit on a document that has never been saved asks for a save first.

Numbering (ADR 0006) rides on Writer's own field mechanism: a numbered insert
places a display equation whose number is a number range field of the `MTEqn`
sequence, wrapped in a `ZEqnNum` bookmark; a reference is a reference field to
that bookmark. The numbering style and start value live in the document's
user-defined properties. The names are shared with the Word side
(`mt-numbering`) so a docx Writer exports still reads as MathType numbering.

Document-level commands (reset equation preferences, batch convert, export
HTML) hand the bridge a docx copy of the open document: the bridge reads and
writes docx, and LibreOffice's own save keeps MathType objects intact
(ADR 0005), unlike WPS (ADR 0003).
"""

import typing
from collections import namedtuple

from mathtyper.bridge import BridgeFailure, BridgeUnreachable


SEQUENCE_NAME = "MTEqn"
BOOKMARK_PREFIX = "ZEqnNum"


class NumberedEquation(typing.NamedTuple):
    """One numbered equation as the reference picker lists it: the number the
    document shows, the LaTeX preview, and the bookmark a reference points at."""

    number: str
    latex: str
    bookmark: str


Command = namedtuple("Command", "entry label flow")


class CommandError(Exception):
    """A command cannot proceed; `message` is the user-facing text."""

    def __init__(self, message):
        super().__init__(message)
        self.message = message


class ConvertReport:
    """What a document conversion did: how many Math objects became MathType
    objects, how many stayed, and why each of those stayed."""

    def __init__(self, converted=0, skipped=0, reasons=()):
        self.converted = converted
        self.skipped = skipped
        self.reasons = list(reasons)

    def summary(self):
        """The text shown after the run. Reasons are listed only when there are any."""
        text = "已转换 %d 个公式。" % self.converted
        if not self.skipped:
            return text
        lines = [text, "跳过 %d 个：" % self.skipped]
        lines.extend("  " + reason for reason in self.reasons)
        return "\n".join(lines)


def _compose(bridge):
    """One editing session's result, or None when it was cancelled."""
    return bridge.compose("")


def insert_inline_equation_flow(doc, bridge, writer):
    """Open one editing session and insert the result as a MathType object at
    the caret. A cancelled session leaves the document untouched."""
    latex = _compose(bridge)
    if latex is None:
        return
    writer.insert_native_equation(doc, bridge, latex, at=writer.insertion_point(doc))


def insert_display_equation_flow(doc, bridge, writer):
    """Insert the session's result as a display equation: a paragraph of its own,
    the equation centred. A cancelled session leaves the document untouched."""
    latex = _compose(bridge)
    if latex is None:
        return
    writer.insert_display_equation(doc, bridge, latex, at=writer.insertion_point(doc))


def insert_numbered_flow(doc, bridge, writer, side="right"):
    """Insert the session's result as a display equation with a number, on the
    given side. A cancelled session leaves the document untouched."""
    latex = _compose(bridge)
    if latex is None:
        return
    writer.insert_numbered_equation(doc, bridge, latex, at=writer.insertion_point(doc), side=side)


def insert_numbered_right_flow(doc, bridge, writer):
    """Insert a display equation with its number on the right."""
    insert_numbered_flow(doc, bridge, writer, side="right")


def insert_numbered_left_flow(doc, bridge, writer):
    """Insert a display equation with its number on the left."""
    insert_numbered_flow(doc, bridge, writer, side="left")


def insert_chapter_break_flow(doc, bridge, writer):
    """Open a first-level heading at the caret: Writer's chapter list is what
    the `chapter` and `section` numbering styles restart under."""
    writer.insert_heading(doc, at=writer.insertion_point(doc), level=1)


def insert_section_break_flow(doc, bridge, writer):
    """Open a second-level heading at the caret (see `insert_chapter_break_flow`)."""
    writer.insert_heading(doc, at=writer.insertion_point(doc), level=2)


def modify_break_flow(doc, bridge, writer):
    """Rewrite or delete the chapter/section break before the caret.

    Writer's breaks are headings (ADR 0006): the chapter value belongs to the
    enclosing level-1 heading and the section value to the nearest level-2
    heading in the same chapter. The document's numbering style decides which
    fields the dialog shows; a plain-numbered document has no chapter or
    section values to modify."""
    from mathtyper import numbering

    style, _ = writer.read_numbering_settings(doc)
    if style == numbering.PLAIN:
        raise CommandError(
            "本文档的公式编号是纯序号，没有章、节断点可改。先用“公式编号设置”选 chapter 或 section 样式。")
    writer.ensure_break_numbering(doc, style)
    chapter, section = writer.current_break(doc)
    if chapter is None:
        raise CommandError("插入点之前还没有章节标题，先插入“下一章”或“下一节”。")
    choice = writer.ask_break_edit(doc, chapter, section, style == numbering.SECTION)
    if choice is None:
        return
    new_chapter, new_section, delete = choice
    writer.apply_break(doc, new_chapter, new_section, delete)


def insert_cross_reference_flow(doc, bridge, writer):
    """Insert a reference to the latest numbered equation at the caret."""
    bookmark = writer.latest_numbered_equation(doc)
    if bookmark is None:
        raise CommandError("文档里还没有带编号的公式，先插入一个右编号或左编号公式，再执行“交叉引用”。")
    writer.insert_reference(doc, bookmark, at=writer.insertion_point(doc))


def insert_reference_flow(doc, bridge, writer, choose):
    """Let the user pick a numbered equation and insert a reference to it.

    `choose` receives the numbered equations (sorted by number, each with its
    LaTeX preview) and returns the picked one, or None on cancel. A document
    without numbered equations is refused with a hint rather than opening an
    empty dialog.
    """
    entries = writer.numbered_equations(doc, bridge)
    if not entries:
        raise CommandError("文档里没有带编号的公式，请先插入带编号的公式。")
    picked = choose(entries)
    if picked is None:
        return
    writer.insert_reference(doc, picked.bookmark, at=writer.insertion_point(doc))


def numbering_settings_flow(doc, bridge, writer):
    """Ask for the numbering style and start value and store them in the document.

    A dismissed dialog changes nothing. The settings apply to equations
    numbered from now on; existing numbers follow on the next field update.
    """
    style, start = writer.read_numbering_settings(doc)
    chosen = writer.ask_numbering_settings(doc, style, start)
    if chosen is None:
        return
    writer.write_numbering_settings(doc, *chosen)


def edit_equation_flow(doc, bridge, writer):
    """Read the selected equation object, reopen the editor, write the result back.

    A cancelled session leaves the object untouched. The object's bytes live in
    the saved file, so a document without a location is refused with a hint to
    save first rather than silently editing nothing.
    """
    obj = writer.selected_equation(doc)
    if obj is None:
        raise CommandError("请先在文档中选中一个公式对象，再执行“编辑公式”。")
    compound = writer.native_equation_bytes(doc, obj)
    if compound is None:
        raise CommandError("公式对象要从未保存的文档中读取，请先保存文档再编辑公式。")
    try:
        latex = bridge.equation_of(compound)
    except BridgeFailure:
        raise CommandError("选中的对象不是 mathtype 公式对象，无法用 mathtype-rs 编辑。") from None
    edited = bridge.compose(latex)
    if edited is None:
        return
    writer.replace_native_equation(doc, obj, bridge, edited)


def convert_document_flow(doc, bridge, writer, ask, tell=lambda message: None):
    """Replace every LibreOffice Math object in `doc` with a MathType object.

    The user confirms once, with the count of Math objects in the question; a
    refusal leaves the document untouched. Each object's content goes MathML ->
    LaTeX -> fresh MathType object at the old anchor, and the old object is then
    removed. Whatever fails on one object (its MathML export, the bridge refusing
    its content, the import placing no object) leaves that object where it is and
    the run goes on to the next, with the failure's text in the report; the summary
    is passed to `tell`. Only a bridge that cannot be reached aborts the run, since
    every remaining object would fail the same way.
    """
    maths = writer.math_objects(doc)
    if not maths:
        tell("文档里没有需要转换的 Math 公式。")
        return ConvertReport()
    if not ask("文档里有 %d 个 Math 公式，转换后可在 MathType 与 Word 里编辑，是否继续？" % len(maths)):
        return ConvertReport()
    report = ConvertReport()
    for index, obj in enumerate(maths, start=1):
        try:
            latex = bridge.latex_of_mathml(writer.mathml_of(doc, obj))
            writer.replace_native_equation(doc, obj, bridge, latex)
        except BridgeUnreachable:
            raise
        except Exception as failure:  # noqa: BLE001 (one object's failure, reported per object)
            report.skipped += 1
            report.reasons.append("公式 %d：%s" % (index, _text_of(failure)))
            continue
        report.converted += 1
    tell(report.summary())
    return report


def _text_of(failure):
    """A failure's user-facing text: BridgeError and CommandError carry one in
    `message`; anything else is its str()."""
    message = getattr(failure, "message", None)
    return message if isinstance(message, str) and message else str(failure)


def _selected_latex(doc, bridge, writer, purpose):
    """The LaTeX of the selected equation object, read through the bridge from
    the saved document. `purpose` names the command in the messages."""
    obj = writer.selected_equation(doc)
    compound = writer.native_equation_bytes(doc, obj)
    if compound is None:
        raise CommandError("公式对象要从未保存的文档中读取，请先保存文档再执行“%s”。" % purpose)
    try:
        return bridge.equation_of(compound)
    except BridgeFailure:
        raise CommandError(
            "选中的对象不是 mathtype 公式对象，无法执行“%s”。" % purpose) from None


def selection_latex(doc, bridge, writer, purpose="转为 LaTeX"):
    """The LaTeX behind the selection: the selected equation object's stream
    when one is selected, the selected text otherwise. Blank selections are
    refused with a message naming `purpose`."""
    if writer.selected_equation(doc) is not None:
        return _selected_latex(doc, bridge, writer, purpose)
    text = writer.selected_text(doc)
    if text is None or text.strip() == "":
        raise CommandError("请先选中一个公式对象或 LaTeX 文本，再执行“%s”。" % purpose)
    return text.strip()


def copy_equation_flow(doc, bridge, writer):
    """Put the selected equation on the system clipboard in every format the
    bridge writes (MTEF, HTML with MathML and OMML, LaTeX, PNG)."""
    bridge.clipboard_write(selection_latex(doc, bridge, writer, "复制公式"))


def equation_to_latex_flow(doc, bridge, writer):
    """Replace the selected equation object with its LaTeX source.

    When the selection is LaTeX text already, it is normalised through the
    bridge instead (the same reading the WPS and Word commands give it)."""
    obj = writer.selected_equation(doc)
    if obj is None:
        latex = selection_latex(doc, bridge, writer, "转为 LaTeX")
        writer.replace_selection_with_text(doc, bridge.convert(latex.encode("utf-8"), "latex", "latex"))
        return
    writer.replace_object_with_text(doc, obj, _selected_latex(doc, bridge, writer, "转为 LaTeX"))


def latex_to_equation_flow(doc, bridge, writer):
    """Replace the selected LaTeX text with a MathType equation object.

    The bridge checks the LaTeX first (a LaTeX-to-LaTeX conversion is the
    cheapest parse), so an invalid selection stays as it is. A selection that
    already holds an equation is refused, as on the Word side."""
    if writer.selected_equation(doc) is not None:
        raise CommandError("选区已经是公式，不需要转换。")
    latex = selection_latex(doc, bridge, writer, "转为公式")
    try:
        canonical = bridge.convert(latex.encode("utf-8"), "latex", "latex")
    except BridgeFailure as error:
        raise CommandError("选中的文本不是合法的 LaTeX，无法转为公式：" + error.message) from None
    writer.replace_selection_with_equation(doc, bridge, canonical)


def toggle_tex_flow(doc, bridge, writer):
    """TeX toggle: an equation becomes LaTeX, LaTeX becomes an equation."""
    if writer.selected_equation(doc) is not None:
        equation_to_latex_flow(doc, bridge, writer)
        return
    if (writer.selected_text(doc) or "").strip() == "":
        raise CommandError("请先选中一个公式对象或 LaTeX 文本，再执行“智能切换”。")
    latex_to_equation_flow(doc, bridge, writer)


def export_png_flow(doc, bridge, writer):
    """Render the selected equation (object or LaTeX text) and write the PNG
    next to the document."""
    latex = selection_latex(doc, bridge, writer, "导出 PNG")
    png = bridge.render_png(latex)
    path = _output_path(doc, writer, ".png", "导出 PNG")
    writer.write_file(path, png)
    writer.show_message(doc, "已导出 PNG：" + path)


def _output_path(doc, writer, suffix, purpose):
    """Where a result file goes: beside the document. A document that was never
    saved has no directory for the result, so the user is asked to save first."""
    path = writer.output_path(doc, suffix)
    if path is None:
        raise CommandError("请先保存文档，再执行“%s”。" % purpose)
    return path


def batch_convert_flow(doc, bridge, writer):
    """Convert every equation in the document to Office native equations.

    The bridge works on a docx copy of the open document and answers with the
    converted docx, which is written next to the original as `<名>-converted`
    and opened in a new window; the original stays as it is."""
    path = _output_path(doc, writer, "-converted.docx", "批量转换")
    answer = bridge.batch(writer.docx_bytes(doc))
    if "docx" not in answer:
        raise CommandError("转换服务没有返回转换后的文档。")
    report = answer.get("report", {})
    writer.write_file(path, answer["docx"])
    writer.open_document(path)
    writer.show_message(doc, "已转换 %d 个公式，跳过 %d 个，结果：%s"
                        % (report.get("succeeded", 0), len(report.get("failures", [])), path))


def export_html_flow(doc, bridge, writer):
    """Write the open document as one self-contained HTML page next to it."""
    path = _output_path(doc, writer, ".html", "导出网页")
    writer.write_file(path, bridge.export_html(writer.docx_bytes(doc)))
    writer.show_message(doc, "已导出网页：" + path)


def check_service_flow(doc, bridge, writer):
    """Report whether the local conversion bridge answers."""
    if not bridge.health():
        raise CommandError("本地转换服务没有应答（%s）。" % bridge.base_url)
    writer.show_message(doc, "本地转换服务已启动（%s）。" % bridge.base_url)


def format_equations_flow(doc, bridge, writer):
    """Set the selected equation objects' preferences, or every equation
    object's, from a style preset, the clipboard formula, or the editor's
    new-equation preferences.

    The bridge works on a docx copy of the open document and answers with the
    rewritten docx and the per-item report. The copy is written beside the
    original as `<名>-formatted.docx` and opened; the original stays as it is.
    A selection with no equation object writes nothing.
    """
    path = _output_path(doc, writer, "-formatted.docx", "格式化公式")
    choice = writer.ask_format_equations(doc)
    if choice is None:
        return
    scope, source, preset = choice
    docx = writer.docx_bytes(doc)
    parts = []
    if scope == "selection":
        try:
            parts = writer.selected_equations(doc, docx)
        except ValueError as error:
            raise CommandError(str(error))
        if not parts:
            writer.show_message(
                doc, "选区里没有公式对象，未写出文档。请先选中公式，或改用全文档。")
            return
    answer = bridge.format_equations(
        docx,
        preset=preset if source == "preset" else None,
        from_source=source if source != "preset" else None,
        parts=parts if scope == "selection" else None,
    )
    report = answer.get("report", {})
    failures = report.get("failures", [])
    skipped = answer.get("skipped", 0)
    skipped_note = "，跳过 %d 个没有公式流的对象" % skipped if skipped else ""
    if "docx" not in answer:
        if not report.get("total", 0):
            writer.show_message(doc, "文档里没有公式对象，未写出文档。")
        else:
            writer.show_message(doc, _failure_lines(
                "没有可写出的公式对象，全部 %d 个失败。" % report["total"], failures))
        return
    writer.write_file(path, answer["docx"])
    writer.open_document(path)
    writer.show_message(doc, _failure_lines(
        "已格式化 %d 个公式对象%s，失败 %d 个，结果：%s"
        % (report.get("succeeded", 0), skipped_note, len(failures), path), failures))


def _failure_lines(headline, failures):
    """A message headline followed by one line per failure, each with its
    ordinal, position and reason."""
    message = headline
    for failure in failures:
        message += "\n  #%s %s：%s" % (
            failure.get("index"), failure.get("location"), failure.get("error"))
    return message


# The command surface: every command's script entry name, its label in the
# toolbar and menu, and its flow. The entry module exports the flows under the
# entry names, and Addons.xcu binds the same names, so this list is what the
# tests check the other two against. `entry` is the flow's name without `_flow`.
COMMANDS = [
    Command("insert_inline_equation", "内联公式", insert_inline_equation_flow),
    Command("insert_display_equation", "行间公式", insert_display_equation_flow),
    Command("insert_numbered_right", "右编号公式", insert_numbered_right_flow),
    Command("insert_numbered_left", "左编号公式", insert_numbered_left_flow),
    Command("insert_chapter_break", "下一章", insert_chapter_break_flow),
    Command("insert_section_break", "下一节", insert_section_break_flow),
    Command("modify_break", "修改章节断点…", modify_break_flow),
    Command("insert_cross_reference", "交叉引用", insert_cross_reference_flow),
    Command("numbering_settings", "公式编号设置", numbering_settings_flow),
    Command("edit_equation", "编辑公式", edit_equation_flow),
    Command("copy_equation", "复制公式", copy_equation_flow),
    Command("latex_to_equation", "转为公式", latex_to_equation_flow),
    Command("equation_to_latex", "转为 LaTeX", equation_to_latex_flow),
    Command("toggle_tex", "智能切换", toggle_tex_flow),
    Command("export_png", "导出 PNG", export_png_flow),
    Command("format_equations", "格式化公式…", format_equations_flow),
    Command("batch_convert", "批量转换…", batch_convert_flow),
    Command("export_html", "导出网页", export_html_flow),
    Command("check_service", "检查转换服务", check_service_flow),
]

# The built-in style presets the reset command offers: the bridge's ids and the
# labels the dialog lists. The bridge owns the presets themselves.
STYLE_PRESETS = (
    ("default", "默认"),
    ("classic", "经典 MathType"),
    ("compact", "紧凑"),
    ("large-print", "大字号"),
)

# The same commands in their toolbar and menu groups, in order.
GROUPED_COMMANDS = [
    ("插入公式", [c for c in COMMANDS[0:4]]),
    ("编号", [c for c in COMMANDS[4:9]]),
    ("编辑与转换", [c for c in COMMANDS[9:15]]),
    ("文档", [c for c in COMMANDS[15:18]]),
    ("服务", [c for c in COMMANDS[18:19]]),
]

# Commands only this host offers, after the shared surface in the menu: a Math
# object has no counterpart in Word or WPS, and the reference picker is a
# richer alternative to the shared cross-reference.
HOST_COMMANDS = [
    Command("convert_document_equations", "转换本文档公式", convert_document_flow),
    Command("insert_reference", "插入引用", insert_reference_flow),
]

# English labels for the menu and toolbar, by Chinese label.
ENGLISH = {
    "内联公式": "Inline Equation",
    "行间公式": "Display Equation",
    "右编号公式": "Right-numbered Equation",
    "左编号公式": "Left-numbered Equation",
    "下一章": "Next Chapter",
    "下一节": "Next Section",
    "修改章节断点…": "Modify Chapter/Section Break…",
    "交叉引用": "Cross-reference",
    "公式编号设置": "Equation Numbering Settings",
    "编辑公式": "Edit Equation",
    "复制公式": "Copy Equation",
    "转为公式": "Convert to Equation",
    "转为 LaTeX": "Convert to LaTeX",
    "智能切换": "Toggle TeX",
    "导出 PNG": "Export PNG",
    "格式化公式…": "Format Equations…",
    "批量转换…": "Batch Convert…",
    "导出网页": "Export Web Page",
    "检查转换服务": "Check Conversion Service",
    "转换本文档公式": "Convert This Document's Equations",
    "插入引用": "Insert Reference",
}

# The icon of each shared entry, the same file the WPS ribbon uses.
ICONS = {
    "insert_inline_equation": "insert_inline.png",
    "insert_display_equation": "insert_display.png",
    "insert_numbered_right": "insert_numbered_right.png",
    "insert_numbered_left": "insert_numbered_left.png",
    "insert_chapter_break": "chapter_break.png",
    "insert_section_break": "section_break.png",
    "modify_break": "modify_break.png",
    "insert_cross_reference": "cross_reference.png",
    "numbering_settings": "numbering_settings.png",
    "edit_equation": "edit_equation.png",
    "copy_equation": "copy_equation.png",
    "latex_to_equation": "to_equation.png",
    "equation_to_latex": "to_latex.png",
    "toggle_tex": "toggle.png",
    "export_png": "export_png.png",
    "format_equations": "format_equations.png",
    "batch_convert": "batch_convert.png",
    "export_html": "export_html.png",
    "check_service": "check_bridge.png",
}
