deadline=$(( $(date +%s) + 700 ))
for v in falls brink ledge pool shoal stone; do run s-$v '' "0.1:$v;5:screenshot:$v-a.png;5.5:screenshot:$v-b.png;12:screenshot:$v-c.png;12.1:quit"; done
