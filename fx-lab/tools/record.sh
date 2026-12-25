#!/bin/sh
# record.sh OG OUT name...: a clip of each fx-lab sample alone, 2 s at 1080p60.
OG=$1; OUT=$2; shift 2
for n in "$@"; do
  # Crates fly off once: those from their first throw.
  case $n in push-*) a=0.05 b=1.75;; *) a=1.7 b=3.7;; esac
  echo "0.05:row:base/$n;$a:record:start:$n.mp4:1920x1080:60;$b:record:stop;3.75:quit" > /tmp/rec-$n.txt
  $OG run ${GAME:-fx-lab} --no-check --headless --size 1920x1080 --commands-file /tmp/rec-$n.txt --out $OUT --audio null 2>&1 | grep -i "error\|invalid\|refus\|panic"
done
ls -la $OUT
