if [ -n "$DRY" ]; then
deadline=$(( $(date +%s) + 700 ))
for v in pool brink; do
WDRY=1 run $v-dry '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"
WDRY=1 WNOROCK=1 run $v-norock '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"
done
else
deadline=$(( $(date +%s) + 400 ))
for v in stone shoal; do run $v '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
fi
