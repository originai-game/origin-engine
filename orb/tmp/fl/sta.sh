deadline=$(( $(date +%s) + 900 ))
for v in stone head headside falls pool ledge brink; do run $v '' "0.1:$v;2.6:screenshot:$v.png;4.6:screenshot:$v-late.png;4.7:quit"; done
