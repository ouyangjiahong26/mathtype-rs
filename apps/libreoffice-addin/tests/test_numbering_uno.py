"""Headless UNO tests: numbered equations and references (ADR 0006).

The add-in numbers display equations with Writer's own number range field
(`MTEqn`) and a `ZEqnNum` bookmark around it; a reference is a GetReference
field to that bookmark. These demand soffice, python3-uno and a built bridge;
elsewhere they skip with a reason.
"""

import unittest

from uno_harness import SofficeCase, skip_unless_uno, start_bridge


def text_of(doc):
    return doc.getText()


def numbered_fields(doc):
    """The MTEqn number range fields in document order (the text field
    enumeration is not in document order, so the paragraphs are walked)."""
    out, paragraphs = [], doc.getText().createEnumeration()
    while paragraphs.hasMoreElements():
        portions = paragraphs.nextElement().createEnumeration()
        while portions.hasMoreElements():
            portion = portions.nextElement()
            if portion.TextPortionType != "TextField":
                continue
            field = portion.TextField
            if field.supportsService("com.sun.star.text.TextField.SetExpression") \
                    and field.VariableName == "MTEqn":
                out.append(field)
    return out


class NumberOrderTests(unittest.TestCase):
    """The reference list is sorted by number; chapter and section numbers are
    multi-part, and must sort numerically, not as text."""

    def test_multi_part_numbers_sort_by_their_integer_parts(self):
        from mathtyper import numbering

        numbers = ["1.10", "2.1", "1.2", "10.1.1", "1", "2.1.1"]
        self.assertEqual(sorted(numbers, key=numbering.numeric_key),
                         ["1", "1.2", "1.10", "2.1", "2.1.1", "10.1.1"])


def _paragraphs(text):
    out, enumeration = [], text.createEnumeration()
    while enumeration.hasMoreElements():
        out.append(enumeration.nextElement())
    return out


class NumberedEquationTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()

    def test_three_numbered_equations_count_1_2_3(self):
        for latex in ("x^2", "y^2", "z^2"):
            self.writer.insert_numbered_equation(self.doc, self.bridge, latex)

        self.assertEqual([f.getPresentation(False) for f in numbered_fields(self.doc)], ["1", "2", "3"])

    def test_each_numbered_equation_owns_one_paragraph(self):
        text = self.doc.getText()
        text.insertString(text.getEnd(), "Intro.", False)
        self.writer.insert_numbered_equation(self.doc, self.bridge, "x^2")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "y^2")

        paragraphs = _paragraphs(text)
        self.assertEqual(len(paragraphs), 3, "no empty paragraph is left in front or between")
        self.assertEqual(paragraphs[0].getString(), "Intro.")
        self.assertEqual(paragraphs[1].getString(), "\t\t(1)")
        self.assertEqual(paragraphs[2].getString(), "\t\t(2)")

    def test_the_display_paragraph_has_centre_and_right_tab_stops(self):
        """One tab takes the equation to the text area's centre, the next takes
        the number to its right edge: the paragraph carries exactly those two
        tab stops and reads tab, object, tab, number."""
        self.writer.insert_numbered_equation(self.doc, self.bridge, "x^2")

        paragraph = _paragraphs(self.doc.getText())[0]
        cursor = self.doc.getText().createTextCursorByRange(paragraph.getStart())
        page = self.doc.StyleFamilies.getByName("PageStyles").getByName(cursor.PageStyleName)
        width = page.Width - page.LeftMargin - page.RightMargin
        # The positions are written as integers in 1/100 mm; the right one reads
        # back rounded to the page's own unit, so compare within that unit.
        tabs = sorted((tab.Position, tab.Alignment.value) for tab in cursor.ParaTabStops)
        self.assertEqual([alignment for _, alignment in tabs], ["CENTER", "RIGHT"])
        self.assertEqual(tabs[0][0], width // 2)
        self.assertAlmostEqual(tabs[1][0], width, delta=1)
        portions = []
        enumeration = paragraph.createEnumeration()
        while enumeration.hasMoreElements():
            portions.append(enumeration.nextElement().TextPortionType)
        self.assertEqual(portions[0], "Text")
        self.assertIn("Frame", portions)
        self.assertEqual(paragraph.getString(), "\t\t(1)")

    def test_a_numbered_equation_in_an_empty_document_leaves_no_empty_paragraph(self):
        self.writer.insert_numbered_equation(self.doc, self.bridge, "x^2")

        paragraphs = _paragraphs(self.doc.getText())
        self.assertEqual([p.getString() for p in paragraphs], ["\t\t(1)"])

    def test_removing_the_second_renumbers_the_third_on_update(self):
        self.writer.insert_numbered_equation(self.doc, self.bridge, "x^2")
        second = self.writer.insert_numbered_equation(self.doc, self.bridge, "y^2")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "z^2")

        # The user deletes the equation's paragraph (object, number and bookmark
        # together) and updates the fields.
        text = self.doc.getText()
        paragraph = text.createTextCursorByRange(self.doc.Bookmarks.getByName(second[1]).getAnchor())
        paragraph.gotoStartOfParagraph(False)
        paragraph.gotoNextParagraph(True)  # over the paragraph break: the paragraph goes, not just its text
        paragraph.setString("")
        self.doc.getTextFields().refresh()

        self.assertEqual([f.getPresentation(False) for f in numbered_fields(self.doc)], ["1", "2"])

    def test_the_equation_carries_a_ZEqnNum_bookmark_around_its_number(self):
        _, bookmark = self.writer.insert_numbered_equation(self.doc, self.bridge, "x^2")

        self.assertTrue(self.doc.Bookmarks.hasByName(bookmark))
        self.assertTrue(bookmark.startswith("ZEqnNum"))

    def test_a_reference_to_the_third_equation_points_at_its_bookmark(self):
        self.writer.insert_numbered_equation(self.doc, self.bridge, "x^2")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "y^2")
        _, third = self.writer.insert_numbered_equation(self.doc, self.bridge, "z^2")

        self.writer.insert_reference(self.doc, third)
        self.doc.getTextFields().refresh()

        refs = [f for f in self.doc.getTextFields().createEnumeration()
                if f.supportsService("com.sun.star.text.TextField.GetReference")]
        self.assertEqual(len(refs), 1)
        self.assertEqual(refs[0].SourceName, third)
        self.assertEqual(refs[0].getPresentation(False), "3")

    def test_numbered_equations_are_listed_by_number_with_latex(self):
        self.writer.insert_numbered_equation(self.doc, self.bridge, "x^2")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "\\frac{a}{b}")
        # The LaTeX preview reads the compound file from the saved package, so the
        # document needs a location on disk.
        self.doc.storeAsURL(self.file_url("preview.odt"), self._filter("writer8"))

        listed = self.writer.numbered_equations(self.doc, self.bridge)

        self.assertEqual([(e.number, e.latex) for e in listed],
                         [("1", "x^2"), ("2", "\\frac{a}{b}")])
        self.assertEqual([e.bookmark[:7] for e in listed], ["ZEqnNum"] * 2)


    def _heading(self, title, style):
        text = self.doc.getText()
        cursor = text.createTextCursorByRange(text.getEnd())
        text.insertControlCharacter(cursor, 0, False)
        cursor.ParaStyleName = style
        text.insertString(cursor, title, False)
        text.insertControlCharacter(cursor, 0, False)
        cursor.ParaStyleName = "Standard"

    def test_the_chapter_style_numbers_by_chapter_and_restarts_under_each_heading_1(self):
        from mathtyper import numbering

        numbering.write_settings(self.doc, numbering.CHAPTER, 1)
        self._heading("Chapter 1", "Heading 1")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "a")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "b")
        self._heading("Chapter 2", "Heading 1")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "c")

        self.assertEqual([f.getPresentation(False) for f in numbered_fields(self.doc)], ["1.1", "1.2", "2.1"])

    def test_the_chapter_style_turns_level_1_chapter_numbering_on(self):
        from mathtyper import numbering

        numbering.write_settings(self.doc, numbering.CHAPTER, 1)
        self.writer.insert_numbered_equation(self.doc, self.bridge, "a")

        rule = dict((p.Name, p.Value) for p in self.doc.ChapterNumberingRules.getByIndex(0))
        self.assertEqual(rule["NumberingType"], 4, "ARABIC")
        self.assertEqual(rule["HeadingStyleName"], "Heading 1", "the level's style is left alone")

    def test_the_section_style_numbers_by_chapter_and_section_and_restarts_under_each_heading_2(self):
        from mathtyper import numbering

        numbering.write_settings(self.doc, numbering.SECTION, 1)
        self._heading("Chapter 1", "Heading 1")
        self._heading("Section 1", "Heading 2")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "a")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "b")
        self._heading("Section 2", "Heading 2")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "c")
        self._heading("Chapter 2", "Heading 1")
        self._heading("Section 1", "Heading 2")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "d")

        self.assertEqual([f.getPresentation(False) for f in numbered_fields(self.doc)],
                         ["1.1.1", "1.1.2", "1.2.1", "2.1.1"])

    def test_a_start_value_applies_to_the_first_equation(self):
        from mathtyper import numbering

        numbering.write_settings(self.doc, numbering.PLAIN, 5)
        self.writer.insert_numbered_equation(self.doc, self.bridge, "a")
        self.writer.insert_numbered_equation(self.doc, self.bridge, "b")

        self.assertEqual([f.getPresentation(False) for f in numbered_fields(self.doc)], ["5", "6"])

    def test_settings_survive_saving_and_reopening(self):
        from mathtyper import numbering

        numbering.write_settings(self.doc, numbering.SECTION, 3)
        self.doc.storeAsURL(self.file_url("settings.odt"), self._filter("writer8"))
        reloaded = self.desktop.loadComponentFromURL(
            self.doc.getLocation(), "_blank", 0, self._hidden())
        self.addCleanup(self.quiet_close, reloaded)

        self.assertEqual(numbering.read_settings(reloaded), (numbering.SECTION, 3))

    def test_an_untouched_document_reads_as_plain_starting_at_1(self):
        from mathtyper import numbering

        self.assertEqual(numbering.read_settings(self.doc), (numbering.PLAIN, 1))

    @staticmethod
    def _hidden():
        from com.sun.star.beans import PropertyValue

        value = PropertyValue()
        value.Name = "Hidden"
        value.Value = True
        return (value,)

    @staticmethod
    def _filter(name):
        from com.sun.star.beans import PropertyValue

        value = PropertyValue()
        value.Name = "FilterName"
        value.Value = name
        return (value,)


if __name__ == "__main__":
    unittest.main()
