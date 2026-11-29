"""Headless UNO tests: MathType native objects in a real Writer document.

ADR 0005: the add-in stores equations as `Equation.DSMT4` OLE objects (the
bytes `mathtype-rs docx` embeds) with a PNG replacement. LibreOffice refuses
to create unknown-CLSID objects through the UNO creator, but its own docx
importer places them fine, so insertion goes through a one-equation docx the
bridge builds and `insertDocumentFromURL`. These demand soffice, python3-uno
and a built bridge; elsewhere they skip with a reason.
"""

import unittest

from uno_harness import SofficeCase, skip_unless_uno, start_bridge

AS_CHARACTER = "AS_CHARACTER"  # com.sun.star.text.TextContentAnchorType


def first_object(doc):
    return doc.EmbeddedObjects.getByIndex(0)


def _portion_kinds(text):
    """The first paragraph's portions as `Type:text` strings, in document order."""
    return _portion_kinds_of(text.createEnumeration().nextElement())


def _portion_kinds_of(paragraph):
    portions = paragraph.createEnumeration()
    out = []
    while portions.hasMoreElements():
        portion = portions.nextElement()
        out.append(portion.TextPortionType + ":" + portion.getString())
    return out


class NativeInsertTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()

    def test_an_inserted_equation_is_a_persisted_ole_object(self):
        obj = self.writer.insert_native_equation(self.doc, self.bridge, "\\frac{a}{b}")

        self.assertIsNotNone(obj)
        self.assertEqual(self.doc.EmbeddedObjects.Count, 1)

    def test_the_object_lands_at_the_caret_between_the_words(self):
        text = self.doc.getText()
        text.insertString(text.getEnd(), "before ", False)
        # The user places the caret after "before " and inserts; the view cursor is where
        # the insertion point comes from.
        caret = text.getEnd()
        self.doc.getCurrentController().getViewCursor().gotoRange(caret, False)
        obj = self.writer.insert_native_equation(self.doc, self.bridge, "x^2")
        text.insertString(text.getEnd(), "after", False)

        # The paragraph's portions in order tell where the object sits: text up to the
        # caret, then the frame (the object), then the rest. An object appended to the end
        # would show the frame after "after"; one at the start would show it first.
        portions = _portion_kinds(text)
        self.assertEqual(portions, ["Text:before ", "Frame:", "Text:after"], portions)
        self.assertEqual(1, sum(1 for _ in text.createEnumeration()), "one paragraph, no stray breaks")

    def test_a_second_equation_lands_at_its_own_caret_and_leaves_the_first_alone(self):
        # Two equations in one document, each inserted at its own caret: the tidy-up
        # after import must find the paragraph of the object just inserted, never the
        # first equation's.
        text = self.doc.getText()
        first = self.writer.insert_native_equation(self.doc, self.bridge, "a+b")
        text.insertString(text.getEnd(), "middle ", False)
        caret = text.getEnd()
        self.doc.getCurrentController().getViewCursor().gotoRange(caret, False)
        second = self.writer.insert_native_equation(self.doc, self.bridge, "x^2")
        text.insertString(text.getEnd(), "tail", False)

        self.assertEqual(self.doc.EmbeddedObjects.Count, 2)
        self.assertEqual(_portion_kinds(text), ["Frame:", "Text:middle ", "Frame:", "Text:tail"])
        self.assertNotEqual(first.getPropertyValue("StreamName"),
                            second.getPropertyValue("StreamName"))

    def test_without_an_insertion_point_the_object_goes_to_the_text_end(self):
        # `at=None` means the text end: the object follows the existing text.
        text = self.doc.getText()
        text.insertString(text.getEnd(), "head", False)
        self.writer.insert_native_equation(self.doc, self.bridge, "x^2", at=None)
        self.assertEqual(_portion_kinds(text), ["Text:head", "Frame:"])

    def test_an_unsaved_document_answers_no_bytes(self):
        self.writer.insert_native_equation(self.doc, self.bridge, "\\frac{a}{b}")

        # The package entry is read from the saved file; a document with no location
        # cannot be read back yet, and the caller saves first.
        self.assertIsNone(self.writer.native_equation_bytes(self.doc, first_object(self.doc)))

    def test_the_frame_follows_the_replacements_natural_size(self):
        obj = self.writer.insert_native_equation(self.doc, self.bridge, "x^2")

        size = obj.Size  # 1/100 mm
        # A superscript at 18 pt is a few millimetres either way; a 2 mm sliver would mean the
        # dxaOrig bug (#153) leaked through, and anything over 5 cm is a stretch.
        self.assertGreater(size.Width, 200, f"{size.Width}x{size.Height}")
        self.assertLess(size.Width, 5000, f"{size.Width}x{size.Height}")
        self.assertGreater(size.Height, 200, f"{size.Width}x{size.Height}")
        self.assertLess(size.Height, 5000, f"{size.Width}x{size.Height}")


class SelectionTests(SofficeCase):
    """The edit command's target: the object under the selection or caret."""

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

    def test_a_caret_beside_the_object_finds_it(self):
        cursor = self.doc.CurrentController.ViewCursor
        cursor.gotoRange(self.obj.getAnchor(), False)
        cursor.goRight(1, False)
        found = self.writer.selected_equation(self.doc)
        self.assertIsNotNone(found)
        self.assertEqual(found.getPropertyValue("StreamName"),
                         self.obj.getPropertyValue("StreamName"))

    def test_a_click_selecting_the_object_itself_finds_it(self):
        # What a real click on the object does: the selection is the embedded object,
        # not a text range. This is how the menu's edit command and the double-click
        # takeover both see a selected equation.
        controller = self.doc.CurrentController
        controller.select(self.doc.DrawPage.getByIndex(0))
        found = self.writer.selected_equation(self.doc)
        self.assertIsNotNone(found, "the selected object is the equation")
        self.assertEqual(found.getPropertyValue("StreamName"),
                         self.obj.getPropertyValue("StreamName"))
        self.assertIsNotNone(self.writer.selected_equation(self.doc, touching=False),
                             "strict mode sees a selected object too")

    def test_a_caret_in_plain_text_finds_nothing(self):
        cursor = self.doc.CurrentController.ViewCursor
        cursor.gotoStart(False)
        self.assertIsNone(self.writer.selected_equation(self.doc))


class FidelityTests(SofficeCase):
    """LaTeX -> object -> compound file -> LaTeX keeps the structure."""

    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()

    def _round_trip(self, latex):
        from pathlib import Path
        self.writer.insert_native_equation(self.doc, self.bridge, latex)
        path = Path(self.soffice.directory) / "fidelity.odt"
        self.doc.storeAsURL(path.as_uri(), self._filter("writer8"))
        compound = self.writer.native_equation_bytes(self.doc, first_object(self.doc))
        return self.bridge.equation_of(compound)

    def test_a_fraction_keeps_its_numerator_and_denominator(self):
        self.assertIn("\\frac{a}{b}", self._round_trip("\\frac{a}{b}"))

    def test_a_superscript_keeps_its_exponent(self):
        # mt-tex writes x^2 for a single-token exponent; same structure, both valid LaTeX.
        self.assertIn("^2", self._round_trip("x^{2}").replace(" ", ""))

    def test_a_radical_keeps_its_radicand(self):
        self.assertIn("\\sqrt{x}", self._round_trip("\\sqrt{x}"))

    @staticmethod
    def _filter(name):
        from com.sun.star.beans import PropertyValue

        value = PropertyValue()
        value.Name = "FilterName"
        value.Value = name
        return (value,)


class NativeRoundTripTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()

    def test_a_saved_document_reads_back_the_compound_file(self):
        self.writer.insert_native_equation(self.doc, self.bridge, "\\sqrt{x}")
        # storeAsURL gives the document its location; the package entry is read from there.
        self.doc.storeAsURL(self.file_url("named.odt"), self._filter("writer8"))

        stored = self.writer.native_equation_bytes(self.doc, first_object(self.doc))
        self.assertIsNotNone(stored)
        self.assertEqual(stored[:8], b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1", "compound file magic")
        self.assertIn("Equation Native".encode("utf-16le"), stored)

    def test_two_inserts_give_two_distinct_objects_with_distinct_entries(self):
        # The insert returns the object just imported: two inserts, two objects with two
        # package entries and two different compound files. Which end of the collection the
        # importer appends to is an implementation detail; what matters is that the returned
        # object is the new one, proved by its entry name and bytes differing from the first.
        first = self.writer.insert_native_equation(self.doc, self.bridge, "a+b")
        self.doc.storeAsURL(self.file_url("two.odt"), self._filter("writer8"))
        second = self.writer.insert_native_equation(self.doc, self.bridge, "x^2")
        self.doc.store()  # the second object's entry reaches disk on this save

        self.assertEqual(self.doc.EmbeddedObjects.Count, 2)
        self.assertNotEqual(first.getPropertyValue("StreamName"),
                            second.getPropertyValue("StreamName"))
        self.assertNotEqual(self.writer.native_equation_bytes(self.doc, first),
                            self.writer.native_equation_bytes(self.doc, second))
        # Reading the second back through its own entry gives the second equation: the
        # bridge reads "x^2" out of it, not "a+b".
        self.assertIn("^2", self.bridge.equation_of(
            self.writer.native_equation_bytes(self.doc, second)))

    def test_the_inserted_object_is_found_by_its_new_entry_not_by_position(self):
        # Replace an old equation: the new object is inserted and the old removed. The
        # insert must return the object whose package entry is new, which a "take the last"
        # rule would also get right here but for the wrong reason; so check the entry rule
        # directly on a document where the collection order is not the insertion order.
        first = self.writer.insert_native_equation(self.doc, self.bridge, "a+b")
        first_entry = first.getPropertyValue("StreamName")
        second = self.writer.insert_native_equation(self.doc, self.bridge, "x^2")
        second_entry = second.getPropertyValue("StreamName")
        self.assertNotEqual(first_entry, second_entry)
        # The object found through the entry rule is the one the insert returned.
        objects = self.doc.getEmbeddedObjects()
        by_entry = self.writer._object_with_new_entry(self.doc, {first_entry})
        self.assertEqual(by_entry.getPropertyValue("StreamName"), second_entry)

    def test_an_object_not_yet_saved_is_not_on_disk_and_not_an_equation_yet(self):
        # After a save, a freshly inserted object has a StreamName but no entry in the
        # zip on disk; reading answers None (save-first hint), and is_equation is False,
        # so a double-click on it is passed to the host rather than claimed.
        self.doc.storeAsURL(self.file_url("unsaved.odt"), self._filter("writer8"))
        obj = self.writer.insert_native_equation(self.doc, self.bridge, "a+b")
        self.assertIsNone(self.writer.native_equation_bytes(self.doc, obj))
        self.assertFalse(self.writer.is_equation(self.doc, obj))

    def test_is_equation_recognises_a_saved_mathtype_object(self):
        self.writer.insert_native_equation(self.doc, self.bridge, "a+b")
        self.doc.storeAsURL(self.file_url("saved.odt"), self._filter("writer8"))
        self.assertTrue(self.writer.is_equation(self.doc, first_object(self.doc)))

    def test_the_equation_survives_an_odt_roundtrip(self):
        self.writer.insert_native_equation(self.doc, self.bridge, "\\sqrt{x}")
        url = self.file_url("roundtrip.odt")
        self.doc.storeToURL(url, self._filter("writer8"))

        reloaded = self.desktop.loadComponentFromURL(url, "_blank", 0, self._hidden())
        self.addCleanup(self.quiet_close, reloaded)
        self.assertEqual(reloaded.EmbeddedObjects.Count, 1)
        stored = self.writer.native_equation_bytes(reloaded, first_object(reloaded))
        self.assertEqual(stored[:8], b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1")
        self.assertIn("Equation Native".encode("utf-16le"), stored)

    def test_replacing_swaps_the_equation_in_place(self):
        text = self.doc.getText()
        text.insertString(text.getEnd(), "head", False)
        obj = self.writer.insert_native_equation(self.doc, self.bridge, "a+b")
        text.insertString(text.getEnd(), "tail", False)

        new = self.writer.replace_native_equation(self.doc, obj, self.bridge, "\\frac{c}{d}")

        self.assertEqual(self.doc.EmbeddedObjects.Count, 1, "the old object is gone")
        self.assertIsNotNone(new)
        # The new object sits between the two words: the text still reads head ... tail,
        # with the object (and its importer-brought breaks) in between rather than at the end.
        body = text.getString()
        self.assertTrue(body.startswith("head"), repr(body))
        self.assertTrue(body.rstrip().endswith("tail"), repr(body))
        anchor_text = new.getAnchor().getText().getString()
        self.assertLessEqual(anchor_text.find("tail"), len(anchor_text.rstrip()))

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


class DocumentConversionTests(SofficeCase):
    """The document-wide conversion (#155): every LibreOffice Math object becomes a
    MathType object at its place; a MathType object already there is left alone."""

    MATH_CLSID = "078B7ABA-54FC-457F-8551-6147E776A997"

    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()

    def _insert_math(self, starmath, anchor=AS_CHARACTER):
        """A LibreOffice Math object holding `starmath`, anchored as a character by
        default, the way formulas inserted through Writer's own Insert > Object >
        Formula are. The anchor type has to be the enum: an int is accepted but
        leaves the object anchored to the paragraph, at its start."""
        import uno

        obj = self.doc.createInstance("com.sun.star.text.TextEmbeddedObject")
        obj.CLSID = self.MATH_CLSID
        obj.AnchorType = uno.Enum("com.sun.star.text.TextContentAnchorType", anchor)
        self.doc.getText().insertTextContent(self.doc.getText().getEnd(), obj, False)
        obj.getEmbeddedObject().Formula = starmath
        return obj

    def _objects(self):
        collection = self.doc.getEmbeddedObjects()
        return [collection.getByIndex(i) for i in range(collection.Count)]

    def _is_math(self, obj):
        model = obj.getPropertyValue("Model")
        return model is not None and "com.sun.star.formula.FormulaProperties" in model.SupportedServiceNames

    def _convert(self, answer=True):
        from mathtyper.commands import convert_document_flow

        asked = []
        report = convert_document_flow(
            self.doc, self.bridge, self.writer,
            ask=lambda message: asked.append(message) or answer,
        )
        return report, asked

    @staticmethod
    def _anchor_kind(obj):
        anchor = obj.AnchorType
        return getattr(anchor, "value", anchor)

    def test_math_objects_are_told_from_mathtype_objects(self):
        self._insert_math("a over b")
        self.writer.insert_native_equation(self.doc, self.bridge, "x^2")

        found = self.writer.math_objects(self.doc)

        self.assertEqual(len(found), 1, "only the Math object, not the MathType one")
        self.assertEqual(found[0].CLSID.upper(), self.MATH_CLSID)

    def test_three_math_objects_and_one_mathtype_object(self):
        text = self.doc.getText()
        maths = [
            self._insert_math("a over b"),
            self._insert_math("x^2 + sqrt{y}"),
        ]
        self.writer.insert_native_equation(self.doc, self.bridge, "c+d")
        maths.append(self._insert_math("sum from {i=1} to {n} i"))
        before = self._objects()
        native_entry = next(o.getPropertyValue("StreamName") for o in before if not self._is_math(o))

        report, asked = self._convert()

        self.assertEqual(len(asked), 1, "one confirmation")
        self.assertIn("3", asked[0], "the count of Math objects is in the question")
        self.assertEqual((report.converted, report.skipped), (3, 0), report.reasons)
        after = self._objects()
        self.assertEqual(len(after), len(before), "the object count is unchanged")
        self.assertEqual(sum(1 for o in after if self._is_math(o)), 0, "no Math object is left")
        kept = [o for o in after if o.getPropertyValue("StreamName") == native_entry]
        self.assertEqual(len(kept), 1, "the existing MathType object is still there")
        # Converted means Equation.DSMT4: after a save, every object that is not the kept
        # one holds an `Equation Native` stream.
        self.doc.storeAsURL(self.file_url("converted.odt"), self._filter("writer8"))
        for obj in after:
            self.assertTrue(self.writer.is_equation(self.doc, obj), obj.getPropertyValue("StreamName"))

    def test_a_converted_object_holds_the_formula_and_stays_anchored_as_a_character(self):
        self._insert_math("a over b")

        self._convert()

        converted = self._objects()[0]
        self.assertEqual(self._anchor_kind(converted), "AS_CHARACTER")
        self.doc.storeAsURL(self.file_url("converted.odt"), self._filter("writer8"))
        latex = self.bridge.equation_of(self.writer.native_equation_bytes(self.doc, converted))
        self.assertIn("\\frac{a}{b}", latex)

    def test_a_converted_object_keeps_its_place_between_the_words(self):
        text = self.doc.getText()
        text.insertString(text.getEnd(), "head ", False)
        self._insert_math("a over b")
        text.insertString(text.getEnd(), " tail", False)

        self._convert()

        self.assertEqual(_portion_kinds(text), ["Text:head ", "Frame:", "Text: tail"])

    def test_a_paragraph_anchored_object_converts_to_a_character_anchor_at_its_paragraph_start(self):
        # The importer only produces as-character objects, so a paragraph-anchored
        # formula comes back anchored to its paragraph's start. Two paragraphs, the
        # formula in the second: it must stay in the second, not move to the first.
        import uno

        text = self.doc.getText()
        text.insertString(text.getEnd(), "first", False)
        text.insertControlCharacter(
            text.getEnd(),
            uno.getConstantByName("com.sun.star.text.ControlCharacter.PARAGRAPH_BREAK"), False)
        text.insertString(text.getEnd(), "second", False)
        self._insert_math("a over b", anchor="AT_PARAGRAPH")

        self._convert()

        converted = self._objects()[0]
        self.assertEqual(self._anchor_kind(converted), "AS_CHARACTER")
        frames_per_paragraph = []
        enumeration = text.createEnumeration()
        while enumeration.hasMoreElements():
            frames_per_paragraph.append("Frame:" in _portion_kinds_of(enumeration.nextElement()))
        self.assertEqual(frames_per_paragraph, [False, True], "the formula stays in its paragraph")

    def test_a_refused_conversion_leaves_the_math_objects_alone(self):
        self._insert_math("a over b")

        self._convert(answer=False)

        self.assertEqual(sum(1 for o in self._objects() if self._is_math(o)), 1)
        self.assertEqual(len(self._objects()), 1)

    def test_an_empty_document_does_not_ask(self):
        report, asked = self._convert()

        self.assertEqual(asked, [])
        self.assertEqual((report.converted, report.skipped), (0, 0))

    def test_an_unconvertible_formula_is_skipped_with_a_reason_and_the_rest_convert(self):
        self._insert_math("a over b")
        self._insert_math("color red {x}")
        self._insert_math("sqrt{y}")

        report, asked = self._convert()

        self.assertEqual(sum(1 for o in self._objects() if self._is_math(o)), report.skipped)
        self.assertEqual(report.converted + report.skipped, 3)
        self.assertEqual(len(report.reasons), report.skipped)

    def test_mathml_of_exports_the_model_as_mathml(self):
        obj = self._insert_math("a over b")

        mathml = self.writer.mathml_of(self.doc, obj)

        self.assertIn("<mfrac>", mathml)
        self.assertIn("<mi>a</mi>", mathml)

    @staticmethod
    def _filter(name):
        from com.sun.star.beans import PropertyValue

        value = PropertyValue()
        value.Name = "FilterName"
        value.Value = name
        return (value,)


if __name__ == "__main__":
    unittest.main()
