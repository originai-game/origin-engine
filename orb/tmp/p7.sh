cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/p7.log 2>&1
V=crates/og-render/src/systems/fluids/visual_fluid.rs
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error|EXIT" -A7 /tmp/sh.log
cp /tmp/keep.vf.rs $V
cp target/release/og /tmp/og-g7; cp target/release/libog_host_node.so /tmp/w-g7.node
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh g7 /tmp/og-g7 /tmp/w-g7.node /tmp/runs-w-fw.sh
bash /tmp/rtx/stage2.sh h7 /tmp/og-g7 /tmp/w-g7.node /tmp/runs-w-ws.sh; echo P7DONE
