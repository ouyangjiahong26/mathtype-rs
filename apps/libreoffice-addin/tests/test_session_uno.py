"""Headless tests: an open editing session does not hold up the office.

An editing session lasts as long as the editor stays open. Its commands used
to wait for it on the thread that handles input, so Writer showed "not
responding" for the whole session (#217). A stand-in editor that stays open
until the test releases it stands in for the editor, the commands and the
double-click handler are put on the main loop thread the way the UI runs
them (mainloop_helper.py), and these tests watch what the office does
meanwhile: it keeps processing events, and writes the result back once the
editor closes. They demand soffice, python3-uno, the Python script provider
and a built bridge; elsewhere they skip with a reason.
"""

import os
import shutil
import tempfile
import time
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


def script_url(module, function):
    return "vnd.sun.star.script:%s.py$%s?language=Python&location=user" % (module, function)


class HoldableEditor:
    """A stand-in editor that stays open until the test releases it.

    Every editor instance is known by its process id: it marks itself open,
    waits for its own release file, and on release writes its own result file
    into the equation file, if there is one, then exits with its own exit code.
    Its open mark goes last, so an editor counts as open until it has finished
    with its files. An editor nobody releases gives up after three minutes, so
    a test that ends without releasing it leaves no process waiting forever.
    """

    def __init__(self):
        self.directory = Path(tempfile.mkdtemp(prefix="mt-addin-editor-"))
        self.script = self.directory / "editor.sh"
        self.script.write_text(
            "#!/bin/sh\n"
            "me=$$\n"
            'touch "$MT_SESSION_DIR/open-$me"\n'
            "n=0\n"
            'while [ ! -f "$MT_SESSION_DIR/release-$me" ] && [ $n -lt 3600 ]; do sleep 0.05; n=$((n+1)); done\n'
            'if [ -f "$MT_SESSION_DIR/result-$me" ]; then cat "$MT_SESSION_DIR/result-$me" > "$1"; fi\n'
            "code=0\n"
            '[ -f "$MT_SESSION_DIR/exit-$me" ] && code="$(cat "$MT_SESSION_DIR/exit-$me")"\n'
            'rm -f "$MT_SESSION_DIR/open-$me"\n'
            'exit "$code"\n'
        )
        self.script.chmod(0o755)
        # The bridge hands this environment down to the editors it starts.
        self.environment = {"MT_SESSION_DIR": str(self.directory)}

    def open_sessions(self):
        """The process ids of the editors that are open."""
        return sorted(int(path.name.split("-")[1]) for path in self.directory.glob("open-*"))

    def close(self, pid, latex=None, code=0):
        """Release the editor `pid`: it writes `latex`, or nothing, and exits with `code`."""
        if latex is not None:
            (self.directory / ("result-%d" % pid)).write_text(latex)
        (self.directory / ("exit-%d" % pid)).write_text(str(code))
        (self.directory / ("release-%d" % pid)).write_text("")

    def release_all(self):
        """Give every editor still open its leave, as a cancelled session, and
        wait until each has finished: the editor notices its release within
        50 ms, and the cleanups that follow stop the bridge and remove the
        directory its files are in."""
        for pid in self.open_sessions():
            self.close(pid, code=4)
        deadline = time.monotonic() + 10.0
        while self.open_sessions() and time.monotonic() < deadline:
            time.sleep(0.05)
        if self.open_sessions():
            raise AssertionError("editors still open 10 s after their release: %r" % self.open_sessions())


class EditingSessionTests(SofficeCase):
    def setUp(self):
        skip_unless_uno(self)
        skip_without_python_script_provider()
        # The add-in inside soffice finds the bridge through the discovery file in
        # the data directory named by soffice's environment. One private directory
        # is named there before soffice starts, and the test's bridge publishes in it.
        self._named = {name: os.environ.get(name) for name in ("XDG_DATA_HOME", "APPDATA")}
        data_dir = tempfile.mkdtemp(prefix="mt-addin-bridge-data-")
        # The bridge's own cleanup removes the directory once the bridge has
        # started. A test that skips before then still leaves nothing behind.
        self.addCleanup(shutil.rmtree, data_dir, True)
        for name in self._named:
            os.environ[name] = data_dir
        self.addCleanup(self._unnamed)
        super().setUp()
        scripts = self.soffice.profile / "user" / "Scripts" / "python"
        scripts.mkdir(parents=True)
        shutil.copy(EXTENSION / "mathtyper_addin.py", scripts / "mathtyper_addin.py")
        shutil.copytree(EXTENSION / "pythonpath", scripts / "pythonpath")
        shutil.copy(Path(__file__).with_name("mainloop_helper.py"), scripts / "mainloop_helper.py")
        self.editor = HoldableEditor()
        self.addCleanup(shutil.rmtree, self.editor.directory, True)
        self.process, self.bridge = start_bridge(
            editor=self.editor.script, editor_env=self.editor.environment, data_dir=data_dir)
        self.addCleanup(self.process.stop)
        # Cleanups run last in, first out: the editors go while their bridge is
        # still there to see them exit.
        self.addCleanup(self.editor.release_all)
        factory = self.smgr.createInstanceWithContext(
            "com.sun.star.script.provider.MasterScriptProviderFactory", self.ctx)
        self.provider = factory.createScriptProvider("")
        # Loaded with a window, so that it is the document the entry script sees.
        self.doc = self.desktop.loadComponentFromURL("private:factory/swriter", "_blank", 0, ())
        self.addCleanup(self.quiet_close, self.doc)
        self.text = self.doc.getText()
        self.text.insertString(self.text.getEnd(), "headtail", False)

        from mathtyper.writer import WriterGlue

        self.writer = WriterGlue(self.ctx)
        self.obj = self.writer.insert_native_equation(self.doc, self.bridge, "x^2")
        saved = self.soffice.directory / "session.odt"
        self.doc.storeAsURL(saved.as_uri(), ())
        self._select(self.obj)

    def _unnamed(self):
        for name, value in self._named.items():
            if value is None:
                os.environ.pop(name, None)
            else:
                os.environ[name] = value

    def _script(self, module, function):
        return self.provider.getScript(script_url(module, function))

    def _helper(self, function, *args):
        return self._script("mainloop_helper", function).invoke(args, (), ())[0]

    def _wait(self, condition, what, timeout=15.0):
        """Poll until `condition()` holds, and fail naming `what` when it never does."""
        deadline = time.monotonic() + timeout
        while not condition() and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertTrue(condition(), "%s was not observed within %d s" % (what, timeout))

    def _settle(self):
        """Wait until the editing session has run its course. The completion
        starts on the main loop thread once the editor has exited; a probe
        posted after that is delivered only once the completion has finished."""
        self._wait(lambda: self._completion_thread() is not None, "the session's completion")
        self._assert_main_loop_alive()

    def _settle_after_exit(self):
        """Let a released editor exit and its session's completion run: the
        bridge answers as soon as the editor is gone, and the completion is
        posted right behind that."""
        self._wait(lambda: not self.editor.open_sessions(), "the editor exiting")
        time.sleep(0.5)
        self._assert_main_loop_alive()

    def _assert_main_loop_alive(self):
        """The main loop thread still processes events: a posted callback is delivered."""
        delivered = self._helper("state")[1]
        self._helper("probe")
        self._wait(lambda: self._helper("state")[1] > delivered, "the main loop delivering a callback")

    def _select(self, obj):
        self.doc.getCurrentController().select(obj)

    def _takeover(self):
        import uno

        event = uno.createUnoStruct("com.sun.star.document.DocumentEvent")
        event.Source = self.doc
        event.EventName = "OnLoadFinished"
        self._script("mathtyper_addin", "install_double_click_takeover").invoke((event,), (), ())
        return self._script("mathtyper_addin", "probe_takeover").invoke((), (), ())[0]

    def _double_click(self):
        """The double-click a user makes on the selected equation, on the main loop
        thread; returns once its editor is open."""
        self._select(self.obj)
        self._helper("click", self._takeover())
        self._wait(lambda: len(self.editor.open_sessions()) == 1, "the editor opening")

    def _objects(self):
        objects = self.doc.getEmbeddedObjects()
        return [objects.getByIndex(i) for i in range(objects.Count)]

    def _equation_of(self, obj):
        self.doc.store()
        return self.bridge.equation_of(self.writer.native_equation_bytes(self.doc, obj))

    def _text_left_of(self, obj):
        cursor = self.text.createTextCursorByRange(obj.getAnchor().getStart())
        cursor.goLeft(4, True)
        return cursor.getString()

    # -- The double-click takeover ------------------------------------------------

    def test_the_double_click_handler_returns_while_the_editor_is_open(self):
        self._double_click()

        self._wait(lambda: self._helper("state")[0], "the handler returning")
        self.assertEqual(len(self.editor.open_sessions()), 1, "the editor is still open")

    def test_the_main_loop_keeps_processing_events_while_the_editor_is_open(self):
        self._double_click()

        self._assert_main_loop_alive()

    def test_the_edited_equation_is_written_back_once_the_editor_closes(self):
        self._double_click()
        self.assertEqual(self._equation_of(self.obj), "x^2")

        self.editor.close(self.editor.open_sessions()[0], latex="y=3")
        self._settle()

        self.assertEqual(self._equation_of(self._objects()[0]), "y=3")
        self.assertEqual(len(self._objects()), 1)
        self.assertEqual(self.editor.open_sessions(), [])
        self.assertEqual(
            self._completion_thread(), self._helper("state")[2],
            "the write-back runs on the main loop thread")

    def test_a_cancelled_editor_leaves_the_object_alone(self):
        self._double_click()

        # Closing the editor after typing and discarding: exit code 4, nothing saved.
        self.editor.close(self.editor.open_sessions()[0], code=4)
        self._settle()

        self.assertEqual(len(self._objects()), 1)
        self.assertEqual(self._equation_of(self._objects()[0]), "x^2")

    def test_an_empty_result_leaves_the_object_alone(self):
        # Saving an empty equation: the bridge refuses the result with a message of
        # its own, shown like a failed session's, and nothing is written.
        self._double_click()

        self.editor.close(self.editor.open_sessions()[0], latex="")
        self._settle()

        self.assertEqual(len(self._objects()), 1)
        self.assertEqual(self._equation_of(self._objects()[0]), "x^2")

    def test_a_second_double_click_on_the_object_opens_no_second_editor(self):
        self._double_click()
        self._select(self.obj)
        self._helper("click", self._takeover())
        time.sleep(1.0)

        self.assertEqual(self.editor.open_sessions(), [self.editor.open_sessions()[0]])

    def test_an_object_deleted_while_its_editor_is_open_is_not_written_back(self):
        self._double_click()
        self.text.removeTextContent(self.obj)

        self.editor.close(self.editor.open_sessions()[0], latex="y=3")
        self._settle()

        self.assertEqual(self._objects(), [])
        self.assertEqual(self.text.getString(), "headtail")
        self._assert_main_loop_alive()

    def test_a_document_closed_while_its_editor_is_open_is_left_alone(self):
        self._double_click()
        self.doc.close(False)

        self.editor.close(self.editor.open_sessions()[0], latex="y=3")
        self._settle()

        # The office goes on serving: what the session's end leaves to do is reported
        # over a window, or dropped when there is none, and never thrown on.
        self._assert_main_loop_alive()

    # -- The other entries that open an editor -----------------------------------

    def test_the_edit_command_returns_while_the_editor_is_open(self):
        self._select(self.obj)

        self._helper("on_main_loop", script_url("mathtyper_addin", "edit_equation"), ())
        self._wait(lambda: len(self.editor.open_sessions()) == 1, "the editor opening")
        self._wait(lambda: self._helper("state")[0], "the command returning")

        self.editor.close(self.editor.open_sessions()[0], latex="y=3")
        self._settle()

        self.assertEqual(self._equation_of(self._objects()[0]), "y=3")

    def test_the_display_and_numbered_commands_return_while_the_editor_is_open(self):
        for entry in ("insert_display_equation", "insert_numbered_right", "insert_numbered_left"):
            with self.subTest(entry=entry):
                self._caret_after(4)

                self._helper("on_main_loop", script_url("mathtyper_addin", entry), ())
                self._wait(lambda: len(self.editor.open_sessions()) == 1, "the editor opening")
                self._wait(lambda: self._helper("state")[0], "%s returning" % entry)
                self.assertEqual(len(self._objects()), 1, "nothing is inserted while the editor is open")

                self.editor.close(self.editor.open_sessions()[0], code=4)
                self._settle_after_exit()

                self.assertEqual(len(self._objects()), 1, "a cancelled session inserts nothing")

    # -- The inline insert command ------------------------------------------------

    def _caret_after(self, characters):
        """Put the caret `characters` into the text, counted from its start."""
        caret = self.text.createTextCursorByRange(self.text.getStart())
        caret.goRight(characters, False)
        self.doc.getCurrentController().select(caret)

    def _completion_thread(self):
        """The thread the last editing session's write-back ran on."""
        return self._script("mathtyper_addin", "completion_thread").invoke((), (), ())[0]

    def test_an_insert_command_returns_at_once_and_inserts_where_the_caret_was(self):
        self._caret_after(4)

        self._helper("on_main_loop", script_url("mathtyper_addin", "insert_inline_equation"), ())
        self._wait(lambda: len(self.editor.open_sessions()) == 1, "the editor opening")
        main_loop = self._helper("state")[2]
        self._wait(lambda: self._helper("state")[0], "the command returning")
        self.assertEqual(len(self._objects()), 1, "nothing is inserted while the editor is open")

        # The user goes on writing: the caret moves to the end of the document.
        self._caret_after(8)
        self.editor.close(self.editor.open_sessions()[0], latex="a+b")
        self._settle()

        self.assertEqual(len(self._objects()), 2)
        new = next(obj for obj in self._objects() if obj != self.obj)
        self.assertEqual(self._text_left_of(new), "head", "the equation follows the text before the caret")
        self.assertEqual(self._equation_of(new), "a+b")
        self.assertEqual(self.text.getString(), "headtail")
        self.assertEqual(self._completion_thread(), main_loop, "the insertion runs on the main loop thread")


if __name__ == "__main__":
    unittest.main()
