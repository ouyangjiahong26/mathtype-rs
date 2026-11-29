"""Double-click takeover for equation objects (ADR 0005).

LibreOffice has no per-object double-click hook an extension can subscribe to,
and it answers the activation of an unknown-CLSID object with a "cannot
activate" dialog. A double-click on the object does not go through the frame's
dispatch chain either (verified against the real UI: no `.uno:Open` is asked
for); what the controller does offer is `XMouseClickHandler`, which sees every
button press with its click count and position before the host acts on it.

The takeover claims exactly one case: the second click of a double-click whose
position the controller maps to an equation object. That press is consumed (the
host never sees the activation), the edit command runs, and the matching release
is consumed too so the host does not finish a half-delivered gesture. Every
other event passes through.

Importable without UNO: with python3-uno the handler is a proper UNO object,
without it the same methods run on a plain class for the unit tests. The
collaborators, "which object is at this position" and "run the edit", are
injected.
"""

try:  # pragma: no cover - depends on the interpreter, not the code under test
    import unohelper
    from com.sun.star.awt import XMouseClickHandler

    _BASES = (unohelper.Base, XMouseClickHandler)
except ImportError:  # python3 without python3-uno
    _BASES = ()


class Takeover(*_BASES):
    """One controller's click handler.

    `equation_at(x, y)` answers the equation object under the view position, or
    None; `edit(obj)` runs the edit command on it.
    """

    def __init__(self, equation_at, edit):
        self.equation_at = equation_at
        self.edit = edit
        # The position of the double-click press we consumed, so the release that
        # ends the same gesture is consumed as well.
        self.claimed = None
        self.controller = None

    def mousePressed(self, event):  # noqa: D401 - UNO name
        if event.ClickCount != 2:
            return False
        obj = self.equation_at(event.X, event.Y)
        if obj is None:
            return False
        self.claimed = (event.X, event.Y)
        self.edit(obj)
        return True

    def mouseReleased(self, event):  # noqa: D401 - UNO name
        if self.claimed is None:
            return False
        claimed, self.claimed = self.claimed, None
        # Only the release that belongs to the claimed press is swallowed; a release
        # elsewhere (a drag that ended somewhere else) goes on to the host.
        return abs(event.X - claimed[0]) <= 4 and abs(event.Y - claimed[1]) <= 4

    def disposing(self, event):  # noqa: D401 - UNO name
        self.controller = None
