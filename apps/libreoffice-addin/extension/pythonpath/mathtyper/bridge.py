"""HTTP client for the local conversion bridge (`mathtype-rs --serve`).

Pure Python on purpose: the module must import in any interpreter, so the unit
tests run without LibreOffice. All UNO contact lives in mathtyper.writer.
"""

import json
import urllib.error
import urllib.parse
import urllib.request

# Single source of truth for the bridge address and the command that starts it,
# matching the WPS add-in's convention.
BRIDGE_BASE = "http://127.0.0.1:8760"
BRIDGE_COMMAND = "mathtype-rs --serve 8760"

CONVERT_TIMEOUT = 30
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
    """The bridge process is not listening on its port."""


class BridgeFailure(BridgeError):
    """The bridge answered with an HTTP error; `status` carries the code."""

    def __init__(self, status, message):
        super().__init__(message)
        self.status = status


def unreachable_message(detail):
    return (
        "无法连接本地转换服务 " + BRIDGE_BASE + "。\n"
        "请先运行：" + BRIDGE_COMMAND + "\n\n"
        "详细信息：" + detail
    )


class Bridge:
    """One bridge process. Methods raise BridgeError subclasses on failure."""

    def __init__(self, base_url=BRIDGE_BASE):
        self.base_url = base_url

    def convert(self, body, from_format, to_format):
        """POST /convert with the formula bytes, returning the converted text."""
        query = urllib.parse.urlencode({"from": from_format, "to": to_format})
        request = urllib.request.Request(
            self.base_url + "/convert?" + query,
            data=body,
            method="POST",
        )
        return self._read_text(request, CONVERT_TIMEOUT)

    def compose(self, seed):
        """Open one editing session, returning the edited LaTeX or None on cancel."""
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

    def _read_text(self, request, timeout):
        try:
            with urllib.request.urlopen(request, timeout=timeout) as response:
                return response.read().decode("utf-8")
        except urllib.error.HTTPError as error:
            detail = error.read().decode("utf-8", "replace")
            raise BridgeFailure(error.code, detail) from None
        except (urllib.error.URLError, OSError) as error:
            raise BridgeUnreachable(unreachable_message(str(error))) from None
