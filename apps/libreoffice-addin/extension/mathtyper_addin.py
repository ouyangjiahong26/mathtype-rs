"""Script entry points for the mathtype-rs LibreOffice add-in.

The Python script provider injects XSCRIPTCONTEXT as a module global, so
nothing in this module is importable outside LibreOffice; all logic lives in
the mathtyper package and is tested directly.

The mathtyper imports stay inside the functions: registration (unopkg) runs
this module before the extension's pythonpath/ directory is on sys.path, and
a top-level import would fail the install.

Double-click takeover (ADR 0005): a double-click on an embedded object does
not go through the frame's dispatch chain, and LibreOffice answers the
activation of an unknown CLSID with a "cannot activate" dialog. The controller's
`XMouseClickHandler` sees the second click before the host acts on it; when the
selection by then spans an equation object, the takeover consumes the click and
runs the edit command. Everything else passes through. Handlers are installed
when a document gains focus or finishes loading (OnFocus, OnLoadFinished).
"""


def insert_equation(*args):
    from mathtyper import commands

    _run(commands.insert_flow)


def edit_equation(*args):
    from mathtyper import commands

    _run(commands.edit_flow)


def _run(flow):
    from mathtyper.bridge import Bridge
    from mathtyper.writer import WriterGlue

    context = XSCRIPTCONTEXT.getComponentContext()
    document = XSCRIPTCONTEXT.getDocument()
    try:
        flow(document, Bridge(), WriterGlue(context))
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

            commands.edit_flow(document, Bridge(), WriterGlue(XSCRIPTCONTEXT.getComponentContext()))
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
    try:
        import uno

        window = document.getCurrentController().getFrame().getContainerWindow()
        toolkit = context.ServiceManager.createInstanceWithContext(
            "com.sun.star.awt.Toolkit", context)
        box = toolkit.createMessageBox(
            window, uno.Enum("com.sun.star.awt.MessageBoxType", "ERRORBOX"),
            0, "mathtype-rs", message,
        )
        box.execute()
    except Exception:  # noqa: BLE001 (no window in headless runs; never swallow)
        print("mathtype-rs: " + message)


# Script provider convention: the tuple of functions callable from documents.
g_exportedScripts = (insert_equation, edit_equation, install_double_click_takeover, edit_runs, probe_takeover)
