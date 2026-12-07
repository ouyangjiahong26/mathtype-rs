"""HTTP client for the local conversion bridge (`mathtype-rs --serve`).

Pure Python on purpose: the module must import in any interpreter, so the unit
tests run without LibreOffice. All UNO contact lives in mathtyper.writer.

The bridge is started on demand: every request first reads the per-user
discovery file, which names the port the system assigned and the bearer token
the request must carry. When no bridge answers, the client launches one with
`--serve 0 --idle`, so nothing stays resident after the add-in stops using it.
A machine that still runs an older bridge on the fixed 8760 port keeps working
through the legacy fallback: no discovery file means the old address and no
token.
"""

import base64
import json
import ntpath
import os
import subprocess
import threading
import time
import urllib.error
import urllib.parse
import urllib.request

from mathtyper import i18n

# The discovery file and the protocol version this client speaks.
DISCOVERY_FILE = "bridge.json"
BRIDGE_PROTOCOL = 2

# The fixed address and command of bridge versions before the discovery file.
BRIDGE_BASE = "http://127.0.0.1:8760"
BRIDGE_COMMAND = "mathtype-rs --serve 0"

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
# A compose request stays open for the whole editing session, which lasts as
# long as the user keeps the editor open. Only a dead bridge process should
# fail it, not a timeout.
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


def discovery_path(platform=None, environ=None):
    """The bridge discovery file the running bridge writes, or None."""
    directory = data_directory(platform, environ)
    if not directory:
        return None
    return path_module(platform or os.name).join(directory, DISCOVERY_FILE)


def read_discovery(platform=None, environ=None):
    """The live bridge discovery, or None when the file is absent or not protocol 2.

    The answer carries the port the system assigned and the bearer token every
    request must send. A file from an older bridge, or one half-written by a
    crash, is ignored so the caller falls back to the legacy fixed port.
    """
    path = discovery_path(platform, environ)
    if not path or not os.path.isfile(path):
        return None
    try:
        with open(path, encoding="utf-8-sig") as handle:
            data = json.load(handle)
    except (OSError, ValueError):
        return None
    if not isinstance(data, dict) or data.get("protocol") != BRIDGE_PROTOCOL:
        return None
    port = data.get("port")
    token = data.get("token")
    if isinstance(port, bool) or not isinstance(port, int) or not 0 < port < 65536:
        return None
    if not isinstance(token, str) or not token:
        return None
    return data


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
        hint = i18n.text("error.bridge_install_path", path=config)
    else:
        hint = i18n.text("error.bridge_install_plain")
    return i18n.text("error.bridge_unreachable", url=base_url, hint=hint, detail=detail)


def launch_bridge(port):
    """Start one bridge process; raise BridgeUnreachable when the executable is
    missing. `port` 0 asks the system for a temporary port, which the bridge
    publishes in its discovery file. The process detaches and exits by itself
    after the idle window. PATH is not searched: only the explicit override or
    the path the installer recorded is run."""
    command = os.environ.get("MATHTYPE_RS_BRIDGE") or configured_editor()
    if not command:
        config = install_config_path()
        detail = i18n.text("error.bridge_no_install_config")
        if config:
            detail += " " + config
        raise BridgeUnreachable(unreachable_message(detail))
    if not os.path.isfile(command):
        raise BridgeUnreachable(unreachable_message(
            i18n.text("error.bridge_missing_executable", command=command)))
    try:
        subprocess.Popen(
            [command, "--serve", str(port), "--idle", str(BRIDGE_IDLE_SECONDS)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            start_new_session=True,
        )
    except OSError as error:
        raise BridgeUnreachable(unreachable_message(
            i18n.text("error.bridge_cannot_run", command=command, detail=str(error)))) from None


class Bridge:
    """One bridge endpoint. Reads the discovery file before every request,
    launches the bridge on demand and keeps using it while it answers; raises
    BridgeError subclasses on failure.

    An explicit `base_url` pins the endpoint (tests and diagnostics). Without
    one the client follows the discovery file, so a restarted bridge on a new
    port is picked up, and falls back to the legacy 8760 address when no
    discovery file exists.

    `deliver` is where an editing session's completion goes (see `compose`):
    the client hands it the callable to run, so the owner picks the thread.
    """

    def __init__(self, base_url=None, launcher=launch_bridge,
                 start_timeout=BRIDGE_START_TIMEOUT, token=None,
                 discovery=read_discovery, deliver=None):
        self._fixed = base_url is not None
        self.base_url = base_url if base_url is not None else BRIDGE_BASE
        self.token = token
        self._launcher = launcher
        self._start_timeout = start_timeout
        self._discovery = discovery
        self._deliver = deliver
        self._running = False

    def _endpoint(self):
        """The address and token to use now: discovery first, legacy address otherwise."""
        if self._fixed:
            return self.base_url, self.token
        try:
            discovery = self._discovery()
        except Exception:  # a broken discovery callable must not hide the fallback
            discovery = None
        if discovery:
            self.base_url = "http://127.0.0.1:%d" % discovery["port"]
            self.token = discovery["token"]
            return self.base_url, self.token
        self.base_url = BRIDGE_BASE
        self.token = None
        return self.base_url, None

    def convert(self, body, from_format, to_format):
        """POST /convert with the formula bytes, returning the converted text."""
        self.ensure_running()
        query = urllib.parse.urlencode({"from": from_format, "to": to_format})
        data, _headers = self._send("/convert?" + query, body, CONVERT_TIMEOUT)
        return data.decode("utf-8")

    def render_png(self, latex):
        """The LaTeX rendered as a PNG image, as bytes.

        `/convert` answers binary for `to=png`, so this reads the response raw
        instead of going through the text `convert`.
        """
        self.ensure_running()
        query = urllib.parse.urlencode({"from": "latex", "to": "png"})
        data, _headers = self._send(
            "/convert?" + query, latex.encode("utf-8"), CONVERT_TIMEOUT
        )
        return data

    def compose(self, seed, on_done):
        """Open one editing session and report its end to `on_done(error, latex)`.

        The request stays open for as long as the editor does, so it waits on
        a thread of its own and this call returns at once: the calling thread
        stays free to keep serving its caller. In the add-in that is the thread
        LibreOffice handles input on, which must not sit in this request for the
        whole session.

        `on_done` runs exactly once per session, with `error` None and `latex`
        the edited equation, or None when the session was cancelled. A bridge
        that fails is `error` and nothing is edited, a session that could not
        even be started included. Without a `deliver` it runs on the waiting
        thread, with one on the thread `deliver` chooses.
        """
        try:
            self.ensure_running()
        except Exception as error:  # noqa: BLE001 (a session that could not start)
            self._complete(on_done, error, None)
            return
        query = urllib.parse.urlencode({"seed": seed})
        path = "/compose?" + query

        def session():
            try:
                data, _headers = self._send(path, b"", COMPOSE_TIMEOUT)
                answer = json.loads(data.decode("utf-8"))
                outcome = (None, None if answer.get("cancelled") else answer.get("latex", ""))
            except Exception as error:  # noqa: BLE001 (handed to the caller's thread)
                outcome = (error, None)
            self._complete(on_done, *outcome)

        threading.Thread(target=session, name="mathtype-rs-compose", daemon=True).start()

    def _complete(self, on_done, error, latex):
        """Hand a session's end to `on_done`, on the thread `deliver` picks."""
        if self._deliver is None:
            on_done(error, latex)
        else:
            self._deliver(lambda: on_done(error, latex))

    def object(self, latex):
        """Build a MathType object for `latex`: `{ole, png, width, height}` with the
        compound file and the PNG replacement as bytes."""
        self.ensure_running()
        query = urllib.parse.urlencode({"latex": latex})
        data, _headers = self._send("/object?" + query, b"", CONVERT_TIMEOUT)
        answer = json.loads(data.decode("utf-8"))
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
        data, headers = self._send("/snippet?" + query, b"", CONVERT_TIMEOUT)
        baseline = headers.get("X-MathType-Baseline-EMU", "0")
        return data, int(baseline)

    def equation_of(self, compound_file):
        """The LaTeX inside a MathType object's compound file bytes."""
        self.ensure_running()
        data, _headers = self._send(
            "/equation-of",
            compound_file,
            CONVERT_TIMEOUT,
            headers={"Content-Type": "application/octet-stream"},
        )
        return data.decode("utf-8")

    def clipboard_write(self, latex):
        """Put `latex` on the system clipboard in every format the bridge writes
        (MTEF, HTML with MathML and OMML, LaTeX text, PNG)."""
        self.ensure_running()
        self._send(
            "/clipboard/write",
            latex.encode("utf-8"),
            CLIPBOARD_TIMEOUT,
            headers={"Content-Type": "text/plain; charset=utf-8"},
        )

    def batch(self, docx_bytes, to="omath", mode="replace"):
        """POST /batch with a .docx, returning `{report, docx}` with the report
        as a dict and the converted docx as bytes (replace mode)."""
        self.ensure_running()
        query = urllib.parse.urlencode({"to": to, "mode": mode})
        data, _headers = self._send(
            "/batch?" + query,
            docx_bytes,
            DOCUMENT_TIMEOUT,
            headers={"Content-Type": "application/octet-stream"},
        )
        answer = json.loads(data.decode("utf-8"))
        if "docx" in answer:
            answer["docx"] = base64.b64decode(answer["docx"])
        return answer

    def format_equations(self, docx_bytes, preset=None, from_source=None,
                         only=None, count=None, progid=None, parts=None):
        """POST /format-equations with a .docx, returning `{report, docx}` with
        the report as a dict and the rewritten docx as bytes when at least one
        equation object changed.

        Exactly one baseline is given: `preset` (a built-in preset id) or
        `from_source` (`clipboard` or `new-equation`). A selection is named
        either by `parts` (DOCX package part names) or by `only` (1-based
        ordinals among the objects the `progid` filter matches, with `count`
        the number of matching objects the host saw)."""
        if (preset is None) == (from_source is None):
            raise ValueError("give exactly one of preset or from_source")
        if only is not None and parts is not None:
            raise ValueError("give only or parts, not both")
        self.ensure_running()
        query = {"preset": preset} if preset is not None else {"from": from_source}
        if parts is not None:
            query["parts"] = ",".join(parts)
        if only is not None:
            query["only"] = ",".join(str(index) for index in only)
        if count is not None:
            query["count"] = str(count)
        if progid is not None:
            query["progid"] = progid
        data, _headers = self._send(
            "/format-equations?" + urllib.parse.urlencode(query),
            docx_bytes,
            DOCUMENT_TIMEOUT,
            headers={"Content-Type": "application/octet-stream"},
        )
        answer = json.loads(data.decode("utf-8"))
        if "docx" in answer:
            answer["docx"] = base64.b64decode(answer["docx"])
        return answer

    def export_html(self, docx_bytes):
        """POST /export-html with a .docx, returning the self-contained page."""
        self.ensure_running()
        data, _headers = self._send(
            "/export-html",
            docx_bytes,
            DOCUMENT_TIMEOUT,
            headers={"Content-Type": "application/octet-stream"},
        )
        return data

    def health(self):
        """Whether a bridge answers /health with this client's token. Never
        launches one: the check reports what is running, it does not start
        anything."""
        base, token = self._endpoint()
        return self._health_ok(base, token)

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
        """Make sure a bridge answers for this client, launching one if needed.

        The discovery file is the first authority. When it names a bridge that
        answers, that bridge is reused. When it is stale or absent and nothing
        answers at all, one bridge is launched with `--serve 0`: the system
        assigns the port and the bridge writes the discovery file the client
        then reads. A fresh launch must answer /health within the start timeout.
        """
        if self._running:
            return
        base, token = self._endpoint()
        if self._health_ok(base, token) or self._service_present(base, token):
            self._running = True
            return
        self._launcher(0)
        deadline = time.monotonic() + self._start_timeout
        while time.monotonic() < deadline:
            base, token = self._endpoint()
            if self._health_ok(base, token):
                self._running = True
                return
            time.sleep(BRIDGE_POLL_INTERVAL)
        raise BridgeUnreachable(unreachable_message(
            i18n.text("error.bridge_no_health", seconds=self._start_timeout),
            base,
        ))

    def _health_ok(self, base, token):
        headers = {}
        if token:
            headers["Authorization"] = "Bearer " + token
        try:
            with urllib.request.urlopen(
                urllib.request.Request(base + "/health", headers=headers),
                timeout=BRIDGE_HEALTH_TIMEOUT,
            ) as response:
                return response.status == 200
        except urllib.error.HTTPError:
            return False
        except (urllib.error.URLError, OSError):
            return False

    def _service_present(self, base, token):
        headers = {}
        if token:
            headers["Authorization"] = "Bearer " + token
        try:
            with urllib.request.urlopen(
                urllib.request.Request(base + "/health", headers=headers),
                timeout=BRIDGE_HEALTH_TIMEOUT,
            ) as response:
                response.read()
            return True
        except urllib.error.HTTPError:
            # An HTTP answer without a token means a listening service, as the
            # legacy 8760 protocol expects. With a token, a 401 means the token
            # no longer matches, so this is not a bridge this client can use.
            return token is None
        except (urllib.error.URLError, OSError):
            return False

    def _send(self, path, data, timeout, method="POST", headers=None, retry=True):
        """Send one request with the current bearer token, retrying once when the
        discovery file has moved to a new port or token.

        A 401 means the bridge restarted with a new token; a connection failure
        means it restarted on a new port. Both re-read the discovery file, and
        only a changed endpoint is worth a second attempt.
        """
        request_headers = dict(headers or {})
        base, token = self._endpoint()
        if token:
            request_headers["Authorization"] = "Bearer " + token
        request = urllib.request.Request(
            base + path, data=data, method=method, headers=request_headers
        )
        try:
            with urllib.request.urlopen(request, timeout=timeout) as response:
                self._running = True
                return response.read(), response.headers
        except urllib.error.HTTPError as error:
            detail = error.read().decode("utf-8", "replace")
            if retry and error.code == 401:
                new_base, new_token = self._endpoint()
                if (new_base, new_token) != (base, token):
                    return self._send(
                        path, data, timeout, method=method, headers=headers, retry=False
                    )
            raise BridgeFailure(error.code, detail) from None
        except (urllib.error.URLError, OSError) as error:
            self._running = False
            if retry:
                new_base, new_token = self._endpoint()
                if (new_base, new_token) != (base, token):
                    return self._send(
                        path, data, timeout, method=method, headers=headers, retry=False
                    )
            raise BridgeUnreachable(
                unreachable_message(str(error), base)
            ) from None
