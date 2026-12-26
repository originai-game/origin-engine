deadline=$(( $(date +%s) + 700 ))
export OG_DIAG_FLUID=1
run pass '' "0.1:pass;2.6:screenshot:pass.png;3.0:quit"
OG_DIAG_VF=atom run atom '' "0.1:pass;3.0:quit"
OG_DIAG_VF=leaf run leaf '' "0.1:pass;3.0:quit"
for k in 1 2 3 5; do OG_DIAG_KERNEL=$k run k$k '' "0.1:pass;2.5:quit"; done
