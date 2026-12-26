deadline=$(( $(date +%s) + 900 ))
export OG_DIAG_FLUID=1
run still '' "0.1:screenshot:t0.1.png;1.5:screenshot:t1.5.png;4.0:quit"
run banks '' "13.6:screenshot:b1.png;14.6:screenshot:b2.png;15.6:screenshot:b3.png;15.7:quit"
OG_DIAG_VF=atom run atom '' "3.0:quit"
OG_DIAG_VF=leaf run leaf '' "3.0:quit"
for k in 1 2 3 5; do OG_DIAG_KERNEL=$k run k$k '' "2.5:quit"; done
