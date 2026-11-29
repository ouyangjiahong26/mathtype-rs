"""ODT package access for embedded OLE objects, at the zip level.

An ODF package keeps an OLE object as one binary entry (`Obj100`, say) holding
the whole compound file, referenced from `content.xml` through
`<draw:object-ole xlink:href="./Obj100">` inside a frame named `draw:name`.
While the document is open in Writer the package entry is locked through UNO;
the saved file is plain zip, which is where the file-level bridge reads it
(ADR 0003). Reading is all this module does: writing goes through a fresh
insertion, never by editing the package behind the host's back.
"""

import re
import zipfile

_FRAME = re.compile(
    r'<draw:frame\b[^>]*\bdraw:name="([^"]*)"[^>]*>(.*?)</draw:frame>', re.DOTALL
)
_OBJECT_HREF = re.compile(
    r'<draw:object-ole\b[^>]*\bxlink:href="\./(Obj[^"/]+)"', re.DOTALL
)


def object_entries(odt_path):
    """Map each frame's display name to its object entry (`对象1` -> `Obj100`)."""
    with zipfile.ZipFile(odt_path) as archive:
        content = archive.read("content.xml").decode("utf-8")
    entries = {}
    for match in _FRAME.finditer(content):
        name, body = match.group(1), match.group(2)
        href = _OBJECT_HREF.search(body)
        if href:
            entries[name] = href.group(1)
    return entries


def object_entry_for_name(odt_path, frame_name):
    """The object entry of the frame called `frame_name`, or None."""
    return object_entries(odt_path).get(frame_name)


def read_object_bytes(odt_path, entry):
    """The compound file bytes stored under `entry` (`Obj100`)."""
    with zipfile.ZipFile(odt_path) as archive:
        return archive.read(entry)


def frame_names_in_order(odt_path):
    """Display names of the object frames in document order."""
    return list(object_entries(odt_path).keys())

