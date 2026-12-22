#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Signs the Maven packages and writes the archive that Maven Central takes.
# It uploads nothing.
#
#   release/central-bundle.sh <Maven repository> <archive.zip> [--throwaway-key]
#
# SIGNING_KEY holds the private key (gpg --armor --export-secret-keys), and
# SIGNING_PASSPHRASE its passphrase. For a dry run, --throwaway-key makes a key
# that exists only during the run. Maven Central rejects its signatures.
set -euo pipefail

repository=$(cd "$1" && pwd)
archive=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")

# Short, because the socket of the agent has a limit.
work=$(mktemp -d /tmp/quint-connector-sign.XXXXXX)
export GNUPGHOME="$work/gnupg"
mkdir -m 700 "$GNUPGHOME"
trap 'gpgconf --kill gpg-agent || true; rm -rf "$work"' EXIT

if [[ ${3:-} == --throwaway-key ]]; then
  SIGNING_PASSPHRASE=
  gpg --batch --quiet --passphrase '' --quick-generate-key 'Dry run <dry-run@example.invalid>' ed25519 sign 1d
else
  gpg --batch --quiet --import <<< "${SIGNING_KEY:?}"
fi

cp -R "$repository" "$work/content"
find "$work/content" -name 'maven-metadata*' -delete
find "$work/content" -type f ! -name '*.md5' ! -name '*.sha*' | sort > "$work/files"
while IFS= read -r file; do
  gpg --batch --quiet --armor --pinentry-mode loopback --passphrase-fd 3 --detach-sign "$file" \
    3<<< "${SIGNING_PASSPHRASE:-}"
  gpg --batch --quiet --verify "$file.asc" "$file" 2> /dev/null
  for checksum in md5 sha1; do
    [[ -s $file.$checksum ]] || { echo "$file has no $checksum" >&2; exit 1; }
  done
done < "$work/files"

rm -f "$archive"
(cd "$work/content" && python3 -m zipfile -c "$archive" io)
echo "Signed $(wc -l < "$work/files" | tr -d ' ') files: $archive"
