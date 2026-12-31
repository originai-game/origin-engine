# rest2.sh: every river's bed as it is asked for, then the two older commits.
W="shot:valley;wait:85;screenshot:valley.png"; mkdir -p /work/dl/rest
for a in fix4 cf4db c5445; do
  rm -rf /work/river-dump.txt /work/rivers; bash /work/bis.sh fix $a.tgz; export HOME=/work/home2
  w="$W"; [ $a = fix4 ] && w="wait:1"
  bash /work/run.sh fix real main r$a "$w;quit"; cp /work/v/fix-main-real/run.log /work/r$a.log; cp /work/river-dump.txt /work/dl/rest/$a.txt 2>/dev/null; tar czf /work/dl/rest/$a-rivers.tgz -C /work rivers; ls -la /work/rivers | tail -4
  echo "== $a"; grep '^RIVERFIT' /work/r$a.log | cut -c1-160; grep '^RIVERSEC' /work/r$a.log | cut -c1-170 | tail -3
  cd /work/dl; for f in r$a-*.png; do [ -e $f ] && ffmpeg -loglevel error -y -i $f -q:v 2 rest/${f%.png}.jpg; done
done; echo REST2 DONE
