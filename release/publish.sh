#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Uploads the Maven and NuGet packages to GitHub Packages. Only release.yml
# runs it against GitHub. release/try-publish.sh runs it against a local server.
#
#   release/publish.sh <output of release/pack.sh> <version>
#
# It can run again after a failure with the same files. It skips a package that
# is complete, and stops at one that is not.
#
# It takes the login from GITHUB_ACTOR and GITHUB_TOKEN. It needs Java, Maven,
# and the .NET 10 SDK.
set -euo pipefail

: "${GITHUB_ACTOR:?}" "${GITHUB_TOKEN:?}"
maven_registry=${MAVEN_REGISTRY:-https://maven.pkg.github.com/j5ik2o/quint-connector}
export NUGET_REGISTRY=${NUGET_REGISTRY:-https://nuget.pkg.github.com/j5ik2o/index.json}

here=$(cd "$(dirname "$0")" && pwd)
packages=$(cd "$1" && pwd)
version=$2
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# A package comes after the packages that it needs, so users never see one that they cannot resolve.
for artifact in quint-connector quint-connector-cli quint-connector-junit; do
  path="io/github/j5ik2o/$artifact/$version"
  local_files="$packages/maven/$path"
  base="$artifact-$version"
  same=() absent=() different=()
  for file in "$base.pom" "$base.module" "$base.jar" "$base-sources.jar" "$base-javadoc.jar"; do
    # The config from stdin keeps the token out of the process list.
    status=$(printf 'user = "%s:%s"\n' "$GITHUB_ACTOR" "$GITHUB_TOKEN" |
      curl --config - --silent --show-error --location --retry 3 --output "$work/remote" \
        --write-out '%{http_code}' "$maven_registry/$path/$file")
    case $status in
      404) absent+=("$file") ;;
      200) if cmp -s "$work/remote" "$local_files/$file"; then same+=("$file"); else different+=("$file"); fi ;;
      *) echo "::error::$maven_registry/$path/$file answers $status."; exit 1 ;;
    esac
  done
  if [[ ${#absent[@]} == 0 && ${#different[@]} == 0 ]]; then
    echo "$artifact $version is there already."
    continue
  fi
  if [[ ${#same[@]} != 0 || ${#different[@]} != 0 ]]; then
    echo "::error::$artifact $version is incomplete or has other content. Missing: ${absent[*]-}. Different: ${different[*]-}. See \"If a release stops halfway\" in RELEASING.md."
    exit 1
  fi
  mvn --batch-mode --no-transfer-progress --settings "$here/registry/settings.xml" \
    org.apache.maven.plugins:maven-deploy-plugin:3.1.4:deploy-file \
    -Durl="$maven_registry" -DrepositoryId=github -DgeneratePom=false \
    -DpomFile="$local_files/$base.pom" -Dfile="$local_files/$base.jar" \
    -Dfiles="$local_files/$base.module,$local_files/$base-sources.jar,$local_files/$base-javadoc.jar" \
    -Dclassifiers=,sources,javadoc -Dtypes=module,jar,jar
done

options=(--source github --api-key "$GITHUB_TOKEN" --skip-duplicate)
if [[ $NUGET_REGISTRY == http://127.0.0.1:* ]]; then options+=(--allow-insecure-connections); fi
# NuGet reads the nuget.config of the current directory.
cd "$here/registry"
for package in QuintConnector QuintConnector.Cli QuintConnector.Xunit; do
  dotnet nuget push "$packages/nuget/$package.$version.nupkg" "${options[@]}"
done
