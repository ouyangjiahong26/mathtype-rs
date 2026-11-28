"""UNO glue between the add-in and LibreOffice Math objects.

Every function here sticks to the paths verified by the triage probes: a
MathML file loads as a Math document whose internal formula text we read, an
embedded Math object exports MathML through its own filter, and Math objects
survive a document save/reload. Nothing else about Math objects is relied on.
"""

import tempfile
from pathlib import Path

import uno

from mathtyper.mmlutil import strip_semantics, to_default_namespace

# CLSID of the LibreOffice Math embedded object.
MATH_CLSID = "078B7ABA-54FC-457F-8551-6147e776a997"

MATHML_FILTER = "MathML XML (Math)"

AS_CHARACTER = uno.Enum("com.sun.star.text.TextContentAnchorType", "AS_CHARACTER")


def _prop(name, value):
    from com.sun.star.beans import PropertyValue

    p = PropertyValue()
    p.Name = name
    p.Value = value
    return p


class WriterGlue:
    """Document operations. One instance per soffice context."""

    def __init__(self, ctx):
        self.ctx = ctx
        self.smgr = ctx.ServiceManager
        self.desktop = self.smgr.createInstanceWithContext(
            "com.sun.star.frame.Desktop", ctx)

    def mathml_to_formula_text(self, mathml_bytes):
        """Import MathML into a throwaway Math doc and read its internal text."""
        content = to_default_namespace(mathml_bytes.decode("utf-8"))
        with tempfile.TemporaryDirectory(prefix="mt-addin-mml-") as directory:
            path = Path(directory) / "equation.mml"
            path.write_text(content, encoding="utf-8")
            doc = self.desktop.loadComponentFromURL(
                path.as_uri(), "_blank", 0, (_prop("Hidden", True),))
            try:
                return doc.Formula
            finally:
                doc.close(False)

    def insert_math_object(self, doc, formula_text):
        """Insert one Math object carrying `formula_text` at the cursor."""
        text = doc.getText()
        cursor = text.createTextCursor()
        obj = doc.createInstance("com.sun.star.text.TextEmbeddedObject")
        obj.setPropertyValue("CLSID", MATH_CLSID)
        obj.AnchorType = AS_CHARACTER
        text.insertTextContent(cursor, obj, True)
        obj.EmbeddedObject.Component.Formula = formula_text
        return obj

    def selected_math(self, doc):
        """The Math object under the selection or caret, or None.

        A Math object is found by comparing each formula object's anchor range
        against the selection ranges: the anchor sits inside the selection
        when both comparisons place it between the selection's start and end.
        A collapsed caret counts as touching the object when the anchor lies
        within one character of the caret on either side, so editing stays
        forgiving; the probe moves the caret one step and repeats the
        containment check. A text selection away from every object answers
        None, which the command flow turns into a hint.
        """
        controller = doc.getCurrentController()
        if controller is None:
            return None
        selection = controller.getSelection()
        if selection is None:
            return None
        text = doc.getText()
        count = selection.getCount() if hasattr(selection, "getCount") else 0
        objects = doc.getEmbeddedObjects()
        for index in range(objects.Count):
            obj = objects.getByIndex(index)
            if not _is_math_object(obj):
                continue
            anchor = obj.getAnchor()
            # A selection without a count is a plain cursor-like object; it is
            # still worth checking against each anchor, hence max(count, 1).
            for scope in range(max(count, 1)):
                chosen = selection.getByIndex(scope) if count else selection
                if _range_touches_anchor(text, chosen, anchor):
                    return obj
        return None

    def export_object_mathml(self, obj):
        """Export the object's formula as Presentation MathML bytes.

        LibreOffice wraps the body in <semantics> with a StarMath annotation,
        which the bridge rejects; the wrapper comes off here.
        """
        with tempfile.TemporaryDirectory(prefix="mt-addin-mml-") as directory:
            path = Path(directory) / "equation.mml"
            obj.EmbeddedObject.Component.storeToURL(
                path.as_uri(), (_prop("FilterName", MATHML_FILTER),))
            content = strip_semantics(path.read_text(encoding="utf-8"))
            return content.encode("utf-8")

    def update_object_formula(self, obj, formula_text):
        obj.EmbeddedObject.Component.Formula = formula_text


def _is_math_object(obj):
    try:
        component = obj.Component
    except Exception:  # noqa: BLE001 (object not yet loaded)
        return False
    return component is not None and component.supportsService(
        "com.sun.star.formula.FormulaProperties"
    )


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
