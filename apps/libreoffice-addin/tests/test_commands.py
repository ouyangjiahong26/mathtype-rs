"""Unit tests for the insert/edit command orchestration.

The UNO document is replaced by a recording fake, so these pin the flow
logic: cancellation must not touch the document, a non-equation selection
must fail with a usable message, an unsaved document is saved before its
object can be read, and the formula must flow bridge -> document in both
directions. Real UNO behaviour is covered in test_native_equation.py.
"""

import unittest

from mathtyper.bridge import BridgeFailure, BridgeUnreachable
from mathtyper.commands import CommandError, edit_flow, insert_flow


class FakeBridge:
    """Scripted bridge: answers in order, plus a call log."""

    def __init__(self, compose_answers=None, equation_answers=None, snippets=None,
                 equation_errors=None):
        self.compose_answers = list(compose_answers or [])
        self.equation_answers = list(equation_answers or [])
        self.equation_errors = list(equation_errors or [])
        self.snippets = list(snippets or [])
        self.compose_calls = []
        self.equation_calls = []
        self.snippet_calls = []

    def compose(self, seed):
        self.compose_calls.append(seed)
        return self.compose_answers.pop(0)

    def equation_of(self, compound_file):
        self.equation_calls.append(compound_file)
        if self.equation_errors:
            raise self.equation_errors.pop(0)
        return self.equation_answers.pop(0)

    def snippet(self, latex):
        self.snippet_calls.append(latex)
        return self.snippets.pop(0) if self.snippets else (b"<docx:" + latex.encode() + b">")


class FakeWriter:
    """Scripted document port with a call log."""

    def __init__(self, selected=None, compound=None, location="file:///tmp/doc.odt",
                 point="cursor"):
        self.selected = selected
        self.compound = compound
        self.location = location
        self.point = point
        self.inserted = []
        self.replaced = []
        self.reads = []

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

    def replace_native_equation(self, doc, obj, bridge, latex):
        self.replaced.append((obj, latex))
        return ("new-object", latex)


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


if __name__ == "__main__":
    unittest.main()
