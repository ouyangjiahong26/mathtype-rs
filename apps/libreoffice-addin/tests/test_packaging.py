"""Tests for the .oxt package the build assembles.

These run anywhere python3 runs: they check the package layout, XML
well-formedness, the version injected from the workspace, and that the menu
wiring points at the entry functions the script module exports. The unopkg
smoke test and the registration test cover what a real install does where
unopkg and soffice exist.
"""

import os
import unittest
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

from mathtyper import i18n

ADDIN_ROOT = Path(__file__).resolve().parents[1]
REPO_ROOT = ADDIN_ROOT.parents[1]


def setUpModule():
    # The titles the package must carry are asserted in Chinese; pin the
    # language so the results do not follow the machine's locale.
    i18n.select("zh-CN")

OOR_NAME = "{http://openoffice.org/2001/registry}name"
XML_LANG = "{http://www.w3.org/XML/1998/namespace}lang"


def named(node, name):
    return [child for child in node if child.get(OOR_NAME) == name]


def prop_of(node, name):
    """The `prop` child called `name`, as `{lang or None: text}`."""
    return {value.get(XML_LANG): value.text for value in named(node, name)[0]}


def text_of(prop):
    return prop[None]


def title_of(item):
    return prop_of(item, "Title")["zh-CN"]


def is_separator(item):
    return text_of(prop_of(item, "URL")) == "private:separator"


def url_entry_of(item):
    """The function name of a `vnd.sun.star.script:` item URL."""
    return text_of(prop_of(item, "URL")).split("$", 1)[1].split("?", 1)[0]


def item_nodes(root, branch, inner=None):
    """The item nodes of an Addons.xcu branch, in file order: the toolbar's
    items directly, or the menu's through its `inner` submenu node."""
    container = named(root, "AddonUI")[0]
    container = named(container, branch)[0]
    container = container[0]
    if inner is not None:
        container = named(container, inner)[0]
    return [child for child in container if child.tag.endswith("node")]


ENTRY_MODULE = "mathtyper_addin.py"
SCRIPT_DIR = "python"
PACKAGE_ENTRY = SCRIPT_DIR + "/" + ENTRY_MODULE
PACKAGE_NAME = "mathtype-rs-libreoffice-addin.oxt"


def script_url(entry):
    """The binding URL Addons.xcu and Events.xcu dispatch `entry` through: the
    package file name and its script directory, resolved in the user package
    cache."""
    return ("vnd.sun.star.script:%s|%s|%s$%s"
            "?language=Python&location=user:uno_packages"
            % (PACKAGE_NAME, SCRIPT_DIR, ENTRY_MODULE, entry))


def build_oxt():
    import subprocess
    import sys

    out = ADDIN_ROOT / "dist" / PACKAGE_NAME
    subprocess.run(
        [sys.executable, str(ADDIN_ROOT / "build_oxt.py"), "-o", str(out)],
        check=True, capture_output=True,
    )
    return out


class OxtPackageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.oxt = build_oxt()
        with zipfile.ZipFile(cls.oxt) as archive:
            cls.names = set(archive.namelist())
            cls.files = {name: archive.read(name) for name in cls.names}

    def test_the_package_is_a_zip_archive(self):
        self.assertTrue(zipfile.is_zipfile(self.oxt))

    def test_the_build_refuses_another_package_name(self):
        """The bindings address the script through the package file name, so a package built
        under any other name installs but resolves none of its commands. The build refuses it,
        and this file's name is the one the build enforces."""
        import re
        import subprocess
        import sys
        import tempfile

        source = (ADDIN_ROOT / "build_oxt.py").read_text(encoding="utf-8")
        enforced = re.search(r'^PACKAGE_NAME = "([^"]+)"', source, re.M).group(1)
        self.assertEqual(enforced, PACKAGE_NAME)
        with tempfile.TemporaryDirectory() as directory:
            other = Path(directory) / "renamed.oxt"
            result = subprocess.run(
                [sys.executable, str(ADDIN_ROOT / "build_oxt.py"), "-o", str(other)],
                capture_output=True, text=True, timeout=60,
            )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(PACKAGE_NAME, result.stderr + result.stdout)
        self.assertFalse(other.exists())

    def test_the_layout_carries_everything_the_runtime_needs(self):
        for required in (
            "description.xml",
            "META-INF/manifest.xml",
            "Addons.xcu",
            "Events.xcu",
            "Office/UI/WriterWindowState.xcu",
            PACKAGE_ENTRY,
            "python/pythonpath/mathtyper/bridge.py",
            "python/pythonpath/mathtyper/commands.py",
            "python/pythonpath/mathtyper/writer.py",
            "python/pythonpath/mathtyper/takeover.py",
            "python/pythonpath/mathtyper/oleio.py",
        ):
            self.assertIn(required, self.names, required)

    def test_description_declares_identity_and_workspace_version(self):
        workspace_version = ""
        for line in (REPO_ROOT / "Cargo.toml").read_text().splitlines():
            if line.strip().startswith("version"):
                workspace_version = line.split("=")[1].strip().strip('"')
                break
        root = ET.fromstring(self.files["description.xml"])
        identifier = root.find("d:identifier", {"d": "http://openoffice.org/extensions/description/2006"})
        version = root.find("d:version", {"d": "http://openoffice.org/extensions/description/2006"})
        self.assertIsNotNone(identifier)
        self.assertIsNotNone(version)
        self.assertTrue(identifier.get("value", "").startswith("org.cislunarspace."))
        self.assertEqual(version.get("value"), workspace_version)

    def test_manifest_declares_the_script_and_configuration(self):
        ns = {"m": "http://openoffice.org/2001/manifest"}
        root = ET.fromstring(self.files["META-INF/manifest.xml"])
        entries = [
            (item.get("{%s}media-type" % ns["m"]), item.get("{%s}full-path" % ns["m"]))
            for item in root.findall("m:file-entry", ns)
        ]
        scripts = [path for kind, path in entries if kind == "application/vnd.sun.star.framework-script"]
        configuration = {path for kind, path in entries if kind == "application/vnd.sun.star.configuration-data"}
        self.assertEqual(scripts, [SCRIPT_DIR])
        self.assertEqual(configuration, {"Addons.xcu", "Events.xcu", "Office/UI/WriterWindowState.xcu"})

    def test_the_surface_is_the_nineteen_commands_in_order(self):
        """Menu and toolbar list the command surface (ADR 0007) in order, every
        item dispatches an entry the script module exports, and that entry runs
        the like-named flow. The menu ends with the commands only this host
        offers, behind a separator; the toolbar is the shared surface alone."""
        from mathtyper.commands import COMMANDS, GROUPED_COMMANDS, HOST_COMMANDS

        root = ET.fromstring(self.files["Addons.xcu"])
        module = self.files[PACKAGE_ENTRY].decode("utf-8")
        flows = self.files["python/pythonpath/mathtyper/commands.py"].decode("utf-8")

        shared = [i18n.text(command.label) for command in COMMANDS]
        host_only = [i18n.text(command.label) for command in HOST_COMMANDS]
        menu = item_nodes(root, "OfficeMenuBar", "Submenu")
        toolbar = item_nodes(root, "OfficeToolBar")
        self.assertEqual(
            [None if is_separator(item) else title_of(item) for item in menu],
            shared + [None] + host_only, "submenu order")
        self.assertEqual([title_of(item) for item in toolbar if not is_separator(item)], shared,
                         "toolbar order")
        self.assertEqual(sum(1 for item in toolbar if is_separator(item)), len(GROUPED_COMMANDS) - 1,
                         "one separator between two groups")

        dispatched = [url_entry_of(item) for item in menu + toolbar if not is_separator(item)]
        for command in COMMANDS:
            self.assertEqual(dispatched.count(command.entry), 2,
                             "%s is on the menu and the toolbar" % command.entry)
        for command in COMMANDS + HOST_COMMANDS:
            self.assertIn("def %s(" % command.entry, module, command.entry)
            self.assertIn("def %s(" % command.flow.__name__, flows, command.entry)

    def test_the_exported_entries_are_the_surface_in_order(self):
        from mathtyper.commands import COMMANDS

        module = self.files[PACKAGE_ENTRY].decode("utf-8")
        start = module.index("COMMAND_ENTRIES = (") + len("COMMAND_ENTRIES = (")
        exported = [name.strip() for name in module[start:module.index(")", start)].split(",") if name.strip()]
        self.assertEqual(exported, [command.entry for command in COMMANDS])

    def test_menu_and_toolbar_are_titled_mathtype_rs(self):
        root = ET.fromstring(self.files["Addons.xcu"])
        addon_ui = named(root, "AddonUI")[0]
        menu = named(addon_ui, "OfficeMenuBar")[0][0]
        self.assertEqual(prop_of(menu, "Title"), {"zh-CN": "MathType-rs", "en": "MathType-rs"})

        # The toolbar's title lives in WriterWindowState.xcu, under the resource
        # URL the layout manager derives from the toolbar node's name.
        toolbar_node = named(addon_ui, "OfficeToolBar")[0][0].get(OOR_NAME)
        state = ET.fromstring(self.files["Office/UI/WriterWindowState.xcu"])
        states = named(named(state, "UIElements")[0], "States")[0]
        self.assertEqual([node.get(OOR_NAME) for node in states],
                         ["private:resource/toolbar/addon_" + toolbar_node])
        self.assertEqual(prop_of(states[0], "UIName"), {"zh-CN": "MathType-rs", "en": "MathType-rs"})

    def test_every_command_has_its_icon_in_the_package(self):
        from mathtyper.commands import COMMANDS, ICONS

        root = ET.fromstring(self.files["Addons.xcu"])
        images = {}
        for node in named(named(root, "AddonUI")[0], "Images")[0]:
            url = text_of(prop_of(node, "URL"))
            user_defined = named(node, "UserDefinedImages")[0]
            images[url] = {name: text_of(prop_of(user_defined, name)) for name in ("ImageSmallURL", "ImageBigURL")}
        for command in COMMANDS:
            url = script_url(command.entry)
            self.assertIn(url, images, command.entry)
            icon = "%%origin%%/images/%s" % ICONS[command.entry]
            self.assertEqual(images[url], {"ImageSmallURL": icon, "ImageBigURL": icon}, command.entry)
            png = self.files["images/%s" % ICONS[command.entry]]
            self.assertEqual(png[:4], b"\x89PNG", ICONS[command.entry])
        self.assertEqual(len([name for name in self.names if name.startswith("images/")]), len(COMMANDS))

    def test_events_bind_focus_and_load_to_the_takeover_installer(self):
        root = ET.fromstring(self.files["Events.xcu"])
        urls = [node.text for node in root.iter() if node.text and "vnd.sun.star.script:" in node.text]
        self.assertEqual(len(urls), 2, urls)
        for url in urls:
            self.assertIn("mathtyper_addin.py$install_double_click_takeover", url)
            self.assertIn("location=user:uno_packages", url)

    def test_the_entry_module_imports_nothing_outside_the_package(self):
        module = self.files[PACKAGE_ENTRY].decode("utf-8")
        for forbidden in ("import requests", "import pip", "import unoextensions"):
            self.assertNotIn(forbidden, module)


def run_unopkg_add(oxt, profile, user, home):
    """`unopkg add` 把包装进 profile。

    以 root 运行时 unopkg 拒绝装进用户 profile，只接受 --shared 与 --bundled，而
    共享安装的包不在 Python 脚本提供器的包表里，绑定 URL 解析不出来。这时交给普通
    用户执行，HOME 也指到它可写的临时目录。
    """
    import os
    import subprocess

    from uno_harness import unprivileged_popen_options

    env = dict(os.environ)
    env["HOME"] = str(home)
    return subprocess.run(
        [
            "unopkg", "add", "-f",
            "-env:UserInstallation=" + profile.as_uri(),
            str(oxt),
        ],
        capture_output=True, text=True, timeout=120, env=env,
        **unprivileged_popen_options(user),
    )


def stage_for_unopkg(base, user):
    """把安装包放到普通用户读得到的位置；非 root 时直接用原文件。"""
    import shutil

    from uno_harness import hand_over

    oxt = build_oxt()
    if user is None:
        return oxt
    staged = base / oxt.name
    shutil.copy(oxt, staged)
    return hand_over(staged, user, 0o644)


class UnopkgSmokeTests(unittest.TestCase):
    """Registering the package must succeed wherever unopkg runs: the package's
    script directory is a layout LibreOffice's deployment accepts (a root-level
    script file fails on LibreOffice 26.2)."""

    def test_unopkg_add_succeeds_headlessly(self):
        import shutil
        import tempfile

        if shutil.which("unopkg") is None:
            self.skipTest("unopkg 不可用")
        from uno_harness import hand_over, skip_without_python_script_provider, unprivileged_user

        skip_without_python_script_provider()
        user = unprivileged_user()
        with tempfile.TemporaryDirectory(prefix="mt-addin-unopkg-") as scratch:
            base = Path(scratch)
            home = base / "home"
            home.mkdir()
            hand_over(base, user)
            result = run_unopkg_add(stage_for_unopkg(base, user), base / "profile", user, home)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


ADDON = "org.cislunarspace.mathtyper.addin"


class UiRegistrationTests(unittest.TestCase):
    """The real package registers with unopkg, LibreOffice reads its toolbar
    back with items, separators and title, and a binding URL resolves to the
    packaged script and runs. Demands unopkg, soffice and python3-uno;
    elsewhere it skips with a reason."""

    def test_the_toolbar_registers_and_a_binding_runs(self):
        import shutil

        from uno_harness import (
            Soffice,
            skip_unless_uno,
            skip_without_python_script_provider,
            unprivileged_user,
        )

        skip_unless_uno(self)
        skip_without_python_script_provider()
        if shutil.which("unopkg") is None:
            self.skipTest("unopkg 不可用")
        user = unprivileged_user()
        soffice = Soffice(user=user)
        self.addCleanup(soffice.stop)
        install = run_unopkg_add(
            stage_for_unopkg(soffice.directory, user), soffice.profile, user, soffice.home,
        )
        self.assertEqual(install.returncode, 0, install.stdout + install.stderr)
        ctx, smgr, _desktop = soffice.start()
        import uno

        def config(path):
            provider = smgr.createInstanceWithContext(
                "com.sun.star.configuration.ConfigurationProvider", ctx)
            node = uno.createUnoStruct("com.sun.star.beans.PropertyValue")
            node.Name, node.Value = "NodePath", path
            return provider.createInstanceWithArguments(
                "com.sun.star.configuration.ConfigurationAccess", (node,))

        from mathtyper.commands import GROUPED_COMMANDS

        toolbars = config("/org.openoffice.Office.Addons/AddonUI/OfficeToolBar")
        toolbar = toolbars.getByName(ADDON + ".OfficeToolBar")
        items = [name for name in toolbar.ElementNames if name.startswith("m")]
        urls = [toolbar.getByName(name).getByName("URL") for name in items]
        commands = [url for url in urls if url != "private:separator"]
        self.assertEqual(len(commands), 19)
        self.assertEqual(urls.count("private:separator"), len(GROUPED_COMMANDS) - 1)
        self.assertTrue(all(url.startswith(script_url("").split("$", 1)[0]) for url in commands))

        titles = config("/org.openoffice.Office.UI.WriterWindowState/UIElements/States")
        state = titles.getByName("private:resource/toolbar/addon_" + ADDON + ".OfficeToolBar")
        # A configuration access resolves a localized value to the running locale's.
        self.assertEqual(state.getByName("UIName"), "MathType-rs")

        # The whole chain: a binding URL resolves through the package cache and
        # runs the entry (edit_runs reads a module counter, it touches nothing;
        # each getScript reloads the module, so the count is not cumulative).
        factory = smgr.createInstanceWithContext(
            "com.sun.star.script.provider.MasterScriptProviderFactory", ctx)
        provider = factory.createScriptProvider("")
        script = provider.getScript(script_url("edit_runs"))
        self.assertIsInstance(script.invoke((), (), ())[0], int)


if __name__ == "__main__":
    unittest.main()
