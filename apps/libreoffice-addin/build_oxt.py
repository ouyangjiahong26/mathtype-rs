"""Assemble the .oxt package: inject the workspace version and zip `extension/`.

Run directly (`python3 build_oxt.py`) or from the packaging tests. The output
installs through LibreOffice's extension manager or `unopkg add`.
"""

import argparse
import re
import zipfile
from pathlib import Path

ADDIN_ROOT = Path(__file__).resolve().parent
REPO_ROOT = ADDIN_ROOT.parents[1]
EXTENSION = ADDIN_ROOT / "extension"
VERSION_PLACEHOLDER = "__MATHTYPE_RS_VERSION__"


def workspace_version():
    for line in (REPO_ROOT / "Cargo.toml").read_text(encoding="utf-8").splitlines():
        match = re.match(r'\s*version\s*=\s*"([^"]+)"', line)
        if match:
            return match.group(1)
    raise SystemExit("Cargo.toml 里没有找到 workspace version")


def build(out_path):
    version = workspace_version()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out_path, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(EXTENSION.rglob("*")):
            if not path.is_file() or "__pycache__" in path.parts:
                continue
            name = path.relative_to(EXTENSION).as_posix()
            data = path.read_bytes()
            if name == "description.xml":
                data = data.replace(
                    VERSION_PLACEHOLDER.encode("utf-8"), version.encode("utf-8")
                )
            archive.writestr(name, data)
    return out_path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "-o", "--out",
        default=str(ADDIN_ROOT / "dist" / "mathtype-rs-libreoffice-addin.oxt"),
    )
    arguments = parser.parse_args()
    print(build(Path(arguments.out)))


if __name__ == "__main__":
    main()
