deadline=$(( $(date +%s) + 1500 ))
s() { local n=$1; shift; for v in "$@"; do run $n-$v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done; }
for r in 1 2; do ( export WCOL=1; s col$r pool falls brink ledge ); s none$r pool falls brink ledge; done
