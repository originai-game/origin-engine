#!/usr/bin/env bash
# The release path: one version across the packages,
# the download channel's files (per target an archive of the dist layout,
# manifest.json, SHA256SUMS and its minisign signature), the install test,
# and the publish: an upload to the platform, which origingame.ai/downloads/engine/
# serves. Nothing goes to npm any more (the owner, 2026-11-05).
#
#   scripts/release.sh check                    every occurrence of the version equals packages/engine's, no pack or script minEngine exceeds it
#   scripts/release.sh bump                     bump patch, breaking or not (first: 0.1.0), and write everywhere (scripts/release-bump.ts,
#                                               which collects commit notes into changelog.json), Cargo.lock through cargo update;
#                                               commit the generated bump on its own before landing more changes (the next notes boundary)
#   scripts/release.sh pack --target <target> [--dry-run]
#                                               linux-x64: orb builds zig/glibc 2.31, wasm, engine/create-game;
#                                               darwin-arm64: Mac satellite builds native (ad-hoc signed as before);
#                                               win32-x64: studio-win builds native only. No archive or publish.
#                                               --dry-run permits a throwaway version bump in a dirty tree; publish refuses it.
#                                               `pack <version>` (a version npm carries): its
#                                               published tarballs, downloaded from the registry with their integrity checked, then
#                                               archived: the bytes that version shipped with (the backfill)
#   scripts/release.sh stage push|pull --version <v> --revision <full-sha> [--target <target>] [--dir <dir>]
#                                               private staging transport; OG_ENGINE_STAGING_URL and OG_ENGINE_STAGING_TOKEN.
#                                               push needs a target-scoped upload credential; pull runs only in the orb.
#   scripts/release.sh archive [<version>]      scripts/release-dist.ts over dist/release/<version>/: an archive per target whose platform
#                                               tarball is there, manifest.json, SHA256SUMS, and SHA256SUMS.minisig when
#                                               OG_ENGINE_MINISIGN_KEY (the project secret) is set; release.json is the local record
#   scripts/release.sh archive x.y.z+<sha> [--targets <t,...>] [--art-tools <dir>]
#                                               archive clean x.y.z packs at that full commit into dist/release/x.y.z+<sha>/:
#                                               <sha>/ (archives, install.sh, install.ps1, art tools, build.json) and main/latest.json,
#                                               separate from signed releases (scripts/publish-dev.sh uploads them)
#   scripts/release.sh previews [<version>]     on the GPU host (gcp-l4, a hardware L4), at the version's commit with a clean
#                                               templates/looks/: draw every look's catalogue preview with the version's own linux-x64
#                                               og and addon, unpacked from dist/release/<version>/'s tarballs (templates/looks/preview/
#                                               render.ts --gpu: a software or absent adapter fails), into previews/ with looks-render.json;
#                                               then `archive` again, which ships them
#   scripts/release.sh previews [<version>] --check
#                                               every slot the same way with this machine's platform tarball on any adapter, no previews
#                                               written: run before archive, so a slot that fails to cook or run is caught before the GPU host
#   scripts/release.sh sign [<version>]         manifest.json, the version's install.sh and install.ps1, SHA256SUMS and its signature
#                                               again over the archives in place (OG_ENGINE_MINISIGN_KEY); the install test's passes stand
#   scripts/release.sh fetch <run-id>           download the release workflow run's `release-<version>` artifact (gh run download) into
#                                               dist/release/<version>/, then `archive`
#   scripts/release.sh verify [<version>] [--host-only] [--container-only] [--core] [--instabox]
#                                               the install test (tests/install/run.ts) from the archives on this machine and in the
#                                               linux-x64 container, then the acceptance games (tests/acceptance/run.ts) from them on
#                                               this machine (not with --container-only or --core); --instabox runs the install test once
#                                               more inside an InstaBox machine (tests/install/instabox.ts; INSTABOX_API_KEY, billed by the
#                                               minute); --core runs the steps every version has (a backfill); records each install pass in
#                                               release.json
#   scripts/release.sh publish [<version>] [--dry-run]
#                                               upload SHA256SUMS, its signature and every file it lists (the three archives, manifest.json,
#                                               the version's install.sh and install.ps1) to the platform, then publish there
#                                               (scripts/release-publish.ts; OG_PLATFORM_ENGINE_UPLOAD_TOKEN); refuses a dirty pack, a missing
#                                               target, a version without its own previews (`previews`), an unsigned SHA256SUMS or one that does not verify with the release
#                                               key, and (the checkout's version) a HEAD whose
#                                               packaged inputs differ from the revision packed. A version already published with the
#                                               same SHA256SUMS is reported and left; any other bytes are refused
#   scripts/release.sh promote [<version>] --frames <https-evidence-url> [--dry-run]
#                                               attest reviewed native Vulkan and WebGPU GPU frames, record host/container installs
#                                               and previews on the published version, and promote latest only if newest verified
#
# pack holds the gate lock through pack.sh (a release build compiles beside
# nothing) and refuses a dev native/ as pack.sh does. publish is an outward
# action and runs only by hand, never from a gate.
set -u -o pipefail
# shellcheck source-path=SCRIPTDIR
. "$(dirname "$0")/lib.sh"
cd "$OG_ROOT" || exit 1

usage() { awk 'NR>1 && !/^#/ {exit} NR>1 {sub(/^# ?/, ""); print}' "$0"; }
verb="${1:-}"; shift || true

REPO=originai-game/origin-engine
TRIPLES="x86_64-unknown-linux-gnu aarch64-apple-darwin x86_64-pc-windows-msvc"
checkout_version() { bun scripts/release-bump.ts --print; }
out_dir() { echo "$OG_ROOT/dist/release/$1"; }
# The version a verb names: its first argument when that is a version, else the checkout's.
pick_version() {
  if [ -z "${1:-}" ] || [[ "$1" == --* ]]; then checkout_version
  elif [[ "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then printf '%s\n' "$1"
  else og_err "release: expected x.y.z, got '$1'"; return 2; fi
}
# The engine's release public key (packages/engine/src/node/minisign.ts's ENGINE_PUBKEY);
# OG_ENGINE_MINISIGN_PUBKEY replaces it for a test key (the platform checks with its own pin).
pinned_key() { [ -z "${OG_ENGINE_MINISIGN_PUBKEY:-}" ] || { printf '%s\n' "$OG_ENGINE_MINISIGN_PUBKEY"; return 0; }; bun -e 'const { ENGINE_PUBKEY } = await import(process.argv[1]); console.log(ENGINE_PUBKEY)' "$OG_ROOT/packages/engine/src/node/minisign.ts"; }

cmd_check() { bun scripts/release-bump.ts --check; }

cmd_bump() {
  [ "$#" = 0 ] || { og_err "release: bump selects the version; takes no arguments"; return 2; }
  bun scripts/release-bump.ts || return 1
  cargo update --workspace --offline -q || { og_err "release: cargo update --workspace failed (Cargo.lock)"; return 1; }
  og_say "release: bumped to $(checkout_version) (commit notes collected into changelog.json); Cargo.lock updated; commit this bump on its own"
}

cmd_pack() {
  local v out target="" dry=0 start=$SECONDS revision dirty=() before
  if [ -n "${1:-}" ] && [[ "$1" != --* ]]; then
    # A version npm carries (published before 2026-11-05): its tarballs from the registry.
    v="$1"; out="$(out_dir "$v")"
    og_say "release: archiving $v's published packages"
    mkdir -p "$out"
    bun scripts/release-dist.ts "$out" --version "$v" --registry || return 1
    return 0
  fi
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --target) target="${2:-}"; [ "$#" -ge 2 ] || return 2; shift 2 ;;
      --dry-run) dry=1; shift ;;
      *) og_err "release: pack takes --target linux-x64|darwin-arm64|win32-x64 [--dry-run]"; return 2 ;;
    esac
  done
  local host
  host="$(bun -e 'console.log(process.platform + "-" + process.arch)')"
  case "$target" in linux-x64|darwin-arm64|win32-x64) ;; *) og_err "release: pack requires --target linux-x64|darwin-arm64|win32-x64"; return 2 ;; esac
  [ "$host" = "$target" ] || { og_err "release: $target packs on its own host, not $host"; return 1; }
  revision="$(git rev-parse --verify HEAD)" || return 1
  [[ "$revision" =~ ^[0-9a-f]{40}$ ]] || { og_err "release: pack requires a full Git commit"; return 1; }
  before="$(git diff HEAD --binary | git hash-object --stdin)"
  if [ -n "$(git status --porcelain)" ]; then
    [ "$dry" = 1 ] || { og_err "release: pack requires a clean tree (--dry-run permits a throwaway bump)"; return 1; }
    dirty=(--dirty)
  fi
  v="$(checkout_version)"; out="$(out_dir "$v")"
  cmd_check || return 1
  mkdir -p "$out"
  rm -f "$out/pack-$target.json" "$out/origingame-engine-$target-$v.tgz"
  local notes_of=("$v")
  og_say "release: packing $v $target at $revision into ${out#"$OG_ROOT"/}/"
  local build_args=(--native)
  [ "$target" != linux-x64 ] || build_args=(--linux-x64)
  (cd packages/engine && OG_PACK_TARGET="$target" sh scripts/pack.sh "${build_args[@]}") || { og_err "release: packages/engine/scripts/pack.sh failed"; return 1; }
  cp packages/engine/dist/pack/*.tgz "$out/" || return 1
  if [ "$target" = linux-x64 ]; then
    bun scripts/changelog.ts notes "${notes_of[@]}" > "$out/NOTES.md" || return 1
    (cd packages/create && bun pm pack --destination "$out" --quiet --ignore-scripts >/dev/null) || return 1
  fi
  [ "$(git diff HEAD --binary | git hash-object --stdin)" = "$before" ] || { og_err "release: tracked inputs changed during packing; discard this pack"; return 1; }
  bun scripts/release-stage.ts record --version "$v" --revision "$revision" --target "$target" --elapsed "$((SECONDS - start))" "${dirty[@]}"
}

cmd_archive() {
  local v out
  if [[ "${1:-}" =~ ^[0-9]+\.[0-9]+\.[0-9]+\+[0-9a-f]{40}$ ]]; then
    unset OG_ENGINE_MINISIGN_KEY OG_ENGINE_MINISIGN_PUBKEY
    bun scripts/release-dist.ts "$(out_dir "$1")" --version "$1" "${@:2}"
    return $?
  fi
  v="$(pick_version "${1:-}")" || return 2
  out="$(out_dir "$v")"
  [ -f "$out/origingame-engine-$v.tgz" ] || { og_err "release: no ${out#"$OG_ROOT"/}/origingame-engine-$v.tgz; run scripts/release.sh pack $v"; return 1; }
  bun scripts/release-dist.ts "$out" --version "$v"
}

# The workflow run's artifact (the tarballs), into the directory pack would
# have filled, then archived here, where the signing key is.
cmd_fetch() {
  local run="${1:?scripts/release.sh fetch <run-id>}" v out
  v="$(checkout_version)" || return 1
  [[ "$v" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { og_err "release: invalid checkout version '$v'"; return 1; }
  out="$(out_dir "$v")"
  og_need gh || return 1
  rm -rf "$out"; mkdir -p "$out"
  gh run download "$run" -n "release-$v" -D "$out" || { og_err "release: gh run download $run -n release-$v failed (is the run a release.yml run of $v that finished?)"; return 1; }
  bun scripts/release-dist.ts "$out" --version "$v" --revision "$(gh run view "$run" -R "$REPO" --json headSha -q .headSha)"
}

cmd_verify() {
  local v out
  v="$(pick_version "${1:-}")" || return 2
  out="$(out_dir "$v")"
  case "${1:-}" in [0-9]*) shift ;; esac
  [ -f "$out/release.json" ] || { og_err "release: no ${out#"$OG_ROOT"/}/release.json; run scripts/release.sh pack first"; return 1; }
  local instabox=0 acceptance=1 rest=() key
  for a in "$@"; do
    case "$a" in
      --instabox) instabox=1 ;;
      --container-only|--core) acceptance=0; rest+=("$a") ;;
      *) rest+=("$a") ;;
    esac
  done
  key="$(pinned_key 2>/dev/null || true)"
  bun tests/install/run.ts --from "$out" --version "$v" --record "$out/release.json" ${key:+--pubkey "$key"} "${rest[@]}" || return 1
  if [ "$acceptance" -eq 1 ]; then
    bun tests/acceptance/run.ts --from "$out" --version "$v" ${key:+--pubkey "$key"} || { og_err "release: the acceptance games failed (tests/acceptance/run.ts)"; return 1; }
  fi
  if [ "$instabox" -eq 1 ]; then
    bun tests/install/instabox.ts --version "$v" --from "$out" --record "$out/release.json" ${key:+--pubkey "$key"} "${rest[@]}"
  fi
}

cmd_publish() {
  local dry=() arg=""
  for a in "$@"; do
    case "$a" in
      --dry-run) dry=(--dry-run) ;;
      [0-9]*) arg="$a" ;;
      *) og_err "release: publish takes [<version>] and --dry-run"; return 2 ;;
    esac
  done
  local v out
  v="$(pick_version "$arg")" || return 2
  out="$(out_dir "$v")"
  [ -f "$out/release.json" ] || { og_err "release: no ${out#"$OG_ROOT"/}/release.json; run pack and verify first"; return 1; }
  og_need minisign || return 1
  local key; key="$(pinned_key)" || { og_err "release: no release public key (minisign.ts ENGINE_PUBKEY)"; return 1; }
  local status
  # shellcheck disable=SC2016 # the bun script takes its arguments from argv
  status="$(bun -e '
    const fs = require("node:fs");
    const [file, triples] = process.argv.slice(1);
    const m = JSON.parse(fs.readFileSync(file, "utf8"));
    const problems = [];
    if (m.dirty) problems.push("packed from a dirty tree");
    const missing = triples.split(" ").filter((t) => !m.targets.includes(t));
    if (missing.length) problems.push(`no archive for ${missing.join(", ")} (scripts/release.sh archive once the win32-x64 tarball is in)`);
    if (m.source === "build" && !m.looks) problems.push("no previews drawn by this version (scripts/release.sh previews on the GPU host, then archive)");
    if (!m.signed) problems.push("SHA256SUMS is unsigned (OG_ENGINE_MINISIGN_KEY, then scripts/release.sh archive)");
    if (m.source === "build") {
      // The archives are a function of these paths: a later commit outside them (docs, the former test sample) keeps the pack valid.
      const git = (...a) => require("node:child_process").execFileSync("git", a, { encoding: "utf8" }).trim();
      const head = git("rev-parse", "HEAD");
      if (m.revision !== head) {
        let ancestor = true;
        try { git("merge-base", "--is-ancestor", m.revision, head); } catch { ancestor = false; }
        if (!ancestor) problems.push(`packed from ${m.revision.slice(0, 12)}, which is not an ancestor of HEAD ${head.slice(0, 12)}`);
        else {
          const inputs = ["crates", "third_party", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "packages", "templates", ".cargo", "scripts/wasm-crates.txt", "scripts/wasm-lanes.sh", "scripts/release-wasm.sh", "scripts/gate/commands.sh", "scripts/size-gate.sh", "scripts/install-tools.sh", "scripts/lib.sh", "scripts/lock.sh", "scripts/release-bump.ts", "scripts/release-dist.ts"];
          const changed = git("diff", "--name-only", m.revision, head, "--", ...inputs);
          if (changed) problems.push(`packed from ${m.revision.slice(0, 12)}; since then these inputs changed (pack again):\n    ${changed.split("\n").join("\n    ")}`);
        }
      }
    }
    console.log(problems.join("\n"));
  ' "$out/release.json" "$TRIPLES")"
  if [ -n "$status" ]; then og_err "release: publish refused:"; printf '%s\n' "$status" | sed 's/^/  /' >&2; return 1; fi
  minisign -V -q -P "$key" -m "$out/SHA256SUMS" -x "$out/SHA256SUMS.minisig" || { og_err "release: SHA256SUMS.minisig does not verify with the release key $key"; return 1; }
  (cd "$out" && shasum -a 256 -c SHA256SUMS >/dev/null) || { og_err "release: a file does not match SHA256SUMS"; return 1; }
  # The optional data the packed engine fetches (the motion weights) must be in
  # the asset store before it ships.
  bun scripts/assets.ts verify packages/engine || { og_err "release: the engine's optional data is not in the asset store"; return 1; }
  # The named wasm (pack.sh's symbols archive) goes to the
  # asset store as a private object, pinned in <out>/symbols/og-assets.json;
  # never the downloads, the manifest or SHA256SUMS.
  local sym="origingame-engine-wasm-symbols-$v.tgz"
  if [ -f "$out/$sym" ]; then
    mkdir -p "$out/symbols" && cp "$out/$sym" "$out/symbols/$sym" || return 1
    bun scripts/assets.ts pin "$out/symbols" --private "$sym" >/dev/null || { og_err "release: could not pin $sym"; return 1; }
    if [ "${#dry[@]}" = 0 ]; then
      bun scripts/assets.ts push "$out/symbols" || { og_err "release: could not push $sym to the asset store"; return 1; }
      bun scripts/assets.ts verify "$out/symbols" || { og_err "release: $sym is not in the asset store"; return 1; }
    fi
    og_say "release: symbols $sym sha256 $(bun -e 'console.log(require(process.argv[1]).files[0].sha256)' "$out/symbols/og-assets.json") (private, pinned in ${out#"$OG_ROOT"/}/symbols/og-assets.json)"
  elif [ "$(bun -e 'console.log(require(process.argv[1]).source)' "$out/release.json")" = build ]; then
    og_err "release: no ${out#"$OG_ROOT"/}/$sym; pack.sh writes it beside the engine tarball"; return 1
  fi
  bun scripts/release-publish.ts "$out" --version "$v" "${dry[@]}"
}

# The look previews, drawn by the version itself on the GPU host:
# its own og and addon from the tarballs pack wrote, the engine package they belong to, and
# this checkout's preview scenes, which must be the version's commit (release-dist checks the record).
# --check draws every slot the same way with this machine's own platform tarball on whatever
# adapter it has, writes no previews and no record: a cook, run or layout failure surfaces where
# the version was packed (pack runs it), before the GPU host draws the frames that ship.
cmd_previews() {
  local v out work check="" platform=linux-x64 a args=()
  for a in "$@"; do [ "$a" = --check ] && check=1 || args+=("$a"); done
  v="$(pick_version "${args[0]:-}")" || return 2
  out="$(out_dir "$v")"
  # shellcheck disable=SC2016 # bun reads the template literal
  [ -z "$check" ] || platform="$(bun -e 'console.log(`${process.platform}-${process.arch}`)')"
  for t in "origingame-engine-$v.tgz" "origingame-engine-$platform-$v.tgz" "origingame-create-game-$v.tgz"; do
    [ -f "$out/$t" ] || { og_err "release: no ${out#"$OG_ROOT"/}/$t; pack $v first"; return 1; }
  done
  work="$out/.previews${check:+-check}"
  rm -rf "$work"; mkdir -p "$work/engine" "$work/platform" || return 1
  [ -n "$check" ] || rm -rf "$out/previews" "$out/looks-render.json"
  tar -xzf "$out/origingame-engine-$v.tgz" -C "$work/engine" --strip-components=1 || return 1
  tar -xzf "$out/origingame-engine-$platform-$v.tgz" -C "$work/platform" --strip-components=1 || return 1
  mkdir -p "$work/create" && tar -xzf "$out/origingame-create-game-$v.tgz" -C "$work/create" --strip-components=1 || return 1
  local exe="" addon
  case "$platform" in win32-*) exe=.exe ;; esac
  addon="$work/engine/native/origin-engine.$platform.node"
  mkdir -p "$work/engine/native" && cp "$work/platform/origin-engine.node" "$addon" || return 1
  # The scenes' pinned models and art (templates/og-assets.json), absent from a fresh checkout.
  bun scripts/assets.ts ensure templates || { og_err "release: the preview scenes' pinned assets are not available"; return 1; }
  # Every slot the version's creation document has (create-game's previewSlots), as release-dist reads them.
  # shellcheck disable=SC2016 # the bun script takes its arguments from argv
  bun -e 'const [d, e, o] = process.argv.slice(1); const { creationOf } = await import(`${process.cwd()}/scripts/release-dist.ts`); require("node:fs").writeFileSync(o, JSON.stringify((await creationOf(d, e)).slots))' \
    "$work/create" "$work/engine" "$work/slots.json" || return 1
  if [ -n "$check" ]; then
    OG_NATIVE_ADDON="$addon" OG_ENGINE_PACKAGE="$work/engine" \
      bun templates/looks/preview/render.ts --og "$work/platform/og$exe" --engine "$work/engine" \
        --out "$work/frames" --previews "$work/previews" --slots "$work/slots.json" \
      || { og_err "release: a preview slot failed to cook, run or draw with $v's $platform og (${work#"$OG_ROOT"/}/frames); fix it before the GPU host draws the previews"; return 1; }
    rm -rf "$work"
    og_say "release: every preview slot of $v cooks and runs with its $platform og"
    return 0
  fi
  # shellcheck source-path=SCRIPTDIR
  . "$OG_ROOT/scripts/gpu-env.sh"
  og_gpu_acquire "release previews $v" || return 1
  OG_NATIVE_ADDON="$addon" OG_ENGINE_PACKAGE="$work/engine" \
    bun templates/looks/preview/render.ts --webp --gpu --og "$work/platform/og" --engine "$work/engine" \
      --out "$work/frames" --previews "$out/previews" --record "$out/looks-render.json" --slots "$work/slots.json" \
    || { og_err "release: the previews were not all drawn on a hardware adapter; nothing of them ships"; rm -rf "$out/previews" "$out/looks-render.json"; return 1; }
  og_say "release: previews of $v drawn into ${out#"$OG_ROOT"/}/previews/; now scripts/release.sh archive $v"
}

# Signs a packed version again (manifest.json, its installers, SHA256SUMS, the signature) over its
# archives in place, keeping the install test's passes: what a thread with OG_ENGINE_MINISIGN_KEY runs on
# archives packed and verified elsewhere.
cmd_sign() {
  local v; v="$(pick_version "${1:-}")" || return 2
  [ -n "${OG_ENGINE_MINISIGN_KEY:-}" ] || { og_err "release: no OG_ENGINE_MINISIGN_KEY (the project secret)"; return 1; }
  bun scripts/release-dist.ts "$(out_dir "$v")" --version "$v" --sign
}

cmd_promote() {
  local v out frames="" dry=() arg=""
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --frames) frames="${2:-}"; [ "$#" -ge 2 ] || return 2; shift 2 ;;
      --dry-run) dry=(--dry-run); shift ;;
      [0-9]*) arg="$1"; shift ;;
      *) og_err "release: promote takes [<version>] --frames <https-evidence-url> [--dry-run]"; return 2 ;;
    esac
  done
  [ -n "$frames" ] || { og_err "release: promote requires --frames: evidence of reviewed native Vulkan and WebGPU frames"; return 2; }
  v="$(pick_version "$arg")" || return 2
  out="$(out_dir "$v")"
  local key; key="$(pinned_key)" || return 1
  minisign -V -q -P "$key" -m "$out/SHA256SUMS" -x "$out/SHA256SUMS.minisig" || return 1
  (cd "$out" && shasum -a 256 -c SHA256SUMS >/dev/null) || return 1
  bun scripts/release-publish.ts "$out" --version "$v" --frames "$frames" "${dry[@]}"
}

case "$verb" in
  check) cmd_check ;;
  bump) cmd_bump "$@" ;;
  pack) cmd_pack "$@" ;;
  stage) bun scripts/release-stage.ts "$@" ;;
  archive) cmd_archive "$@" ;;
  previews) cmd_previews "$@" ;;
  sign) cmd_sign "$@" ;;
  fetch) cmd_fetch "$@" ;;
  verify) cmd_verify "$@" ;;
  publish) cmd_publish "$@" ;;
  promote) cmd_promote "$@" ;;
  -h|--help|help|"") usage; [ -n "$verb" ] || exit 2 ;;
  *) og_err "release: unknown verb '$verb'"; usage >&2; exit 2 ;;
esac
