while ! grep -q ALLDONE /tmp/t1.log; do sleep 3; done
cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/t2.log
{ OG_GEN_API_FORCE=1 bash scripts/gen-api.sh; echo "EXIT gen $?"
cargo build --release -p og-cli -p og-host-node; echo "EXIT build $?"
cp target/release/libog_host_node.so /tmp/w-fw.node; cp target/release/og /tmp/og-fw
cargo test --release -p og-worldgen; echo "EXIT worldgen $?"
echo ALLDONE; } > /tmp/t2.log 2>&1
