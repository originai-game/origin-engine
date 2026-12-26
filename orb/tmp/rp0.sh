deadline=$(( $(date +%s) + 1200 ))
for r in a b; do for v in ledge pool falls; do run $v-$r '' "0.1:$v;2.6:screenshot:$v.png;2.7:quit"; done; done
run brink '' '0.1:brink;1.9:screenshot:brink.png;2.0:quit'
