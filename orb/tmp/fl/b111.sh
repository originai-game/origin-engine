while [ ! -f /tmp/fl/donec ]; do sleep 2; done; cp /tmp/sh.log /tmp/fl/ut1.log
rm -f /tmp/fl/done111; exec > /tmp/fl/b111.log 2>&1
cd /home/user/workspace/repo; . .agents/environment
for n in 2ccb084cd8:base shore-diag:diag; do
  git checkout -q -f; git checkout -q -f --detach ${n%%:*}; git log --oneline -1
  OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo "gen $?"
  bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
  cp target/release/og /tmp/fl/og-${n#*:}; cp target/release/libog_host_node.so /tmp/fl/${n#*:}.node
  # what the packing bundles beside the addon belongs to this checkout
  [ -f /tmp/fl/pack-${n#*:}.sh ] && bash /tmp/fl/pack-${n#*:}.sh
done; echo d > /tmp/fl/done111
