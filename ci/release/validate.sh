#!/usr/bin/env bash
# 校验 Release 标签与工作区版本一致，要求 CHANGELOG 有非空的对应版本小节，
# 并要求 docs/releases/<标签>.md 存在且非空。标签从 TAG 或 GITHUB_REF_NAME 读取，
# 运行在标签工作流与 crates.io 发布工作流的校验环节。
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
cd "$(release_root)"

TAG="${TAG:-${GITHUB_REF_NAME:-}}"
validate_tag_format "$TAG"

VERSION="${TAG#v}"
if [ ! -f Cargo.toml ]; then
    echo "错误：未找到 Cargo.toml" >&2
    exit 1
fi

WORKSPACE_VERSION="$(workspace_version)"
if [ -z "$WORKSPACE_VERSION" ]; then
    echo "错误：Cargo.toml 缺少 [workspace.package] version" >&2
    exit 1
fi

if [ "$VERSION" != "$WORKSPACE_VERSION" ]; then
    echo "错误：标签 $TAG 与工作区版本 $WORKSPACE_VERSION 不一致" >&2
    exit 1
fi

check_workspace_dep_versions "$WORKSPACE_VERSION"

if [ ! -f CHANGELOG.md ]; then
    echo "错误：未找到 CHANGELOG.md" >&2
    exit 1
fi

SECTION="$(extract_changelog_section "$VERSION")"
if [ -z "$SECTION" ]; then
    echo "错误：CHANGELOG.md 缺少 v$VERSION 小节或小节正文为空" >&2
    exit 1
fi

NOTES="docs/releases/$TAG.md"
if [ ! -s "$NOTES" ]; then
    echo "错误：缺少发布说明 $NOTES 或文件为空，按 docs/releases/README.md 编写" >&2
    exit 1
fi

echo "Release $TAG 版本校验通过（工作区 $WORKSPACE_VERSION，CHANGELOG 有对应小节，发布说明为 $NOTES）"
