deadline=$(( $(date +%s) + 600 ))
for v in head stone near; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
