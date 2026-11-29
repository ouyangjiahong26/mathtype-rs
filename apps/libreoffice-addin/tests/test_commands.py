"""Unit tests for the insert/edit command orchestration.

The UNO document is replaced by a recording fake, so these pin the flow
logic: cancellation must not touch the document, a non-equation selection
must fail with a usable message, an unsaved document is saved before its
object can be read, and the formula must flow bridge -> document in both
directions. Real UNO behaviour is covered in test_native_equation.py.
"""

import unittest

from mathtyper.bridge import BridgeFailure, BridgeUnreachable
from mathtyper.commands import (
    CommandError,
    NumberedEquation,
    convert_document_flow,
    edit_flow,
    insert_flow,
    insert_reference_flow,
)


class FakeBridge:
    """Scripted bridge: answers in order, plus a call log."""

    def __init__(self, compose_answers=None, equation_answers=None, snippets=None,
                 equation_errors=None, mathml_answers=None, mathml_errors=None):
        self.compose_answers = list(compose_answers or [])
        self.equation_answers = list(equation_answers or [])
        self.equation_errors = list(equation_errors or [])
        self.mathml_answers = list(mathml_answers or [])
        self.mathml_errors = dict(mathml_errors or {})
        self.snippets = list(snippets or [])
        self.compose_calls = []
        self.equation_calls = []
        self.mathml_calls = []
        self.snippet_calls = []

    def compose(self, seed):
        self.compose_calls.append(seed)
        return self.compose_answers.pop(0)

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

    def snippet(self, latex):
        self.snippet_calls.append(latex)
        return self.snippets.pop(0) if self.snippets else (b"<docx:" + latex.encode() + b">")


class FakeWriter:
    """Scripted document port with a call log."""

    def __init__(self, selected=None, compound=None, location="file:///tmp/doc.odt",
                 point="cursor", maths=(), mathmls=None):
        self.selected = selected
        self.compound = compound
        self.location = location
        self.point = point
        self.inserted = []
        self.numbered = []
        self.settings = []
        self.replaced = []
        self.reads = []
        self.references = []
        self.maths = list(maths)
        self.mathmls = dict(mathmls or {})
        self.mathml_reads = []

    def selected_equation(self, doc):
        return self.selected

    def insertion_point(self, doc):
        return self.point

    def native_equation_bytes(self, doc, obj):
        self.reads.append(obj)
        if not self.location:
            return None
        return self.compound

    def insert_native_equation(self, doc, bridge, latex, at=None):
        self.inserted.append((latex, at))
        return ("new-object", latex)

    def write_numbering_settings(self, doc, style, start):
        self.settings.append((style, start))

    def insert_numbered_equation(self, doc, bridge, latex, at=None):
        self.numbered.append((latex, at))
        return ("new-object", "ZEqnNum000001")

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


class InsertFlowTests(unittest.TestCase):
    def test_a_saved_session_inserts_the_equation_at_the_caret(self):
        bridge = FakeBridge(compose_answers=["x^2"])
        writer = FakeWriter(point="caret-range")

        insert_flow(DOC, bridge, writer)

        self.assertEqual(bridge.compose_calls, [""])
        self.assertEqual(writer.inserted, [("x^2", "caret-range")], "lands where the user is typing")

    def test_a_cancelled_session_inserts_nothing(self):
        bridge = FakeBridge(compose_answers=[None])
        writer = FakeWriter()

        insert_flow(DOC, bridge, writer)

        self.assertEqual(bridge.snippet_calls, [])
        self.assertEqual(writer.inserted, [])

    def test_an_unreachable_bridge_propagates(self):
        class DeadBridge:
            def compose(self, seed):
                raise BridgeUnreachable("本地转换服务未能启动")

        writer = FakeWriter()
        with self.assertRaises(BridgeUnreachable):
            insert_flow(DOC, DeadBridge(), writer)
        self.assertEqual(writer.inserted, [])

    def test_a_numbered_insert_places_a_numbered_equation_instead(self):
        bridge = FakeBridge(compose_answers=["x^2"])
        writer = FakeWriter(point="caret-range")

        insert_flow(DOC, bridge, writer, numbered=True)

        self.assertEqual(writer.inserted, [])
        self.assertEqual(writer.numbered, [("x^2", "caret-range")])

    def test_the_dialog_settings_are_stored_before_the_equation_is_inserted(self):
        bridge = FakeBridge(compose_answers=["x^2"])
        writer = FakeWriter(point="caret-range")

        insert_flow(DOC, bridge, writer, numbered=True, settings=("chapter", 1))

        self.assertEqual(writer.settings, [("chapter", 1)])
        self.assertEqual(writer.numbered, [("x^2", "caret-range")])

    def test_a_cancelled_session_stores_no_settings(self):
        bridge = FakeBridge(compose_answers=[None])
        writer = FakeWriter()

        insert_flow(DOC, bridge, writer, numbered=True, settings=("chapter", 1))

        self.assertEqual(writer.settings, [], "the document is untouched when the editor is cancelled")
        self.assertEqual(writer.numbered, [])

    def test_settings_are_not_touched_when_the_dialog_gives_none(self):
        bridge = FakeBridge(compose_answers=["x^2"])
        writer = FakeWriter()

        insert_flow(DOC, bridge, writer)

        self.assertEqual(writer.settings, [])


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
        bridge = FakeBridge(
            compose_answers=["x_1"],
            equation_answers=["<mml-old/>"],
        )
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        edit_flow(DOC, bridge, writer)

        self.assertEqual(writer.reads, [OBJ])
        self.assertEqual(bridge.equation_calls, [COMPOUND])
        self.assertEqual(bridge.compose_calls, ["<mml-old/>"])
        self.assertEqual(writer.replaced, [(OBJ, "x_1")])
        self.assertEqual(writer.inserted, [])

    def test_a_cancelled_session_leaves_the_object_untouched(self):
        bridge = FakeBridge(compose_answers=[None], equation_answers=["<mml-old/>"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND)

        edit_flow(DOC, bridge, writer)

        self.assertEqual(writer.replaced, [])

    def test_an_unsaved_document_is_saved_before_its_object_is_read(self):
        bridge = FakeBridge(compose_answers=[None], equation_answers=["old"])
        writer = FakeWriter(selected=OBJ, compound=COMPOUND, location=None)

        with self.assertRaises(CommandError) as caught:
            edit_flow(DOC, bridge, writer)

        self.assertIn("保存", caught.exception.message)
        self.assertEqual(writer.replaced, [])

    def test_an_object_that_is_not_an_equation_gets_a_clear_message(self):
        bridge = FakeBridge(equation_errors=[BridgeFailure(400, "not a compound file")])
        writer = FakeWriter(selected=OBJ, compound=b"not-an-equation")

        with self.assertRaises(CommandError) as caught:
            edit_flow(DOC, bridge, writer)

        self.assertIn("不是 mathtype 公式", caught.exception.message)
        self.assertEqual(writer.replaced, [])

    def test_a_wrong_selection_fails_with_a_usable_message(self):
        bridge = FakeBridge()
        writer = FakeWriter(selected=None)

        with self.assertRaises(CommandError) as caught:
            edit_flow(DOC, bridge, writer)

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


if __name__ == "__main__":
    unittest.main()
