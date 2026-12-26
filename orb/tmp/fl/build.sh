cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done
git checkout -q --detach water-lamps-3 || exit 1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
python3 /tmp/fl/diag.py $PWD && bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node && cp target/release/og /tmp/fl/og && cp target/release/libog_host_node.so /tmp/fl/w.node
echo "done $?" > /tmp/fl/done
