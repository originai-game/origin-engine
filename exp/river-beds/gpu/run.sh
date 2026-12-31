#!/bin/bash
# run.sh <tree> <real|story> <hill|main|town> <out name> <commands> [perf]
export VK_ICD_FILENAMES=/etc/vulkan/icd.d/nvidia_icd.json VK_DRIVER_FILES=/etc/vulkan/icd.d/nvidia_icd.json OG_GFX_BACKEND=vulkan XDG_RUNTIME_DIR=/tmp
unset OG_ENGINE_PACKAGE
OG=$(ls /work/tree/$1/packages/engine/native/og.linux-x64* | head -1)
d=/work/v/$1-$3-$2; mkdir -p $d /work/dl
rsync -a --exclude .og --exclude bin --exclude '*.png.out' --exclude perf /work/repo/scratch-valley/ $d/
sed -i "s#src/main.ts#src/$3.ts#" $d/project.ts
if [ $2 = story ]; then sed -i 's/defineProject }/defineProject, ref }/; s/seed: 1 }/seed: 1, look: ref("base\/looks\/style") }/' $d/project.ts; else rm -f $d/content/looks/style.ts; fi
bash /work/style.sh $d
cd $d && rm -rf og-out/*.png og-out/*.mp4 && timeout 1500 $OG run . --headless --size 1920x1080 ${6:+--perf perf} --commands "$5" > run.log 2>&1; echo "$1 $2 $4 exit $?"; grep -iE "error|panic|stale" run.log | head -8
for f in og-out/*.png og-out/*.mp4; do [ -e $f ] && cp $f /work/dl/$4-$(basename $f); done
[ -n "$6" ] && sed -n '/^gpu frame/p;/^triangles/p' perf/perf.txt; true
