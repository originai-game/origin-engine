deadline=$(( $(date +%s) + 600 ))
SIZE=3840x2160 run falls4k '' "0.1:falls;2.7:quit"
run falls '' "0.1:falls;2.7:quit"
run all '' '0.1:pass;0.7:screenshot:pass.png;0.8:pool;1.6:screenshot:pool.png;1.7:ledge;2.3:screenshot:ledge.png;2.5:falls;3.1:screenshot:falls.png;3.2:shoal;3.8:screenshot:shoal.png;3.9:quit'
