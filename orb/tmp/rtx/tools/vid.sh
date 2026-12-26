#!/bin/bash
# vid.sh NAME RUNS: rebundle NAME.tar.gz (both.sh) with the frame server, its own fresh world.js and the muxer -> NAMEv.tar.gz
set -e; cd /home/user/workspace/repo; . .agents/environment; n=$1; D=/tmp/rtx/${n}v; rm -rf $D; mkdir $D; tar xzf /tmp/rtx/$n.tar.gz -C $D
cp /tmp/rtx/pf/mux.js $D/; cp $2 $D/runs.sh; rm -f $D/engine/src/node/*.js; mkdir -p /tmp/rtx/$n.in; cp /tmp/rtx/$n.dump/game.js /tmp/rtx/$n.in/world.js
/usr/local/bin/bun build $PWD/packages/engine/src/node/run.ts $PWD/packages/engine/src/node/render.ts /tmp/rtx/$n.in/world.js --target bun --minify --splitting --outdir $D/engine/src/node --entry-naming '[name].[ext]' --chunk-naming 'c-[hash].[ext]' | tail -1
ls $D/engine/src/node | head; tar czf /tmp/rtx/${n}v.tar.gz -C $D .; rm -rf $D /tmp/rtx/$n /tmp/rtx/t$n /tmp/rtx/$n.tar.gz /tmp/rtx/t$n.tar.gz /tmp/og-$n /tmp/w-$n.node /tmp/rtx/$n.in; ls -la /tmp/rtx/${n}v.tar.gz
