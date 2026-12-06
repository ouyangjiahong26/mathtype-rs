"""ODT package access for embedded OLE objects, at the zip level.

An ODF package keeps an OLE object as one binary entry (`Obj100`, say) holding
the whole compound file, referenced from `content.xml` through
`<draw:object-ole xlink:href="./Obj100">` inside a frame named `draw:name`.
While the document is open in Writer the package entry is locked through UNO;
the saved file is plain zip, which is where the file-level bridge reads it
(ADR 0003). Reading is all this module does: writing goes through a fresh
insertion, never by editing the package behind the host's back.
"""

import io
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


def read_object_bytes(document_path, entry):
    """The compound file bytes stored under `entry` (`Obj100`).

    An ODT package stores the object under the entry itself. The document must
    be saved: an open package is locked."""
    with zipfile.ZipFile(document_path) as archive:
        return archive.read(entry)


def object_bytes(odt_bytes, entry):
    """The bytes of the compound file stored under `entry` of an ODT package.

    None when the package holds the entry as a sub-package instead, the way
    LibreOffice stores its own objects (a Math formula, a chart): there is no
    compound file to read then. KeyError when the package holds nothing under
    `entry`.

    Entry names take two forms, so the caller passes the one the host reports
    for its object: the docx importer numbers the objects it brings in
    (`Obj100`, `Obj101`), and when the document holds that entry already, the
    host stores the object under a name of its own (`Object 1`, `Object 2`)."""
    with zipfile.ZipFile(io.BytesIO(odt_bytes)) as archive:
        names = archive.namelist()
        if entry in names:
            return archive.read(entry)
        if any(name.startswith(entry + "/") for name in names):
            return None
    raise KeyError(entry)


def docx_object_parts(docx_bytes):
    """The `word/embeddings/*` parts of a DOCX package as `(name, bytes)`."""
    with zipfile.ZipFile(io.BytesIO(docx_bytes)) as archive:
        return [
            (name, archive.read(name))
            for name in archive.namelist()
            if name.startswith("word/embeddings/")
        ]


def frame_names_in_order(odt_path):
    """Display names of the object frames in document order."""
    return list(object_entries(odt_path).keys())

