deadline=$(( $(date +%s) + 1000 ))
for v in pass pool falls shoal; do
  export COVER_OLD=1; run $v-old '' "0.1:$v;2.6:screenshot:$v.png;2.7:quit"
  unset COVER_OLD; run $v-new '' "0.1:$v;2.6:screenshot:$v.png;2.7:quit"
done
