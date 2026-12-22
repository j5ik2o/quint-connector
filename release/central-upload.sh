#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Uploads the archive of central-bundle.sh to Maven Central and waits for the
# validation. It does not publish: a person does that at central.sonatype.com,
# or drops the upload there. Only release.yml starts this script.
#
#   release/central-upload.sh <archive.zip> <name>
#
# CENTRAL_USERNAME and CENTRAL_PASSWORD are the two parts of a user token.
# https://central.sonatype.org/publish/publish-portal-api/
set -euo pipefail

api=https://central.sonatype.com/api/v1/publisher
token=$(printf '%s:%s' "${CENTRAL_USERNAME:?}" "${CENTRAL_PASSWORD:?}" | base64 | tr -d '\n')

call() {
  # The header comes from a file, so that the token is not in the list of processes.
  curl --fail-with-body --silent --show-error --request POST \
    --header @<(printf 'Authorization: Bearer %s\n' "$token") "$@"
}

id=$(call --form "bundle=@$1" "$api/upload?publishingType=USER_MANAGED&name=$2")
echo "Deployment $id"
for _ in $(seq 80); do
  status=$(call "$api/status?id=$id")
  state=$(jq --raw-output .deploymentState <<< "$status")
  echo "$state"
  case "$state" in
    VALIDATED)
      echo "Publish or drop it at https://central.sonatype.com/publishing/deployments"
      exit 0
      ;;
    FAILED)
      jq . <<< "$status"
      exit 1
      ;;
  esac
  sleep 15
done
echo "::error::The validation did not end."
exit 1
