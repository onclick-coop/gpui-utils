#!/bin/bash
set -euo pipefail

# Cuts a release once the checks pass, numbered by the workflow run.
# GitHub sets GITHUB_RUN_NUMBER on every run, so the tag and the run share one number.

if [ -z "${GITHUB_RUN_NUMBER:-}" ]; then
  echo "GITHUB_RUN_NUMBER is not set"
  exit 1
fi

PREV_TAG=$(git describe --tags --match 'release-*' --abbrev=0 2>/dev/null || true)
RANGE="${PREV_TAG:+$PREV_TAG..HEAD}"
NOTES=$(git log ${RANGE:-HEAD} --oneline)

# A previous tag already at HEAD on a back-to-back deploy leaves an empty range, so the body still carries the head commit.
NOTES=${NOTES:-$(git log -1 HEAD --oneline)}

gh release create "release-$GITHUB_RUN_NUMBER" --title "Release #$GITHUB_RUN_NUMBER" --notes "$NOTES"

# A version is the API, set by hand in crates/gpui-utils/Cargo.toml. The first release carrying a new one also gets its v<version> tag.
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' crates/gpui-utils/Cargo.toml | head -1)

if git rev-parse -q --verify "refs/tags/v$VERSION" >/dev/null; then
  echo "v$VERSION is already tagged"
  exit 0
fi

git tag "v$VERSION"
git push origin "v$VERSION"
