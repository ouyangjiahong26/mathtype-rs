"""Shared environment helpers for the headless UNO tests.

Every helper degrades to an explicit skip reason: the tests demand soffice and
python3-uno, and CI images without those packages must show *why* they skip,
not silently pass. See ci/README.md for the image packages still missing.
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
        raise unittest.SkipTest("python3-uno 不可用（CI 镜像尚未补装，见 ci/README.md）")
    if not soffice_available():
        raise unittest.SkipTest("soffice 不可用（安装 libreoffice-writer 与 libreoffice-math）")


class Soffice:
    """One headless soffice instance with a throwaway profile and a UNO socket."""

    def __init__(self):
        self.directory = Path(tempfile.mkdtemp(prefix="mt-addin-uno-"))
        self.profile = self.directory / "profile"
        self.port = self._free_port()
        self.process = None

    @staticmethod
    def _free_port():
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            return probe.getsockname()[1]

    def start(self):
        self.process = subprocess.Popen(
            [
                "soffice", "--headless", "--invisible", "--norestore",
                "--nologo", "--nofirststartwizard",
                "-env:UserInstallation=" + self.profile.as_uri(),
                "--accept=socket,host=localhost,port=%d;urp;" % self.port,
            ],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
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

    def __init__(self, binary, port):
        self.binary = str(binary)
        self.port = port
        self.process = None

    def __enter__(self):
        env = dict(os.environ)
        fake = Path(tempfile.mkdtemp(prefix="mt-addin-fake-editor-")) / "editor.sh"
        # Writes the seed back unchanged and exits 0: a "saved without changes" session.
        fake.write_text('#!/bin/sh\ncat "$1" > "$1.tmp" && mv "$1.tmp" "$1"\n')
        fake.chmod(0o755)
        env["MATHTYPE_RS_EDITOR"] = str(fake)
        self.process = subprocess.Popen(
            [self.binary, "--serve", str(self.port), "--idle", "600"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env,
        )
        deadline = time.monotonic() + 30
        import urllib.request

        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RuntimeError("mathtype-rs --serve 提前退出")
            try:
                with urllib.request.urlopen(
                    "http://127.0.0.1:%d/health" % self.port, timeout=2
                ) as response:
                    if response.status == 200:
                        return self
            except Exception:  # noqa: BLE001 (retry until the port answers)
                time.sleep(0.3)
        raise RuntimeError("桥健康检查超时")

    def stop(self):
        if self.process is not None:
            self.process.terminate()
            try:
                self.process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.process.kill()

    def __exit__(self, *exc):
        self.stop()
        return False


def start_bridge():
    """Start a real bridge on a fresh port; returns a Bridge, or skips.

    The caller registers `process.stop()` in its own cleanup.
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
    process = BridgeProcess(binary, port)
    process.__enter__()
    return process, Bridge("http://127.0.0.1:%d" % port)
