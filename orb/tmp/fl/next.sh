while [ ! -e /tmp/fl/ck-carry3.log ]; do sleep 1; done
for f in after2 after3; do for p in $(ps -eo pid,args | awk -v f=/tmp/fl/$f.sh '$2=="bash" && $3==f{print $1}'); do kill $p; done; done
for p in $(ps -eo pid,args | awk '$2=="bash" && $3=="/tmp/fl/go.sh"{print $1}'); do kill $p; done; for p in $(ps -eo pid,args | awk '$2 ~ /bin.cargo$/{print $1}'); do kill $p; done; sleep 2
bash /tmp/fl/b91.sh
BR=water-carry-3 bash /tmp/fl/go.sh cargo test --release -p og-runtime particles; cp /tmp/sh.log /tmp/fl/e3.log
. /tmp/fl/bfn.sh; b water-carry-3 og-render --lib w7new; b water-fall-order og-render --lib ordernew
BR=water-carry-3 bash /tmp/fl/go.sh cargo test --release -p og-render-data; cp /tmp/sh.log /tmp/fl/e1.log
BR=water-carry-3 bash /tmp/fl/go.sh cargo test --release -p og-render --test tests; cp /tmp/sh.log /tmp/fl/e2.log
echo d > /tmp/fl/doneq3
