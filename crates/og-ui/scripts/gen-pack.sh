#!/usr/bin/env bash
# Regenerates crates/og-ui/default/pack.json, the engine's default
# style pack, from the design language's tokens (packages/design/tokens/*.css):
#
#   crates/og-ui/scripts/gen-pack.sh
#
# og-ui's pack::design test fails when the file differs from this.
set -eu -o pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
cd "$root"
cargo run -q -p og-ui --features design-gen --example gen-pack -- crates/og-ui/default/pack.json
