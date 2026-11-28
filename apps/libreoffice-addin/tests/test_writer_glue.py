"""Headless UNO tests for the writer glue: Math objects in a real Writer doc.

These demand soffice and python3-uno; elsewhere they skip with a reason
(see ci/README.md for the CI image gap). Each case drives the real UNO
interfaces the add-in uses, so protocol drift on the LibreOffice side shows
up here.
"""

import unittest

from uno_harness import SofficeCase, skip_unless_uno

# A minimal, bridge-shaped Presentation MathML document: one m: prefixed doc
# as mt-mathml writes it.
FRAC_MATHML = (
    '<m:math xmlns:m="http://www.w3.org/1998/Math/MathML" display="block">'
    "<m:mrow><m:mfrac><m:mi>a</m:mi><m:mi>b</m:mi></m:mfrac></m:mrow>"
    "</m:math>"
).encode()


class InsertTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()

    def test_mathml_becomes_a_math_object(self):
        formula = self.writer.mathml_to_formula_text(FRAC_MATHML)
        obj = self.writer.insert_math_object(self.doc, formula)

        component = obj.EmbeddedObject.Component
        self.assertTrue(
            component.supportsService("com.sun.star.formula.FormulaProperties")
        )
        self.assertIn("frac", component.Formula)
        self.assertIn("a", component.Formula)
        self.assertIn("b", component.Formula)

    def test_the_object_sits_in_the_document_text(self):
        formula = self.writer.mathml_to_formula_text(FRAC_MATHML)
        self.writer.insert_math_object(self.doc, formula)

        objects = self.doc.EmbeddedObjects
        self.assertEqual(objects.Count, 1)


class SelectionTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()
        self.obj = self.writer.insert_math_object(
            self.doc, self.writer.mathml_to_formula_text(FRAC_MATHML))

    def _select_object(self):
        cursor = self.doc.CurrentController.ViewCursor
        cursor.gotoRange(self.obj.getAnchor(), False)
        cursor.goRight(1, True)

    def test_selected_math_finds_the_object_under_the_cursor(self):
        self._select_object()
        found = self.writer.selected_math(self.doc)
        self.assertIsNotNone(found)
        self.assertEqual(
            found.EmbeddedObject.Component.Formula,
            self.obj.EmbeddedObject.Component.Formula,
        )

    def test_selected_math_answers_none_for_plain_text(self):
        self.doc.getText().insertString(
            self.doc.getText().createTextCursor(), "some words", False)
        cursor = self.doc.CurrentController.ViewCursor
        cursor.gotoStart(False)
        self.assertIsNone(self.writer.selected_math(self.doc))

    def test_a_caret_right_after_the_object_still_finds_it(self):
        # 评审发现的场景：caret 在对象右侧一格时，containment 检查不覆盖，
        # 需要向左探测一格。先在文档末尾插入正文，再把 caret 定位到对象后。
        text = self.doc.getText()
        text.insertString(text.getEnd(), "after", False)
        cursor = self.doc.CurrentController.ViewCursor
        cursor.gotoRange(self.obj.getAnchor(), False)
        cursor.goRight(1, False)
        found = self.writer.selected_math(self.doc)
        self.assertIsNotNone(found)
        self.assertEqual(
            found.EmbeddedObject.Component.Formula,
            self.obj.EmbeddedObject.Component.Formula,
        )

    def test_updating_the_object_changes_the_exported_formula(self):
        square = self.writer.mathml_to_formula_text(
            '<m:math xmlns:m="http://www.w3.org/1998/Math/MathML" '
            "display=\"block\"><m:mrow><m:msup><m:mi>x</m:mi>"
            "<m:mn>2</m:mn></m:msup></m:mrow></m:math>".encode())
        self.writer.update_object_formula(self.obj, square)

        exported = self.writer.export_object_mathml(self.obj)
        self.assertIn(b"msup", exported)


class SaveReloadTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()
        formula = self.writer.mathml_to_formula_text(FRAC_MATHML)
        self.obj = self.writer.insert_math_object(self.doc, formula)

    def test_the_equation_survives_an_odt_roundtrip(self):
        url = self.file_url("roundtrip.odt")
        self.doc.storeToURL(url, self._filter("writer8"))

        reloaded = self.desktop.loadComponentFromURL(
            url, "_blank", 0, self._hidden())
        self.addCleanup(self.quiet_close, reloaded)

        objects = reloaded.EmbeddedObjects
        self.assertEqual(objects.Count, 1)
        exported = self.writer.export_object_mathml(objects.getByIndex(0))
        self.assertIn(b"mfrac", exported)
        self.assertIn(b">a<", exported.replace(b" ", b""))
        self.assertIn(b">b<", exported.replace(b" ", b""))

    @staticmethod
    def _filter(name):
        from com.sun.star.beans import PropertyValue

        value = PropertyValue()
        value.Name = "FilterName"
        value.Value = name
        return (value,)

    @staticmethod
    def _hidden():
        from com.sun.star.beans import PropertyValue

        value = PropertyValue()
        value.Name = "Hidden"
        value.Value = True
        return (value,)


if __name__ == "__main__":
    unittest.main()
