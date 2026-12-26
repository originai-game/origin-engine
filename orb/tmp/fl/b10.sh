cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done10; exec > /tmp/fl/b10.log 2>&1
git checkout -q --detach water-head; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node && cp target/release/og /tmp/fl/og-hd && cp target/release/libog_host_node.so /tmp/fl/hd.node; tail -1 /tmp/sh.log
cat > /tmp/fl/hd.sh <<'EOR'
deadline=$(( $(date +%s) + 960 ))
for v in stone head headside; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
EOR
LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh hd /tmp/fl/og-hd /tmp/fl/hd.node /tmp/fl/hd.sh | tail -1; rm -rf /tmp/rtx/hd; echo DONE > /tmp/fl/done10
