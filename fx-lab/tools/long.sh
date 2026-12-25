#!/bin/sh
# long.sh OG OUT STAGE LAST FLAGS name...: ticks 1 to LAST of each effect on the preview's stage, 30 frames a second.
OG=$1; OUT=$2; S=$3; LAST=$4; FL=$5; shift 5; mkdir -p $OUT
for n in "$@"; do
  b=$(basename $n); rm -rf $OUT/f; mkdir -p $OUT/f; k=0; from=1
  while [ $from -le $LAST ]; do
    to=$((from + 118)); [ $to -gt $LAST ] && to=$LAST
    $OG preview vfx base/$n --stage $S $FL --ticks $(seq -s, $from 2 $to) --no-cost --json --out $OUT/s > $OUT/$b.log 2>&1 || { echo "$n FAILED"; tail -3 $OUT/$b.log; break; }
    C=$(python3 -c "import json;print(json.load(open('$OUT/s/base/$n.json'))['columns'])"); F=$(( (to - from) / 2 + 1 )); R=$(( (F + C - 1) / C ))
    ffmpeg -v error -y -i $OUT/s/base/$n.png -vf "untile=${C}x$R" -frames:v $F -start_number $k $OUT/f/%04d.png; k=$((k + F)); from=$((to + 2))
    [ $(((to - from) % 2)) -ne 0 ] || true
  done
  ffmpeg -v error -y -framerate 30 -i $OUT/f/%04d.png -pix_fmt yuv420p -crf 17 $OUT/$b.mp4 && echo "$n $k frames"
done
rm -rf $OUT/s $OUT/f
