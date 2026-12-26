# run.sh <name> <mode> <args...>: simulate, still pair
cd /tmp/foam3; n=$1; m=$2; shift 2; ./s $m $n.raw 16 1 1.5 "$@"
for f in 0 30; do tail -c +$((f*230400+1)) $n.raw | head -c 230400 > t.gray; magick -size 640x360 -depth 8 gray:t.gray $n$f.png; done
