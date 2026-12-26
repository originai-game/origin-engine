deadline=$(( $(date +%s) + 900 ))
for r in a b; do for v in pass ledge falls shoal; do run $v-$r '' "0.1:$v;2.6:screenshot:$v.png;2.7:quit"; done; done
