deadline=$(( $(date +%s) + 900 ))
for v in pass pool falls; do run $v '' "0.1:$v;2.6:screenshot:$v.png;2.7:quit"; done
