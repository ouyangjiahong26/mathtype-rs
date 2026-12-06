#!/usr/bin/env bash
# 准备并核验 mt-render 内嵌的五个 Euclid 字母面字体文件。
#
# 环境变量说明：
#   FONTS_SRC_DIR（可选）：含五个 .ttf 的字体源目录，通常是私有字体仓库的检出目录。
#   FONTS_DEST_DIR（可选）：字体输出目录，默认为 crates/mt-render/assets/fonts/mathtype。
#   REQUIRE_FONTS（可选）：设为 1 时，源目录为空或字体不合规直接失败，用于标签发布。
#
# 源目录为空且未要求字体时（例如 fork 发起的拉取请求），删掉目标目录里的五个字体文件
# 并以退出码 0 放行，后续打包脚本按无内嵌字体方式完成构建。标签发布要求字体时缺失源目录
# 按错误退出。
#
# 字体源目录非空时，脚本核对五个文件是普通文件，体积不低于 64 B，文件头符合 TrueType
# 或 OpenType sfnt 魔数，SHA-256 与 ci/fonts.sha256 一致。全部通过后才写入目标目录，
# 任一环节不合规即报错终止。
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
manifest="$root/ci/fonts.sha256"

dest_input="${FONTS_DEST_DIR:-crates/mt-render/assets/fonts/mathtype}"
case "$dest_input" in
    /*|[A-Za-z]:/*|[A-Za-z]:\\*)
        dest_dir="$dest_input"
        ;;
    *)
        dest_dir="$root/$dest_input"
        ;;
esac

required_fonts=(
    eumat1.ttf
    eumat1b.ttf
    eumat2.ttf
    eufrak.ttf
    eufrakb.ttf
)

# 每次执行前先移除目标目录里的五个字体文件，防止残留旧文件或半成品触发不完整的
# 编译特性，同时保留目录里的 NOTICE 等已入库文件。
mkdir -p "$dest_dir"
for font in "${required_fonts[@]}"; do
    rm -f "$dest_dir/$font"
done

src_input="${FONTS_SRC_DIR:-}"
if [ -z "$src_input" ]; then
    if [ "${REQUIRE_FONTS:-0}" = "1" ]; then
        echo "错误：标签发布必须配置 MATHTYPE_FONTS_DEPLOY_KEY，不能产出无内嵌字体的发布包" >&2
        exit 1
    fi
    echo "未配置字体源目录，跳过内嵌字体准备，按无内嵌字体构建"
    exit 0
fi

case "$src_input" in
    /*|[A-Za-z]:/*|[A-Za-z]:\\*)
        src_dir="$src_input"
        ;;
    *)
        src_dir="$root/$src_input"
        ;;
esac

if [ ! -d "$src_dir" ]; then
    echo "错误：字体源目录不存在：$src_dir" >&2
    exit 1
fi

if [ ! -f "$manifest" ]; then
    echo "错误：缺少字体哈希清单 $manifest" >&2
    exit 1
fi

declare -a expected_hashes=()
declare -a expected_files=()
while read -r hash file _rest; do
    [ -n "${hash:-}" ] || continue
    case "$hash" in
        \#*) continue ;;
    esac
    file="${file%$'\r'}"
    if [[ ! "$hash" =~ ^[0-9a-f]{64}$ ]] || [ -z "${file:-}" ]; then
        echo "错误：字体哈希清单格式无效：$manifest" >&2
        exit 1
    fi
    expected_hashes+=("$hash")
    expected_files+=("$file")
done < "$manifest"

if [ "${#expected_files[@]}" -ne "${#required_fonts[@]}" ]; then
    echo "错误：字体哈希清单应列出 ${#required_fonts[@]} 个文件，实际 ${#expected_files[@]} 个" >&2
    exit 1
fi

declare -a expected_for_font=()
for font in "${required_fonts[@]}"; do
    found_hash=""
    for i in "${!expected_files[@]}"; do
        if [ "${expected_files[$i]}" = "$font" ]; then
            found_hash="${expected_hashes[$i]}"
            break
        fi
    done
    if [ -z "$found_hash" ]; then
        echo "错误：字体哈希清单缺少 $font" >&2
        exit 1
    fi
    expected_for_font+=("$found_hash")
done

hash_file() {
    local file="$1"
    local digest
    if command -v sha256sum >/dev/null 2>&1; then
        digest="$(sha256sum "$file" | awk '{ print $1 }')"
    elif command -v shasum >/dev/null 2>&1; then
        digest="$(shasum -a 256 "$file" | awk '{ print $1 }')"
    elif command -v openssl >/dev/null 2>&1; then
        digest="$(openssl dgst -sha256 "$file" | awk '{ print $NF }')"
    else
        return 1
    fi
    # Windows 路径含反斜杠时 GNU sha256sum 会在行首加转义反斜杠。
    printf '%s\n' "${digest#\\}"
}

for idx in "${!required_fonts[@]}"; do
    font="${required_fonts[$idx]}"
    expected_hash="${expected_for_font[$idx]}"
    candidate="$src_dir/$font"
    if [ -L "$candidate" ] || [ ! -f "$candidate" ]; then
        echo "错误：字体源目录缺少普通文件 ${font}：$src_dir" >&2
        exit 1
    fi
    size="$(wc -c < "$candidate" | tr -d '[:space:]')"
    if [ "$size" -lt 64 ]; then
        echo "错误：字体文件 $font 大小异常（$size B），小于最小字体头长度 64 B" >&2
        exit 1
    fi
    sfnt_magic="$(od -An -tx1 -N4 "$candidate" | tr -d '[:space:]')"
    case "$sfnt_magic" in
        00010000|4f54544f|74727565|74797031)
            ;;
        *)
            echo "错误：字体文件 $font 头魔数无效（0x${sfnt_magic}），不是有效的 TrueType 或 OpenType 字体" >&2
            exit 1
            ;;
    esac
    if ! actual_hash="$(hash_file "$candidate")"; then
        echo "错误：当前环境缺少 sha256sum、shasum 或 openssl，无法核对字体哈希" >&2
        exit 1
    fi
    if [ "$actual_hash" != "$expected_hash" ]; then
        echo "错误：字体文件 $font 的 SHA-256 与 ci/fonts.sha256 不一致" >&2
        echo "  期望：$expected_hash" >&2
        echo "  实际：$actual_hash" >&2
        exit 1
    fi
done

for font in "${required_fonts[@]}"; do
    cp "$src_dir/$font" "$dest_dir/$font"
    size="$(wc -c < "$dest_dir/$font" | tr -d '[:space:]')"
    digest="$(hash_file "$dest_dir/$font" | cut -c1-12)"
    echo "已核验 ${font}（$size B，SHA256 前缀 ${digest}）"
done

echo "内嵌 Euclid 字体准备完成，共 ${#required_fonts[@]} 个文件已写入 $dest_dir"
