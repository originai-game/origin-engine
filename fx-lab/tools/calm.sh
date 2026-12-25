#!/bin/sh
# calm.sh OG OUT: the strobe sample as written and for a player who asked for no flashes.
for v in as-written calm; do
  c=; [ $v = calm ] && c="0.03:calm;"
  echo "${c}0.05:row:base/strobe;1.7:record:start:$v.mp4:1920x1080:60;3.4:record:stop;3.45:quit" > /tmp/calm-$v.txt
  $1 run fx-lab --no-check --headless --size 1920x1080 --commands-file /tmp/calm-$v.txt --out $2 --audio null 2>&1 | grep -i "error\|refus\|panic"
done
