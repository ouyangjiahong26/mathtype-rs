#!/usr/bin/env bash
# 构建 Linux amd64 发布包。产物 release-out/mathtype-rs-<版本>-linux-amd64.tar.gz
# 只含五项：可执行文件、两份代码许可、Latin Modern Math 许可、字体 NOTICE。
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

cargo build --release --locked -p mathtype-rs --bin mathtype-rs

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

ARCHIVE="$OUT/$NAME.tar.gz"
(
    cd "$STAGE"
    tar -czf "../$NAME.tar.gz" \
        mathtype-rs LICENSE-APACHE LICENSE-MIT LM-MATH-LICENSE.txt NOTICE
)

EXPECTED_MEMBERS="$(printf '%s\n' LICENSE-APACHE LICENSE-MIT LM-MATH-LICENSE.txt NOTICE mathtype-rs | LC_ALL=C sort)"
ACTUAL_MEMBERS="$(tar -tzf "$ARCHIVE" | LC_ALL=C sort)"
if [ "$ACTUAL_MEMBERS" != "$EXPECTED_MEMBERS" ]; then
    echo "错误：$ARCHIVE 成员与预期不符" >&2
    printf '预期：\n%s\n实际：\n%s\n' "$EXPECTED_MEMBERS" "$ACTUAL_MEMBERS" >&2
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
