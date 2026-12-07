"""Unit tests for the bridge HTTP client.

These run against a fake bridge served from an in-process http.server, so they
exercise real request construction and response parsing without soffice or a
Rust build. They cannot catch protocol drift in the real bridge; the headless
end-to-end tests live in test_writer_glue.py (UNO glue) and test_fidelity.py
(real bridge roundtrips).
"""

import http.server
import json
import os
import socketserver
import tempfile
import threading
import time
import unittest
from unittest import mock
from urllib.parse import urlparse

from mathtyper.bridge import (
    Bridge,
    BridgeFailure,
    BridgeUnreachable,
    configured_editor,
    data_directory,
    discovery_path,
    install_config_path,
    launch_bridge,
    read_discovery,
    unreachable_message,
)


class FakeBridge(http.server.BaseHTTPRequestHandler):
    """One-request fake: the test wires a handler per case."""

    protocol_version = "HTTP/1.1"

    def do_POST(self):  # noqa: N802 (http.server API)
        self.server.case(self)  # type: ignore[attr-defined]

    def do_GET(self):  # noqa: N802 (http.server API)
        self.server.case(self)  # type: ignore[attr-defined]

    def log_message(self, *args):  # silence per-request stderr
        pass


class BridgeServer:
    """Runs one FakeBridge on an ephemeral port for the duration of a case."""

    def __init__(self, case):
        self.case = case
        self.requests = []

        class Server(socketserver.TCPServer):
            allow_reuse_address = True

        self.httpd = Server(("127.0.0.1", 0), FakeBridge)
        self.httpd.case = case
        self.port = self.httpd.server_address[1]
        self.thread = threading.Thread(target=self.httpd.serve_forever, daemon=True)

    def __enter__(self):
        self.thread.start()
        return self

    def __exit__(self, *exc):
        self.httpd.shutdown()
        self.httpd.server_close()
        return False


def read_body(handler):
    length = int(handler.headers.get("Content-Length", 0))
    return handler.rfile.read(length)


class InstallConfigTests(unittest.TestCase):
    """The installer records the editor path; the bridge reads it instead of PATH."""

    def test_windows_data_directory_is_under_appdata(self):
        self.assertEqual(
            data_directory("nt", {"APPDATA": r"C:\Users\me\AppData\Roaming"}),
            r"C:\Users\me\AppData\Roaming\mathtype-rs",
        )
        self.assertIsNone(data_directory("nt", {"APPDATA": "relative"}))

    def test_unix_data_directory_prefers_xdg_and_falls_back_to_home(self):
        self.assertEqual(
            data_directory("posix", {"XDG_DATA_HOME": "/data", "HOME": "/home/me"}),
            "/data/mathtype-rs",
        )
        self.assertEqual(
            data_directory("posix", {"XDG_DATA_HOME": "relative", "HOME": "/home/me"}),
            "/home/me/.local/share/mathtype-rs",
        )
        self.assertIsNone(data_directory("posix", {"XDG_DATA_HOME": "relative"}))

    def test_install_config_names_the_editor(self):
        with tempfile.TemporaryDirectory() as directory:
            path = install_config_path("posix", {"XDG_DATA_HOME": directory})
            os.makedirs(os.path.dirname(path))
            editor = os.path.join(directory, "mathtype-rs")
            with open(path, "w", encoding="utf-8") as handle:
                json.dump({"editor": editor}, handle)
            self.assertEqual(
                configured_editor("posix", {"XDG_DATA_HOME": directory}), editor
            )

    def test_a_missing_config_has_no_editor(self):
        with tempfile.TemporaryDirectory() as directory:
            self.assertIsNone(
                configured_editor("posix", {"XDG_DATA_HOME": directory})
            )

    def test_launch_without_config_does_not_search_path(self):
        with tempfile.TemporaryDirectory() as directory, mock.patch.dict(
            os.environ,
            {"XDG_DATA_HOME": directory, "HOME": "", "MATHTYPE_RS_BRIDGE": ""},
            clear=True,
        ):
            with self.assertRaises(BridgeUnreachable) as caught:
                launch_bridge(8760)
        self.assertIn("install.json", caught.exception.message)
        self.assertNotIn("PATH", caught.exception.message)

    def test_a_configured_editor_that_is_gone_is_reported(self):
        with tempfile.TemporaryDirectory() as directory:
            config_dir = os.path.join(directory, "mathtype-rs")
            os.makedirs(config_dir)
            missing = os.path.join(directory, "removed", "mathtype-rs.exe")
            with open(os.path.join(config_dir, "install.json"), "w", encoding="utf-8") as handle:
                json.dump({"editor": missing}, handle)
            with mock.patch.dict(
                os.environ,
                {"XDG_DATA_HOME": directory, "HOME": "", "MATHTYPE_RS_BRIDGE": ""},
                clear=True,
            ):
                with self.assertRaises(BridgeUnreachable) as caught:
                    launch_bridge(8760)
        self.assertIn(missing, caught.exception.message)

    def test_launch_runs_the_editor_named_by_the_install_config(self):
        with tempfile.TemporaryDirectory() as directory:
            config_dir = os.path.join(directory, "mathtype-rs")
            os.makedirs(config_dir)
            editor = os.path.join(directory, "mathtype-rs.exe")
            with open(editor, "w", encoding="utf-8") as handle:
                handle.write("")
            with open(os.path.join(config_dir, "install.json"), "w", encoding="utf-8") as handle:
                json.dump({"editor": editor}, handle)
            with mock.patch.dict(
                os.environ,
                {"XDG_DATA_HOME": directory, "HOME": "", "MATHTYPE_RS_BRIDGE": ""},
                clear=True,
            ), mock.patch("mathtyper.bridge.subprocess.Popen") as popen:
                launch_bridge(9123)
        args = popen.call_args.args[0]
        self.assertEqual(args[:3], [editor, "--serve", "9123"])
        self.assertIn("--idle", args)


class DiscoveryTests(unittest.TestCase):
    """The bridge publishes its port and token; the client reads them and falls
    back to the legacy fixed address when the file is absent."""

    def test_discovery_path_sits_in_the_data_directory(self):
        self.assertEqual(
            discovery_path("nt", {"APPDATA": r"C:\Users\me\AppData\Roaming"}),
            r"C:\Users\me\AppData\Roaming\mathtype-rs\bridge.json",
        )
        self.assertEqual(
            discovery_path("posix", {"XDG_DATA_HOME": "/data", "HOME": "/home/me"}),
            "/data/mathtype-rs/bridge.json",
        )
        self.assertIsNone(discovery_path("posix", {}))

    def test_a_protocol_2_file_names_the_port_and_token(self):
        with tempfile.TemporaryDirectory() as directory:
            path = discovery_path("posix", {"XDG_DATA_HOME": directory})
            os.makedirs(os.path.dirname(path))
            with open(path, "w", encoding="utf-8") as handle:
                json.dump(
                    {
                        "protocol": 2,
                        "port": 43210,
                        "token": "deadbeef",
                        "pid": 7,
                        "version": "1.1.0",
                    },
                    handle,
                )
            discovery = read_discovery("posix", {"XDG_DATA_HOME": directory})
        self.assertEqual(discovery["port"], 43210)
        self.assertEqual(discovery["token"], "deadbeef")

    def test_a_missing_or_legacy_file_reads_as_none(self):
        with tempfile.TemporaryDirectory() as directory:
            environ = {"XDG_DATA_HOME": directory}
            self.assertIsNone(read_discovery("posix", environ))
            path = discovery_path("posix", environ)
            os.makedirs(os.path.dirname(path))
            with open(path, "w", encoding="utf-8") as handle:
                json.dump({"protocol": 1, "port": 8760, "token": "old"}, handle)
            self.assertIsNone(read_discovery("posix", environ))
            with open(path, "w", encoding="utf-8") as handle:
                handle.write("not json")
            self.assertIsNone(read_discovery("posix", environ))

    def test_the_legacy_address_is_used_without_a_discovery_file(self):
        bridge = Bridge(discovery=lambda: None)
        self.assertEqual(bridge._endpoint(), ("http://127.0.0.1:8760", None))

    def test_requests_carry_the_bearer_token_from_discovery(self):
        seen = {}

        def case(handler):
            seen["authorization"] = handler.headers.get("Authorization")
            read_body(handler)
            reply(handler, 200, b"x")

        with BridgeServer(case) as server:
            discovery = {
                "protocol": 2,
                "port": server.port,
                "token": "secret-token",
            }
            bridge = Bridge(discovery=lambda: discovery)
            bridge.convert(b"x", "latex", "latex")

        self.assertEqual(seen["authorization"], "Bearer secret-token")

    def test_a_401_rereads_the_discovery_file_and_retries(self):
        state = {"discovery": None}
        seen = []

        def case(handler):
            if urlparse(handler.path).path == "/health":
                reply(handler, 200, b"ok")
                return
            authorization = handler.headers.get("Authorization")
            seen.append(authorization)
            read_body(handler)
            if authorization == "Bearer old-token":
                state["discovery"] = {
                    "protocol": 2,
                    "port": state["discovery"]["port"],
                    "token": "new-token",
                }
                reply(handler, 401, b"missing or invalid bearer token")
            else:
                reply(handler, 200, b"ok")

        with BridgeServer(case) as server:
            state["discovery"] = {
                "protocol": 2,
                "port": server.port,
                "token": "old-token",
            }
            bridge = Bridge(discovery=lambda: state["discovery"])
            out = bridge.convert(b"x", "latex", "latex")

        self.assertEqual(out, "ok")
        self.assertEqual(seen, ["Bearer old-token", "Bearer new-token"])


class BridgeConvertTests(unittest.TestCase):
    def test_convert_posts_the_formula_and_returns_the_text(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            seen["body"] = read_body(handler)
            payload = "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"></math>".encode()
            handler.send_response(200)
            handler.send_header("Content-Type", "text/plain")
            handler.send_header("Content-Length", str(len(payload)))
            handler.end_headers()
            handler.wfile.write(payload)

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            out = bridge.convert("<mml/>".encode(), "mathml", "latex")

        self.assertEqual(out, '<math xmlns="http://www.w3.org/1998/Math/MathML"></math>')
        self.assertEqual(seen["path"].path, "/convert")
        self.assertEqual(seen["path"].query, "from=mathml&to=latex")
        self.assertEqual(seen["body"], b"<mml/>")

    def test_render_png_returns_the_image_bytes(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            seen["body"] = read_body(handler)
            reply(handler, 200, b"\x89PNG...", "image/png")

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            png = bridge.render_png("x^2")

        self.assertEqual(seen["path"].path, "/convert")
        self.assertEqual(seen["path"].query, "from=latex&to=png")
        self.assertEqual(seen["body"], b"x^2")
        self.assertEqual(png, b"\x89PNG...")

    def test_snippet_posts_the_form_and_returns_the_docx_with_its_baseline(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            seen["body"] = read_body(handler)
            handler.send_response(200)
            handler.send_header("Content-Type", "application/vnd.openxmlformats-officedocument.wordprocessingml.document")
            handler.send_header("X-MathType-Baseline-EMU", "45720")
            handler.send_header("Content-Length", str(len(b"<docx>")))
            handler.end_headers()
            handler.wfile.write(b"<docx>")

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            docx, baseline_emu = bridge.snippet("x=y", form="inline")

        self.assertEqual(seen["path"].path, "/snippet")
        self.assertEqual(seen["path"].query, "latex=x%3Dy&form=inline")
        self.assertEqual(seen["body"], b"")
        self.assertEqual(docx, b"<docx>")
        self.assertEqual(baseline_emu, 45720)

    def test_snippet_defaults_to_an_inline_insert(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            reply(handler, 200, b"<docx>", "application/octet-stream")

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            docx, baseline_emu = bridge.snippet("x=y")

        self.assertEqual(seen["path"].query, "latex=x%3Dy&form=inline")
        self.assertEqual(docx, b"<docx>")
        self.assertEqual(baseline_emu, 0, "a reply without the header carries no lowering")

    def test_convert_failure_carries_the_status_and_body(self):
        def case(handler):
            payload = "无法识别的 MathML".encode("utf-8")
            handler.send_response(400)
            handler.send_header("Content-Type", "text/plain")
            handler.send_header("Content-Length", str(len(payload)))
            handler.end_headers()
            handler.wfile.write(payload)

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            with self.assertRaises(BridgeFailure) as caught:
                bridge.convert("junk".encode(), "latex", "mathml")

        self.assertEqual(caught.exception.status, 400)
        self.assertIn("无法识别的 MathML", caught.exception.message)

    def test_latex_of_mathml_sends_the_cleaned_mathml_in_the_default_namespace(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            seen["body"] = read_body(handler).decode("utf-8")
            payload = b"\\frac{a}{b}"
            handler.send_response(200)
            handler.send_header("Content-Type", "text/plain; charset=utf-8")
            handler.send_header("Content-Length", str(len(payload)))
            handler.end_headers()
            handler.wfile.write(payload)

        # What LibreOffice's Math model exports: prefixed elements under <semantics>, with
        # the StarMath source in an <annotation> the bridge would reject.
        exported = (
            '<m:math xmlns:m="http://www.w3.org/1998/Math/MathML">'
            '<m:semantics><m:mfrac><m:mi>a</m:mi><m:mi>b</m:mi></m:mfrac>'
            '<m:annotation encoding="StarMath 5.0">a over b</m:annotation></m:semantics></m:math>'
        )
        with BridgeServer(case) as server:
            latex = Bridge(f"http://127.0.0.1:{server.port}").latex_of_mathml(exported)

        self.assertEqual(latex, "\\frac{a}{b}")
        self.assertEqual(seen["path"].path, "/convert")
        self.assertEqual(seen["path"].query, "from=mathml&to=latex")
        self.assertNotIn("semantics", seen["body"])
        self.assertNotIn("annotation", seen["body"])
        self.assertNotIn("<m:", seen["body"])
        self.assertIn('<math xmlns="http://www.w3.org/1998/Math/MathML">', seen["body"])

    def test_unreachable_bridge_names_the_port_and_the_command(self):
        launched = []
        bridge = Bridge(
            "http://127.0.0.1:1",
            launcher=lambda port: launched.append(port),
            start_timeout=0.4,
        )
        with self.assertRaises(BridgeUnreachable) as caught:
            bridge.convert(b"x", "latex", "mathml")

        message = caught.exception.message
        self.assertIn("http://127.0.0.1:1", message)
        self.assertIn("mathtype-rs --serve 0", message)
        self.assertEqual(launched, [0], "a launch always asks for a temporary port")


class EnsureRunningTests(unittest.TestCase):
    """The lazy start: convert/compose check the bridge, spawn it if it is down,
    and wait for health before proceeding."""

    HEALTHY = "<converted/>"

    def _healthy_server(self, port, delay=0.0):
        def run():
            if delay:
                time.sleep(delay)

            class Reusable(socketserver.TCPServer):
                allow_reuse_address = True

            httpd = Reusable(("127.0.0.1", port), FakeBridge)

            def case(handler):
                payload = self.HEALTHY.encode()
                handler.send_response(200)
                handler.send_header("Content-Length", str(len(payload)))
                handler.end_headers()
                handler.wfile.write(payload)

            httpd.case = case
            httpd.serve_forever()

        thread = threading.Thread(target=run, daemon=True)
        thread.start()
        return thread

    def test_convert_skips_the_launcher_when_the_bridge_answers(self):
        launched = []
        health_hits = []

        def case(handler):
            from urllib.parse import urlparse

            path = urlparse(handler.path).path
            if path == "/health":
                health_hits.append(path)
                payload = b"ok"
            else:
                read_body(handler)
                payload = self.HEALTHY.encode()
            handler.send_response(200)
            handler.send_header("Content-Length", str(len(payload)))
            handler.end_headers()
            handler.wfile.write(payload)

        with BridgeServer(case) as server:
            bridge = Bridge(
                f"http://127.0.0.1:{server.port}",
                launcher=lambda port: launched.append(port),
            )
            out = bridge.convert(b"x", "latex", "mathml")

        self.assertEqual(out, self.HEALTHY)
        self.assertEqual(launched, [], "a healthy bridge must not be spawned again")
        self.assertGreaterEqual(len(health_hits), 1)

    @staticmethod
    def _free_port():
        import socket

        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            return probe.getsockname()[1]

    def test_convert_starts_the_bridge_on_a_temporary_port_when_it_is_down(self):
        port = self._free_port()
        launched = []
        state = {"discovery": None}

        def launcher(bridge_port):
            launched.append(bridge_port)
            self._healthy_server(port, delay=0.6)
            state["discovery"] = {"protocol": 2, "port": port, "token": "token"}

        bridge = Bridge(
            discovery=lambda: state["discovery"],
            launcher=launcher,
            start_timeout=10,
        )
        out = bridge.convert(b"x", "latex", "mathml")

        self.assertEqual(launched, [0], "--serve 0 asks the system for a port")
        self.assertEqual(out, self.HEALTHY)
        self.assertEqual(bridge.base_url, "http://127.0.0.1:%d" % port)

    def test_a_healthy_bridge_is_not_probed_again_until_a_request_fails(self):
        health_hits = []

        def case(handler):
            from urllib.parse import urlparse

            if urlparse(handler.path).path == "/health":
                health_hits.append(1)
                payload = b"ok"
            else:
                read_body(handler)
                payload = self.HEALTHY.encode()
            handler.send_response(200)
            handler.send_header("Content-Length", str(len(payload)))
            handler.end_headers()
            handler.wfile.write(payload)

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}", launcher=lambda port: None)
            for _ in range(3):
                bridge.convert(b"x", "latex", "mathml")

        # One probe on the first request, then the cached answer: three requests,
        # one health check.
        self.assertEqual(len(health_hits), 1)

    def test_a_failed_launch_surfaces_the_install_hint(self):
        def launcher(port):
            raise BridgeUnreachable(unreachable_message("没有找到安装路径配置"))

        bridge = Bridge("http://127.0.0.1:18794", launcher=launcher)
        with self.assertRaises(BridgeUnreachable) as caught:
            bridge.convert(b"x", "latex", "mathml")

        self.assertIn("install.json", caught.exception.message)

    def test_a_launch_that_never_comes_up_times_out(self):
        bridge = Bridge(
            "http://127.0.0.1:18795",
            launcher=lambda port: None,
            start_timeout=0.4,
        )
        with self.assertRaises(BridgeUnreachable) as caught:
            bridge.convert(b"x", "latex", "mathml")

        self.assertIn("install.json", caught.exception.message)


class BridgeComposeTests(unittest.TestCase):
    """`compose` opens an editing session, a request that stays open for as long as the
    editor does. The caller is not kept waiting with it: the request waits on a thread
    of its own, and the outcome reaches the caller through `on_done(error, latex)`
    once the editor closes."""

    @staticmethod
    def _answer(handler, payload, status=200):
        handler.send_response(status)
        handler.send_header("Content-Type", "application/json")
        handler.send_header("Content-Length", str(len(payload)))
        handler.end_headers()
        handler.wfile.write(payload)

    def _wait_for(self, condition, what):
        """Block until `condition()` holds, and fail naming `what` when it never does."""
        deadline = time.monotonic() + 5.0
        while not condition() and time.monotonic() < deadline:
            time.sleep(0.01)
        self.assertTrue(condition(), "%s was not reported within 5 s" % what)

    def test_compose_returns_while_the_editor_is_open_and_then_reports_the_latex(self):
        seen, done, delivered = {}, [], []
        released = threading.Event()

        def case(handler):
            seen["path"] = urlparse(handler.path)
            if seen["path"].path == "/health":
                self._answer(handler, b"ok")
                return
            released.wait(10)
            self._answer(handler, json.dumps({"latex": "x^2"}).encode())

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}", deliver=delivered.append)
            bridge.compose("\\frac{a}{b}", lambda error, latex: done.append((error, latex)))
            self._wait_for(lambda: "path" in seen, "the request")
            self.assertEqual(delivered, [], "the editor is still open")
            released.set()
            self._wait_for(lambda: len(delivered) == 1, "the completion")
            delivered[0]()

        self.assertEqual(done, [(None, "x^2")])
        self.assertEqual(seen["path"].path, "/compose")
        self.assertIn("seed=%5Cfrac%7Ba%7D%7Bb%7D", seen["path"].query)

    def test_compose_reports_a_cancelled_session_as_no_equation(self):
        done, delivered = [], []

        def case(handler):
            self._answer(handler, json.dumps({"latex": "", "cancelled": True}).encode())

        with BridgeServer(case) as server:
            Bridge(f"http://127.0.0.1:{server.port}", deliver=delivered.append).compose(
                "seed", lambda error, latex: done.append((error, latex)))
            self._wait_for(lambda: len(delivered) == 1, "the completion")
            delivered[0]()

        self.assertEqual(done, [(None, None)])

    def test_a_failed_session_reaches_the_caller_as_a_bridge_failure(self):
        done, delivered = [], []

        def case(handler):
            payload = "编辑器没有产出公式".encode("utf-8")
            handler.send_response(400)
            handler.send_header("Content-Type", "text/plain")
            handler.send_header("Content-Length", str(len(payload)))
            handler.end_headers()
            handler.wfile.write(payload)

        with BridgeServer(case) as server:
            Bridge(f"http://127.0.0.1:{server.port}", deliver=delivered.append).compose(
                "", lambda error, latex: done.append((error, latex)))
            self._wait_for(lambda: len(delivered) == 1, "the completion")
            delivered[0]()

        [(error, latex)] = done
        self.assertIsInstance(error, BridgeFailure)
        self.assertEqual(error.status, 400)
        self.assertIsNone(latex)

    def test_a_bridge_that_cannot_be_started_fails_the_session(self):
        # The caller is promised one report per session, and holds state until it
        # comes: a session that never got started is reported like a failed one.
        done, delivered = [], []
        bridge = Bridge("http://127.0.0.1:1", launcher=lambda port: None,
                        start_timeout=0.4, deliver=delivered.append)

        bridge.compose("", lambda error, latex: done.append((error, latex)))
        self._wait_for(lambda: len(delivered) == 1, "the completion")
        delivered[0]()

        self.assertIsInstance(done[0][0], BridgeUnreachable)
        self.assertIsNone(done[0][1])

    def test_a_bridge_that_stops_answering_mid_session_is_reported_once(self):
        done = []
        calls = []

        def case(handler):
            # Headers promise ten bytes, then the connection closes after three.
            handler.wfile.write(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nabc")
            handler.close_connection = True

        with BridgeServer(case) as server:
            # Without a `deliver` the completion runs on the waiting thread.
            def on_done(error, latex):
                calls.append(threading.current_thread().name)
                done.append((error, latex))

            Bridge(f"http://127.0.0.1:{server.port}").compose("", on_done)
            self._wait_for(lambda: done, "the completion")

        self.assertEqual(len(done), 1, "the completion runs exactly once")
        self.assertIsInstance(done[0][0], Exception)
        self.assertEqual(calls, ["mathtype-rs-compose"])


if __name__ == "__main__":
    unittest.main()


def reply(handler, status, payload, content_type="text/plain"):
    handler.send_response(status)
    handler.send_header("Content-Type", content_type)
    handler.send_header("Content-Length", str(len(payload)))
    handler.end_headers()
    handler.wfile.write(payload)


class BridgeDocumentTests(unittest.TestCase):
    """The endpoints the document-level and clipboard commands use."""

    def test_clipboard_write_posts_the_latex_body(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            seen["body"] = read_body(handler)
            reply(handler, 200, b'{"ok":true,"latex":"x"}', "application/json")

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            bridge.clipboard_write("\\frac{a}{b}")

        self.assertEqual(seen["path"].path, "/clipboard/write")
        self.assertEqual(seen["path"].query, "")
        self.assertEqual(seen["body"], b"\\frac{a}{b}")

    def test_batch_posts_the_docx_and_decodes_the_answer(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            seen["body"] = read_body(handler)
            payload = json.dumps({
                "report": {"total": 2, "succeeded": 2, "failures": []},
                "docx": "Q09OVkVSVEVE",
            }).encode()
            reply(handler, 200, payload, "application/json")

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            answer = bridge.batch(b"<docx>")

        self.assertEqual(seen["path"].path, "/batch")
        self.assertEqual(seen["path"].query, "to=omath&mode=replace")
        self.assertEqual(seen["body"], b"<docx>")
        self.assertEqual(answer["report"]["succeeded"], 2)
        self.assertEqual(answer["docx"], b"CONVERTED")

    def test_format_equations_posts_the_preset_and_decodes_the_answer(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            seen["body"] = read_body(handler)
            payload = json.dumps({
                "report": {"preset": "紧凑", "total": 1, "succeeded": 1, "failures": []},
                "docx": "Rk9STUFUVEVE",
            }).encode()
            reply(handler, 200, payload, "application/json")

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            answer = bridge.format_equations(b"<docx>", "compact")

        self.assertEqual(seen["path"].path, "/format-equations")
        self.assertEqual(seen["path"].query, "preset=compact")
        self.assertEqual(seen["body"], b"<docx>")
        self.assertEqual(answer["report"]["succeeded"], 1)
        self.assertEqual(answer["docx"], b"FORMATTED")

    def test_format_equations_sends_the_selection_and_source_params(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            seen["body"] = read_body(handler)
            payload = json.dumps({
                "report": {"preset": "剪贴板", "total": 2, "succeeded": 2, "failures": []},
                "docx": "Rk9STUFUVEVE",
                "skipped": 1,
            }).encode()
            reply(handler, 200, payload, "application/json")

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            answer = bridge.format_equations(
                b"<docx>",
                from_source="clipboard",
                only=[1, 3],
                count=4,
                progid="MathTypeRs,Equation.DSMT4",
            )

        self.assertEqual(seen["path"].path, "/format-equations")
        self.assertEqual(
            seen["path"].query,
            "from=clipboard&only=1%2C3&count=4&progid=MathTypeRs%2CEquation.DSMT4",
        )
        self.assertEqual(seen["body"], b"<docx>")
        self.assertEqual(answer["skipped"], 1)

    def test_format_equations_sends_parts(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            seen["body"] = read_body(handler)
            payload = json.dumps({
                "report": {"preset": "紧凑", "total": 2, "succeeded": 2, "failures": []},
                "docx": "Rk9STUFUVEVE",
            }).encode()
            reply(handler, 200, payload, "application/json")

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            bridge.format_equations(
                b"<docx>",
                preset="compact",
                parts=[
                    "word/embeddings/oleObject1.bin",
                    "word/embeddings/oleObject2.bin",
                ],
            )

        self.assertEqual(
            seen["path"].query,
            "preset=compact&parts=word%2Fembeddings%2FoleObject1.bin%2C"
            "word%2Fembeddings%2FoleObject2.bin",
        )

    def test_format_equations_refuses_two_or_no_baselines(self):
        bridge = Bridge("http://127.0.0.1:1")
        with self.assertRaises(ValueError):
            bridge.format_equations(b"<docx>")
        with self.assertRaises(ValueError):
            bridge.format_equations(b"<docx>", preset="compact", from_source="clipboard")
        with self.assertRaises(ValueError):
            bridge.format_equations(
                b"<docx>", preset="compact", only=[1], parts=["word/embeddings/oleObject1.bin"]
            )

    def test_export_html_returns_the_page_bytes(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            seen["body"] = read_body(handler)
            reply(handler, 200, "<html/>".encode(), "text/html")

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            html = bridge.export_html(b"<docx>")

        self.assertEqual(seen["path"].path, "/export-html")
        self.assertEqual(seen["body"], b"<docx>")
        self.assertEqual(html, b"<html/>")


class BridgeHealthTests(unittest.TestCase):
    def test_health_is_true_on_200_and_false_on_an_error_status(self):
        def ok(handler):
            reply(handler, 200, b"ok")

        def down(handler):
            reply(handler, 503, b"busy")

        with BridgeServer(ok) as server:
            self.assertTrue(Bridge(f"http://127.0.0.1:{server.port}").health())
        with BridgeServer(down) as server:
            self.assertFalse(Bridge(f"http://127.0.0.1:{server.port}").health())

    def test_health_never_launches_a_bridge(self):
        launched = []

        def launcher(port):
            launched.append(port)

        with BridgeServer(lambda handler: reply(handler, 200, b"ok")) as server:
            # A port nothing listens on: the server above is only used to pick a
            # free port, and the request goes to the port after it.
            bridge = Bridge(f"http://127.0.0.1:{server.port + 1}", launcher=launcher)
            self.assertFalse(bridge.health())
        self.assertEqual(launched, [])
