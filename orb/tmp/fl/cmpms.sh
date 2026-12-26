# cmpms <dirA> <dirB>: medians side by side
cd /tmp/rtx; for d in $1 $2; do [ -d out-$d ] || { mkdir out-$d; tar xzf out-$d.tar.gz -C out-$d; }; done
for f in out-$1/*.ms; do b=$(basename $f); python3 - $f out-$2/$b <<'P'
import sys,re
def r(p): return {m[1]:(float(m[2]),float(m[3])) for l in open(p) if (m:=re.match(r'(.*) n\d+ p50 (\S+) p95 (\S+)',l))}
a,b=r(sys.argv[1]),r(sys.argv[2])
print(sys.argv[1].split('/')[-1],*(f"{k}: {a[k][0]}/{a[k][1]} -> {b[k][0]}/{b[k][1]};" for k in a if k in b and 'flight' not in k and (k in('main: water','main','gpu frame','opaque','main: opaque','main: terrain','gbuffer') or 'water' in k or 'main' in k)))
P
done; for d in $1 $2; do awk -F, '{gsub(/[^0-9.]/,"",$3); if($6+0>50){s+=$3;n++}} END{print "sm clock under load",s/n}' out-$d/clocks.csv; done
