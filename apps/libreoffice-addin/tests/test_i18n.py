"""Tests for the message resources and the language decision.

The dictionaries promise the same key set and the same `{name}` placeholders
in both languages, and the English text holds no Han characters. The language
rules must answer the same on a Chinese and an English machine, so they are
driven with an injected environment and language id, never with the process
locale. The source and the Addons.xcu titles are scanned for the keys they
name, so a rename that misses one side fails here.
"""

import re
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

from mathtyper import i18n
from mathtyper.commands import COMMANDS, GROUPED_COMMANDS, HOST_COMMANDS

ADDIN_ROOT = Path(__file__).resolve().parents[1]
SOURCE_ROOT = ADDIN_ROOT / "extension"
ADDONS = SOURCE_ROOT / "Addons.xcu"

OOR_NAME = "{http://openoffice.org/2001/registry}name"
XML_LANG = "{http://www.w3.org/XML/1998/namespace}lang"

# A message key as the source names it: a quoted string in a known namespace.
KEY_PATTERN = re.compile(
    r"['\"]((?:cmd|group|msg|error|dialog|style|preset)\.[A-Za-z0-9_.]+)['\"]")
PLACEHOLDER_PATTERN = re.compile(r"\{(\w+)\}")
HAN_PATTERN = re.compile(r"[\u4e00-\u9fff]")


class DictionaryTests(unittest.TestCase):
    def test_both_languages_carry_the_same_keys(self):
        self.assertEqual(set(i18n.MESSAGES["zh-CN"]), set(i18n.MESSAGES["en-US"]))

    def test_every_entry_has_the_same_placeholders_in_both_languages(self):
        for key, zh in i18n.MESSAGES["zh-CN"].items():
            en = i18n.MESSAGES["en-US"][key]
            self.assertEqual(
                sorted(PLACEHOLDER_PATTERN.findall(zh)),
                sorted(PLACEHOLDER_PATTERN.findall(en)),
                key,
            )

    def test_the_english_text_holds_no_han_characters(self):
        for key, en in i18n.MESSAGES["en-US"].items():
            self.assertIsNone(HAN_PATTERN.search(en), key)

    def test_an_unknown_language_is_refused(self):
        with self.assertRaises(ValueError):
            i18n.select("fr-FR")


class LanguageRuleTests(unittest.TestCase):
    """The decision is driven with an injected environment and a fixed Windows
    language id, never with the machine's own locale."""

    NO_WINDOWS = lambda: None  # noqa: E731 (the probe the non-Windows systems take)

    def system(self, environ, ui_language=NO_WINDOWS):
        return i18n.system_language(environ=environ, ui_language=ui_language)

    def test_the_locale_variables_rank_lcall_then_lcmessages_then_lang(self):
        self.assertEqual(self.system({
            "LC_ALL": "zh_CN.UTF-8", "LC_MESSAGES": "en_US.UTF-8", "LANG": "en_US.UTF-8",
        }), "zh-CN")
        self.assertEqual(self.system({
            "LC_MESSAGES": "en_US.UTF-8", "LANG": "zh_CN.UTF-8",
        }), "en-US")
        self.assertEqual(self.system({"LANG": "zh_TW.UTF-8"}), "zh-CN")

    def test_an_empty_or_unset_environment_means_english(self):
        self.assertEqual(self.system({}), "en-US")
        self.assertEqual(self.system({"LC_ALL": "", "LC_MESSAGES": "", "LANG": ""}), "en-US")

    def test_only_a_chinese_primary_language_is_chinese(self):
        for value in ("zh", "zh_CN", "zh-CN.UTF-8", "zh_TW@pinyin"):
            self.assertEqual(self.system({"LANG": value}), "zh-CN", value)
        for value in ("en_US.UTF-8", "ja_JP.UTF-8", "C", "POSIX"):
            self.assertEqual(self.system({"LANG": value}), "en-US", value)

    def test_the_windows_language_id_decides_by_its_primary_part(self):
        self.assertEqual(self.system({}, ui_language=lambda: 0x0804), "zh-CN")
        self.assertEqual(self.system({}, ui_language=lambda: 0x0404), "zh-CN")
        # The locale variables outrank the Windows answer, as they do for the editor.
        self.assertEqual(
            self.system({"LANG": "zh_CN.UTF-8"}, ui_language=lambda: 0x0409), "zh-CN")


class TextTests(unittest.TestCase):
    def setUp(self):
        i18n.select("zh-CN")
        self.addCleanup(i18n.select, "zh-CN")

    def test_text_answers_in_the_pinned_language_and_fills_the_placeholders(self):
        self.assertEqual(i18n.language(), "zh-CN")
        self.assertEqual(
            i18n.text("msg.png_exported", path="/tmp/a.png"), "已导出 PNG：/tmp/a.png")

        i18n.select("en-US")
        self.assertEqual(i18n.language(), "en-US")
        self.assertEqual(
            i18n.text("msg.png_exported", path="/tmp/a.png"), "PNG exported: /tmp/a.png")

    def test_a_key_outside_the_dictionary_fails_loudly(self):
        with self.assertRaises(KeyError):
            i18n.text("msg.no_such_key")


class SurfaceKeyTests(unittest.TestCase):
    def test_command_and_group_labels_are_message_keys(self):
        keys = set(i18n.MESSAGES["zh-CN"])
        for command in COMMANDS + HOST_COMMANDS:
            self.assertIn(command.label, keys, command.entry)
        for group, _items in GROUPED_COMMANDS:
            self.assertIn(group, keys, group)


class SourceKeyTests(unittest.TestCase):
    def test_every_key_the_source_names_is_in_both_dictionaries(self):
        keys = set()
        for path in sorted(SOURCE_ROOT.rglob("*.py")):
            keys.update(KEY_PATTERN.findall(path.read_text(encoding="utf-8")))
        self.assertTrue(keys, "the scan must find the keys the source names")
        for key in sorted(keys):
            self.assertIn(key, i18n.MESSAGES["zh-CN"], key)
            self.assertIn(key, i18n.MESSAGES["en-US"], key)


def title_of(item):
    """The item's Title prop as `{lang: text}`, or None when it has no Title."""
    for prop in item:
        if prop.get(OOR_NAME) == "Title":
            return {value.get(XML_LANG): value.text for value in prop}
    return None


def entry_of(item):
    """The function name of the item's script URL, or None without a URL."""
    for prop in item:
        if prop.get(OOR_NAME) == "URL":
            url = prop[0].text or ""
            return url.split("$", 1)[1].split("?", 1)[0] if "$" in url else None
    return None


class AddonsTitleTests(unittest.TestCase):
    """Every Title in Addons.xcu names its command in both languages. A user interface in
    any other language gets the `en` value: that is the fallback LibreOffice takes."""

    def test_every_command_title_is_the_command_name_in_both_languages(self):
        root = ET.fromstring(ADDONS.read_text(encoding="utf-8"))
        names = {command.entry: command.label for command in COMMANDS + HOST_COMMANDS}
        checked = []
        for item in root.iter():
            if not item.tag.endswith("node"):
                continue
            titles = title_of(item)
            if titles is None:
                continue  # icons carry a URL but no Title
            entry = entry_of(item)
            if entry is None:
                # The menu's own title is checked in its own test.
                continue
            self.assertIn(entry, names, entry)
            en = i18n.MESSAGES["en-US"][names[entry]]
            self.assertEqual(titles, {
                "zh-CN": i18n.MESSAGES["zh-CN"][names[entry]],
                "en": en,
            }, entry)
            checked.append(entry)
        # The shared commands sit on the menu and on the toolbar, the host-only
        # ones on the menu alone.
        expected = sorted([command.entry for command in COMMANDS] * 2
                          + [command.entry for command in HOST_COMMANDS])
        self.assertEqual(sorted(checked), expected, "every title is checked")

    def test_the_menu_title_is_mathtype_rs_in_every_language(self):
        root = ET.fromstring(ADDONS.read_text(encoding="utf-8"))
        menu = next(node for node in root.iter()
                    if node.get(OOR_NAME) == "org.cislunarspace.mathtyper.addin")
        self.assertEqual(title_of(menu), {"zh-CN": "MathType-rs", "en": "MathType-rs"})


if __name__ == "__main__":
    unittest.main()
