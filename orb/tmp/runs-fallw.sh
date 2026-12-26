deadline=$(( $(date +%s) + 900 ))
run still '' "0.1:screenshot:t0.1.png;0.5:screenshot:t0.5.png;1.5:screenshot:t1.5.png;2.5:quit"
c=''; for t in 3.5 5.0 5.5 6.0 6.25 6.5 6.75 7.0 7.25 7.5 7.9 9.5 9.75 10.0 10.5 11.0; do c="$c$t:screenshot:t$t.png;"; done
run walk '' "${c}11.1:quit"
