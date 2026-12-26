deadline=$(( $(date +%s) + 900 ))
s() { local n=$1; shift; for v in "$@"; do run $n-$v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done; }
s t1 pool falls brink stone shoal ledge
