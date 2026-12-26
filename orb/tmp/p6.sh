cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/p6.log 2>&1
V=crates/og-render/src/systems/fluids/visual_fluid.rs
cp $V /tmp/keep.vf.rs; python3 -I /tmp/diagv.py
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error|EXIT" -A7 /tmp/sh.log
cp /tmp/keep.vf.rs $V
cp target/release/og /tmp/og-g6; cp target/release/libog_host_node.so /tmp/w-g6.node
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh g6 /tmp/og-g6 /tmp/w-g6.node /tmp/runs-v-fw.sh
bash /tmp/rtx/stage2.sh h6 /tmp/og-g6 /tmp/w-g6.node /tmp/runs-v-ws.sh; echo P6DONE
