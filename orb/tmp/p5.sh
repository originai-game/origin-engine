cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/p5.log 2>&1
V=crates/og-render/src/systems/fluids/visual_fluid.rs
cp $V /tmp/keep.vf.rs; python3 -I /tmp/diagk.py
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error|EXIT" -A7 /tmp/sh.log
cp /tmp/keep.vf.rs $V
cp target/release/og /tmp/og-f5; cp target/release/libog_host_node.so /tmp/w-f5.node
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh f5 /tmp/og-f5 /tmp/w-f5.node /tmp/runs-k-fw.sh
bash /tmp/rtx/stage2.sh k5 /tmp/og-f5 /tmp/w-f5.node /tmp/runs-k-ws.sh; echo P5DONE
