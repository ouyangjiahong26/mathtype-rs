"""Result parsing for the command dialogs (ADR 0006, ADR 0007), pure Python.

The dialogs themselves are UNO windows and live in `dialog_windows`; what a
confirmed dialog stands for is decided here, so the rules are tested without
LibreOffice.
"""

from mathtyper import i18n, numbering

_OK, _CANCEL, _DELETE = 1, 0, 2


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


def break_result(chapter_text, section_text, current_chapter, current_section):
    """The `(chapter, section)` a confirmed break dialog stands for: the typed
    number per field, or the current value when the text is empty or not a
    positive integer. A field the dialog does not show is passed as None and
    keeps its current value (None for a document without that level)."""
    def number(text, current):
        if text is None:
            return current
        text = text.strip()
        if not text:
            return current
        try:
            value = int(text)
        except ValueError:
            return current
        return value if value >= 1 else current

    return number(chapter_text, current_chapter), number(section_text, current_section)


# What the format dialog's two lists stand for, in display order.
FORMAT_SCOPES = ("selection", "document")
FORMAT_SOURCES = ("preset", "clipboard", "new-equation")


def format_result(scope_position, source_position, preset_position, presets):
    """The `(scope, source, preset)` a confirmed format dialog stands for.

    `scope` is `selection` or `document`, `source` is `preset`, `clipboard` or
    `new-equation`. An out-of-range scope or source falls back to the dialog's
    default (the whole document and a style preset); the preset is the id at
    `preset_position`, or the first preset when the position selects nothing.
    The preset is returned even when another source is chosen, so the caller
    always has a complete choice."""
    scope = (
        FORMAT_SCOPES[scope_position]
        if 0 <= scope_position < len(FORMAT_SCOPES)
        else "document"
    )
    source = (
        FORMAT_SOURCES[source_position]
        if 0 <= source_position < len(FORMAT_SOURCES)
        else "preset"
    )
    preset = (
        presets[preset_position][0]
        if 0 <= preset_position < len(presets)
        else presets[0][0]
    )
    return scope, source, preset


def picked_entry(position, entries):
    """The entry at `position`, or None when the position selects nothing."""
    return entries[position] if 0 <= position < len(entries) else None


def entry_text(entry):
    """One list line: the number, a separator, and the LaTeX preview."""
    return "(" + entry.number + ")  " + (
        entry.latex or i18n.text("dialog.reference.unsaved_preview"))
