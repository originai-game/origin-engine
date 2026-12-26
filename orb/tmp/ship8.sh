cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship8.log 2>&1
git apply /tmp/airdiag.patch && echo diag
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/og-y6; cp target/release/libog_host_node.so /tmp/w-y6.node
git apply -R /tmp/airdiag.patch; git status --short | head
bash /tmp/rtx/stage2.sh wy6 /tmp/og-y6 /tmp/w-y6.node /tmp/runs-8-ws.sh; rm -rf /tmp/rtx/wy6
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy6 /tmp/og-y6 /tmp/w-y6.node /tmp/runs-8-fw.sh; rm -rf /tmp/rtx/fy6
ls -la /tmp/rtx/{wy6,fy6}.tar.gz; echo SHIP8DONE
