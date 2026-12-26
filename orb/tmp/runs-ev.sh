export OG_DIAG_EV=1
deadline=$(( $(date +%s) + 1200 ))
P="0.2:pool;5.9:screenshot:pool.png;6.0:wet;11.9:screenshot:wet.png;12.0:quit"
run auto 'night=1' "0.1:sunk;$P"
run inc0 'night=1' "0.05:inc0;0.1:sunk;$P"
run inc1 'night=1' "0.05:inc1;0.1:sunk;$P"
run nolamp 'night=1' "$P"
shown() { grep -a '^EV tick' "$out/auto.err" | awk -v t=$1 '{gsub(/[\[\],]/,""); if ($3==t) print}' | tail -1; }
grep -a '^EV tick' "$out/auto.err" | tail -3
for w in pool:348 wet:708; do e=$(grep -a "^EV tick ${w#*:} " "$out/auto.err" | sed 's/.*adapted \[//' | cut -d, -f3 | tr -d ' '); k=$(awk -v e=$e 'BEGIN{k=2*e+4; print int(k+(k>0?0.5:-0.5))}'); echo "$w shown $e command ev$k"; run fixed-${w%:*} 'night=1' "0.05:ev$k;0.1:sunk;$P"; done
