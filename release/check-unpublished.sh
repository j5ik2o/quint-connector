#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Fails unless GitHub Packages answers for all our packages that it does not
# have this version. A new build has other bytes, so a new run must not
# complete a version that an earlier run published in part.
#
#   release/check-unpublished.sh <version>
#
# It cannot see a private NuGet package that the token has no access to. A
# release uploads the public Maven packages first, so they show its version.
#
# It needs gh, and a token with read access to packages.
set -euo pipefail

owner=j5ik2o
published=()
for package in maven:io.github.j5ik2o.quint-connector{,-cli,-junit} nuget:QuintConnector{,.Cli,.Xunit}; do
  type=${package%%:*}
  # A missing package and one that the token cannot see both answer 404, so ask for the list,
  # which fails without access. NuGet does not care about the case of a name.
  name=$(gh api --paginate "users/$owner/packages?package_type=$type&per_page=100" --jq '.[].name' |
    { grep -ixF "${package#*:}" || [[ $? == 1 ]]; })
  if [[ -z $name ]]; then continue; fi
  versions=$(gh api --paginate "users/$owner/packages/$type/$name/versions?per_page=100" --jq '.[].name')
  if grep -qxF "$1" <<< "$versions"; then published+=("$name"); fi
done
if [[ ${#published[@]} != 0 ]]; then
  echo "::error::GitHub Packages has version $1 of ${published[*]}. See \"If a release stops halfway\" in RELEASING.md."
  exit 1
fi
echo "GitHub Packages shows no version $1 to this token."
