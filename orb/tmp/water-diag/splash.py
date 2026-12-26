import glob,sys,numpy as np
sys.path.insert(0,'/tmp/water-diag')
from statslib import load
fs=sorted(glob.glob(sys.argv[1]+'/*.bin'))
for path in fs[-30::3]:
    u,f,p,s=load(path)
    h=f[7];o=f[8:11];white=f[60];dr=f[39];metre=f[56];sub=u[57];level=f[44]
    vol=h**3/max(f[16],.5)
    live=p[:,3]!=0; inc=p[:,24:28]; age=p[:,23]
    hit=(inc[:,3]!=0)&(age<1/60.)&live
    pool=hit&(inc[:,3]>0); rock=hit&(inc[:,3]<0)
    sp=np.where(pool,-inc[:,1],np.linalg.norm(inc[:,:3],axis=1))
    r=s[:,7]; on=s[:,3]>0; mist=on&(r>0)&(r<2e-4); drop=on&(r>=2e-4); bub=on&(r<0)
    A=lambda m,sh:(white*sh*dr/np.abs(r[m])).sum()
    at=s[:,:3]*h+o
    jet=(p[:,3]>0)
    foam=np.clip(np.abs(p[:,3])-1,0,1)
    print(path[-9:-4],f"h{h:.3f} DR{dr:.4g} W{white:.4g} vol{vol:.2e} sub{sub} n{len(p)} live{live.sum()} jet{jet.sum()} slots{len(s)} free{(~on).sum()} | hits pool{pool.sum()} v{sp[pool].mean() if pool.any() else 0:.1f} rock{rock.sum()} v{sp[rock].mean() if rock.any() else 0:.1f} | drop{drop.sum()} mist{mist.sum()} bub{bub.sum()} | area drop {A(drop,.015):.2f} mist {.012*white*mist.sum():.2f} bub {A(bub,.015):.2f} jet~{white*foam[jet].sum():.2f} m2 | drop vol {vol*.015*drop.sum():.4f} y-level p50/90 {np.percentile(at[drop,1]-level,[50,90]).round(2) if drop.any() else ''} life {np.median(2-s[drop,3]) if drop.any() else 0:.2f}")
    new=on&np.where(r<0,s[:,3]>.8-1/60,s[:,3]>2-1/60)
    print('   newborn drop/bub',(new&drop).sum(),(new&bub).sum())
