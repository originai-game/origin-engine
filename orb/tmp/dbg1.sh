cd /home/user/workspace/repo; . .agents/environment
rm -f /tmp/dbg1.done; : > /tmp/sh.log
cp crates/og-env/src/river.rs /tmp/river.keep.rs; python3 -I /tmp/dumpbed.py
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node
cp /tmp/river.keep.rs crates/og-env/src/river.rs; cp /tmp/ww.keep.rs crates/og-worldgen/src/terrain/water.rs
R=$PWD; rm -rf /tmp/fw-dbg; mkdir -p /tmp/fw-dbg; cp target/release/og /tmp/og-dbg; cp target/release/libog_host_node.so /tmp/w-dbg.node
cd /tmp/fallw; ls -a > /tmp/fw-dbg/ls
RIVER_DUMP=/tmp/fw-dbg OG_RENDERER=none OG_NATIVE_ADDON=/tmp/w-dbg.node OG_ENGINE_PACKAGE=$R/packages/engine timeout 900 /tmp/og-dbg run . --no-check --headless --seed 5381 --commands "0.1:quit" --json > /tmp/fw-dbg/out 2> /tmp/fw-dbg/err
echo "EXIT $?" > /tmp/dbg1.done
