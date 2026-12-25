#!/bin/sh
# film.sh OG OUT STAGE name...: each sample's first two seconds on the preview's stage, 30 frames a second.
OG=$1; OUT=$2; S=$3; shift 3; mkdir -p $OUT
run() { $OG preview vfx base/$1 --stage $S --ticks $(seq -s, 1 2 $2) --no-cost --json --out $OUT/s > $OUT/$1.log 2>&1; }
for n in "$@"; do
  L=119; run $n $L || { L=$(sed -n 's/.*window of \([0-9]*\) ticks.*/\1/p' $OUT/$n.log); [ -n "$L" ] && run $n $L; } || { echo "$n FAILED"; tail -2 $OUT/$n.log; continue; }
  C=$(python3 -c "import json;print(json.load(open('$OUT/s/base/$n.json'))['columns'])"); F=$(( (L + 1) / 2 )); R=$(( (F + C - 1) / C ))
  ffmpeg -v error -y -i $OUT/s/base/$n.png -vf "untile=${C}x$R,setpts=N/30/TB" -frames:v $F -r 30 -pix_fmt yuv420p -crf 17 $OUT/$n.mp4 && echo "$n ok"
done
rm -rf $OUT/s
