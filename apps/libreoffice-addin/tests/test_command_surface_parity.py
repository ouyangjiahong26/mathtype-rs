"""The three add-ins expose one command surface (ADR 0007), in Chinese and English.

Each add-in carries its own markup in both languages: the WPS ribbon is
`ribbon.zh-CN.xml` and `ribbon.en-US.xml` under `apps/wps-addin`, so is the
Word ribbon under `apps/word-addin`, and the LibreOffice toolbar is
`Addons.xcu`. This test reads all of them and compares the groups and labels,
in order, with `mathtyper.commands` resolved through `mathtyper.i18n`, the
authority the LibreOffice add-in is built from. It runs anywhere python3
runs; the Word add-in's own tests only run on Windows, so this is where its
markup is checked in CI.
"""

import re
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

from mathtyper import i18n
from mathtyper.commands import GROUPED_COMMANDS

REPO_ROOT = Path(__file__).resolve().parents[3]
WPS_RIBBON = REPO_ROOT / "apps" / "wps-addin"
WORD_RIBBON = REPO_ROOT / "apps" / "word-addin"
LIBREOFFICE_ADDONS = REPO_ROOT / "apps" / "libreoffice-addin" / "extension" / "Addons.xcu"

LANGUAGES = ("zh-CN", "en-US")
# Addons.xcu marks its English titles with the bare `en` tag.
XCU_LANG = {"zh-CN": "zh-CN", "en-US": "en"}
# Word's Browse group is document navigation, not a command (ADR 0007): it
# lists the document's own objects and selects them, so the shared surface
# leaves it out. It is excluded by its group name in each language.
NAVIGATION_GROUPS = {"zh-CN": "浏览", "en-US": "Browse"}

OOR = "{http://openoffice.org/2001/registry}name"
LANG = "{http://www.w3.org/XML/1998/namespace}lang"


def attributes(markup):
    return dict(re.findall(r'([\w:-]+)="([^"]*)"', markup))


def ribbon_groups(text):
    """`(group label, [button labels])` of a ribbon markup, in order.

    A `<menu>` is one command of the surface: its children are that command's
    own choices (the four numbering styles on Word), so the menu is counted
    once, by its own label.
    """
    text = re.sub(r"<menu\b([^>]*)>[\s\S]*?</menu>",
                  lambda found: "<button%s/>" % found.group(1), text)
    groups = []
    for head, body in re.findall(r"<group\b([^>]*)>([\s\S]*?)</group>", text):
        labels = [attributes(button)["label"] for button in re.findall(r"<button\b([^>]*?)/>", body)]
        groups.append((attributes(head)["label"], labels))
    return groups


def ribbon_groups_of(directory, lang):
    return ribbon_groups((directory / ("ribbon.%s.xml" % lang)).read_text(encoding="utf-8"))


def word_groups(lang):
    return [group for group in ribbon_groups_of(WORD_RIBBON, lang)
            if group[0] != NAVIGATION_GROUPS[lang]]


def libreoffice_toolbar(lang):
    """`[None, [item titles]]` per toolbar group in `lang`: the toolbar markup
    has no group titles, only a separator between two groups."""
    root = ET.fromstring(LIBREOFFICE_ADDONS.read_text(encoding="utf-8"))
    toolbar = next(node for node in root.iter() if node.get(OOR) == "OfficeToolBar")[0]
    groups, labels = [], []
    for item in toolbar:
        props = {prop.get(OOR): prop for prop in item}
        if props["URL"][0].text == "private:separator":
            groups.append(labels)
            labels = []
            continue
        labels.append({value.get(LANG): value.text for value in props["Title"]}[XCU_LANG[lang]])
    groups.append(labels)
    return [(None, labels) for labels in groups]


class CommandSurfaceParityTests(unittest.TestCase):
    def expected(self, lang):
        i18n.select(lang)
        return [(i18n.text(group), [i18n.text(command.label) for command in items])
                for group, items in GROUPED_COMMANDS]

    def tearDown(self):
        # Later test files pin their own language; leave a defined state.
        i18n.select("zh-CN")

    def test_the_wps_ribbon_is_the_command_surface(self):
        for lang in LANGUAGES:
            with self.subTest(addin="wps", lang=lang):
                self.assertEqual(ribbon_groups_of(WPS_RIBBON, lang), self.expected(lang))

    def test_the_word_ribbon_is_the_command_surface(self):
        for lang in LANGUAGES:
            with self.subTest(addin="word", lang=lang):
                self.assertEqual(word_groups(lang), self.expected(lang))

    def test_the_libreoffice_toolbar_is_the_command_surface(self):
        for lang in LANGUAGES:
            with self.subTest(addin="libreoffice", lang=lang):
                toolbar = libreoffice_toolbar(lang)
                self.assertEqual([labels for _, labels in toolbar],
                                 [labels for _, labels in self.expected(lang)])

    def test_the_word_browse_group_is_navigation_not_a_command(self):
        for lang in LANGUAGES:
            markup = (WORD_RIBBON / ("ribbon.%s.xml" % lang)).read_text(encoding="utf-8")
            with self.subTest(addin="word", lang=lang):
                groups = dict(ribbon_groups(markup))
                self.assertEqual(groups.get(NAVIGATION_GROUPS[lang]), [])
                group = re.search(
                    r'<group id="MathTypeRsBrowseGroup".*?</group>', markup, re.S
                ).group(0)
                menus = re.findall(r"<dynamicMenu\b[^>]*/>", group)
                self.assertEqual(len(menus), 3)
                for menu in menus:
                    self.assertIn('getContent="BrowseContent"', menu)


if __name__ == "__main__":
    unittest.main()
