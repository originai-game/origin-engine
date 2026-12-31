#!/usr/bin/env bash
# Publishes this checkout's HEAD, a commit on origin/main, as the
# development build x.y.z+<sha> to the engine builds bucket, unsigned:
#
#   scripts/publish-dev.sh [--candidate]
#
# With --candidate main/latest.json stays, so only a project that pins
# x.y.z+<sha> gets the build; a later run without it moves main there.
#
# main only moves to a build every author can install: linux-x64, darwin-arm64
# and win32-x64. This packs linux-x64 (scripts/release.sh pack); the other two
# pack the same commit on their own hosts, and their dist/release/x.y.z/
# origingame-engine-<target>-x.y.z.tgz and pack-<target>.json are copied into
# this checkout's dist/release/x.y.z/ first. A candidate carries whichever of
# them are there, and a published build never gains a target: to install and
# test all three before main moves, publish the candidate with all three.
#
# It then builds the offline art tools against the same glibc 2.31, archives
# x.y.z+<sha> with them (scripts/release-dist.ts writes the files and
# build.json), runs the install test, then uploads, each object public-read:
#
#   <sha>/<target triple>.tar.gz                      the engine archives
#   <sha>/art-tools-x86_64-unknown-linux-gnu.tar.gz   og-paint, og-rig2d, og-materials and
#                                                     og-projection at its root
#                                                     (scripts/install-tools.sh --offline-art --from <dir>)
#   <sha>/vfx/<name>.tar.gz, <sha>/anim/<name>.tar.gz the packs og apply (installPack) downloads, listed with their
#                                                     sha256 in the engine archives' engine/packs.json
#   <sha>/install.sh, <sha>/install.ps1               this commit's launcher installers
#   <sha>/engine-docs-v1.json                         API entries from this commit's packed knowledge
#   <sha>/build.json                                  {version, revision, builtAt, targets, installer,
#                                                     windowsInstaller, artTools, docs},
#                                                     written after the files it names; the launcher installs an
#                                                     x.y.z+<sha> pin through it
#   main/install.sh, main/install.ps1                 that build's launcher installers, under a name that stays
#   main/releases.json                                what each of the last builds of main brought (scripts/release-history.ts),
#                                                     Cache-Control no-cache, before main/latest.json moves; one missed joins the next
#   main/latest.json                                  build.json's bytes, Cache-Control no-cache, last, and only
#                                                     when <sha> descends from the build it names: it only moves forward
#
# A commit whose build.json is already public is not built again; main still
# moves to it when it is newer. Keys never hold `+` (S3 reads it as a space).
# Needs cargo, zig and cargo-zigbuild (scripts/install-tools.sh), and
# ENGINE_BUILDS_S3_ACCESS_KEY_ID and ENGINE_BUILDS_S3_SECRET_ACCESS_KEY.
set -euo pipefail
# shellcheck source-path=SCRIPTDIR
. "$(dirname "$0")/lib.sh"
cd "$OG_ROOT"

candidate=
case "$*" in
  "") ;;
  --candidate) candidate=1 ;;
  *) og_err "publish-dev: usage: scripts/publish-dev.sh [--candidate]"; exit 2 ;;
esac

BASE=https://origin-engine-builds.s3.bhs.io.cloud.ovh.net
ENDPOINT=https://s3.bhs.io.cloud.ovh.net/origin-engine-builds
TRIPLE=x86_64-unknown-linux-gnu
declare -A HOSTED=([darwin-arm64]=aarch64-apple-darwin [win32-x64]=x86_64-pc-windows-msvc)
ART_TOOLS=(og-paint og-rig2d og-materials og-projection)
: "${ENGINE_BUILDS_S3_ACCESS_KEY_ID:?publish-dev: set ENGINE_BUILDS_S3_ACCESS_KEY_ID (a workspace secret)}"
: "${ENGINE_BUILDS_S3_SECRET_ACCESS_KEY:?publish-dev: set ENGINE_BUILDS_S3_SECRET_ACCESS_KEY (a workspace secret)}"

[ -z "$(git status --porcelain)" ] || { og_err "publish-dev: the tree is not clean"; exit 1; }
sha="$(git rev-parse HEAD)"
git fetch -q origin main
git merge-base --is-ancestor "$sha" origin/main || { og_err "publish-dev: $sha is not on origin/main"; exit 1; }
version="$(bun scripts/release-bump.ts --print)+$sha"
dir="$OG_ROOT/dist/release/$version"

# Uploads <dir>/<key> as <key>, public-read, then checks the public bytes.
put() {
  local key="$1" type="$2"; shift 2
  [[ "$key" =~ ^[A-Za-z0-9._/-]+$ ]] || { og_err "publish-dev: object key $key"; return 1; }
  local file="$dir/$key" digest
  digest="$(sha256sum "$file" | cut -d' ' -f1)"
  curl -fsS --retry 3 -o /dev/null -K <(printf 'user = "%s:%s"\n' "$ENGINE_BUILDS_S3_ACCESS_KEY_ID" "$ENGINE_BUILDS_S3_SECRET_ACCESS_KEY") \
    --aws-sigv4 aws:amz:bhs:s3 -H "x-amz-content-sha256: $digest" -H 'x-amz-acl: public-read' -H "Content-Type: $type" "$@" \
    -T "$file" "$ENDPOINT/$key"
  curl -fsS --retry 3 -H 'Cache-Control: no-cache' "$BASE/$key?t=$(date +%s%N)" | sha256sum | grep -Fqx "$digest  -" \
    || { og_err "publish-dev: $BASE/$key does not serve the uploaded bytes"; return 1; }
  og_say "publish-dev: $BASE/$key"
}

# The targets main asks for that the list of triples on stdin does not name.
missing() {
  local have; have="$(cat)"
  for t in "$TRIPLE" "${HOSTED[@]}"; do grep -Fqx "$t" <<<"$have" || printf ' %s' "$t"; done
}

mkdir -p "$dir/$sha"
if curl -fsS -o "$dir/$sha/build.json" "$BASE/$sha/build.json" 2>/dev/null; then
  og_say "publish-dev: $version is already published"
  lacks="$(jq -r '.targets | keys[]' "$dir/$sha/build.json" | missing)"
  [ -n "$candidate" ] || [ -z "$lacks" ] || { og_err "publish-dev: $version was published without$lacks; main needs every target, so publish another commit"; exit 1; }
else
  packs="$OG_ROOT/dist/release/${version%%+*}"
  triples=("$TRIPLE")
  for t in "${!HOSTED[@]}"; do
    [ "$(jq -r .revision "$packs/pack-$t.json" 2>/dev/null)" != "$sha" ] || triples+=("${HOSTED[$t]}")
  done
  lacks="$(printf '%s\n' "${triples[@]}" | missing)"
  [ -n "$candidate" ] || [ -z "$lacks" ] || { og_err "publish-dev: no pack of $sha in ${packs#"$OG_ROOT"/} for$lacks; pack it on its own host (scripts/release.sh pack --target) and copy it here"; exit 1; }
  scripts/release.sh pack --target linux-x64
  art="$dir/.art-tools"
  rm -rf "$art"; mkdir -p "$art"
  (
    eval "$(bun scripts/build-env.ts native 1 release)"
    og_admission_acquire shared 'publish-dev.sh art tools'
    og_lock_acquire "$OG_TARGET_DIR" 'publish-dev.sh art tools'
    cargo zigbuild --locked --release -q -p og-cli --features offline-art "${ART_TOOLS[@]/#/--bin=}" --target "$TRIPLE.2.31"
  )
  for t in "${ART_TOOLS[@]}"; do cp "$OG_TARGET_DIR/$TRIPLE/release/$t" "$art/"; done
  scripts/release.sh archive "$version" --targets "$(IFS=,; echo "${triples[*]}")" --art-tools "$art"
  rm -rf "$art"
  OG_RENDERER=none bun tests/install/run.ts --from "$dir" --version "$version" --host-only --core
  for t in "${triples[@]}"; do put "$sha/$t.tar.gz" application/gzip; done
  put "$sha/art-tools-$TRIPLE.tar.gz" application/gzip
  while read -r pack; do put "$sha/$pack" application/gzip; done < <(cd "$dir/$sha" && find vfx anim -name '*.tar.gz' 2>/dev/null | sort)
  put "$sha/install.sh" text/x-shellscript
  put "$sha/install.ps1" text/plain
  put "$sha/engine-docs-v1.json" application/json
  put "$sha/build.json" application/json
fi

if [ -n "$candidate" ]; then
  og_say "publish-dev: $version is a candidate; main/latest.json stays"
  exit 0
fi

current="$(curl -fsS -H 'Cache-Control: no-cache' "$BASE/main/latest.json?t=$(date +%s%N)" 2>/dev/null | jq -r .revision || true)"
if [ -n "$current" ] && ! { git cat-file -e "$current^{commit}" 2>/dev/null && git merge-base --is-ancestor "$current" "$sha"; }; then
  og_say "publish-dev: main is $current, which $sha does not descend from; main/latest.json stays"
  exit 0
fi
mkdir -p "$dir/main"
cp "$dir/$sha/build.json" "$dir/main/latest.json"
# The list never holds a release back: one it misses joins the next, which starts from the list's newest build.
list_release() {
  local status from=()
  status="$(curl -sS --retry 3 -H 'Cache-Control: no-cache' -o "$dir/main/releases.before.json" -w '%{http_code}' "$BASE/main/releases.json?t=$(date +%s%N)")" || return 1
  case "$status" in
    200) from=(--from "$dir/main/releases.before.json") ;;
    403|404) ;; # not written yet: the bucket answers 403 for an object it does not have
    *) return 1 ;;
  esac
  bun scripts/release-history.ts "$sha" --out "$dir/main/releases.json" "${from[@]}" || return 1
  put main/releases.json application/json -H 'Cache-Control: no-cache'
}
list_release || og_err "publish-dev: main/releases.json is not updated; the next build of main catches it up"
for f in install.sh install.ps1; do curl -fsS --retry 3 -o "$dir/main/$f" "$BASE/$sha/$f"; done
put main/install.sh text/x-shellscript -H 'Cache-Control: no-cache'
put main/install.ps1 text/plain -H 'Cache-Control: no-cache'
put main/latest.json application/json -H 'Cache-Control: no-cache'
og_say "publish-dev: main is $version"
