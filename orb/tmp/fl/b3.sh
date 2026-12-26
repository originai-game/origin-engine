cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done3; exec > /tmp/fl/b3.log 2>&1
git checkout -q --detach water-bed-foam; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
python3 /tmp/fl/diag.py $PWD && bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; cp target/release/og /tmp/fl/og2; cp target/release/libog_host_node.so /tmp/fl/w2.node
echo 'deadline=$(( $(date +%s) + 600 )); for v in falls pool ledge brink; do run foam-$v "" "0.1:$v;2.6:screenshot:$v.png;2.7:quit"; done' > /tmp/fl/runs2.sh
bash /tmp/rtx/stage2.sh fl2 /tmp/fl/og2 /tmp/fl/w2.node /tmp/fl/runs2.sh | tail -3; rm -rf /tmp/rtx/fl2; git checkout -q -- crates; git status --short; echo DONE > /tmp/fl/done3
