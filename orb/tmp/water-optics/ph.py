s=open('/tmp/water-optics/mc.c').read(); t=open('/tmp/water-optics/in.c').read()
head=s[:s.index('// Radiance over (1 - F(view))')]
head=head.replace('static double phase(double c){ return .8*hg(c,.9)+.2*.25/PI; }','static __thread double EV=.2; static double phase(double c){ return (1-EV)*hg(c,.9)+EV*.25/PI; }')
tr=s[s.index('static void truth'):s.index('static void now')]
ins=t[t.index('static void inside'):t.index('int main')]
body=(head+tr+ins).replace('if(U()<.2) ct','if(U()<EV) ct')
body+=r'''
static double E0,T; // the closed form, its even share and its turned share
typedef struct{double b,tk,tu,he;}M; typedef struct{double o,m;}R;
static M ml(double a,double b){ M m; m.b=b; m.tk=a+T*b; m.tu=T*b/m.tk; m.he=sqrt(1-m.tu); return m; }
static double H(double u,double h){return (1+2*u)/(1+2*u*h);}
static R ret(M m,double u,double d,double p){ double r=m.tk*(1+u/d),f=1-exp(-r*p),hu=H(u,m.he),hd=H(d,m.he),ri=d*(1-hd*m.he),ag=.477/(1-.477*(1-m.he)/(1+m.he))*(1-hu*m.he)/PI;
 R x={m.b/r*f,(m.tu*(hu*hd-1)/(4*PI*(1+u/d))+ri*ag)*f*f}; return x; }
static R wi(M m,double Z,double y,double p,double d){ double s=m.tk*Z/d,r=m.tk*(1-y/d),o=fabs(r*p)<1e-3?exp(-s)*p:(exp(-s)-exp(-s-r*p))/r,fa=m.tk*m.he,ft=m.tk-fa*y,so=ret(m,1,d,1e5).m*(m.tk+fa);
 R x={m.b*o,so*(exp(-fa*Z)-exp(-fa*Z-ft*p))/ft}; return x; }
static double ph0(double c){return (1-E0)*hg(c,.9)+E0*.25/PI;}
static double ent(double o,double w){return .98*(1-pow(1-o,5))*o/w;}
int main(){ const char*K[]={"ocean","coastal","lake","river","glacial","murky","river1","glac1"};
 double A[8][3]={{.228,.0622,.0221},{.236,.076,.105},{.247,.108,.249},{.29,.183,.488},{.232,.075,.071},{.61,.84,3.4},{.25,.114,.281},{.225,.062,.034}};
 double B[8][3]={{.0028,.0035,.0063},{.314,.365,.514},{.27,.28,.31},{2.3,2.4,2.7},{2.9,3.0,3.3},{9.6,10,11.1},{.46,.48,.54},{.48,.5,.56}};
 double W[3]={.0014,.0019,.0045};
 #pragma omp parallel for collapse(2) schedule(dynamic) ordered
 for(int k=0;k<8;k++)for(int c=1;c<3;c++){ S=88172645463325252ull+977*(k*3+c+1); for(int j=0;j<50;j++)U();
  char o[8192];int n=0; double a=A[k][c],b=B[k][c],e=fmin(W[c]/b,1); EV=e; static __thread int q; 
  #pragma omp threadprivate(E0,T)
  E0=e;T=e+(1-e)*.1; M m=ml(a,b);
  double sy[]={.87,.35},vy[]={.8,.25};
  for(int i=0;i<2;i++)for(int z=0;z<2;z++)for(int d=0;d<2;d++){ double D=d?1.5:1e4,s1,s2; truth(a,b,sy[i],z?PI:0,vy[i],D,60000,&s1,&s2);
   double u=sqrt(1-(1-vy[i]*vy[i])/N/N),l=sqrt(1-(1-sy[i]*sy[i])/N/N),hh=sqrt((1-vy[i]*vy[i])*(1-sy[i]*sy[i]))/N/N*(z?-1:1); R r=ret(m,u,l,D/u);
   double f1=(r.o*ph0(hh-l*u)+r.m)*ent(sy[i],l)/N/N; R g=ret(m,u,.86,D/u); double f2=(g.o*((1-e)*.0035+e*.25/PI)+g.m)*.934/.86/N/N;
   E0=.2;T=.28; M m0=ml(a,b); R r0=ret(m0,u,l,D/u); double w1=(r0.o*ph0(hh-l*u)+r0.m)*ent(sy[i],l)/N/N; E0=e;T=e+(1-e)*.1;
   n+=sprintf(o+n,"%-8s %c out sun%.2f az%d D%-6g sun %.2e form %.2f was %.2f | sky %.2e form %.2f\n",K[k],"rgb"[c],sy[i],z,D,s1,f1/s1,w1/s1,s2,f2/s2);}
  double ys[]={0,.6,-.5}; for(int i=0;i<3;i++)for(int t=0;t<2;t++){ double Z=(t?1.5:.3)/(a+T*b),s1,s2,k1; inside(a,b,.6,0,ys[i],Z,60000,&s1,&k1); inside(a,b,.6,PI,ys[i],Z,60000,&s2,&k1);
   double l=.8,sh=.6,u=sqrt(1-ys[i]*ys[i]); R r=wi(m,Z,ys[i],ys[i]>0?Z/ys[i]:1e5,l); double en=ent(.6,l),off=pow(fmax(.8-ys[i],0),1.65)/.0063; R g=wi(m,Z,ys[i],ys[i]>0?Z/ys[i]:1e5,.86);
   double sp=(1-e)/sqrt(off*off+5.4)+e*.25/PI;
   n+=sprintf(o+n,"%-8s %c in y%.1f Z%.2f toward %.2e form %.2f away %.2e form %.2f sky %.2e form %.2f\n",K[k],"rgb"[c],ys[i],Z,s1,(r.o*ph0(sh*u+l*ys[i])+r.m)*en/s1,s2,(r.o*ph0(-sh*u+l*ys[i])+r.m)*en/s2,k1,(g.o*sp+g.m)*.934/.86/k1);}
  #pragma omp ordered
  {fputs(o,stdout);fflush(stdout);} } }
'''
open('/tmp/water-optics/ph.c','w').write(body)
