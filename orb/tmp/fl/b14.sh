bash /tmp/fl/b12.sh; cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done14; exec > /tmp/fl/b14.log 2>&1
D=crates/og-render/src/systems/fluids; cp /tmp/fl/f-{mark,full,base,step1}.wgsl $D/; python3 /tmp/fl/diag4.py $PWD && bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node && cp target/release/og /tmp/fl/og-fi && cp target/release/libog_host_node.so /tmp/fl/fi.node; tail -1 /tmp/sh.log; git checkout -q -- crates; rm -f $D/f-*.wgsl; git status --short
cat > /tmp/fl/fi.sh <<'EOR'
deadline=$(( $(date +%s) + 1020 ))
for v in stone head headside; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
t() { local n=$1 e=$2; shift 2; for v in "$@"; do ( export FL_PACK=$e; run $n-$v "" "0.1:$v;2.6:screenshot:$v.png;2.7:quit" ); done; }
for v in ledge pool brink falls; do t base base $v; t one step1 $v; t two '' $v; done
for v in ledge pool; do t base2 base $v; t one2 step1 $v; t two2 '' $v; done
EOR
LAB=/tmp/fl/lab-a bash /tmp/rtx/stage2.sh fi /tmp/fl/og-fi /tmp/fl/fi.node /tmp/fl/fi.sh | tail -2; rm -rf /tmp/rtx/fi; echo DONE > /tmp/fl/done14
