#!/bin/bash
# play.sh MODE VIEW ; env as in the old lab
set -eu
r=/home/user/workspace/repo; pkg=$r/packages/engine; root=/home/user/stride/lab/scene
export OG_NATIVE_ADDON=/tmp/w/host.node OG_ENGINE_PACKAGE=$pkg OG_GFX_BACKEND=vulkan XDG_RUNTIME_DIR=/tmp
cp -u $r/target/debug/libog_host_node.so /tmp/w/host.node
export OG_ENGINE_BUILD=$(bun -e 'console.log(require(process.env.OG_NATIVE_ADDON).og_node_build())')
export OG_PRELOADED_PROJECT_JSON="{\"root\":\"$root\",\"data\":{\"dependencies\":[],\"engine\":\"0.1.1\",\"input\":{\"entry\":\"src/main.ts\",\"id\":\"stride\",\"name\":\"Stride\",\"seed\":1,\"tick\":60},\"ok\":true,\"publish\":{},\"startup\":{\"profile\":\"3d\",\"seed\":1,\"tick\":60}}}" OG_PRELOADED_STRINGS_JSON="{\"root\":\"$root\",\"data\":[]}"
export MODE=$1 VIEW=${2:-front} PROBE=1
exec bun $pkg/src/node/run.ts --entry $root/src/film.ts --root $root --headless --size 960x800 --commands "wait:${LEN:-18};quit" --out /tmp/w/out --no-render
