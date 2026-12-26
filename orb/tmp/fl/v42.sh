deadline=$(( $(date +%s) + 1750 ))
one() { WVAR=$1 run $2-$1$3 '' "0.1:$2;4.6:screenshot:$2.png;4.7:quit"; }
one base stone
for v in stone headside brink shoal; do WMED=lake WVAR=base run $v-lake '' "0.1:$v;4.6:screenshot:$v.png;4.7:quit"; done
for v in headside brink shoal; do one base $v; done
WAA=off WVAR=base run stone-noaa '' "0.1:stone;4.6:screenshot:stone.png;4.7:quit"
WAA=off WVAR=still run stone-noaa-still '' "0.1:stone;4.6:screenshot:stone.png;4.7:quit"
WAA=off WVAR=int4 run stone-noaa-int4 '' "0.1:stone;4.6:screenshot:stone.png;4.7:quit"
for w in surf still int2 int4 norun nocrest noblur; do one $w stone; done
one base stone 2
for w in surf int2 int4 noblur; do one $w shoal; done
