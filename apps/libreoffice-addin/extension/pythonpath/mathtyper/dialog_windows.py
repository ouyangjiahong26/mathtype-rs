"""Dialogs built from UNO toolkit windows (ADR 0006, ADR 0007).

Four dialogs serve commands: the numbering settings dialog asks which style
and start value the document uses, the reference dialog lists the numbered
equations for the user to pick one, the format dialog asks the range and
baseline for “格式化公式”, and the break dialog edits a chapter break. All are
built from `com.sun.star.awt` windows so they run inside any LibreOffice, and
all return plain values so the command flows stay testable with fakes. What a
confirmed dialog stands for is parsed in `dialogs`, which is pure Python; this
module needs UNO.

Every window was verified by probe against LibreOffice 26.2: a `dialog` is
a TOP-class window that answers `XDialog.execute()`; `pushbutton`, `fixedtext`,
`edit` and `listbox` are SIMPLE-class windows created with the
dialog as parent; the list box's items are added with `addItem` (not
`addEntry`) and read back with `getSelectedItemPos`. Headless LibreOffice
cannot run the modal loop, so the tests build and dispose the dialogs and
replace `execute`.
"""

import uno
import unohelper
from com.sun.star.awt import XActionListener, XWindowListener

from mathtyper import dialogs, i18n, numbering

_OK, _CANCEL, _DELETE = dialogs._OK, dialogs._CANCEL, dialogs._DELETE


def ask_numbering_settings(ctx, document, style, start):
    """Ask for the document's numbering style and start value (the shared
    “公式编号设置” command). Returns `(style, start)`, or None on cancel; the
    dialog opens with the document's stored settings."""
    dialog = _Dialog(ctx, document, i18n.text("cmd.numbering_settings"), 300, 110)
    try:
        dialog.label(i18n.text("dialog.numbering.style"), 10, 14)
        styles = dialog.control("listbox", 80, 10, 200, 64)
        for _style, label in numbering.STYLE_LABELS:
            styles.addItem(i18n.text(label), styles.getItemCount())
        styles.selectItemPos(numbering.STYLES.index(style), True)
        dialog.label(i18n.text("dialog.numbering.start"), 10, 82)
        start_edit = dialog.control("edit", 80, 78, 60, 24, text=str(start))
        ok = dialog.control("pushbutton", 150, 78, 70, 24, label=i18n.text("dialog.ok"))
        cancel = dialog.control("pushbutton", 230, 78, 60, 24, label=i18n.text("dialog.cancel"))
        dialog.on_command(ok, _OK)
        dialog.on_command(cancel, _CANCEL)
        if dialog.execute() != _OK:
            return None
        return dialogs.settings_result(styles.getSelectedItemPos(), start_edit.getText(), style, start)
    finally:
        dialog.dispose()


def ask_format_equations(ctx, document, presets):
    """Ask the range and baseline for “格式化公式”.

    `presets` are `(id, label)` pairs; the preset list shows the labels. Returns
    `(scope_position, source_position, preset_position)`, or None on cancel;
    `dialogs.format_result` turns the positions into a choice."""
    dialog = _Dialog(ctx, document, i18n.text("cmd.format_equations"), 340, 260)
    try:
        dialog.label(i18n.text("dialog.format.scope"), 10, 14)
        scopes = dialog.control("listbox", 90, 10, 220, 48)
        for label in ("dialog.format.selection", "dialog.format.document"):
            scopes.addItem(i18n.text(label), scopes.getItemCount())
        scopes.selectItemPos(1, True)

        dialog.label(i18n.text("dialog.format.baseline"), 10, 70)
        sources = dialog.control("listbox", 90, 66, 220, 64)
        for label in ("dialog.format.preset", "dialog.format.clipboard",
                      "dialog.format.new_equation"):
            sources.addItem(i18n.text(label), sources.getItemCount())
        sources.selectItemPos(0, True)

        dialog.label(i18n.text("dialog.format.preset"), 10, 134)
        presets_box = dialog.control("listbox", 90, 130, 220, 76)
        for _, label in presets:
            presets_box.addItem(i18n.text(label), presets_box.getItemCount())
        presets_box.selectItemPos(0, True)

        ok = dialog.control("pushbutton", 160, 216, 70, 24, label=i18n.text("dialog.ok"))
        cancel = dialog.control("pushbutton", 240, 216, 70, 24, label=i18n.text("dialog.cancel"))
        dialog.on_command(ok, _OK)
        dialog.on_command(cancel, _CANCEL)
        if dialog.execute() != _OK:
            return None
        return (scopes.getSelectedItemPos(), sources.getSelectedItemPos(),
                presets_box.getSelectedItemPos())
    finally:
        dialog.dispose()


def ask_break_edit(ctx, document, chapter, section, allow_section):
    """Ask for the chapter and section numbers of the nearest break, or its
    deletion. Returns `(chapter, section, delete)`, or None on cancel; the
    dialog opens with the current values and hides the section field when the
    document's numbering style has no section level."""
    dialog = _Dialog(ctx, document, i18n.text("dialog.break.title"), 360, 150)
    try:
        dialog.label(i18n.text("dialog.break.chapter"), 10, 14)
        chapter_edit = dialog.control("edit", 80, 10, 60, 24, text=str(chapter))
        section_edit = None
        if allow_section:
            dialog.label(i18n.text("dialog.break.section"), 10, 48)
            section_edit = dialog.control(
                "edit", 80, 44, 60, 24,
                text="" if section is None else str(section))
        ok = dialog.control("pushbutton", 150, 100, 60, 24, label=i18n.text("dialog.ok"))
        delete = dialog.control("pushbutton", 220, 100, 60, 24, label=i18n.text("dialog.delete"))
        cancel = dialog.control("pushbutton", 290, 100, 60, 24, label=i18n.text("dialog.cancel"))
        dialog.on_command(ok, _OK)
        dialog.on_command(delete, _DELETE)
        dialog.on_command(cancel, _CANCEL)
        result = dialog.execute()
        if result == _CANCEL:
            return None
        if result == _DELETE:
            return (None, None, True)
        chapter, section = dialogs.break_result(
            chapter_edit.getText(),
            section_edit.getText() if section_edit is not None else None,
            chapter,
            section,
        )
        return (chapter, section, False)
    finally:
        dialog.dispose()


def choose_equation(ctx, document, entries):
    """Let the user pick one of `entries` (`commands.NumberedEquation`).

    Returns the picked entry or None on cancel. The list shows the number and
    the LaTeX preview on one line, in the order the caller sorted them.
    """
    dialog = _Dialog(ctx, document, i18n.text("cmd.insert_reference"), 420, 260)
    try:
        list_box = dialog.control("listbox", 10, 10, 400, 180)
        for entry in entries:
            list_box.addItem(dialogs.entry_text(entry), list_box.getItemCount())
        if entries:
            list_box.selectItemPos(0, True)
        ok = dialog.control("pushbutton", 260, 220, 70, 24, label=i18n.text("dialog.insert"))
        cancel = dialog.control("pushbutton", 340, 220, 70, 24, label=i18n.text("dialog.cancel"))
        dialog.on_command(ok, _OK)
        dialog.on_command(cancel, _CANCEL)
        if dialog.execute() != _OK:
            return None
        return dialogs.picked_entry(list_box.getSelectedItemPos(), entries)
    finally:
        dialog.dispose()


class _Dialog:
    """One modal dialog window with its controls, disposed by the caller."""

    def __init__(self, ctx, document, title, width, height):
        toolkit = ctx.ServiceManager.createInstanceWithContext("com.sun.star.awt.Toolkit", ctx)
        parent = _parent_window(document)
        attributes = (uno.getConstantByName("com.sun.star.awt.WindowAttribute.BORDER")
                      | uno.getConstantByName("com.sun.star.awt.WindowAttribute.MOVEABLE")
                      | uno.getConstantByName("com.sun.star.awt.WindowAttribute.CLOSEABLE"))
        self.window = toolkit.createWindow(_descriptor("dialog", parent, 10, 10, width, height,
                                                       top=True, attributes=attributes))
        self.window.setTitle(title)
        self.toolkit = toolkit
        self._result = _CANCEL
        self._clicked = False
        self.window.addWindowListener(_close_listener(self))

    def control(self, service, x, y, width, height, label=None, text=None):
        window = self.toolkit.createWindow(_descriptor(service, self.window, x, y, width, height))
        if service == "fixedtext":
            window.setText(label if label is not None else text)
        else:
            if label is not None:
                window.setLabel(label)
            if text is not None:
                window.setText(text)
        window.setVisible(True)
        return window

    def label(self, text, x, y):
        return self.control("fixedtext", x, y, 70, 24, label=text)

    def on_command(self, button, result):
        button.addActionListener(_button_listener(self, result))

    def execute(self):
        """Run modally; the result is what the clicked button was bound to. Headless
        LibreOffice cannot run the modal loop, so the tests replace this method."""
        self.window.setVisible(True)
        self.window.execute()
        return self._result

    def set_result(self, result):
        self._result = result
        self._clicked = True

    def dispose(self):
        try:
            self.window.dispose()
        except Exception:  # noqa: BLE001 (already gone with the frame)
            pass


def _parent_window(document):
    controller = document.getCurrentController()
    return controller.getFrame().getContainerWindow() if controller is not None else None


def _descriptor(service, parent, x, y, width, height, top=False, attributes=0):
    from com.sun.star.awt import Rectangle, WindowDescriptor

    descriptor = WindowDescriptor()
    descriptor.Type = uno.Enum("com.sun.star.awt.WindowClass", "TOP" if top else "SIMPLE")
    descriptor.WindowServiceName = service
    descriptor.Parent = parent
    descriptor.Bounds = Rectangle(x, y, width, height)
    descriptor.WindowAttributes = attributes
    return descriptor


class _button_listener(unohelper.Base, XActionListener):
    """Binds a push button click to a dialog result and ends the dialog."""

    def __init__(self, dialog, result):
        super().__init__()
        self.dialog = dialog
        self.result = result

    def disposing(self, event):
        pass

    def actionPerformed(self, event):
        self.dialog.set_result(self.result)
        self.dialog.window.endDialog(self.result)


class _close_listener(unohelper.Base, XWindowListener):
    """Treats the window's close button as cancel."""

    def __init__(self, dialog):
        super().__init__()
        self.dialog = dialog

    def disposing(self, event):
        pass

    def windowClosing(self, event):
        # A button click ends the dialog through endDialog, which also fires this
        # event; the result it set stands. Only the window's own close button
        # (nothing clicked yet) is a cancel.
        if self.dialog._clicked:
            return
        self.dialog.set_result(_CANCEL)
        self.dialog.window.endDialog(_CANCEL)

    def windowOpened(self, event):
        pass

    def windowClosed(self, event):
        pass

    def windowMinimized(self, event):
        pass

    def windowNormalized(self, event):
        pass

    def windowActivated(self, event):
        pass

    def windowDeactivated(self, event):
        pass
