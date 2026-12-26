deadline=$(( $(date +%s) + 900 ))
V='0.1:pass;0.7:screenshot:pass.png;0.8:pool;1.6:screenshot:pool.png;2.5:falls;3.1:screenshot:falls.png;3.2:shoal;3.8:screenshot:shoal.png;3.9:quit'
run g6 'tss=6' "$V"; run g2 'tss=2' "$V"; run g1 'tss=1' "$V"
