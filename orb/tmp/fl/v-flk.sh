deadline=$(( $(date +%s) + 300 ))
run steep '' "0.1:steep;5:screenshot:c.png;7:screenshot:e.png;7.1:quit"
