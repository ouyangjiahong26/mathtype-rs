"""Tests for the numbering dialogs.

The result parsing is pure Python and tested without LibreOffice. The dialogs
themselves are UNO windows; the headless smoke test proves every control can
be built and the dialog disposed, which is as far as headless goes: driving a
modal `execute()` needs the GUI event loop (the toolkit answers neither
`createTimer` nor `requestCallback` headless), so clicking through them is a
manual step.
"""

import unittest

from mathtyper import dialogs, i18n
from mathtyper.commands import NumberedEquation
from uno_harness import SofficeCase, skip_unless_uno


def setUpModule():
    # The dialog text is asserted in Chinese; pin the language so the results
    # do not follow the machine's locale.
    i18n.select("zh-CN")


class SettingsResultTests(unittest.TestCase):
    def test_a_selected_style_and_a_typed_start_win(self):
        self.assertEqual(dialogs.settings_result(1, "3", "plain", 1), ("chapter", 3))

    def test_an_empty_or_non_numeric_start_falls_back_to_the_document(self):
        self.assertEqual(dialogs.settings_result(0, "", "plain", 4), ("plain", 4))
        self.assertEqual(dialogs.settings_result(0, "abc", "plain", 4), ("plain", 4))

    def test_an_unselected_style_falls_back_to_the_document(self):
        self.assertEqual(dialogs.settings_result(-1, "1", "section", 1), ("section", 1))


class BreakResultTests(unittest.TestCase):
    def test_typed_numbers_win(self):
        self.assertEqual(dialogs.break_result("5", "2", 1, 1), (5, 2))

    def test_empty_or_invalid_text_falls_back_to_the_current_value(self):
        self.assertEqual(dialogs.break_result("", "abc", 3, 2), (3, 2))
        self.assertEqual(dialogs.break_result("0", " ", 3, 2), (3, 2))

    def test_a_hidden_section_field_keeps_the_current_value(self):
        self.assertEqual(dialogs.break_result("5", None, 1, None), (5, None))


class FormatResultTests(unittest.TestCase):
    presets = [("default", "默认"), ("compact", "紧凑")]

    def test_scope_source_and_preset_positions_win(self):
        self.assertEqual(
            dialogs.format_result(0, 1, 1, self.presets),
            ("selection", "clipboard", "compact"),
        )

    def test_the_whole_document_and_preset_are_the_defaults(self):
        self.assertEqual(
            dialogs.format_result(-1, -1, -1, self.presets),
            ("document", "preset", "default"),
        )

    def test_a_new_equation_source_keeps_a_complete_choice(self):
        self.assertEqual(
            dialogs.format_result(1, 2, 0, self.presets),
            ("document", "new-equation", "default"),
        )


class PickedEntryTests(unittest.TestCase):
    def test_the_selected_position_picks_its_entry(self):
        entries = [NumberedEquation("1", "a", "ZEqnNum000001"), NumberedEquation("2", "b", "ZEqnNum000002")]
        self.assertEqual(dialogs.picked_entry(1, entries), entries[1])

    def test_nothing_selected_picks_nothing(self):
        self.assertIsNone(dialogs.picked_entry(-1, [NumberedEquation("1", "a", "ZEqnNum000001")]))
        self.assertIsNone(dialogs.picked_entry(0, []))


class EntryTextTests(unittest.TestCase):
    def test_the_list_line_shows_number_and_latex(self):
        self.assertEqual(dialogs.entry_text(NumberedEquation("2.1", "x^2", "ZEqnNum000002")),
                         "(2.1)  x^2")

    def test_an_unsaved_equation_says_so_instead_of_showing_nothing(self):
        self.assertIn("保存", dialogs.entry_text(NumberedEquation("1", "", "ZEqnNum000001")))


class DialogBuildTests(SofficeCase):
    """Headless, `execute()` is the one thing that cannot run: the modal loop
    needs the GUI event loop. It is replaced with an immediate cancel so the
    test exercises every control's construction and the disposal. The window
    module needs UNO, so it is imported after the check, as the other UNO
    tests import theirs."""

    def setUp(self):
        super().setUp()
        from mathtyper import dialog_windows

        self.windows = dialog_windows
        self.doc = self.new_writer_document()
        original = dialog_windows._Dialog.execute
        self.addCleanup(setattr, dialog_windows._Dialog, "execute", original)
        dialog_windows._Dialog.execute = lambda self: dialogs._CANCEL

    def test_the_settings_dialog_builds_and_disposes(self):
        self.assertIsNone(self.windows.ask_numbering_settings(self.ctx, self.doc, "plain", 1))

    def test_the_reference_dialog_builds_and_disposes(self):
        entries = [NumberedEquation("1", "x^2", "ZEqnNum000001"), NumberedEquation("2", "", "ZEqnNum000002")]
        self.assertIsNone(self.windows.choose_equation(self.ctx, self.doc, entries))

    def test_the_format_dialog_builds_and_disposes(self):
        from mathtyper.commands import STYLE_PRESETS

        self.assertIsNone(self.windows.ask_format_equations(self.ctx, self.doc, STYLE_PRESETS))

    def test_the_break_dialog_builds_and_disposes(self):
        self.assertIsNone(self.windows.ask_break_edit(self.ctx, self.doc, 1, 2, True))


if __name__ == "__main__":
    unittest.main()
