"""UNO glue between the add-in and LibreOffice's embedded objects.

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

from mathtyper import numbering
from mathtyper.bridge import BridgeFailure
from mathtyper.commands import NumberedEquation

PARAGRAPH_BREAK = uno.getConstantByName("com.sun.star.text.ControlCharacter.PARAGRAPH_BREAK")


class InsertError(Exception):
    """The importer produced no object; the user is told rather than left with nothing."""


class WriterGlue:
    """Document operations. One instance per soffice context."""

    def __init__(self, ctx):
        self.ctx = ctx
        self.smgr = ctx.ServiceManager
        self.desktop = self.smgr.createInstanceWithContext(
            "com.sun.star.frame.Desktop", ctx)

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

    def insertion_point(self, doc):
        """Where the user is typing: the view cursor's range, or None when the
        document has no controller (the insert then goes to the text end)."""
        controller = doc.getCurrentController()
        if controller is None:
            return None
        view_cursor = controller.getViewCursor()
        return view_cursor.getStart() if view_cursor is not None else None

    def insert_native_equation(self, doc, bridge, latex, at=None):
        """Insert `latex` as a MathType OLE object at `at`, returning the new object.

        LibreOffice refuses unknown-CLSID objects through the UNO creator, but its own
        docx importer places them fine (that is how it reads Word's MathType objects),
        so the equation travels as a one-paragraph docx the bridge builds and lands
        through `insertDocumentFromURL`. The importer always puts the object at the
        start of its own paragraph and pads it with an empty paragraph on each side;
        since the object is anchored as a character, those paragraph breaks are
        tidied away afterwards so the equation sits inline where the user is typing
        (`at`, by way of `insertion_point`; the text end when None).
        """
        snippet = bridge.snippet(latex)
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
            raise InsertError("导入没有产生公式对象，插入失败")
        self._tidy_imported_paragraph(text, obj)
        return obj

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
        new = self.insert_native_equation(doc, bridge, latex, at=anchor)
        doc.getText().removeTextContent(obj)
        return new

    def insert_numbered_equation(self, doc, bridge, latex, at=None):
        """Insert `latex` as a display equation with a number, returning `(obj, bookmark)`.

        The object lands the way `insert_native_equation` places it; its paragraph
        then becomes a display paragraph (equation at a centred tab stop, number at
        a right tab stop, ADR 0006). The number is one `MTEqn` number range field
        between parentheses, wrapped in a `ZEqnNum` bookmark a reference field can
        point at. The document's first numbered equation is what applies a
        start value other than 1: its field sets the sequence to that value
        instead of counting, so no hidden reset field is left in the document.
        """
        text = doc.getText()
        at = at if at is not None else text.getEnd()
        style, start = numbering.read_settings(doc)
        master = numbering.sequence_master(doc, numbering.CHAPTER_LEVELS[style])
        first = not numbering.has_numbered_equation(doc)
        # A display equation owns its paragraph. The native insertion splits at
        # `at` and then joins the object's paragraph back onto the one before it
        # (that is what an inline equation wants); opening an empty paragraph in
        # front first makes that join a no-op, since the paragraph before the
        # object's is then empty and dropped instead.
        at = self._fresh_paragraph(text, at)
        obj = self.insert_native_equation(doc, bridge, latex, at=at)
        anchor = obj.getAnchor()
        bookmark = doc.createInstance("com.sun.star.text.Bookmark")
        bookmark.Name = numbering.next_bookmark_name(doc)
        # One tab in front takes the equation to the centred tab stop; the one
        # after it takes the number to the right tab stop. The object's anchor
        # is zero-width and its position compares unreliably (see
        # `_tidy_imported_paragraph`), so the two insertion points come from the
        # paragraph's own portions: the start of the frame portion for the tab
        # in front, its end for the number.
        frame_start, frame_end = self._frame_bounds(text, anchor)
        text.insertString(frame_start, numbering.NUMBER_PREFIX, False)
        tail = text.createTextCursorByRange(frame_end)
        text.insertString(tail, numbering.NUMBER_SUFFIX_LEFT, False)
        expression = numbering.SEQUENCE_NAME + "+1"
        if first and start != 1:
            expression = numbering.SEQUENCE_NAME + " = " + str(start)
        field = numbering.number_field(doc, master, expression)
        text.insertTextContent(tail, field, False)
        text.insertString(tail, numbering.NUMBER_SUFFIX_RIGHT, False)
        text.insertTextContent(field.getAnchor(), bookmark, True)
        self._layout_display_paragraph(doc, text, anchor)
        return obj, bookmark.Name

    @staticmethod
    def _paragraph_start(text, anchor):
        """The start of the paragraph `anchor` lies in."""
        cursor = text.createTextCursorByRange(anchor)
        cursor.gotoStartOfParagraph(False)
        return cursor

    @staticmethod
    def _frame_bounds(text, anchor):
        """The `(start, end)` ranges of the frame portion in the paragraph
        `anchor` lies in."""
        # The anchor sits inside the frame portion, and a range's own enumeration
        # skips the portion it is in, so the paragraph is found through the text's
        # paragraph enumeration by its start, then its portions are walked.
        home = WriterGlue._paragraph_start(text, anchor)
        paragraphs = text.createEnumeration()
        while paragraphs.hasMoreElements():
            paragraph = paragraphs.nextElement()
            if text.compareRegionStarts(paragraph.getStart(), home.getStart()) != 0:
                continue
            portions = paragraph.createEnumeration()
            while portions.hasMoreElements():
                portion = portions.nextElement()
                if portion.TextPortionType == "Frame":
                    return portion.getStart(), portion.getEnd()
        raise InsertError("编号公式所在段落里没有公式对象，插入失败")

    @staticmethod
    def _fresh_paragraph(text, at):
        """Split `at`'s paragraph at `at` and return the start of the part after it,
        so what is inserted next lands in a paragraph of its own. A paragraph
        that is empty already (an empty document, a fresh line) is kept as is:
        splitting it would only leave an empty paragraph in front."""
        home = text.createTextCursorByRange(at)
        home.gotoStartOfParagraph(False)
        home.gotoEndOfParagraph(True)
        if home.getString() == "":
            return home.getStart()
        cursor = text.createTextCursorByRange(at)
        text.insertControlCharacter(cursor, PARAGRAPH_BREAK, False)
        return cursor.getStart()

    @staticmethod
    def _layout_display_paragraph(doc, text, anchor):
        """Make the paragraph around `anchor` a display paragraph: tab stops at the
        text area's centre and right edge, the paragraph left-aligned so the
        tab stops (not the alignment) place the equation and the number."""
        cursor = text.createTextCursorByRange(WriterGlue._paragraph_start(text, anchor))
        cursor.gotoEndOfParagraph(True)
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
        # The object names its own package entry (`StreamName` is `Obj100` for the first
        # one), so no frame-name mapping is needed.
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
