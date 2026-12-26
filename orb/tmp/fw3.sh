cd /home/user/workspace/repo; . .agents/environment
python3 -I /tmp/fallprobe2.py; bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -12 /tmp/sh.log; cp target/release/libog_host_node.so /tmp/w-fp.node; cp target/release/og /tmp/og-fw; git restore crates
rm -rf /tmp/fallw/cooked
cd /tmp/fallw; OG_NATIVE_ADDON=/tmp/w-fp.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine PATH=/usr/local/bin:$PATH OG_RENDERER=none timeout 400 /tmp/og-fw run . --no-check --headless --commands 2:quit --json > /tmp/fallrun.log 2>&1
cd /home/user/workspace/repo; bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -2 /tmp/sh.log; cp target/release/libog_host_node.so /tmp/w-fw.node; cp target/release/og /tmp/og-fw; echo FW3DONE
