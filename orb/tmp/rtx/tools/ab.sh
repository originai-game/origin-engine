#!/bin/bash
# ab.sh OLD NEW: same views of two unpacked runs, old above new
cd /tmp/rtx
two(){ magick montage out-$A/all/$1.png out-$B/all/$1.png -alpha off -crop $2 +repage -filter Lanczos -resize $3 -tile 1x -geometry +4+4 -quality 90 /tmp/crops/$A-$B-$4.jpg; }
A=$1 B=$2
two falls 800x360+500+700 200% falls; two falls 360x160+960+920 400% right; two falls 460x260+560+800 350% left; two pool 1000x420+800+420 200% pool; two ledge 760x540+0+0 200% ledge; two brink 1000x620+560+180 150% brink; two pass 300x380+860+430 300% pass
