V='0.1:pool;0.9:screenshot:pool.png;1.0:falls;1.6:screenshot:falls.png;1.7:brink;2.2:screenshot:brink.png;2.3:falls;3.1:screenshot:falls2.png;3.2:quit'
run all '' "$V"
for k in 1 2 3; do export OG_DIAG=$k; run v$k '' "$V"; done; unset OG_DIAG
