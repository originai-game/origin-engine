exec(open('/tmp/sw/fold2.py').read().split("zones(base,'now')")[0])
def cone(m,k):
    m=m.copy()
    for _ in range(3):
        for (dy,dx) in((0,1),(1,0),(1,1),(1,-1)):
            st=k*S*math.hypot(dy,dx)
            for sgn in(1,-1):
                for i in range(40):
                    n=np.minimum(m,np.roll(m,(sgn*dy,sgn*dx),(0,1))+st)
                    if (n==m).all():break
                    m=n
    return m
zones(base,'now')
for sg in(0,1.5,3,4.5):
    B=(gaussian_filter(gx,sg/S),gaussian_filter(gz,sg/S)) if sg else G
    l=np.maximum(np.hypot(*B),1e-6);ex,ez=B[0]/l,B[1]/l
    a,b=np.gradient(ex,S);d,e=np.gradient(ez,S)
    kap=np.sqrt(a*a+b*b+d*d+e*e)
    s0=sweep(B)
    for k in(.35,.5,.7):
        m=np.minimum(k/np.maximum(kap,1e-6),12); m=np.where(dep>0,m,12); m=np.minimum(m,k*np.maximum(dist,0)); m=cone(m,k)
        s=list(s0);Sm=np.maximum(np.hypot(s[2],s[3]),1e-6);f=np.minimum(1,bil(m)/Sm);s[2]=s[2]*f;s[3]=s[3]*f
        zones(s,f'blur {sg} curve+cone {k}')
