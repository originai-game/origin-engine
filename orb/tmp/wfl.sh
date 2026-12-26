cd /home/user/workspace/repo; . .agents/environment
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -3 /tmp/sh.log; grep -q 'EXIT 0' /tmp/sh.log || { echo 'EXIT build failed' > /tmp/wfd/flow.err; exit 1; }
cp target/release/libog_host_node.so /tmp/w-flow.node; cp target/release/og /tmp/og-flow
cd /tmp/fallw; WF_FLOW=1 OG_RENDERER=none OG_NATIVE_ADDON=/tmp/w-flow.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine timeout 1200 /tmp/og-flow run . --no-check --headless --seed 5381 --commands "30:quit" --json > /tmp/wfd/flow.json 2> /tmp/wfd/flow.err; echo EXIT $? >> /tmp/wfd/flow.err
