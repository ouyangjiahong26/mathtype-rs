"""Script entry points for the mathtype-rs LibreOffice add-in.

The Python script provider injects XSCRIPTCONTEXT as a module global, so
nothing in this module is importable outside LibreOffice; all logic lives in
the mathtyper package and is tested directly.

The mathtyper imports stay inside the functions: registration (unopkg) runs
this module before the extension's pythonpath/ directory is on sys.path, and
a top-level import would fail the install.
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


def _message_of(error):
    message = getattr(error, "message", None)
    return message if isinstance(message, str) and message else str(error)


def _show_error(context, document, message):
    try:
        import uno

        window = document.CurrentController.Frame.ContainerWindow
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
g_exportedScripts = (insert_equation, edit_equation)
