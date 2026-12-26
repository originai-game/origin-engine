exec > /tmp/b20.log 2>&1
cd /home/user/workspace/repo; . .agents/environment
for p in "water-light-3 a" "water-lamps-2 n"; do set -- $p; git checkout -q --detach $1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -n 1 /tmp/sh.log
cp target/release/og /tmp/og-l$2; cp target/release/libog_host_node.so /tmp/w-l$2.node; done
echo B20DONE
