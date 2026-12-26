: > /tmp/wl.log
until grep -q Y3 /tmp/y3.log; do sleep 3; done
bash /tmp/build2.sh water-light-2 waters-new; tail -2 /tmp/sh.log >> /tmp/wl.log
bash /tmp/build2.sh water-light-2~1 waters-four; tail -2 /tmp/sh.log >> /tmp/wl.log
bash /tmp/build2.sh water-light-2~2 waters-mid; tail -2 /tmp/sh.log >> /tmp/wl.log
bash /tmp/build2.sh water-lip-bed waters-old; tail -2 /tmp/sh.log >> /tmp/wl.log; echo WLDONE >> /tmp/wl.log
