#!/usr/bin/env bash
# 准备并核验 mt-render 内嵌的五个 Euclid 字母面字体文件。
#
# 环境变量说明：
#   FONTS_A、FONTS_B、FONTS_C（或 MATHTYPE_FONTS_ZIP_B64_A、MATHTYPE_FONTS_ZIP_B64_B、
#   MATHTYPE_FONTS_ZIP_B64_C）：五个 .ttf 文件顶层打包成 ZIP 再做 Base64 编码后按顺序切分的三段字符串。
#   FONTS_B64（或 MATHTYPE_FONTS_ZIP_B64）：单变量传入的完整 Base64 字符串，供本地测试兼容。
#   FONTS_DEST_DIR（可选）：字体输出目录，默认为 crates/mt-render/assets/fonts/mathtype。
#   REQUIRE_FONTS（可选）：设为 1 时，三段密钥与单变量均为空直接失败，用于标签发布。
#
# 三段密钥与单变量均为空且未要求字体时（例如拉取请求），删掉目标目录里的五个字体文件并以
# 退出码 0 放行，后续打包脚本按无内嵌字体方式完成构建。标签发布要求字体时缺失密钥按错误退出。
# 任一段非空时按 A、B、C 顺序拼接，在隔离临时目录完成
# 解码、归档完整性校验、解压、顶层文件名核对、64 B 最小体积检查、sfnt 字体头魔数校验，
# 全部通过后才写入目标目录，任一环节不合规即报错终止。
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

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

part_a="${FONTS_A:-${MATHTYPE_FONTS_ZIP_B64_A:-}}"
part_b="${FONTS_B:-${MATHTYPE_FONTS_ZIP_B64_B:-}}"
part_c="${FONTS_C:-${MATHTYPE_FONTS_ZIP_B64_C:-}}"
single_b64="${FONTS_B64:-${MATHTYPE_FONTS_ZIP_B64:-}}"

joined_parts="$(printf '%s%s%s' "$part_a" "$part_b" "$part_c" | tr -d '[:space:]')"
clean_single="$(printf '%s' "$single_b64" | tr -d '[:space:]')"

if [ -n "$joined_parts" ]; then
    clean_b64="$joined_parts"
    source_label="MATHTYPE_FONTS_ZIP_B64_A/B/C"
elif [ -n "$clean_single" ]; then
    clean_b64="$clean_single"
    source_label="FONTS_B64"
else
    if [ "${REQUIRE_FONTS:-0}" = "1" ]; then
        echo "错误：标签发布必须配置 MATHTYPE_FONTS_ZIP_B64_A/B/C，不能产出无内嵌字体的发布包" >&2
        exit 1
    fi
    echo "未配置 MATHTYPE_FONTS_ZIP_B64_A/B/C，跳过内嵌字体准备，按无内嵌字体构建"
    exit 0
fi

if [[ ! "$clean_b64" =~ ^[A-Za-z0-9+/]+={0,2}$ ]] || [ $(( ${#clean_b64} % 4 )) -ne 0 ]; then
    echo "错误：$source_label 不是合法的 Base64 编码字符串" >&2
    exit 1
fi

tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

zip_file="$tmp_dir/fonts.zip"
extract_dir="$tmp_dir/extracted"
mkdir -p "$extract_dir"

if ! printf '%s' "$clean_b64" | base64 -d > "$zip_file" 2>/dev/null; then
    echo "错误：$source_label Base64 解码失败" >&2
    exit 1
fi

if [ ! -s "$zip_file" ]; then
    echo "错误：$source_label 解码后文件为空" >&2
    exit 1
fi

zip_magic="$(od -An -tx1 -N4 "$zip_file" | tr -d '[:space:]')"
if [ "$zip_magic" != "504b0304" ]; then
    echo "错误：$source_label 解码结果不是有效的非空 ZIP 压缩包" >&2
    exit 1
fi

if command -v unzip >/dev/null 2>&1; then
    if ! unzip -tq "$zip_file" >/dev/null 2>&1 || ! unzip -q "$zip_file" -d "$extract_dir"; then
        echo "错误：内嵌字体 ZIP 压缩包损坏或解压失败" >&2
        exit 1
    fi
elif command -v python3 >/dev/null 2>&1; then
    if ! python3 -m zipfile -t "$zip_file" >/dev/null 2>&1 || ! python3 -m zipfile -e "$zip_file" "$extract_dir"; then
        echo "错误：内嵌字体 ZIP 压缩包损坏或解压失败" >&2
        exit 1
    fi
elif command -v python >/dev/null 2>&1; then
    if ! python -m zipfile -t "$zip_file" >/dev/null 2>&1 || ! python -m zipfile -e "$zip_file" "$extract_dir"; then
        echo "错误：内嵌字体 ZIP 压缩包损坏或解压失败" >&2
        exit 1
    fi
else
    echo "错误：当前环境缺少 unzip 或 python，无法解压内嵌字体压缩包" >&2
    exit 1
fi

top_entries="$(ls -1 "$extract_dir")"
missing=()
for font in "${required_fonts[@]}"; do
    if ! printf '%s\n' "$top_entries" | grep -Fxq "$font"; then
        missing+=("$font")
        continue
    fi
    candidate="$extract_dir/$font"
    if [ -L "$candidate" ] || [ ! -f "$candidate" ]; then
        missing+=("$font")
    fi
done

if [ "${#missing[@]}" -gt 0 ]; then
    missing_list=""
    for item in "${missing[@]}"; do
        if [ -z "$missing_list" ]; then
            missing_list="$item"
        else
            missing_list="${missing_list}、${item}"
        fi
    done
    echo "错误：字体压缩包顶层缺少必需文件（$missing_list），请确认五个小写命名的 .ttf 文件直接位于压缩包根目录" >&2
    exit 1
fi

for font in "${required_fonts[@]}"; do
    candidate="$extract_dir/$font"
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
            echo "错误：字体文件 $font 头魔数无效（0x$sfnt_magic），不是有效的 TrueType 或 OpenType 字体" >&2
            exit 1
            ;;
    esac
done

mkdir -p "$dest_dir"
for font in "${required_fonts[@]}"; do
    src="$extract_dir/$font"
    cp "$src" "$dest_dir/$font"
    size="$(wc -c < "$dest_dir/$font" | tr -d '[:space:]')"
    if command -v sha256sum >/dev/null 2>&1; then
        digest="$(sha256sum "$dest_dir/$font" | awk '{ print substr($1, 1, 12) }')"
        echo "已核验 $font（$size B，SHA256 前缀 $digest）"
    else
        echo "已核验 $font（$size B）"
    fi
done

echo "内嵌 Euclid 字体准备完成，共 ${#required_fonts[@]} 个文件已写入 $dest_dir"
