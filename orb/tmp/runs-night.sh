deadline=$(( $(date +%s) + 900 ))
for l in sunk bank; do run $l 'night=1' "0.1:$l;0.2:pool;3.2:screenshot:pool.png;3.3:wet;4.6:screenshot:wet.png;4.7:shoal;5.6:screenshot:shoal.png;5.7:quit"; done
run none 'night=1' "0.2:pool;3.2:screenshot:pool.png;3.3:wet;4.6:screenshot:wet.png;4.7:quit"
