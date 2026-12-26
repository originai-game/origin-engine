d=$1; rm -rf /tmp/rtx/out-$d; mkdir /tmp/rtx/out-$d; tar xzf $(ls -t /tmp/rtx/$d-out*.tar.gz | head -1) -C /tmp/rtx/out-$d || exit 1; cd /tmp/rtx/out-$d; cat codes.txt; grep -m1 "model name" job.log
for v in pass pool falls; do grep -h SOLVE $v.err | awk '{print $2}' | sort -n | awk -v v=$v '{a[NR]=$1;s+=$1}END{print v,"solve n",NR,"mean",s/NR,"p50",a[int(NR/2)],"p95",a[int(NR*.95)]}'; python3 -I -c "
import json
t=json.loads(open('$v.json').read().strip().splitlines()[-1])['timings']; print({k:(x.get('p50'),x.get('p95')) if isinstance(x,dict) else x for k,x in t['cpuMs'].items()}, t['gpuFrameMs'])" | cut -c1-900; done
sort clocks.csv | awk -F, '{print $2,$3,$5}' | sort | uniq -c | sort -rn | head -4
