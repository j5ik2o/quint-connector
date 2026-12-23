#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Fails if anything but a person who starts release.yml could publish.
# It needs yq.
set -euo pipefail

cd "$(dirname "$0")/../.github/workflows"

triggers=$(yq -r '.on | keys | join(",")' release.yml)
if [[ $triggers != workflow_dispatch ]]; then
  echo "::error::release.yml must have no other trigger than workflow_dispatch, but has $triggers"
  exit 1
fi
unprotected=$(yq -r '.jobs | to_entries | map(select(.key != "check" and .key != "packages" and .value.environment != "release") | .key) | join(",")' release.yml)
if [[ -n $unprotected ]]; then
  echo "::error::These jobs of release.yml do not wait for the environment release: $unprotected"
  exit 1
fi
if grep -nE 'environment:|\{\{ *secrets\.|id-token: write|contents: write|packages: write|nuget push|npm publish|cargo publish|release/publish\.sh|gh release' \
  --exclude=release.yml --recursive .; then
  echo "::error::Only release.yml may publish."
  exit 1
fi
if grep -nE '\{\{ *secrets\.' release.yml; then
  echo "::error::release.yml needs no stored secret."
  exit 1
fi
echo "Only a person can start a release."
