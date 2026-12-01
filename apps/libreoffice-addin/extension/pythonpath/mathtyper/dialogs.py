"""Result parsing for the command dialogs (ADR 0006, ADR 0007), pure Python.

The dialogs themselves are UNO windows and live in `dialog_windows`; what a
confirmed dialog stands for is decided here, so the rules are tested without
LibreOffice.
"""

from mathtyper import numbering

_OK, _CANCEL = 1, 0


def settings_result(style_position, start_text, current_style, current_start):
    """The `(style, start)` a confirmed settings dialog stands for: the style at
    `style_position` in the style list, or the document's when nothing valid is
    selected; the start the typed integer, or the document's when the text is
    empty or not a number."""
    if 0 <= style_position < len(numbering.STYLES):
        style = numbering.STYLES[style_position]
    else:
        style = current_style
    try:
        start = int(start_text.strip() or current_start)
    except ValueError:
        start = current_start
    return style, start


def preset_result(position, presets):
    """The preset id at `position` in `presets` (`(id, label)` pairs), or None
    when the position selects nothing."""
    return presets[position][0] if 0 <= position < len(presets) else None


def picked_entry(position, entries):
    """The entry at `position`, or None when the position selects nothing."""
    return entries[position] if 0 <= position < len(entries) else None


def entry_text(entry):
    """One list line: the number, a separator, and the LaTeX preview."""
    return "(" + entry.number + ")  " + (entry.latex or "（保存文档后显示预览）")
