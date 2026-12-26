deadline=$(( $(date +%s) + 900 ))
export OG_DIAG_FLUID=1
run pass '' "0.1:pass;3.0:quit"
for k in 0 1 2 3 4 5 6 8; do OG_DIAG_KERNEL=$k run k$k '' "0.1:pass;2.5:quit"; done
