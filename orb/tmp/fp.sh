cd /home/user/workspace/repo; python3 -I /tmp/fallprobe.py; git diff --stat; bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node
grep -q 'EXIT 0' /tmp/sh.log && cp target/release/libog_host_node.so /tmp/w-fp.node && cp target/release/og /tmp/og-fp; git restore crates
cd /tmp/fallw; export OG_NATIVE_ADDON=/tmp/w-fp.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine PATH=/usr/local/bin:$PATH OG_RENDERER=none
timeout 100 /tmp/og-fp run . --no-check --headless --commands 0.1:quit > /tmp/fallrun.log 2>&1; echo FPDONE >> /tmp/fallrun.log
