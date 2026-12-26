cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done11; exec > /tmp/fl/b11.log 2>&1
rm -rf /tmp/fl/lab-r; cp -r /tmp/fl/lab-a /tmp/fl/lab-r; rm -rf /tmp/fl/lab-r/.og /tmp/fl/lab-r/og-out
python3 - <<'EOP'
s=open('/tmp/fl/stone/stone-valley.ts').read()
k="  stone(w:World){"; assert s.count(k)==1
s=s.replace(k,"  head(w:World){shot(w,pos(-0.25,10.6,-8.6),pos(-0.25,6.5,-8.3),52);},\n  near(w:World){shot(w,pos(0.35,7.9,-9.0),pos(0.95,6.4,-8.1),50);},\n"+k)
open('/tmp/fl/lab-r/src/valley.ts','w').write(s)
EOP
cat > /tmp/fl/rk.sh <<'EOR'
deadline=$(( $(date +%s) + 960 ))
for v in stone near head; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
EOR
for k in 0 1; do
git checkout -q -f --detach origin/procgen-cliff-crack
[ $k = 1 ] && { git diff water-bed-foam water-head -- crates | git apply --3way && git reset -q; git diff --stat; }
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/fl/og-rk; cp target/release/libog_host_node.so /tmp/fl/rk.node
LAB=/tmp/fl/lab-r bash /tmp/rtx/stage2.sh rk$k /tmp/fl/og-rk /tmp/fl/rk.node /tmp/fl/rk.sh | tail -3; rm -rf /tmp/rtx/rk$k
git checkout -q -f; git status --short
done; echo DONE > /tmp/fl/done11
