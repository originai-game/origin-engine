deadline=$(( $(date +%s) + 1100 ))
export OG_DIAG_FLUID=1
run banks '' "13.6:screenshot:b1.png;14.6:screenshot:b2.png;15.6:screenshot:b3.png;15.7:quit"
run still '' "0.1:screenshot:t0.1.png;1.5:screenshot:t1.5.png;4.0:quit"
for k in 0 1 2 3 4 5 6 8; do OG_DIAG_KERNEL=$k run k$k '' "2.5:quit"; done
