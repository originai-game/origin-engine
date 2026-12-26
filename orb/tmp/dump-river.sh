cd /home/user/workspace/repo; . .agents/environment
bash /tmp/water-diag/build.sh rd
rm -rf /tmp/river-dump; mkdir /tmp/river-dump
cd /tmp/world-study && RIVER_DUMP=/tmp/river-dump OG_NATIVE_ADDON=/tmp/w-rd.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_RENDERER=none timeout 600 /tmp/og-rd run . --headless --seed 5381 --commands 0.05:quit --json 2>&1 | tail -1 | cut -c1-150
cp /tmp/river.keep.rs /home/user/workspace/repo/crates/og-env/src/river.rs
ls -la /tmp/river-dump; for f in /tmp/river-dump/*; do echo $f; grep "^S" $f | head -40; grep "^G" $f; done; cd /home/user/workspace/repo; git status --short; echo DUMPED
