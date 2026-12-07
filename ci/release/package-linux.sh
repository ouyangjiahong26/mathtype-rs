#!/usr/bin/env bash
# 构建 Linux 发布产物，架构取自运行主机的 uname：
#   release-out/mathtype-rs-<版本>-linux-amd64.tar.gz  或  -linux-arm64.tar.gz
#   release-out/mathtype-rs_<版本>_amd64.deb           或  mathtype-rs_<版本>_arm64.deb
#
# 两个产物包含同一套组件：编辑器、两份代码许可、Latin Modern Math 许可、
# 字体 NOTICE、WPS 加载项与 LibreOffice 扩展。deb 另带 systemd 用户单元、
# 维护者脚本与按用户注册加载项的辅助命令。
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
cd "$(release_root)"

VERSION="$(workspace_version)"
if [ -z "$VERSION" ]; then
    echo "错误：Cargo.toml 缺少 [workspace.package] version" >&2
    exit 1
fi

# 文件名与 deb 的 Architecture 字段都用 dpkg 的架构名。构建在目标架构的容器里
# 原生进行，所以主机架构就是目标架构。
case "$(uname -m)" in
    x86_64) DEB_ARCH=amd64 ;;
    aarch64) DEB_ARCH=arm64 ;;
    *)
        echo "错误：不支持的构建架构 $(uname -m)，只发布 amd64 与 arm64" >&2
        exit 1
        ;;
esac

NAME="mathtype-rs-$VERSION-linux-$DEB_ARCH"
DEB_NAME="mathtype-rs_${VERSION}_$DEB_ARCH"
OUT="release-out"
STAGE="$OUT/linux-stage"
DEB_ROOT="$OUT/deb-root"
DEB="$OUT/$DEB_NAME.deb"
ARCHIVE="$OUT/$NAME.tar.gz"
TMP=""
SHLIBS_DIR=""
PACKAGED=0

cleanup() {
    rm -rf "$STAGE" "$DEB_ROOT"
    if [ -n "$TMP" ]; then
        rm -rf "$TMP"
    fi
    if [ -n "$SHLIBS_DIR" ]; then
        rm -rf "$SHLIBS_DIR"
    fi
    if [ "$PACKAGED" -ne 1 ]; then
        rm -f "$ARCHIVE" "$DEB"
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

cargo build --release --locked -p mathtype-rs --bin mathtype-rs "${EMBED[@]}"

BIN="target/release/mathtype-rs"
EXPECTED="mathtype-rs $VERSION"
ACTUAL="$("$BIN" --version)"
if [ "$ACTUAL" != "$EXPECTED" ]; then
    echo "错误：$BIN --version 输出为“$ACTUAL”，预期“$EXPECTED”" >&2
    exit 1
fi

# 产物名与 deb 架构由主机架构决定，可执行文件也要真的是这个架构，避免在错误的
# 运行器上打出名字与内容不符的包。
MACHINE="$(LC_ALL=C readelf -h "$BIN" | awk -F: '/Machine:/ { gsub(/^[ \t]+/, "", $2); print $2; exit }')"
case "$DEB_ARCH" in
    amd64) EXPECTED_MACHINE='Advanced Micro Devices X86-64' ;;
    arm64) EXPECTED_MACHINE='AArch64' ;;
esac
if [ "$MACHINE" != "$EXPECTED_MACHINE" ]; then
    echo "错误：$BIN 的 ELF 机器类型为“$MACHINE”，预期“$EXPECTED_MACHINE”" >&2
    exit 1
fi
echo "可执行文件架构：$MACHINE"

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
        unverified_list="$(printf '%s、' "${UNVERIFIED[@]}")"
        echo "错误：发布构建内嵌的字母面缺少或不是 MathType 的字面：${unverified_list%、}" >&2
        exit 1
    fi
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

# --- 免安装包 ---------------------------------------------------------------
cp "$BIN" "$STAGE/mathtype-rs"
cp LICENSE-MIT LICENSE-APACHE "$STAGE/"
cp crates/mt-render/assets/fonts/LM-MATH-LICENSE.txt "$STAGE/"
cp crates/mt-render/assets/fonts/LPPL-1.3c.txt "$STAGE/"
cp assets/fonts/mathtype/NOTICE "$STAGE/"

# 加载项随包发布。VERSION 取同一个工作区版本，install.ps1 在没有仓库 Cargo.toml 时读它。
mkdir -p "$STAGE/apps"
cp -R apps/wps-addin "$STAGE/apps/"
printf '%s' "$VERSION" > "$STAGE/apps/wps-addin/VERSION"

mkdir -p "$STAGE/apps/libreoffice-addin"
OXT="$STAGE/apps/libreoffice-addin/mathtype-rs-libreoffice-addin.oxt"
python3 apps/libreoffice-addin/build_oxt.py -o "$OXT"

ARCHIVE="$OUT/$NAME.tar.gz"
(
    cd "$STAGE"
    tar -czf "../$NAME.tar.gz" \
        mathtype-rs LICENSE-APACHE LICENSE-MIT LM-MATH-LICENSE.txt LPPL-1.3c.txt NOTICE apps
)

ACTUAL_MEMBERS="$(tar -tzf "$ARCHIVE" | sed 's:/$::' | LC_ALL=C sort -u)"
UNEXPECTED="$(printf '%s\n' "$ACTUAL_MEMBERS" | grep -Ev '^(LICENSE-APACHE|LICENSE-MIT|LM-MATH-LICENSE\.txt|LPPL-1\.3c\.txt|NOTICE|mathtype-rs|apps(/(wps-addin|libreoffice-addin)(/.*)?)?)$' || true)"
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
    apps/wps-addin/ribbon.zh-CN.xml \
    apps/wps-addin/ribbon.en-US.xml \
    apps/wps-addin/images/check_bridge.png \
    apps/libreoffice-addin/mathtype-rs-libreoffice-addin.oxt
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
tar -xzf "$ARCHIVE" -C "$TMP"
ACTUAL="$("$TMP/mathtype-rs" --version)"
if [ "$ACTUAL" != "$EXPECTED" ]; then
    echo "错误：压缩包内的可执行文件 --version 输出为“$ACTUAL”，预期“$EXPECTED”" >&2
    exit 1
fi

# --- Debian 包 --------------------------------------------------------------
mkdir -p \
    "$DEB_ROOT/DEBIAN" \
    "$DEB_ROOT/usr/bin" \
    "$DEB_ROOT/usr/lib/systemd/user" \
    "$DEB_ROOT/usr/share/mathtype-rs" \
    "$DEB_ROOT/usr/share/doc/mathtype-rs"

install -m 755 "$BIN" "$DEB_ROOT/usr/bin/mathtype-rs"
cp -R "$STAGE/apps" "$DEB_ROOT/usr/share/mathtype-rs/"
install -m 644 "$STAGE/LICENSE-MIT" "$STAGE/LICENSE-APACHE" \
    "$STAGE/LM-MATH-LICENSE.txt" "$STAGE/LPPL-1.3c.txt" "$STAGE/NOTICE" \
    "$DEB_ROOT/usr/share/doc/mathtype-rs/"
install -m 644 installer/linux/README.Debian "$DEB_ROOT/usr/share/doc/mathtype-rs/README.Debian"
install -m 644 installer/linux/mathtype-rs-bridge.service "$DEB_ROOT/usr/lib/systemd/user/"
install -m 755 installer/linux/install-addons.sh "$DEB_ROOT/usr/bin/mathtype-rs-install-addons"
install -m 755 installer/linux/remove-addons.sh "$DEB_ROOT/usr/bin/mathtype-rs-remove-addons"
install -m 755 installer/linux/postinst "$DEB_ROOT/DEBIAN/postinst"
install -m 755 installer/linux/prerm "$DEB_ROOT/DEBIAN/prerm"

cat > "$DEB_ROOT/usr/share/doc/mathtype-rs/copyright" <<'COPYRIGHT'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: mathtype-rs
Source: https://github.com/ouyangjiahong26/mathtype-rs

Files: *
Copyright: 2026 ouyangjiahong
License: MIT or Apache-2.0
 The full license texts are installed in this directory as LICENSE-MIT
 and LICENSE-APACHE.
COPYRIGHT

# 动态库依赖交给 dpkg-shlibdeps 计算，避免手写列表与构建镜像不一致。
SHLIBS_DIR="$(mktemp -d)"
mkdir -p "$SHLIBS_DIR/debian"
printf 'Source: mathtype-rs\n\nPackage: mathtype-rs\nArchitecture: %s\n' "$DEB_ARCH" > "$SHLIBS_DIR/debian/control"
BIN_ABS="$(realpath "$BIN")"
DEPS="$(cd "$SHLIBS_DIR" && dpkg-shlibdeps -O "$BIN_ABS" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')"
if [ -z "$DEPS" ]; then
    echo "错误：dpkg-shlibdeps 没有给出依赖，检查 binutils 与 dpkg-dev 是否安装" >&2
    exit 1
fi
# 按用户注册 WPS 加载项的辅助命令要用 python3 读写 publish.xml。
DEPS="$DEPS, python3"

INSTALLED_SIZE="$(du -sk "$DEB_ROOT" | cut -f1)"

cat > "$DEB_ROOT/DEBIAN/control" <<CONTROL
Package: mathtype-rs
Version: $VERSION
Section: editors
Priority: optional
Architecture: $DEB_ARCH
Maintainer: cislunarspace <ouyangjiahong26@users.noreply.github.com>
Installed-Size: $INSTALLED_SIZE
Depends: $DEPS
Homepage: https://github.com/ouyangjiahong26/mathtype-rs
Description: MathType-compatible equation editor with host add-ins
 mathtype-rs edits equations through a palette and a LaTeX input, and
 integrates with WPS Writer and LibreOffice Writer. The package ships the
 editor, the WPS add-in files, the LibreOffice extension and a systemd user
 unit that runs the local conversion bridge.
CONTROL

(
    cd "$DEB_ROOT"
    find usr -type f -print0 | xargs -0 md5sum > DEBIAN/md5sums
)
dpkg-deb --root-owner-group --build "$DEB_ROOT" "$DEB"

DEB_MEMBERS="$(dpkg-deb -c "$DEB" | awk '{print $6}' | sed 's:^\./::')"
for required in \
    usr/bin/mathtype-rs \
    usr/bin/mathtype-rs-install-addons \
    usr/bin/mathtype-rs-remove-addons \
    usr/lib/systemd/user/mathtype-rs-bridge.service \
    usr/share/mathtype-rs/apps/wps-addin/install-linux.sh \
    usr/share/mathtype-rs/apps/wps-addin/serve_addin.py \
    usr/share/mathtype-rs/apps/libreoffice-addin/mathtype-rs-libreoffice-addin.oxt \
    usr/share/doc/mathtype-rs/copyright \
    usr/share/doc/mathtype-rs/LICENSE-MIT \
    usr/share/doc/mathtype-rs/LICENSE-APACHE \
    usr/share/doc/mathtype-rs/LM-MATH-LICENSE.txt \
    usr/share/doc/mathtype-rs/LPPL-1.3c.txt \
    usr/share/mathtype-rs/apps/wps-addin/uninstall-linux.sh \
    usr/share/mathtype-rs/apps/wps-addin/version.sh
do
    if ! printf '%s\n' "$DEB_MEMBERS" | grep -qx "$required"; then
        echo "错误：$DEB 缺少 $required" >&2
        exit 1
    fi
done

if [ "$(dpkg-deb -f "$DEB" Package)" != "mathtype-rs" ]; then
    echo "错误：$DEB 的 Package 字段不是 mathtype-rs" >&2
    exit 1
fi
if [ "$(dpkg-deb -f "$DEB" Version)" != "$VERSION" ]; then
    echo "错误：$DEB 的 Version 字段与工作区版本不一致" >&2
    exit 1
fi
if [ "$(dpkg-deb -f "$DEB" Architecture)" != "$DEB_ARCH" ]; then
    echo "错误：$DEB 的 Architecture 字段不是 $DEB_ARCH" >&2
    exit 1
fi

PACKAGED=1
echo "已生成 $ARCHIVE"
echo "已生成 $DEB"
