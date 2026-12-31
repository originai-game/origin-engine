# rest.sh: the river's cost before and after, the lip looked at for longer, and the two older commits.
W="shot:valley;wait:85;screenshot:valley.png"; L=";wind:3;sun:15:60;from:-99:43:2.5:-103.5:33.5:3;wait:5;screenshot:lip5.png;wait:15;screenshot:lip20.png;wait:20;screenshot:lip40.png;top:-104:33:45;wait:4;screenshot:top.png"
mkdir -p /work/dl/rest
for a in fix4 fix2 cf4db c5445; do
  rm -f /work/river-dump.txt; bash /work/bis.sh fix $a.tgz; export HOME=/work/home2
  x="$L"; [ $a = fix2 ] && x=
  bash /work/run.sh fix real main r$a "$W$x;quit"; cp /work/v/fix-main-real/run.log /work/r$a.log; cp /work/river-dump.txt /work/dl/rest/$a.txt 2>/dev/null
  echo "== $a"; grep -E '^RIVER(COST|FIT)' /work/r$a.log | cut -c1-160; grep '^RIVERSEC' /work/r$a.log | cut -c1-170 | tail -3
  cd /work/dl; for f in r$a-*.png; do ffmpeg -loglevel error -y -i $f -q:v 2 rest/${f%.png}.jpg; done
done; echo REST DONE
