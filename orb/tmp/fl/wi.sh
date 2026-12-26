deadline=$(( $(date +%s) + 960 ))
t() { local n=$1 e=$2; shift 2; for v in "$@"; do ( export FL_PACK=$e; run $n-$v "" "0.1:$v;2.6:screenshot:$v.png;2.7:quit" ); done; }
t mark mark ledge pool brink falls
for r in 1 2; do t full$r full ledge pool brink falls; t half$r '' ledge pool brink falls; done
