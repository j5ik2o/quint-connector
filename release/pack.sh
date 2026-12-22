#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Packs the built programs. It uploads nothing.
#
#   release/pack.sh <programs> <output>
#
# <programs> has one directory for each platform, for example
# linux-x64/quint-connector. The new directory <output> gets:
#
#   bundle/    the programs and the licenses, as all packages contain them
#   maven/     a Maven repository
#   nuget/     a NuGet feed
#   archives/  an archive for each platform, and SHA256SUMS
#
# It needs cargo, cargo-about, Java 17 or later, the .NET 10 SDK, and python3.
set -euo pipefail

platforms=(linux-x64 linux-arm64 osx-x64 osx-arm64 win-x64)

root=$(cd "$(dirname "$0")/.." && pwd)
programs=$(cd "$1" && pwd)
mkdir "$2"
output=$(cd "$2" && pwd)
bundle="$output/bundle"
version=$(python3 "$root/release/version.py")

mkdir -p "$bundle/licenses"
for platform in "${platforms[@]}"; do
  name=quint-connector
  if [[ $platform == win-* ]]; then name=quint-connector.exe; fi
  mkdir -p "$bundle/programs/$platform"
  # GitHub drops the mode of a file in an artifact.
  install -m 755 "$programs/$platform/$name" "$bundle/programs/$platform/$name"
done

cp "$root/LICENSE-APACHE" "$root/LICENSE-MIT" "$bundle/licenses"
# Fails on a license that release/about.toml does not accept.
(cd "$root" && cargo about generate --locked --fail --config release/about.toml \
  --manifest-path cli/Cargo.toml --output-file "$bundle/licenses/THIRD-PARTY-LICENSES.txt" release/about.hbs)
# cargo-about knows only crates. The program also contains the Rust standard library, and on Linux a C runtime.
cp "$root/release/LINUX-RUNTIME-LICENSES.txt" "$bundle/licenses"
cp "$(cd "$root" && rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$bundle/licenses/RUST-LIBRARY-LICENSES.html"

(cd "$root/adapters/java" && rm -rf build/repository &&
  ./gradlew --quiet -PquintConnectorBundle="$bundle" publishAllPublicationsToDirectoryRepository)
cp -R "$root/adapters/java/build/repository" "$output/maven"

for project in QuintConnector QuintConnector.Cli QuintConnector.Xunit; do
  dotnet pack "$root/adapters/csharp/src/$project" --configuration Release --output "$output/nuget" \
    -p:QuintConnectorBundle="$bundle" -p:ContinuousIntegrationBuild=true -p:RestoreLockedMode=true
done

mkdir "$output/archives"
for platform in "${platforms[@]}"; do
  name="quint-connector-$version-$platform"
  mkdir "$output/$name"
  cp -p "$bundle/programs/$platform/"* "$bundle/licenses/"* "$output/$name"
  if [[ $platform == win-* ]]; then
    (cd "$output" && python3 -m zipfile -c "archives/$name.zip" "$name")
  else
    tar -czf "$output/archives/$name.tar.gz" -C "$output" "$name"
  fi
  rm -r "${output:?}/$name"
done
(cd "$output/archives" && python3 -c '
import hashlib, pathlib
for path in sorted(pathlib.Path(".").glob("quint-connector-*")):
    print(hashlib.sha256(path.read_bytes()).hexdigest() + "  " + path.name)
' > SHA256SUMS)

python3 "$root/release/check_packages.py" "$output" "$version"
