#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Fails unless a GitHub environment waits for a reviewer and takes only chosen
# branches. GitHub creates a missing environment without any protection when a
# job names it, so this must pass before such a job starts.
#
#   release/check-environment.sh <owner/repository> <environment>
#
# It needs gh, and a token that can read the repository.
set -euo pipefail

if ! environment=$(gh api "repos/$1/environments/$2"); then
  echo "::error::The environment $2 does not exist. See RELEASING.md."
  exit 1
fi
if ! jq --exit-status '
  any(.protection_rules[]; .type == "required_reviewers" and (.reviewers | length) > 0)
  and .deployment_branch_policy != null' <<< "$environment" > /dev/null; then
  echo "::error::The environment $2 needs a required reviewer and a branch policy. See RELEASING.md."
  exit 1
fi
echo "The environment $2 is protected."
