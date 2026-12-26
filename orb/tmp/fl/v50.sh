deadline=$(( $(date +%s) + 1500 ))
s() { local n=$1 v=$2; run $n-$v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; }
for v in pool brink; do
s wet $v; WDIAG=mark s mark $v; WDRY=1 s dry $v
WDRY=1 WNOROCK=1 s norock $v; WDRY=1 WNOCLIFF=1 s nocliff $v; WDRY=1 WNOBOULD=1 s nobould $v
WDRY=1 WNOROCK=1 WNOCLIFF=1 WNOBOULD=1 s bare $v
done
