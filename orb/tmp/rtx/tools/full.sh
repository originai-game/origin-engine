#!/bin/bash
# full.sh NAME RUNS: bundle /tmp/rtx/NAME.tar.gz (from both.sh) with the video tools and sea, running RUNS
cd /home/user/workspace/repo; . .agents/environment; n=$1; D=/tmp/rtx/${n}f; S=/tmp/rtx/pf; rm -rf $D; mkdir $D
cp -r $S/labs $S/engine $S/job.sh $S/mux.js $S/runs-s4.sh $D/; cp /tmp/rtx/t$n/addon.node /tmp/rtx/t$n/build-id $D/; cp $2 $D/runs.sh; [ -n "$3" ] && strip -o $D/gputests $3
rm -f $D/engine/src/node/*.js
/usr/local/bin/bun build $PWD/packages/engine/src/node/run.ts $PWD/packages/engine/src/node/render.ts /tmp/rtx/k0.in/world.js /tmp/rtx/k0.in/sea.js --target bun --minify --splitting --outdir $D/engine/src/node --entry-naming '[name].[ext]' --chunk-naming 'c-[hash].[ext]' | tail -2
tar czf /tmp/rtx/${n}f.tar.gz -C $D .; rm -rf $D /tmp/rtx/$n /tmp/rtx/t$n /tmp/rtx/$n.tar.gz /tmp/rtx/t$n.tar.gz /tmp/og-$n; ls -la /tmp/rtx/${n}f.tar.gz
