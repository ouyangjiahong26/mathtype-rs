"""Unit tests for the insert/edit command orchestration.

The UNO document is replaced by a recording fake, so these pin the flow
logic: cancellation must not touch the document, a non-equation selection
must fail with a usable message, and the formula must flow bridge -> document
in both directions. Real UNO behaviour is covered in test_writer_glue.py.
"""

import unittest

from mathtyper.bridge import BridgeUnreachable
from mathtyper.commands import CommandError, edit_flow, insert_flow


class FakeBridge:
    """Scripted bridge: seeds -> answers, plus a call log."""

    def __init__(self, compose_answers=None, convert_answers=None):
        self.compose_answers = list(compose_answers or [])
        self.convert_answers = list(convert_answers or [])
        self.compose_calls = []
        self.convert_calls = []

    def compose(self, seed):
        self.compose_calls.append(seed)
        return self.compose_answers.pop(0)

    def convert(self, body, from_format, to_format):
        self.convert_calls.append((body, from_format, to_format))
        return self.convert_answers.pop(0)


class FakeWriter:
    """Scripted document port with a call log."""

    def __init__(self, selected=None, formula_text="<formula>"):
        self.selected = selected
        self.formula_text = formula_text
        self.exported = []
        self.inserted = []
        self.updated = []

    def mathml_to_formula_text(self, mathml):
        return self.formula_text

    def insert_math_object(self, doc, formula_text):
        self.inserted.append(formula_text)

    def selected_math(self, doc):
        return self.selected

    def export_object_mathml(self, obj):
        self.exported.append(obj)
        return "<mml-from-object/>".encode()

    def update_object_formula(self, obj, formula_text):
        self.updated.append(formula_text)


DOC = object()


class InsertFlowTests(unittest.TestCase):
    def test_saved_session_inserts_the_formula(self):
        bridge = FakeBridge(
            compose_answers=["x^2"],
            convert_answers=["<mml/>"],
        )
        writer = FakeWriter(formula_text="{x^2}")

        insert_flow(DOC, bridge, writer)

        self.assertEqual(bridge.compose_calls, [""])
        self.assertEqual(bridge.convert_calls, [(b"x^2", "latex", "mathml")])
        self.assertEqual(writer.inserted, ["{x^2}"])
        self.assertEqual(writer.updated, [])

    def test_cancelled_session_inserts_nothing(self):
        bridge = FakeBridge(compose_answers=[None])
        writer = FakeWriter()

        insert_flow(DOC, bridge, writer)

        self.assertEqual(bridge.convert_calls, [])
        self.assertEqual(writer.inserted, [])

    def test_bridge_unreachable_propagates(self):
        class DeadBridge:
            def compose(self, seed):
                raise BridgeUnreachable("无法连接本地转换服务")

        writer = FakeWriter()
        with self.assertRaises(BridgeUnreachable):
            insert_flow(DOC, DeadBridge(), writer)
        self.assertEqual(writer.inserted, [])


class EditFlowTests(unittest.TestCase):
    def test_saved_session_updates_the_object(self):
        obj = object()
        bridge = FakeBridge(
            compose_answers=["x_1"],
            convert_answers=["<mml-old/>", "<mml-new/>"],
        )
        writer = FakeWriter(selected=obj, formula_text="{new}")

        edit_flow(DOC, bridge, writer)

        self.assertEqual(writer.exported, [obj])
        self.assertEqual(bridge.convert_calls[0], (b"<mml-from-object/>", "mathml", "latex"))
        self.assertEqual(bridge.compose_calls, ["<mml-old/>"])
        self.assertEqual(writer.updated, ["{new}"])
        self.assertEqual(writer.inserted, [])

    def test_cancelled_session_leaves_the_object_untouched(self):
        obj = object()
        bridge = FakeBridge(
            compose_answers=[None],
            convert_answers=["<mml-old/>"],
        )
        writer = FakeWriter(selected=obj)

        edit_flow(DOC, bridge, writer)

        self.assertEqual(writer.updated, [])

    def test_wrong_selection_fails_with_a_usable_message(self):
        bridge = FakeBridge()
        writer = FakeWriter(selected=None)

        with self.assertRaises(CommandError) as caught:
            edit_flow(DOC, bridge, writer)

        self.assertIn("公式", caught.exception.message)
        self.assertEqual(bridge.convert_calls, [])


if __name__ == "__main__":
    unittest.main()
