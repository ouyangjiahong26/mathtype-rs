"""Script entry points for the mathtype-rs LibreOffice add-in.

One entry per command of the command surface (ADR 0007): the toolbar and the
Tools submenu of Addons.xcu dispatch each to the like-named function here, and
each function runs the like-named flow of mathtyper.commands on the script
context's document. The order of COMMAND_ENTRIES is the order of the toolbar.
Two entries serve commands only this host offers (see `commands.HOST_COMMANDS`).

The Python script provider injects XSCRIPTCONTEXT as a module global, so
nothing in this module is importable outside LibreOffice; all logic lives in
the mathtyper package and is tested directly.

The mathtyper imports stay inside the functions: registration (unopkg) runs
this module before the extension's pythonpath/ directory is on sys.path, and
a top-level import would fail the install.

Menu commands: insert opens one editing session; edit reopens the selected
equation; convert replaces every LibreOffice Math object in the document with a
MathType object after a confirmation that names the count, and reports the
outcome (#155); insert reference picks a numbered equation and inserts a
reference field to it.

Double-click takeover (ADR 0005): a double-click on an embedded object does
not go through the frame's dispatch chain, and LibreOffice answers the
activation of an unknown CLSID with a "cannot activate" dialog. The controller's
`XMouseClickHandler` sees the second click before the host acts on it; when the
selection by then spans an equation object, the takeover consumes the click and
runs the edit command. Everything else passes through. Handlers are installed
when a document gains focus or finishes loading (OnFocus, OnLoadFinished).
"""


def _run_command(name, *args):
    """Run the flow named `name` in mathtyper.commands (`<name>_flow`) on the
    script context's document. Every entry point below goes through here, so
    each is a one-liner and the list stays the same length as the command
    surface (ADR 0007)."""
    from mathtyper import commands

    _run(getattr(commands, name + "_flow"))


def _run(flow):
    from mathtyper.bridge import Bridge
    from mathtyper.writer import WriterGlue

    context = XSCRIPTCONTEXT.getComponentContext()
    document = XSCRIPTCONTEXT.getDocument()
    try:
        flow(document, Bridge(), WriterGlue(context))
    except Exception as error:  # noqa: BLE001 (surfaced to the user)
        _show_error(context, document, _message_of(error))


def insert_inline_equation(*args):
    _run_command("insert_inline_equation")


def insert_display_equation(*args):
    _run_command("insert_display_equation")


def insert_numbered_right(*args):
    _run_command("insert_numbered_right")


def insert_numbered_left(*args):
    _run_command("insert_numbered_left")


def insert_chapter_break(*args):
    _run_command("insert_chapter_break")


def insert_section_break(*args):
    _run_command("insert_section_break")


def modify_break(*args):
    _run_command("modify_break")


def insert_cross_reference(*args):
    _run_command("insert_cross_reference")


def numbering_settings(*args):
    _run_command("numbering_settings")


def edit_equation(*args):
    _run_command("edit_equation")


def copy_equation(*args):
    _run_command("copy_equation")


def latex_to_equation(*args):
    _run_command("latex_to_equation")


def equation_to_latex(*args):
    _run_command("equation_to_latex")


def toggle_tex(*args):
    _run_command("toggle_tex")


def export_png(*args):
    _run_command("export_png")


def format_equations(*args):
    _run_command("format_equations")


def batch_convert(*args):
    _run_command("batch_convert")


def export_html(*args):
    _run_command("export_html")


def check_service(*args):
    _run_command("check_service")


def convert_document_equations(*args):
    from mathtyper import commands

    context = XSCRIPTCONTEXT.getComponentContext()
    document = XSCRIPTCONTEXT.getDocument()
    try:
        from mathtyper.bridge import Bridge
        from mathtyper.writer import WriterGlue

        commands.convert_document_flow(
            document, Bridge(), WriterGlue(context),
            ask=lambda message: _ask(context, document, message),
            tell=lambda message: _show_info(context, document, message),
        )
    except Exception as error:  # noqa: BLE001 (surfaced to the user)
        _show_error(context, document, _message_of(error))


def insert_reference(*args):
    """The insert-reference command: list the numbered equations, insert a
    reference to the one the user picks (ADR 0006)."""
    from mathtyper import commands
    from mathtyper.bridge import Bridge
    from mathtyper.dialog_windows import choose_equation
    from mathtyper.writer import WriterGlue

    context = XSCRIPTCONTEXT.getComponentContext()
    document = XSCRIPTCONTEXT.getDocument()
    try:
        commands.insert_reference_flow(document, Bridge(), WriterGlue(context),
                                       lambda entries: choose_equation(context, document, entries))
    except Exception as error:  # noqa: BLE001 (surfaced to the user)
        _show_error(context, document, _message_of(error))


def install_double_click_takeover(*args):
    """Bound to the application's OnFocus and OnLoadFinished events.

    The event binder passes a DocumentEvent whose `Source` is the document that
    gained focus or finished loading; the script context has no "current
    document" at that moment, so the document comes from the event. An event
    without a usable document (a frame going away) is ignored. Each controller
    gets one mouse-click handler: the second click of a double-click whose
    selection is an equation object runs the edit command instead of the host's
    (doomed) activation.
    """
    from mathtyper.takeover import Takeover
    from mathtyper.writer import WriterGlue

    event = args[0] if args else None
    document = getattr(event, "Source", None)
    controller = document.getCurrentController() if document is not None else None
    if controller is None:
        return
    context = XSCRIPTCONTEXT.getComponentContext()
    _takeovers[:] = [takeover for takeover in _takeovers if _controller_alive(takeover.controller)]
    if any(takeover.controller is controller for takeover in _takeovers):
        return
    writer = WriterGlue(context)

    def equation_at(x, y):
        # By the second click the host has selected the object under the pointer. It is
        # an equation only if its stored compound file says so; anything else (a chart,
        # a spreadsheet, an object not yet saved) passes through to the host.
        try:
            obj = writer.selected_equation(document, touching=False)
            if obj is None or not writer.is_equation(document, obj):
                return None
            return obj
        except Exception:  # noqa: BLE001 (no controller while closing)
            return None

    takeover = Takeover(equation_at, _run_edit_for(document))
    takeover.controller = controller
    controller.addMouseClickHandler(takeover)
    _takeovers.append(takeover)


def _controller_alive(controller):
    try:
        controller.getFrame()
        return True
    except Exception:  # noqa: BLE001 (disposed controller)
        return False


def _run_edit_for(document):
    def run(obj):
        global _edit_runs
        _edit_runs += 1
        try:
            from mathtyper import commands
            from mathtyper.bridge import Bridge
            from mathtyper.writer import WriterGlue

            commands.edit_equation_flow(document, Bridge(), WriterGlue(XSCRIPTCONTEXT.getComponentContext()))
        except Exception as error:  # noqa: BLE001 (surfaced to the user)
            _show_error(XSCRIPTCONTEXT.getComponentContext(), document, _message_of(error))
    return run


_takeovers = []
_edit_runs = 0


def edit_runs(*args):
    """How many times the takeovers ran the edit command. The module lives inside
    LibreOffice, so tests read this through the script provider."""
    return _edit_runs


def probe_takeover(*args):
    """The last installed handler, for tests that drive it with a real MouseEvent."""
    return _takeovers[-1] if _takeovers else None


def _message_of(error):
    message = getattr(error, "message", None)
    return message if isinstance(message, str) and message else str(error)


def _show_error(context, document, message):
    _message_box(context, document, "ERRORBOX", message)


def _show_info(context, document, message):
    _message_box(context, document, "INFOBOX", message)


def _ask(context, document, message):
    """A yes/no question, No being the default; True when the user answers Yes."""
    result = _message_box(context, document, "QUERYBOX", message,
                          "BUTTONS_YES_NO | DEFAULT_BUTTON_NO")
    return result == "YES"


def _message_box(context, document, kind, message, buttons="BUTTONS_OK"):
    """Show a message box over the document window and return the name of the button
    the user pressed ("OK", "YES", "NO", "CANCEL"), read from the type library's
    `MessageBoxResults` rather than a table of numbers kept here. Without a window
    (headless runs) the message goes to stdout and the answer is the dialog's
    default: OK for a plain notice, NO for a question, so nothing is ever confirmed
    by a missing window."""
    try:
        import uno

        window = document.getCurrentController().getFrame().getContainerWindow()
        toolkit = context.ServiceManager.createInstanceWithContext(
            "com.sun.star.awt.Toolkit", context)
        flags = 0
        for name in buttons.split("|"):
            flags |= uno.getConstantByName("com.sun.star.awt.MessageBoxButtons." + name.strip())
        results = {
            uno.getConstantByName("com.sun.star.awt.MessageBoxResults." + name): name
            for name in ("CANCEL", "OK", "YES", "NO")
        }
        box = toolkit.createMessageBox(
            window, uno.Enum("com.sun.star.awt.MessageBoxType", kind),
            flags, "mathtype-rs", message,
        )
        return results.get(box.execute(), "CANCEL")
    except Exception:  # noqa: BLE001 (no window in headless runs; never swallow)
        print("mathtype-rs: " + message)
        return "NO" if "YES_NO" in buttons else "OK"


# Script provider convention: the tuple of functions callable from documents. The
# command entries come first, in the order of the toolbar and menu (ADR 0007),
# then the host-only commands and the takeover helpers.
COMMAND_ENTRIES = (
    insert_inline_equation, insert_display_equation, insert_numbered_right, insert_numbered_left,
    insert_chapter_break, insert_section_break, modify_break, insert_cross_reference,
    numbering_settings, edit_equation, copy_equation, latex_to_equation, equation_to_latex,
    toggle_tex, export_png, format_equations, batch_convert, export_html, check_service,
)

g_exportedScripts = COMMAND_ENTRIES + (
    convert_document_equations, insert_reference,
    install_double_click_takeover, edit_runs, probe_takeover,
)
