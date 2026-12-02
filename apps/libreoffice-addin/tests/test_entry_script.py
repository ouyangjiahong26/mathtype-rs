"""Headless tests that run the packaged entry module through LibreOffice.

The entry module is exercised the way a real install runs it: the script
provider resolves vnd.sun.star.script URLs from the profile's user Scripts
directory, injects XSCRIPTCONTEXT, and puts the extension's pythonpath/ on
sys.path. Registering the .oxt itself goes through unopkg in test_packaging
instead; both need LibreOffice's Python script provider, so they skip with a
reason when it is missing (python3-uno alone is not enough).
"""

import shutil
import unittest
from pathlib import Path

from uno_harness import (
    SofficeCase,
    skip_unless_uno,
    skip_without_python_script_provider,
    start_bridge,
)

ADDIN_ROOT = Path(__file__).resolve().parents[1]
EXTENSION = ADDIN_ROOT / "extension"

INSERT_URL = (
    "vnd.sun.star.script:mathtyper_addin.py$insert_inline_equation"
    "?language=Python&location=user"
)
EDIT_URL = (
    "vnd.sun.star.script:mathtyper_addin.py$edit_equation"
    "?language=Python&location=user"
)
CONVERT_URL = (
    "vnd.sun.star.script:mathtyper_addin.py$convert_document_equations"
    "?language=Python&location=user"
)
REFERENCE_URL = (
    "vnd.sun.star.script:mathtyper_addin.py$insert_reference"
    "?language=Python&location=user"
)


class EntryScriptTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        skip_without_python_script_provider()
        scripts = self.soffice.profile / "user" / "Scripts" / "python"
        scripts.mkdir(parents=True)
        shutil.copy(EXTENSION / "mathtyper_addin.py", scripts / "mathtyper_addin.py")
        shutil.copytree(EXTENSION / "pythonpath", scripts / "pythonpath")
        factory = self.smgr.createInstanceWithContext(
            "com.sun.star.script.provider.MasterScriptProviderFactory", self.ctx)
        self.provider = factory.createScriptProvider("")

    def _script(self, url):
        return self.provider.getScript(url)

    def test_every_entry_point_resolves(self):
        for url in (INSERT_URL, EDIT_URL, CONVERT_URL, REFERENCE_URL):
            self.assertIsNotNone(self._script(url))

    def test_the_entry_module_executes_and_imports_the_package(self):
        # With no document, edit_equation fails to find a selection and the
        # failure is handled inside the script; the invocation itself must
        # complete, which proves XSCRIPTCONTEXT injection and the pythonpath
        # import both worked.
        script = self._script(EDIT_URL)
        script.invoke((None,), (), ())

    def test_the_reference_entry_executes_with_no_document(self):
        # The reference command needs a document to list equations from; with
        # none, the failure is handled inside the script the same way. The
        # dialogs module (which imports UNO awt types) must load in the
        # script provider's interpreter for this to get as far as failing.
        script = self._script(REFERENCE_URL)
        script.invoke((None,), (), ())

    def test_every_command_entry_resolves_through_the_script_provider(self):
        # The entry module must export, and the provider must resolve, exactly
        # the commands the toolbar and the menu invoke (ADR 0007): the shared
        # surface, then the host-only commands.
        from mathtyper.commands import COMMANDS, HOST_COMMANDS

        module = (EXTENSION / "mathtyper_addin.py").read_text(encoding="utf-8")
        exported = module.split("COMMAND_ENTRIES = (", 1)[1]
        for command in COMMANDS + HOST_COMMANDS:
            url = ("vnd.sun.star.script:mathtyper_addin.py$%s?language=Python&location=user"
                   % command.entry)
            self.assertIn("def %s(" % command.entry, module)
            self.assertIn(command.entry, exported)
            self.assertIsNotNone(self._script(url), command.entry)


class TakeoverInstallerTests(SofficeCase):
    """The installer bound to OnFocus/OnLoadFinished. Headless LibreOffice does
    not fire the binding itself, so the test invokes the script the way the event
    binder does (with a DocumentEvent); the installed handler is then driven with
    real MouseEvents and the edit counter is read back through the script provider
    (the module lives inside LibreOffice, so its stdout is not the test's)."""

    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        skip_without_python_script_provider()
        scripts = self.soffice.profile / "user" / "Scripts" / "python"
        scripts.mkdir(parents=True, exist_ok=True)
        shutil.copy(EXTENSION / "mathtyper_addin.py", scripts / "mathtyper_addin.py")
        if not (scripts / "pythonpath").exists():
            shutil.copytree(EXTENSION / "pythonpath", scripts / "pythonpath")
        factory = self.smgr.createInstanceWithContext(
            "com.sun.star.script.provider.MasterScriptProviderFactory", self.ctx)
        self.provider = factory.createScriptProvider("")
        self.doc = self.new_writer_document()
        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        from mathtyper.writer import WriterGlue

        self.writer = WriterGlue(self.ctx)
        self.obj = self.writer.insert_native_equation(self.doc, self.bridge, "x^2")
        # The takeover claims a click only for an object proven to be an equation, and
        # that proof is the compound file on disk; save so the object is there.
        import uno

        saved = self.soffice.directory / "takeover.odt"
        hidden = uno.createUnoStruct("com.sun.star.beans.PropertyValue")
        hidden.Name, hidden.Value = "Hidden", True
        self.doc.storeAsURL(saved.as_uri(), (hidden,))
        self.doc.getCurrentController().select(self.doc.DrawPage.getByIndex(0))

    def _script(self, function):
        return self.provider.getScript(
            "vnd.sun.star.script:mathtyper_addin.py$%s?language=Python&location=user" % function
        )

    def _event(self, document, name="OnLoadFinished"):
        import uno

        event = uno.createUnoStruct("com.sun.star.document.DocumentEvent")
        event.Source = document
        event.EventName = name
        return event

    def _double_click(self):
        """Drive the controller's handlers the way a double-click on the selected
        object would reach them: the first click has already selected the object."""
        import uno

        self.doc.getCurrentController().select(self.doc.DrawPage.getByIndex(0))
        pressed = uno.createUnoStruct("com.sun.star.awt.MouseEvent")
        pressed.ClickCount, pressed.X, pressed.Y, pressed.Buttons = 2, 10, 20, 1
        # The handlers run inside LibreOffice; a dispatch through the awt is not
        # available headless, so the installed handler is fetched via the module's
        # diagnostic accessor and invoked with the real event struct.
        takeover = self._script("probe_takeover").invoke((), (), ())[0]
        takeover.mousePressed(pressed)

    def _runs(self):
        return self._script("edit_runs").invoke((), (), ())[0]

    def test_the_bound_installer_claims_a_double_click_on_the_equation(self):
        before = self._runs()
        self._script("install_double_click_takeover").invoke((self._event(self.doc),), (), ())
        self._double_click()
        self.assertEqual(self._runs(), before + 1, "the takeover ran the edit")

    def test_an_event_without_a_document_is_tolerated(self):
        self._script("install_double_click_takeover").invoke((None,), (), ())

    def test_the_same_controller_is_not_handled_twice(self):
        before = self._runs()
        self._script("install_double_click_takeover").invoke((self._event(self.doc),), (), ())
        self._script("install_double_click_takeover").invoke((self._event(self.doc, "OnFocus"),), (), ())
        self._double_click()
        self.assertEqual(self._runs(), before + 1, "two handlers would have run it twice")


if __name__ == "__main__":
    unittest.main()
