deadline=$(( $(date +%s) + 960 ))
for v in stone head headside ledge pool brink falls shoal; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
