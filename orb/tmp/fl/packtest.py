import numpy as np
rng=np.random.default_rng(1); S=4.5; mix=lambda a,b,t:a+(b-a)*t
worst=0;hit=tot=0
for it in range(4000):
    jet=it%2; w=rng.choice([rng.random(),1.0,0.02]); pix=np.array([rng.random()*.2,rng.random()*.5]) if it%3 else np.array([.001,.002])
    st=(rng.uniform(-.9,.9),rng.uniform(.05,1),0.85*rng.random()); st=(np.clip(st[0],-1,1)*(1-st[1]),st[1],st[2])
    travel=rng.uniform(0,.577); reach=1.; widest=rng.uniform(.01,1.3); count=rng.uniform(.3,400)
    many=np.clip(96*w,12,48) if jet else min(count,48)
    at=rng.uniform(-1,1,(64,2)); old=np.zeros(64); new=np.zeros(64); ao=0; an=mix(st[2],.42,w) if jet else 0
    j=0
    while j<many:
        h=rng.random(3); off=np.array([h[0],h[1]])*2-1; pick=h[2]
        span=mix(np.array([.1,.045]),np.array([.37,.16]),pick); share=mix(st[2],.42,w)*min(many-j,1)/many; ac=.16
        if not jet:
            wd=(1+30.6*(j+pick)/count)**(-2/3); span=np.array([travel,1.5*wd*widest/reach]); share=2*np.pi*wd*wd/(.421*count); ac=span[1]; an+=share
        span=np.minimum(1,np.maximum(span,pix)); o=off*(1-span)
        ac=min(1,max(ac,pix[1])); mid=off[1]*(1-ac)
        if jet:
            span2=mix(np.array([.6,st[1]]),span,w); o=mix(np.array([.4*o[0],st[0]]),o,w); span=span2
            ac=mix(st[1],ac,w); mid=mix(st[0],mid,w)
        with np.errstate(divide='ignore',invalid='ignore'): d=(at-o)/span
        v=share*np.maximum(np.exp(-S*(d**2).sum(1))-np.exp(-S),0)/span.prod() if span.prod()>0 else 0*old
        old+=v; ok=abs(at[:,1]-mid)<ac; new+=np.where(ok,v,0); ao+=share; j+=1; hit+=ok.sum(); tot+=64
    worst=max(worst,abs(old-new).max()/max(old.max(),1e-9),abs(ao-an))
print('worst relative difference',worst,'packets reached',hit/tot)
