cd /home/user/workspace/repo
for p in "water-light-3 waters-l3" "water-light-2 waters-l2"; do set -- $p; bash /tmp/build2.sh $1 $2; grep -E "^error" -A9 /tmp/sh.log; tail -2 /tmp/sh.log; done
export XDG_RUNTIME_DIR=/tmp
for t in 600 1500 2400 3300; do for l in l2 l3; do OG_T0=$t /tmp/water-optics/waters-$l /tmp/crops/cr-$l-$t small crest-lake,crest-coastal; done
for v in crest-lake crest-coastal; do echo "$t $v $(magick compare -metric AE /tmp/crops/cr-l2-$t/$v.png /tmp/crops/cr-l3-$t/$v.png null: 2>&1) max $(magick /tmp/crops/cr-l2-$t/$v.png /tmp/crops/cr-l3-$t/$v.png -compose difference -composite -format '%[fx:255*maxima]' info:)"; done; done
echo CRESTDONE
