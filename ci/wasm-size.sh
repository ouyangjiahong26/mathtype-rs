#!/usr/bin/env bash
# 测量 wasm32 目标下各 crate 的体积贡献，并按上限卡门禁（#230）。
#
# 每个 crate 单独构建一个 cdylib 探针，构建配置取工作区 Cargo.toml 的 wasm-size profile，
# 脚本只读产物字节数，探针从不运行。同一提交、同一工具链下结果逐字节一致。
#
# 用法：
#   bash ci/wasm-size.sh              构建五个探针，打印表格，按 ci/wasm-size-budget.txt 判定
#   bash ci/wasm-size.sh --self-test  不构建，用固定字节数验证表格、增量与门禁判定
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

profile=wasm-size
artifact="target/wasm32-unknown-unknown/$profile/wasm_size.wasm"
budget="ci/wasm-size-budget.txt"
crates=(mt-core mt-omml mt-mtef mt-docx mt-render)

usage() {
    echo "用法：bash ci/wasm-size.sh [--self-test]" >&2
    exit 2
}

fail() {
    echo "自检失败：$1" >&2
    exit 1
}

work_dir=""

cleanup() {
    if [ -n "$work_dir" ]; then
        rm -rf "$work_dir"
    fi
}

bytes_of() {
    wc -c < "$1" | tr -d '[:space:]'
}

write_size() {
    head -c "$2" /dev/zero > "$1"
}

build_probe() {
    # $1 输出目录，$2 探针名，$3 特性名（空表示空 cdylib 基线）
    local out="$1" name="$2" feature="$3"
    local args=(build --quiet -p wasm-size --profile "$profile" --target wasm32-unknown-unknown)
    if [ -n "$feature" ]; then
        args+=(--features "$feature")
    else
        args+=(--no-default-features)
    fi
    cargo "${args[@]}"
    cp "$artifact" "$out/$name.wasm"
}

limit_of() {
    # $1 名，$2 预算文件。打印该名的上限，没有条目时不输出。
    awk -F'\t' -v key="$1" '$1 == key { print $2; exit }' "$2"
}

is_probe() {
    # $1 名。基线或五个被测量的 crate 之一时返回 0。
    local name
    if [ "$1" = "baseline" ]; then
        return 0
    fi
    for name in "${crates[@]}"; do
        if [ "$1" = "$name" ]; then
            return 0
        fi
    done
    return 1
}

report() {
    # $1 产物目录，$2 预算文件。打印表格与增量，全部在限内时返回 0。
    local dir="$1" file="$2"
    local baseline name size delta over=0 key value

    if [ ! -f "$file" ]; then
        echo "缺少预算文件：$file" >&2
        return 1
    fi
    for name in baseline "${crates[@]}"; do
        if [ ! -f "$dir/$name.wasm" ]; then
            echo "缺少探针产物：$dir/$name.wasm" >&2
            return 1
        fi
    done

    baseline="$(bytes_of "$dir/baseline.wasm")"
    printf '| 探针 | 字节 | 相对空探针 |\n'
    printf '| --- | --- | --- |\n'
    printf '| 空 cdylib | %s | - |\n' "$baseline"
    for name in "${crates[@]}"; do
        size="$(bytes_of "$dir/$name.wasm")"
        delta=$((size - baseline))
        printf '| %s | %s | %s |\n' "$name" "$size" "$delta"
    done
    printf '\nmt-docx 相对仅 mt-core 的增量：%s 字节\n' \
        "$(( $(bytes_of "$dir/mt-docx.wasm") - $(bytes_of "$dir/mt-core.wasm") ))"

    for name in baseline "${crates[@]}"; do
        value="$(limit_of "$name" "$file")"
        if [ -z "$value" ]; then
            echo "预算文件缺少条目：$name" >&2
            return 1
        fi
        size="$(bytes_of "$dir/$name.wasm")"
        if [ "$size" -gt "$value" ]; then
            echo "超出上限：$name 实测 $size 字节，上限 $value 字节" >&2
            over=1
        fi
    done

    while IFS=$'\t' read -r key value || [ -n "$key" ]; do
        case "$key" in
            ''|'#'*) continue ;;
        esac
        if ! is_probe "$key"; then
            echo "预算文件里的条目没有对应探针：$key" >&2
            return 1
        fi
    done < "$file"

    return "$over"
}

run() {
    local name
    work_dir="$(mktemp -d)"
    build_probe "$work_dir" baseline ""
    for name in "${crates[@]}"; do
        build_probe "$work_dir" "$name" "$name"
    done
    report "$work_dir" "$budget"
}

self_test() {
    local dir out code
    work_dir="$(mktemp -d)"
    dir="$work_dir/artifacts"
    mkdir -p "$dir"
    write_size "$dir/baseline.wasm" 100
    write_size "$dir/mt-core.wasm" 1000
    write_size "$dir/mt-omml.wasm" 2000
    write_size "$dir/mt-mtef.wasm" 3000
    write_size "$dir/mt-docx.wasm" 4000
    write_size "$dir/mt-render.wasm" 5000

    printf '# 注释行\nbaseline\t200\nmt-core\t1100\nmt-omml\t2100\nmt-mtef\t3100\nmt-docx\t4100\nmt-render\t5100\n' > "$work_dir/budget_ok.txt"
    set +e
    out="$(report "$dir" "$work_dir/budget_ok.txt" 2>&1)"
    code=$?
    set -e
    [ "$code" -eq 0 ] || fail "全部在限内时退出码应为 0，实际 $code"
    case "$out" in
        *'| mt-docx | 4000 | 3900 |'*) ;;
        *) fail "表格里 mt-docx 一行不符：$out" ;;
    esac
    case "$out" in
        *'mt-docx 相对仅 mt-core 的增量：3000 字节'*) ;;
        *) fail "增量一行不符：$out" ;;
    esac

    sed 's/^mt-docx\t4100$/mt-docx\t3999/' "$work_dir/budget_ok.txt" > "$work_dir/budget_over.txt"
    set +e
    out="$(report "$dir" "$work_dir/budget_over.txt" 2>&1)"
    code=$?
    set -e
    [ "$code" -eq 1 ] || fail "超出上限时退出码应为 1，实际 $code"
    case "$out" in
        *'超出上限：mt-docx 实测 4000 字节，上限 3999 字节'*) ;;
        *) fail "超限提示不符：$out" ;;
    esac

    mv "$dir/mt-render.wasm" "$work_dir/mt-render.wasm"
    set +e
    out="$(report "$dir" "$work_dir/budget_ok.txt" 2>&1)"
    code=$?
    set -e
    [ "$code" -eq 1 ] || fail "缺少产物时退出码应为 1，实际 $code"
    case "$out" in
        *'缺少探针产物'*) ;;
        *) fail "缺产物提示不符：$out" ;;
    esac
    mv "$work_dir/mt-render.wasm" "$dir/mt-render.wasm"

    grep -v '^mt-omml' "$work_dir/budget_ok.txt" > "$work_dir/budget_missing.txt"
    set +e
    out="$(report "$dir" "$work_dir/budget_missing.txt" 2>&1)"
    code=$?
    set -e
    [ "$code" -eq 1 ] || fail "预算缺条目时退出码应为 1，实际 $code"
    case "$out" in
        *'预算文件缺少条目：mt-omml'*) ;;
        *) fail "缺条目提示不符：$out" ;;
    esac

    cp "$work_dir/budget_ok.txt" "$work_dir/budget_extra.txt"
    printf 'mt-tex\t4096\n' >> "$work_dir/budget_extra.txt"
    set +e
    out="$(report "$dir" "$work_dir/budget_extra.txt" 2>&1)"
    code=$?
    set -e
    [ "$code" -eq 1 ] || fail "预算多条目时退出码应为 1，实际 $code"
    case "$out" in
        *'预算文件里的条目没有对应探针：mt-tex'*) ;;
        *) fail "多条目提示不符：$out" ;;
    esac

    echo "wasm-size 自检通过"
}

trap cleanup EXIT

case "${1:-}" in
    --self-test) self_test ;;
    '') run ;;
    *) usage ;;
esac
