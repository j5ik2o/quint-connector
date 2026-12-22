#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Fails if a registry already has a package of this version. A new build has
# other bytes, so it must never complete a release that is partly published.
#
#   release/check-unpublished.sh <version>
set -euo pipefail

packages=(
  "https://repo1.maven.org/maven2/io/github/j5ik2o/quint-connector/$1/quint-connector-$1.pom"
  "https://repo1.maven.org/maven2/io/github/j5ik2o/quint-connector-cli/$1/quint-connector-cli-$1.pom"
  "https://repo1.maven.org/maven2/io/github/j5ik2o/quint-connector-junit/$1/quint-connector-junit-$1.pom"
  "https://api.nuget.org/v3-flatcontainer/quintconnector/$1/quintconnector.nuspec"
  "https://api.nuget.org/v3-flatcontainer/quintconnector.cli/$1/quintconnector.cli.nuspec"
  "https://api.nuget.org/v3-flatcontainer/quintconnector.xunit/$1/quintconnector.xunit.nuspec"
)
for package in "${packages[@]}"; do
  status=$(curl --silent --show-error --retry 3 --output /dev/null --write-out '%{http_code}' "$package")
  if [[ $status != 404 ]]; then
    echo "::error::$package answers $status, not 404. See \"If a release stops halfway\" in RELEASING.md."
    exit 1
  fi
done
echo "No registry has version $1."
