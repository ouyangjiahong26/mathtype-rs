"""HTTP client for the local conversion bridge (`mathtype-rs --serve`).

Pure Python on purpose: the module must import in any interpreter, so the unit
tests run without LibreOffice. All UNO contact lives in mathtyper.writer.

The bridge is started on demand: every request first checks `/health`, and when
the bridge is down the client launches one with `--idle`, so nothing stays
resident after the add-in stops using it.
"""

import base64
import json
import ntpath
import os
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request
from urllib.parse import urlparse

# Single source of truth for the bridge address, matching the WPS add-in.
BRIDGE_BASE = "http://127.0.0.1:8760"
BRIDGE_COMMAND = "mathtype-rs --serve 8760"

# The installer writes the editor path here, in the same user data directory
# the editor uses for its library and settings.
INSTALL_FILE = "install.json"

# The launched bridge exits by itself after this many seconds without requests.
BRIDGE_IDLE_SECONDS = 900
# How long a fresh launch may take before the first /health answer.
BRIDGE_START_TIMEOUT = 20.0
BRIDGE_POLL_INTERVAL = 0.25
BRIDGE_HEALTH_TIMEOUT = 2.0

CONVERT_TIMEOUT = 30
# The clipboard write renders a PNG; a whole document converts in seconds, but
# a thesis with hundreds of equations may take longer.
CLIPBOARD_TIMEOUT = 60
DOCUMENT_TIMEOUT = 10 * 60
# A compose request blocks for the whole editing session, which lasts as long
# as the user keeps the editor open. Only a dead bridge process should fail it,
# not a timeout.
COMPOSE_TIMEOUT = 12 * 60 * 60


class BridgeError(Exception):
    """Base for bridge failures; `message` is the user-facing text."""

    def __init__(self, message):
        super().__init__(message)
        self.message = message


class BridgeUnreachable(BridgeError):
    """The bridge is not listening and could not be started."""


class BridgeFailure(BridgeError):
    """The bridge answered with an HTTP error; `status` carries the code."""

    def __init__(self, status, message):
        super().__init__(message)
        self.status = status


def path_module(platform):
    """The path rules of `platform`: `ntpath` on Windows, `os.path` elsewhere."""
    return ntpath if platform == "nt" else os.path


def data_directory(platform=None, environ=None):
    """The editor's user data directory, resolved the way the editor resolves it.

    Windows uses `%APPDATA%\\mathtype-rs`, other systems use
    `$XDG_DATA_HOME/mathtype-rs` or `~/.local/share/mathtype-rs`. A relative
    variable names no usable directory and is ignored.
    """
    platform = os.name if platform is None else platform
    environ = os.environ if environ is None else environ
    paths = path_module(platform)
    if platform == "nt":
        base = environ.get("APPDATA", "")
        if not base or not paths.isabs(base):
            return None
        return paths.join(base, "mathtype-rs")
    base = environ.get("XDG_DATA_HOME", "")
    if base and paths.isabs(base):
        return paths.join(base, "mathtype-rs")
    home = environ.get("HOME", "")
    if home:
        return paths.join(home, ".local", "share", "mathtype-rs")
    return None


def install_config_path(platform=None, environ=None):
    """The install config the installer writes, or None with no data directory."""
    directory = data_directory(platform, environ)
    if not directory:
        return None
    return path_module(platform or os.name).join(directory, INSTALL_FILE)


def configured_editor(platform=None, environ=None):
    """The editor path from the install config, or None when it is absent or unreadable."""
    path = install_config_path(platform, environ)
    if not path or not os.path.isfile(path):
        return None
    try:
        with open(path, encoding="utf-8-sig") as handle:
            data = json.load(handle)
    except (OSError, ValueError):
        return None
    editor = data.get("editor") if isinstance(data, dict) else None
    return editor if isinstance(editor, str) and editor else None


def unreachable_message(detail, base_url=BRIDGE_BASE):
    config = install_config_path()
    if config:
        hint = "请确认 mathtype-rs 已安装，安装包会把可执行文件路径写进 " + config + "。"
    else:
        hint = "请确认 mathtype-rs 已安装。"
    return (
        "本地转换服务（" + base_url + "）未能启动。\n"
        + hint + "\n"
        "也可以设置环境变量 MATHTYPE_RS_BRIDGE 指向可执行文件，或手动运行 "
        + BRIDGE_COMMAND + "。\n\n"
        "详细信息：" + detail
    )


def launch_bridge(port):
    """Start one bridge process for `port`; raise BridgeUnreachable when the
    executable is missing. The process detaches and exits by itself after the
    idle window. PATH is not searched: only the explicit override or the path
    the installer recorded is run."""
    command = os.environ.get("MATHTYPE_RS_BRIDGE") or configured_editor()
    if not command:
        config = install_config_path()
        detail = "没有找到安装路径配置"
        if config:
            detail += " " + config
        raise BridgeUnreachable(unreachable_message(detail))
    if not os.path.isfile(command):
        raise BridgeUnreachable(unreachable_message(
            "配置的可执行文件不存在：" + command))
    try:
        subprocess.Popen(
            [command, "--serve", str(port), "--idle", str(BRIDGE_IDLE_SECONDS)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            start_new_session=True,
        )
    except OSError as error:
        raise BridgeUnreachable(unreachable_message(
            "无法运行 " + command + "：" + str(error))) from None


class Bridge:
    """One bridge endpoint. Launches the bridge on demand and keeps using it
    while it answers; raises BridgeError subclasses on failure."""

    def __init__(self, base_url=BRIDGE_BASE, launcher=launch_bridge,
                 start_timeout=BRIDGE_START_TIMEOUT):
        self.base_url = base_url
        self._launcher = launcher
        self._start_timeout = start_timeout
        self._running = False

    def convert(self, body, from_format, to_format):
        """POST /convert with the formula bytes, returning the converted text."""
        self.ensure_running()
        query = urllib.parse.urlencode({"from": from_format, "to": to_format})
        request = urllib.request.Request(
            self.base_url + "/convert?" + query,
            data=body,
            method="POST",
        )
        return self._read_text(request, CONVERT_TIMEOUT)

    def render_png(self, latex):
        """The LaTeX rendered as a PNG image, as bytes.

        `/convert` answers binary for `to=png`, so this reads the response raw
        instead of going through the text `convert`.
        """
        self.ensure_running()
        query = urllib.parse.urlencode({"from": "latex", "to": "png"})
        request = urllib.request.Request(
            self.base_url + "/convert?" + query,
            data=latex.encode("utf-8"),
            method="POST",
        )
        return self._read_bytes(request, CONVERT_TIMEOUT)

    def compose(self, seed):
        """Open one editing session, returning the edited LaTeX or None on cancel."""
        self.ensure_running()
        query = urllib.parse.urlencode({"seed": seed})
        request = urllib.request.Request(
            self.base_url + "/compose?" + query,
            data=b"",
            method="POST",
        )
        answer = json.loads(self._read_text(request, COMPOSE_TIMEOUT))
        if answer.get("cancelled"):
            return None
        return answer.get("latex", "")

    def object(self, latex):
        """Build a MathType object for `latex`: `{ole, png, width, height}` with the
        compound file and the PNG replacement as bytes."""
        self.ensure_running()
        query = urllib.parse.urlencode({"latex": latex})
        request = urllib.request.Request(
            self.base_url + "/object?" + query,
            data=b"",
            method="POST",
        )
        answer = json.loads(self._read_text(request, CONVERT_TIMEOUT))
        return {
            "ole": base64.b64decode(answer["ole"]),
            "png": base64.b64decode(answer["png"]),
            "width": answer["width"],
            "height": answer["height"],
        }

    def snippet(self, latex, form="inline"):
        """A one-paragraph docx holding `latex` as an embedded MathType object, with the
        preview's baseline: `(docx bytes, baseline_emu)`.

        The add-in inserts it with `insertDocumentFromURL`: LibreOffice's own importer
        places unknown-CLSID objects where the UNO creator refuses them (ADR 0005).
        `baseline_emu` is the distance from the preview's bottom edge up to the equation's
        baseline, read from the `X-MathType-Baseline-EMU` header; the importer ignores
        `w:position` on an object run, so the lowering is the add-in's to apply after the
        import. A `form="display"` snippet is centred by its box and carries 0.
        """
        self.ensure_running()
        query = urllib.parse.urlencode({"latex": latex, "form": form})
        request = urllib.request.Request(
            self.base_url + "/snippet?" + query,
            data=b"",
            method="POST",
        )
        try:
            with urllib.request.urlopen(request, timeout=CONVERT_TIMEOUT) as response:
                self._running = True
                header = response.headers.get("X-MathType-Baseline-EMU", "0")
                return response.read(), int(header)
        except urllib.error.HTTPError as error:
            detail = error.read().decode("utf-8", "replace")
            raise BridgeFailure(error.code, detail) from None
        except (urllib.error.URLError, OSError) as error:
            self._running = False
            raise BridgeUnreachable(unreachable_message(str(error), self.base_url)) from None

    def equation_of(self, compound_file):
        """The LaTeX inside a MathType object's compound file bytes."""
        self.ensure_running()
        request = urllib.request.Request(
            self.base_url + "/equation-of",
            data=compound_file,
            method="POST",
            headers={"Content-Type": "application/octet-stream"},
        )
        return self._read_text(request, CONVERT_TIMEOUT)

    def clipboard_write(self, latex):
        """Put `latex` on the system clipboard in every format the bridge writes
        (MTEF, HTML with MathML and OMML, LaTeX text, PNG)."""
        self.ensure_running()
        request = urllib.request.Request(
            self.base_url + "/clipboard/write",
            data=latex.encode("utf-8"),
            method="POST",
            headers={"Content-Type": "text/plain; charset=utf-8"},
        )
        self._read_bytes(request, CLIPBOARD_TIMEOUT)

    def batch(self, docx_bytes, to="omath", mode="replace"):
        """POST /batch with a .docx, returning `{report, docx}` with the report
        as a dict and the converted docx as bytes (replace mode)."""
        self.ensure_running()
        query = urllib.parse.urlencode({"to": to, "mode": mode})
        request = urllib.request.Request(
            self.base_url + "/batch?" + query,
            data=docx_bytes,
            method="POST",
            headers={"Content-Type": "application/octet-stream"},
        )
        answer = json.loads(self._read_text(request, DOCUMENT_TIMEOUT))
        if "docx" in answer:
            answer["docx"] = base64.b64decode(answer["docx"])
        return answer

    def format_equations(self, docx_bytes, preset):
        """POST /format-equations with a .docx, returning `{report, docx}` with
        the report as a dict and the rewritten docx as bytes when at least one
        equation object changed."""
        self.ensure_running()
        query = urllib.parse.urlencode({"preset": preset})
        request = urllib.request.Request(
            self.base_url + "/format-equations?" + query,
            data=docx_bytes,
            method="POST",
            headers={"Content-Type": "application/octet-stream"},
        )
        answer = json.loads(self._read_text(request, DOCUMENT_TIMEOUT))
        if "docx" in answer:
            answer["docx"] = base64.b64decode(answer["docx"])
        return answer

    def export_html(self, docx_bytes):
        """POST /export-html with a .docx, returning the self-contained page."""
        self.ensure_running()
        request = urllib.request.Request(
            self.base_url + "/export-html",
            data=docx_bytes,
            method="POST",
            headers={"Content-Type": "application/octet-stream"},
        )
        return self._read_bytes(request, DOCUMENT_TIMEOUT)

    def health(self):
        """Whether a bridge answers /health. Never launches one: the check
        reports what is running, it does not start anything."""
        return self._health_ok()
    def latex_of_mathml(self, mathml):
        """The LaTeX for Presentation MathML, as LibreOffice's Math model exports it.

        The export wraps the body in `<semantics>` with the StarMath source in an
        `<annotation>`, which the bridge rejects, so the wrapper comes off first
        (`mmlutil`). Prefixed elements are rewritten before that: the wrapper
        patterns match the unprefixed names. The conversion itself is the bridge's
        `/convert`, no new endpoint.
        """
        from mathtyper.mmlutil import strip_semantics, to_default_namespace

        cleaned = strip_semantics(to_default_namespace(mathml))
        return self.convert(cleaned.encode("utf-8"), "mathml", "latex")

    def ensure_running(self):
        """Make sure a bridge answers on our port, launching one if needed.

        A bridge that answered the previous request is trusted until a request
        fails at connection level (that failure clears the flag), so the healthy
        path costs no extra round trip. A refusal at connection level means the
        bridge is down and gets started; anything that answers HTTP (even an
        error) is a service on our port, so the request goes through and reports
        its own failure. A fresh launch must answer /health within the start
        timeout.
        """
        if self._running:
            return
        if self._health_ok() or self._service_present():
            self._running = True
            return
        self._launcher(urlparse(self.base_url).port or 8760)
        deadline = time.monotonic() + self._start_timeout
        while time.monotonic() < deadline:
            if self._health_ok():
                self._running = True
                return
            time.sleep(BRIDGE_POLL_INTERVAL)
        raise BridgeUnreachable(unreachable_message(
            "启动后 " + str(self._start_timeout) + " 秒内没有等到健康应答",
            self.base_url,
        ))

    def _health_ok(self):
        try:
            with urllib.request.urlopen(
                self.base_url + "/health", timeout=BRIDGE_HEALTH_TIMEOUT
            ) as response:
                return response.status == 200
        except urllib.error.HTTPError:
            return False
        except (urllib.error.URLError, OSError):
            return False

    def _service_present(self):
        try:
            with urllib.request.urlopen(
                self.base_url + "/health", timeout=BRIDGE_HEALTH_TIMEOUT
            ) as response:
                response.read()
            return True
        except urllib.error.HTTPError:
            return True
        except (urllib.error.URLError, OSError):
            return False

    def _read_text(self, request, timeout):
        return self._read_bytes(request, timeout).decode("utf-8")

    def _read_bytes(self, request, timeout):
        try:
            with urllib.request.urlopen(request, timeout=timeout) as response:
                self._running = True
                return response.read()
        except urllib.error.HTTPError as error:
            detail = error.read().decode("utf-8", "replace")
            raise BridgeFailure(error.code, detail) from None
        except (urllib.error.URLError, OSError) as error:
            self._running = False
            raise BridgeUnreachable(unreachable_message(str(error), self.base_url)) from None
