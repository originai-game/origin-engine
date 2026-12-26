V='0.1:brink;1.7:pool;2.3:screenshot:pool.png;2.4:falls;3.0:screenshot:falls.png;3.1:brink;3.6:screenshot:brink.png;3.7:ledge;4.3:screenshot:ledge.png;4.4:quit'
run head '' "$V"
for k in 1 2 3; do export OG_DIAG=$k; run v$k '' "$V"; done; unset OG_DIAG
