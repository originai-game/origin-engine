cd /home/user/workspace/repo; . .agents/environment
rm -f /tmp/db3.done; cp crates/og-env/src/river.rs /tmp/river.keep.rs; python3 -I /tmp/dumpbed.py
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node
cp /tmp/river.keep.rs crates/og-env/src/river.rs
R=$PWD; cp target/release/og /tmp/og-rd; cp target/release/libog_host_node.so /tmp/w-rd.node
mkdir -p /tmp/fw-dump3; rm -f /tmp/fw-dump3/*; cd /tmp/fallw
RIVER_DUMP=/tmp/fw-dump3 OG_RENDERER=none OG_NATIVE_ADDON=/tmp/w-rd.node OG_ENGINE_PACKAGE=$R/packages/engine timeout 900 /tmp/og-rd run . --no-check --headless --seed 5381 --commands "0.1:quit" --json > /dev/null 2> /tmp/fw-dump3.err
python3 -I /tmp/hang.py /tmp/fw-dump3 > /tmp/db3.done 2>&1; echo FIN >> /tmp/db3.done
