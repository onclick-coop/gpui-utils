#!/bin/bash
set -euo pipefail

# Cuts one release per version crates/gpui-utils/Cargo.toml holds, tagged v<version>, so a push that keeps the version cuts nothing.

VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' crates/gpui-utils/Cargo.toml | head -1)
TAG="v$VERSION"

if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
  echo "$TAG is already released"
  exit 0
fi

PREV_TAG=$(git describe --tags --match 'v*' --abbrev=0 2>/dev/null || true)
RANGE="${PREV_TAG:+$PREV_TAG..HEAD}"
NOTES=$(git log ${RANGE:-HEAD} --oneline)

# The first version has no earlier tag, so its notes are the whole history, and a range ending at the head always holds a commit.
NOTES=${NOTES:-$(git log -1 HEAD --oneline)}

LINKS=$(printf '%s\n' \
  "Install: gpui-utils = { git = \"https://github.com/onclick-coop/gpui-utils\", tag = \"$TAG\" }")

gh release create "$TAG" --title "$TAG" --notes "$(printf '%s\n\n%s\n' "$LINKS" "$NOTES")"
