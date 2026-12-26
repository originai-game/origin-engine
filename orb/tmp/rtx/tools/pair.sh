#!/bin/bash
# pair.sh NAME: unpack NAME-out.tar.gz; before = b0, after = NAME; pool, falls, right, ledge, brink, pass
cd /tmp/rtx; n=out-$1; rm -rf $n; mkdir $n; tar xzf $1-out.tar.gz -C $n; cat $n/codes.txt; o=$(ls -d out-b0.*|head -1)
two(){ magick montage $o/all/$2.png $n/all/$2.png -alpha off -crop $3 +repage -filter Lanczos -resize $4 -tile 1x -geometry +4+4 -quality 90 /tmp/crops/$1-$5.jpg; }
two $1 falls 800x360+500+700 200% falls; two $1 pool 1000x420+800+420 200% pool; two $1 falls 360x200+960+920 400% right
two $1 ledge 760x540+0+0 200% ledge; two $1 brink 1000x620+560+180 150% brink; two $1 pass 300x380+860+430 300% pass
