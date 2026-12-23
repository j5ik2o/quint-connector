#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Runs release/publish.sh against a local server, and checks what arrives, a
# second run, and an upload that stopped halfway. Nothing leaves the computer.
#
#   release/try-publish.sh <output of release/pack.sh> <version>
#
# It needs what release/publish.sh needs, and python3.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
packages=$(cd "$1" && pwd)
version=$2
work=$(mktemp -d)
mkfifo "$work/port"
python3 "$here/registry/server.py" "$work" someone local-token > "$work/port" 2> "$work/log" &
server=$!
trap 'kill "$server"; rm -rf "$work"' EXIT
read -r port < "$work/port"

export GITHUB_ACTOR=someone GITHUB_TOKEN=local-token
export MAVEN_REGISTRY="http://127.0.0.1:$port/maven"
export NUGET_REGISTRY="http://127.0.0.1:$port/nuget/index.json"

check() {
  local file name
  # The checksums and maven-metadata.xml are Maven's own.
  while IFS= read -r file; do
    cmp "$file" "$work/${file#"$packages/"}"
  done < <(find "$packages/maven" -type f \( -name '*.jar' -o -name '*.pom' -o -name '*.module' \))
  for file in "$packages"/nuget/*.nupkg; do
    name=$(basename "$file" ".$version.nupkg" | tr '[:upper:]' '[:lower:]')
    cmp "$file" "$work/nuget/download/$name/$version/$name.$version.nupkg"
  done
}

echo "== Publish"
"$here/publish.sh" "$packages" "$version"
check
echo "== Publish again"
"$here/publish.sh" "$packages" "$version"
check
echo "== Publish again after a part got lost"
rm "$work/maven/io/github/j5ik2o/quint-connector-cli/$version/quint-connector-cli-$version.module"
if "$here/publish.sh" "$packages" "$version" > "$work/output"; then
  echo "::error::publish.sh accepts an incomplete package."
  exit 1
fi
grep 'quint-connector-cli .* is incomplete' "$work/output" | sed 's/::error:://'
echo "== Publish with a wrong token"
if GITHUB_TOKEN=wrong "$here/publish.sh" "$packages" "$version" > "$work/output"; then
  echo "::error::publish.sh accepts a refused login."
  exit 1
fi
grep 'answers 401' "$work/output" | sed 's/::error:://'
