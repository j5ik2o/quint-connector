#!/usr/bin/env bash
# Generate the shared traces into a directory (default: traces/ next to this script).
# This is the exact command and seed behind the committed traces.
# Set QUINT to use a Quint that is not on PATH.
set -euo pipefail

quint="${QUINT:-quint}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
mkdir -p "${1:-$here/traces}"
out="$(cd "${1:-$here/traces}" && pwd)"
cd "$here"

pinned="$(cat ../../QUINT_VERSION)"
actual="$("$quint" --version)"
if [ "$actual" != "$pinned" ]; then
  echo "need Quint $pinned, but $quint is $actual" >&2
  exit 1
fi

"$quint" run --mbt --backend typescript --main metering --seed 0xf \
  --max-samples 3 --n-traces 3 --max-steps 30 \
  --out-itf "$out/metering_{seq}.itf.json" metering.qnt
