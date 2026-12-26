#!/usr/bin/env bash
# Packages target/release into an archive with the README and licences, and
# prints the archive name. Used by binaries.yml.
# Usage: scripts/package.sh <tag> <target>
set -euo pipefail
tag=$1
target=$2
name=$(cargo metadata --no-deps --format-version 1 | jq -r '.packages[0].name')
dir="$name-$tag-$target"
rm -rf "$dir"
mkdir "$dir"
cp README.md LICENSE-MIT LICENSE-APACHE "$dir/"
if [[ $target == *windows* ]]; then
  cp "target/release/$name.exe" "$dir/"
  7z a -bso0 "$dir.zip" "$dir"
  echo "$dir.zip"
else
  cp "target/release/$name" "$dir/"
  tar czf "$dir.tar.gz" "$dir"
  echo "$dir.tar.gz"
fi
