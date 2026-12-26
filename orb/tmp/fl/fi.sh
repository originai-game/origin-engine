deadline=$(( $(date +%s) + 1020 ))
for v in stone head headside; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
t() { local n=$1 e=$2; shift 2; for v in "$@"; do ( export FL_PACK=$e; run $n-$v "" "0.1:$v;2.6:screenshot:$v.png;2.7:quit" ); done; }
for v in ledge pool brink falls; do t base base $v; t one step1 $v; t two '' $v; done
for v in ledge pool; do t base2 base $v; t one2 step1 $v; t two2 '' $v; done
