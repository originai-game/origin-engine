exec(open('/tmp/sw/fold2.py').read().split("zones(base,'now')")[0])
zones(base,'now')
for sg in(1.5,3,4.5):
    B=(gaussian_filter(gx,sg/S),gaussian_filter(gz,sg/S))
    s0=sweep(B);l=s0[5]
    for lo,hi in((.5,.9),(.7,.95),(.75,1.0)):
        for k in(.35,.5):
            s=list(s0);f=ss(lo,hi,l)
            Sm=np.maximum(np.hypot(s[2],s[3])*f,1e-6);f=f*np.minimum(1,k*np.maximum(bil(dist),0)/Sm);s[2]=s[2]*f;s[3]=s[3]*f
            zones(s,f'blur {sg} fade {lo}-{hi} k {k}')
