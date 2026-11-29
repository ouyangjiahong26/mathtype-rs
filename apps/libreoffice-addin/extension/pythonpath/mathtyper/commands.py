"""Insert and edit command flows.

Commands orchestrate the bridge and the UNO document port. Both are injected,
so this module stays importable without LibreOffice and the unit tests can
drive it with fakes.

Equations are MathType native objects (ADR 0005): inserting places a fresh
object the bridge builds, editing reads the object's compound file back
through the bridge, opens the editor on its LaTeX, and replaces the object
with the edited one. The compound file is read from the saved document, so an
edit on a document that has never been saved asks for a save first.
"""


from mathtyper.bridge import BridgeFailure


class CommandError(Exception):
    """A command cannot proceed; `message` is the user-facing text."""

    def __init__(self, message):
        super().__init__(message)
        self.message = message


def insert_flow(doc, bridge, writer):
    """Open one editing session and insert the result as a MathType object.

    A cancelled session leaves the document untouched.
    """
    latex = bridge.compose("")
    if latex is None:
        return
    writer.insert_native_equation(doc, bridge, latex, at=writer.insertion_point(doc))


def edit_flow(doc, bridge, writer):
    """Read the selected equation object, reopen the editor, write the result back.

    A cancelled session leaves the object untouched. The object's bytes live in
    the saved file, so a document without a location is refused with a hint to
    save first rather than silently editing nothing.
    """
    obj = writer.selected_equation(doc)
    if obj is None:
        raise CommandError("请先在文档中选中一个公式对象，再执行“编辑公式”。")
    compound = writer.native_equation_bytes(doc, obj)
    if compound is None:
        raise CommandError("公式对象要从未保存的文档中读取，请先保存文档再编辑公式。")
    try:
        latex = bridge.equation_of(compound)
    except BridgeFailure:
        raise CommandError("选中的对象不是 mathtype 公式对象，无法用 mathtype-rs 编辑。") from None
    edited = bridge.compose(latex)
    if edited is None:
        return
    writer.replace_native_equation(doc, obj, bridge, edited)
