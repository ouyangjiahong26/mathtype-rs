"""Headless test: the double-click takeover registers on a real controller and
claims a double-click whose selection spans an equation."""

import unittest

from uno_harness import SofficeCase, skip_unless_uno, start_bridge


def event(x, y, click_count):
    import uno

    ev = uno.createUnoStruct("com.sun.star.awt.MouseEvent")
    ev.X, ev.Y, ev.ClickCount, ev.Buttons = x, y, click_count, 1
    return ev


class TakeoverRegistrationTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()
        text = self.doc.getText()
        text.insertString(text.getEnd(), "head", False)
        self.obj = self.writer.insert_native_equation(self.doc, self.bridge, "x^2")
        text.insertString(text.getEnd(), "tail", False)

    def _takeover(self, edits):
        from mathtyper.takeover import Takeover

        return Takeover(
            lambda x, y: self.writer.selected_equation(self.doc, touching=False),
            lambda obj: edits.append(obj),
        )

    def test_the_handler_registers_on_the_controller(self):
        edits = []
        takeover = self._takeover(edits)
        controller = self.doc.getCurrentController()
        controller.addMouseClickHandler(takeover)
        controller.removeMouseClickHandler(takeover)

    def test_a_double_click_on_the_selected_equation_runs_the_edit(self):
        edits = []
        takeover = self._takeover(edits)
        controller = self.doc.getCurrentController()
        controller.addMouseClickHandler(takeover)
        # What the first click of a double-click does in the host: select the object.
        controller.select(self.doc.DrawPage.getByIndex(0))
        self.assertFalse(takeover.mousePressed(event(10, 20, 1)))
        self.assertTrue(takeover.mousePressed(event(10, 20, 2)), "second click is consumed")
        self.assertEqual(edits, [self.obj])
        self.assertTrue(takeover.mouseReleased(event(10, 20, 2)))
        controller.removeMouseClickHandler(takeover)

    def test_a_double_click_with_the_caret_beside_the_equation_passes_through(self):
        edits = []
        takeover = self._takeover(edits)
        controller = self.doc.getCurrentController()
        controller.addMouseClickHandler(takeover)
        # A caret in the plain text after the object (as after typing past it) does not
        # select it; a double-click there is on the text, not the equation.
        cursor = controller.ViewCursor
        cursor.gotoRange(self.doc.getText().getEnd(), False)
        self.assertIsNone(self.writer.selected_equation(self.doc, touching=False), "strict mode does not")
        self.assertFalse(takeover.mousePressed(event(10, 20, 2)))
        self.assertEqual(edits, [])
        controller.removeMouseClickHandler(takeover)


if __name__ == "__main__":
    unittest.main()
