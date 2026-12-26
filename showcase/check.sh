#!/usr/bin/env bash
# The showcase games against an engine checkout, by hand: og check, og cook
# and og test of each. No engine check, release or command runs this, and
# nothing in the engine reads this directory.
#
#   showcase/check.sh [game...]      default: every game beside this file
#
# ORIGIN_ENGINE names the checkout (default: the directory above). Its og is
# the dev build of `scripts/check.sh --only native-ready`; OG names another.
set -eu -o pipefail
here="$(cd "$(dirname "$0")" && pwd)"
engine="$(cd "${ORIGIN_ENGINE:-$here/..}" && pwd)"
og="${OG:-$engine/target/debug/og}"
[ -x "$og" ] || { echo "showcase: no $og: run scripts/check.sh --only native-ready in $engine" >&2; exit 1; }
export OG_ENGINE_PACKAGE="${OG_ENGINE_PACKAGE:-$engine/packages/engine}"
if [ $# -eq 0 ]; then
  for project in "$here"/*/og-project.json; do set -- "$@" "$(basename "$(dirname "$project")")"; done
fi
failed=""
for game in "$@"; do
  dir="$here/$game"
  echo "-- $game"
  { bun "$engine/scripts/assets.ts" ensure "$dir" && "$og" check "$dir" && "$og" cook "$dir" && "$og" test "$dir" --jobs auto; } || failed="$failed $game"
done
[ -z "$failed" ] || { echo "showcase: failed:$failed" >&2; exit 1; }
