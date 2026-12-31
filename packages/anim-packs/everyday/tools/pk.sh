#!/bin/bash
# pk.sh : bake both files into the pack and note their hashes
set -e; cd /home/user/stride; export OPENBLAS_NUM_THREADS=1; P=/home/user/workspace/repo/packages/anim-packs/everyday
py/bin/python bake2.py $P/walk.glb >/tmp/w/bake.log; py/bin/python bookaglb.py $P/run.glb >>/tmp/w/bake.log
cd $P; for f in walk run; do h=$(sha256sum $f.glb|cut -d' ' -f1); perl -0pi -e "s/(\"$f\": \{\s*\"sha256\": \")[0-9a-f]+/\${1}$h/" assets.json; done
/home/user/stride/py/bin/python /home/user/stride/phase.py .
