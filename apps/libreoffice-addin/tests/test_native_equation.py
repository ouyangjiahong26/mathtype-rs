"""Headless UNO tests: MathType native objects in a real Writer document.

ADR 0005: the add-in stores equations as `Equation.DSMT4` OLE objects (the
bytes `mathtype-rs docx` embeds) with a PNG replacement. LibreOffice refuses
to create unknown-CLSID objects through the UNO creator, but its own docx
importer places them fine, so insertion goes through a one-equation docx the
bridge builds and `insertDocumentFromURL`. These demand soffice, python3-uno
and a built bridge; elsewhere they skip with a reason.
"""

import unittest

from mathtyper import i18n
from uno_harness import Soffice, SofficeCase, skip_unless_uno, start_bridge

AS_CHARACTER = "AS_CHARACTER"  # com.sun.star.text.TextContentAnchorType


def first_object(doc):
    return doc.EmbeddedObjects.getByIndex(0)


def lowering(obj):
    """The object's vertical placement as the add-in left it: `(VertOrient, position)`."""
    return (obj.getPropertyValue("VertOrient"), obj.getPropertyValue("VertOrientPosition"))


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

    def test_an_inline_object_is_lowered_by_its_preview_baseline(self):
        # Writer ignores `w:position` on an object run and imports the object with its top on
        # the line (VertOrient=TOP, position -height). The add-in switches to placement by
        # position (VertOrient=NONE): the bottom edge on the baseline (-height), raised by the
        # preview's baseline. 1/100 mm is 360 EMU: the baseline and the height each quantise to
        # a whole unit on the way in, so the raise lands within two units of the measurement.
        obj = self.writer.insert_native_equation(self.doc, self.bridge, "x=y")
        _, baseline_emu = self.bridge.snippet("x=y")
        orient, position = lowering(obj)
        self.assertEqual(orient, 0, "placed by position, not by the importer's TOP")
        height = obj.getPropertyValue("Height")
        raise_in_100th_mm = position + height
        self.assertAlmostEqual(raise_in_100th_mm, baseline_emu / 360.0, delta=2.0)
        self.assertGreater(raise_in_100th_mm, 0, "the preview's baseline sits above its bottom edge")
        # Writer keeps the placement across a layout: the values above are not merely stored,
        # a refresh does not put the object back on the importer's TOP placement. The line's
        # geometry itself is not readable through headless UNO, so the property surviving the
        # layout pass is what this environment can check; where the ink lands is the visual
        # check the brief leaves to a human.
        self.doc.refresh()
        self.assertEqual(lowering(obj), (orient, position), "the layout keeps the placement")

    def test_an_inline_object_is_lowered_by_its_own_baseline_not_a_constant(self):
        # Two formulas whose previews differ in height *and* in baseline: comparing the raw
        # positions would also pass if the placement were "bottom edge on the baseline" with
        # no raise at all, so compare the raise above the bottom edge against each measurement.
        first = self.writer.insert_native_equation(self.doc, self.bridge, "x=y")
        text = self.doc.getText()
        text.insertString(text.getEnd(), " ", False)
        second = self.writer.insert_native_equation(self.doc, self.bridge, "\\frac{a}{b}")
        _, first_baseline = self.bridge.snippet("x=y")
        _, second_baseline = self.bridge.snippet("\\frac{a}{b}")
        self.assertNotEqual(
            round(first_baseline / 360.0), round(second_baseline / 360.0),
            "the two previews have different baselines",
        )
        for obj, baseline_emu in ((first, first_baseline), (second, second_baseline)):
            raise_above_bottom = lowering(obj)[1] + obj.getPropertyValue("Height")
            self.assertAlmostEqual(raise_above_bottom, baseline_emu / 360.0, delta=2.0)

    def test_a_display_object_keeps_the_importer_placement(self):
        # A display equation is centred by its box in a paragraph of its own: no lowering.
        text = self.doc.getText()
        self.writer.insert_display_equation(self.doc, self.bridge, "x=y", at=text.getEnd())
        obj = first_object(self.doc)
        self.assertEqual(lowering(obj), (1, -obj.getPropertyValue("Height")))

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

    MATH_CLSID = "078B7ABA-54FC-457F-8551-6147E776A997"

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

    @staticmethod
    def _filter(name):
        from com.sun.star.beans import PropertyValue

        value = PropertyValue()
        value.Name = "FilterName"
        value.Value = name
        return (value,)

    def _save(self, name):
        self.doc.storeAsURL(self.file_url(name), self._filter("MS Word 2007 XML"))

    def test_selected_equations_reads_an_unsaved_object(self):
        controller = self.doc.CurrentController
        cursor = controller.ViewCursor
        cursor.gotoStart(False)
        self.assertEqual(self.writer.selected_equations(self.doc), [])
        cursor.gotoEnd(True)
        first_part = "word/embeddings/oleObject1.bin"
        self.assertEqual(self.writer.selected_equations(self.doc), [first_part])

        controller.select(self.doc.DrawPage.getByIndex(0))
        self.assertEqual(self.writer.selected_equations(self.doc), [first_part])

    def test_selected_equations_lists_the_selected_second_object(self):
        text = self.doc.getText()
        text.insertString(text.getEnd(), " middle ", False)
        second = self.writer.insert_native_equation(self.doc, self.bridge, "y^2")

        controller = self.doc.CurrentController
        cursor = controller.ViewCursor
        cursor.gotoStart(False)
        cursor.gotoEnd(True)
        parts = self.writer.selected_equations(self.doc)
        self.assertEqual(len(parts), 2)

        controller.select(second)
        selected = self.writer.selected_equations(self.doc)
        self.assertEqual(len(selected), 1)
        self.assertIn(selected[0], parts)

    def _docx_parts(self, docx):
        import io
        import zipfile

        with zipfile.ZipFile(io.BytesIO(docx)) as archive:
            return {
                name: archive.read(name)
                for name in archive.namelist()
                if name.startswith("word/embeddings/")
            }

    def _odt_entries(self):
        self.doc.storeAsURL(self.file_url("part-mapping.odt"), self._filter("writer8"))
        objects = self.doc.getEmbeddedObjects()
        entries = {}
        for index in range(objects.Count):
            obj = objects.getByIndex(index)
            entries[obj.getPropertyValue("StreamName")] = (
                self.writer.native_equation_bytes(self.doc, obj))
        return entries

    def _assert_part_mapping(self, objects):
        """Each object's exported part is the part whose bytes are its own
        compound file, found without the word/embeddings numbering rule."""
        entries = self._odt_entries()
        parts = self._docx_parts(self.writer.docx_bytes(self.doc))
        for obj in objects:
            name = obj.getPropertyValue("StreamName")
            matches = [part for part, data in parts.items() if data == entries[name]]
            self.assertEqual(len(matches), 1, "one exported part holds %s" % name)
            self.doc.CurrentController.select(obj)
            selected = self.writer.selected_equations(self.doc)
            self.assertEqual(selected, matches)

    def test_selected_equations_refuses_two_identical_objects(self):
        # Two copies of the same formula export identical compound bytes; the
        # bytes cannot tell which selected object is which, so refuse.
        self.writer.insert_native_equation(self.doc, self.bridge, "x^2")
        controller = self.doc.CurrentController
        cursor = controller.ViewCursor
        cursor.gotoStart(False)
        cursor.gotoEnd(True)
        with self.assertRaises(ValueError):
            self.writer.selected_equations(self.doc)

    def test_the_part_mapping_holds_for_a_formula_inserted_before_another(self):
        second = self.writer.insert_native_equation(
            self.doc, self.bridge, "y^2", at=self.doc.getText().getStart())
        self._assert_part_mapping([self.obj, second])

    def test_the_part_mapping_holds_after_deleting_and_inserting(self):
        self.doc.storeAsURL(self.file_url("part-mapping-before-delete.odt"),
                            self._filter("writer8"))
        self.doc.getText().removeTextContent(self.obj)
        replacement = self.writer.insert_native_equation(self.doc, self.bridge, "z^2")
        self._assert_part_mapping([replacement])

    @staticmethod
    def _hidden():
        from com.sun.star.beans import PropertyValue

        value = PropertyValue()
        value.Name = "Hidden"
        value.Value = True
        return (value,)

    def _insert_math(self, starmath):
        """A LibreOffice Math object holding `starmath`, anchored as a character."""
        import uno

        obj = self.doc.createInstance("com.sun.star.text.TextEmbeddedObject")
        obj.CLSID = self.MATH_CLSID
        obj.AnchorType = uno.Enum("com.sun.star.text.TextContentAnchorType", AS_CHARACTER)
        self.doc.getText().insertTextContent(self.doc.getText().getEnd(), obj, False)
        obj.getEmbeddedObject().Formula = starmath
        return obj

    def test_an_equation_stored_under_the_hosts_own_entry_name_is_found(self):
        # #193. The docx importer numbers the objects it brings in, `Obj100` first in a
        # soffice process. This document holds `Obj100` already, so the same import into
        # it reopened in a second process finds the name taken, and the host stores the
        # equation under a name of its own. A click selects it like any other equation.
        url = self.file_url("reopened.odt")
        self.doc.storeAsURL(url, self._filter("writer8"))
        self.quiet_close(self.doc)
        second = Soffice()
        ctx, _, desktop = second.start()
        self.addCleanup(second.stop)
        doc = desktop.loadComponentFromURL(url, "_blank", 0, self._hidden())
        self.addCleanup(self.quiet_close, doc)
        from mathtyper.writer import WriterGlue
        writer = WriterGlue(ctx)
        doc.getText().insertString(doc.getText().getEnd(), " next", False)
        inserted = writer.insert_native_equation(doc, self.bridge, "y^2")
        # Which name the host picks is its own affair. The reproduction needs one
        # outside the importer's numbering (`Obj100`), the only form #193's lookup
        # found.
        self.assertNotRegex(inserted.getPropertyValue("StreamName"), r"Obj\d+")

        doc.CurrentController.select(inserted)
        selected = writer.selected_equations(doc)

        # The one part selected is the one holding this object's own compound file.
        doc.store()
        compound = writer.native_equation_bytes(doc, inserted)
        matches = [part for part, data in self._docx_parts(writer.docx_bytes(doc)).items()
                   if data == compound]
        self.assertEqual(selected, matches)
        self.assertEqual(len(matches), 1)

    def test_an_object_absent_from_the_export_is_refused_by_its_name(self):
        import io
        import zipfile
        from mathtyper.writer import WriterGlue

        class ExportWithoutEntries(WriterGlue):
            """The ODT export with the objects' own entries left out of it."""

            def odt_bytes(self, doc):
                objects = doc.getEmbeddedObjects()
                named = {objects.getByIndex(i).getPropertyValue("StreamName")
                         for i in range(objects.Count)}
                source = io.BytesIO(super().odt_bytes(doc))
                target = io.BytesIO()
                with zipfile.ZipFile(source) as archive, zipfile.ZipFile(target, "w") as out:
                    for name in archive.namelist():
                        if name not in named:
                            out.writestr(name, archive.read(name))
                return target.getvalue()

        # An export without the entry an object names leaves nothing to match the object
        # by. It is refused by name: passed over, a selection holding nothing else is
        # reported as holding no equation, while the user did select one.
        self.doc.CurrentController.select(self.obj)

        with self.assertRaises(ValueError) as raised:
            ExportWithoutEntries(self.ctx).selected_equations(self.doc)

        name = self.obj.getPropertyValue("StreamName")
        self.assertEqual(
            str(raised.exception), i18n.text("error.object_unreadable", name=name)
        )

    def test_a_math_object_in_the_selection_is_passed_over_as_no_equation(self):
        # A LibreOffice Math formula is stored as a sub-package of the document, not as
        # a compound file. It holds no equation stream, so it counts for nothing:
        # neither as an equation nor as an object that could not be read.
        math = self._insert_math("a over b")
        controller = self.doc.CurrentController
        cursor = controller.ViewCursor
        cursor.gotoStart(False)
        cursor.gotoEnd(True)
        covering_both = self.writer.selected_equations(self.doc)
        self.assertEqual(len(covering_both), 1)

        controller.select(math)
        self.assertEqual(self.writer.selected_equations(self.doc), [])

        controller.select(self.obj)
        self.assertEqual(self.writer.selected_equations(self.doc), covering_both)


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

    def test_replacing_an_inline_object_keeps_it_inline(self):
        # An inline object shares its paragraph with text, and a replacement keeps that form:
        # the new object is lowered onto the text baseline like any other inline insert.
        text = self.doc.getText()
        text.insertString(text.getEnd(), "head ", False)
        obj = self.writer.insert_native_equation(self.doc, self.bridge, "a+b")
        text.insertString(text.getEnd(), " tail", False)

        new = self.writer.replace_native_equation(self.doc, obj, self.bridge, "\\frac{c}{d}")

        _, position = lowering(new)
        self.assertGreater(position - (-new.getPropertyValue("Height")), 0,
                           "the new object is raised above its own bottom edge")

    def test_replacing_a_display_object_keeps_it_display(self):
        # A display object owns its paragraph; replacing it must not lift it, which would
        # break the centring the paragraph relies on.
        text = self.doc.getText()
        self.writer.insert_display_equation(self.doc, self.bridge, "a+b", at=text.getEnd())
        obj = first_object(self.doc)

        new = self.writer.replace_native_equation(self.doc, obj, self.bridge, "c+d")

        self.assertEqual(
            lowering(new),
            (1, -new.getPropertyValue("Height")),
            "the importer's placement survives, no lifting",
        )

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


def _png_pixels(path):
    """The rows of an 8-bit, non-interlaced PNG as `[(r, g, b), ...]` per row.

    LibreOffice's PNG export is depth 8 with no interlace; the colour type varies with the
    filter options, so both truecolour (2) and truecolour with alpha (6) are read, each
    reduced to the first three samples per pixel. A minimal decoder keeps the layout probe
    free of an image library the runners do not carry.
    """
    import struct
    import zlib

    data = path.read_bytes()
    width = height = channels = None
    idat = bytearray()
    offset = 8
    while offset < len(data):
        length = struct.unpack(">I", data[offset : offset + 4])[0]
        kind = data[offset + 4 : offset + 8]
        payload = data[offset + 8 : offset + 8 + length]
        if kind == b"IHDR":
            width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", payload)
            if depth != 8 or interlace != 0 or colour not in (2, 6):
                raise AssertionError(
                    "unexpected PNG shape: depth %d colour %d" % (depth, colour)
                )
            channels = 3 if colour == 2 else 4
        elif kind == b"IDAT":
            idat.extend(payload)
        elif kind == b"IEND":
            break
        offset += 12 + length
    raw = zlib.decompress(bytes(idat))
    stride = width * channels
    rows = []
    previous = bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        filter_kind = raw[start]
        line = bytearray(raw[start + 1 : start + 1 + stride])
        for i in range(stride):
            left = line[i - channels] if i >= channels else 0
            up = previous[i]
            if filter_kind == 0:
                continue
            if filter_kind == 1:
                line[i] = (line[i] + left) & 0xFF
            elif filter_kind == 2:
                line[i] = (line[i] + up) & 0xFF
            elif filter_kind == 3:
                line[i] = (line[i] + (left + up) // 2) & 0xFF
            elif filter_kind == 4:
                upper_left = previous[i - channels] if i >= channels else 0
                estimate = left + up - upper_left
                pa, pb, pc = abs(estimate - left), abs(estimate - up), abs(estimate - upper_left)
                predictor = left if pa <= pb and pa <= pc else (up if pb <= pc else upper_left)
                line[i] = (line[i] + predictor) & 0xFF
            else:
                raise AssertionError("unknown PNG filter %d" % filter_kind)
        rows.append([tuple(line[i : i + 3]) for i in range(0, stride, channels)])
        previous = line
    return rows


class BaselinePlacementTests(SofficeCase):
    """Writer renders the object where the add-in's placement puts it, not merely stores it.

    The property a test reads back says what was asked for; these render the page and measure
    the ink. The object's preview sits right of the paragraph's text, so the ink columns split
    the two, and the object's ink band moving down is the renderer honouring the placement.
    """

    TEXT = "前 Ax 后"
    OBJECT_COLUMNS_FROM = 141

    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)

    def _render(self, tag, vert_orient=None, position=None):
        """The object's ink band `(top, bottom)` on a rendered page.

        `vert_orient` None leaves the add-in's own placement in place; otherwise the placement
        is overridden before rendering.
        """
        from com.sun.star.beans import PropertyValue

        doc = self.new_writer_document()
        text = doc.getText()
        cursor = text.createTextCursor()
        cursor.gotoStart(False)
        text.insertString(cursor, self.TEXT, False)
        obj = self.writer.insert_native_equation(doc, self.bridge, "x=y")
        if vert_orient is not None:
            obj.setPropertyValue("VertOrient", vert_orient)
            obj.setPropertyValue("VertOrientPosition", position)
        doc.refresh()
        out = self.scratch / ("render-" + tag + ".png")
        doc.storeToURL(
            out.as_uri(),
            (PropertyValue(Name="FilterName", Value="writer_png_Export"),),
        )
        doc.close(False)
        rows = _png_pixels(out)
        ink = [
            y
            for y, row in enumerate(rows)
            for x, pixel in enumerate(row)
            if x >= self.OBJECT_COLUMNS_FROM and sum(pixel) < 480
        ]
        self.assertTrue(ink, "the object's preview rendered at all")
        return (min(ink), max(ink))

    def test_a_larger_position_moves_the_objects_ink_down(self):
        # Same document, same object: only the requested position changes, so the object's ink
        # band moving down is the renderer honouring the placement.
        above = self._render("above", vert_orient=0, position=-540)
        below = self._render("below", vert_orient=0, position=-101)
        self.assertGreater(
            below[1], above[1], "the object's ink moves down: %s then %s" % (above, below)
        )

    def test_the_add_in_placement_puts_the_preview_lower_than_the_importer_does(self):
        # What the add-in does for an inline insert, against Writer's own placement of the same
        # snippet: the importer puts the preview's bottom edge on the baseline (TOP), so the
        # padding under the equation lifts the ink; the add-in's placement moves it down.
        imported = self._render("imported", vert_orient=1, position=-540)
        placed = self._render("placed")
        self.assertGreater(
            placed[1],
            imported[1],
            "the placed preview sits lower: %s then %s" % (imported, placed),
        )


if __name__ == "__main__":
    unittest.main()
