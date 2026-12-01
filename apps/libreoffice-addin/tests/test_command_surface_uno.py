"""Headless UNO tests for the document glue behind the 18 commands (ADR 0007).

Display and numbered equations, heading breaks, references, numbering
settings stored in the document, selection replacement in both directions,
and the docx copy the document-level commands hand the bridge. These demand
soffice, python3-uno and a built bridge; elsewhere they skip with a reason.
"""

import unittest

from uno_harness import SofficeCase, skip_unless_uno, start_bridge


def paragraph_strings(doc):
    out, paragraphs = [], doc.getText().createEnumeration()
    while paragraphs.hasMoreElements():
        out.append(paragraphs.nextElement().getString())
    return out


def portions_of(doc, index):
    """The portions of paragraph `index` as `Type:text` strings."""
    paragraph = list(_paragraphs(doc))[index]
    portions = paragraph.createEnumeration()
    out = []
    while portions.hasMoreElements():
        portion = portions.nextElement()
        out.append(portion.TextPortionType + ":" + portion.getString())
    return out


def _paragraphs(doc):
    paragraphs = doc.getText().createEnumeration()
    while paragraphs.hasMoreElements():
        yield paragraphs.nextElement()


class DisplayAndNumberingTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()
        self.text = self.doc.getText()

    def caret_at_end(self):
        self.doc.getCurrentController().getViewCursor().gotoRange(self.text.getEnd(), False)

    def number_shown_by(self, bookmark):
        return self.writer.sequence_presentation(self.doc.Bookmarks.getByName(bookmark).getAnchor())

    def test_a_display_equation_owns_a_centred_paragraph(self):
        self.text.insertString(self.text.getEnd(), "beforeafter", False)
        caret = self.text.createTextCursorByRange(self.text.getStart())
        caret.goRight(6, False)
        self.writer.insert_display_equation(self.doc, self.bridge, "x^2", at=caret.getStart())

        self.assertEqual(paragraph_strings(self.doc), ["before", "\t", "after"])
        self.assertEqual(portions_of(self.doc, 1)[1], "Frame:")
        # The caret waits at the start of the paragraph below, where the user keeps typing.
        view = self.doc.getCurrentController().getViewCursor()
        below = list(_paragraphs(self.doc))[2]
        self.assertEqual(self.text.compareRegionStarts(view.getStart(), below.getStart()), 0)
        tab_stops = list(_paragraphs(self.doc))[1].ParaTabStops
        self.assertEqual([stop.Alignment.value for stop in tab_stops], ["CENTER", "RIGHT"])

    def test_numbered_equations_count_up_and_renumber_after_a_deletion(self):
        first, _ = self.writer.insert_numbered_equation(self.doc, self.bridge, "a", at=self.text.getEnd())
        second, _ = self.writer.insert_numbered_equation(self.doc, self.bridge, "b", at=self.text.getEnd())
        third, _ = self.writer.insert_numbered_equation(self.doc, self.bridge, "c", at=self.text.getEnd())
        self.doc.getTextFields().refresh()

        names = list(self.doc.Bookmarks.ElementNames)
        self.assertEqual(sorted(names), ["ZEqnNum000001", "ZEqnNum000002", "ZEqnNum000003"])
        self.assertEqual([self.number_shown_by(name) for name in sorted(names)], ["1", "2", "3"])

        # The user deletes the second equation's paragraph: the object, its number
        # field and the bookmark around the number go together.
        gone = self.text.createTextCursorByRange(second.getAnchor())
        gone.gotoStartOfParagraph(False)
        gone.gotoEndOfParagraph(True)
        gone.setString("")
        self.doc.getTextFields().refresh()
        self.assertNotIn("ZEqnNum000002", list(self.doc.Bookmarks.ElementNames))
        self.assertEqual(self.number_shown_by("ZEqnNum000003"), "2")

    def test_a_right_numbered_equation_has_the_number_after_the_equation(self):
        self.writer.insert_numbered_equation(self.doc, self.bridge, "a", at=self.text.getEnd(), side="right")
        self.doc.getTextFields().refresh()

        self.assertEqual(portions_of(self.doc, 0), [
            "Text:\t", "Frame:", "Text:\t(", "Bookmark:", "TextField:1", "Bookmark:", "Text:)"])

    def test_a_left_numbered_equation_has_the_number_before_the_equation(self):
        self.writer.insert_numbered_equation(self.doc, self.bridge, "a", at=self.text.getEnd(), side="left")
        self.doc.getTextFields().refresh()

        self.assertEqual(portions_of(self.doc, 0), [
            "Text:(", "Bookmark:", "TextField:1", "Bookmark:", "Text:)\t", "Frame:"])

    def test_a_heading_break_opens_a_heading_at_the_caret(self):
        self.text.insertString(self.text.getEnd(), "intro", False)
        self.caret_at_end()
        self.writer.insert_heading(self.doc, at=self.text.getEnd(), level=1)
        self.assertEqual(paragraph_strings(self.doc), ["intro", ""])
        self.assertEqual(list(_paragraphs(self.doc))[1].ParaStyleName, "Heading 1")
        self.assertEqual(list(_paragraphs(self.doc))[1].OutlineLevel, 1)

        self.caret_at_end()
        self.writer.insert_heading(self.doc, at=self.text.getEnd(), level=2)
        self.assertEqual(list(_paragraphs(self.doc))[2].ParaStyleName, "Heading 2")

    def test_a_display_equation_after_an_empty_heading_leaves_the_heading_above(self):
        self.writer.insert_heading(self.doc, at=self.text.getEnd(), level=1)
        self.caret_at_end()
        self.writer.insert_display_equation(self.doc, self.bridge, "x^2", at=self.text.getEnd())

        paragraphs = list(_paragraphs(self.doc))
        self.assertEqual([p.ParaStyleName for p in paragraphs], ["Heading 1", "Standard"])
        self.assertEqual(paragraph_strings(self.doc), ["", "\t"])

    def test_a_display_equation_keeps_the_body_style_of_the_paragraph_it_split(self):
        self.text.insertString(self.text.getEnd(), "lead", False)
        self.text.createTextCursorByRange(self.text.getStart()).ParaStyleName = "Text body"
        self.caret_at_end()
        self.writer.insert_display_equation(self.doc, self.bridge, "x^2", at=self.text.getEnd())

        paragraphs = list(_paragraphs(self.doc))
        self.assertEqual([p.ParaStyleName for p in paragraphs], ["Text body", "Text body"])

    def test_the_latest_numbered_equation_is_the_last_bookmark_in_the_document(self):
        self.assertIsNone(self.writer.latest_numbered_equation(self.doc))
        for latex in "ab":
            self.writer.insert_numbered_equation(self.doc, self.bridge, latex, at=self.text.getEnd())
        self.assertEqual(self.writer.latest_numbered_equation(self.doc), "ZEqnNum000002")

    def test_a_reference_shows_the_number_of_its_equation(self):
        _, bookmark = self.writer.insert_numbered_equation(self.doc, self.bridge, "a", at=self.text.getEnd())
        # The user moves on to the next paragraph and refers back to the equation.
        import uno

        break_ = uno.getConstantByName("com.sun.star.text.ControlCharacter.PARAGRAPH_BREAK")
        self.text.insertControlCharacter(self.text.getEnd(), break_, False)
        self.caret_at_end()
        self.writer.insert_reference(self.doc, bookmark, at=self.text.getEnd())
        self.text.insertString(self.text.getEnd(), "tail", False)

        self.assertEqual(portions_of(self.doc, 1), ["TextField:1", "Text:tail"])

    def test_numbering_settings_travel_with_the_document_and_restart_under_headings(self):
        self.assertEqual(self.writer.read_numbering_settings(self.doc), ("plain", 1))
        self.writer.write_numbering_settings(self.doc, "chapter", 1)
        self.assertEqual(self.writer.read_numbering_settings(self.doc), ("chapter", 1))

        self.writer.insert_heading(self.doc, at=self.text.getEnd(), level=1)
        _, first = self.writer.insert_numbered_equation(self.doc, self.bridge, "a", at=self.text.getEnd())
        _, second = self.writer.insert_numbered_equation(self.doc, self.bridge, "b", at=self.text.getEnd())
        self.writer.insert_heading(self.doc, at=self.text.getEnd(), level=1)
        _, third = self.writer.insert_numbered_equation(self.doc, self.bridge, "c", at=self.text.getEnd())
        self.doc.getTextFields().refresh()

        self.assertEqual([self.number_shown_by(name) for name in (first, second, third)],
                         ["1.1", "1.2", "2.1"])

    def test_a_start_value_is_applied_by_the_first_number(self):
        self.writer.write_numbering_settings(self.doc, "plain", 5)
        _, first = self.writer.insert_numbered_equation(self.doc, self.bridge, "a", at=self.text.getEnd())
        _, second = self.writer.insert_numbered_equation(self.doc, self.bridge, "b", at=self.text.getEnd())
        self.doc.getTextFields().refresh()
        self.assertEqual([self.number_shown_by(name) for name in (first, second)], ["5", "6"])


class SelectionReplacementTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()
        self.text = self.doc.getText()

    def select(self, start, end):
        cursor = self.text.createTextCursorByRange(start)
        cursor.gotoRange(end, True)
        self.doc.getCurrentController().select(cursor)

    def test_an_object_is_replaced_by_its_text_in_place(self):
        self.text.insertString(self.text.getEnd(), "before  after", False)
        words = self.text.createTextCursorByRange(self.text.getStart())
        words.goRight(7, False)
        words.goRight(2, True)
        obj = self.writer.insert_native_equation(self.doc, self.bridge, "x^2", at=words.getStart())
        self.assertEqual(self.doc.EmbeddedObjects.Count, 1)

        self.writer.replace_object_with_text(self.doc, obj, "x^2")

        self.assertEqual(self.doc.EmbeddedObjects.Count, 0)
        self.assertEqual(self.text.getString(), "before x^2 after")

    def test_selected_text_is_replaced_by_an_equation(self):
        self.text.insertString(self.text.getEnd(), "see a+b here", False)
        latex = self.text.createTextCursorByRange(self.text.getStart())
        latex.goRight(4, False)
        latex.goRight(3, True)
        self.select(latex.getStart(), latex.getEnd())

        self.writer.replace_selection_with_equation(self.doc, self.bridge, "a + b")

        self.assertEqual(self.doc.EmbeddedObjects.Count, 1)
        self.assertEqual(self.text.getString(), "see  here")
        self.assertEqual(portions_of(self.doc, 0), ["Text:see ", "Frame:", "Text: here"])

    def test_the_selected_text_is_read(self):
        self.text.insertString(self.text.getEnd(), "a+b", False)
        whole = self.text.createTextCursorByRange(self.text.getStart())
        whole.gotoEnd(True)
        self.select(whole.getStart(), whole.getEnd())
        self.assertEqual(self.writer.selected_text(self.doc), "a+b")


class DocumentLevelTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()
        self.text = self.doc.getText()

    def test_the_docx_copy_carries_the_equations_of_the_open_document(self):
        self.writer.insert_native_equation(self.doc, self.bridge, "x^2", at=self.text.getEnd())
        docx = self.writer.docx_bytes(self.doc)

        self.assertTrue(docx.startswith(b"PK"))
        answer = self.bridge.batch(docx, to="latex", mode="report")
        self.assertEqual(answer["report"]["total"], 1)

    def test_the_output_path_sits_beside_the_saved_document(self):
        path = self.soffice.directory / "docs" / "paper.odt"
        self.doc.storeAsURL(path.as_uri(), ())
        self.assertEqual(self.writer.output_path(self.doc, "-converted.docx"), str(path.with_name("paper-converted.docx")))

    def test_a_document_without_a_location_has_no_output_path(self):
        self.assertIsNone(self.writer.output_path(self.doc, ".png"))

    def test_an_unsaved_document_still_gives_a_docx_copy(self):
        # The copy is written to a temporary file from the in-memory document,
        # so the bridge can read an equation inserted since the last save.
        self.writer.insert_native_equation(self.doc, self.bridge, "y", at=self.text.getEnd())
        answer = self.bridge.batch(self.writer.docx_bytes(self.doc), to="latex", mode="report")
        self.assertEqual(answer["report"]["total"], 1)


if __name__ == "__main__":
    unittest.main()
