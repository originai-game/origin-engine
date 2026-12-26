cd /tmp/foam3
i=0; while read -r env args; do i=$((i+1)); echo "$i: $env | $args :: $(env ${env//,/ } bash run.sh p$i 1 $args)"; done <<'L'
AM=0,TH=.5,FR=.3,BC=.35,WB=.5 4 1.2 1.2 .0 .7 .2
AM=.75,TH=.5,FR=.3,BC=.35,WB=.5 4 1.2 1.2 .0 .7 .2
AM=.9,TH=.45,FR=.3,BC=.35,WB=.3 6 1.3 1.2 .0 .7 .2
AM=.9,TH=.45,FR=.2,BC=.35,WB=.3,SF=.14 6 1.3 1.6 .0 1 .2
L
cd /tmp/fl/uvrun; uv run --no-project --with numpy --with scipy python -I /tmp/foam3/m.py /tmp/foam3/p[1-4].raw
cd /tmp/foam3; magick montage p10.png p130.png p20.png p230.png p30.png p330.png p40.png p430.png -tile 2x4 -geometry +4+4 cmp.png; echo OK
