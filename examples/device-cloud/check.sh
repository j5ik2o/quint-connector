#!/usr/bin/env bash
# Check the specification, and check that the committed traces still come from it.
# Needs jq and the pinned Quint. Set QUINT to use a Quint that is not on PATH.
set -euo pipefail

quint="${QUINT:-quint}"
cd "$(dirname "${BASH_SOURCE[0]}")"

"$quint" typecheck metering_test.qnt
"$quint" test --backend typescript --main metering_test metering_test.qnt
"$quint" run metering.qnt --backend typescript --main metering --seed 0xf \
  --max-samples 1000 --max-steps 30 --invariants appliedOnce nothingLost neverStuck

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
    echo "$trace does not match metering.qnt; run generate-traces.sh" >&2
    exit 1
  }
done
echo "The committed traces match the specification."
