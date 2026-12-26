cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship4.log 2>&1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo "gen $?"
cargo build --release -p og-cli -p og-host-node > /tmp/build-y2.log 2>&1 || { echo "BUILD FAILED"; tail -20 /tmp/build-y2.log; exit 1; }
cp target/release/og /tmp/og-y2; cp target/release/libog_host_node.so /tmp/w-y2.node
bash /tmp/rtx/stage2.sh wy2 /tmp/og-y2 /tmp/w-y2.node /tmp/runs-y-ws.sh; rm -rf /tmp/rtx/wy2
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy2 /tmp/og-y2 /tmp/w-y2.node /tmp/runs-y-shots.sh
cp /tmp/og-y2 /tmp/keep-og; cp /tmp/w-y2.node /tmp/keep-node
bash /tmp/rtx/tools/vid.sh fy2 /tmp/runs-y-fw.sh; echo SHIP4DONE
