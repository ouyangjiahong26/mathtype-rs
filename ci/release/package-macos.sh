#!/usr/bin/env bash
# 构建 macOS 发布产物，架构取自运行主机的 uname：
#   release-out/mathtype-rs-<版本>-macos-arm64.tar.gz  或  -macos-amd64.tar.gz
#
# 产物包含编辑器、两份代码许可、Latin Modern Math 许可、字体 NOTICE、安装说明与
# LibreOffice 扩展。WPS for Mac 的 JS 加载项入口未验证，产物不带 WPS 加载项；
# 产物不做代码签名，安装与 Gatekeeper 处理见包内 README.txt。
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
cd "$(release_root)"

VERSION="$(workspace_version)"
if [ -z "$VERSION" ]; then
    echo "错误：Cargo.toml 缺少 [workspace.package] version" >&2
    exit 1
fi

# 文件名沿用 Linux 产物的 amd64 与 arm64 写法。macOS 的 uname -m 输出 arm64，
# Linux 上交叉验证时输出 aarch64，两者都归入 arm64。
case "$(uname -m)" in
    x86_64) MAC_ARCH=amd64 ;;
    aarch64 | arm64) MAC_ARCH=arm64 ;;
    *)
        echo "错误：不支持的构建架构 $(uname -m)，只发布 amd64 与 arm64" >&2
        exit 1
        ;;
esac

NAME="mathtype-rs-$VERSION-macos-$MAC_ARCH"
OUT="release-out"
STAGE="$OUT/macos-stage"
ARCHIVE="$OUT/$NAME.tar.gz"
TMP=""
PACKAGED=0

cleanup() {
    rm -rf "$STAGE"
    if [ -n "$TMP" ]; then
        rm -rf "$TMP"
    fi
    if [ "$PACKAGED" -ne 1 ]; then
        rm -f "$ARCHIVE"
    fi
}
trap cleanup EXIT

rm -rf "$OUT"
mkdir -p "$STAGE"

# 放入五个 Euclid 字母面时把字体编进可执行文件，发布包自带 MathType 的字形。
FONT_DIR="crates/mt-render/assets/fonts/mathtype"
EMBED=()
PRESENT_FONTS=0
for font_file in "${EUCLID_FONT_FILES[@]}"; do
    if [ -e "$FONT_DIR/$font_file" ]; then
        PRESENT_FONTS=$((PRESENT_FONTS + 1))
    fi
done
if [ "$PRESENT_FONTS" -gt 0 ]; then
    for font_file in "${EUCLID_FONT_FILES[@]}"; do
        if [ ! -s "$FONT_DIR/$font_file" ]; then
            echo "错误：$FONT_DIR/$font_file 缺失或为空文件" >&2
            exit 1
        fi
    done
    EMBED=(--features euclid-fonts)
    echo "内嵌 Euclid 字母面：${EMBED[*]}"
else
    echo "未放入 $FONT_DIR/，按无内嵌字体构建"
fi

# macOS 自带的 bash 3.2 在 set -u 下把空数组展开报成 unbound variable，
# 无内嵌字体的回退路径要用这个守卫写法。
cargo build --release --locked -p mathtype-rs --bin mathtype-rs ${EMBED[@]+"${EMBED[@]}"}

BIN="target/release/mathtype-rs"
EXPECTED="mathtype-rs $VERSION"
ACTUAL="$("$BIN" --version)"
if [ "$ACTUAL" != "$EXPECTED" ]; then
    echo "错误：$BIN --version 输出为“${ACTUAL}”，预期“${EXPECTED}”" >&2
    exit 1
fi

# 产物名由主机架构决定，可执行文件也要真的是这个架构的 Mach-O，避免在错误的
# 运行器上打出名字与内容不符的包。
MACHO="$(file -b "$BIN")"
case "$MAC_ARCH" in
    amd64) EXPECTED_ARCH='x86_64' ;;
    arm64) EXPECTED_ARCH='arm64' ;;
esac
if ! printf '%s' "$MACHO" | grep -q "Mach-O.*executable $EXPECTED_ARCH"; then
    echo "错误：$BIN 的类型为“${MACHO}”，预期 Mach-O 可执行文件 $EXPECTED_ARCH" >&2
    exit 1
fi
echo "可执行文件类型：$MACHO"

if [ "${#EMBED[@]}" -gt 0 ]; then
    REPORT="$("$BIN" --font-report)"
    UNVERIFIED=()
    for face in \
        "Euclid Math One" \
        "Euclid Math One Bold" \
        "Euclid Math Two" \
        "Euclid Fraktur" \
        "Euclid Fraktur Bold"; do
        if ! printf '%s\n' "$REPORT" | awk -v face="$face" '
            $0 == face { inside = 1; embedded = 0; genuine = 0; found = 1; next }
            /^[^ ]/ { inside = 0 }
            inside && $0 == "  source: embedded in the executable" { embedded = 1 }
            inside && $0 == "  status: the face MathType draws this slot with" { genuine = 1 }
            END { exit !(found && embedded && genuine) }
        '; then
            UNVERIFIED+=("$face")
        fi
    done
    if [ "${#UNVERIFIED[@]}" -gt 0 ]; then
        unverified_list="$(printf '%s、' "${UNVERIFIED[@]+${UNVERIFIED[@]}}")"
        echo "错误：发布构建内嵌的字母面缺少或不是 MathType 的字面：${unverified_list%、}" >&2
        exit 1
    fi
fi

# --- 免安装包 ---------------------------------------------------------------
cp "$BIN" "$STAGE/mathtype-rs"
cp LICENSE-MIT LICENSE-APACHE "$STAGE/"
cp crates/mt-render/assets/fonts/LM-MATH-LICENSE.txt "$STAGE/"
cp crates/mt-render/assets/fonts/LPPL-1.3c.txt "$STAGE/"
cp assets/fonts/mathtype/NOTICE "$STAGE/"
install -m 644 installer/macos/README.txt "$STAGE/README.txt"

mkdir -p "$STAGE/apps/libreoffice-addin"
OXT="$STAGE/apps/libreoffice-addin/mathtype-rs-libreoffice-addin.oxt"
python3 apps/libreoffice-addin/build_oxt.py -o "$OXT"

(
    cd "$STAGE"
    tar -czf "../$NAME.tar.gz" \
        mathtype-rs README.txt LICENSE-APACHE LICENSE-MIT LM-MATH-LICENSE.txt \
        LPPL-1.3c.txt NOTICE apps
)

ACTUAL_MEMBERS="$(tar -tzf "$ARCHIVE" | sed 's:/$::' | LC_ALL=C sort -u)"
UNEXPECTED="$(printf '%s\n' "$ACTUAL_MEMBERS" | grep -Ev '^(LICENSE-APACHE|LICENSE-MIT|LM-MATH-LICENSE\.txt|LPPL-1\.3c\.txt|NOTICE|README\.txt|mathtype-rs|apps(/libreoffice-addin(/.*)?)?)$' || true)"
if [ -n "$UNEXPECTED" ]; then
    echo "错误：$ARCHIVE 含预期之外的成员" >&2
    printf '%s\n' "$UNEXPECTED" >&2
    exit 1
fi
for required in \
    README.txt \
    apps/libreoffice-addin/mathtype-rs-libreoffice-addin.oxt
do
    if ! printf '%s\n' "$ACTUAL_MEMBERS" | grep -qx "$required"; then
        echo "错误：$ARCHIVE 缺少 $required" >&2
        exit 1
    fi
done

TMP="$(mktemp -d)"
tar -xzf "$ARCHIVE" -C "$TMP"
ACTUAL="$("$TMP/mathtype-rs" --version)"
if [ "$ACTUAL" != "$EXPECTED" ]; then
    echo "错误：压缩包内的可执行文件 --version 输出为“${ACTUAL}”，预期“${EXPECTED}”" >&2
    exit 1
fi

PACKAGED=1
echo "已生成 $ARCHIVE"
