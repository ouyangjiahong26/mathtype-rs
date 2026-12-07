"""Unit tests for the command orchestration.

The UNO document is replaced by a recording fake, so these pin the flow
logic: cancellation must not touch the document, a non-equation selection
must fail with a usable message, an unsaved document is saved before its
object can be read, and the formula must flow bridge -> document in both
directions. The user-facing text is asserted in Chinese, so the language is
pinned here and the results do not follow the machine's locale. Real UNO
behaviour is covered in test_native_equation.py and test_command_surface_uno.py.
"""

import base64
import unittest

from mathtyper import i18n
from mathtyper.bridge import BridgeFailure, BridgeUnreachable
from mathtyper.sessions import OpenEdits
from mathtyper.commands import (
    COMMANDS,
    GROUPED_COMMANDS,
    HOST_COMMANDS,
    CommandError,
    NumberedEquation,
    batch_convert_flow,
    check_service_flow,
    convert_document_flow,
    copy_equation_flow,
    edit_equation_flow,
    equation_to_latex_flow,
    export_html_flow,
    export_png_flow,
    format_equations_flow,
    insert_chapter_break_flow,
    insert_cross_reference_flow,
    insert_display_equation_flow,
    insert_inline_equation_flow,
    insert_numbered_flow,
    insert_reference_flow,
    insert_section_break_flow,
    latex_to_equation_flow,
    modify_break_flow,
    numbering_settings_flow,
    selection_latex,
    toggle_tex_flow,
)


def setUpModule():
    i18n.select("zh-CN")


class FakeBridge:
    """Scripted bridge: answers in order, plus a call log.

    An editing session stays open until the test ends it: `compose` records
    the session's completion, and `editor_closes` runs the oldest one.
    """

    # The check-service flow names the address the bridge answered on.
    base_url = "http://127.0.0.1:8760"

    def __init__(self, equation_answers=None, snippets=None,
                 equation_errors=None, mathml_answers=None, mathml_errors=None, **overrides):
        self.equation_answers = list(equation_answers or [])
        self.equation_errors = list(equation_errors or [])
        self.mathml_answers = list(mathml_answers or [])
        self.mathml_errors = dict(mathml_errors or {})
        self.snippets = list(snippets or [])
        self.compose_calls = []
        self.equation_calls = []
        self.mathml_calls = []
        self.snippet_calls = []
        self.sessions = []
        self.compose_error = None
        self.png_calls = []
        self.png_answers = []
        self.conversions = []
        self.convert_answers = []
        self.conversion_error = None
        self.clipboard_calls = []
        self.batch_calls = []
        self.batch_answers = []
        self.format_calls = []
        self.format_answers = []
        self.html_calls = []
        self.html_answers = []
        self.health_checks = 0
        self.health_answers = []
        for name, value in overrides.items():
            setattr(self, name, value)

    def convert(self, body, from_format, to_format):
        self.conversions.append((body, from_format, to_format))
        if self.conversion_error is not None:
            raise self.conversion_error
        return self.convert_answers.pop(0)

    def render_png(self, latex):
        self.png_calls.append(latex)
        return self.png_answers.pop(0)

    def clipboard_write(self, latex):
        self.clipboard_calls.append(latex)

    def batch(self, docx_bytes, to="omath", mode="replace"):
        self.batch_calls.append((docx_bytes, to, mode))
        answer = self.batch_answers.pop(0)
        if "docx" in answer:
            answer = dict(answer, docx=base64.b64decode(answer["docx"]))
        return answer

    def format_equations(self, docx_bytes, preset=None, from_source=None,
                         only=None, count=None, progid=None, parts=None):
        self.format_calls.append({
            "docx": docx_bytes,
            "preset": preset,
            "from": from_source,
            "only": only,
            "count": count,
            "progid": progid,
            "parts": parts,
        })
        answer = self.format_answers.pop(0)
        if "docx" in answer:
            answer = dict(answer, docx=base64.b64decode(answer["docx"]))
        return answer

    def export_html(self, docx_bytes):
        self.html_calls.append(docx_bytes)
        return self.html_answers.pop(0)

    def health(self):
        self.health_checks += 1
        return self.health_answers.pop(0) if self.health_answers else True

    def compose(self, seed, on_done):
        self.compose_calls.append(seed)
        if self.compose_error is not None:
            # A session that could not start is reported at once, as the real client does.
            on_done(self.compose_error, None)
            return
        self.sessions.append(on_done)

    def editor_closes(self, error, latex):
        """The editor of the oldest open session closes: with `error` None and
        `latex` the edited equation, or with neither when it was cancelled."""
        self.sessions.pop(0)(error, latex)

    def equation_of(self, compound_file):
        self.equation_calls.append(compound_file)
        if self.equation_errors:
            raise self.equation_errors.pop(0)
        return self.equation_answers.pop(0)

    def latex_of_mathml(self, mathml):
        self.mathml_calls.append(mathml)
        if mathml in self.mathml_errors:
            raise self.mathml_errors[mathml]
        return self.mathml_answers.pop(0)

    def snippet(self, latex, form="inline"):
        self.snippet_calls.append((latex, form))
        docx = self.snippets.pop(0) if self.snippets else (b"<docx:" + latex.encode() + b">")
        return docx, 0


class FakeWriter:
    """Scripted document port with a call log."""

    def __init__(self, selected=None, compound=None, location="file:///tmp/doc.odt",
                 point="cursor", maths=(), mathmls=None, **overrides):
        self.selected = selected
        self.compound = compound
        self.location = location
        self.point = point
        self.inserted = []
        self.numbered = []
        self.numbered_sides = []
        self.settings = []
        self.replaced = []
        self.reads = []
        self.references = []
        self.maths = list(maths)
        self.mathmls = dict(mathmls or {})
        self.mathml_reads = []
        self.headings = []
        self.texts_replaced = []
        self.selections_replaced = []
        self.files = {}
        self.opened = []
        self.messages = []
        self.text = ""
        self.numbered_list = []
        self.latest = None
        self.asked = ("plain", 1)
        self.format_choice = ("document", "preset", "compact")
        self.selected_parts = []
        self.selected_error = None
        self.stored = None
        self.open = True
        self.removed = None
        self.break_values = (1, None)
        self.break_edit = (2, None, False)
        self.break_asked = []
        self.break_applied = []
        self.break_numbering = []
        self.docx = b"<docx>"
        for name, value in overrides.items():
            setattr(self, name, value)

    def selected_equation(self, doc):
        return self.selected

    def insertion_point(self, doc):
        return self.point

    def is_closed(self, doc):
        return not self.open

    def still_in(self, doc, obj):
        return obj is not self.removed

    def native_equation_bytes(self, doc, obj):
        self.reads.append(obj)
        if not self.location:
            return None
        return self.compound

    def insert_native_equation(self, doc, bridge, latex, at=None, form="inline"):
        self.inserted.append((latex, at, form))
        return ("new-object", latex)

    def write_numbering_settings(self, doc, style, start):
        self.settings.append((style, start))

    def insert_numbered_equation(self, doc, bridge, latex, at=None, side="right"):
        self.numbered.append((latex, at))
        self.numbered_sides.append(side)
        return ("new-object", "ZEqnNum000001")

    def selected_text(self, doc):
        return self.text

    def insert_display_equation(self, doc, bridge, latex, at=None):
        self.inserted.append(("display", latex, at))
        return ("new-object", latex)

    def insert_heading(self, doc, at=None, level=1):
        self.headings.append(level)

    def latest_numbered_equation(self, doc):
        return self.latest

    def read_numbering_settings(self, doc):
        return self.stored or ("plain", 1)

    def ask_numbering_settings(self, doc, style, start):
        return self.asked

    def ask_format_equations(self, doc):
        return self.format_choice

    def selected_equations(self, doc, docx_bytes=None):
        if self.selected_error is not None:
            raise self.selected_error
        return self.selected_parts

    def ensure_break_numbering(self, doc, style):
        self.break_numbering.append(style)

    def current_break(self, doc):
        return self.break_values

    def ask_break_edit(self, doc, chapter, section, allow_section):
        self.break_asked.append((chapter, section, allow_section))
        return self.break_edit

    def apply_break(self, doc, chapter, section, delete):
        self.break_applied.append((chapter, section, delete))

    def replace_object_with_text(self, doc, obj, text):
        self.texts_replaced.append((obj, text))

    def replace_selection_with_text(self, doc, text):
        self.texts_replaced.append((None, text))

    def replace_selection_with_equation(self, doc, bridge, latex):
        self.selections_replaced.append(latex)
        return ("new-object", latex)

    def docx_bytes(self, doc):
        return self.docx

    def output_path(self, doc, suffix):
        return "/tmp/doc" + suffix

    def write_file(self, path, data):
        self.files[path] = data

    def open_document(self, path):
        self.opened.append(path)

    def show_message(self, doc, text):
        self.messages.append(text)

    def replace_native_equation(self, doc, obj, bridge, latex):
        self.replaced.append((obj, latex))
        return ("new-object", latex)

    def numbered_equations(self, doc, bridge):
        return self.numbered_list

    def insert_reference(self, doc, bookmark, at=None):
        self.references.append((bookmark, at))

    def math_objects(self, doc):
        return self.maths

    def mathml_of(self, doc, obj):
        self.mathml_reads.append(obj)
        return self.mathmls[obj]


DOC = object()
OBJ = object()
COMPOUND = b"\xd0\xcf\x11\xe0" + b"\x00" * 32


class ReferenceFlowTests(unittest.TestCase):
    def test_a_picked_equation_gets_a_reference_at_the_caret(self):
        writer = FakeWriter(point="caret-range")
        writer.numbered_list = [
            NumberedEquation("1", "x^2", "ZEqnNum000001"),
            NumberedEquation("2", "y^2", "ZEqnNum000002"),
        ]
        picked = []

        def choose(entries):
            picked.append(list(entries))
            return entries[1]

        insert_reference_flow(DOC, FakeBridge(), writer, choose)

        self.assertEqual([e.bookmark for e in picked[0]], ["ZEqnNum000001", "ZEqnNum000002"])
        self.assertEqual(writer.references, [("ZEqnNum000002", "caret-range")])

    def test_a_cancelled_pick_inserts_nothing(self):
        writer = FakeWriter()
        writer.numbered_list = [NumberedEquation("1", "x^2", "ZEqnNum000001")]

        insert_reference_flow(DOC, FakeBridge(), writer, lambda entries: None)

        self.assertEqual(writer.references, [])

    def test_a_document_without_numbered_equations_fails_with_a_hint(self):
        writer = FakeWriter()
        writer.numbered_list = []

        with self.assertRaises(CommandError) as caught:
            insert_reference_flow(DOC, FakeBridge(), writer, lambda entries: None)

        self.assertIn("编号", caught.exception.message)
        self.assertEqual(writer.references, [])


class EditFlowTests(unittest.TestCase):
    def test_a_saved_session_replaces_the_object_with_the_edited_equation(self):
        bridge = FakeBridge(equation_answers=["<mml-old/>"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        edit_equation_flow(DOC, bridge, writer)
        self.assertEqual(writer.replaced, [], "the editor is still open")

        bridge.editor_closes(None, "x_1")

        self.assertEqual(writer.reads, [OBJ])
        self.assertEqual(bridge.equation_calls, [COMPOUND])
        self.assertEqual(bridge.compose_calls, ["<mml-old/>"])
        self.assertEqual(writer.replaced, [(OBJ, "x_1")])
        self.assertEqual(writer.inserted, [])

    def test_a_cancelled_session_leaves_the_object_untouched(self):
        bridge = FakeBridge(equation_answers=["<mml-old/>"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        edit_equation_flow(DOC, bridge, writer)
        bridge.editor_closes(None, None)

        self.assertEqual(writer.replaced, [])

    def test_a_failed_session_raises_the_failure_and_leaves_the_object_untouched(self):
        # The failure is raised where the session's completion runs, so the entry
        # shows it the way it shows a command's own failure.
        bridge = FakeBridge(equation_answers=["<mml-old/>"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        edit_equation_flow(DOC, bridge, writer)
        with self.assertRaises(BridgeUnreachable):
            bridge.editor_closes(BridgeUnreachable("本地转换服务没有应答"), None)

        self.assertEqual(writer.replaced, [])

    def test_an_object_with_an_open_editor_does_not_open_a_second_one(self):
        bridge = FakeBridge(equation_answers=["<mml-old/>", "<mml-old/>"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)
        open_edits = OpenEdits()

        edit_equation_flow(DOC, bridge, writer, open_edits)
        edit_equation_flow(DOC, bridge, writer, open_edits)
        self.assertEqual(bridge.compose_calls, ["<mml-old/>"])

        # The editor closed: the object can be edited again.
        bridge.editor_closes(None, "x_1")
        edit_equation_flow(DOC, bridge, writer, open_edits)
        self.assertEqual(bridge.compose_calls, ["<mml-old/>", "<mml-old/>"])

    def test_an_object_can_be_edited_again_after_its_session_was_cancelled(self):
        bridge = FakeBridge(equation_answers=["<mml-old/>", "<mml-old/>"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)
        open_edits = OpenEdits()

        edit_equation_flow(DOC, bridge, writer, open_edits)
        bridge.editor_closes(None, None)
        edit_equation_flow(DOC, bridge, writer, open_edits)

        self.assertEqual(bridge.compose_calls, ["<mml-old/>", "<mml-old/>"])

    def test_an_object_can_be_edited_again_after_its_session_failed_to_start(self):
        bridge = FakeBridge(equation_answers=["<mml-old/>", "<mml-old/>"],
                            compose_error=BridgeUnreachable("本地转换服务没有应答"))
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)
        open_edits = OpenEdits()

        with self.assertRaises(BridgeUnreachable):
            edit_equation_flow(DOC, bridge, writer, open_edits)

        bridge.compose_error = None
        edit_equation_flow(DOC, bridge, writer, open_edits)

        self.assertEqual(bridge.compose_calls, ["<mml-old/>", "<mml-old/>"])

    def test_nothing_is_written_when_the_object_was_deleted_while_the_editor_was_open(self):
        bridge = FakeBridge(equation_answers=["<mml-old/>"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        edit_equation_flow(DOC, bridge, writer)
        writer.removed = OBJ
        with self.assertRaises(CommandError) as caught:
            bridge.editor_closes(None, "x_1")

        self.assertIn("删除", caught.exception.message)
        self.assertEqual(writer.replaced, [])

    def test_nothing_is_written_when_the_document_was_closed_while_the_editor_was_open(self):
        bridge = FakeBridge(equation_answers=["<mml-old/>"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        edit_equation_flow(DOC, bridge, writer)
        writer.open = False
        with self.assertRaises(CommandError) as caught:
            bridge.editor_closes(None, "x_1")

        self.assertIn("关闭", caught.exception.message)
        self.assertEqual(writer.replaced, [])

    def test_an_unsaved_document_is_saved_before_its_object_is_read(self):
        bridge = FakeBridge(equation_answers=["old"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND, location=None)

        with self.assertRaises(CommandError) as caught:
            edit_equation_flow(DOC, bridge, writer)

        self.assertIn("保存", caught.exception.message)
        self.assertEqual(writer.replaced, [])

    def test_an_object_that_is_not_an_equation_gets_a_clear_message(self):
        bridge = FakeBridge(equation_errors=[BridgeFailure(400, "not a compound file")])
        writer = FakeWriter(selected=OBJ, compound=b"not-an-equation")

        with self.assertRaises(CommandError) as caught:
            edit_equation_flow(DOC, bridge, writer)

        self.assertIn("不是 mathtype 公式", caught.exception.message)
        self.assertEqual(writer.replaced, [])

    def test_a_wrong_selection_fails_with_a_usable_message(self):
        bridge = FakeBridge()
        writer = FakeWriter(selected=None)

        with self.assertRaises(CommandError) as caught:
            edit_equation_flow(DOC, bridge, writer)

        self.assertIn("公式", caught.exception.message)
        self.assertEqual(bridge.equation_calls, [])


class ConvertDocumentFlowTests(unittest.TestCase):
    """The document-wide conversion: every Math object becomes a MathType object
    at the same anchor, and a failure on one object does not stop the rest."""

    MATHS = [("math-1", "<mml:a/>"), ("math-2", "<mml:b/>"), ("math-3", "<mml:c/>")]

    def _writer(self, maths=MATHS):
        return FakeWriter(
            maths=[obj for obj, _ in maths],
            mathmls=dict(maths),
        )

    def test_every_math_object_is_replaced_by_its_latex_at_its_own_anchor(self):
        writer = self._writer()
        bridge = FakeBridge(mathml_answers=["a", "b", "c"])

        report = convert_document_flow(DOC, bridge, writer, ask=lambda message: True)

        self.assertEqual(bridge.mathml_calls, ["<mml:a/>", "<mml:b/>", "<mml:c/>"])
        self.assertEqual(writer.replaced, [("math-1", "a"), ("math-2", "b"), ("math-3", "c")])
        self.assertEqual((report.converted, report.skipped), (3, 0))
        self.assertEqual(report.reasons, [])

    def test_a_declining_answer_leaves_the_document_untouched(self):
        writer = self._writer()
        asked = []
        bridge = FakeBridge(mathml_answers=[])

        report = convert_document_flow(DOC, bridge, writer,
                                       ask=lambda message: asked.append(message) or False)

        self.assertEqual(len(asked), 1, "one confirmation before anything changes")
        self.assertIn("3", asked[0], "the count of Math objects is in the question")
        self.assertEqual(writer.replaced, [])
        self.assertEqual(bridge.mathml_calls, [])
        self.assertEqual((report.converted, report.skipped), (0, 0))

    def test_a_document_without_math_objects_does_not_ask_but_says_so(self):
        writer = self._writer(maths=[])
        asked, shown = [], []

        report = convert_document_flow(DOC, FakeBridge(), writer,
                                       ask=lambda message: asked.append(message) or True,
                                       tell=shown.append)

        self.assertEqual(asked, [], "nothing to confirm")
        self.assertEqual(len(shown), 1)
        self.assertIn("没有", shown[0])
        self.assertEqual((report.converted, report.skipped), (0, 0))

    def test_one_unconvertible_formula_does_not_stop_the_others(self):
        writer = self._writer()
        bridge = FakeBridge(mathml_answers=["a", "c"],
                            mathml_errors={"<mml:b/>": BridgeFailure(400, "unsupported")})

        report = convert_document_flow(DOC, bridge, writer, ask=lambda message: True)

        self.assertEqual(writer.replaced, [("math-1", "a"), ("math-3", "c")])
        self.assertEqual((report.converted, report.skipped), (2, 1))
        self.assertEqual(len(report.reasons), 1)
        self.assertIn("unsupported", report.reasons[0])

    def test_a_writer_failure_on_one_object_skips_it_and_goes_on(self):
        # The export or the import can fail on one object (the import placing no
        # object, say); that object stays and the rest convert, the failure text in
        # the report.
        writer = self._writer()
        bridge = FakeBridge(mathml_answers=["a", "b", "c"])

        def flaky_replace(doc, obj, bridge_, latex):
            if obj == "math-2":
                raise RuntimeError("导入没有产生公式对象，插入失败")
            return FakeWriter.replace_native_equation(writer, doc, obj, bridge_, latex)

        writer.replace_native_equation = flaky_replace
        report = convert_document_flow(DOC, bridge, writer, ask=lambda message: True)

        self.assertEqual([obj for obj, _ in writer.replaced], ["math-1", "math-3"])
        self.assertEqual((report.converted, report.skipped), (2, 1))
        self.assertEqual(report.reasons, ["公式 2：导入没有产生公式对象，插入失败"])

    def test_a_dead_bridge_aborts_the_run_without_a_summary(self):
        # BridgeUnreachable carries the install hint and every remaining object would
        # fail the same way, so it propagates to the error dialog instead of being
        # counted per object.
        writer = self._writer()
        bridge = FakeBridge()

        def dead(mathml):
            raise BridgeUnreachable("本地转换服务未能启动")

        bridge.latex_of_mathml = dead
        shown = []
        with self.assertRaises(BridgeUnreachable):
            convert_document_flow(DOC, bridge, writer, ask=lambda message: True, tell=shown.append)
        self.assertEqual(shown, [])
        self.assertEqual(writer.replaced, [])

    def test_the_summary_is_shown_after_the_run(self):
        writer = self._writer()
        bridge = FakeBridge(mathml_answers=["a", "b", "c"])
        shown = []

        report = convert_document_flow(DOC, bridge, writer, ask=lambda message: True,
                                       tell=shown.append)

        self.assertEqual(shown, [report.summary()])
        self.assertIn("3", report.summary())


class ConvertReportTests(unittest.TestCase):
    def test_the_summary_names_the_counts_and_the_reasons(self):
        from mathtyper.commands import ConvertReport

        clean = ConvertReport(converted=2, skipped=0, reasons=[])
        self.assertIn("2", clean.summary())
        self.assertNotIn("跳过", clean.summary())

        mixed = ConvertReport(converted=2, skipped=1, reasons=["公式 2：不支持的构造"])
        self.assertIn("2", mixed.summary())
        self.assertIn("跳过 1", mixed.summary())
        self.assertIn("公式 2：不支持的构造", mixed.summary())


class CommandSurfaceTests(unittest.TestCase):
    """The 19 commands of ADR 0007, in order, each wired to a flow."""

    def test_the_surface_is_the_nineteen_commands_in_five_groups(self):
        layout = [(i18n.text(group), [i18n.text(c.label) for c in items])
                  for group, items in GROUPED_COMMANDS]
        self.assertEqual(layout, [
            ("插入公式", ["内联公式", "行间公式", "右编号公式", "左编号公式"]),
            ("编号", ["下一章", "下一节", "修改章节断点…", "交叉引用", "公式编号设置"]),
            ("编辑与转换", ["编辑公式", "复制公式", "转为公式", "转为 LaTeX", "智能切换", "导出 PNG"]),
            ("文档", ["格式化公式…", "批量转换…", "导出网页"]),
            ("服务", ["检查转换服务"]),
        ])

    def test_every_command_names_a_flow_and_a_message_key(self):
        for entry, label, flow in COMMANDS + HOST_COMMANDS:
            self.assertTrue(callable(flow), entry)
            self.assertIn(label, i18n.MESSAGES["zh-CN"], label)
            self.assertIn(label, i18n.MESSAGES["en-US"], label)
        for entry, label, flow in COMMANDS:
            self.assertEqual(entry, flow.__name__.removesuffix("_flow"), label)

    def test_the_host_only_commands_are_not_on_the_shared_surface(self):
        shared = {command.entry for command in COMMANDS}
        for command in HOST_COMMANDS:
            self.assertNotIn(command.entry, shared)


class InsertFlowTests(unittest.TestCase):
    def test_an_inline_equation_is_inserted_at_the_caret(self):
        bridge = FakeBridge()
        writer = FakeWriter(point="cursor")

        insert_inline_equation_flow(DOC, bridge, writer)
        self.assertEqual(writer.inserted, [], "the editor is still open")
        bridge.editor_closes(None, "x^2")

        self.assertEqual(bridge.compose_calls, [""])
        self.assertEqual(writer.inserted, [("x^2", "cursor", "inline")])

    def test_an_insertion_goes_where_the_caret_was_when_the_command_ran(self):
        # Writer stays usable while the editor is open, so the caret may move
        # meanwhile. The equation goes where the user was typing when they asked for it.
        # Each flow with its insertion log and the position of the insertion point in a record.
        flows = (
            (insert_inline_equation_flow, lambda writer: writer.inserted, 1),
            (insert_display_equation_flow, lambda writer: writer.inserted, 2),
            (insert_numbered_flow, lambda writer: writer.numbered, 1),
        )
        for flow, inserted, point in flows:
            with self.subTest(flow=flow.__name__):
                bridge = FakeBridge()
                writer = FakeWriter(point="caret-range")

                flow(DOC, bridge, writer)
                writer.point = "moved elsewhere"
                bridge.editor_closes(None, "x^2")

                self.assertEqual([record[point] for record in inserted(writer)], ["caret-range"])

    def test_nothing_is_inserted_when_the_document_was_closed_while_the_editor_was_open(self):
        bridge = FakeBridge()
        writer = FakeWriter()

        insert_inline_equation_flow(DOC, bridge, writer)
        writer.open = False
        with self.assertRaises(CommandError) as caught:
            bridge.editor_closes(None, "x^2")

        self.assertIn("关闭", caught.exception.message)
        self.assertEqual(writer.inserted, [])

    def test_a_display_equation_owns_a_paragraph_at_the_caret(self):
        bridge = FakeBridge()
        writer = FakeWriter(point="caret-range")

        insert_display_equation_flow(DOC, bridge, writer)
        bridge.editor_closes(None, "x^2")

        self.assertEqual(writer.inserted, [("display", "x^2", "caret-range")])

    def test_a_cancelled_session_inserts_no_display_equation(self):
        writer = FakeWriter()
        bridge = FakeBridge()

        insert_display_equation_flow(DOC, bridge, writer)
        bridge.editor_closes(None, None)

        self.assertEqual(writer.inserted, [])

    def test_a_numbered_equation_carries_its_side(self):
        for side in ("right", "left"):
            with self.subTest(side=side):
                writer = FakeWriter(point="caret-range")
                bridge = FakeBridge()

                insert_numbered_flow(DOC, bridge, writer, side=side)
                bridge.editor_closes(None, "a+b")

                self.assertEqual(writer.numbered, [("a+b", "caret-range")])
                self.assertEqual(writer.numbered_sides, [side])

    def test_numbering_defaults_to_the_right_side(self):
        writer = FakeWriter()
        bridge = FakeBridge()

        insert_numbered_flow(DOC, bridge, writer)
        bridge.editor_closes(None, "a+b")

        self.assertEqual(writer.numbered, [("a+b", "cursor")])
        self.assertEqual(writer.numbered_sides, ["right"])


class BreakAndReferenceFlowTests(unittest.TestCase):
    def test_a_chapter_break_opens_a_first_level_heading(self):
        writer = FakeWriter(point="caret-range")

        insert_chapter_break_flow(DOC, FakeBridge(), writer)

        self.assertEqual(writer.headings, [1])

    def test_a_section_break_opens_a_second_level_heading(self):
        writer = FakeWriter()

        insert_section_break_flow(DOC, FakeBridge(), writer)

        self.assertEqual(writer.headings, [2])

    def test_a_chapter_style_change_asks_for_the_governing_chapter(self):
        writer = FakeWriter()
        writer.stored = ("chapter", 1)
        writer.break_values = (2, None)
        writer.break_edit = (5, None, False)

        modify_break_flow(DOC, FakeBridge(), writer)

        self.assertEqual(writer.break_numbering, ["chapter"])
        self.assertEqual(writer.break_asked, [(2, None, False)])
        self.assertEqual(writer.break_applied, [(5, None, False)])

    def test_a_section_style_change_offers_the_section_field(self):
        writer = FakeWriter()
        writer.stored = ("section", 1)
        writer.break_values = (2, 3)
        writer.break_edit = (2, 4, False)

        modify_break_flow(DOC, FakeBridge(), writer)

        self.assertEqual(writer.break_numbering, ["section"])
        self.assertEqual(writer.break_asked, [(2, 3, True)])
        self.assertEqual(writer.break_applied, [(2, 4, False)])

    def test_deleting_a_break_is_forwarded(self):
        writer = FakeWriter()
        writer.stored = ("chapter", 1)
        writer.break_edit = (None, None, True)

        modify_break_flow(DOC, FakeBridge(), writer)

        self.assertEqual(writer.break_numbering, ["chapter"])
        self.assertEqual(writer.break_applied, [(None, None, True)])

    def test_a_cancelled_break_dialog_changes_nothing(self):
        writer = FakeWriter()
        writer.stored = ("chapter", 1)
        writer.break_edit = None

        modify_break_flow(DOC, FakeBridge(), writer)

        self.assertEqual(writer.break_numbering, ["chapter"])
        self.assertEqual(writer.break_applied, [])

    def test_a_plain_numbered_document_has_no_break_to_edit(self):
        writer = FakeWriter()

        with self.assertRaises(CommandError) as raised:
            modify_break_flow(DOC, FakeBridge(), writer)

        self.assertIn("纯序号", raised.exception.message)
        self.assertEqual(writer.break_numbering, [])
        self.assertEqual(writer.break_asked, [])
        self.assertEqual(writer.break_applied, [])

    def test_a_caret_without_a_chapter_heading_is_reported(self):
        writer = FakeWriter()
        writer.stored = ("section", 1)
        writer.break_values = (None, None)

        with self.assertRaises(CommandError) as raised:
            modify_break_flow(DOC, FakeBridge(), writer)

        self.assertIn("章节标题", raised.exception.message)
        self.assertEqual(writer.break_applied, [])

    def test_a_cross_reference_points_at_the_latest_numbered_equation(self):
        writer = FakeWriter(latest="ZEqnNum000002", point="caret-range")

        insert_cross_reference_flow(DOC, FakeBridge(), writer)

        self.assertEqual(writer.references, [("ZEqnNum000002", "caret-range")])

    def test_without_a_numbered_equation_the_reference_is_refused(self):
        writer = FakeWriter(latest=None)

        with self.assertRaises(CommandError) as caught:
            insert_cross_reference_flow(DOC, FakeBridge(), writer)

        self.assertIn("编号", caught.exception.message)
        self.assertEqual(writer.references, [])


class NumberingSettingsFlowTests(unittest.TestCase):
    def test_the_chosen_style_and_start_are_stored_in_the_document(self):
        writer = FakeWriter(stored=("plain", 1), asked=("chapter", 1))

        numbering_settings_flow(DOC, FakeBridge(), writer)

        self.assertEqual(writer.settings, [("chapter", 1)])

    def test_a_dismissed_dialog_changes_nothing(self):
        writer = FakeWriter(asked=None)

        numbering_settings_flow(DOC, FakeBridge(), writer)

        self.assertEqual(writer.settings, [])


class SelectionLatexTests(unittest.TestCase):
    """The flows that read an equation or LaTeX out of the selection share one
    source: the selected object's compound file through the bridge, else the
    selected text."""

    def test_a_selected_object_is_read_through_the_bridge(self):
        bridge = FakeBridge(equation_answers=["x_1"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND, text="ignored")

        self.assertEqual(selection_latex(DOC, bridge, writer), "x_1")
        self.assertEqual(bridge.equation_calls, [COMPOUND])

    def test_selected_text_is_the_latex_when_no_object_is_selected(self):
        bridge = FakeBridge()
        writer = FakeWriter(selected=None, text=" a+b ")

        self.assertEqual(selection_latex(DOC, bridge, writer), "a+b")
        self.assertEqual(bridge.equation_calls, [])

    def test_an_unsaved_document_is_asked_to_save_first(self):
        writer = FakeWriter(selected=OBJ, compound=COMPOUND, location=None)

        with self.assertRaises(CommandError) as caught:
            selection_latex(DOC, FakeBridge(), writer)

        self.assertIn("保存", caught.exception.message)

    def test_an_object_that_is_not_an_equation_is_refused(self):
        bridge = FakeBridge(equation_errors=[BridgeFailure(400, "nope")])
        writer = FakeWriter(selected=OBJ, compound=b"chart")

        with self.assertRaises(CommandError) as caught:
            selection_latex(DOC, bridge, writer)

        self.assertIn("不是 mathtype 公式", caught.exception.message)

    def test_an_empty_selection_is_refused(self):
        writer = FakeWriter(selected=None, text="  ")

        with self.assertRaises(CommandError) as caught:
            selection_latex(DOC, FakeBridge(), writer, purpose="cmd.copy_equation")

        self.assertIn("复制公式", caught.exception.message)


class ConversionFlowTests(unittest.TestCase):
    def test_copy_puts_the_selected_equation_on_the_clipboard(self):
        bridge = FakeBridge(equation_answers=["\\frac{a}{b}"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        copy_equation_flow(DOC, bridge, writer)

        self.assertEqual(bridge.clipboard_calls, ["\\frac{a}{b}"])

    def test_to_latex_replaces_the_object_with_its_source(self):
        bridge = FakeBridge(equation_answers=["x^2"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        equation_to_latex_flow(DOC, bridge, writer)

        self.assertEqual(writer.texts_replaced, [(OBJ, "x^2")])

    def test_to_equation_checks_the_latex_and_replaces_the_selection(self):
        bridge = FakeBridge(convert_answers=["a + b"])
        writer = FakeWriter(selected=None, text="a+b")

        latex_to_equation_flow(DOC, bridge, writer)

        self.assertEqual(bridge.conversions, [(b"a+b", "latex", "latex")])
        self.assertEqual(writer.selections_replaced, ["a + b"])

    def test_to_equation_keeps_the_selection_when_the_latex_does_not_parse(self):
        bridge = FakeBridge()
        bridge.conversion_error = BridgeFailure(400, "unexpected end of input")
        writer = FakeWriter(selected=None, text="a+")

        with self.assertRaises(CommandError) as caught:
            latex_to_equation_flow(DOC, bridge, writer)

        self.assertIn("LaTeX", caught.exception.message)
        self.assertEqual(writer.selections_replaced, [])

    def test_to_equation_refuses_a_selection_that_already_holds_an_equation(self):
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        with self.assertRaises(CommandError) as caught:
            latex_to_equation_flow(DOC, FakeBridge(), writer)

        self.assertIn("已经是公式", caught.exception.message)

    def test_toggle_turns_an_equation_into_latex(self):
        bridge = FakeBridge(equation_answers=["x^2"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        toggle_tex_flow(DOC, bridge, writer)

        self.assertEqual(writer.texts_replaced, [(OBJ, "x^2")])
        self.assertEqual(writer.selections_replaced, [])

    def test_toggle_turns_latex_into_an_equation(self):
        bridge = FakeBridge(convert_answers=["a + b"])
        writer = FakeWriter(selected=None, text="a+b")

        toggle_tex_flow(DOC, bridge, writer)

        self.assertEqual(writer.selections_replaced, ["a + b"])
        self.assertEqual(writer.texts_replaced, [])

    def test_toggle_refuses_an_empty_selection(self):
        with self.assertRaises(CommandError) as caught:
            toggle_tex_flow(DOC, FakeBridge(), FakeWriter(selected=None, text=""))

        self.assertIn("智能切换", caught.exception.message)

    def test_export_png_writes_the_rendered_equation_next_to_the_document(self):
        bridge = FakeBridge(equation_answers=["x^2"], png_answers=[b"PNG"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        export_png_flow(DOC, bridge, writer)

        self.assertEqual(bridge.png_calls, ["x^2"])
        self.assertEqual(writer.files, {"/tmp/doc.png": b"PNG"})
        self.assertEqual(writer.messages, ["已导出 PNG：/tmp/doc.png"])


class DocumentFlowTests(unittest.TestCase):
    def test_batch_convert_sends_a_docx_copy_opens_the_result_and_reports(self):
        bridge = FakeBridge(batch_answers=[{
            "report": {"total": 3, "succeeded": 2, "failures": [{"index": 2}]},
            "docx": base64.b64encode(b"CONVERTED").decode(),
        }])
        writer = FakeWriter()

        batch_convert_flow(DOC, bridge, writer)

        self.assertEqual(bridge.batch_calls, [(b"<docx>", "omath", "replace")])
        self.assertEqual(writer.files, {"/tmp/doc-converted.docx": b"CONVERTED"})
        self.assertEqual(writer.opened, ["/tmp/doc-converted.docx"])
        self.assertEqual(writer.messages, ["已转换 2 个公式，跳过 1 个，结果：/tmp/doc-converted.docx"])

    def test_batch_convert_without_a_converted_document_is_refused(self):
        bridge = FakeBridge(batch_answers=[{"report": {"total": 0, "succeeded": 0, "failures": []}}])

        with self.assertRaises(CommandError):
            batch_convert_flow(DOC, bridge, FakeWriter())

    def test_format_equations_sends_the_preset_and_opens_the_result(self):
        bridge = FakeBridge(format_answers=[{
            "report": {"preset": "紧凑", "total": 2, "succeeded": 1,
                       "failures": [{"index": 2, "location": "第 2 段", "error": "读不出公式"}]},
            "docx": base64.b64encode(b"FORMATTED").decode(),
            "skipped": 1,
        }])
        writer = FakeWriter()

        format_equations_flow(DOC, bridge, writer)

        self.assertEqual(bridge.format_calls, [{
            "docx": b"<docx>", "preset": "compact", "from": None,
            "only": None, "count": None, "progid": None, "parts": None,
        }])
        self.assertEqual(writer.files, {"/tmp/doc-formatted.docx": b"FORMATTED"})
        self.assertEqual(writer.opened, ["/tmp/doc-formatted.docx"])
        self.assertEqual(len(writer.messages), 1)
        self.assertIn("已格式化 1 个公式对象", writer.messages[0])
        self.assertIn("跳过 1 个没有公式流的对象", writer.messages[0])
        self.assertIn("失败 1 个", writer.messages[0])
        self.assertIn("读不出公式", writer.messages[0])

    def test_format_selected_equations_sends_parts(self):
        bridge = FakeBridge(format_answers=[{
            "report": {"preset": "紧凑", "total": 2, "succeeded": 2, "failures": []},
            "docx": base64.b64encode(b"FORMATTED").decode(),
        }])
        parts = ["word/embeddings/oleObject1.bin", "word/embeddings/oleObject2.bin"]
        writer = FakeWriter(format_choice=("selection", "preset", "compact"),
                            selected_parts=parts)

        format_equations_flow(DOC, bridge, writer)

        self.assertEqual(bridge.format_calls, [{
            "docx": b"<docx>", "preset": "compact", "from": None,
            "only": None, "count": None, "progid": None, "parts": parts,
        }])
        self.assertEqual(writer.opened, ["/tmp/doc-formatted.docx"])

    def test_format_selection_without_equations_writes_nothing(self):
        bridge = FakeBridge()
        writer = FakeWriter(format_choice=("selection", "preset", "default"),
                            selected_parts=[])

        format_equations_flow(DOC, bridge, writer)

        self.assertEqual(bridge.format_calls, [])
        self.assertEqual(writer.files, {})
        self.assertEqual(writer.messages, [
            "选区里没有公式对象，未写出文档。请先选中公式，或改用全文档。"
        ])

    def test_format_selection_reports_an_unmatched_part(self):
        bridge = FakeBridge()
        writer = FakeWriter(
            format_choice=("selection", "preset", "default"),
            selected_error=ValueError("公式对象 Obj100 在导出的 DOCX 里没有唯一对应部件。"),
        )

        with self.assertRaises(CommandError):
            format_equations_flow(DOC, bridge, writer)

        self.assertEqual(bridge.format_calls, [])
        self.assertEqual(writer.files, {})

    def test_format_selected_equations_from_clipboard_sends_no_preset(self):
        bridge = FakeBridge(format_answers=[{
            "report": {"preset": "剪贴板", "total": 2, "succeeded": 2, "failures": []},
            "docx": base64.b64encode(b"FORMATTED").decode(),
        }])
        parts = ["word/embeddings/oleObject1.bin", "word/embeddings/oleObject3.bin"]
        writer = FakeWriter(format_choice=("selection", "clipboard", "default"),
                            selected_parts=parts)

        format_equations_flow(DOC, bridge, writer)

        self.assertEqual(bridge.format_calls, [{
            "docx": b"<docx>", "preset": None, "from": "clipboard",
            "only": None, "count": None, "progid": None, "parts": parts,
        }])

    def test_format_from_new_equation_sends_no_preset(self):
        bridge = FakeBridge(format_answers=[{
            "report": {"preset": "新公式偏好", "total": 1, "succeeded": 1, "failures": []},
            "docx": base64.b64encode(b"FORMATTED").decode(),
        }])
        writer = FakeWriter(format_choice=("document", "new-equation", "default"))

        format_equations_flow(DOC, bridge, writer)

        self.assertEqual(bridge.format_calls, [{
            "docx": b"<docx>", "preset": None, "from": "new-equation",
            "only": None, "count": None, "progid": None, "parts": None,
        }])

    def test_a_cancelled_format_dialog_writes_nothing(self):
        bridge = FakeBridge()
        writer = FakeWriter(format_choice=None)

        format_equations_flow(DOC, bridge, writer)

        self.assertEqual(bridge.format_calls, [])
        self.assertEqual(writer.files, {})

    def test_format_equations_without_objects_writes_nothing(self):
        bridge = FakeBridge(format_answers=[{
            "report": {"preset": "默认", "total": 0, "succeeded": 0, "failures": []},
        }])
        writer = FakeWriter()

        format_equations_flow(DOC, bridge, writer)

        self.assertEqual(writer.files, {})
        self.assertEqual(writer.opened, [])
        self.assertEqual(writer.messages, ["文档里没有公式对象，未写出文档。"])

    def test_all_failed_objects_are_reported_without_writing(self):
        bridge = FakeBridge(format_answers=[{
            "report": {"preset": "紧凑", "total": 2, "succeeded": 0,
                       "failures": [{"index": 1, "location": "第 1 段", "error": "读不出公式"},
                                    {"index": 2, "location": "第 2 段", "error": "公式流损坏"}]},
        }])
        writer = FakeWriter()

        format_equations_flow(DOC, bridge, writer)

        self.assertEqual(writer.files, {})
        self.assertEqual(writer.opened, [])
        self.assertEqual(len(writer.messages), 1)
        self.assertIn("全部 2 个失败", writer.messages[0])
        self.assertIn("读不出公式", writer.messages[0])

    def test_every_failure_reaches_the_message(self):
        failures = [{"index": index, "location": "第 %d 段" % index, "error": "错误 %d" % index}
                    for index in range(1, 8)]
        bridge = FakeBridge(format_answers=[{
            "report": {"preset": "紧凑", "total": 7, "succeeded": 0, "failures": failures},
        }])
        writer = FakeWriter()

        format_equations_flow(DOC, bridge, writer)

        self.assertIn("错误 7", writer.messages[0])

    def test_export_html_writes_the_page_next_to_the_document(self):
        bridge = FakeBridge(html_answers=[b"<html/>"])
        writer = FakeWriter()

        export_html_flow(DOC, bridge, writer)

        self.assertEqual(bridge.html_calls, [b"<docx>"])
        self.assertEqual(writer.files, {"/tmp/doc.html": b"<html/>"})
        self.assertEqual(writer.messages, ["已导出网页：/tmp/doc.html"])

    def test_an_unsaved_document_is_asked_to_save_before_a_document_command(self):
        writer = FakeWriter()
        writer.output_path = lambda doc, suffix: None

        with self.assertRaises(CommandError) as caught:
            export_html_flow(DOC, FakeBridge(html_answers=[b"<html/>"]), writer)

        self.assertIn("保存", caught.exception.message)


class ServiceCheckFlowTests(unittest.TestCase):
    def test_a_running_bridge_is_reported(self):
        bridge = FakeBridge(health_answers=[True])
        writer = FakeWriter()

        check_service_flow(DOC, bridge, writer)

        self.assertEqual(writer.messages, ["本地转换服务已启动（http://127.0.0.1:8760）。"])

    def test_a_down_bridge_is_refused_with_a_message_naming_the_address(self):
        bridge = FakeBridge(health_answers=[False])
        writer = FakeWriter()

        with self.assertRaises(CommandError) as caught:
            check_service_flow(DOC, bridge, writer)

        self.assertIn("没有应答", caught.exception.message)
        self.assertEqual(writer.messages, [])


if __name__ == "__main__":
    unittest.main()
