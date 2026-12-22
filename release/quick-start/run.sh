#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Runs the quick start as a new user would: in a new project outside this
# repository, from the packages, without Rust and without quint-connector.
#
#   release/quick-start/run.sh <output of release/pack.sh> <version>
#
# It needs Java 17 or later, Maven, and the .NET 10 SDK.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
packages=$(cd "$1" && pwd)
work=$(mktemp -d)
work=$(cd "$work" && pwd -P)
trap 'rm -rf "$work"' EXIT

# A package manager can have these and rustup in the same directory.
mvn=$(command -v mvn)
dotnet=$(command -v dotnet)

path=
IFS=: read -ra directories <<< "$PATH"
for directory in "${directories[@]}"; do
  for tool in cargo rustc rustup quint quint-connector; do
    if [[ -e $directory/$tool || -e $directory/$tool.exe ]]; then continue 2; fi
  done
  path="$path${path:+:}$directory"
done
export PATH="$path"
unset QUINT_CONNECTOR_CLI
for tool in cargo rustc rustup quint quint-connector; do
  if command -v "$tool"; then echo "$tool must not be on PATH" >&2; exit 1; fi
done

# Java and .NET on Windows need a Windows path.
if command -v cygpath > /dev/null; then packages=$(cygpath --mixed "$packages"); fi
export QUINT_CONNECTOR_PACKAGES="$packages"
export QUINT_CONNECTOR_VERSION="$2"
# A package of the same version from an earlier run must not hide the new one.
export NUGET_PACKAGES="$work/nuget-packages"

cp -R "$here/java" "$here/csharp" "$work"
mkdir -p "$work/java/src/test/resources/traces" "$work/csharp/Tests/traces"
cp "$root"/spec/conformance/counter_*.itf.json "$work/java/src/test/resources/traces"
cp "$root"/spec/conformance/counter_*.itf.json "$work/csharp/Tests/traces"

echo "== Java, with Gradle"
"$root/adapters/java/gradlew" --no-daemon --console=plain --project-dir "$work/java" \
  --project-cache-dir "$work/gradle" test

echo "== Java, with Maven"
cd "$work/java"
# The user's local repository can hold an earlier package, too.
"$mvn" --batch-mode --no-transfer-progress -Dmaven.repo.local="$work/maven-repository" \
  -Dpackages="file:///${packages#/}" -DquintConnectorVersion="$2" test

echo "== C#"
cd "$work/csharp"
"$dotnet" test --project Tests

echo "== C#, built for one platform"
"$dotnet" test --project Tests -p:UseCurrentRuntimeIdentifier=true -p:SelfContained=false
