#!/bin/bash
# stage.sh <name> <og> <addon> <runs file>: the world-study bundle for a rented GPU, in /tmp/rtx/<name>.tar.gz
set -e
. /home/user/workspace/repo/.agents/environment
s=/tmp/rtx/$1; og=$2; addon=$3; runs=$4; pkg=/home/user/workspace/repo/packages/engine; lab=${LAB:-/tmp/world-study}
rm -rf $s $s.in $s.tar.gz $s.dump; mkdir -p $s/labs/world $s/engine/src/node $s/engine/knowledge/scripts $s.in
(cd $lab && PATH=/tmp/fakebun:$PATH DUMP=$s.dump OG_NATIVE_ADDON=$addon OG_ENGINE_PACKAGE=$pkg OG_RENDERER=none timeout 300 $og run . $NOCHECK --headless --seed 5381 --commands 0.1:quit --json | tail -1 | cut -c1-200)
cat $s.dump/args; cp $s.dump/game.js $s.in/world.js
/usr/local/bin/bun build $pkg/src/node/run.ts $s.in/world.js --target bun --minify --splitting --outdir $s/engine/src/node --entry-naming '[name].[ext]' --chunk-naming 'c-[hash].[ext]' >/dev/null
for f in project-output string-tables; do /usr/local/bin/bun build $pkg/../knowledge/scripts/$f.ts --target bun --minify --outfile $s/engine/knowledge/scripts/$f.js >/dev/null; mv $s/engine/knowledge/scripts/$f.js $s/engine/knowledge/scripts/$f.ts; done
strings -n 64 $addon | grep -oE '^[0-9a-f]{64}$' | sort -u > $s.ids || true
sed -n 's/.*HOST_BUILD_ID = "\(.*\)";/\1/p' $pkg/src/build-identity.ts > $s/build-id
echo "build id $(cat $s/build-id), in addon: $(strings -n 64 $addon | grep -c $(cat $s/build-id))"
strip -o $s/addon.node $addon
cp /tmp/rtx/job.sh $s/job.sh; cp $runs $s/runs.sh; chmod +x $s/job.sh
cp -r $lab/cooked $lab/og-project.json $s/labs/world/
for f in project strings; do sed "s#$lab#@ROOT@#g" $s.dump/$f.json > $s/labs/world/$f.json; done
tar czf $s.tar.gz -C $s .
du -sb $s; ls -la $s.tar.gz; rm -rf $s.in
