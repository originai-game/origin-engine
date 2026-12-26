cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done8; exec > /tmp/fl/b8.log 2>&1
git checkout -q --detach water-draw; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
D=crates/og-render/src/systems/fluids; cp /tmp/fl/f-*.wgsl $D/; python3 /tmp/fl/diag2.py $PWD && bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node && cp target/release/og /tmp/fl/og-pk && cp target/release/libog_host_node.so /tmp/fl/pk.node; tail -1 /tmp/sh.log; git checkout -q -- crates; rm -f $D/f-*.wgsl; git status --short; echo DONE > /tmp/fl/done8
