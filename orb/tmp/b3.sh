cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/b3.log 2>&1
for p in "water-light-3 waters-l3" "water-light-2 waters-l2" "water-falls-edge waters-l1"; do set -- $p; bash /tmp/build2.sh $1 $2; grep -E "^error" -A9 /tmp/sh.log | head -40; tail -2 /tmp/sh.log; done; git status --short | head; echo B3DONE
