#!/bin/bash
# cook the lab scene with the pack GLB of the checkout
set -eu
r=/home/user/workspace/repo; cd /home/user/stride/lab
export OG_ENGINE_PACKAGE=$r/packages/engine OG_NATIVE_ADDON=$r/target/debug/libog_host_node.so OG_TSRS=$HOME/.local/bin/tsrs
for f in walk run; do cp $r/packages/anim-packs/everyday/$f.glb scene/assets/anim/everyday/; done
cp config/* scene/; mkdir -p scene/node_modules/@origingame; ln -sfn $r/packages/engine scene/node_modules/@origingame/engine
$r/target/debug/og cook --project scene --json > /tmp/w/cook.log 2>&1 || { tail -20 /tmp/w/cook.log; exit 1; }
rm scene/og-project.json scene/project.ts
