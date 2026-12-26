deadline=$(( $(date +%s) + 900 ))
for v in head headside stone ledge pool brink falls shoal; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
