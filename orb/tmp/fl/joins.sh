while [ ! -f /tmp/fl/done95 ]; do sleep 2; done
exec > /tmp/fl/joins.log 2>&1; rm -f /tmp/fl/donej
cd /home/user/workspace/repo; . .agents/environment
rm -f /tmp/fl/donej; git checkout -q -f; git checkout -q -f --detach water-long-reach; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; bash /tmp/fast.sh cargo test --release -p og-runtime --lib currents; grep -E '^test |panicked|EXIT|^error' -A3 /tmp/sh.log | tail -20; python3 -I /tmp/fl/joins.py
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; grep -E "^error|EXIT" -A7 /tmp/sh.log
cp target/release/og /tmp/fl/jn/og; cp target/release/libog_host_node.so /tmp/fl/jn/a.node; git checkout -q -f; bash /tmp/fl/jn.sh; grep -E 'RIVER|JOIN' /tmp/fl/jn.log; echo d > /tmp/fl/donej; exit; cd /tmp/fallw; JOINS=1 OG_RENDERER=none OG_NATIVE_ADDON=/home/user/workspace/repo/target/release/libog_host_node.so OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine timeout 900 /home/user/workspace/repo/target/release/og run . --no-check --headless --seed 5381 --commands "0.1:quit" --json 2>&1 | grep -E "RIVER|JOIN|rror" | cut -c1-600
cd /home/user/workspace/repo; git checkout -q -f; echo d > /tmp/fl/donej
