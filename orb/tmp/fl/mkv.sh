python3 - <<'P'
s=open('/tmp/fl/v-swash.sh').read().split('\n')
s=[l for l in s if not l.startswith('run film') and not l.startswith('run low')]
open('/tmp/fl/v-swash2.sh','w').write('\n'.join(s).replace('0.1:low;','0.1:shore;'))
P
RE(){ d=$(mktemp -d); tar xzf /tmp/rtx/$1.tar.gz -C $d; cp $3 $d/runs.sh; tar czf /tmp/rtx/$2.tar.gz -C $d .; rm -rf $d; }
RE se-new sv-new /tmp/fl/v-swash2.sh; RE se-old sv-old /tmp/fl/v-swash2.sh
