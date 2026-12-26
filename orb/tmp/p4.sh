cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/p4.log 2>&1
V=crates/og-render/src/systems/fluids/visual_fluid.rs; C=crates/og-render/src/fields/scene_colliders.rs
cp $V /tmp/keep.vf.rs; cp $C /tmp/keep.sc.rs; python3 -I /tmp/diagfl.py
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error|EXIT" -A7 /tmp/sh.log
cp /tmp/keep.vf.rs $V; cp /tmp/keep.sc.rs $C
cp target/release/og /tmp/og-f4; cp target/release/libog_host_node.so /tmp/w-f4.node
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh f4 /tmp/og-f4 /tmp/w-f4.node /tmp/runs-fw4.sh; echo P4DONE
