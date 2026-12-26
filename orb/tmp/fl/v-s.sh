deadline=$(( $(date +%s) + 700 ))
run sea '' "0.1:shore;3.9:screenshot:a.png;9:screenshot:b.png;40:screenshot:c.png;160:screenshot:d.png;160.1:quit"
