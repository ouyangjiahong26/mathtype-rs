"""Test helper for the headless UNO tests, installed into the profile's user
Scripts directory like the entry module.

The toolbar and the double-click handler run on LibreOffice's main loop
thread, the one that handles input. A script invoked over a UNO connection
runs on a connection thread instead, so this helper puts a script on the main
loop thread the way the UI does, through `com.sun.star.awt.AsyncCallback`, and
reports whether it has returned. A callback posted the same way tells whether
the main loop is still processing events.
"""

import threading

import unohelper
from com.sun.star.awt import XCallback

_state = {"returned": None, "probes": 0, "thread": None}


class _Callback(unohelper.Base, XCallback):
    def __init__(self, action):
        self.action = action

    def notify(self, data):  # noqa: D401 - UNO name
        self.action()


def _service():
    context = XSCRIPTCONTEXT.getComponentContext()
    return context.ServiceManager.createInstanceWithContext(
        "com.sun.star.awt.AsyncCallback", context)


def _post(action):
    """Run `action` on the main loop thread and record that it returned."""

    def run():
        _state["thread"] = threading.get_ident()
        try:
            action()
        finally:
            _state["returned"] = True

    _state["returned"] = False
    _service().addCallback(_Callback(run), None)


def on_main_loop(url, args):
    """Invoke the script at `url` with `args` on the main loop thread. Returns at once."""
    context = XSCRIPTCONTEXT.getComponentContext()
    factory = context.ServiceManager.createInstanceWithContext(
        "com.sun.star.script.provider.MasterScriptProviderFactory", context)
    script = factory.createScriptProvider("").getScript(url)
    _post(lambda: script.invoke(tuple(args), (), ()))


def click(handler):
    """Hand a double-click press to a mouse-click handler on the main loop
    thread, the way the UI calls the double-click takeover."""
    import uno

    pressed = uno.createUnoStruct("com.sun.star.awt.MouseEvent")
    pressed.X, pressed.Y, pressed.ClickCount, pressed.Buttons = 10, 20, 2, 1
    _post(lambda: handler.mousePressed(pressed))


def probe():
    """Post a callback to the main loop thread; `state` counts the ones delivered."""
    _service().addCallback(_Callback(lambda: _state.__setitem__("probes", _state["probes"] + 1)), None)


def state():
    """Whether the last script given to `on_main_loop` returned, how many probe
    callbacks the main loop delivered, and the thread the script ran on."""
    return _state["returned"], _state["probes"], _state["thread"]
