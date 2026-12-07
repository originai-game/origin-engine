#!/usr/bin/env bash
# Measure brotli -q 11 size of the shipped bindgen wasm and enforce scripts/budgets.txt.
#
#   scripts/size-gate.sh [file.wasm ...]
#
# With no arguments it measures every file listed in target/og-wasm/dev.txt,
# which scripts/release-wasm.sh writes. Measurements are per download:
# a page downloads one engine module, never two, so each measured file (the
# 3D and 2D publish variants and the 3D and 2D lanes variants:
# docs/web-export.md §Variants and §Lanes) is measured, and the figure
# that matters is the largest of them, not their sum. Writes $OG_EVIDENCE_DIR/size-gate.json
# (each file with its download, and max_brotli_bytes). A module
# measured before (same SHA-256 and brotli) takes its recorded size, unless
# OG_SIZE_GATE_FRESH is set.
set -u -o pipefail
# shellcheck source-path=SCRIPTDIR
. "$(dirname "$0")/lib.sh"

files=()
if [ "$#" -gt 0 ]; then
  files=("$@")
elif [ -f "$OG_WASM_OUT/dev.txt" ]; then
  while IFS= read -r f; do [ -n "$f" ] && files+=("$f"); done < "$OG_WASM_OUT/dev.txt"
fi

mkdir -p "$OG_EVIDENCE_DIR"
report="$OG_EVIDENCE_DIR/size-gate.json"

if [ "${#files[@]}" -eq 0 ]; then
  og_err "size-gate: no wasm artifacts to measure"
  exit 1
fi

og_need brotli || exit 1

total=0
max=0
entries=""
# What a player downloads it as (scripts/wasm-crates.txt names the variants).
download_of() {
  case "$1" in
    *-publish.wasm) echo "publish" ;;
    *-lanes.wasm) echo "lanes" ;;
    *) echo "-" ;;
  esac
}
printf '%-28s %-11s %12s %12s\n' "wasm" "download" "bytes" "brotli-q11"
# brotli -q 11 takes about 40 s for a 10 MB module and is single-threaded,
# so the modules not measured before are compressed at once, each into its
# cache file, and read back in order below.
brotli_version="$(brotli --version 2>/dev/null | tr -c 'A-Za-z0-9.' _)"
mkdir -p "$OG_CONTENT_CACHE/brotli"
pids=()
for f in "${files[@]}"; do
  if [ ! -f "$f" ]; then og_err "size-gate: $f does not exist"; exit 1; fi
  cached="$OG_CONTENT_CACHE/brotli/$(og_sha256 "$f")-$brotli_version"
  if [ -n "${OG_SIZE_GATE_FRESH:-}" ] || [ ! -s "$cached" ]; then
    (br="$(brotli -q 11 -c "$f" | wc -c | tr -d ' ')" && printf '%s\n' "$br" > "$cached.part" && mv "$cached.part" "$cached") &
    pids+=($!)
  fi
done
for pid in "${pids[@]:-}"; do [ -z "$pid" ] || wait "$pid" || { og_err "size-gate: brotli failed"; exit 1; }; done
for f in "${files[@]}"; do
  raw="$(og_bytes "$f")"
  # brotli -q 11 of a module measured before is that size again.
  cached="$OG_CONTENT_CACHE/brotli/$(og_sha256 "$f")-$brotli_version"
  br="$(cat "$cached")"
  total=$((total + br))
  name="$(basename "$f")"
  [ "$br" -le "$max" ] || max="$br"
  download="$(download_of "$name")"
  printf '%-28s %-11s %12s %12s\n' "$name" "$download" "$raw" "$br"
  entries="${entries}${entries:+,}{\"file\":\"$name\",\"download\":\"$download\",\"bytes\":$raw,\"brotli_bytes\":$br}"
done
printf '%-28s %-11s %12s %12s  (the largest download)\n' "max" "" "" "$max"
printf '{"total_brotli_bytes":%s,"max_brotli_bytes":%s,"files":[%s]}\n' "$total" "$max" "$entries" > "$report"
bun "$OG_ROOT/scripts/gate/budgets.ts" --size-report "$report"
