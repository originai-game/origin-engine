import sys
def sect(f,t):
    d={};on=False
    for l in open(f):
        if l.startswith('T '): on=l.startswith(t)
        elif on and l[0]=='R':
            w=l.split(); d[w[0],w[1]]=float(w[7])
    return d
for t in ('T 10 s','T 60 s'):
  for x in sys.argv[2:]:
    a,b=sect(sys.argv[1],t),sect(x,t)
    dl=[b[k]-a[k] for k in a if k in b and a[k]==a[k] and b[k]==b[k]]
    print(t,x[-8:],'max %.4f mean abs %.4f bias %+.4f'%(max(map(abs,dl)),sum(map(abs,dl))/len(dl),sum(dl)/len(dl)))
