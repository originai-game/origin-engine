#!/bin/bash
# hill.sh <real|story> <entry hill|main> <commands> [perf]
export VK_ICD_FILENAMES=/etc/vulkan/icd.d/nvidia_icd.json VK_DRIVER_FILES=/etc/vulkan/icd.d/nvidia_icd.json OG_GFX_BACKEND=vulkan XDG_RUNTIME_DIR=/tmp
unset OG_ENGINE_PACKAGE
OG=$(ls /work/repo/packages/engine/native/og.linux-x64* | head -1)
d=/work/v/$2-$1; mkdir -p $d
rsync -a --exclude .og --exclude bin --exclude '*.png' --exclude perf /work/repo/scratch-valley/ $d/
sed -i "s#src/main.ts#src/$2.ts#" $d/project.ts
if [ $1 = story ]; then sed -i 's/defineProject }/defineProject, ref }/; s/seed: 1 }/seed: 1, look: ref("base\/looks\/style") }/' $d/project.ts; else rm -f $d/content/looks/style.ts; fi
cd $d && rm -rf og-out/*.png og-out/*.mp4 && timeout 1500 $OG run . --headless --size 1920x1080 ${4:+--perf perf} --commands "$3" > run.log 2>&1; echo "$1 exit $?"; tail -${LINES_OUT:-2} run.log
mkdir -p /work/dl; for f in og-out/*.png; do [ -e $f ] && ffmpeg -y -loglevel error -i $f -q:v 3 /work/dl/$1-$(basename $f .png).jpg; done; for f in og-out/*.mp4; do [ -e $f ] && cp $f /work/dl/$1-$(basename $f); done; true
