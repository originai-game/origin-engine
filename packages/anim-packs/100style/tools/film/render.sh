#!/bin/bash
# film.sh VIEW NAME [ENV=..]
set -eu; cd "$(dirname "$0")"; d=$PWD; pkg=$d/pkg/packages/engine; root=$d/scene; view=$1 name=$2; shift 2
mkdir -p $root/node_modules/@origingame out; ln -sfn $pkg $root/node_modules/@origingame/engine
export OG_NATIVE_ADDON=$d/host.node OG_ENGINE_PACKAGE=$pkg OG_GFX_BACKEND=vulkan XDG_RUNTIME_DIR=/tmp
export OG_ENGINE_BUILD=$(bun -e 'console.log(require(process.env.OG_NATIVE_ADDON).og_node_build())')
export OG_PRELOADED_PROJECT_JSON="{\"root\":\"$root\",\"data\":{\"dependencies\":[],\"engine\":\"0.1.1\",\"input\":{\"entry\":\"src/film.ts\",\"id\":\"stride\",\"name\":\"Stride\",\"seed\":1,\"tick\":60},\"ok\":true,\"publish\":{},\"startup\":{\"profile\":\"3d\",\"seed\":1,\"tick\":60}}}" OG_PRELOADED_STRINGS_JSON="{\"root\":\"$root\",\"data\":[]}"
for a in "$@"; do case $a in LEN=*) export "$a";; esac; done
export MODE=style VIEW=$view HZ=60
exec env "$@" bun $pkg/src/node/run.ts --entry $root/src/film.ts --root $root --headless --size 1280x720 --commands "wait:0.1;record:start:$name.mp4:1280x720:60;wait:${LEN:-17.4};record:stop;quit" --out $d/out
