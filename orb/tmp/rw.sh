deadline=$(( $(date +%s) + 900 ))
for r in a b c; do run ledge-$r '' '0.1:ledge;2.6:screenshot:ledge.png;2.7:quit'; done
run falls-a '' '0.1:falls;2.6:screenshot:falls.png;2.7:quit'
run falls-b '' '0.1:falls;2.6:screenshot:falls.png;2.7:quit'
run shots '' '0.1:brink;1.7:pool;2.3:screenshot:pool.png;2.4:falls;3.0:screenshot:falls.png;3.1:brink;3.6:screenshot:brink.png;3.7:ledge;4.3:screenshot:ledge.png;4.4:quit'
