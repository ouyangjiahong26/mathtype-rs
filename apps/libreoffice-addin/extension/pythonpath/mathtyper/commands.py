"""Insert and edit command flows.

Commands orchestrate the bridge and the UNO document port. Both are injected,
so this module stays importable without LibreOffice and the unit tests can
drive it with fakes.

Equations are MathType native objects (ADR 0005): inserting places a fresh
object the bridge builds, editing reads the object's compound file back
through the bridge, opens the editor on its LaTeX, and replaces the object
with the edited one. The compound file is read from the saved document, so an
edit on a document that has never been saved asks for a save first.

Numbering (ADR 0006) rides on the insert flow: a numbered insert places a
display equation whose number is a Writer number range field of the `MTEqn`
sequence, wrapped in a `ZEqnNum` bookmark; the reference flow lists the
numbered equations and inserts a reference field to the picked bookmark. The
names are shared with the Word side (`mt-numbering`) so a docx Writer exports
still reads as MathType numbering.
"""


import typing

from mathtyper.bridge import BridgeFailure, BridgeUnreachable


SEQUENCE_NAME = "MTEqn"
BOOKMARK_PREFIX = "ZEqnNum"


class NumberedEquation(typing.NamedTuple):
    """One numbered equation as the reference picker lists it: the number the
    document shows, the LaTeX preview, and the bookmark a reference points at."""

    number: str
    latex: str
    bookmark: str


class CommandError(Exception):
    """A command cannot proceed; `message` is the user-facing text."""

    def __init__(self, message):
        super().__init__(message)
        self.message = message


class ConvertReport:
    """What a document conversion did: how many Math objects became MathType
    objects, how many stayed, and why each of those stayed."""

    def __init__(self, converted=0, skipped=0, reasons=()):
        self.converted = converted
        self.skipped = skipped
        self.reasons = list(reasons)

    def summary(self):
        """The text shown after the run. Reasons are listed only when there are any."""
        text = "已转换 %d 个公式。" % self.converted
        if not self.skipped:
            return text
        lines = [text, "跳过 %d 个：" % self.skipped]
        lines.extend("  " + reason for reason in self.reasons)
        return "\n".join(lines)


def insert_flow(doc, bridge, writer, numbered=False, settings=None):
    """Open one editing session and insert the result as a MathType object.

    With `numbered`, the equation is a display equation with a number range
    field at the right tab stop and a `ZEqnNum` bookmark (ADR 0006); otherwise
    it lands inline where the user is typing. `settings`, when given, is the
    `(style, start)` the insert dialog collected; it is stored in the document
    right before the equation is placed, so the equation is numbered by it and
    a cancelled session leaves the document untouched.
    """
    latex = bridge.compose("")
    if latex is None:
        return
    if settings is not None:
        writer.write_numbering_settings(doc, settings[0], settings[1])
    at = writer.insertion_point(doc)
    if numbered:
        writer.insert_numbered_equation(doc, bridge, latex, at=at)
        return
    writer.insert_native_equation(doc, bridge, latex, at=at)


def insert_reference_flow(doc, bridge, writer, choose):
    """Let the user pick a numbered equation and insert a reference to it.

    `choose` receives the numbered equations (sorted by number, each with its
    LaTeX preview) and returns the picked one, or None on cancel. A document
    without numbered equations is refused with a hint rather than opening an
    empty dialog.
    """
    entries = writer.numbered_equations(doc, bridge)
    if not entries:
        raise CommandError("文档里没有带编号的公式，请先插入带编号的公式。")
    picked = choose(entries)
    if picked is None:
        return
    writer.insert_reference(doc, picked.bookmark, at=writer.insertion_point(doc))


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


def convert_document_flow(doc, bridge, writer, ask, tell=lambda message: None):
    """Replace every LibreOffice Math object in `doc` with a MathType object.

    The user confirms once, with the count of Math objects in the question; a
    refusal leaves the document untouched. Each object's content goes MathML ->
    LaTeX -> fresh MathType object at the old anchor, and the old object is then
    removed. Whatever fails on one object (its MathML export, the bridge refusing
    its content, the import placing no object) leaves that object where it is and
    the run goes on to the next, with the failure's text in the report; the summary
    is passed to `tell`. Only a bridge that cannot be reached aborts the run, since
    every remaining object would fail the same way.
    """
    maths = writer.math_objects(doc)
    if not maths:
        tell("文档里没有需要转换的 Math 公式。")
        return ConvertReport()
    if not ask("文档里有 %d 个 Math 公式，转换后可在 MathType 与 Word 里编辑，是否继续？" % len(maths)):
        return ConvertReport()
    report = ConvertReport()
    for index, obj in enumerate(maths, start=1):
        try:
            latex = bridge.latex_of_mathml(writer.mathml_of(doc, obj))
            writer.replace_native_equation(doc, obj, bridge, latex)
        except BridgeUnreachable:
            raise
        except Exception as failure:  # noqa: BLE001 (one object's failure, reported per object)
            report.skipped += 1
            report.reasons.append("公式 %d：%s" % (index, _text_of(failure)))
            continue
        report.converted += 1
    tell(report.summary())
    return report


def _text_of(failure):
    """A failure's user-facing text: BridgeError and CommandError carry one in
    `message`; anything else is its str()."""
    message = getattr(failure, "message", None)
    return message if isinstance(message, str) and message else str(failure)
