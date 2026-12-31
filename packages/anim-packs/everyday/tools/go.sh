#!/bin/bash
# go.sh : bake, cook, run both bodies with and without the lock, measure
cd /home/user/stride; export OPENBLAS_NUM_THREADS=1
[ -n "${SKIP:-}" ] || { py/bin/python bake2.py /tmp/w/rec.glb >/tmp/w/bake.log || exit 1; ./cook2.sh || exit 1; }
for h in ${HZS:-60}; do for l in 0 1; do HZ=$h LOCK=$l ./playfilm.sh style side > /tmp/w/film$l.$h 2>&1 || tail -5 /tmp/w/film$l.$h & done; wait; done
for h in ${HZS:-60}; do py/bin/python filmcheck.py /tmp/w/film0.$h /tmp/w/film1.$h; done > /tmp/w/go.out; echo ok > /tmp/w/go.done
