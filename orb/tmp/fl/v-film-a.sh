deadline=$(( $(date +%s) + 700 ))
for v in stone shoal pool brink; do run $v '' "0.1:$v;5:screenshot:a.png;5.1:quit"; done
