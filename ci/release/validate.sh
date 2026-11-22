#!/usr/bin/env bash
# 校验 Release 标签与工作区版本一致，并要求 CHANGELOG 有对应版本小节。
# 只依赖环境变量 CI_COMMIT_TAG，运行在标签流水线的 check 阶段。
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
cd "$(release_root)"

TAG="${CI_COMMIT_TAG:-}"
if [ -z "$TAG" ]; then
    echo "错误：缺少 CI_COMMIT_TAG" >&2
    exit 1
fi

if [[ ! "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "错误：Release 标签必须是 vMAJOR.MINOR.PATCH：$TAG" >&2
    exit 1
fi

VERSION="${TAG#v}"
WORKSPACE_VERSION="$(workspace_version)"
if [ -z "$WORKSPACE_VERSION" ]; then
    echo "错误：Cargo.toml 缺少 [workspace.package] version" >&2
    exit 1
fi

if [ "$VERSION" != "$WORKSPACE_VERSION" ]; then
    echo "错误：标签 $TAG 与工作区版本 $WORKSPACE_VERSION 不一致" >&2
    exit 1
fi

if ! awk -v ver="$VERSION" '
    index($0, "## v" ver) == 1 {
        rest = substr($0, length("## v" ver) + 1)
        if (rest == "" || rest ~ /^[[:space:]]/) found = 1
    }
    END { exit !found }
' CHANGELOG.md; then
    echo "错误：CHANGELOG.md 缺少 v$VERSION 小节" >&2
    exit 1
fi

echo "Release $TAG 版本校验通过（工作区 $WORKSPACE_VERSION，CHANGELOG 有对应小节）"
