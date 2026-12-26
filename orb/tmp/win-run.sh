cd /tmp
for w in 0 1 2 4 8; do
  WINDOW=$w /tmp/river-win scratch_angles --nocapture --test-threads 1 > /tmp/win-a$w.log 2>&1 &
  WINDOW=$w /tmp/river-win scratch_long --nocapture --test-threads 1 > /tmp/win-l$w.log 2>&1 &
  WINDOW=$w /tmp/river-win river:: --skip scratch --test-threads 1 > /tmp/win-t$w.log 2>&1 &
done; wait
for w in 0 1 2 4 8; do echo "## window $w: $(grep 'test result' /tmp/win-t$w.log)"
  grep -h "ANGLE" /tmp/win-a$w.log | sed -E 's/.*ANGLE/ANGLE/; s/want.*(down.up)/\1/'
  grep -hE "cells [0-9]+ made|^  300s|FACES|panicked" /tmp/win-l$w.log | sed -E 's/.*\.\.\. //; s/ made.*//; s/moved.*//'
done
