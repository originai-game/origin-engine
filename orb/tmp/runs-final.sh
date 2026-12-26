deadline=$(( $(date +%s) + 900 ))
for v in pass pool falls; do run $v '' "0.1:$v;2.6:screenshot:$v.png;2.7:quit"; done
deadline=$(( $(date +%s) + 900 ))
run all '' '0.1:pass;0.7:screenshot:pass.png;0.8:pool;1.6:screenshot:pool.png;1.7:ledge;2.3:screenshot:ledge.png;2.5:falls;3.1:screenshot:falls.png;3.2:shoal;3.8:screenshot:shoal.png;3.9:quit'
