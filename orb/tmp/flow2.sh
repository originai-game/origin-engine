cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/flow2.log 2>&1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh | tail -1
bash /tmp/fast.sh cargo test --release -p og-env --lib river; grep -E "test result|panicked|^error" -A4 /tmp/sh.log
cp crates/og-env/src/river.rs /tmp/river.keep.rs; python3 -I /tmp/diag.py
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error|EXIT" -A5 /tmp/sh.log
cp /tmp/river.keep.rs crates/og-env/src/river.rs
cp target/release/og /tmp/og-flow; cp target/release/libog_host_node.so /tmp/w-flow.node; echo BUILT
cd /tmp/fallw; WF_FLOW=1 OG_RENDERER=none OG_NATIVE_ADDON=/tmp/w-flow.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine timeout 1200 /tmp/og-flow run . --no-check --headless --seed 5381 --commands "60:quit" --json > /tmp/wfd/flow.json 2> /tmp/wfd/flow.err; echo EXIT flow $?
