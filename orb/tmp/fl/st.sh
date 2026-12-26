deadline=$(( $(date +%s) + 900 ))
for v in stone head headside; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
