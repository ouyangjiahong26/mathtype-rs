"""What outlives one command call: the editing sessions the add-in has open.

Opening the editor no longer keeps the command running until the editor closes
(that held the host's own thread for the whole session), so whatever has to
hold for a session's duration lives here instead of on the command's stack.
"""


class OpenEdits:
    """The equation objects that have an editor open, each with its document.

    The host stays usable while an editor is open, so the same object can be
    asked for again before its editor closes: a double-click on it, or the edit
    command with it selected. A second editor on one object would work on the
    object that the first session's write-back replaces, so the object is left
    to the session already open on it. An entry lasts until that session ends,
    whatever its outcome.
    """

    def __init__(self):
        self._open = []

    def is_open(self, doc, obj):
        """Whether an editor is already open on `obj` of `doc`."""
        return any(open_doc == doc and open_obj == obj for open_doc, open_obj in self._open)

    def open(self, doc, obj):
        """Note a session opening on `obj` of `doc`."""
        self._open.append((doc, obj))

    def release(self, doc, obj):
        """Forget the session on `obj` of `doc`, which may then be edited again."""
        self._open = [(open_doc, open_obj) for open_doc, open_obj in self._open
                      if not (open_doc == doc and open_obj == obj)]
