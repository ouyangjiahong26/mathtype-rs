"""Equation numbering on Writer's own field mechanism (ADR 0006).

Every number is a number range field of the `MTEqn` sequence, every reference
is a reference field to the `ZEqnNum` bookmark wrapped around that number.
The numbering style and start value live in the document's user-defined
properties, so they travel with the file. Nothing here computes a number:
Writer does, on field update, which is why deleting an equation renumbers the
rest without the add-in doing anything.

The UNO shapes were verified by probe against LibreOffice 26.2:

- A sequence field is a `TextField.SetExpression` attached to a
  `FieldMaster.SetExpression` named `MTEqn` with `SubType` SEQUENCE; the
  master comes from `createInstance`, gets its `Name` set, and the field
  attaches to it with `attachTextFieldMaster`. Setting `Content` to the bare
  name before insertion (the one-field-at-a-time route) raises.
- `Content` is the expression: `MTEqn+1` counts, `MTEqn = n` resets to n.
- The master's `ChapterNumberingLevel` (1-based outline level, 1 for Heading 1,
  -1 for none) restarts the count under each heading of that level.
- A reference is a `TextField.GetReference` with `ReferenceFieldSource`
  BOOKMARK and `ReferenceFieldPart` CATEGORY_AND_NUMBER; it shows the number
  of the sequence field inside the bookmark and jumps there on click.
"""

from mathtyper import i18n
from mathtyper.commands import SEQUENCE_NAME, BOOKMARK_PREFIX

SET_EXPRESSION = "com.sun.star.text.TextField.SetExpression"
FIELD_MASTER = "com.sun.star.text.FieldMaster.SetExpression"
MASTER_NAME_PREFIX = "com.sun.star.text.fieldmaster.SetExpression."
GET_REFERENCE = "com.sun.star.text.TextField.GetReference"

STYLE_PROPERTY = "MTNumberingStyle"
START_PROPERTY = "MTNumberingStart"

PLAIN, CHAPTER, SECTION = "plain", "chapter", "section"
STYLES = (PLAIN, CHAPTER, SECTION)
# The styles as the settings dialog offers them, in `STYLES` order, each label
# a message key (`i18n.text` resolves it).
STYLE_LABELS = ((PLAIN, "style.plain"), (CHAPTER, "style.chapter"), (SECTION, "style.section"))
# The outline level each style restarts under, as Writer counts it (1 is Heading 1);
# -1 restarts never.
CHAPTER_LEVELS = {PLAIN: -1, CHAPTER: 1, SECTION: 2}
# `NumberingSeparator` of the field master: what joins the chapter numbers and
# the count (`1.1`), a dot as on the Word side.
CHAPTER_SEPARATOR = "."
# What follows a heading's number in the text (`1 Chapter`); set together with
# the numbering type so the heading reads naturally once it is numbered.
CHAPTER_SUFFIX = " "

# The display paragraph has a centred tab stop at the middle of the text area
# and a right one at its edge (positions set per paragraph from the page style).
# One tab takes the equation to the centre, another takes the number to the right.
NUMBER_PREFIX = "\t"       # from the paragraph start to the equation
NUMBER_SUFFIX_LEFT = "\t("  # from the equation to the number
NUMBER_SUFFIX_RIGHT = ")"


def numeric_key(number):
    """Sort key for a number such as `2`, `1.10` or `2.1.1`: its parts as
    integers, so `1.10` sorts after `1.2` and `10.1` after `2.1`. A number with
    no digits sorts first."""
    parts = []
    for part in number.replace("-", ".").split("."):
        if part.isdigit():
            parts.append(int(part))
        else:
            break
    return tuple(parts)


def has_numbered_equation(doc):
    """Whether the document holds at least one `ZEqnNum` bookmark. Cheap: no
    field refresh and no LaTeX preview, unlike `WriterGlue.numbered_equations`."""
    return any(name.startswith(BOOKMARK_PREFIX) for name in doc.Bookmarks.ElementNames)


def _uno():
    """The `uno` module, imported on first use: this module's pure constants
    and names must import on a machine without python3-uno (the unit tests
    run there), and only the document operations below need UNO."""
    import uno

    return uno


def _constant(name):
    return _uno().getConstantByName(name)


def read_settings(doc):
    """The `(style, start)` stored in the document, or the defaults when absent."""
    style, start = PLAIN, 1
    properties = doc.getDocumentProperties().UserDefinedProperties
    info = properties.PropertySetInfo
    if info.hasPropertyByName(STYLE_PROPERTY):
        stored = properties.getPropertyValue(STYLE_PROPERTY)
        if stored in STYLES:
            style = stored
    if info.hasPropertyByName(START_PROPERTY):
        start = int(properties.getPropertyValue(START_PROPERTY))
    return style, start


def write_settings(doc, style, start):
    """Store the numbering style and start value in the document's user-defined
    properties, creating them on first use. A start value is a long, which UNO
    accepts only wrapped in an `uno.Any`; ODF reloads it as double, so readers
    go through `int`."""
    uno = _uno()
    properties = doc.getDocumentProperties().UserDefinedProperties
    info = properties.PropertySetInfo
    if info.hasPropertyByName(STYLE_PROPERTY):
        properties.setPropertyValue(STYLE_PROPERTY, style)
    else:
        properties.addProperty(STYLE_PROPERTY, 0, style)
    if info.hasPropertyByName(START_PROPERTY):
        uno.invoke(properties, "setPropertyValue", (START_PROPERTY, uno.Any("long", int(start))))
    else:
        uno.invoke(properties, "addProperty", (START_PROPERTY, 0, uno.Any("long", int(start))))


def sequence_master(doc, chapter_level=-1):
    """The `MTEqn` field master, created on first use, set to restart under each
    heading of `chapter_level` (1-based, -1 for never). The separator between
    the chapter numbers and the count is a dot, as on the Word side."""
    if chapter_level >= 1:
        ensure_chapter_numbering(doc, chapter_level)
    full_name = MASTER_NAME_PREFIX + SEQUENCE_NAME
    masters = doc.TextFieldMasters
    if masters.hasByName(full_name):
        master = masters.getByName(full_name)
        master.ChapterNumberingLevel = chapter_level
        master.NumberingSeparator = CHAPTER_SEPARATOR
        return master
    master = doc.createInstance(FIELD_MASTER)
    master.Name = SEQUENCE_NAME
    master.SubType = _constant("com.sun.star.text.SetVariableType.SEQUENCE")
    master.ChapterNumberingLevel = chapter_level
    master.NumberingSeparator = CHAPTER_SEPARATOR
    return master


def ensure_chapter_numbering(doc, deepest_level):
    """Make the document's chapter numbering count outline levels 1 to
    `deepest_level` (1-based) in Arabic with a dot suffix, leaving every other
    property of those levels and all deeper levels as they are. Writer restarts
    a number range under a heading only when that heading's level has a number,
    so this is what makes the `chapter` and `section` styles take effect."""
    uno = _uno()
    rules = doc.ChapterNumberingRules
    arabic = _constant("com.sun.star.style.NumberingType.ARABIC")
    for level in range(deepest_level):
        properties = list(rules.getByIndex(level))
        changed = False
        for item in properties:
            if item.Name == "NumberingType" and item.Value != arabic:
                item.Value = arabic
                changed = True
            elif item.Name == "Suffix" and item.Value != CHAPTER_SUFFIX:
                item.Value = CHAPTER_SUFFIX
                changed = True
        if changed:
            uno.invoke(rules, "replaceByIndex",
                       (level, uno.Any("[]com.sun.star.beans.PropertyValue", tuple(properties))))


def number_field(doc, master, expression):
    """A new `MTEqn` number range field evaluating `expression`, unattached."""
    field = doc.createInstance(SET_EXPRESSION)
    field.NumberingType = _constant("com.sun.star.style.NumberingType.ARABIC")
    field.attachTextFieldMaster(master)
    field.Content = expression
    return field


def reference_field(doc, bookmark):
    """A new reference field to `bookmark`, showing the number inside it."""
    field = doc.createInstance(GET_REFERENCE)
    field.ReferenceFieldSource = _constant("com.sun.star.text.ReferenceFieldSource.BOOKMARK")
    field.ReferenceFieldPart = _constant("com.sun.star.text.ReferenceFieldPart.CATEGORY_AND_NUMBER")
    field.SourceName = bookmark
    return field


def next_bookmark_name(doc):
    """The first unused `ZEqnNum` name; the six-digit form matches Word's."""
    bookmarks = doc.Bookmarks
    index = 1
    while bookmarks.hasByName(BOOKMARK_PREFIX + "%06d" % index):
        index += 1
    return BOOKMARK_PREFIX + "%06d" % index


def latest_bookmark_name(doc):
    """The `ZEqnNum` bookmark of the numbered equation that comes last in the
    document, or None when there is none. Document order is what counts, not
    the number in the name: a name is reused after its equation is deleted, so
    a later equation can carry a smaller number."""
    text = doc.getText()
    latest, latest_anchor = None, None
    for name in doc.Bookmarks.ElementNames:
        if not name.startswith(BOOKMARK_PREFIX):
            continue
        anchor = doc.Bookmarks.getByName(name).getAnchor()
        # compareRegionStarts answers 1 when its first range starts before its
        # second (the sign LibreOffice implements, opposite to the IDL text).
        if latest is None or text.compareRegionStarts(anchor.getStart(), latest_anchor) < 0:
            latest, latest_anchor = name, anchor.getStart()
    return latest


# -- Chapter and section breaks: headings carry them ---------------------------
#
# Writer has no hidden reset paragraph. The chapter and section numbers come
# from heading outline numbers, so the break is the heading itself: a level-1
# heading starts a chapter and a level-2 heading starts a section. Restarting
# one heading's count is what the paragraph properties ParaIsNumberingRestart
# and NumberingStartValue do (probe against LibreOffice 26.2, ADR 0006).

BODY_STYLE = "Text body"


def _label_numbers(paragraph):
    """The integer parts of a heading's painted label, in order."""
    try:
        label = paragraph.ListLabelString or ""
    except Exception:  # noqa: BLE001 (a paragraph without the property)
        return []
    out = []
    for part in label.replace("-", " ").replace(".", " ").split():
        digits = "".join(ch for ch in part if ch.isdigit())
        if digits:
            out.append(int(digits))
    return out


def break_headings(doc, at):
    """The headings governing `at`: the nearest level-1 heading at or before it,
    and the nearest level-2 heading after that chapter. Either may be None.

    `compareRegionStarts` answers 1 when its first range starts before its
    second, the sign LibreOffice implements (opposite to the IDL text)."""
    text = doc.getText()
    at = at if at is not None else text.getEnd()
    chapter, section = None, None
    enumeration = text.createEnumeration()
    while enumeration.hasMoreElements():
        paragraph = enumeration.nextElement()
        # The enumeration also yields text tables, which have no outline level.
        level = getattr(paragraph, "OutlineLevel", None)
        if level not in (1, 2):
            continue
        if text.compareRegionStarts(paragraph.getStart(), at) < 0:
            break
        if level == 1:
            chapter, section = paragraph, None
        elif chapter is not None:
            section = paragraph
    return chapter, section


def current_break(doc, at):
    """The chapter and section numbers governing `at`, as the dialog shows
    them. A value with no heading behind it is None."""
    chapter_heading, section_heading = break_headings(doc, at)
    chapter = None
    if chapter_heading is not None:
        numbers = _label_numbers(chapter_heading)
        chapter = numbers[0] if numbers else None
    section = None
    if section_heading is not None:
        numbers = _label_numbers(section_heading)
        section = numbers[-1] if numbers else None
    return chapter, section


def _set_heading_start(paragraph, value):
    text = paragraph.getText()
    cursor = text.createTextCursorByRange(paragraph.getStart())
    cursor.gotoEndOfParagraph(True)
    cursor.ParaIsNumberingRestart = True
    cursor.NumberingStartValue = value


def apply_break(doc, at, chapter, section, delete):
    """Rewrite the heading that carries the break, or delete it.

    Deleting demotes the nearest heading to body text, keeping its words: the
    portion it started merges into the one before it. A value with no heading
    to carry it is a `CommandError`, so the user is told rather than having a
    heading invented."""
    from mathtyper.commands import CommandError

    chapter_heading, section_heading = break_headings(doc, at)
    if delete:
        target = section_heading if section_heading is not None else chapter_heading
        if target is None:
            raise CommandError(i18n.text(
                "error.no_chapter_section_heading",
                chapter=i18n.text("cmd.insert_chapter_break"),
                section=i18n.text("cmd.insert_section_break"),
            ))
        cursor = target.getText().createTextCursorByRange(target.getStart())
        cursor.gotoEndOfParagraph(True)
        cursor.ParaStyleName = BODY_STYLE
        return
    if chapter is not None:
        if chapter_heading is None:
            raise CommandError(i18n.text(
                "error.no_chapter_heading", chapter=i18n.text("cmd.insert_chapter_break")))
        _set_heading_start(chapter_heading, chapter)
    if section is not None:
        if section_heading is None:
            raise CommandError(i18n.text(
                "error.no_section_heading", section=i18n.text("cmd.insert_section_break")))
        _set_heading_start(section_heading, section)
