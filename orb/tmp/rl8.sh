deadline=$(( $(date +%s) + 1300 ))
L='0.1:ledge;2.6:screenshot:ledge.png;2.7:quit'
for r in a b; do for v in 0 1 2 3 4 5 6; do export OG_DIAG=$v; run ledge-v$v$r '' "$L"; done; done
V='0.1:brink;1.7:pool;2.3:screenshot:pool.png;2.4:falls;3.0:screenshot:falls.png;3.1:brink;3.6:screenshot:brink.png;3.7:quit'
for v in 0 4 6; do export OG_DIAG=$v; run shots-v$v '' "$V"; done
