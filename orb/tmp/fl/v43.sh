deadline=$(( $(date +%s) + ${LIMIT:-1100} ))
for v in stone shoal; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
WAA=off run stone-noaa '' "0.1:stone;4.6:screenshot:stone.png;4.7:quit"
[ -n "$SHORT" ] || for v in pool brink headside head falls ledge; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
