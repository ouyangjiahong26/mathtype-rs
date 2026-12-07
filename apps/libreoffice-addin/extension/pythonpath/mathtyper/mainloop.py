"""Hand work back to LibreOffice's main loop thread from another thread.

The main loop thread is the one that handles input, and the only one the
add-in touches the document on. An editing session waits on a thread of its
own for as long as the editor stays open: waiting on the main loop thread
instead showed the host as not responding for the whole session. What the
session leaves to do is posted back to that thread through
`com.sun.star.awt.AsyncCallback`. Posting is safe from any thread and does not
wait for the office lock, and the callback runs the next time the main loop
processes events.

Importable without UNO: with python3-uno the callback is a proper UNO object,
without it the same class runs on a plain base for the unit tests.
"""

try:  # pragma: no cover - depends on the interpreter, not the code under test
    import unohelper
    from com.sun.star.awt import XCallback

    _BASES = (unohelper.Base, XCallback)
except ImportError:  # python3 without python3-uno
    _BASES = ()


class _Callback(*_BASES):
    def __init__(self, action):
        self.action = action

    def notify(self, data):  # noqa: D401 - UNO name
        self.action()


def main_loop_deliver(context):
    """A `deliver` for `Bridge`: each callable it is handed runs on the main
    loop thread."""
    service = context.ServiceManager.createInstanceWithContext(
        "com.sun.star.awt.AsyncCallback", context)

    def deliver(action):
        service.addCallback(_Callback(action), None)

    return deliver
