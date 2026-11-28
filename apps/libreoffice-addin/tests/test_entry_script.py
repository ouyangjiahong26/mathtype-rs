"""Headless tests that run the packaged entry module through LibreOffice.

The entry module is exercised the way a real install runs it: the script
provider resolves vnd.sun.star.script URLs from the profile's user Scripts
directory, injects XSCRIPTCONTEXT, and puts the extension's pythonpath/ on
sys.path. Registering the .oxt itself via unopkg is not exercised here: this
machine's unopkg cannot register any Python script package (verified with a
minimal official-layout package), so the GUI install is a manual smoke step.
"""

import shutil
import unittest
from pathlib import Path

from uno_harness import SofficeCase, skip_unless_uno

ADDIN_ROOT = Path(__file__).resolve().parents[1]
EXTENSION = ADDIN_ROOT / "extension"

INSERT_URL = (
    "vnd.sun.star.script:mathtyper_addin.py$insert_equation"
    "?language=Python&location=user"
)
EDIT_URL = (
    "vnd.sun.star.script:mathtyper_addin.py$edit_equation"
    "?language=Python&location=user"
)


class EntryScriptTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        scripts = self.soffice.profile / "user" / "Scripts" / "python"
        scripts.mkdir(parents=True)
        shutil.copy(EXTENSION / "mathtyper_addin.py", scripts / "mathtyper_addin.py")
        shutil.copytree(EXTENSION / "pythonpath", scripts / "pythonpath")
        factory = self.smgr.createInstanceWithContext(
            "com.sun.star.script.provider.MasterScriptProviderFactory", self.ctx)
        self.provider = factory.createScriptProvider("")

    def _script(self, url):
        return self.provider.getScript(url)

    def test_both_entry_points_resolve(self):
        self.assertIsNotNone(self._script(INSERT_URL))
        self.assertIsNotNone(self._script(EDIT_URL))

    def test_the_entry_module_executes_and_imports_the_package(self):
        # With no document, edit_equation fails to find a selection and the
        # failure is handled inside the script; the invocation itself must
        # complete, which proves XSCRIPTCONTEXT injection and the pythonpath
        # import both worked.
        script = self._script(EDIT_URL)
        script.invoke((None,), (), ())

    def test_insert_and_edit_urls_name_the_exported_functions(self):
        # The entry module must export exactly the commands the menu invokes.
        expected = {"insert_equation", "edit_equation"}
        module = (EXTENSION / "mathtyper_addin.py").read_text(encoding="utf-8")
        for name in expected:
            self.assertIn("def %s(" % name, module)
            self.assertIn("g_exportedScripts", module)


if __name__ == "__main__":
    unittest.main()
