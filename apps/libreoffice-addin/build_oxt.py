"""Assemble the .oxt package: inject the workspace version and zip `extension/`.

Run directly (`python3 build_oxt.py`) or from the packaging tests. The output
installs through LibreOffice's extension manager or `unopkg add`.

The entry module and its `pythonpath/` land in the package's `python/`
directory: the manifest declares that directory as one framework-script entry,
which LibreOffice's deployment accepts where a root-level script file fails to
register (LibreOffice 26.2), and the script provider puts a script directory's
`pythonpath/` on `sys.path`, so `import mathtyper` resolves beside the script.
Addons.xcu and Events.xcu address the module through that layout, with the
package file name in the URL, so the .oxt must be installed under its built
name.
"""

import argparse
import re
import zipfile
from pathlib import Path

ADDIN_ROOT = Path(__file__).resolve().parent
REPO_ROOT = ADDIN_ROOT.parents[1]
EXTENSION = ADDIN_ROOT / "extension"
VERSION_PLACEHOLDER = "__MATHTYPE_RS_VERSION__"
PACKAGE_NAME = "mathtype-rs-libreoffice-addin.oxt"
SCRIPT_DIR = "python"
ENTRY_MODULE = "mathtyper_addin.py"


def package_path(name):
    """Where an `extension/` file sits inside the package. The script module and
    its `pythonpath/` move under `python/`; everything else stays at the root."""
    if name == ENTRY_MODULE or name.startswith("pythonpath/"):
        return SCRIPT_DIR + "/" + name
    return name


def workspace_version():
    for line in (REPO_ROOT / "Cargo.toml").read_text(encoding="utf-8").splitlines():
        match = re.match(r'\s*version\s*=\s*"([^"]+)"', line)
        if match:
            return match.group(1)
    raise SystemExit("Cargo.toml 里没有找到 workspace version")


def build(out_path):
    if out_path.name != PACKAGE_NAME:
        raise SystemExit(
            "包文件名必须是 %s，绑定地址按该名字寻址，得到的是 %s" % (PACKAGE_NAME, out_path.name)
        )
    version = workspace_version()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out_path, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(EXTENSION.rglob("*")):
            if not path.is_file() or "__pycache__" in path.parts:
                continue
            name = package_path(path.relative_to(EXTENSION).as_posix())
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
        default=str(ADDIN_ROOT / "dist" / PACKAGE_NAME),
    )
    arguments = parser.parse_args()
    print(build(Path(arguments.out)))


if __name__ == "__main__":
    main()
