deadline=$(( $(date +%s) + 900 ))
S="3:screenshot:a.png;4:screenshot:b.png;5:screenshot:c.png;6:screenshot:d.png;7:screenshot:e.png;7.1:quit"
for v in bay steep gentle; do run $v '' "0.1:$v;$S"; done
