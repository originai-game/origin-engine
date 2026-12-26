deadline=$(( $(date +%s) + 900 ))
for m in none foam flow mark light; do for v in pool falls; do export WDIAG=$m; run $m-$v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done; done
export WDIAG=none; run late-pool '' "0.1:pool;14:screenshot:pool.png;14.1:quit"
export WDIAG=foam; run latefoam-pool '' "0.1:pool;14:screenshot:pool.png;14.1:quit"
