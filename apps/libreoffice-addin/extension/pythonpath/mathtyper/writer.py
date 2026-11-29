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
