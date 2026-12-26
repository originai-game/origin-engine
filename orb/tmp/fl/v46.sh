deadline=$(( $(date +%s) + 1300 ))
for v in stone shoal; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"
for w in n2 n4 n6 n8; do WAA=off WVAR=$w run $v-$w '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done; done
for v in pool brink headside head falls ledge; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
