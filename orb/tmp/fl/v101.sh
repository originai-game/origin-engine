deadline=$(( $(date +%s) + 700 ))
run ebb '' "0.1:shore;3.9:screenshot:a.png;8.5:screenshot:b.png;40:screenshot:c.png;160:screenshot:d.png;160.1:quit"
run ebblow '' "0.1:low;3.9:screenshot:a.png;8.5:screenshot:b.png;8.6:quit"
