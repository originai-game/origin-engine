import random,math
I=1.333;random.seed(4);bad=0;hit=0;culled=0;missed=0
def beam(lamp,R,p,d,s,level):
    q=[p[i]+d[i]*s for i in range(3)];over=lamp[1]-level
    st=[lamp[0],level+over*I,lamp[2]];w=[st[i]-q[i] for i in range(3)];far=math.dist(st,q);sun=[x/far for x in w]
    cr=min(max(level-q[1],0)/max(sun[1],.05),far);at=[q[i]+sun[i]*cr for i in range(3)]
    return math.dist(at,lamp)<R
def enters(lamp,R,p,d,end,level):
    over=lamp[1]-level;S=I*over;D=R*R-over*over;tx,tz=p[0]-lamp[0],p[2]-lamp[2];deep=max(level-p[1],0);wd=S+deep;sq=S*S
    a=sq*(d[0]**2+d[2]**2)-D*d[1]**2;b=sq*(tx*d[0]+tz*d[2])+D*wd*d[1];c=sq*(tx*tx+tz*tz)-D*wd*wd
    if c<0 or (a*end+2*b)*end+c<0:return True
    return a>0 and b<0 and -b<a*end and b*b>a*c
for _ in range(60000):
    R=random.uniform(1,15);lamp=(0,random.uniform(.001,1.05)*R,0)
    if lamp[1]>=R:continue
    deep=random.choice([0,random.uniform(0,5),random.uniform(0,.1)]);p=(random.uniform(-40,40),-deep,random.uniform(-40,40))
    v=[random.gauss(0,1) for _ in range(3)]
    if deep==0:v[1]=-abs(v[1])
    n=math.hypot(*v);d=[x/n for x in v];end=random.uniform(.1,30)
    if d[1]>0:end=min(end,deep/d[1])
    any_=any(beam(lamp,R,p,d,end*k/60,0) for k in range(61));e=enters(lamp,R,p,d,end,0)
    hit+=any_;culled+=not e;bad+=any_ and not e;missed+=e and not any_
print('lit',hit,'culled',culled,'lit but culled',bad,'kept though dark',missed)
