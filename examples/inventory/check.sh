#!/usr/bin/env bash
# Check the specification, and check that the committed traces still come from it.
# Needs jq and the pinned Quint. Set QUINT to use a Quint that is not on PATH.
set -euo pipefail

quint="${QUINT:-quint}"
cd "$(dirname "${BASH_SOURCE[0]}")"

"$quint" typecheck inventory_test.qnt
"$quint" test --backend typescript --main inventory_test inventory_test.qnt
"$quint" run inventory.qnt --backend typescript --main inventory --seed 0x523d \
  --max-samples 1000 --max-steps 20 --invariants reservedWithinOnHand stockBalances

fresh="$(mktemp -d)"
trap 'rm -rf "$fresh"' EXIT
./generate-traces.sh "$fresh" > /dev/null

# Quint writes the creation time into #meta, so compare only the content.
content() {
  jq --sort-keys '{vars, states}' "$1"
}
diff <(ls "$fresh") <(ls traces)
for trace in traces/*.itf.json; do
  diff <(content "$trace") <(content "$fresh/$(basename "$trace")") || {
    echo "$trace does not match inventory.qnt; run generate-traces.sh" >&2
    exit 1
  }
done
echo "The committed traces match the specification."
