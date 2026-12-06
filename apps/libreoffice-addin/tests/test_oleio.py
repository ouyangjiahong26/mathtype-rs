"""Unit tests for the ODT package reader/writer of embedded objects.

Pure zip work, no LibreOffice: an ODF package stores an OLE object as one
binary entry referenced from content.xml through `<draw:object-ole
xlink:href="./ObjN">`. The reader maps object names to entries and pulls the
compound file bytes; these tests build the package by hand.
"""

import io
import unittest
import zipfile
from pathlib import Path
import tempfile

from mathtyper.oleio import (
    docx_object_parts,
    object_bytes,
    object_entries,
    object_entry_for_name,
    read_object_bytes,
)

CFB_MAGIC = bytes.fromhex("d0cf11e0a1b11ae1")

CONTENT = """<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0"
    xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">
 <office:body><office:text>
  <text:p>before<draw:frame draw:name="对象1" text:anchor-type="as-char">
    <draw:object-ole xlink:href="./Obj100" xlink:type="simple"/>
    <draw:image xlink:href="./ObjectReplacements/Obj100" xlink:type="simple"/>
  </draw:frame>after</text:p>
  <text:p><draw:frame draw:name="对象2" text:anchor-type="as-char">
    <draw:object-ole xlink:href="./Obj101" xlink:type="simple"/>
  </draw:frame></text:p>
 </office:text></office:body>
</office:document-content>"""


def build_odt(path, objects):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
        archive.writestr("mimetype", "application/vnd.oasis.opendocument.text")
        archive.writestr("content.xml", CONTENT)
        for name, data in objects.items():
            archive.writestr(name, data)


class ObjectEntryTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix="mt-oleio-")
        self.addCleanup(self.directory.cleanup)
        self.path = Path(self.directory.name) / "doc.odt"
        build_odt(self.path, {"Obj100": CFB_MAGIC + b"\x00" * 100, "Obj101": CFB_MAGIC + b"\x01" * 50})

    def test_entries_map_frame_names_to_package_objects(self):
        self.assertEqual(object_entries(self.path), {"对象1": "Obj100", "对象2": "Obj101"})

    def test_entry_lookup_by_the_objects_display_name(self):
        self.assertEqual(object_entry_for_name(self.path, "对象1"), "Obj100")
        self.assertIsNone(object_entry_for_name(self.path, "对象9"))

    def test_read_returns_the_compound_file_bytes(self):
        data = read_object_bytes(self.path, "Obj101")
        self.assertEqual(data[:8], CFB_MAGIC)
        self.assertEqual(len(data), 58)
        self.assertEqual(data[8:], b"\x01" * 50)

    def test_reading_a_missing_entry_raises(self):
        with self.assertRaises(KeyError):
            read_object_bytes(self.path, "Obj999")


class ExportPartsTests(unittest.TestCase):
    """The DOCX embeddings and ODT object entries, read from package bytes."""

    def test_docx_object_parts_lists_the_embeddings(self):
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as archive:
            archive.writestr("word/document.xml", "<w:document/>")
            archive.writestr("word/embeddings/oleObject1.bin", CFB_MAGIC + b"\x00" * 100)
            archive.writestr("word/embeddings/oleObject2.bin", CFB_MAGIC + b"\x01" * 50)
        parts = docx_object_parts(buffer.getvalue())
        self.assertEqual(
            [name for name, _ in parts],
            ["word/embeddings/oleObject1.bin", "word/embeddings/oleObject2.bin"],
        )
        self.assertEqual(parts[0][1][:8], CFB_MAGIC)
        self.assertEqual(parts[1][1][8:], b"\x01" * 50)

    def test_object_bytes_reads_an_entry_by_its_name_whatever_the_name(self):
        # The host stores an equation under `Obj100` when the docx importer names it, and
        # under `Object 1` when that name is taken and the host names it itself (#193).
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as archive:
            archive.writestr("content.xml", "<office/>")
            archive.writestr("Obj100", CFB_MAGIC + b"\x00" * 10)
            archive.writestr("Object 1", CFB_MAGIC + b"\x01" * 10)

        self.assertEqual(object_bytes(buffer.getvalue(), "Obj100")[8:], b"\x00" * 10)
        self.assertEqual(object_bytes(buffer.getvalue(), "Object 1")[8:], b"\x01" * 10)

    def test_object_bytes_is_none_for_an_object_stored_as_a_sub_package(self):
        # LibreOffice stores its own objects (a Math formula, a chart) as a sub-package
        # of the document rather than as a compound file: there are no bytes to read.
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as archive:
            archive.writestr("Object 1/content.xml", "<math/>")

        self.assertIsNone(object_bytes(buffer.getvalue(), "Object 1"))

    def test_object_bytes_raises_for_a_name_the_package_holds_nothing_under(self):
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as archive:
            archive.writestr("content.xml", "<office/>")

        with self.assertRaises(KeyError):
            object_bytes(buffer.getvalue(), "Obj999")


if __name__ == "__main__":
    unittest.main()
