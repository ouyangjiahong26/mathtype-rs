"""Shared environment helpers for the headless UNO tests.

Every helper degrades to an explicit skip reason: the tests demand soffice,
python3-uno and LibreOffice's Python script provider, and a machine without
them must show *why* it skipped, not silently pass. The packages and their
roles are listed in docs/testing.md.
"""

import shutil
import socket
import os
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[3]

# Every bridge the tests start, directly through BridgeProcess or lazily through the add-in's
# own launcher (which inherits this environment), uses a fake editor: an editing session
# writes its seed back unchanged and exits, so no window ever opens on the desktop. The
# Rust tests use the same MATHTYPE_RS_EDITOR mechanism.
_FAKE_EDITOR = Path(tempfile.mkdtemp(prefix="mt-addin-fake-editor-")) / "editor.sh"
_FAKE_EDITOR.write_text('#!/bin/sh\ncat "$1" > "$1.tmp" && mv "$1.tmp" "$1"\n')
_FAKE_EDITOR.chmod(0o755)
os.environ.setdefault("MATHTYPE_RS_EDITOR", str(_FAKE_EDITOR))


def skip_without(reason, *missing):
    if missing:
        raise unittest.SkipTest(reason)


def uno_available():
    try:
        import uno  # noqa: F401
        return True
    except ImportError:
        return False


def soffice_available():
    return shutil.which("soffice") is not None


_SCRIPT_PROVIDER_RDB = Path("services") / "scriptproviderforpython.rdb"


def python_script_provider_installed():
    """Whether LibreOffice's Python script provider is registered.

    `python3-uno` ships the loader but not the provider registration: with only that
    package, every `vnd.sun.star.script:` URL resolves to an empty interface and
    `unopkg add` refuses the add-in with "An error occurred while enabling: python".
    Both read like bugs in the add-in, so the tests that need the provider ask the
    installation first. The registration file sits beside `soffice`, which the wrapper
    in PATH links to.
    """
    executable = shutil.which("soffice")
    if executable is None:
        return False
    return (Path(executable).resolve().parent / _SCRIPT_PROVIDER_RDB).is_file()


def skip_without_python_script_provider():
    if python_script_provider_installed():
        return
    program = Path(shutil.which("soffice") or "soffice").resolve().parent
    raise unittest.SkipTest(
        "缺少 LibreOffice 的 Python 脚本提供器：%s 不存在，脚本 URL 会解析成空接口，"
        "unopkg 也装不上本包。装的包叫 libreoffice-script-provider-python"
        % (program / _SCRIPT_PROVIDER_RDB)
    )


def bridge_binary():
    """Locate a built bridge binary, building it once if cargo is available."""
    # Prefer the debug build: it is what `cargo build` refreshes, and the release one
    # is often stale during development.
    for profile in ("debug", "release"):
        candidate = REPO_ROOT / "target" / profile / "mathtype-rs"
        if candidate.is_file():
            return candidate
    if shutil.which("cargo") is None:
        return None
    build = subprocess.run(
        ["cargo", "build", "-p", "mathtype-rs", "--bin", "mathtype-rs"],
        cwd=REPO_ROOT, capture_output=True, text=True,
    )
    if build.returncode != 0:
        return None
    built = REPO_ROOT / "target" / "debug" / "mathtype-rs"
    return built if built.is_file() else None


def skip_unless_uno(test_case):
    if not uno_available():
        raise unittest.SkipTest("python3-uno 不可用（包名 python3-uno）")
    if not soffice_available():
        raise unittest.SkipTest("soffice 不可用（安装 libreoffice-writer 与 libreoffice-math）")


UNPRIVILEGED_USER = "nobody"


def unprivileged_user():
    """以 root 运行时返回借来跑 soffice 与 unopkg 的普通用户，否则 None。

    容器作业以 root 跑，而 unopkg 拒绝以 root 装进用户 profile，只接受 `--shared`
    与 `--bundled`；共享安装的包不在 Python 脚本提供器的包表里，绑定 URL 解析不出
    来。镜像里没有现成的普通用户，借系统自带的 nobody 执行，HOME 与 profile 放在
    它可写的临时目录。非 root 时用当前用户，与手工跑没有区别。
    """
    if not (hasattr(os, "geteuid") and os.geteuid() == 0):
        return None
    return UNPRIVILEGED_USER


def unprivileged_ids(user):
    import pwd

    entry = pwd.getpwnam(user)
    return entry.pw_uid, entry.pw_gid


def hand_over(path, user, mode=0o755):
    """把临时目录交给普通用户，子进程才写得进去。"""
    path.chmod(mode)
    if user is None:
        return path
    uid, gid = unprivileged_ids(user)
    for target in (path, *path.rglob("*")):
        os.chown(target, uid, gid)
    return path


def unprivileged_popen_options(user):
    """`subprocess` 切到普通用户所需的参数，非 root 时为空。"""
    if user is None:
        return {}
    return {"user": user, "group": unprivileged_ids(user)[1]}


class Soffice:
    """One headless soffice instance with a throwaway profile and a UNO socket."""

    def __init__(self, user=None):
        self.user = user
        self.directory = Path(tempfile.mkdtemp(prefix="mt-addin-uno-"))
        self.home = self.directory / "home"
        self.home.mkdir()
        self.profile = self.directory / "profile"
        hand_over(self.directory, user)
        hand_over(self.home, user)
        self.port = self._free_port()
        self.process = None

    @staticmethod
    def _free_port():
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            return probe.getsockname()[1]

    def start(self):
        env = dict(os.environ)
        env["HOME"] = str(self.home)
        self.process = subprocess.Popen(
            [
                "soffice", "--headless", "--invisible", "--norestore",
                "--nologo", "--nofirststartwizard",
                "-env:UserInstallation=" + self.profile.as_uri(),
                "--accept=socket,host=localhost,port=%d;urp;" % self.port,
            ],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env,
            **unprivileged_popen_options(self.user),
        )
        return self._connect()

    def _connect(self):
        import uno

        deadline = time.monotonic() + 60
        last = None
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RuntimeError("soffice 在连接前退出")
            local = uno.getComponentContext()
            resolver = local.ServiceManager.createInstanceWithContext(
                "com.sun.star.bridge.UnoUrlResolver", local)
            try:
                ctx = resolver.resolve(
                    "uno:socket,host=localhost,port=%d;urp;"
                    "StarOffice.ComponentContext" % self.port)
                smgr = ctx.ServiceManager
                desktop = smgr.createInstanceWithContext(
                    "com.sun.star.frame.Desktop", ctx)
                return ctx, smgr, desktop
            except Exception as error:  # noqa: BLE001 (retry until socket is up)
                last = error
                time.sleep(0.5)
        raise RuntimeError("UNO 连接超时: %s" % last)

    def stop(self):
        if self.process is not None:
            self.process.terminate()
            try:
                self.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.process.kill()
        shutil.rmtree(self.directory, ignore_errors=True)


class SofficeCase(unittest.TestCase):
    """Base for tests that need one soffice instance and scratch documents."""

    def setUp(self):
        skip_unless_uno(self)
        self.soffice = Soffice()
        self.ctx, self.smgr, self.desktop = self.soffice.start()
        self.addCleanup(self.soffice.stop)
        self.scratch = self.soffice.directory / "docs"
        self.scratch.mkdir()

    def new_writer_document(self):
        from com.sun.star.beans import PropertyValue

        hidden = PropertyValue()
        hidden.Name = "Hidden"
        hidden.Value = True
        doc = self.desktop.loadComponentFromURL(
            "private:factory/swriter", "_blank", 0, (hidden,))
        self.addCleanup(self.quiet_close, doc)
        return doc

    def quiet_close(self, doc):
        try:
            doc.close(False)
        except Exception:  # noqa: BLE001 (already gone with soffice)
            pass

    def file_url(self, name):
        return self.scratch.joinpath(name).as_uri()


class BridgeProcess:
    """One `mathtype-rs --serve` subprocess for the real conversion endpoints.

    The bridge is started with `MATHTYPE_RS_EDITOR` pointing at a fake editor, so an
    editing session (`/compose`, `/activate`) in a test returns the seed unchanged and
    never opens a window on the desktop. The Rust tests use the same mechanism.
    """

    def __init__(self, binary, port, data_dir=None, editor=None, editor_env=None):
        self.binary = str(binary)
        self.port = port
        self.process = None
        # `editor` replaces the stand-in below; `editor_env` is extra environment
        # for the bridge process, which the editors it starts inherit.
        self.editor = editor
        self.editor_env = dict(editor_env or {})
        # A private data directory keeps this bridge's discovery file and token away
        # from the user's real bridge and from other test cases.
        self.data_dir = Path(data_dir or tempfile.mkdtemp(prefix="mt-addin-bridge-data-"))
        self.token = None

    def __enter__(self):
        env = dict(os.environ)
        if self.editor is None:
            # Writes the seed back unchanged and exits 0: a "saved without changes" session.
            self.editor = Path(tempfile.mkdtemp(prefix="mt-addin-fake-editor-")) / "editor.sh"
            self.editor.write_text('#!/bin/sh\ncat "$1" > "$1.tmp" && mv "$1.tmp" "$1"\n')
            self.editor.chmod(0o755)
        env["MATHTYPE_RS_EDITOR"] = str(self.editor)
        env.update(self.editor_env)
        env["XDG_DATA_HOME"] = str(self.data_dir)
        env["APPDATA"] = str(self.data_dir)
        self.process = subprocess.Popen(
            [self.binary, "--serve", str(self.port), "--idle", "600"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env,
        )
        deadline = time.monotonic() + 30
        import urllib.error
        import urllib.request

        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RuntimeError("mathtype-rs --serve 提前退出")
            discovery = self.discovery()
            if discovery is not None:
                self.token = discovery["token"]
                request = urllib.request.Request(
                    "http://127.0.0.1:%d/health" % self.port,
                    headers={"Authorization": "Bearer " + self.token},
                )
                try:
                    with urllib.request.urlopen(request, timeout=2) as response:
                        if response.status == 200:
                            return self
                except (urllib.error.URLError, OSError, urllib.error.HTTPError):
                    pass
            time.sleep(0.3)
        raise RuntimeError("桥健康检查超时")

    def discovery(self):
        """The protocol 2 discovery file this bridge wrote, when it is there yet."""
        from mathtyper.bridge import read_discovery

        return read_discovery(environ={
            "XDG_DATA_HOME": str(self.data_dir),
            "APPDATA": str(self.data_dir),
        })

    def stop(self):
        if self.process is not None:
            self.process.terminate()
            try:
                self.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.process.kill()
        shutil.rmtree(self.data_dir, ignore_errors=True)

    def __exit__(self, *exc):
        self.stop()
        return False


def start_bridge(editor=None, editor_env=None, data_dir=None):
    """Start a real bridge on a fresh port; returns a Bridge, or skips.

    `editor` replaces the stand-in editor and `editor_env` adds to the
    environment the bridge hands it. `data_dir` names the data directory the
    bridge publishes its discovery file in; by default a private one. The
    add-in running inside soffice reads that file from the directory named in
    soffice's own environment, so a test whose add-in must reach the test's
    bridge names the same directory here and in `XDG_DATA_HOME` (and
    `APPDATA`) before soffice starts. The caller registers `process.stop()` in
    its own cleanup.
    """
    from mathtyper.bridge import Bridge

    binary = bridge_binary()
    if binary is None:
        raise unittest.SkipTest(
            "没有可用的 mathtype-rs 二进制（cargo 构建失败或缺 cargo）"
        )
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    process = BridgeProcess(binary, port, data_dir=data_dir, editor=editor, editor_env=editor_env)
    process.__enter__()
    # The client follows the same discovery file the add-in reads, so the token and the
    # private data directory are exercised together.
    bridge = Bridge(discovery=process.discovery)
    return process, bridge
