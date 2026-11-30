#!/usr/bin/env bash
# Single entry point for resolving the add-in version, mirroring version.ps1.
# install-linux.sh and uninstall-linux.sh source this file.
#
# The version has one source of truth: the repository's Cargo.toml
# [workspace.package] version. Release packages do not ship Cargo.toml, so the
# packaging script writes the same value into a VERSION marker next to these
# scripts. An explicit --version wins over both.

# Print [workspace.package] version from a Cargo.toml, or nothing when the file is
# missing or has no such field.
read_workspace_version() {
  local toml=$1
  [ -f "$toml" ] || return 0
  awk '
    /^\[/ { in_section = ($0 ~ /^\[workspace\.package\]$/); next }
    in_section && /^[ \t]*version[ \t]*=/ {
      line = $0
      sub(/^[^"]*"/, "", line)
      sub(/".*$/, "", line)
      print line
      exit
    }
  ' "$toml"
}

# Resolve the version from an explicit value, the repository Cargo.toml, then the
# VERSION marker shipped in release packages. Fail rather than fall back to a
# built-in value.
get_addin_version() {
  local explicit=$1 script_root=$2 version repo_root marker
  if [ -n "$explicit" ]; then
    version=$explicit
  else
    repo_root=$(cd -- "$script_root/../.." && pwd)
    version=$(read_workspace_version "$repo_root/Cargo.toml")
    if [ -z "$version" ]; then
      marker="$script_root/VERSION"
      [ -f "$marker" ] && version=$(tr -d '[:space:]' < "$marker")
      if [ -z "$version" ]; then
        echo "cannot determine the add-in version: $repo_root/Cargo.toml has no [workspace.package] version and $marker is missing or empty. Pass --version." >&2
        return 1
      fi
    fi
  fi
  # The version ends up in the rm -rf path and in the systemd unit's ExecStart, so
  # reject anything that could split a path or inject an extra unit directive.
  if ! printf '%s' "$version" | grep -Eq '^[0-9A-Za-z][0-9A-Za-z.+_-]*$'; then
    echo "invalid add-in version: $version" >&2
    return 1
  fi
  printf '%s\n' "$version"
}
