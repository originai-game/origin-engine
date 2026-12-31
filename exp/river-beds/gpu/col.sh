# col.sh <tree> <name> <looks>: the valley and its falls after 85 s and more, near and far.
export HOME=/work/home2
W="shot:valley;wait:85;screenshot:valley.png;wind:3;sun:15:60;from:-78:95:4:-100:45:2;wait:8;screenshot:falls.png;from:-94:50:3:-103.5:34:3;wait:5;screenshot:near.png;from:-99:43:2.5:-103.5:33.5:3;wait:5;screenshot:lip.png;top:-104:33:45;wait:5;screenshot:top.png;from:62:190:4:53:177:0;wait:5;screenshot:needle.png;top:53:177:40;wait:5;screenshot:needletop.png;shot:valley;wait:30;screenshot:valley2.png;quit"
mkdir -p /work/dl/$2
for l in $3; do bash /work/run.sh $1 $l main $2$l "$W"; cp /work/v/$1-main-$l/run.log /work/$2$l.log; grep -E '^RIVER(FIT|SEC)' /work/$2$l.log | cut -c1-200 | sort | uniq -c | sort -rn | head -12; cd /work/dl; for f in $2$l-*.png; do ffmpeg -loglevel error -y -i $f -q:v 2 $2/${f%.png}.jpg; done; done; ls /work/dl/$2; echo COL DONE
