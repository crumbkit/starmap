#!/bin/sh
# Fails when the frozen copies of the released schemas are out of date for a
# release that is due. The release workflow's shapes job runs it from the
# repository's root before the publish job.
#
# A release is due when the workspace's version has no tag. The script then
# repeats the freeze, `RELEASED_SHAPES=freeze cargo test -p starmap-cli
# --all-features released`, which fails on a break that no entry lists, and
# exits with status 1 when the freeze changed, added or deleted a file.
set -eu

version=$(cargo metadata --format-version 1 --no-deps --locked |
  jq -er '.packages[] | select(.name == "starmap") | .version')
if git rev-parse --quiet --verify "refs/tags/v$version" >/dev/null; then
  echo "v$version is released, so no release is due"
  exit 0
fi

RELEASED_SHAPES=freeze cargo test -p starmap-cli --all-features --locked released

changes=$(git status --porcelain)
if [ -n "$changes" ]; then
  echo "The frozen copies are out of date for v$version:" >&2
  echo "$changes" >&2
  echo "Run \`RELEASED_SHAPES=freeze cargo test -p starmap-cli --all-features released\` and merge the files that it changes. The next push to main then publishes v$version." >&2
  exit 1
fi
