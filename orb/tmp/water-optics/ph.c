// Backward Monte Carlo of the light a flat, plane-parallel body of water sends to an eye in the air.
// Prints, per medium and colour: truth (sun, sky), what water_optics.wgsl gives, and the candidate closed form.
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#define PI 3.14159265358979
static const double N=1.333;
static __thread uint64_t S;
static double U(){ S^=S<<13; S^=S>>7; S^=S<<17; return (S>>11)*(1.0/9007199254740992.0); }
static double hg(double c,double g){ double g2=g*g; return (1-g2)/(4*PI*pow(1+g2-2*g*c,1.5)); }
static __thread double EV=.2; static double phase(double c){ return (1-EV)*hg(c,.9)+EV*.25/PI; }
// Fresnel reflectance, going from index ratio eta = n1/n2, cosine c in n1.
static double fres(double c,double eta){ double s2=eta*eta*(1-c*c); if(s2>=1) return 1; double t=sqrt(1-s2);
  double rs=(eta*c-t)/(eta*c+t), rp=(eta*t-c)/(eta*t+c); return .5*(rs*rs+rp*rp); }
typedef struct{double x,y,z;}V;
static V turn(V d,double c){ double s=sqrt(fmax(0,1-c*c)),f=2*PI*U(); V a=fabs(d.y)<.9?(V){0,1,0}:(V){1,0,0};
  V u={d.y*a.z-d.z*a.y,d.z*a.x-d.x*a.z,d.x*a.y-d.y*a.x}; double l=sqrt(u.x*u.x+u.y*u.y+u.z*u.z); u.x/=l;u.y/=l;u.z/=l;
  V w={d.y*u.z-d.z*u.y,d.z*u.x-d.x*u.z,d.x*u.y-d.y*u.x}; double p=s*cos(f),q=s*sin(f);
  return (V){d.x*c+u.x*p+w.x*q,d.y*c+u.y*p+w.y*q,d.z*c+u.z*p+w.z*q}; }
static void truth(double a,double b,double sy,double saz,double vy,double D,int n,double*sun,double*sky){
  double c=a+b, om=b/c; double es=0,ek=0;
  double sh=sqrt(1-sy*sy)/N, sly=sqrt(1-sh*sh); V L={sh*cos(saz),sly,sh*sin(saz)}; // to the sun, in the water
  double Ein=(1-fres(sy,1/N))*sy/sly;
  double vh=sqrt(1-vy*vy)/N; V d0={vh,-sqrt(1-vh*vh),0}; // the view ray going down, away from the eye at -x
  for(int i=0;i<n;i++){ V d=d0; double y=0,w=1;
    for(int k=0;k<2000;k++){ double t=-log(1-U())/c, ny=y+d.y*t;
      while(1){ if(ny>0){ double r=fres(d.y,N); ek+=w*(1-r)/PI; w*=r; d.y=-d.y; ny=-ny; if(w<1e-6)break; }
        if(ny<-D){ w=0; } break; }
      if(w<1e-6)break; y=ny; w*=om;
      double cs=d.x*L.x+d.y*L.y+d.z*L.z; es+=w*Ein*phase(cs)*exp(c*y/sly);
      if(w<.05){ if(U()>.25)break; w*=4; }
      double ct; if(U()<EV) ct=2*U()-1; else { double g=.9,q=(1-g*g)/(1-g+2*g*U()); ct=(1+g*g-q*q)/(2*g); }
      d=turn(d,ct); } }
  // Radiance leaves the water thinned by n^2.
  *sun=es/n/(N*N); *sky=ek/n; // sky: n^2 gained going in, lost coming out
}
static void inside(double a,double b,double sy,double saz,double uy,double Z,int n,double*sun,double*sky){
  double c=a+b, om=b/c; double es=0,ek=0;
  double sh=sqrt(1-sy*sy)/N, sly=sqrt(1-sh*sh); V L={sh*cos(saz),sly,sh*sin(saz)}; // to the sun, in the water
  double Ein=(1-fres(sy,1/N))*sy/sly;
  V d0={sqrt(1-uy*uy),uy,0};double D=1e5; // the view ray going down, away from the eye at -x
  for(int i=0;i<n;i++){ V d=d0; double y=-Z,w=1;int first=1;
    for(int k=0;k<2000;k++){ double t=-log(1-U())/c, ny=y+d.y*t;
      while(1){ if(ny>0){ if(first){w=0;break;} double r=fres(d.y,N); if(!first)ek+=w*(1-r)/PI*N*N; w*=r; d.y=-d.y; ny=-ny; if(w<1e-6)break; }
        if(ny<-D){ w=0; } break; }
      if(w<1e-6)break; y=ny; w*=om; first=0;
      double cs=d.x*L.x+d.y*L.y+d.z*L.z; es+=w*Ein*phase(cs)*exp(c*y/sly);
      if(w<.05){ if(U()>.25)break; w*=4; }
      double ct; if(U()<EV) ct=2*U()-1; else { double g=.9,q=(1-g*g)/(1-g+2*g*U()); ct=(1+g*g-q*q)/(2*g); }
      d=turn(d,ct); } }
  // Radiance leaves the water thinned by n^2.
  *sun=es/n; *sky=ek/n; // sky: n^2 gained going in, lost coming out
}

static __thread double E0,T; // the closed form, its even share and its turned share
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
  char o[8192];int n=0; double a=A[k][c],b=B[k][c],e=fmin(W[c]/b,1); EV=e; 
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
