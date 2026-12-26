deadline=$(( $(date +%s) + 600 )); for v in falls pool ledge brink; do run foam-$v "" "0.1:$v;2.6:screenshot:$v.png;2.7:quit"; done
