RIVER="0.1:rocks;3.9:screenshot:a.png;4:f1;4.5:f2;5:f3;5.5:f4;6:f5;6.5:f6;7:f7;7.5:f8;9:screenshot:b.png;40:screenshot:c.png;160:screenshot:d.png;160.1:quit"
deadline=$(( $(date +%s) + 700 ))
run river '' "$RIVER"
