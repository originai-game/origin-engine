exec > /tmp/fl/b160.log 2>&1; rm -f /tmp/fl/done160
cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/rtx/{du-t,ds-t,ti-t}.tar.gz
for p in "dive-3 w1" "water-dive w2" "water-bubbles w3"; do set -- $p
git checkout -q -f --detach $1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-w; cp target/release/libog_host_node.so /tmp/fl/w.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh $2 /tmp/fl/og-w /tmp/fl/w.node /tmp/fl/v-bub.sh | grep -E "tar.gz|build id" | cut -c1-160; rm -rf /tmp/rtx/$2.dump /tmp/rtx/$2; done
. /tmp/fl/bfn.sh; b water-bubbles og-render "--lib" bn; strip -o /tmp/rtx/bu/new /tmp/fl/bn; rm -f /tmp/rtx/bu/old
printf '#!/bin/bash\nout="$GPU_JOB_OUTPUT_DIR"; exec > "$out/log.txt" 2>&1\n./new fluid --include-ignored --nocapture --test-threads 1\nexit 0\n' > /tmp/rtx/bu/job.sh; tar czf /tmp/rtx/bu.tar.gz -C /tmp/rtx/bu .; echo d > /tmp/fl/done160
