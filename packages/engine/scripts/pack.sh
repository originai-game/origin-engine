#!/bin/sh
# Packs @origingame/engine and its per-platform packages into dist/pack/
# (docs/release.md §2). Nothing is published.
#
#   sh scripts/pack.sh               this machine's packages
#   sh scripts/pack.sh --linux-x64   also @origingame/engine-linux-x64
#   sh scripts/pack.sh --native [--linux-x64]
#                                    only the platform packages, from a
#                                    build.sh --native (no wasm, no
#                                    @origingame/engine): a platform's job of
#                                    the release workflow
#
# What ships is release: this runs OG_RELEASE=1 scripts/build.sh (with the
# same arguments) first, and refuses a native/ that build.sh did not record
# as release (a dev build from the gate leaves native/build-profile "dev").
#
# Per platform with an addon in native/: @origingame/engine-<platform>-<arch>
# (origin-engine.node, and the og binary when native/og.<platform>-<arch>
# exists), then @origingame/engine itself (the TypeScript API, the runtime,
# the web hosts in dist/web and dist/web-publish (with the lanes
# variant), the player shell, the Basis
# transcoder, the knowledge in knowledge/, the built-in UI styles in styles/,
# og.motion's verified download pin in motion.json; no native code: npm installs the platform package through
# optionalDependencies). Prints each tarball with its size and sha256.
set -eu
here="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$here/../.." && pwd)"
out="$here/dist/pack"
version="$(bun -e 'console.log(require(process.argv[1]).version)' "$here/package.json")"
native_only=0
for a in "$@"; do [ "$a" != --native ] || native_only=1; done
OG_RELEASE=1 sh "$here/scripts/build.sh" "$@"
if [ "$(cat "$here/native/build-profile" 2>/dev/null)" != release ]; then
  echo "pack: native/ is not a release build (native/build-profile says '$(cat "$here/native/build-profile" 2>/dev/null)'); run OG_RELEASE=1 sh scripts/build.sh" >&2
  exit 1
fi
# Recreate the ignored TS output even when Cargo reused its cached build.
bun "$root/scripts/build-identity.ts" "$root" >/dev/null
rm -rf "$out"
mkdir -p "$out/stage"
# The pinned files the package ships or copies in (extensions, vendor, the templates'
# fonts and styles; docs/ci.md §The asset store), each checked against its pin.
bun "$root/scripts/assets.ts" ensure "$here" "$root/templates"
[ "$native_only" = 1 ] || for f in dist/web/origin-engine_bg.wasm dist/web-publish/origin-engine_bg.wasm \
    dist/web-publish/origin-engine-lanes_bg.wasm dist/web-publish/origin-engine-lanes.js dist/web-publish/snippets \
    dist/web-publish/modules dist/web-publish/modules-lanes; do
  [ -e "$here/$f" ] || { echo "pack: $here/$f is missing; run OG_RELEASE=1 sh scripts/build.sh first" >&2; exit 1; }
done
sum() { if command -v sha256sum >/dev/null; then sha256sum "$1" | awk '{print $1}'; else shasum -a 256 "$1" | awk '{print $1}'; fi; }
packed=""
for addon in "$here"/native/origin-engine.*.node; do
  [ -f "$addon" ] || continue
  platform="$(basename "$addon" .node)"; platform="${platform#origin-engine.}"
  # A target pack never picks up another platform left by an earlier build.
  [ -z "${OG_PACK_TARGET:-}" ] || [ "$platform" = "$OG_PACK_TARGET" ] || continue
  os="${platform%-*}"; cpu="${platform#*-}"
  name="@origingame/engine-$platform"
  stage="$out/stage/engine-$platform"
  mkdir -p "$stage"
  cp "$addon" "$stage/origin-engine.node"
  files='"origin-engine.node"'
  if [ -f "$here/native/og.$platform" ]; then
    exe=og
    [ "$os" != win32 ] || exe=og.exe
    cp "$here/native/og.$platform" "$stage/$exe"
    chmod +x "$stage/$exe"
    files="$files, \"$exe\""
  fi
  cp "$root/LICENSE" "$stage/LICENSE"
  libc=""
  [ "$os" = linux ] && libc=', "libc": ["glibc"]'
  cat > "$stage/package.json" <<JSON
{
  "name": "$name",
  "version": "$version",
  "description": "Origin Engine's native host (napi addon, built from crates/og-host-node) and the og tool for $platform. Installed by @origingame/engine through optionalDependencies.",
  "license": "MIT",
  "repository": { "type": "git", "url": "git+https://github.com/originai-game/origin-engine.git", "directory": "packages/engine" },
  "homepage": "https://github.com/originai-game/origin-engine#readme",
  "bugs": { "url": "https://github.com/originai-game/origin-engine/issues" },
  "os": ["$os"],
  "cpu": ["$cpu"]$libc,
  "main": "origin-engine.node",
  "files": [$files, "LICENSE"],
  "publishConfig": { "access": "public" }
}
JSON
  (cd "$stage" && bun pm pack --destination "$out" --quiet --ignore-scripts >/dev/null)
  packed="$packed $name"
done
if [ "$native_only" = 1 ]; then
  rm -rf "$out/stage"
  [ -n "$packed" ] || { echo "pack: --native packed nothing: no addon in native/" >&2; exit 1; }
  for t in "$out"/*.tgz; do
    printf '%s  %s bytes  sha256 %s\n' "$(basename "$t")" "$(wc -c < "$t" | tr -d ' ')" "$(sum "$t")"
  done
  exit 0
fi
# The knowledge (packages/knowledge's publishable files, the template's text
# into its scaffold/template first) ships inside the main package as
# knowledge/ (docs/release.md §2); the copy is ignored by Git.
knowledge="$here/../knowledge"
(cd "$knowledge" && bun scripts/pack.ts >/dev/null) || { echo "pack: packages/knowledge/scripts/pack.ts failed" >&2; exit 1; }
rm -rf "$here/knowledge"; mkdir -p "$here/knowledge"
for f in $(bun -e 'console.log(require(process.argv[1]).files.join(" "))' "$knowledge/package.json") package.json; do
  [ -e "$knowledge/$f" ] || { echo "pack: packages/knowledge has no $f (its files list)" >&2; exit 1; }
  cp -R "$knowledge/$f" "$here/knowledge/$f"
done
rm -rf "$here/knowledge/scripts/sync-rules.ts" "$here/knowledge/scaffold/template/node_modules"
# The built-in UI styles (templates/styles: each pack's CSS, the art its CSS
# names, fonts, licences) ship as files in styles/, read by og's cook
# (og-cook's look_styles.rs) rather than compiled into og; the copy is
# ignored by Git. A pack is a directory with an extension.json or a CSS file,
# as og add style reads it (og-cli's extensions.rs css_pack).
rm -rf "$here/styles"
for pack in "$here"/../../templates/styles/*/; do
  name=$(basename "$pack")
  case "$name" in
    shared|cjk) ;;
    *) [ -f "$pack/extension.json" ] || ls "$pack"*.css >/dev/null 2>&1 || continue ;;
  esac
  mkdir -p "$here/styles/$name"
  # Preserve nested assets and each extension's authoring skill.
  # Name the top-level entries rather than excluding by pattern: macOS bsdtar
  # matched `./.*` against `.` itself and wrote an empty archive.
  (cd "$pack" && find . -mindepth 1 -maxdepth 1 ! -name '.*' -print0 | xargs -0 tar -cf -) |
    (cd "$here/styles/$name" && tar -xf -)
done
[ -f "$here/styles/shared/LICENSES.md" ] || { echo "pack: shared style assets were not copied into styles/" >&2; exit 1; }
# The styles' large files a game may never use stay out of the package: og's
# cook installs one from the asset store when a game first names it
# (og-cook's look_styles.rs pinned_source).
bun "$root/scripts/assets.ts" on-demand "$root/templates" styles "$here/styles"
# The theme recipes and their dimension values (templates/themes) ship in
# themes/, beside styles/: og's cook compiles a game's theme.json against
# them (og-cook's ui_themes.rs). The copy is ignored by Git.
rm -rf "$here/themes"
cp -R "$here/../../templates/themes" "$here/themes"
[ -d "$here/themes/dimensions/material" ] || { echo "pack: theme dimensions were not copied into themes/" >&2; exit 1; }
# The built-in UI layout presets (templates/layouts) ship in layouts/,
# beside themes/: og's cook resolves @layouts/<slug> against them.
rm -rf "$here/layouts"
cp -R "$here/../../templates/layouts" "$here/layouts"
[ -f "$here/layouts/standard.layout.ts" ] || { echo "pack: built-in layouts were not copied into layouts/" >&2; exit 1; }
# The font packs (templates/fonts: one directory per script, its faces,
# import settings, manifest and licence) ship as files in fonts/, which
# og add font and og create --lang install from; the copy is ignored by Git.
rm -rf "$here/fonts"
mkdir -p "$here/fonts"
for pack in "$here"/../../templates/fonts/*/; do
  [ -f "$pack/extension.json" ] || continue
  cp -R "$pack" "$here/fonts/$(basename "$pack")"
done
cp "$here/../../templates/fonts/LICENSES.md" "$here/fonts/LICENSES.md"
# Keep named bindgen modules for offline symbolication outside the install.
# Do this before build-facts: their hashes and sizes describe the shipped bytes.
symbols="$out/stage/wasm-symbols"
mkdir -p "$symbols"
bun "$here/scripts/wasm-symbols.ts" "$here/dist" "$symbols"
tar -czf "$out/origingame-engine-wasm-symbols-$version.tgz" -C "$out/stage" wasm-symbols
(cd "$out" && printf '%s  %s\n' "$(sum "origingame-engine-wasm-symbols-$version.tgz")" "origingame-engine-wasm-symbols-$version.tgz" > "origingame-engine-wasm-symbols-$version.tgz.sha256")
# What every game's build asks of the engine's own modules (each web host
# file's brotli size, each host's probe) is computed here once, into
# dist/build-facts.json, so an install's first og build does not spend a
# core-minute per module on it.
bun "$here/src/node/web-build.ts" --engine-facts
# The main package: its files list leaves native/ and the test pages out.
(cd "$here" && bun pm pack --destination "$out" --quiet --ignore-scripts >/dev/null)
rm -rf "$out/stage"
for t in "$out"/*.tgz; do
  printf '%s  %s bytes  sha256 %s\n' "$(basename "$t")" "$(wc -c < "$t" | tr -d ' ')" "$(sum "$t")"
done
[ -n "$packed" ] || echo "pack: no addon in native/: only @origingame/engine was packed (run OG_RELEASE=1 sh scripts/build.sh)" >&2
