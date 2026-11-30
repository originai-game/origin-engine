#!/bin/sh
# Bootstrap before any Rust build/check, then emit the author/UI declarations
# needed by TypeScript. No engine host or og executable is built or run.
set -eu
root="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$root"
cargo run -q -p og-idl --bin og-idl-gen
cargo run -q -p og-cook --bin og-api-types
bun "$root/scripts/build-identity.ts" "$root" >/dev/null
