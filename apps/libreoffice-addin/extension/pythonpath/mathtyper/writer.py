"""UNO glue between the add-in and LibreOffice's embedded objects.

Beyond the embedded-object placement, this is the document port of the whole
command surface (ADR 0007): display and numbered paragraphs, heading breaks,
references, selection replacement in both directions, and the docx copy the
document-level commands hand the bridge.

Equations are MathType native objects (ADR 0005), placed the one way that works
on this host: LibreOffice refuses unknown-CLSID objects through the UNO
creator, but its own docx importer places them, so an equation arrives as a
one-paragraph docx and lands through `insertDocumentFromURL`. Reading goes to
the saved file, where the package entry is plain zip. Every path here was
verified by probe against LibreOffice 26.2; nothing else about embedded
objects is relied on.
"""

import tempfile
from pathlib import Path

import uno

from mathtyper import dialogs, i18n, numbering
from mathtyper.bridge import BridgeFailure
from mathtyper.commands import NumberedEquation

PARAGRAPH_BREAK = uno.getConstantByName("com.sun.star.text.ControlCharacter.PARAGRAPH_BREAK")
# `VertOrient` is a short: 0 NONE (placed by `VertOrientPosition`), 1 TOP, 2 CENTER, 3 BOTTOM
# against the character line; the importer brings objects in as TOP.
VERT_ORIENT_NONE = 0
DOCX_FILTER = "MS Word 2007 XML"
HEADING_STYLE = "Heading %d"


class InsertError(Exception):
    """The importer produced no object; the user is told rather than left with nothing."""


class WriterGlue:
    """Document operations. One instance per soffice context."""

    def __init__(self, ctx):
        self.ctx = ctx
        self.smgr = ctx.ServiceManager
        self.desktop = self.smgr.createInstanceWithContext(
            "com.sun.star.frame.Desktop", ctx)
        self.toolkit = self.smgr.createInstanceWithContext("com.sun.star.awt.Toolkit", ctx)

    def selected_equation(self, doc, touching=True):
        """The equation object under the selection or caret, or None.

        A click on an object selects the object itself: the selection is the
        embedded object, which is the first thing checked. Otherwise the
        selection is text, and any embedded object whose anchor sits inside it
        counts. The edit flow reads the object's compound file and the bridge is
        what decides whether it holds an equation (ADR 0005), so a chart or a
        spreadsheet pasted in reports "not an equation" rather than being
        silently skipped.

        With `touching`, a collapsed caret also counts when it rests on either
        side of an object: that is what the menu's edit command wants, since a
        user who just typed past an object has the caret beside it. Without it,
        only a selection that spans the object counts, which is what the
        double-click takeover needs: a double-click on neighbouring text leaves
        the selection inside that text.
        """
        controller = doc.getCurrentController()
        if controller is None:
            return None
        selection = controller.getSelection()
        if selection is None:
            return None
        if selection.supportsService("com.sun.star.text.TextEmbeddedObject"):
            return selection
        text = doc.getText()
        count = selection.getCount() if hasattr(selection, "getCount") else 0
        objects = doc.getEmbeddedObjects()
        for index in range(objects.Count):
            obj = objects.getByIndex(index)
            anchor = obj.getAnchor()
            for scope in range(max(count, 1)):
                chosen = selection.getByIndex(scope) if count else selection
                hit = _range_touches_anchor if touching else _anchor_in_range
                if hit(text, chosen, anchor):
                    return obj
        return None

    def selected_equations(self, doc, docx_bytes=None):
        """The selected equation objects' DOCX package parts.

        The bridge selects targets by part. Each object's compound bytes are
        read from an ODT export, which includes objects inserted since the last
        save, under the entry name the host reports for it
        (`oleio.object_bytes`), and matched against the `word/embeddings/*`
        parts of the DOCX copy. The part number never depends on the `Obj`
        import order or the document order: the bytes decide. A selected object
        is the object itself, or an object whose anchor lies inside a text
        selection. An object that names an entry the export does not hold is
        refused by name. `docx_bytes`, when the caller already exported the
        document, is reused instead of exporting it again."""
        from mathtyper import oleio

        selected = _selected_objects(doc, _each(doc.getEmbeddedObjects()))
        if not selected:
            return []
        odt_bytes = self.odt_bytes(doc)
        if docx_bytes is None:
            docx_bytes = self.docx_bytes(doc)
        parts = oleio.docx_object_parts(docx_bytes)
        out = []
        for obj in selected:
            name = _object_name(obj)
            if not name:
                # No entry name means no package entry to read.
                continue
            try:
                compound = oleio.object_bytes(odt_bytes, name)
            except KeyError:
                # Without its entry there is nothing to match this object by.
                # Passed over, a selection holding nothing else would be reported
                # as holding no equation, while the user did select an object.
                raise ValueError(i18n.text("error.object_unreadable", name=name)) from None
            if compound is None or not mt_mtef_like_has_equation(compound):
                continue
            matches = [part for part, data in parts if data == compound]
            if len(matches) != 1:
                # Two copies of the same formula export identical bytes; bytes cannot
                # tell them apart, so refuse rather than format the wrong one.
                raise ValueError(i18n.text("error.object_not_unique", name=name))
            out.append(matches[0])
        return out

    def odt_bytes(self, doc):
        """The open document as .odt, written to a temporary file (so unsaved
        objects are included) without changing the document's own location."""
        from com.sun.star.beans import PropertyValue

        with tempfile.TemporaryDirectory(prefix="mt-addin-odt-") as directory:
            path = Path(directory) / "document.odt"
            fltr = PropertyValue()
            fltr.Name = "FilterName"
            fltr.Value = "writer8"
            doc.storeToURL(path.as_uri(), (fltr,))
            return path.read_bytes()

    def insertion_point(self, doc):
        """Where the user is typing: the view cursor's range, or None when the
        document has no controller (the insert then goes to the text end)."""
        controller = doc.getCurrentController()
        if controller is None:
            return None
        view_cursor = controller.getViewCursor()
        return view_cursor.getStart() if view_cursor is not None else None

    def is_closed(self, doc):
        """Whether `doc` has been closed since the add-in got it. A closed
        document answers every call with DisposedException, and that is the
        only sign there is."""
        try:
            doc.getCurrentController()
            return False
        except Exception:  # noqa: BLE001 (DisposedException: the document is gone)
            return True

    def still_in(self, doc, obj):
        """Whether `obj` is still an object of `doc`: false once the user
        removed or replaced it."""
        return any(candidate == obj for candidate in _each(doc.getEmbeddedObjects()))

    def insert_native_equation(self, doc, bridge, latex, at=None, form="inline"):
        """Insert `latex` as a MathType OLE object at `at`, returning the new object.

        LibreOffice refuses unknown-CLSID objects through the UNO creator, but its own
        docx importer places them fine (that is how it reads Word's MathType objects),
        so the equation travels as a one-paragraph docx the bridge builds and lands
        through `insertDocumentFromURL`. The importer always puts the object at the
        start of its own paragraph and pads it with an empty paragraph on each side;
        since the object is anchored as a character, those paragraph breaks are
        tidied away afterwards so the equation sits inline where the user is typing
        (`at`, by way of `insertion_point`; the text end when None).

        The importer puts the object's top on the line and ignores `w:position` on an
        object run, so the equation's baseline is put on the text baseline here: the
        object's bottom edge goes to the baseline and the preview's baseline (which the
        bridge measures) raises it. `form="display"` leaves the importer's placement, a
        paragraph of its own centres the object by its box.
        """
        snippet, baseline_emu = bridge.snippet(latex, form=form)
        text = doc.getText()
        target = at if at is not None else text.getEnd()
        # Split the paragraph at the target so the import lands in a paragraph of its
        # own that starts exactly there, then import at that paragraph's start.
        text.insertControlCharacter(target, PARAGRAPH_BREAK, False)
        holder = text.createTextCursorByRange(target.getStart())
        objects = doc.getEmbeddedObjects()
        entries_before = {self._stream_name(objects.getByIndex(i)) for i in range(objects.Count)}
        with tempfile.TemporaryDirectory(prefix="mt-addin-snippet-") as directory:
            path = Path(directory) / "equation.docx"
            path.write_bytes(snippet)
            holder.insertDocumentFromURL(path.as_uri(), ())
        # The new object is the one whose package entry was not there before the import.
        # Found by entry, not by position: the importer's place in the collection is not
        # something to rely on, and a replace (insert new, remove old) is exactly the case
        # where "the last one" would be wrong.
        obj = self._object_with_new_entry(doc, entries_before)
        if obj is None:
            raise InsertError(i18n.text("error.insert_no_object"))
        self._tidy_imported_paragraph(text, obj)
        if form == "inline":
            self._put_baseline_on_the_text_baseline(obj, baseline_emu)
        return obj

    @staticmethod
    def _put_baseline_on_the_text_baseline(obj, baseline_emu):
        """Lower `obj` so its preview's baseline meets the text baseline.

        Writer's docx importer places an as-character object with its top on the line
        (`VertOrient` TOP) and drops `w:position` from the run, so a preview whose ink
        sits above its bottom edge floats above the text. `VertOrient` NONE places the
        object by `VertOrientPosition` alone, in 1/100 mm of the object's top against the
        baseline, larger values further down. With the preview's bottom edge on the
        baseline (`-height`), moving the object down by the preview's baseline (EMU, 360
        per 1/100 mm) puts that baseline on the text baseline.
        """
        height = obj.getPropertyValue("Height")
        obj.setPropertyValue("VertOrient", VERT_ORIENT_NONE)
        obj.setPropertyValue("VertOrientPosition", -height + round(baseline_emu / 360.0))

    @staticmethod
    def _stream_name(obj):
        try:
            return obj.getPropertyValue("StreamName")
        except Exception:  # noqa: BLE001 (object without a package entry yet)
            return None

    def _object_with_new_entry(self, doc, entries_before):
        """The embedded object whose package entry is not in `entries_before`."""
        objects = doc.getEmbeddedObjects()
        for index in range(objects.Count):
            candidate = objects.getByIndex(index)
            name = self._stream_name(candidate)
            if name is not None and name not in entries_before:
                return candidate
        return None

    @staticmethod
    def _tidy_imported_paragraph(text, obj):
        """Remove the paragraph breaks the importer left around `obj`, the freshly
        imported object.

        The layout after import is `[..., <empty>, <object + rest>, <empty>, ...]`,
        located through `obj` itself rather than "the first paragraph with a frame",
        so an older equation elsewhere in the document is never touched: the empty
        paragraph before the object's is dropped, the object's paragraph is joined
        back onto the one before it (the break the split above introduced), and a
        trailing empty paragraph is dropped. The object stays anchored as a
        character throughout, so none of these edits touch it.
        """
        def paragraphs():
            out, enumeration = [], text.createEnumeration()
            while enumeration.hasMoreElements():
                out.append(enumeration.nextElement())
            return out

        def has_frame(paragraph):
            portions = paragraph.createEnumeration()
            while portions.hasMoreElements():
                if portions.nextElement().TextPortionType == "Frame":
                    return True
            return False

        def object_paragraph():
            """The paragraph the object is anchored in: a range's own enumeration is
            the paragraph enumeration of the paragraph it lies in."""
            return obj.getAnchor().createEnumeration().nextElement()

        def drop(paragraph, following):
            cursor = text.createTextCursorByRange(paragraph.getStart())
            cursor.gotoRange(following.getStart() if following is not None else paragraph.getEnd(), True)
            cursor.setString("")

        # Identify the paragraph by identity (same range start), not by position
        # comparisons: the anchor is zero-width and compares unreliably.
        home = object_paragraph()
        paras = paragraphs()
        object_index = next((i for i, p in enumerate(paras)
                             if text.compareRegionStarts(p.getStart(), home.getStart()) == 0
                             and has_frame(p)), None)
        if object_index is None:
            return
        if object_index > 0 and paras[object_index - 1].getString() == "" and not has_frame(paras[object_index - 1]):
            drop(paras[object_index - 1], paras[object_index])
            paras = paragraphs()
            object_index -= 1
        if object_index > 0:
            join = text.createTextCursorByRange(paras[object_index - 1].getEnd())
            join.gotoRange(paras[object_index].getStart(), True)
            join.setString("")
            paras = paragraphs()
        if len(paras) > 1 and paras[-1].getString() == "" and not has_frame(paras[-1]):
            tail = text.createTextCursorByRange(paras[-1].getStart())
            tail.goLeft(1, True)
            tail.setString("")

    def replace_native_equation(self, doc, obj, bridge, latex):
        """Replace `obj`'s equation with `latex`, keeping its place in the text.

        A fresh object is inserted at the old one's anchor and the old object is
        dropped. Rewriting the package entry in place is not available: it is locked by
        the loaded object while the document is open, and a fresh insertion is what
        yields a consistent compound file and replacement image.
        """
        anchor = obj.getAnchor()
        # Insert first, then remove the old content: removing first would move the anchor
        # the new object is to be placed at.
        new = self.insert_native_equation(
            doc, bridge, latex, at=anchor, form=self._equation_form(obj)
        )
        doc.getText().removeTextContent(obj)
        return new

    @staticmethod
    def _equation_form(obj):
        """Whether `obj` is an inline equation: it shares its paragraph with text.

        A display equation is alone in its paragraph (the add-in puts it there), so the
        paragraph around the object decides, the same rule the batch converter applies to
        a formula's carrier. A replacement keeps the form the old object had: lifting a
        display object would break the centring its paragraph relies on.
        """
        anchor = obj.getAnchor()
        paragraph = anchor.getText().createTextCursorByRange(anchor.getStart())
        paragraph.gotoStartOfParagraph(False)
        paragraph.gotoEndOfParagraph(True)
        return "inline" if paragraph.getString().strip() else "display"

    # -- Reading the selection -------------------------------------------------

    def selected_text(self, doc):
        """The selection's text when it is text; an embedded object (or no
        controller) reads as the empty string. The view cursor spans the
        selection, which is the one reader that works for every selection
        shape (the controller's selection itself may be a range collection)."""
        controller = doc.getCurrentController()
        if controller is None:
            return ""
        selection = controller.getSelection()
        if selection is not None and selection.supportsService("com.sun.star.text.TextEmbeddedObject"):
            return ""
        try:
            return controller.getViewCursor().getString() or ""
        except Exception:  # noqa: BLE001 (no view cursor in a hidden frame)
            return ""

    # -- Display and numbered equations ------------------------------------------

    def insert_display_equation(self, doc, bridge, latex, at=None):
        """Insert `latex` as a display equation: a paragraph of its own, the
        equation centred, the text after `at` pushed into the next paragraph.
        """
        text = doc.getText()
        at = at if at is not None else self._insertion_point_or_end(doc)
        target, style = self._fresh_paragraph(text, at)
        obj = self.insert_native_equation(doc, bridge, latex, at=target, form="display")
        anchor = obj.getAnchor()
        # First close the paragraph behind the equation, so whatever followed the
        # caret moves to the next one; then the tab in front, which jumps to the
        # centred tab stop. (The order matters: the anchor sits in front of the
        # object and never moves past it, so the break must be placed while
        # nothing but the object's paragraph tail lies after it.)
        self._close_behind_object(text, anchor)
        text.insertString(text.createTextCursorByRange(anchor.getStart()), numbering.NUMBER_PREFIX, False)
        self._layout_display_paragraph(doc, text, anchor, style)
        self._caret_below(doc, text, anchor)
        return obj

    def insert_numbered_equation(self, doc, bridge, latex, at=None, side="right"):
        """Insert `latex` as a display equation with a number on `side`, returning
        `(obj, bookmark)`.

        The number is one `MTEqn` number range field between parentheses,
        wrapped in a `ZEqnNum` bookmark a reference field can point at. The
        document's first numbered equation is what applies a start value other
        than 1: its field sets the sequence to that value instead of counting,
        so no hidden reset field is left in the document.
        """
        text = doc.getText()
        at = at if at is not None else self._insertion_point_or_end(doc)
        style, start = numbering.read_settings(doc)
        master = numbering.sequence_master(doc, numbering.CHAPTER_LEVELS[style])
        first = numbering.latest_bookmark_name(doc) is None
        target, style = self._fresh_paragraph(text, at)
        obj = self.insert_native_equation(doc, bridge, latex, at=target)
        anchor = obj.getAnchor()
        expression = numbering.SEQUENCE_NAME + "+1"
        if first and start != 1:
            expression = "%s = %d" % (numbering.SEQUENCE_NAME, start)
        field = numbering.number_field(doc, master, expression)
        bookmark = doc.createInstance("com.sun.star.text.Bookmark")
        bookmark.Name = numbering.next_bookmark_name(doc)
        self._close_behind_object(text, anchor)
        if side == "left":
            # The anchor sits in front of the object: text inserted through one
            # cursor there stacks up in order, before the equation.
            number = text.createTextCursorByRange(anchor.getStart())
            text.insertString(number, "(", False)
            text.insertTextContent(number, field, False)
            text.insertString(number, ")\t", False)
        else:
            text.insertString(text.createTextCursorByRange(anchor.getStart()), numbering.NUMBER_PREFIX, False)
            # With the paragraph closed behind the equation, its end is right
            # after the object (the anchor itself never moves past it).
            number = self._paragraph_start(text, anchor)
            number.gotoEndOfParagraph(False)
            text.insertString(number, numbering.NUMBER_SUFFIX_LEFT, False)
            text.insertTextContent(number, field, False)
            text.insertString(number, numbering.NUMBER_SUFFIX_RIGHT, False)
        text.insertTextContent(field.getAnchor(), bookmark, True)
        self._layout_display_paragraph(doc, text, anchor, style)
        self._caret_below(doc, text, anchor)
        return obj, bookmark.Name

    def _insertion_point_or_end(self, doc):
        """The insertion point, or the text end when the document has no controller."""
        point = self.insertion_point(doc)
        return point if point is not None else doc.getText().getEnd()

    def latest_numbered_equation(self, doc):
        """The bookmark name of the numbered equation that comes last in the
        document, or None."""
        return numbering.latest_bookmark_name(doc)

    def ask_numbering_settings(self, doc, style, start):
        """The numbering settings dialog (`dialog_windows.ask_numbering_settings`):
        the `(style, start)` chosen, or None when it is dismissed."""
        from mathtyper.dialog_windows import ask_numbering_settings

        return ask_numbering_settings(self.ctx, doc, style, start)

    def ask_format_equations(self, doc):
        """The format dialog (`dialog_windows.ask_format_equations`): the
        chosen `(scope, source, preset)`, or None when it is dismissed."""
        from mathtyper.commands import STYLE_PRESETS
        from mathtyper.dialog_windows import ask_format_equations

        answer = ask_format_equations(self.ctx, doc, STYLE_PRESETS)
        return None if answer is None else dialogs.format_result(*answer, STYLE_PRESETS)

    def ensure_break_numbering(self, doc, style):
        """Make the chapter numbering rules count the levels the document's style
        shows, so the headings carry the values the modify dialog edits (ADR 0006).

        The rules are turned on when a numbered equation is inserted; a document
        whose style was set but which holds no numbered equation yet would
        otherwise have unnumbered headings and no values to show."""
        numbering.ensure_chapter_numbering(doc, numbering.CHAPTER_LEVELS[style])

    def current_break(self, doc):
        """The chapter and section numbers governing the caret, as the modify
        dialog shows them: the chapter of the enclosing level-1 heading and the
        section of the nearest level-2 heading in that chapter (ADR 0006)."""
        return numbering.current_break(doc, self.insertion_point(doc))

    def ask_break_edit(self, doc, chapter, section, allow_section):
        """The modify-break dialog (`dialog_windows.ask_break_edit`): the
        `(chapter, section, delete)` chosen, or None when it is dismissed."""
        from mathtyper.dialog_windows import ask_break_edit

        return ask_break_edit(self.ctx, doc, chapter, section, allow_section)

    def apply_break(self, doc, chapter, section, delete):
        """Restart the heading that carries the break at the caret, or demote
        it to body text when `delete` is set."""
        numbering.apply_break(doc, self.insertion_point(doc), chapter, section, delete)

    def insert_heading(self, doc, at=None, level=1):
        """Open an empty heading of `level` at `at` and put the caret in it.

        Writer's chapter list is what the `chapter` and `section` numbering
        styles restart under, so this is the Writer counterpart of MathType's
        chapter and section breaks. Text after `at` moves below the heading."""
        text = doc.getText()
        at = at if at is not None else self._insertion_point_or_end(doc)
        home = text.createTextCursorByRange(at)
        home.gotoStartOfParagraph(False)
        home.gotoEndOfParagraph(True)
        heading = home
        if home.getString() == "" and home.OutlineLevel != 0:
            # An empty heading stays a heading; the new one opens below it.
            rest = text.createTextCursorByRange(at)
            text.insertControlCharacter(rest, PARAGRAPH_BREAK, False)
            home = text.createTextCursorByRange(rest.getStart())
            home.gotoEndOfParagraph(True)
        heading = home
        if home.getString() != "":
            # Split at the caret; when text follows the caret, split once more so the
            # heading is the empty paragraph between the two parts.
            rest = text.createTextCursorByRange(at)
            text.insertControlCharacter(rest, PARAGRAPH_BREAK, False)
            heading = rest
            rest_text = text.createTextCursorByRange(rest.getStart())
            rest_text.gotoEndOfParagraph(True)
            if rest_text.getString() != "":
                text.insertControlCharacter(rest, PARAGRAPH_BREAK, False)
        # The Heading style already carries the outline level; setting the paragraph's
        # own level as well clears the preceding heading's NumberingStyleName, which
        # removes its chapter number (probe against 26.2).
        heading.ParaStyleName = HEADING_STYLE % level
        controller = doc.getCurrentController()
        if controller is not None:
            controller.getViewCursor().gotoRange(heading.getStart(), False)
        return heading.getStart()

    @staticmethod
    def _fresh_paragraph(text, at):
        """Make room for an equation that owns its paragraph at `at`, returning
        `(start, style)`: where the equation goes, and the paragraph style to
        give its paragraph afterwards.

        An empty body paragraph (an empty document, a fresh line) is used as
        it is: splitting it would only leave an empty paragraph in front. Any
        other paragraph is split at `at`, so the equation lands in the part
        after it. The style is the source paragraph's when that is a body
        paragraph (the docx import styles the equation's paragraph as default
        text, which would quietly turn a "Text Body" paragraph into one) and
        None when it is a heading: the equation then gets the default style,
        and the heading stays above it."""
        home = text.createTextCursorByRange(at)
        home.gotoStartOfParagraph(False)
        home.gotoEndOfParagraph(True)
        body = home.OutlineLevel == 0
        style = home.ParaStyleName if body else None
        if home.getString() == "" and body:
            return home.getStart(), style
        cursor = text.createTextCursorByRange(at)
        text.insertControlCharacter(cursor, PARAGRAPH_BREAK, False)
        return cursor.getStart(), style

    @staticmethod
    def _paragraph_start(text, anchor):
        cursor = text.createTextCursorByRange(anchor)
        cursor.gotoStartOfParagraph(False)
        return cursor

    @staticmethod
    def _close_behind_object(text, anchor):
        """End the paragraph right behind the object at `anchor`, so the text
        that followed it starts the next paragraph.

        The object's anchor never moves past it, so the position behind the
        object comes from the paragraph's frame portion, whose range ends
        there. Nothing happens when no text follows the object."""
        span = text.createTextCursorByRange(WriterGlue._paragraph_start(text, anchor))
        span.gotoEndOfParagraph(True)
        # A range's enumeration yields the paragraphs it lies in; a paragraph's
        # enumeration yields its portions.
        portions = span.createEnumeration().nextElement().createEnumeration()
        while portions.hasMoreElements():
            portion = portions.nextElement()
            if portion.TextPortionType != "Frame":
                continue
            rest = text.createTextCursorByRange(portion.getEnd())
            rest.gotoEndOfParagraph(True)
            if rest.getString() == "":
                return
            end = text.createTextCursorByRange(portion.getEnd())
            text.insertControlCharacter(end, PARAGRAPH_BREAK, False)
            return

    @staticmethod
    def _caret_below(doc, text, anchor):
        """Leave the caret at the start of the paragraph below the object's, when
        there is one, so the user keeps typing under the display equation rather
        than inside its paragraph. An equation that ends the document keeps the
        caret where it is: no empty paragraph is opened for it (ADR 0006)."""
        below = text.createTextCursorByRange(WriterGlue._paragraph_start(text, anchor))
        if not below.gotoNextParagraph(False):
            return
        controller = doc.getCurrentController()
        if controller is not None:
            controller.getViewCursor().gotoRange(below.getStart(), False)

    @staticmethod
    def _layout_display_paragraph(doc, text, anchor, style=None):
        """Make the paragraph around `anchor` a display paragraph: tab stops at
        the text area's centre and right edge, the paragraph left-aligned so the
        tab stops (not the alignment) place the equation and the number, and
        the given paragraph style (see `_fresh_paragraph`)."""
        cursor = text.createTextCursorByRange(WriterGlue._paragraph_start(text, anchor))
        cursor.gotoEndOfParagraph(True)
        if style is not None:
            cursor.ParaStyleName = style
        page = doc.StyleFamilies.getByName("PageStyles").getByName(cursor.PageStyleName)
        width = page.Width - page.LeftMargin - page.RightMargin
        tab = uno.createUnoStruct("com.sun.star.style.TabStop")
        tab.Position = width // 2
        tab.Alignment = uno.Enum("com.sun.star.style.TabAlign", "CENTER")
        right = uno.createUnoStruct("com.sun.star.style.TabStop")
        right.Position = width
        right.Alignment = uno.Enum("com.sun.star.style.TabAlign", "RIGHT")
        cursor.ParaTabStops = (tab, right)
        cursor.ParaAdjust = 0  # com.sun.star.style.ParagraphAdjust.LEFT

    # -- Replacing selection content ---------------------------------------------

    def replace_object_with_text(self, doc, obj, text):
        """Swap `obj` for `text` where it sits."""
        content = doc.getText()
        cursor = content.createTextCursorByRange(obj.getAnchor().getStart())
        content.removeTextContent(obj)
        cursor.setString(text)

    def replace_selection_with_text(self, doc, text):
        """Replace the selected text with `text`."""
        self._selection_cursor(doc).setString(text)

    def replace_selection_with_equation(self, doc, bridge, latex):
        """Delete the selected text and insert `latex` in its place."""
        cursor = self._selection_cursor(doc)
        cursor.setString("")
        return self.insert_native_equation(doc, bridge, latex, at=cursor.getStart())

    @staticmethod
    def _selection_cursor(doc):
        """A text cursor spanning the selection. The controller's selection is a
        range collection for some selection shapes and a range for others; the
        first range of the collection is the selection for a text selection."""
        controller = doc.getCurrentController()
        selection = controller.getSelection()
        if hasattr(selection, "getCount") and selection.getCount() > 0:
            selection = selection.getByIndex(0)
        return doc.getText().createTextCursorByRange(selection)

    # -- Whole-document operations ------------------------------------------------

    def docx_bytes(self, doc):
        """The open document as a .docx, written to a temporary file from the
        in-memory document (so equations inserted since the last save are in
        it) without changing the document's own location."""
        from com.sun.star.beans import PropertyValue

        with tempfile.TemporaryDirectory(prefix="mt-addin-docx-") as directory:
            path = Path(directory) / "document.docx"
            fltr = PropertyValue()
            fltr.Name = "FilterName"
            fltr.Value = DOCX_FILTER
            doc.storeToURL(path.as_uri(), (fltr,))
            return path.read_bytes()

    @staticmethod
    def output_path(doc, suffix):
        """Where a result for `doc` goes: beside it, `<stem><suffix>`. None for a
        document that has never been saved and so has no directory."""
        location = doc.getLocation()
        if not location:
            return None
        path = Path(uno.fileUrlToSystemPath(location))
        return str(path.with_name(path.stem + suffix))

    @staticmethod
    def write_file(path, data):
        Path(path).write_bytes(data)

    def open_document(self, path):
        """Open `path` in a new window and return the document."""
        return self.desktop.loadComponentFromURL(Path(path).as_uri(), "_blank", 0, ())

    def show_message(self, doc, text):
        """An information box over the document's window."""
        window = None
        controller = doc.getCurrentController()
        if controller is not None:
            window = controller.getFrame().getContainerWindow()
        box = self.toolkit.createMessageBox(
            window, uno.Enum("com.sun.star.awt.MessageBoxType", "INFOBOX"),
            0, "mathtype-rs", text)
        box.execute()
        box.dispose()

    def read_numbering_settings(self, doc):
        """The `(style, start)` stored in the document (ADR 0006)."""
        return numbering.read_settings(doc)

    def write_numbering_settings(self, doc, style, start):
        """Store the numbering style and start value in the document (ADR 0006)."""
        numbering.write_settings(doc, style, start)

    def numbered_equations(self, doc, bridge):
        """The numbered equations in number order: number as the document shows it,
        LaTeX preview, and bookmark name (`commands.NumberedEquation`).

        The LaTeX preview comes from the object's compound file through the bridge,
        and that file is only in the saved document; an equation inserted since
        the last save previews as the empty string rather than failing the list.
        """
        text = doc.getText()
        out = []
        doc.getTextFields().refresh()
        for name in doc.Bookmarks.ElementNames:
            if not name.startswith(numbering.BOOKMARK_PREFIX):
                continue
            anchor = doc.Bookmarks.getByName(name).getAnchor()
            obj = self._object_in_paragraph(doc, anchor)
            number = self._sequence_presentation(anchor)
            latex = self._latex_of(doc, bridge, obj) if obj is not None else ""
            out.append(NumberedEquation(number, latex, name))
        out.sort(key=lambda entry: numbering.numeric_key(entry.number))
        return out

    def insert_reference(self, doc, bookmark, at=None):
        """Insert a reference field to `bookmark` at `at` (the text end when None).
        It shows the number inside the bookmark and jumps there on click."""
        text = doc.getText()
        target = at if at is not None else text.getEnd()
        text.insertTextContent(target, numbering.reference_field(doc, bookmark), False)
        doc.getTextFields().refresh()

    @staticmethod
    def _object_in_paragraph(doc, anchor):
        """The embedded object anchored in the paragraph `anchor` lies in, or None.
        The paragraph is spanned by a cursor from its start to its end, and an
        object counts when its anchor falls inside that span."""
        text = doc.getText()
        span = text.createTextCursorByRange(WriterGlue._paragraph_start(text, anchor))
        span.gotoEndOfParagraph(True)
        objects = doc.getEmbeddedObjects()
        for index in range(objects.Count):
            obj = objects.getByIndex(index)
            if _anchor_in_range(text, span, obj.getAnchor()):
                return obj
        return None

    def sequence_presentation(self, anchor):
        """The number the `MTEqn` field inside `anchor` shows (see
        `_sequence_presentation`); the reader the tests and the reference
        picker share."""
        return WriterGlue._sequence_presentation(anchor)

    @staticmethod
    def _sequence_presentation(anchor):
        """The number the `MTEqn` sequence field inside `anchor` shows, or the
        empty string when the bookmark holds no such field."""
        enumeration = anchor.createEnumeration()
        while enumeration.hasMoreElements():
            paragraph = enumeration.nextElement()
            portions = paragraph.createEnumeration()
            while portions.hasMoreElements():
                portion = portions.nextElement()
                if portion.TextPortionType != "TextField":
                    continue
                field = portion.TextField
                if (field.supportsService(numbering.SET_EXPRESSION)
                        and field.VariableName == numbering.SEQUENCE_NAME):
                    return field.getPresentation(False)
        return ""

    def _latex_of(self, doc, bridge, obj):
        compound = self.native_equation_bytes(doc, obj)
        if compound is None:
            return ""
        try:
            return bridge.equation_of(compound)
        except BridgeFailure:
            return ""

    def is_equation(self, doc, obj):
        """Whether `obj` holds a MathType equation: its stored compound file carries
        an `Equation Native` stream. False when the bytes cannot be read (the object
        is not on disk yet) or the file is some other OLE object, so a chart or an
        embedded spreadsheet is never mistaken for an equation. The check is what the
        double-click takeover consults before claiming a click."""
        compound = self.native_equation_bytes(doc, obj)
        if compound is None:
            return False
        try:
            return mt_mtef_like_has_equation(compound)
        except Exception:  # noqa: BLE001 (not a compound file at all)
            return False

    def math_objects(self, doc):
        """The document's LibreOffice Math objects.

        Told by the model behind the object: a Math object's model supports
        `com.sun.star.formula.FormulaProperties`, while a MathType (or any other
        OLE) object has no model or none with that service. Charts and embedded
        spreadsheets therefore stay out, as does everything the add-in itself
        inserted.
        """
        objects = doc.getEmbeddedObjects()
        return [obj for obj in _each(objects) if _is_math_object(obj)]

    def mathml_of(self, doc, obj):
        """`obj`'s formula as the Presentation MathML its Math model exports.

        The model writes through LibreOffice's `MathML XML (Math)` filter to a
        scratch file; the file carries the `<semantics>/<annotation>` wrapper,
        which the bridge client strips.
        """
        model = obj.getPropertyValue("Model")
        with tempfile.TemporaryDirectory(prefix="mt-addin-mathml-") as directory:
            path = Path(directory) / "formula.mml"
            model.storeToURL(path.as_uri(), _filter_name("MathML XML (Math)"))
            return path.read_text(encoding="utf-8")

    def native_equation_bytes(self, doc, obj):
        """The compound file bytes of `obj` as stored in the document package.

        Read at the zip level, the way the file-level bridge reads docx objects
        (ADR 0003): the package entry is locked while the document is open, but the
        saved file is plain zip. The document must have a location on disk; an
        unsaved document answers None and the caller saves first or reports that.
        """
        from mathtyper.oleio import read_object_bytes

        location = doc.getLocation()
        if not location:
            return None
        # The object names its own package entry (`StreamName` is `Obj100` or
        # `Object 1`), so no frame-name mapping is needed.
        entry = obj.getPropertyValue("StreamName")
        if not entry:
            return None
        try:
            return read_object_bytes(uno.fileUrlToSystemPath(location), entry)
        except KeyError:
            # The object was inserted after the last save, so it is not on disk yet.
            return None


def _filter_name(name):
    """A one-element property sequence naming an export filter, the shape the
    store calls take."""
    from com.sun.star.beans import PropertyValue

    value = PropertyValue()
    value.Name = "FilterName"
    value.Value = name
    return (value,)


def _each(collection):
    """Iterate a UNO index collection (`EmbeddedObjects`) as a list."""
    return [collection.getByIndex(i) for i in range(collection.Count)]


def _object_name(obj):
    """The object's package entry name, or None when the host does not
    expose it."""
    try:
        return obj.getPropertyValue("StreamName")
    except Exception:  # noqa: BLE001 (not every embedded object exposes it)
        return None


def _selected_objects(doc, objects):
    """The embedded objects the current selection covers.

    A click on an object selects the object itself; a text selection covers
    the objects whose anchors sit strictly inside it. A collapsed caret covers
    nothing, so an adjacent formula is not formatted by accident."""
    controller = doc.getCurrentController()
    selection = controller.getSelection() if controller is not None else None
    if selection is None:
        return []
    if selection.supportsService("com.sun.star.text.TextEmbeddedObject"):
        chosen = _object_name(selection)
        if chosen is None:
            return []
        return [obj for obj in objects if _object_name(obj) == chosen]
    text = doc.getText()
    count = selection.getCount() if hasattr(selection, "getCount") else 0
    selected = []
    for obj in objects:
        anchor = obj.getAnchor()
        for scope in range(max(count, 1)):
            chosen = selection.getByIndex(scope) if count else selection
            if _anchor_in_range(text, chosen, anchor):
                selected.append(obj)
                break
    return selected


def _is_math_object(obj):
    """Whether `obj` is a LibreOffice Math object: its model supports the formula
    service. Read defensively, since an object without a model answers anything
    but a service list."""
    try:
        model = obj.getPropertyValue("Model")
        return model is not None and "com.sun.star.formula.FormulaProperties" in model.SupportedServiceNames
    except Exception:  # noqa: BLE001 (no model at all)
        return False


def _anchor_in_range(text, chosen, anchor):
    """Whether `anchor` sits within `chosen`'s start/end span."""
    try:
        before = text.compareRegionStarts(chosen.getStart(), anchor)
        after = text.compareRegionStarts(anchor, chosen.getEnd())
    except Exception:  # noqa: BLE001 (ranges from different texts)
        return False
    return before >= 0 and after >= 0


def _range_touches_anchor(text, chosen, anchor):
    """Whether `anchor` is inside `chosen` or within one character of a caret.

    A collapsed caret never spans the anchor, so after the containment check
    fails, a probe cursor steps one character left and right; the object is
    touched when either probe's span contains the anchor.
    """
    if _anchor_in_range(text, chosen, anchor):
        return True
    collapsed = None
    try:
        collapsed = text.compareRegionStarts(
            chosen.getStart(), chosen.getEnd()) == 0
    except Exception:  # noqa: BLE001 (ranges from different texts)
        return False
    if not collapsed:
        return False
    for step in ("goRight", "goLeft"):
        probe = text.createTextCursorByRange(chosen)
        getattr(probe, step)(1, False)
        if _anchor_in_range(text, probe, anchor):
            return True
    return False


def mt_mtef_like_has_equation(compound):
    """Whether a compound file holds an `Equation Native` stream, read without a
    compound-file library: the directory entry names are UTF-16 in the file's
    directory sectors, and MathType's stream name is distinctive enough that its
    presence as a directory entry is a reliable tell."""
    return "Equation Native".encode("utf-16le") in compound
