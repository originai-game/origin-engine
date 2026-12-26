exec > /tmp/fl/pper.log 2>&1; rm -f /tmp/fl/donepp; cd /home/user/workspace/repo; . .agents/environment; git checkout -q -f --detach foam-diag; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error" -A8 /tmp/sh.log | head -30
cp target/release/og /tmp/fl/og-fd; cp target/release/libog_host_node.so /tmp/fl/fd.node
NOCHECK=--no-check LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh per /tmp/fl/og-fd /tmp/fl/fd.node /tmp/fl/v-per.sh | grep -E "tar.gz|build id"; rm -rf /tmp/rtx/per /tmp/rtx/per.dump; echo d > /tmp/fl/donepp
