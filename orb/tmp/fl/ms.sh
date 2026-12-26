for v in rocks rocksb rockslow plain lip below pool; do printf "%-9s" $v; grep -E "^(main: water|og.physics.env|visual simulation) n" $1/$v.ms | sed -E 's/ n[0-9]+ p50 / /; s/ p95 /\//' | tr '\n' '|'; grep -E "^gpu frame [0-9]+ " $1/$v.ms | awk '{print $6}' | sort -n | awk '{a[NR]=$1} END{print " frame "a[int(NR/2)]}'; done
awk -F, '{print $3}' $1/clocks.csv | sort | uniq -c | sort -rn | head -3
