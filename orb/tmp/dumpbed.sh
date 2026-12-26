cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/dumpbed.log 2>&1
cp crates/og-env/src/river.rs /tmp/river.keep.rs; python3 -I /tmp/dumpbed.py
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error|EXIT" -A5 /tmp/sh.log
cp /tmp/river.keep.rs crates/og-env/src/river.rs
mkdir -p /tmp/fw-dump; rm -f /tmp/fw-dump/*
cd /tmp/fallw; RIVER_DUMP=/tmp/fw-dump OG_RENDERER=none OG_NATIVE_ADDON=/home/user/workspace/repo/target/release/libog_host_node.so OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine timeout 600 /home/user/workspace/repo/target/release/og run . --no-check --headless --seed 5381 --commands "0.1:quit" --json > /dev/null 2> /tmp/fw-dump/err; echo EXIT dump $?; ls -la /tmp/fw-dump
