deadline=$(( $(date +%s) + 1900 ))
one() { WVAR=$1 run $2-$1$3 '' "0.1:$2;4.6:screenshot:$2.png;4.7:quit"; }
for w in base surf still int2 int4 norun nocrest noblur; do one $w stone; done
one base stone 2
for v in shoal pool brink; do for w in base int2 int4 surf; do one $w $v; done; done
