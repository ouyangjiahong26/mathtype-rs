"""Insert and edit command flows.

Commands orchestrate the bridge and the UNO document port. Both are injected,
so this module stays importable without LibreOffice and the unit tests can
drive it with fakes.
"""


class CommandError(Exception):
    """A command cannot proceed; `message` is the user-facing text."""

    def __init__(self, message):
        super().__init__(message)
        self.message = message


def insert_flow(doc, bridge, writer):
    """Open one editing session and insert the result as a Math object.

    A cancelled session leaves the document untouched.
    """
    latex = bridge.compose("")
    if latex is None:
        return
    mathml = bridge.convert(latex.encode("utf-8"), "latex", "mathml")
    formula_text = writer.mathml_to_formula_text(mathml.encode("utf-8"))
    writer.insert_math_object(doc, formula_text)


def edit_flow(doc, bridge, writer):
    """Read the selected Math object, reopen the editor, write the result back.

    A cancelled session leaves the object untouched. Raising CommandError when
    the selection is not a Math object keeps the bridge from being consulted
    with nothing to edit.
    """
    obj = writer.selected_math(doc)
    if obj is None:
        raise CommandError(
            "请先在文档中选中一个公式对象，再执行「编辑公式」。"
        )
    mathml = writer.export_object_mathml(obj)
    latex = bridge.convert(mathml, "mathml", "latex")
    edited = bridge.compose(latex)
    if edited is None:
        return
    new_mathml = bridge.convert(edited.encode("utf-8"), "latex", "mathml")
    formula_text = writer.mathml_to_formula_text(new_mathml.encode("utf-8"))
    writer.update_object_formula(obj, formula_text)
