#!/usr/bin/env bash
# 构建 Linux amd64 发布包。产物 release-out/mathtype-rs-<版本>-linux-amd64.tar.gz
# 含可执行文件、两份代码许可、Latin Modern Math 许可、字体 NOTICE，以及 apps/wps-addin 加载项。
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
cd "$(release_root)"

VERSION="$(workspace_version)"
if [ -z "$VERSION" ]; then
    echo "错误：Cargo.toml 缺少 [workspace.package] version" >&2
    exit 1
fi

NAME="mathtype-rs-$VERSION-linux-amd64"
OUT="release-out"
STAGE="$OUT/linux-stage"

rm -rf "$OUT"
mkdir -p "$STAGE"

# 放入五个 Euclid 字母面时把字体编进可执行文件，发布包自带 MathType 的字形。
EMBED=()
if [ -f "crates/mt-render/assets/fonts/mathtype/eumat1.ttf" ]; then
    EMBED=(--features euclid-fonts)
    echo "内嵌 Euclid 字母面：${EMBED[*]}"
else
    echo "未放入 crates/mt-render/assets/fonts/mathtype/，按无内嵌字体构建"
fi

cargo build --release --locked -p mathtype-rs --bin mathtype-rs "${EMBED[@]}"

BIN="target/release/mathtype-rs"
EXPECTED="mathtype-rs $VERSION"
ACTUAL="$("$BIN" --version)"
if [ "$ACTUAL" != "$EXPECTED" ]; then
    echo "错误：$BIN --version 输出为“$ACTUAL”，预期“$EXPECTED”" >&2
    exit 1
fi

MAX_GLIBC="$(objdump -T "$BIN" | grep -o 'GLIBC_[0-9.]*' | sed 's/^GLIBC_//' | sort -Vu | tail -1 || true)"
if [ -z "$MAX_GLIBC" ]; then
    echo "错误：无法从 $BIN 读取 GLIBC 符号版本" >&2
    exit 1
fi
if [ "$(printf '%s\n' 2.35 "$MAX_GLIBC" | sort -V | tail -1)" != "2.35" ]; then
    echo "错误：$BIN 引用 GLIBC_$MAX_GLIBC，高于发布包声明的 2.35" >&2
    exit 1
fi
echo "可执行文件最高引用 GLIBC_$MAX_GLIBC"

cp "$BIN" "$STAGE/mathtype-rs"
cp LICENSE-MIT LICENSE-APACHE "$STAGE/"
cp crates/mt-render/assets/fonts/LM-MATH-LICENSE.txt "$STAGE/"
cp assets/fonts/mathtype/NOTICE "$STAGE/"

# 加载项随包发布。VERSION 取同一个工作区版本，install.ps1 在没有仓库 Cargo.toml 时读它。
mkdir -p "$STAGE/apps"
cp -R apps/wps-addin "$STAGE/apps/"
printf '%s' "$VERSION" > "$STAGE/apps/wps-addin/VERSION"

ARCHIVE="$OUT/$NAME.tar.gz"
(
    cd "$STAGE"
    tar -czf "../$NAME.tar.gz" \
        mathtype-rs LICENSE-APACHE LICENSE-MIT LM-MATH-LICENSE.txt NOTICE apps
)

ACTUAL_MEMBERS="$(tar -tzf "$ARCHIVE" | sed 's:/$::' | LC_ALL=C sort -u)"
UNEXPECTED="$(printf '%s\n' "$ACTUAL_MEMBERS" | grep -Ev '^(LICENSE-APACHE|LICENSE-MIT|LM-MATH-LICENSE\.txt|NOTICE|mathtype-rs|apps(/wps-addin(/.*)?)?)$' || true)"
if [ -n "$UNEXPECTED" ]; then
    echo "错误：$ARCHIVE 含预期之外的成员" >&2
    printf '%s\n' "$UNEXPECTED" >&2
    exit 1
fi
for required in \
    apps/wps-addin/install.ps1 \
    apps/wps-addin/uninstall.ps1 \
    apps/wps-addin/verify.ps1 \
    apps/wps-addin/version.ps1 \
    apps/wps-addin/VERSION \
    apps/wps-addin/main.js \
    apps/wps-addin/ribbon.xml \
    apps/wps-addin/images/check_bridge.png
do
    if ! printf '%s\n' "$ACTUAL_MEMBERS" | grep -qx "$required"; then
        echo "错误：$ARCHIVE 缺少 $required" >&2
        exit 1
    fi
done
MARKER="$(cat "$STAGE/apps/wps-addin/VERSION")"
if [ "$MARKER" != "$VERSION" ]; then
    echo "错误：包内加载项版本标记为“$MARKER”，预期“$VERSION”" >&2
    exit 1
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
tar -xzf "$ARCHIVE" -C "$TMP"
ACTUAL="$("$TMP/mathtype-rs" --version)"
if [ "$ACTUAL" != "$EXPECTED" ]; then
    echo "错误：压缩包内的可执行文件 --version 输出为“$ACTUAL”，预期“$EXPECTED”" >&2
    exit 1
fi

rm -rf "$STAGE"
echo "已生成 $ARCHIVE"
