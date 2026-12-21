#!/usr/bin/env bash
# Fetches the MuJoCo release og-mujoco opens (the version of
# third_party/mujoco's headers), its checksum pinned, into
# ~/.cache/og/mujoco/mujoco-<version>, where og-mujoco looks without
# MUJOCO_DIR. Linux x86_64.
set -euo pipefail
version=3.11.0
sha=681a9353b296a06682e9e757d6d21ab7a0a5a5bdb218a1c05cb9a38536817c79
dest="${HOME}/.cache/og/mujoco"
if [[ -f "$dest/mujoco-$version/lib/libmujoco.so.$version" ]]; then
  echo "$dest/mujoco-$version"
  exit 0
fi
mkdir -p "$dest"
tgz="$dest/mujoco-$version-linux-x86_64.tar.gz"
curl -fsSL -o "$tgz" "https://github.com/google-deepmind/mujoco/releases/download/$version/mujoco-$version-linux-x86_64.tar.gz"
echo "$sha  $tgz" | sha256sum -c --quiet -
tar -xzf "$tgz" -C "$dest"
rm "$tgz"
echo "$dest/mujoco-$version"
