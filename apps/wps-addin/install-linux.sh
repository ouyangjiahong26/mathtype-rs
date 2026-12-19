#!/usr/bin/env bash
# Install the MathTypeRs WPS 文字 add-in on Linux.
#
# Linux WPS 12.1 ignores the local directory form and jsplugins.xml, so the
# add-in is registered the only way that build accepts: publish.xml with a
# jspluginonline entry pointing at a local HTTP server, plus the add-in files
# served from that server. Both processes (the conversion bridge on a temporary
# port the system assigns, and the static server on 3890) are installed as
# systemd user units so they come back after a reboot.
#
# The static server carries Cache-Control: no-store and serves the add-in both at
# the root and under the versioned path the manifest points at. WPS's embedded
# browser caches responses that have no cache headers, and a cached copy keeps
# running after an upgrade. The version in the URL makes the upgrade ask for a
# different address, so WPS cannot reuse the previous version's cached copy.
#
# The user-facing language is chosen at install time from the locale (LC_ALL,
# LC_MESSAGES, then LANG): a zh prefix installs the Chinese ribbon and messages,
# everything else the English ones.
#
# Usage: apps/wps-addin/install-linux.sh [--binary PATH] [--version VERSION]
set -euo pipefail

ADDIN_NAME=MathTypeRs
ADDIN_TYPE=wps
ADDIN_PORT=3890

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../.." && pwd)
DATA_BASE="${XDG_DATA_HOME:-}"
case "$DATA_BASE" in
  /*) ;;
  *) DATA_BASE="$HOME/.local/share" ;;
esac
BRIDGE_DATA_DIR="$DATA_BASE/mathtype-rs"
JSADDONS_DIR="$HOME/.local/share/Kingsoft/wps/jsaddons"
UNIT_DIR="$HOME/.config/systemd/user"

# shellcheck source=version.sh
. "$SCRIPT_DIR/version.sh"

usage() {
  awk 'NR==1 {next} /^#/ {sub(/^# ?/, ""); print; next} {exit}' "$0"
}

BINARY=""
VERSION=""

while [ $# -gt 0 ]; do
  case "$1" in
    --binary)  BINARY=${2:?--binary needs a path}; shift 2 ;;
    --version) VERSION=${2:?--version needs a value}; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

VERSION=$(get_addin_version "$VERSION" "$SCRIPT_DIR") || exit 1
REAL_NAME="${ADDIN_NAME}_$VERSION"
LINK_NAME="${ADDIN_NAME}_"

# The ribbon labels are static, so the language is chosen once at install time from
# the locale: LC_ALL, LC_MESSAGES, then LANG, first one set and non-empty wins. The
# primary tag (before the first "." or "@") decides; a zh prefix, simplified and
# traditional alike, installs the Chinese resources, everything else the English
# ones. There is no in-app switch.
addin_language() {
  local candidate tag
  for candidate in "${LC_ALL:-}" "${LC_MESSAGES:-}" "${LANG:-}"; do
    [ -n "$candidate" ] || continue
    tag=${candidate%%.*}
    tag=${tag%%@*}
    [ -n "$tag" ] || continue
    case "$tag" in
      zh*) printf 'zh-CN\n' ;;
      *) printf 'en-US\n' ;;
    esac
    return
  done
  printf 'en-US\n'
}
ADDIN_LANGUAGE=$(addin_language)

# A release package puts the executable next to the apps/ directory; a repository
# checkout has it under target/release. Try the package layout first, then the
# checkout, so the same script works in both.
if [ -z "$BINARY" ]; then
  for candidate in "$REPO_ROOT/mathtype-rs" "$REPO_ROOT/target/release/mathtype-rs"; do
    if [ -x "$candidate" ]; then BINARY=$candidate; break; fi
  done
  [ -n "$BINARY" ] || { echo "mathtype-rs binary not found: looked for $REPO_ROOT/mathtype-rs and $REPO_ROOT/target/release/mathtype-rs. Pass --binary PATH." >&2; exit 1; }
fi
[ -x "$BINARY" ] || { echo "mathtype-rs binary not found or not executable: $BINARY" >&2
                       echo "build it first with: cargo build -p mathtype-rs --release" >&2; exit 1; }
BINARY=$(cd -- "$(dirname -- "$BINARY")" && pwd)/$(basename -- "$BINARY")

for f in "ribbon.$ADDIN_LANGUAGE.xml" main.js dialog.html; do
  [ -f "$SCRIPT_DIR/$f" ] || { echo "missing add-in file: $SCRIPT_DIR/$f" >&2; exit 1; }
done
[ -d "$SCRIPT_DIR/images" ] || { echo "missing add-in directory: $SCRIPT_DIR/images" >&2; exit 1; }

# The index.html WPS loads. It must carry src= pointing at the script; a malformed
# tag leaves the ribbon working but every button dead, because no function gets
# registered.
write_index_html() {
  cat > "$1" <<'HTML'
<!DOCTYPE html>
<html>
<meta charset='utf-8'>
<script type='text/javascript' src='js/main.js'></script>
</html>
HTML
}

# install.ps1 replaces this placeholder with the resolved version. The installed
# copy cannot read the repository, so the version travels inside the code.
stamp_version() {
  local path=$1
  grep -q '__MATHTYPE_RS_VERSION__' "$path" || { echo "no version placeholder in $path" >&2; exit 1; }
  python3 - "$path" "$VERSION" <<'PY'
import sys
path, version = sys.argv[1], sys.argv[2]
text = open(path, encoding='utf-8').read()
open(path, 'w', encoding='utf-8').write(text.replace('__MATHTYPE_RS_VERSION__', version))
PY
}

# The installed copy cannot read the installer's locale, so the language the
# messages and the ribbon were written for travels in the code too.
stamp_language() {
  local path=$1
  grep -q '__MATHTYPE_RS_LANGUAGE__' "$path" || { echo "no language placeholder in $path" >&2; exit 1; }
  python3 - "$path" "$ADDIN_LANGUAGE" <<'PY'
import sys
path, language = sys.argv[1], sys.argv[2]
text = open(path, encoding='utf-8').read()
open(path, 'w', encoding='utf-8').write(text.replace("'__MATHTYPE_RS_LANGUAGE__'", "'" + language + "'"))
PY
}

# The installed copy cannot tell which platform it runs on, so the platform that
# chooses the unreachable dialog's start-up steps travels in the code too.
stamp_platform() {
  local path=$1
  grep -q '__MATHTYPE_RS_BRIDGE_PLATFORM__' "$path" || { echo "no platform placeholder in $path" >&2; exit 1; }
  python3 - "$path" <<'PY'
import sys
path = sys.argv[1]
text = open(path, encoding='utf-8').read()
open(path, 'w', encoding='utf-8').write(text.replace("'__MATHTYPE_RS_BRIDGE_PLATFORM__'", "'linux'"))
PY
}

# The bridge publishes its port and bearer token in the user data directory. The
# installed add-in cannot derive that directory portably, so the installer stamps
# the exact path the bridge uses on this platform.
stamp_data_dir() {
  local path=$1
  grep -q '__MATHTYPE_RS_DATA_DIR__' "$path" || { echo "no data directory placeholder in $path" >&2; exit 1; }
  python3 - "$path" "$BRIDGE_DATA_DIR" <<'PY'
import json
import sys
path, data_dir = sys.argv[1], sys.argv[2]
text = open(path, encoding='utf-8').read()
placeholder = "var BRIDGE_DATA_DIR = '__MATHTYPE_RS_DATA_DIR__';"
if placeholder not in text:
    sys.exit("no data directory declaration in " + path)
open(path, 'w', encoding='utf-8').write(
    text.replace(placeholder, "var BRIDGE_DATA_DIR = " + json.dumps(data_dir) + ";" ))
PY
}

# --- 1. copy the add-in files ---
mkdir -p "$JSADDONS_DIR"
for dir_name in "$REAL_NAME" "$LINK_NAME"; do
  dir="$JSADDONS_DIR/$dir_name"
  rm -rf "$dir"
  mkdir -p "$dir/js"
  # WPS only loads the ribbon under the fixed name ribbon.xml, so the language
  # resource chosen above is copied under that name.
  cp "$SCRIPT_DIR/ribbon.$ADDIN_LANGUAGE.xml" "$dir/ribbon.xml"
  cp "$SCRIPT_DIR/main.js" "$dir/"
  cp "$SCRIPT_DIR/main.js" "$dir/js/main.js"
  cp "$SCRIPT_DIR/dialog.html" "$dir/"
  cp -r "$SCRIPT_DIR/images" "$dir/images"
  write_index_html "$dir/index.html"
  stamp_version "$dir/main.js" "$VERSION"
  stamp_version "$dir/js/main.js" "$VERSION"
  stamp_platform "$dir/main.js"
  stamp_platform "$dir/js/main.js"
  stamp_data_dir "$dir/main.js"
  stamp_data_dir "$dir/js/main.js"
  stamp_language "$dir/main.js"
  stamp_language "$dir/js/main.js"
  echo "[install] copied add-in into $dir"
done

# The static server runs from the user data directory, not from the add-in
# directories, so an upgrade replaces it together with the unit and uninstall
# removes it in one place.
mkdir -p "$BRIDGE_DATA_DIR"
cp "$SCRIPT_DIR/serve_addin.py" "$BRIDGE_DATA_DIR/serve_addin.py"
chmod +x "$BRIDGE_DATA_DIR/serve_addin.py"
echo "[install] copied static server into $BRIDGE_DATA_DIR/serve_addin.py"

# --- 2. register in publish.xml, preserving other add-ins ---
python3 - "$JSADDONS_DIR/publish.xml" "$ADDIN_NAME" "$ADDIN_TYPE" "$ADDIN_PORT" "$REAL_NAME" <<'PY'
import sys, os, xml.etree.ElementTree as ET

path, name, addin_type, port, dir_name = sys.argv[1:6]
# The versioned directory is the cache key. WPS keeps the add-in files in its
# embedded browser cache, keyed by URL, and an upgrade must not be answered from
# the previous version's entry. The static server maps this prefix to the same
# directory and also serves the root for the documented health checks.
url = f"http://127.0.0.1:{port}/{dir_name}/"

if os.path.exists(path):
    try:
        tree = ET.parse(path)
    except ET.ParseError as exc:
        sys.exit(f"refusing to overwrite {path}: not valid XML ({exc}). "
                 "Fix or move the file, then run this script again.")
    root = tree.getroot()
    if root.tag != 'jsplugins':
        sys.exit(f"refusing to overwrite {path}: root element is '{root.tag}', not 'jsplugins'.")
else:
    root = ET.Element('jsplugins')
    tree = ET.ElementTree(root)

for node in root.findall(f"jspluginonline[@name='{name}']"):
    root.remove(node)

el = ET.SubElement(root, 'jspluginonline')
el.set('name', name)
el.set('type', addin_type)
el.set('url', url)
el.set('debug', '')
el.set('enable', 'enable_dev')
el.set('install', 'null')

if not os.path.exists(path) and hasattr(ET, 'indent'):
    ET.indent(tree, space='  ')
tree.write(path, encoding='utf-8', xml_declaration=True)
print(f"[install] registered '{name}' in {path} -> {url}")
PY

# --- 3. systemd user units for the bridge and the static server ---
mkdir -p "$UNIT_DIR"

cat > "$UNIT_DIR/mathtype-rs-bridge.service" <<UNIT
[Unit]
Description=MathType-rs conversion bridge (temporary loopback port)

[Service]
# Quote the paths: systemd splits ExecStart on whitespace, so a home directory or
# --binary path containing a space would otherwise break the unit. --serve 0 lets
# the system assign a port per user; the bridge publishes it in its discovery file.
ExecStart="$BINARY" --serve 0
Restart=on-failure

[Install]
WantedBy=default.target
UNIT

cat > "$UNIT_DIR/mathtype-rs-wps-addin.service" <<UNIT
[Unit]
Description=MathType-rs WPS add-in static server (127.0.0.1:$ADDIN_PORT)

[Service]
# The add-in script itself instead of the built-in python3 -m http.server: that
# server sends no Cache-Control, and WPS's embedded browser then keeps running
# the cached copy of an older version after an upgrade. The script adds
# no-store and serves this one directory only.
ExecStart="$(command -v python3)" "$BRIDGE_DATA_DIR/serve_addin.py" --port $ADDIN_PORT --prefix "/$REAL_NAME" --directory "$JSADDONS_DIR/$REAL_NAME"
Restart=on-failure

[Install]
WantedBy=default.target
UNIT

systemctl --user daemon-reload
systemctl --user enable mathtype-rs-bridge.service mathtype-rs-wps-addin.service
# restart, not enable --now: re-running the script after a version change has to
# replace the running processes, otherwise they keep the old binary and directory.
systemctl --user restart mathtype-rs-bridge.service mathtype-rs-wps-addin.service

echo
echo "[install] done. Version $VERSION."
echo "[install] Fully exit WPS 文字 first, including its preload background processes,"
echo "[install] then start it again and open a document. WPS asks once to trust the"
echo "[install] add-in URL for this version; approve it. The MathType-rs tab then"
echo "[install] loads the files this version installed."
