#!/usr/bin/env bash
# Publishes this checkout's HEAD, a commit on origin/main, as the
# development build x.y.z+<sha> to the engine builds bucket, unsigned:
#
#   scripts/publish-dev.sh [--candidate]
#
# With --candidate main/latest.json stays, so only a project that pins
# x.y.z+<sha> gets the build; a later run without it moves main there.
#
# It packs linux-x64 (scripts/release.sh pack), builds the offline art tools
# against the same glibc 2.31, archives x.y.z+<sha> with them
# (scripts/release-dist.ts writes the files and build.json), runs the
# install test, then uploads, each object public-read:
#
#   <sha>/x86_64-unknown-linux-gnu.tar.gz             the engine archive
#   <sha>/art-tools-x86_64-unknown-linux-gnu.tar.gz   og-paint, og-rig2d, og-materials and
#                                                     og-projection at its root
#                                                     (scripts/install-tools.sh --offline-art --from <dir>)
#   <sha>/install.sh                                  this commit's launcher installer
#   <sha>/engine-docs-v1.json                         API entries from this commit's packed knowledge
#   <sha>/build.json                                  {version, revision, builtAt, targets, installer, artTools, docs},
#                                                     written after the files it names; the launcher installs an
#                                                     x.y.z+<sha> pin through it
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

mkdir -p "$dir/$sha"
if curl -fsS -o "$dir/$sha/build.json" "$BASE/$sha/build.json" 2>/dev/null; then
  og_say "publish-dev: $version is already published"
else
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
  scripts/release.sh archive "$version" --art-tools "$art"
  rm -rf "$art"
  OG_RENDERER=none bun tests/install/run.ts --from "$dir" --version "$version" --host-only --core
  put "$sha/$TRIPLE.tar.gz" application/gzip
  put "$sha/art-tools-$TRIPLE.tar.gz" application/gzip
  put "$sha/install.sh" text/x-shellscript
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
put main/latest.json application/json -H 'Cache-Control: no-cache'
og_say "publish-dev: main is $version"
