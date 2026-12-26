deadline=$(( $(date +%s) + 900 ))
for d in none mark depth slope cov flow foam body reflected spec through light; do ( export WDIAG=$d; run $d '' "0.1:head;1.6:screenshot:$d.png;1.7:quit" ); done
