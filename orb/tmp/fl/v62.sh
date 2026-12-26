deadline=$(( $(date +%s) + 700 ))
c='0.1:stone'; for i in 0 1 2 3 4 5 6 7 8; do c="$c;$(awk "BEGIN{printf \"%.4f\",4.5+$i/8}"):screenshot:f$i.png"; done
( export WDIAG=flat WAA=off; run flat '' "$c;5.6:quit" )
