#!/usr/bin/env bash
# 恢复 target 缓存后删掉 workspace 各包的编译产物，只留第三方依赖（#204）。
#
# cargo 按 mtime 判 Fresh。缓存档案里的产物 mtime 是上一次构建的时间，检出源文件的
# mtime 是 runner 工作区里上次写入它的时间，两者的先后不确定。内容变了的包因此可能
# 被判 Fresh，旧 rlib 被下游链接，报的是下游缺方法。#204 的失败作业就是这样把
# mt-edit 的旧产物交给 mathtype-rs。删掉 workspace 各包的产物后它们必然重编，
# 第三方依赖仍从缓存复用。
#
# cargo clean --package 只删默认 profile 的产物，release 产物要加 --release 才删。
# cargo 1.99.1 实测：先 cargo build --release -p mt-core，再 cargo clean -p mt-core
# 输出 Removed 0 files，加 --release 输出 Removed 9 files。构建发布包的作业两个
# profile 都要删。
set -euo pipefail

packages="$(cargo tree --workspace --depth 0 --prefix none | awk 'NF { print $1 }')"
if [ -z "$packages" ]; then
    echo "错误：cargo tree 没有列出 workspace 包，清理会变成空操作" >&2
    exit 1
fi

printf '%s\n' "$packages" \
  | while IFS= read -r package; do
      cargo clean --package "$package"
      cargo clean --package "$package" --release
    done
