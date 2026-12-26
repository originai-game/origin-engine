#!/bin/bash
# cmp.sh <tarball> <name> : unpack; old = p1; crops falls/pool old over new
cd /tmp/rtx; d=$(mktemp -d /tmp/rtx/out-$2.XXXX); tar xzf $1 -C $d; cat $d/codes.txt; o=$(ls -d out-p1.*); n=$d/${3:-all}
crop(){ magick $1 -alpha off -crop $2 +repage -filter Lanczos -resize 200% $3; }
crop $o/all/falls.png 800x360+500+700 /tmp/crops/x1.png; crop $n/falls.png 800x360+500+700 /tmp/crops/x2.png
magick montage /tmp/crops/x1.png /tmp/crops/x2.png -tile 1x -geometry +4+4 -quality 90 /tmp/crops/$2-falls.jpg
crop $o/all/pool.png 1000x420+800+420 /tmp/crops/x1.png; crop $n/pool.png 1000x420+800+420 /tmp/crops/x2.png
magick montage /tmp/crops/x1.png /tmp/crops/x2.png -tile 1x -geometry +4+4 -quality 90 /tmp/crops/$2-pool.jpg
echo $d
