# old/new stills side by side, difference x4, and clip pairs; blip numbers for both
set -e
cd /tmp/rtx; rm -rf out-p-fin; mkdir out-p-fin; tar xf out-p-fin.tar.gz -C out-p-fin
awk '$2!=0' out-p-fold/codes.txt out-p-fin/codes.txt
O=/tmp/rtx/insp/cmp; rm -rf $O; mkdir -p $O
for s in day night; do for f in out-p-fin/$s/*.png; do n=$(basename $f .png)
  [ -f out-p-fold/$s/$n.png ] || { echo "no old $s/$n"; continue; }
  magick out-p-fold/$s/$n.png out-p-fin/$s/$n.png +append $O/$s-$n.png
  magick out-p-fold/$s/$n.png out-p-fin/$s/$n.png -compose difference -composite -evaluate multiply 4 $O/diff-$s-$n.png
  echo "$s-$n mean old $(magick out-p-fold/$s/$n.png -colorspace gray -format '%[fx:mean*255]' info:) new $(magick out-p-fin/$s/$n.png -colorspace gray -format '%[fx:mean*255]' info:)"
done; done
/tmp/npenv/bin/python -I /tmp/rtx/flick.py out-p-fold/{mh,mp,mc,mv,mhn}.mp4 out-p-fin/{mh,mp,mc,mv,mhn}.mp4
for c in mh mp mc mv mhn; do ffmpeg -v error -y -i out-p-fold/$c.mp4 -i out-p-fin/$c.mp4 -filter_complex hstack -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart $O/$c.mp4; done
