"""Command flows, one per command of the add-in's command surface (ADR 0007).

Commands orchestrate the bridge and the UNO document port. Both are injected,
so this module stays importable without LibreOffice and the unit tests can
drive it with fakes.

Equations are MathType native objects (ADR 0005): inserting places a fresh
object the bridge builds, editing reads the object's compound file back
through the bridge, opens the editor on its LaTeX, and replaces the object
with the edited one. The compound file is read from the saved document, so an
edit on a document that has never been saved asks for a save first.

An editing session outlives the command that opens it. The command returns as
soon as the editor is up, so the host stays usable for as long as the editor
is open, and what the session leaves to do runs when the editor closes: the
insert or the write-back, or a message when the document has changed
meanwhile.

Numbering (ADR 0006) rides on Writer's own field mechanism: a numbered insert
places a display equation whose number is a number range field of the `MTEqn`
sequence, wrapped in a `ZEqnNum` bookmark; a reference is a reference field to
that bookmark. The numbering style and start value live in the document's
user-defined properties. The names are shared with the Word side
(`mt-numbering`) so a docx Writer exports still reads as MathType numbering.

Document-level commands (reset equation preferences, batch convert, export
HTML) hand the bridge a docx copy of the open document: the bridge reads and
writes docx, and LibreOffice's own save keeps MathType objects intact
(ADR 0005), unlike WPS (ADR 0003).
"""

import functools
import typing
from collections import namedtuple

from mathtyper import i18n
from mathtyper.bridge import BridgeFailure, BridgeUnreachable


SEQUENCE_NAME = "MTEqn"
BOOKMARK_PREFIX = "ZEqnNum"


class NumberedEquation(typing.NamedTuple):
    """One numbered equation as the reference picker lists it: the number the
    document shows, the LaTeX preview, and the bookmark a reference points at."""

    number: str
    latex: str
    bookmark: str


Command = namedtuple("Command", "entry label flow")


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
        head = i18n.text("msg.converted_count", count=self.converted)
        if not self.skipped:
            return head
        lines = [head, i18n.text("msg.skipped_count", count=self.skipped)]
        lines.extend("  " + reason for reason in self.reasons)
        return "\n".join(lines)


def _session(bridge, seed, write):
    """Open one editing session and hand its result to `write`.

    The session outlives this call: the host stays usable while the editor is
    open, and `write` runs once the editor closes with an equation. A cancelled
    session writes nothing. A session that fails raises the failure where the
    completion runs, as a command raises its own, so the entry shows it alike.
    """
    bridge.compose(seed, lambda error, latex: _settled(error, latex, write))


def _settled(error, latex, write):
    """What a finished session leaves to do: raise its failure, write its
    equation, or nothing when it was cancelled."""
    if error is not None:
        raise error
    if latex is not None:
        write(latex)


def _write_later(doc, writer, change):
    """Run `change`, which closes an editing session. The document may have been
    closed while the editor was open: the result is then dropped with a message
    rather than written into a document that is gone."""
    if writer.is_closed(doc):
        raise CommandError(i18n.text("msg.document_closed"))
    change()


def insert_inline_equation_flow(doc, bridge, writer):
    """Open one editing session and insert the result as a MathType object at
    the caret, the one the user was at when the command ran: the host stays
    usable while the editor is open, so the caret may move meanwhile. A
    cancelled session leaves the document untouched."""
    at = writer.insertion_point(doc)
    _session(bridge, "", lambda latex: _write_later(
        doc, writer, functools.partial(writer.insert_native_equation, doc, bridge, latex, at=at)))


def insert_display_equation_flow(doc, bridge, writer):
    """Insert the session's result as a display equation: a paragraph of its own,
    the equation centred, at the caret the command ran at. A cancelled session
    leaves the document untouched."""
    at = writer.insertion_point(doc)
    _session(bridge, "", lambda latex: _write_later(
        doc, writer, functools.partial(writer.insert_display_equation, doc, bridge, latex, at=at)))


def insert_numbered_flow(doc, bridge, writer, side="right"):
    """Insert the session's result as a display equation with a number, on the
    given side, at the caret the command ran at. A cancelled session leaves the
    document untouched."""
    at = writer.insertion_point(doc)
    _session(bridge, "", lambda latex: _write_later(
        doc, writer,
        functools.partial(writer.insert_numbered_equation, doc, bridge, latex, at=at, side=side)))


def insert_numbered_right_flow(doc, bridge, writer):
    """Insert a display equation with its number on the right."""
    insert_numbered_flow(doc, bridge, writer, side="right")


def insert_numbered_left_flow(doc, bridge, writer):
    """Insert a display equation with its number on the left."""
    insert_numbered_flow(doc, bridge, writer, side="left")


def insert_chapter_break_flow(doc, bridge, writer):
    """Open a first-level heading at the caret: Writer's chapter list is what
    the `chapter` and `section` numbering styles restart under."""
    writer.insert_heading(doc, at=writer.insertion_point(doc), level=1)


def insert_section_break_flow(doc, bridge, writer):
    """Open a second-level heading at the caret (see `insert_chapter_break_flow`)."""
    writer.insert_heading(doc, at=writer.insertion_point(doc), level=2)


def modify_break_flow(doc, bridge, writer):
    """Rewrite or delete the chapter/section break before the caret.

    Writer's breaks are headings (ADR 0006): the chapter value belongs to the
    enclosing level-1 heading and the section value to the nearest level-2
    heading in the same chapter. The document's numbering style decides which
    fields the dialog shows; a plain-numbered document has no chapter or
    section values to modify."""
    from mathtyper import numbering

    style, _ = writer.read_numbering_settings(doc)
    if style == numbering.PLAIN:
        raise CommandError(i18n.text(
            "error.plain_style_has_no_breaks", settings=i18n.text("cmd.numbering_settings")))
    writer.ensure_break_numbering(doc, style)
    chapter, section = writer.current_break(doc)
    if chapter is None:
        raise CommandError(i18n.text(
            "error.no_chapter_section_heading",
            chapter=i18n.text("cmd.insert_chapter_break"),
            section=i18n.text("cmd.insert_section_break"),
        ))
    choice = writer.ask_break_edit(doc, chapter, section, style == numbering.SECTION)
    if choice is None:
        return
    new_chapter, new_section, delete = choice
    writer.apply_break(doc, new_chapter, new_section, delete)


def insert_cross_reference_flow(doc, bridge, writer):
    """Insert a reference to the latest numbered equation at the caret."""
    bookmark = writer.latest_numbered_equation(doc)
    if bookmark is None:
        raise CommandError(i18n.text(
            "error.no_numbered_equation_command",
            command=i18n.text("cmd.insert_cross_reference")))
    writer.insert_reference(doc, bookmark, at=writer.insertion_point(doc))


def insert_reference_flow(doc, bridge, writer, choose):
    """Let the user pick a numbered equation and insert a reference to it.

    `choose` receives the numbered equations (sorted by number, each with its
    LaTeX preview) and returns the picked one, or None on cancel. A document
    without numbered equations is refused with a hint rather than opening an
    empty dialog.
    """
    entries = writer.numbered_equations(doc, bridge)
    if not entries:
        raise CommandError(i18n.text("error.no_numbered_equation"))
    picked = choose(entries)
    if picked is None:
        return
    writer.insert_reference(doc, picked.bookmark, at=writer.insertion_point(doc))


def numbering_settings_flow(doc, bridge, writer):
    """Ask for the numbering style and start value and store them in the document.

    A dismissed dialog changes nothing. The settings apply to equations
    numbered from now on; existing numbers follow on the next field update.
    """
    style, start = writer.read_numbering_settings(doc)
    chosen = writer.ask_numbering_settings(doc, style, start)
    if chosen is None:
        return
    writer.write_numbering_settings(doc, *chosen)


def edit_equation_flow(doc, bridge, writer, open_edits=None):
    """Read the selected equation object, reopen the editor, write the result back.

    A cancelled session leaves the object untouched. The object's bytes live in
    the saved file, so a document without a location is refused with a hint to
    save first rather than silently editing nothing.

    The host stays usable while the editor is open. `open_edits` notes the
    objects with an editor open, and one that already has a session is left to
    it instead of getting a second editor. Whatever the user did to the
    document meanwhile is faced when the editor closes: a deleted object or a
    closed document gets the result dropped with a message, not written into.

    Without `open_edits` every call opens a session.
    """
    obj = writer.selected_equation(doc)
    if obj is None:
        raise CommandError(i18n.text(
            "error.select_equation_command", command=i18n.text("cmd.edit_equation")))
    if open_edits is not None and open_edits.is_open(doc, obj):
        return
    compound = writer.native_equation_bytes(doc, obj)
    if compound is None:
        raise CommandError(i18n.text("msg.save_before_edit"))
    try:
        latex = bridge.equation_of(compound)
    except BridgeFailure:
        raise CommandError(i18n.text("error.not_equation_edit")) from None
    if open_edits is not None:
        open_edits.open(doc, obj)

    def done(error, edited):
        def replace():
            if not writer.still_in(doc, obj):
                raise CommandError(i18n.text("msg.edit_object_removed"))
            writer.replace_native_equation(doc, obj, bridge, edited)

        if open_edits is not None:
            open_edits.release(doc, obj)
        _settled(error, edited, lambda _edited: _write_later(doc, writer, replace))

    bridge.compose(latex, done)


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
        tell(i18n.text("msg.no_math_to_convert"))
        return ConvertReport()
    if not ask(i18n.text("msg.convert_confirm", count=len(maths))):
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
            report.reasons.append(
                i18n.text("msg.convert_reason", index=index, detail=_text_of(failure)))
            continue
        report.converted += 1
    tell(report.summary())
    return report


def _text_of(failure):
    """A failure's user-facing text: BridgeError and CommandError carry one in
    `message`; anything else is its str()."""
    message = getattr(failure, "message", None)
    return message if isinstance(message, str) and message else str(failure)


def _selected_latex(doc, bridge, writer, purpose):
    """The LaTeX of the selected equation object, read through the bridge from
    the saved document. `purpose` is the command's message key, named in the
    messages."""
    obj = writer.selected_equation(doc)
    compound = writer.native_equation_bytes(doc, obj)
    if compound is None:
        raise CommandError(i18n.text("msg.save_before_command", command=i18n.text(purpose)))
    try:
        return bridge.equation_of(compound)
    except BridgeFailure:
        raise CommandError(
            i18n.text("error.not_equation_command", command=i18n.text(purpose))) from None


def selection_latex(doc, bridge, writer, purpose="cmd.equation_to_latex"):
    """The LaTeX behind the selection: the selected equation object's stream
    when one is selected, the selected text otherwise. Blank selections are
    refused with a message naming `purpose` (the command's message key)."""
    if writer.selected_equation(doc) is not None:
        return _selected_latex(doc, bridge, writer, purpose)
    selected = writer.selected_text(doc)
    if selected is None or selected.strip() == "":
        raise CommandError(i18n.text("error.select_equation_or_latex", command=i18n.text(purpose)))
    return selected.strip()


def copy_equation_flow(doc, bridge, writer):
    """Put the selected equation on the system clipboard in every format the
    bridge writes (MTEF, HTML with MathML and OMML, LaTeX, PNG)."""
    bridge.clipboard_write(selection_latex(doc, bridge, writer, "cmd.copy_equation"))


def equation_to_latex_flow(doc, bridge, writer):
    """Replace the selected equation object with its LaTeX source.

    When the selection is LaTeX text already, it is normalised through the
    bridge instead (the same reading the WPS and Word commands give it)."""
    obj = writer.selected_equation(doc)
    if obj is None:
        latex = selection_latex(doc, bridge, writer, "cmd.equation_to_latex")
        writer.replace_selection_with_text(doc, bridge.convert(latex.encode("utf-8"), "latex", "latex"))
        return
    writer.replace_object_with_text(
        doc, obj, _selected_latex(doc, bridge, writer, "cmd.equation_to_latex"))


def latex_to_equation_flow(doc, bridge, writer):
    """Replace the selected LaTeX text with a MathType equation object.

    The bridge checks the LaTeX first (a LaTeX-to-LaTeX conversion is the
    cheapest parse), so an invalid selection stays as it is. A selection that
    already holds an equation is refused, as on the Word side."""
    if writer.selected_equation(doc) is not None:
        raise CommandError(i18n.text("error.selection_is_equation"))
    latex = selection_latex(doc, bridge, writer, "cmd.latex_to_equation")
    try:
        canonical = bridge.convert(latex.encode("utf-8"), "latex", "latex")
    except BridgeFailure as error:
        raise CommandError(i18n.text("error.invalid_latex", detail=error.message)) from None
    writer.replace_selection_with_equation(doc, bridge, canonical)


def toggle_tex_flow(doc, bridge, writer):
    """TeX toggle: an equation becomes LaTeX, LaTeX becomes an equation."""
    if writer.selected_equation(doc) is not None:
        equation_to_latex_flow(doc, bridge, writer)
        return
    if (writer.selected_text(doc) or "").strip() == "":
        raise CommandError(i18n.text(
            "error.select_equation_or_latex", command=i18n.text("cmd.toggle_tex")))
    latex_to_equation_flow(doc, bridge, writer)


def export_png_flow(doc, bridge, writer):
    """Render the selected equation (object or LaTeX text) and write the PNG
    next to the document."""
    latex = selection_latex(doc, bridge, writer, "cmd.export_png")
    png = bridge.render_png(latex)
    path = _output_path(doc, writer, ".png", "cmd.export_png")
    writer.write_file(path, png)
    writer.show_message(doc, i18n.text("msg.png_exported", path=path))


def _output_path(doc, writer, suffix, purpose):
    """Where a result file goes: beside the document. A document that was never
    saved has no directory for the result, so the user is asked to save first.
    `purpose` is the command's message key, named in the message."""
    path = writer.output_path(doc, suffix)
    if path is None:
        raise CommandError(i18n.text("msg.save_before_document_command", command=i18n.text(purpose)))
    return path


def batch_convert_flow(doc, bridge, writer):
    """Convert every equation in the document to Office native equations.

    The bridge works on a docx copy of the open document and answers with the
    converted docx, which is written next to the original as `<名>-converted`
    and opened in a new window; the original stays as it is."""
    path = _output_path(doc, writer, "-converted.docx", "cmd.batch_convert")
    answer = bridge.batch(writer.docx_bytes(doc))
    if "docx" not in answer:
        raise CommandError(i18n.text("msg.no_converted_document"))
    report = answer.get("report", {})
    writer.write_file(path, answer["docx"])
    writer.open_document(path)
    writer.show_message(doc, i18n.text(
        "msg.batch_result",
        succeeded=report.get("succeeded", 0),
        skipped=len(report.get("failures", [])),
        path=path,
    ))


def export_html_flow(doc, bridge, writer):
    """Write the open document as one self-contained HTML page next to it."""
    path = _output_path(doc, writer, ".html", "cmd.export_html")
    writer.write_file(path, bridge.export_html(writer.docx_bytes(doc)))
    writer.show_message(doc, i18n.text("msg.html_exported", path=path))


def check_service_flow(doc, bridge, writer):
    """Report whether the local conversion bridge answers."""
    if not bridge.health():
        raise CommandError(i18n.text("error.service_down", url=bridge.base_url))
    writer.show_message(doc, i18n.text("msg.service_up", url=bridge.base_url))


def format_equations_flow(doc, bridge, writer):
    """Set the selected equation objects' preferences, or every equation
    object's, from a style preset, the clipboard formula, or the editor's
    new-equation preferences.

    The bridge works on a docx copy of the open document and answers with the
    rewritten docx and the per-item report. The copy is written beside the
    original as `<名>-formatted.docx` and opened; the original stays as it is.
    A selection with no equation object writes nothing.
    """
    path = _output_path(doc, writer, "-formatted.docx", "cmd.format_equations")
    choice = writer.ask_format_equations(doc)
    if choice is None:
        return
    scope, source, preset = choice
    docx = writer.docx_bytes(doc)
    parts = []
    if scope == "selection":
        try:
            parts = writer.selected_equations(doc, docx)
        except ValueError as error:
            raise CommandError(str(error))
        if not parts:
            writer.show_message(doc, i18n.text("msg.format_selection_empty"))
            return
    answer = bridge.format_equations(
        docx,
        preset=preset if source == "preset" else None,
        from_source=source if source != "preset" else None,
        parts=parts if scope == "selection" else None,
    )
    report = answer.get("report", {})
    failures = report.get("failures", [])
    skipped = answer.get("skipped", 0)
    skipped_note = i18n.text("msg.format_skipped_note", count=skipped) if skipped else ""
    if "docx" not in answer:
        if not report.get("total", 0):
            writer.show_message(doc, i18n.text("msg.no_equation_objects"))
        else:
            writer.show_message(doc, _failure_lines(
                i18n.text("msg.format_all_failed", count=report["total"]), failures))
        return
    writer.write_file(path, answer["docx"])
    writer.open_document(path)
    writer.show_message(doc, _failure_lines(
        i18n.text(
            "msg.format_result",
            succeeded=report.get("succeeded", 0),
            note=skipped_note,
            failed=len(failures),
            path=path,
        ),
        failures))


def _failure_lines(headline, failures):
    """A message headline followed by one line per failure, each with its
    ordinal, position and reason."""
    message = headline
    for failure in failures:
        message += i18n.text(
            "msg.failure_line",
            index=failure.get("index"),
            location=failure.get("location"),
            detail=failure.get("error"),
        )
    return message


# The command surface: every command's script entry name, its label's message
# key, and its flow. The label is not the shown text: reading it goes through
# `i18n.text(command.label)`, which answers in the system's language. The entry
# module exports the flows under the entry names, and Addons.xcu binds the same
# names, so this list is what the tests check the other two against. `entry` is
# the flow's name without `_flow`.
COMMANDS = [
    Command("insert_inline_equation", "cmd.insert_inline", insert_inline_equation_flow),
    Command("insert_display_equation", "cmd.insert_display", insert_display_equation_flow),
    Command("insert_numbered_right", "cmd.insert_numbered_right", insert_numbered_right_flow),
    Command("insert_numbered_left", "cmd.insert_numbered_left", insert_numbered_left_flow),
    Command("insert_chapter_break", "cmd.insert_chapter_break", insert_chapter_break_flow),
    Command("insert_section_break", "cmd.insert_section_break", insert_section_break_flow),
    Command("modify_break", "cmd.modify_break", modify_break_flow),
    Command("insert_cross_reference", "cmd.insert_cross_reference", insert_cross_reference_flow),
    Command("numbering_settings", "cmd.numbering_settings", numbering_settings_flow),
    Command("edit_equation", "cmd.edit_equation", edit_equation_flow),
    Command("copy_equation", "cmd.copy_equation", copy_equation_flow),
    Command("latex_to_equation", "cmd.latex_to_equation", latex_to_equation_flow),
    Command("equation_to_latex", "cmd.equation_to_latex", equation_to_latex_flow),
    Command("toggle_tex", "cmd.toggle_tex", toggle_tex_flow),
    Command("export_png", "cmd.export_png", export_png_flow),
    Command("format_equations", "cmd.format_equations", format_equations_flow),
    Command("batch_convert", "cmd.batch_convert", batch_convert_flow),
    Command("export_html", "cmd.export_html", export_html_flow),
    Command("check_service", "cmd.check_service", check_service_flow),
]

# The built-in style presets the reset command offers: the bridge's ids and the
# labels' message keys (resolved with `i18n.text` where the dialog lists them).
# The bridge owns the presets themselves.
STYLE_PRESETS = (
    ("default", "preset.default"),
    ("classic", "preset.classic"),
    ("compact", "preset.compact"),
    ("large-print", "preset.large_print"),
)

# The same commands in their toolbar and menu groups, in order; each group name
# is a message key (`i18n.text` resolves it).
GROUPED_COMMANDS = [
    ("group.insert", [c for c in COMMANDS[0:4]]),
    ("group.numbering", [c for c in COMMANDS[4:9]]),
    ("group.edit_convert", [c for c in COMMANDS[9:15]]),
    ("group.document", [c for c in COMMANDS[15:18]]),
    ("group.service", [c for c in COMMANDS[18:19]]),
]

# Commands only this host offers, after the shared surface in the menu: a Math
# object has no counterpart in Word or WPS, and the reference picker is a
# richer alternative to the shared cross-reference.
HOST_COMMANDS = [
    Command("convert_document_equations", "cmd.convert_document", convert_document_flow),
    Command("insert_reference", "cmd.insert_reference", insert_reference_flow),
]

# The icon of each shared entry, the same file the WPS ribbon uses.
ICONS = {
    "insert_inline_equation": "insert_inline.png",
    "insert_display_equation": "insert_display.png",
    "insert_numbered_right": "insert_numbered_right.png",
    "insert_numbered_left": "insert_numbered_left.png",
    "insert_chapter_break": "chapter_break.png",
    "insert_section_break": "section_break.png",
    "modify_break": "modify_break.png",
    "insert_cross_reference": "cross_reference.png",
    "numbering_settings": "numbering_settings.png",
    "edit_equation": "edit_equation.png",
    "copy_equation": "copy_equation.png",
    "latex_to_equation": "to_equation.png",
    "equation_to_latex": "to_latex.png",
    "toggle_tex": "toggle.png",
    "export_png": "export_png.png",
    "format_equations": "format_equations.png",
    "batch_convert": "batch_convert.png",
    "export_html": "export_html.png",
    "check_service": "check_bridge.png",
}
