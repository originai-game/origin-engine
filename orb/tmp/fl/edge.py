import re
def rd(p):
    o={}
    for l in open(p):
        for x,z,h in re.findall(r'(-?\d+):(-?[\d.]+|NaN):(-?[\d.]+|NaN)',l): o.setdefault(int(x),[]).append((float(z),float(h)))
    return o
a,b=rd('/tmp/fl/edge-old'),rd('/tmp/fl/edge-new')
import statistics as s
for x in a:
    f=lambda r:"h %.3f..%.3f z %.2f..%.2f"%(min(q[1] for q in r),max(q[1] for q in r),min(q[0] for q in r),max(q[0] for q in r))
    print(x,'old',f(a[x]),'| new',f(b[x]))
