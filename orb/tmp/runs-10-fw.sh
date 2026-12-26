deadline=$(( $(date +%s) + 900 ))
V="11.5:screenshot:a3.png;13.6:screenshot:b1.png;14.6:screenshot:b2.png;15.6:screenshot:b3.png;15.7:quit"
run r5 'tss=5' "$V"; run r2 'tss=2' "$V"; run r1 'tss=1' "$V"
