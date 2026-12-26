deadline=$(( $(date +%s) + 700 ))
run banks '' "13.8:screenshot:b1.png;14.8:screenshot:b2.png;15.8:screenshot:b3.png;40:screenshot:b3-late.png;40.1:quit"
