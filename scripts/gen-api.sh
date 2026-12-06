#!/bin/sh
# Bootstrap before any Rust build/check, then emit the author/UI declarations
# needed by TypeScript. No engine host or og executable is built or run.
set -eu
root="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$root"

target_dir="${OG_TARGET_DIR:-${CARGO_TARGET_DIR:-$root/target}}"
hash_file="$target_dir/og-gate/green/gen-api.hash"

if [ "${OG_GEN_API_FORCE:-0}" != 1 ]; then
  cur_hash="$(bun -e '
    const { createHash } = require("node:crypto");
    const { existsSync, readdirSync, readFileSync, statSync } = require("node:fs");
    const { join } = require("node:path");
    const root = process.argv[1];
    const outputs = [
      "packages/engine/types/index.d.ts",
      "packages/engine/types/bindings.json",
      "packages/engine/types/ui.d.ts",
      "packages/engine/types/ui/workbench.d.ts",
      "packages/engine/types/author-inputs.d.ts",
      "packages/engine/schema/api.schema.json",
      "crates/og-api/src/generated.rs",
    ];
    if (outputs.some((p) => !existsSync(join(root, p)))) process.exit(1);
    const roots = [
      "crates/og-api/api",
      "crates/og-idl/src",
      "crates/og-ui-next/src/pack",
      "crates/og-ui-next/src/theme",
      "crates/og-cook/src/cook/source_schemas",
      "crates/og-cook/src/cook/ui_packs.rs",
      "crates/og-cook/src/bin/og-api-types.rs",
      "crates/og-core/src/reflect",
      "crates/og-records/src",
      "crates/og-anim/src",
      "crates/og-story/src/expr",
      "crates/og-render-data/src",
      "crates/og-bundle/src",
      "packages/engine/src/ui",
    ];
    const files = [];
    const walk = (rel) => {
      const abs = join(root, rel);
      if (!existsSync(abs)) return;
      const st = statSync(abs);
      if (st.isFile()) { files.push(rel); return; }
      if (!st.isDirectory()) return;
      for (const e of readdirSync(abs, { withFileTypes: true })) {
        if (e.name.startsWith(".")) continue;
        walk(`${rel}/${e.name}`);
      }
    };
    for (const r of roots) walk(r);
    files.sort();
    const h = createHash("sha256");
    for (const f of files) {
      const b = readFileSync(join(root, f));
      h.update(f).update("\0").update(String(b.length)).update("\0").update(b);
    }
    process.stdout.write(h.digest("hex"));
  ' "$root" 2>/dev/null || true)"
else
  cur_hash=""
fi

if [ -n "$cur_hash" ] && [ -f "$hash_file" ] && [ "$(cat "$hash_file" 2>/dev/null || true)" = "$cur_hash" ]; then
  cargo run -q -p og-build-id --bin og-build-id-sync -- "$root"
  exit 0
fi

cargo run -q -p og-idl --bin og-idl-gen
cargo run -q -p og-cook --bin og-api-types
cargo run -q -p og-build-id --bin og-build-id-sync -- "$root"

if [ -n "$cur_hash" ] || [ "${OG_GEN_API_FORCE:-0}" = 1 ]; then
  mkdir -p "$(dirname "$hash_file")"
  if [ -z "$cur_hash" ]; then
    cur_hash="$(OG_GEN_API_FORCE=0 bun -e '
      const { createHash } = require("node:crypto");
      const { existsSync, readdirSync, readFileSync, statSync } = require("node:fs");
      const { join } = require("node:path");
      const root = process.argv[1];
      const roots = [
        "crates/og-api/api",
        "crates/og-idl/src",
        "crates/og-ui-next/src/pack",
        "crates/og-ui-next/src/theme",
        "crates/og-cook/src/cook/source_schemas",
        "crates/og-cook/src/cook/ui_packs.rs",
        "crates/og-cook/src/bin/og-api-types.rs",
        "crates/og-core/src/reflect",
        "crates/og-records/src",
        "crates/og-anim/src",
        "crates/og-story/src/expr",
        "crates/og-render-data/src",
        "crates/og-bundle/src",
        "packages/engine/src/ui",
      ];
      const files = [];
      const walk = (rel) => {
        const abs = join(root, rel);
        if (!existsSync(abs)) return;
        const st = statSync(abs);
        if (st.isFile()) { files.push(rel); return; }
        if (!st.isDirectory()) return;
        for (const e of readdirSync(abs, { withFileTypes: true })) {
          if (e.name.startsWith(".")) continue;
          walk(`${rel}/${e.name}`);
        }
      };
      for (const r of roots) walk(r);
      files.sort();
      const h = createHash("sha256");
      for (const f of files) {
        const b = readFileSync(join(root, f));
        h.update(f).update("\0").update(String(b.length)).update("\0").update(b);
      }
      process.stdout.write(h.digest("hex"));
    ' "$root" 2>/dev/null || true)"
  fi
  [ -z "$cur_hash" ] || printf '%s\n' "$cur_hash" > "$hash_file"
fi
