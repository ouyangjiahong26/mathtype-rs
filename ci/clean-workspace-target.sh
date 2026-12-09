#!/usr/bin/env bash
# 清理 target 目录中工作区各包的编译产物，只保留第三方依赖（#197、#204）。
#
# cargo 依据文件修改时间判断编译单元是否过期。缓存恢复后的编译产物修改时间来自上次构建，
# 检出源文件的修改时间来自当前工作区写入时刻，两者先后顺序不确定。内容已变更的工作区包
# 可能被误判为无需重编，导致下游链接旧 rlib 并报缺字段或缺方法。
#
# 合并全部工作区包参数后清理默认配置、release 配置与 wasm32 目标下 wasm-size 配置的产物，
# 第三方依赖仍从缓存复用。
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

pkg_args=()
while IFS= read -r package; do
    if [ -n "$package" ]; then
        pkg_args+=(-p "$package")
    fi
done < <(cargo tree --workspace --depth 0 --prefix none | awk 'NF { print $1 }')

if [ "${#pkg_args[@]}" -eq 0 ]; then
    echo "错误：cargo tree 未列出任何工作区包，清理终止" >&2
    exit 1
fi

cargo clean "${pkg_args[@]}"
cargo clean --release "${pkg_args[@]}"
# wasm32 目标的体积探针用 wasm-size 配置，产物同样留在 target 里，跨目标与跨配置各清一次。
cargo clean --target wasm32-unknown-unknown --profile wasm-size "${pkg_args[@]}"
