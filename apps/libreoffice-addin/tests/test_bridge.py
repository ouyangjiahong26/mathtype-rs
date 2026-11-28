"""Unit tests for the bridge HTTP client.

These run against a fake bridge served from an in-process http.server, so they
exercise real request construction and response parsing without soffice or a
Rust build. They cannot catch protocol drift in the real bridge; the headless
end-to-end tests live in test_writer_glue.py (UNO glue) and test_fidelity.py
(real bridge roundtrips).
"""

import http.server
import json
import socketserver
import threading
import unittest
from urllib.parse import urlparse

from mathtyper.bridge import (
    BRIDGE_BASE,
    Bridge,
    BridgeFailure,
    BridgeUnreachable,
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

    def test_unreachable_bridge_names_the_port_and_the_command(self):
        # Port 1 on loopback stays closed in normal environments; if it ever
        # opens the assertion below fails on the message, not silently passes.
        bridge = Bridge("http://127.0.0.1:1")
        with self.assertRaises(BridgeUnreachable) as caught:
            bridge.convert(b"x", "latex", "mathml")

        message = caught.exception.message
        self.assertIn(BRIDGE_BASE, message)
        self.assertIn("mathtype-rs --serve 8760", message)


class BridgeComposeTests(unittest.TestCase):
    def test_compose_returns_the_edited_latex(self):
        seen = {}

        def case(handler):
            seen["path"] = urlparse(handler.path)
            payload = json.dumps({"latex": "x^2"}).encode()
            handler.send_response(200)
            handler.send_header("Content-Type", "application/json")
            handler.send_header("Content-Length", str(len(payload)))
            handler.end_headers()
            handler.wfile.write(payload)

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            out = bridge.compose("\\frac{a}{b}")

        self.assertEqual(out, "x^2")
        self.assertEqual(seen["path"].path, "/compose")
        self.assertIn("seed=%5Cfrac%7Ba%7D%7Bb%7D", seen["path"].query)

    def test_compose_reports_a_cancelled_session_as_none(self):
        def case(handler):
            payload = json.dumps({"latex": "", "cancelled": True}).encode()
            handler.send_response(200)
            handler.send_header("Content-Type", "application/json")
            handler.send_header("Content-Length", str(len(payload)))
            handler.end_headers()
            handler.wfile.write(payload)

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            self.assertIsNone(bridge.compose("seed"))

    def test_compose_failure_bubbles_as_bridge_failure(self):
        def case(handler):
            payload = "编辑器没有产出公式".encode("utf-8")
            handler.send_response(400)
            handler.send_header("Content-Type", "text/plain")
            handler.send_header("Content-Length", str(len(payload)))
            handler.end_headers()
            handler.wfile.write(payload)

        with BridgeServer(case) as server:
            bridge = Bridge(f"http://127.0.0.1:{server.port}")
            with self.assertRaises(BridgeFailure):
                bridge.compose("")


if __name__ == "__main__":
    unittest.main()
